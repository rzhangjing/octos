//! 矢量 plot 的 CPU 屏幕空间拾取与拖拽换算。
//!
//! 这里全部是纯 CPU 数学：不做 GPU 回读、不为每个图形单独绘制、也不查深度。
//! 复用 plot 着色器收到的同一组矩阵，因此“用户点到的”就是“GPU 画出的”：
//!
//! * `GlobeCamera::view(..)`：世界顶点是绝对 WGS84 ECEF；地平线/背面由
//!   [`HorizonOccluder`] 剔除。
//!
//! ## 命中规则
//!
//! | 图层 | 命中测试 | 容差 |
//! | --- | --- | --- |
//! | 点 | 中心距 ≤ `max(size_px / 2, 7 px)` | 7 px 下限 |
//! | 折线 | 到最近投影线段的距离 | `width_px / 2 + 5 px` |
//! | 多边形 / 圆 / 扇区 | 外环的屏幕空间点在多边形内测试，或到其边缘的距离 | `width_px / 2 + 5 px` |
//!
//! 优先级就是图层顺序 **点 > 折线 > 多边形 > 扇区**；同一图层内最近者胜出，
//! 距离完全相等时取索引较小者。被选中的点会按作者尺寸的 1.35 倍绘制，因此
//! 7 px 下限保证它在任何缩放下都还能点到。
//!
//! 在球面上，如果图形自身的地表点背向视点或未通过地平线测试
//! （[`HorizonOccluder`]），该图形会被跳过，因此地球背面的标记绝不会被拾取
//! ——即使它们的投影落在屏幕矩形内。
//!
//! 拾取投影到*参考地表*，忽略 plot 图层的抬升量（`LIFT_FILL_M` /
//! `LIFT_LINE_M` / `LIFT_POINT_M`，最大 420 m）。在演示缩放级别下这点视差
//! 远小于一个像素；只有当视点高度低到几十公里以下时才有意义，而那时演示
//! 图形早已在屏幕之外。
//!
//! ## 拖拽换算
//!
//! 拖拽对图形施加的是*地理增量*：按下点与当前光标点的经纬度都由逆视投影
//! 求出（射线 ∩ WGS84 椭球），两者之差移动图形的每个坐标。
//!
//! ## 精度
//!
//! 所有矩阵与逆变换都在 `f64` 下完成，只在最后一步转回 `f32` 像素坐标。
//! 这样做的原因是：GPU 端的 ECEF 位置是 `f32`（约 0.5 m 量化），若拾取也
//! 使用 `f32`，低空时“看到的”与“点到的”会有可见偏差。转为像素 `f32` 的
//! 误差远小于一个像素，可以忽略。
//!
//! ## 纯函数性
//!
//! [`ScreenProjection`] 构造后不再变化，拾取函数都不修改文档；拖拽只是把
//! [`ScreenProjection::drag_delta_from`] 的结果交给调用方去应用，因此渲染
//! 线程与交互线程可以安全地共享同一份投影。
//!
//! ## 与渲染的一致性
//!
//! 拾取不重新推导相机公式，而是直接复用渲染端构造矩阵的那几个函数
//! （`GlobeCamera::view`），只额外补上 plot 顶点
//! 相对锚点的平移。这是“点到即所见”得以成立的唯一原因；如果哪天渲染端改了
//! 投影约定，必须同步修改这里，测试中的解析断言会第一时间失败。

use glam::{DMat4, DVec3, DVec4};

use crate::math::camera::{GlobeCamera, HorizonOccluder};
use crate::math::geo::Ellipsoid;
use crate::scene::plot::{
    PlotDocument, ShapeId, ShapeKind, ShapeRef, geodetic_offset, sector_ring,
};

// ---------------------------------------------------------------------------
// 拾取容差常量：以“物理像素”为单位，与 DPI 缩放无关。
//
// 之所以用物理像素而不是逻辑像素：相机与视口都用物理像素描述，若这里用
// 逻辑像素，HiDPI 屏幕上容差会缩小一半，小目标变得难以点击。
// ---------------------------------------------------------------------------

/// 点标记的最小点击半径（物理像素）。
///
/// 即使标记只画了 2 px，仍保留 7 px 的可点击半径，保证小目标可操作。
pub const POINT_PICK_MIN_PX: f32 = 7.0;
/// 折线在半个描边宽度之外的额外容差（像素）。
pub const LINE_PICK_SLOP_PX: f32 = 5.0;
/// 面轮廓在半个描边宽度之外的额外容差（像素）。
pub const AREA_PICK_SLOP_PX: f32 = 5.0;

/// 一次拾取结果：命中哪个图形，以及光标离它多远。
///
/// `distance` 的语义随类型而变，见字段说明；它只用于同层内择优，不参与
/// 对外的渲染决策。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotHit {
    /// 命中图形在文档中的稳定 id（可跨编辑保留）。
    pub id: ShapeId,
    /// 命中的图形类别，决定 `index` 指向哪个作者向量。
    pub kind: ShapeKind,
    /// 在该类别作者向量中的下标。
    pub index: usize,
    /// 屏幕距离（像素）：点为圆心距，线与面为到最近线段/边缘的距离，
    /// 光标落在面内部时为 `0`。
    pub distance: f32,
}

/// 某个模式下一帧有效的“世界 -> 像素”映射。
///
/// 矩阵全程使用 `f64`，因此在 2 km 高度拾取时不会继承 GPU 端 `f32` ECEF 的
/// 量化误差（约 0.5 m）。投影精确复现顶点着色器的 clip -> NDC -> 视口链路，
/// 连 wgpu 的 `z ∈ [0,1]` 约定也一致，这才使逆变换可用于拖拽。
#[derive(Clone, Debug)]
pub struct ScreenProjection {
    /// 球面模式使用的地球椭球。
    ellipsoid: Ellipsoid,
    /// 世界 -> 裁剪空间的组合矩阵。
    view_proj: DMat4,
    /// `view_proj` 的逆矩阵，用于像素 -> 射线。
    inverse: DMat4,
    /// 视口尺寸（物理像素）。
    screen: [f32; 2],
    /// 眼点在“被投影世界坐标”的同一空间中的位置（仅球面模式）。
    eye: Option<DVec3>,
    /// 地平线遮挡判定器。
    occluder: Option<HorizonOccluder>,
}

impl ScreenProjection {
    /// 由当前球面相机构造 3D 投影。
    ///
    /// 眼点与地平线遮挡器都从相机的 `view` 结果推导，保证拾取与渲染看到的是
    /// 同一个观察者。
    pub fn globe(
        camera: &GlobeCamera,
        ellipsoid: Ellipsoid,
        aspect: f64,
        screen: [f32; 2],
    ) -> Self {
        // 相机的 view 同时给出矩阵、眼点；三者必须来自同一次计算，否则
        // 遮挡测试与投影会互相矛盾。
        let view = camera.view(aspect, ellipsoid);
        let eye = DVec3::from_array(view.eye);
        Self {
            ellipsoid,
            view_proj: view.view_proj,
            inverse: view.view_proj.inverse(),
            screen,
            eye: Some(eye),
            occluder: Some(HorizonOccluder::new(eye, ellipsoid)),
        }
    }

    /// 地理点在当前模式下的世界坐标：锚定平面米（`z = 0`）或地表的绝对 ECEF。
    ///
    /// 平面上会把点按整世界平移，直到落进离相机最近的那个复制体——也就是
    /// 渲染器实际绘制的那一份。
    ///
    /// # 不变量
    ///
    /// 平面模式下 `|x - center| <= EARTH_CIRCUMFERENCE / 2`，即点总是被折到
    /// 相机中心附近的那一份，因此跨经线的图形不会被“拉断”。
    pub fn world(&self, lon: f64, lat: f64) -> DVec3 {
        DVec3::from_array(self.ellipsoid.surface(lon, lat))
    }

    /// 地理点 -> 物理像素；点在眼点背后时返回 `None`。
    pub fn project_lonlat(&self, lon: f64, lat: f64) -> Option<[f32; 2]> {
        self.project_world(self.world(lon, lat))
    }

    /// 世界坐标 -> 物理像素；点在眼点背后时返回 `None`。
    ///
    /// 齐次除法后把 NDC `[-1,1]` 映射到像素，`y` 轴翻转（屏幕坐标原点在
    /// 左上角）。`w <= 1e-6` 视为在相机平面附近或背后，直接拒绝。
    pub fn project_world(&self, world: DVec3) -> Option<[f32; 2]> {
        let clip = self.view_proj * DVec4::new(world.x, world.y, world.z, 1.0);
        if clip.w <= 1.0e-6 {
            return None;
        }
        let ndc = DVec3::new(clip.x / clip.w, clip.y / clip.w, clip.z / clip.w);
        Some([
            ((ndc.x * 0.5 + 0.5) * self.screen[0] as f64) as f32,
            ((0.5 - ndc.y * 0.5) * self.screen[1] as f64) as f32,
        ])
    }

    /// 地表点是否朝向眼点且在地平线之上？
    ///
    /// 球面上用两步廉价判定让远半球不可点击：局部法线必须
    /// 指向眼点，且以该点为中心、半径 `radius_m` 的球必须越过过眼点的地平线
    /// 平面。
    ///
    /// # 参数
    ///
    /// - `lon` / `lat`：地表点；
    /// - `radius_m`：该图形在屏幕上的等效世界半径（标记越大越容易越过地平线）。
    pub fn surface_visible(&self, lon: f64, lat: f64, radius_m: f64) -> bool {
        // 平面模式没有“背面”：地面是无限大的 z = 0 平面。
        let Some(eye) = self.eye else {
            return true;
        };
        let point = DVec3::from_array(self.ellipsoid.surface(lon, lat));
        let normal = DVec3::from_array(self.ellipsoid.normal(lon, lat));
        // 第一步：法线与“眼点 - 地表点”夹角超过 90° 说明背向观察者。
        // 这是最便宜的剔除，能挡掉整个远半球。
        if normal.dot(eye - point) <= 0.0 {
            return false;
        }
        // 第二步：地平线测试（大半径图形可能越过地平线仍可见）。
        // 半径取非负，防止调用方传入负值把测试搞反。
        match self.occluder {
            Some(occluder) => occluder.sphere_visible(point, radius_m.max(0.0)),
            None => true,
        }
    }

    /// 像素 -> 参考地表上的地理点。
    ///
    /// 射线与 WGS84 椭球的交点。
    /// `3D`：射线与 WGS84 椭球的交点。打不到地表（球面上越过了地平线）或
    /// 视线背离地表时返回 `None`。
    pub fn pixel_to_lonlat(&self, pixel: [f32; 2]) -> Option<[f64; 2]> {
        let (origin, direction) = self.ray(pixel)?;
        let hit = self
            .ellipsoid
            .ray_intersection(origin.to_array(), direction.to_array())?;
        let (lon, lat, _) = self.ellipsoid.to_geodetic(hit);
        Some([lon, lat])
    }

    /// 从一个像素到另一个像素的地理增量：拖拽变换。
    ///
    /// `anchor` 是按下点的经纬度，`cursor` 是当前光标像素；返回经度差被
    /// 规约到 `[-180, 180)`，因此跨越 180° 经线时不会产生整圈跳变。
    pub fn drag_delta_from(&self, anchor: [f64; 2], cursor: [f32; 2]) -> Option<[f64; 2]> {
        let end = self.pixel_to_lonlat(cursor)?;
        Some([shortest_lon_delta(anchor[0], end[0]), end[1] - anchor[1]])
    }

    /// 某个像素对应的眼点射线：`(近平面上的起点, 单位方向)`。
    ///
    /// 用逆矩阵分别变换 NDC `z = 0` 与 `z = 1` 两点，后者减前者得到方向。
    /// 任一点的 `w` 接近 0 或两点重合时返回 `None`。
    ///
    /// 之所以取“近平面上的一点”而不是眼点本身，是为了让拾取与渲染共用同一
    /// 段求交代码：平面上 `t > 0` 就足以排除反方向。
    fn ray(&self, pixel: [f32; 2]) -> Option<(DVec3, DVec3)> {
        // 屏幕像素 -> NDC（y 翻转）。宽高至少为 1，避免除零。
        let width = self.screen[0].max(1.0) as f64;
        let height = self.screen[1].max(1.0) as f64;
        let ndc_x = pixel[0] as f64 / width * 2.0 - 1.0;
        let ndc_y = 1.0 - pixel[1] as f64 / height * 2.0;
        let near = self.inverse * DVec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let far = self.inverse * DVec4::new(ndc_x, ndc_y, 1.0, 1.0);
        // 齐次坐标退化时不构成有效射线。
        if near.w.abs() < 1.0e-12 || far.w.abs() < 1.0e-12 {
            return None;
        }
        let near = near.truncate() / near.w;
        let far = far.truncate() / far.w;
        let direction = far - near;
        // 两点几乎重合说明逆矩阵退化（方向长度平方过小）。
        if direction.length_squared() < 1.0e-30 {
            return None;
        }
        Some((near, direction.normalize()))
    }

    /// 从 `center` 出发、按局部东/北偏移（米）得到经纬度，与几何构建器为
    /// 填充环使用的投影保持一致。
    ///
    /// 使用测地偏移
    /// `geodetic_offset`，因此拾取用的环与渲染用的环来自同一套公式。
    fn offset_lonlat(&self, center: [f64; 2], east_m: f64, north_m: f64) -> (f64, f64) {
        geodetic_offset(self.ellipsoid, center[0], center[1], east_m, north_m)
    }
}

/// 拾取 `cursor` 下方最上层的图形（物理像素，左上角为原点）。
///
/// 图层优先级为 点 > 折线 > 多边形 > 扇区；命中的图层内部取最近者，距离
/// 完全相等时取索引较小者。一旦某层有命中就立即返回，不再测试后面的层。
///
/// # 返回
///
/// 命中结果；光标下没有任何图形时为 `None`。
pub fn pick(
    document: &PlotDocument,
    projection: &ScreenProjection,
    cursor: [f32; 2],
) -> Option<PlotHit> {
    for kind in ShapeKind::ALL {
        let hit = match kind {
            ShapeKind::Point => pick_points(document, projection, cursor),
            ShapeKind::Polyline => pick_polylines(document, projection, cursor),
            ShapeKind::Polygon => pick_areas(document, projection, cursor, ShapeKind::Polygon),
            ShapeKind::Sector => pick_areas(document, projection, cursor, ShapeKind::Sector),
        };
        // 高优先级图层一旦命中就直接结束，实现“点压线、线压面”。
        if hit.is_some() {
            return hit;
        }
    }
    None
}

/// 图形在屏幕上的中心位置（即其锚点），供脚本化点击/拖拽使用。
///
/// 没有 id 或锚点投影失败（在眼点背后）时返回 `None`。
pub fn shape_screen_position(
    document: &PlotDocument,
    projection: &ScreenProjection,
    id: ShapeId,
) -> Option<[f32; 2]> {
    let center = document.shape_center(id)?;
    projection.project_lonlat(center[0], center[1])
}

// ---------------------------------------------------------------------------
// 图层拾取实现：每层一个函数，返回“最近命中”，由 `pick` 决定优先级。
//
// 三个函数签名一致（文档、投影、光标），因此新增图层只需再加一个分支。
// ---------------------------------------------------------------------------

/// 点图层拾取：中心距在 `max(size_px / 2, 7 px)` 内即命中。
///
/// 遍历所有点，保留距离最小者。球面上的背面点由
/// [`ScreenProjection::surface_visible`] 直接排除（半径为 0，只做朝向与
/// 地平线测试）。
///
/// # 复杂度
///
/// `O(n)` 线性扫描，`n` 为点数。演示场景的点数在千级，单次点击完全够用；
/// 若未来点数上万，可在此处加屏幕空间网格索引。
fn pick_points(
    document: &PlotDocument,
    projection: &ScreenProjection,
    cursor: [f32; 2],
) -> Option<PlotHit> {
    let mut best: Option<PlotHit> = None;
    for (index, point) in document.shapes().points.iter().enumerate() {
        // 背向观察者的点不可拾取；投影失败的（在相机背后）同样跳过。
        if !projection.surface_visible(point.lon, point.lat, 0.0) {
            continue;
        }
        let Some(screen) = projection.project_lonlat(point.lon, point.lat) else {
            continue;
        };
        let distance = screen_distance(screen, cursor);
        // 半径下限保证小标记仍可点击。
        let radius = (point.size_px * 0.5).max(POINT_PICK_MIN_PX);
        if distance > radius {
            continue;
        }
        // 没有对应文档 id 的形状不可交互（可能是临时几何），跳过。
        let Some(id) = document.id_at(ShapeRef::new(ShapeKind::Point, index)) else {
            continue;
        };
        // 同层取最近；距离相同时保留先遇到的（索引更小）。
        if best.is_none_or(|hit| distance < hit.distance) {
            best = Some(PlotHit {
                id,
                kind: ShapeKind::Point,
                index,
                distance,
            });
        }
    }
    best
}

/// 折线图层拾取：到最近投影线段的距离不超过 `width_px / 2 + 5 px` 即命中。
///
/// 单点折线（不足两点）无法构成线段，直接跳过；投影失败的顶点用 `None`
/// 占位，相邻两点中任一不可投影则整段不参与距离计算。
///
/// # 为什么整条线都要扫描
///
/// 折线没有包围盒缓存，且投影后的屏幕形状可能与地理形状差异很大（跨经线、
/// 跨地平线），因此这里逐段求距离，保证结果与绘制一致。
fn pick_polylines(
    document: &PlotDocument,
    projection: &ScreenProjection,
    cursor: [f32; 2],
) -> Option<PlotHit> {
    let mut best: Option<PlotHit> = None;
    for (index, polyline) in document.shapes().polylines.iter().enumerate() {
        if polyline.points.len() < 2 {
            continue;
        }
        // 逐点投影；保留 None 占位以维持“顶点 -> 线段”的对应关系。
        let projected: Vec<Option<[f32; 2]>> = polyline
            .points
            .iter()
            .map(|point| project_visible(projection, point[0], point[1], 0.0))
            .collect();
        let threshold = polyline.width_px * 0.5 + LINE_PICK_SLOP_PX;
        let mut nearest = f32::INFINITY;
        for pair in projected.windows(2) {
            let (Some(a), Some(b)) = (pair[0], pair[1]) else {
                continue;
            };
            nearest = nearest.min(segment_distance(cursor, a, b));
        }
        if nearest > threshold {
            continue;
        }
        let Some(id) = document.id_at(ShapeRef::new(ShapeKind::Polyline, index)) else {
            continue;
        };
        if best.is_none_or(|hit| nearest < hit.distance) {
            best = Some(PlotHit {
                id,
                kind: ShapeKind::Polyline,
                index,
                distance: nearest,
            });
        }
    }
    best
}

/// 面图层拾取（多边形与扇区共用）：光标在环内即命中（距离 0），否则到环
/// 边缘的距离不超过 `width_px / 2 + 5 px` 也算命中。
///
/// 扇区的环由“中心点 + 采样弧”现场构造：非整圆时把圆心作为环的首点，整圆
/// 时不加（否则圆心会成为环上的重复顶点）。环投影后少于 3 点的图形跳过。
///
/// # 参数
///
/// - `kind`：只接受 `Polygon` 或 `Sector`，其它值直接返回 `None`。
///
/// # 距离语义
///
/// 面上命中返回 `0`，代表“完全命中”；边缘命中返回实际边缘距离。这样同一
/// 图层内“点中面”总是优先于“擦到边”。
fn pick_areas(
    document: &PlotDocument,
    projection: &ScreenProjection,
    cursor: [f32; 2],
    kind: ShapeKind,
) -> Option<PlotHit> {
    let shapes = document.shapes();
    // 只处理两种面类型；其它类型传进来是编程错误，直接返回。
    let count = match kind {
        ShapeKind::Polygon => shapes.polygons.len(),
        ShapeKind::Sector => shapes.sectors.len(),
        _ => return None,
    };
    let mut best: Option<PlotHit> = None;
    for index in 0..count {
        // 先构造地理坐标下的环：多边形用作者顶点，扇区用采样弧加圆心。
        let ring: Vec<[f64; 2]> = match kind {
            ShapeKind::Polygon => shapes.polygons[index].ring.clone(),
            ShapeKind::Sector => {
                let sector = &shapes.sectors[index];
                let center = [sector.lon, sector.lat];
                // 局部米偏移的环，再逐点换算成经纬度。
                let local = sector_ring(sector);
                let mut ring = Vec::with_capacity(local.len() + 1);
                if !sector.is_full_circle() {
                    // 扇形需要圆心才能闭合；整圆不需要（会自闭合）。
                    ring.push(center);
                }
                ring.extend(local.iter().map(|offset| {
                    let (lon, lat) = projection.offset_lonlat(center, offset[0], offset[1]);
                    [lon, lat]
                }));
                ring
            }
            _ => return None,
        };
        if ring.len() < 3 {
            continue;
        }
        // 投影环；不可见的顶点被丢弃（可能使环退化，下面会再检查）。
        let projected: Vec<[f32; 2]> = ring
            .iter()
            .filter_map(|point| project_visible(projection, point[0], point[1], 0.0))
            .collect();
        if projected.len() < 3 {
            continue;
        }
        let width_px = match kind {
            ShapeKind::Polygon => shapes.polygons[index].width_px,
            ShapeKind::Sector => shapes.sectors[index].width_px,
            _ => 0.0,
        };
        // 两种命中方式：在环内（距离 0），或靠近边缘。
        let edge = ring_edge_distance(cursor, &projected);
        let inside = point_in_polygon(cursor, &projected);
        let threshold = width_px * 0.5 + AREA_PICK_SLOP_PX;
        let Some(distance) = (if inside {
            Some(0.0)
        } else if edge <= threshold {
            Some(edge)
        } else {
            None
        }) else {
            continue;
        };
        let Some(id) = document.id_at(ShapeRef::new(kind, index)) else {
            continue;
        };
        if best.is_none_or(|hit| distance < hit.distance) {
            best = Some(PlotHit {
                id,
                kind,
                index,
                distance,
            });
        }
    }
    best
}

/// 可见性 + 投影的组合：不可见或投影失败时返回 `None`。
///
/// 拾取的所有顶点都经过这个入口，从而让“背面不可点”成为统一规则：只要
/// 顶点不可见，它所在的线段/环边就自然被跳过。
fn project_visible(
    projection: &ScreenProjection,
    lon: f64,
    lat: f64,
    radius_m: f64,
) -> Option<[f32; 2]> {
    if !projection.surface_visible(lon, lat, radius_m) {
        return None;
    }
    projection.project_lonlat(lon, lat)
}

/// 两屏幕点之间的欧氏距离（像素）。
///
/// 距离只用于同层内择优，因此不取整、也不设阈值。
fn screen_distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// 点到线段 `a..b` 的最短距离（像素）。
///
/// 先把点投影到线段所在直线，参数 `t` 夹到 `[0, 1]` 即为线段上的最近点；
/// 线段退化为一点（长度平方过小）时直接返回到该点的距离。
///
/// # 参数
///
/// - `point`：光标；
/// - `a` / `b`：线段的两个投影端点（顺序无关）。
fn segment_distance(point: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let length_sq = ab[0] * ab[0] + ab[1] * ab[1];
    if length_sq <= 1.0e-12 {
        return screen_distance(point, a);
    }
    let t = (((point[0] - a[0]) * ab[0] + (point[1] - a[1]) * ab[1]) / length_sq).clamp(0.0, 1.0);
    screen_distance(point, [a[0] + ab[0] * t, a[1] + ab[1] * t])
}

/// 投影后外环的奇偶规则（even-odd）点在多边形内测试。
///
/// 环隐含闭合最后一条边；顶点顺序不影响结果（奇偶规则与绕向无关），这对
/// 来自不同数据源的环很重要。
///
/// # 参数
///
/// - `point`：光标像素；
/// - `ring`：已投影的环顶点（至少 3 个）。
///
/// # 返回
///
/// 点是否在环内；边界上的点结果由浮点比较决定，对拾取无实际影响。
fn point_in_polygon(point: [f32; 2], ring: &[[f32; 2]]) -> bool {
    let mut inside = false;
    let mut previous = ring.len() - 1;
    for current in 0..ring.len() {
        let a = ring[current];
        let b = ring[previous];
        // 只处理跨越水平射线的边，再比较交点横坐标。
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let crossing = a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if point[0] < crossing {
                inside = !inside;
            }
        }
        previous = current;
    }
    inside
}

/// 点到闭合环最近边的距离（像素）。
///
/// 与 [`point_in_polygon`] 一样把最后一条边补上，因此结果是“轮廓距离”。
/// 用于面图层的边缘容差判定：光标在环外但贴近轮廓时仍然命中。
fn ring_edge_distance(point: [f32; 2], ring: &[[f32; 2]]) -> f32 {
    let mut nearest = f32::INFINITY;
    let mut previous = ring.len() - 1;
    for current in 0..ring.len() {
        nearest = nearest.min(segment_distance(point, ring[previous], ring[current]));
        previous = current;
    }
    nearest
}

/// 把 `to - from`（度）规约到 `[-180, 180)`。
///
/// 用 `rem_euclid` 保证非负后再平移半圈；浮点误差可能让结果正好等于 180，
/// 此时减 360 以保持左闭右开。
fn shortest_lon_delta(from: f64, to: f64) -> f64 {
    let delta = (to - from + 180.0).rem_euclid(360.0) - 180.0;
    if delta >= 180.0 { delta - 360.0 } else { delta }
}

// ---------------------------------------------------------------------------
// 单元测试：投影一致性、各类容差、图层优先级与背面剔除。
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::geo::Ellipsoid;
    use crate::scene::plot::{
        DEMO_CENTER_LAT, DEMO_CENTER_LON, DemoShapes, GeoPoint, GeoPolygon, GeoPolyline, GeoSector,
        PlotGeometry, SELECT_FILL, SELECT_POINT,
    };

    // 测试策略：
    //
    // * 投影类用例用“解析可算的几何关系”断言（中心落屏心、正东为 +x），
    //   而不是记录一组数值快照，这样相机参数微调时不会假失败；
    // * 容差类用例刻意取边界值（刚好命中/刚好不命中），保证常量改动能被
    //   测试发现；
    // * 球面用例同时验证“投影成功”与“不可拾取”，防止测试因投影失败而
    //   空转（那样断言会永远通过）。

    /// 测试统一使用的视口尺寸（16:9）。
    const SCREEN: [f32; 2] = [1600.0, 900.0];

    /// 以演示中心为相机中心构造平面投影；`height` 是视点高度（米）。

    /// 由给定球面相机构造球面投影（椭球固定 WGS84）。
    fn globe_projection(camera: &GlobeCamera) -> ScreenProjection {
        ScreenProjection::globe(
            camera,
            Ellipsoid::WGS84,
            SCREEN[0] as f64 / SCREEN[1] as f64,
            SCREEN,
        )
    }

    fn demo_globe_projection() -> ScreenProjection {
        let camera = GlobeCamera {
            yaw_deg: DEMO_CENTER_LON,
            pitch_deg: DEMO_CENTER_LAT,
            ..GlobeCamera::default()
        };
        globe_projection(&camera)
    }

    /// 用给定图形集合构造一个文档。
    fn document_with(shapes: DemoShapes) -> PlotDocument {
        PlotDocument::new(shapes)
    }

    /// 构造一个白色点，方便在测试里快速拼装场景。
    fn point_at(lon: f64, lat: f64, size_px: f32) -> GeoPoint {
        GeoPoint {
            lon,
            lat,
            size_px,
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }

    /// 球面投影：视图轴落屏心、近点可见、背面点不可见。
    #[test]
    fn globe_projection_centres_the_view_axis_and_hides_the_far_side() {
        // 相机看向地心，因此该轴与地表的交点必须正好落在屏幕中心。
        let camera = GlobeCamera::default();
        let ellipsoid = Ellipsoid::WGS84;
        let projection = globe_projection(&camera);
        let eye = camera.eye_ecef(ellipsoid);
        let axis_hit = ellipsoid
            .ray_intersection(eye, [-eye[0], -eye[1], -eye[2]])
            .expect("axis ray hits the ellipsoid");
        let (lon, lat, _) = ellipsoid.to_geodetic(axis_hit);
        let center = projection
            .project_lonlat(lon, lat)
            .expect("axis point must project");
        assert!((center[0] - 800.0).abs() < 0.01, "x {}", center[0]);
        assert!((center[1] - 450.0).abs() < 0.01, "y {}", center[1]);

        // WGS84 下“星下点”与大地点会差几个像素：眼点位于测地法线上，而不是
        // 穿过该地表点的半径线上。
        let nadir = projection
            .project_lonlat(camera.yaw_deg, camera.pitch_deg)
            .expect("sub-camera point must project");
        assert!((nadir[0] - 800.0).abs() < 4.0, "x {}", nadir[0]);
        assert!((nadir[1] - 450.0).abs() < 4.0, "y {}", nadir[1]);

        // 星下点附近：东在屏幕右、北在屏幕上。
        let east = projection
            .project_lonlat(camera.yaw_deg + 2.0, camera.pitch_deg)
            .expect("east point must project");
        assert!(east[0] > nadir[0] + 5.0, "x {}", east[0]);
        assert!((east[1] - nadir[1]).abs() < 2.0, "y {}", east[1]);

        // 星下点可见，其对跖点（另一面，纬度取反）不可见。
        assert!(projection.surface_visible(camera.yaw_deg, camera.pitch_deg, 0.0));
        assert!(!projection.surface_visible(camera.yaw_deg + 180.0, -camera.pitch_deg, 0.0));
    }

    /// 球面像素反投影能还原经纬度，且屏幕向下对应南。
    #[test]
    fn globe_pixel_to_lonlat_inverts_the_projection() {
        let camera = GlobeCamera::default();
        let projection = globe_projection(&camera);
        for (lon, lat) in [(110.0, 25.0), (118.0, 30.0), (100.0, 10.0)] {
            let pixel = projection.project_lonlat(lon, lat).expect("project");
            let back = projection.pixel_to_lonlat(pixel).expect("unproject");
            assert!((back[0] - lon).abs() < 1.0e-3, "lon {lon} -> {}", back[0]);
            assert!((back[1] - lat).abs() < 1.0e-3, "lat {lat} -> {}", back[1]);
        }
        // 屏幕上方向下即向南。
        let anchor = projection.pixel_to_lonlat([800.0, 450.0]).expect("centre");
        let delta = projection
            .drag_delta_from(anchor, [800.0, 520.0])
            .expect("delta");
        assert!(delta[1] < 0.0, "dlat {}", delta[1]);
        assert!(delta[0].abs() < 1.0e-6, "dlon {}", delta[0]);
    }

    /// 点拾取使用 7 px 下限，但不会超过绘制半径（大标记按实际大小）。
    ///
    /// 两个断言分别覆盖“下限生效”和“下限不压过绘制尺寸”两条规则。
    #[test]
    fn point_pick_uses_a_seven_pixel_floor() {
        let projection = demo_globe_projection();
        let mut shapes = DemoShapes::empty();
        // 只画 2 px 的点，点击半径仍为 7 px。
        shapes
            .points
            .push(point_at(DEMO_CENTER_LON, DEMO_CENTER_LAT, 2.0));
        let document = document_with(shapes);
        let id = document.id_by_ordinal(0).expect("one point");

        let hit = pick(&document, &projection, [806.0, 450.0]).expect("inside the floor");
        assert_eq!(hit.id, id);
        assert_eq!(hit.kind, ShapeKind::Point);
        assert!(
            (hit.distance - 6.0).abs() < 1.0,
            "distance {}",
            hit.distance
        );
        // 8 px 已超出 7 px 半径。
        assert!(pick(&document, &projection, [808.0, 450.0]).is_none());

        // 30 px 的大标记按绘制半径（15 px）判定。
        let mut shapes = DemoShapes::empty();
        shapes
            .points
            .push(point_at(DEMO_CENTER_LON, DEMO_CENTER_LAT, 30.0));
        let document = document_with(shapes);
        assert!(pick(&document, &projection, [814.0, 450.0]).is_some());
        assert!(pick(&document, &projection, [816.0, 450.0]).is_none());
    }

    /// 折线拾取容差是半个线宽加 5 px，且线段之外不命中。
    ///
    /// 该用例同时验证 `segment_distance` 的端点裁剪：延伸到线段之外不会
    /// 凭空产生命中。
    #[test]
    fn line_pick_uses_half_width_plus_slop() {
        let projection = demo_globe_projection();
        let mut shapes = DemoShapes::empty();
        shapes.polylines.push(GeoPolyline {
            points: vec![
                [DEMO_CENTER_LON - 1.0, DEMO_CENTER_LAT],
                [DEMO_CENTER_LON + 1.0, DEMO_CENTER_LAT],
            ],
            width_px: 4.0,
            color: [1.0, 1.0, 1.0, 1.0],
        });
        let document = document_with(shapes);
        let id = document.id_by_ordinal(0).expect("one line");
        // 半宽 2 px + 5 px 容差 = 7 px。
        let hit = pick(&document, &projection, [800.0, 456.5]).expect("within slop");
        assert_eq!(hit.id, id);
        assert_eq!(hit.kind, ShapeKind::Polyline);
        assert!(
            (5.0..=7.0).contains(&hit.distance),
            "distance {}",
            hit.distance
        );
        assert!(pick(&document, &projection, [800.0, 458.0]).is_none());
        // 线段端点之外没有命中。
        assert!(pick(&document, &projection, [700.0, 450.0]).is_none());
    }

    /// 面拾取：内部距离为 0，边缘在容差带内命中、带外不命中。
    ///
    /// 容差带宽度是 `width_px / 2 + AREA_PICK_SLOP_PX`（这里 1 + 5 = 6 px），
    /// 因此 5 px 必中、12 px 必不中。
    #[test]
    fn area_pick_inside_and_near_the_edge() {
        let projection = demo_globe_projection();
        let mut shapes = DemoShapes::empty();
        // 以演示中心为中心的 1° x 1° 正方形。
        let ring: Vec<[f64; 2]> = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
            .iter()
            .map(|(dlon, dlat)| [DEMO_CENTER_LON + dlon, DEMO_CENTER_LAT + dlat])
            .collect();
        shapes.polygons.push(GeoPolygon {
            ring,
            fill: [1.0, 1.0, 1.0, 0.3],
            stroke: [1.0, 1.0, 1.0, 1.0],
            width_px: 2.0,
        });
        let document = document_with(shapes);
        let id = document.id_by_ordinal(0).expect("one polygon");

        let inside = pick(&document, &projection, [800.0, 450.0]).expect("inside");
        assert_eq!(inside.id, id);
        assert_eq!(inside.kind, ShapeKind::Polygon);
        assert_eq!(inside.distance, 0.0);

        // 1° 正方形的边距中心约 10.4 px，因此再往外 6 px 仍在 1 + 5 px
        // 容差带内。
        let edge = projection
            .project_lonlat(DEMO_CENTER_LON + 0.5, DEMO_CENTER_LAT)
            .expect("edge vertex");
        let just_outside = [edge[0] + 5.0, edge[1]];
        assert!(pick(&document, &projection, just_outside).is_some());
        let well_outside = [edge[0] + 12.0, edge[1]];
        assert!(pick(&document, &projection, well_outside).is_none());
    }

    /// 扇区拾取覆盖扇形楔块，但不覆盖圆心另一侧。
    ///
    /// 扇区的环是现场采样的（`sector_ring`），因此这里也在间接验证采样与
    /// 拾取的环构造一致。
    #[test]
    fn sector_pick_covers_the_wedge_but_not_the_opposite_side() {
        let projection = demo_globe_projection();
        let mut shapes = DemoShapes::empty();
        shapes.sectors.push(GeoSector {
            lon: DEMO_CENTER_LON,
            lat: DEMO_CENTER_LAT,
            radius_m: 250_000.0,
            start_deg: 30.0,
            end_deg: 120.0,
            fill: [1.0, 1.0, 1.0, 0.3],
            stroke: [1.0, 1.0, 1.0, 1.0],
            width_px: 2.0,
        });
        let document = document_with(shapes);
        // 圆心一定在扇形内（环包含圆心）。
        let inside = projection
            .project_lonlat(DEMO_CENTER_LON, DEMO_CENTER_LAT)
            .expect("centre");
        assert!(pick(&document, &projection, inside).is_some());

        // 圆心另一侧（60° 方向的反方向）应落在扇形之外。
        let (lon, lat) = geodetic_offset(
            Ellipsoid::WGS84,
            DEMO_CENTER_LON,
            DEMO_CENTER_LAT,
            -100_000.0,
            -60_000.0,
        );
        let outside = projection.project_lonlat(lon, lat).expect("outside point");
        assert!(pick(&document, &projection, outside).is_none());
    }

    /// 图层优先级：点 > 折线 > 多边形，依次删除上层后自然下滑。
    ///
    /// 删除操作走文档自身的编辑接口，顺带验证 `id_at` 在删除后仍能正确
    /// 映射到新的索引。
    #[test]
    fn priority_is_point_then_line_then_area() {
        let projection = demo_globe_projection();
        let center = [DEMO_CENTER_LON, DEMO_CENTER_LAT];
        let mut shapes = DemoShapes::empty();
        shapes.points.push(point_at(center[0], center[1], 6.0));
        shapes.polylines.push(GeoPolyline {
            points: vec![[center[0] - 1.0, center[1]], [center[0] + 1.0, center[1]]],
            width_px: 6.0,
            color: [1.0; 4],
        });
        shapes.polygons.push(GeoPolygon {
            ring: vec![
                [center[0] - 0.5, center[1] - 0.5],
                [center[0] + 0.5, center[1] - 0.5],
                [center[0] + 0.5, center[1] + 0.5],
                [center[0] - 0.5, center[1] + 0.5],
            ],
            fill: [1.0; 4],
            stroke: [1.0; 4],
            width_px: 2.0,
        });
        let document = document_with(shapes);
        let cursor = [800.0, 450.0];
        let hit = pick(&document, &projection, cursor).expect("point wins");
        assert_eq!(hit.kind, ShapeKind::Point);

        // 删掉点后点击落到线上，再删掉线则落到多边形上。
        let mut document = document.clone();
        document.select(document.id_by_ordinal(0));
        document.delete_selected().expect("point deleted");
        let hit = pick(&document, &projection, cursor).expect("line wins");
        assert_eq!(hit.kind, ShapeKind::Polyline);
        let mut document = document.clone();
        let line = document
            .id_by_ordinal(0)
            .expect("line is now the first shape");
        document.select(Some(line));
        document.delete_selected().expect("line deleted");
        let hit = pick(&document, &projection, cursor).expect("polygon wins");
        assert_eq!(hit.kind, ShapeKind::Polygon);
    }

    /// 地球背面的点在屏幕矩形内也不可拾取（只有遮挡测试能拦住它）。
    ///
    /// 这是球面拾取最容易出错的地方：投影仍然成功，若漏掉遮挡测试就会在
    /// 地球“透视”到背面并误点。
    #[test]
    fn far_side_points_are_not_pickable() {
        let camera = GlobeCamera::default();
        let projection = globe_projection(&camera);
        let mut shapes = DemoShapes::empty();
        // 靠近星下点的对跖点：它沿视线方向落在地球背面，投影仍会落在
        // 屏幕矩形内，因此只有遮挡测试是否决它的唯一手段。
        shapes
            .points
            .push(point_at(camera.yaw_deg + 175.0, 10.0, 40.0));
        let document = document_with(shapes);
        assert!(
            projection
                .project_lonlat(camera.yaw_deg + 175.0, 10.0)
                .is_some(),
            "the far point must project, otherwise this test proves nothing"
        );
        // 在整屏网格上扫一遍，任何位置都不应命中。
        for column in 0..16 {
            for row in 0..9 {
                let cursor = [column as f32 * 100.0 + 50.0, row as f32 * 100.0 + 50.0];
                assert!(
                    pick(&document, &projection, cursor).is_none(),
                    "far-side point picked at {cursor:?}"
                );
            }
        }

        // 同样条件下，近侧标记必须能够被拾取（证明上面的否定不是假象）。
        let mut shapes = DemoShapes::empty();
        shapes
            .points
            .push(point_at(camera.yaw_deg, camera.pitch_deg, 40.0));
        let document = document_with(shapes);
        let cursor = projection
            .project_lonlat(camera.yaw_deg, camera.pitch_deg)
            .expect("near point projects");
        assert!(pick(&document, &projection, cursor).is_some());
    }

    /// 选中状态通过重新着色实现，不额外增加绘制批次。
    ///
    /// 该用例间接约束了几何构建器：高亮不得新增批次，只能改写颜色与追加
    /// 少量轮廓顶点，否则“选中一个面”会让整帧的绘制调用翻倍。
    #[test]
    fn selection_restyles_geometry_without_extra_draws() {
        let shapes = DemoShapes::demo();
        let selected = ShapeRef::new(ShapeKind::Polygon, 0);
        let plain = PlotGeometry::from_shapes_selected(&shapes, None, Ellipsoid::WGS84);
        let highlighted =
            PlotGeometry::from_shapes_selected(&shapes, Some(selected), Ellipsoid::WGS84);
        // 未选中时保留作者颜色，选中后替换为高亮色。
        assert!(
            plain
                .fill
                .iter()
                .any(|vertex| vertex.color == shapes.polygons[0].fill)
        );
        assert!(
            highlighted
                .fill
                .iter()
                .any(|vertex| vertex.color == SELECT_FILL)
        );
        assert!(
            !highlighted
                .fill
                .iter()
                .any(|vertex| vertex.color == shapes.polygons[0].fill),
            "the selected fill must be restyled"
        );
        // 高亮多出一遍辉光与一遍清晰轮廓。
        assert!(highlighted.lines.len() > plain.lines.len());
        // 选择面不影响点。
        assert_eq!(highlighted.points.len(), plain.points.len());
    }

    /// 选中的点会多出一个光晕实例，且两层都比作者尺寸大。
    #[test]
    fn selected_point_gains_a_halo_instance() {
        let mut shapes = DemoShapes::empty();
        shapes
            .points
            .push(point_at(DEMO_CENTER_LON, DEMO_CENTER_LAT, 8.0));
        let plain = PlotGeometry::from_shapes_selected(&shapes, None, Ellipsoid::WGS84);
        let highlighted = PlotGeometry::from_shapes_selected(
            &shapes,
            Some(ShapeRef::new(ShapeKind::Point, 0)),
            Ellipsoid::WGS84,
        );
        assert_eq!(plain.points.len(), 1);
        assert_eq!(highlighted.points.len(), 2);
        // 先光晕后主体，两者都比作者标记更大。
        assert!(highlighted.points[0].center[3] > highlighted.points[1].center[3]);
        assert!(highlighted.points[1].center[3] > 8.0);
        assert_eq!(highlighted.points[1].color, SELECT_POINT);
    }
}
