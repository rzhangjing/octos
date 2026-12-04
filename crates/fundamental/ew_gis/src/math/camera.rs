//! 相机。所有世界坐标都用 `f64` 计算，只有最终"相对渲染原点"的位置才降为
//! `f32` 交给 GPU。
//!
//! 平面相机是一台窄视场透视相机，位于渲染空间里的 `(0, 0, height)`；该渲染
//! 空间的原点是相机正下方的地面点，因此坐标数值很小，`f32` 精度充足。
//!
//! 地球相机绕 WGS84 椭球运行。它的视点、目标点与 view-projection 矩阵都是
//! `f64` 的 ECEF 值；只有 `proj * view` 乘积形成之后才转换一次 `f32`，这样
//! GPU 永远不会看到"约 6.4e6 米的视图平移"与"很小的近平面距离"同时出现，
//! 从而避免深度精度崩塌。
//!
//! 两个相机的所有输入方法（缩放、拖拽、平移）都在返回前把状态钳制回合法范围，
//! 因此调用方可以无条件使用 `height`/`distance` 而不必自己检查边界。

use glam::{DMat4, DVec3, DVec4, Mat4, Vec3};

use crate::math::geo::{EARTH_RADIUS, Ellipsoid};

/// 角度转弧度的因子。相机所有对外接口都用度，内部三角函数一律用弧度。
const DEG_TO_RAD: f64 = std::f64::consts::PI / 180.0;

/// 视点距椭球面的最低高度（米）。
///
/// 在该高度上 z=16 的 LOD 层级仍可到达；`f32` 顶点位置的量化误差约 0.5 米，
/// 在 1080p 下远小于一个像素。再降低就会开始看到 ECEF 坐标的抖动。
pub const GLOBE_MIN_ALTITUDE: f64 = 2_000.0;
/// 距地心的最远轨道距离（米），即 8 倍长半轴。
///
/// 再远地球只剩几十像素，且远平面需要继续拉大，因此作为缩放下限的对称量。
pub const GLOBE_MAX_DISTANCE: f64 = EARTH_RADIUS * 8.0;

/// 2D 视点最低高度（米），与地球共用的 z=16 下限对齐。
///
/// 平面相机在 20 km 高度时一块 z=16 瓦片已接近全屏，再近就只剩单块瓦片，
/// 缩放会失去信息量。
pub const PLANE_MIN_HEIGHT: f64 = 20_000.0;
/// 2D 视点高度的绝对上限（米）。
///
/// 实际生效的缩小上限依赖视口：`PlaneCamera::max_height` 把可见经度跨度限制在
/// 360° 以内。这个常量只兜底"视口比宽还窄"的极端情况——那种视口要装下整个
/// 世界需要比这更高的视点。
pub const PLANE_MAX_HEIGHT: f64 = 80_000_000.0;

/// 使视点高度放大 `e` 倍所需的竖直拖拽距离（像素）。
///
/// 因此 900 px 的拖拽约对应 15 倍高度变化；这个手感与滚轮缩放一致，又不会
/// 像滚轮那样一碰就跳。
pub const HEIGHT_DRAG_E_FOLD_PX: f64 = 320.0;

/// 2D 下每格滚轮的 e 折高度变化：一格把视点高度乘以 `exp(-0.08)`，约 8%。
///
/// 故意取得很小——带刻度的滚轮一次滑动会触发多行，而查看器会在
/// `ZOOM_GLIDE_SECONDS` 内平滑过渡到目标高度；步长再大就会让人感觉是"跳变"。
pub const PLANE_WHEEL_E_FOLD: f64 = 0.08;
/// 3D 下每格滚轮的 e 折高度变化：一格把视点高度（`distance − R`）乘以
/// `exp(-0.09)`，约 8.6%。
///
/// 这里缩放的是**高度**而不是轨道距离，因为距离里含着地球半径：若按距离做
/// 固定比例，每次都会额外增加约 `R · fold`（≈380 km），在地面附近点一下就会
/// 直接跳到轨道高度。
pub const GLOBE_WHEEL_E_FOLD: f64 = 0.09;

/// 默认高度下，每像素拖拽让地球转过的度数。
///
/// 只作为脚本化测试与 1:1 回退路径假定的基准值保留：实际速率来自
/// [`GlobeCamera::orbit_degrees_per_pixel`]，它会随视点高度变化，从而始终让
/// 光标抓住的地面点跟手。
pub const GLOBE_ORBIT_DEG_PER_PIXEL: f64 = 0.11;

/// 显示的纬度极限（度）。2D 平面恰好展示 `[-90, 90]` 范围：相机中心被钳制，
/// 使可见跨度不会越过极点；极区由世界底图填充，因为 Mercator 瓦片覆盖不到那里。
///
/// 注意钳制的是"可见范围"而不是"中心"：在 Zoom 到整个世界时，中心会被强制
/// 移到赤道（见 `clamp_center`）。
pub const PLANE_LAT_LIMIT: f64 = 90.0;

/// 2D 平面相机：以相机正下方地面点为原点的窄视场透视相机。
///
/// 之所以用"相机脚下的地面点"而不是"世界原点"作为渲染原点：世界原点在等距圆柱
/// 映射下对应 (0°, 0°)，离任何真实视图都可能有一万公里，`f32` 在那里只有几十米
/// 分辨率。把原点搬到相机脚下之后，坐标量级是"可见范围"，`f32` 的精度足够。
///
/// 不变量：`height` 位于 `[PLANE_MIN_HEIGHT, max_height(aspect)]`，`center_lon`
/// 位于 `[-180, 180)`，`center_lat` 使得可见跨度不越过极点。这些约束由各
/// 变更方法在返回前统一调用 `clamp_center` / `clamp_height` 维持，外部代码
/// 直接读字段是安全的。
#[derive(Clone, Debug)]
pub struct PlaneCamera {
    /// 视图中心经度（度），值域 `[-180, 180)`。
    pub center_lon: f64,
    /// 视图中心纬度（度），被钳制以保证可见纬度范围落在两极之内。
    pub center_lat: f64,
    /// 视点相对 z=0 平面的高度（米）。
    pub height: f64,
    /// 竖直视场角（度）。默认 30°，窄视场让远处瓦片的透视变形接近正交。
    pub fov_y_deg: f64,
    /// 近平面距离（米）。平面场景在 z≈0 附近有几何，因此比地球路径小得多。
    pub near: f32,
    /// 远平面距离（米）。要容纳整个世界对角线，故取 2e8 米。
    pub far: f32,
}

impl Default for PlaneCamera {
    /// 默认视角：中国东部上空 9 000 km，30° 竖直视场。
    ///
    /// 这个高度下可见范围约 21.7° 纬度（见 `latitude_half_span_deg`），既能看到
    /// 区域轮廓，又不至于让瓦片数量超过图集预算。
    fn default() -> Self {
        Self {
            center_lon: 120.0,
            center_lat: 30.0,
            height: 9_000_000.0,
            fov_y_deg: 30.0,
            near: 500.0,
            far: 200_000_000.0,
        }
    }
}

impl PlaneCamera {
    /// 把视图钳制回世界范围。
    ///
    /// 中心经度通过 `rem_euclid` 回绕到 `[-180, 180)`，因此地图可以向东/向西
    /// 无限平移而不会撞墙；中心纬度则按"可见跨度"钳制：`limit = 90 − 半跨度`，
    /// 使可见范围始终落在 `[-90, 90]` 之内。当整个世界都装得下时
    /// （`limit` 变为 0），中心被强制到赤道，避免露出地图外的空白。
    pub fn clamp_center(&mut self) {
        self.center_lon = (self.center_lon + 180.0).rem_euclid(360.0) - 180.0;
        let half_lat = self.latitude_half_span_deg();
        let limit = (PLANE_LAT_LIMIT - half_lat).max(0.0);
        self.center_lat = self.center_lat.clamp(-limit, limit);
    }

    /// 可见纬度跨度的一半（度）。
    ///
    /// 由"半高 = height·tan(fov/2)"换算成米，再除以地球半径变成角度；这是
    /// 平面近似（等距圆柱），在区域尺度上与真实投影一致。
    pub fn latitude_half_span_deg(&self) -> f64 {
        let half_y_m = self.height * (self.fov_y_deg * DEG_TO_RAD * 0.5).tan();
        half_y_m / EARTH_RADIUS * (1.0 / DEG_TO_RAD)
    }

    /// 处理滚轮缩放（不锚定光标）：`line_delta` 为正表示向上滚（拉近）。
    ///
    /// 高度按 `exp(-line_delta · PLANE_WHEEL_E_FOLD)` 指数缩放，再钳制到
    /// `[PLANE_MIN_HEIGHT, PLANE_MAX_HEIGHT]`。缩小会加宽可见跨度，所以必须
    /// 重新执行 `clamp_center`，否则视图可能越过极点。
    pub fn zoom_wheel(&mut self, line_delta: f32) {
        // 向上滚 -> 高度更小 -> 视图更近。每格步长很小，因为查看器会在若干帧
        // 内缓动到目标高度，而不是在事件里一次到位。 The per-line step is
        let factor = (-line_delta as f64 * PLANE_WHEEL_E_FOLD).exp();
        self.height = (self.height * factor).clamp(PLANE_MIN_HEIGHT, PLANE_MAX_HEIGHT);
        // 缩小会加宽可见跨度，因此必须重新执行纬度钳制，否则视图可能越过极点。
        self.clamp_center();
    }

    /// 中键拖拽控制高度：`dy` 是指针位移（像素），向下为正。
    ///
    /// 向下拖把地面拉向观察者（缩小），向上拖则下降（放大）。高度按指数缩放，
    /// 因此 20 km 与 20 000 km 处的手感相同。`dy` 非有限值或为 0 时直接返回，
    /// 防止 NaN 污染相机状态。
    pub fn drag_height(&mut self, dy: f64) {
        if !dy.is_finite() || dy == 0.0 {
            return;
        }
        // 指数缩放：拖拽距离除以 e 折距离后取 exp，因此每 320 px 高度变化 e 倍。
        let factor = (dy / HEIGHT_DRAG_E_FOLD_PX).exp();
        self.height = (self.height * factor).clamp(PLANE_MIN_HEIGHT, PLANE_MAX_HEIGHT);
        // 高度变了，可见跨度也变了，中心钳制必须跟上。
        self.clamp_center();
    }

    /// 按屏幕像素平移：向右拖地图等于相机向西移动。
    ///
    /// 用当前高度下的"米/像素"把像素位移换算成球面角度偏移；经度与纬度各自
    /// 除以 `R·DEG_TO_RAD`，再交给 `clamp_center` 回绕与钳制。
    pub fn pan_pixels(&mut self, dx: f64, dy: f64, viewport_height: f64) {
        // 先把像素位移换算成米（用当前高度的地面分辨率），再除以弧长得到角度。
        let mpp = self.meters_per_pixel(viewport_height);
        let dlon = dx * mpp / (EARTH_RADIUS * DEG_TO_RAD);
        let dlat = dy * mpp / (EARTH_RADIUS * DEG_TO_RAD);
        self.center_lon -= dlon;
        self.center_lat += dlat;
        self.clamp_center();
    }

    /// 当前高度下每个屏幕像素对应多少米（地面分辨率）。
    ///
    /// `2·height·tan(fov/2) / viewport_height`：可见高度（米）除以像素高度。
    /// `viewport_height` 为 0 时按 1 处理，避免除零。
    pub fn meters_per_pixel(&self, viewport_height: f64) -> f64 {
        2.0 * self.height * (self.fov_y_deg * DEG_TO_RAD * 0.5).tan() / viewport_height.max(1.0)
    }

    /// 可见范围的半宽与半高（米），顺序为 `(half_x, half_y)`。
    ///
    /// 半高由竖直视场决定，半宽再乘宽高比；`aspect` 下限取 0.01，防止极小
    /// 窗口让半宽退化为 0。
    pub fn half_extent(&self, aspect: f64) -> (f64, f64) {
        let half_y = self.height * (self.fov_y_deg * DEG_TO_RAD * 0.5).tan();
        (half_y * aspect.max(0.01), half_y)
    }

    /// 使可见宽度恰好等于一个完整世界的最大视点高度。
    ///
    /// 可见半宽是 `height · tan(fov/2) · aspect`，要装下 360° 经度需要的半宽是
    /// `π·EARTH_RADIUS`，由此解出给定宽高比下的上限。超过它就会看到不止一个
    /// 世界，两侧出现空白。`PLANE_MAX_HEIGHT` 仍然是绝对安全上限，因此"比宽
    /// 还窄"的视口会停在不到 360° 的位置，而不是无限升高。
    pub fn max_height(&self, aspect: f64) -> f64 {
        let half_width_per_height = (self.fov_y_deg * DEG_TO_RAD * 0.5).tan() * aspect.max(0.01);
        (std::f64::consts::PI * EARTH_RADIUS / half_width_per_height).min(PLANE_MAX_HEIGHT)
    }

    /// 把高度钳制到与视口相关的缩小上限，然后重新执行中心钳制——因为可见
    /// 跨度依赖高度，高度变化后中心也必须跟着调整。
    pub fn clamp_height(&mut self, aspect: f64) {
        self.height = self.height.clamp(PLANE_MIN_HEIGHT, self.max_height(aspect));
        self.clamp_center();
    }

    /// 屏幕像素对应的世界点，用平面米制坐标（`x` 向东、`y` 向北）表示的
    /// 绝对坐标。
    ///
    /// 之所以是"绝对"坐标：它由中心经纬度乘以半径得到，不随渲染原点移动。
    /// 因此一次"保持光标下点不动"的缩放前后，该值在子午线接缝处最多相差一个
    /// 周长（经度回绕），这也是调用方比较锚点时用 1 米容差的原因。
    pub fn world_point_at(&self, cursor: [f64; 2], screen: [f64; 2]) -> [f64; 2] {
        let mpp = self.meters_per_pixel(screen[1]);
        // 中心点的绝对坐标，加上光标相对屏幕中心的像素偏移（换算成米）。
        // y 取负是因为屏幕 y 向下、世界 y 向北。
        [
            self.center_lon * DEG_TO_RAD * EARTH_RADIUS + (cursor[0] - screen[0] * 0.5) * mpp,
            self.center_lat * DEG_TO_RAD * EARTH_RADIUS - (cursor[1] - screen[1] * 0.5) * mpp,
        ]
    }

    /// 在当前高度下把 `anchor`（绝对平面米制坐标）重新放回 `cursor` 之下。
    ///
    /// 查看器在滚轮缩放缓动的每一帧都会调用它，因此整个滑动过程中地理内容
    /// 始终停在指针下方。这是 `world_point_at` 的解析逆运算，无迭代。
    pub fn recenter_on(&mut self, anchor: [f64; 2], cursor: [f64; 2], screen: [f64; 2]) {
        let mpp = self.meters_per_pixel(screen[1]);
        self.center_lon =
            (anchor[0] - (cursor[0] - screen[0] * 0.5) * mpp) / (DEG_TO_RAD * EARTH_RADIUS);
        self.center_lat =
            (anchor[1] + (cursor[1] - screen[1] * 0.5) * mpp) / (DEG_TO_RAD * EARTH_RADIUS);
        self.clamp_center();
    }

    /// 锚定在 `cursor` 的滚轮缩放：缩放过程中指针下方的地理点保持不动，因此
    /// 放大是"从光标处推开"，而不是从窗口中心推开。
    ///
    /// 步骤：记录锚点绝对坐标 → 改变高度 → 按视口钳制高度 → 重新对准锚点。
    pub fn zoom_wheel_at(&mut self, lines: f32, cursor: [f64; 2], screen: [f64; 2], aspect: f64) {
        let anchor = self.world_point_at(cursor, screen);
        self.zoom_wheel(lines);
        self.clamp_height(aspect);
        self.recenter_on(anchor, cursor, screen);
    }

    /// 相机在局部渲染空间中的位置（米）。
    ///
    /// 渲染空间原点就在相机脚下，所以 x/y 恒为 0，只有高度进入 z；这也是
    /// 平面路径不会出现精度问题的原因。
    pub fn eye(&self) -> [f32; 3] {
        [0.0, 0.0, self.height as f32]
    }

    /// 计算平面的 view-projection 矩阵。
    ///
    /// 视图矩阵朝下看（`look_at_rh` 的 up 为 +Y，即北），投影是标准右手
    /// 透视，深度范围为 wgpu 的 `[0, 1]`。所有中间量都是 `f32`，因为坐标本身
    /// 已经足够小；`aspect` 同样有 0.01 下限。
    pub fn view_proj(&self, aspect: f64) -> Mat4 {
        // 视点在原点正上方，看向原点，up 取 +Y（北）。
        let eye = Vec3::new(0.0, 0.0, self.height as f32);
        let view = Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Y);
        let proj = Mat4::perspective_rh(
            (self.fov_y_deg as f32).to_radians(),
            aspect.max(0.01) as f32,
            self.near,
            self.far,
        );
        proj * view
    }

    /// 当前高度对应的目标瓦片层级，交给瓦片系统决定请求哪一级。
    pub fn target_zoom(&self, viewport_height: f64) -> u32 {
        crate::math::geo::zoom_for_height(self.height, viewport_height, self.fov_y_deg)
    }
}

/// 一帧解算完成的地球相机：`f64` 的 ECEF 视点与 view-projection，外加
/// uniform 缓冲所需的 `f32` 裁剪空间矩阵。
///
/// 它是 `GlobeCamera` 的"求值结果"：相机状态（角度/距离）到矩阵的换算涉及
/// 三角函数与两个矩阵相乘，每帧只应做一次，几何与剔除共用同一份结果。
#[derive(Clone, Debug)]
pub struct GlobeView {
    /// 视点的 ECEF 坐标（米），`f64`，用于拾取与地平线测试。
    pub eye: [f64; 3],
    /// 视点相对渲染原点的位置；`f64` 供 CPU 侧使用，同时保留 `f32` 版本给
    /// 片元着色器计算视线向量。地球路径里渲染原点就是地心，因此两者数值相同。
    pub eye_relative: [f32; 3],
    /// `proj * view` 的 `f64` 乘积，尚未降精度。
    pub view_proj: DMat4,
}

impl GlobeView {
    /// 供 GPU uniform 使用的 `f32` view-projection。
    ///
    /// `f64` 乘积只在**这里**舍入一次；顶点着色器直接用该矩阵变换 ECEF 顶点，
    /// 绝不在 `f32` 下做"巨大 ECEF 值"的逐顶点减法，否则近平面附近会有米级
    /// 抖动。
    pub fn view_proj_f32(&self) -> Mat4 {
        let cols = self.view_proj.to_cols_array().map(|value| value as f32);
        Mat4::from_cols_array(&cols)
    }

    /// 视点的 `DVec3` 形式，便于与 `DVec3` 数学函数配合（剔除测试用）。
    pub fn eye_vec3(&self) -> DVec3 {
        DVec3::from_array(self.eye)
    }

    /// 与网格顶点处于同一 ECEF 空间的视锥平面，用于保守剔除。
    pub fn frustum(&self) -> Frustum {
        Frustum::from_view_proj(self.view_proj)
    }
}

/// 地球轨道相机：绕 WGS84 椭球旋转，始终看向地心。
///
/// 用"星下点经纬度 + 距离"而不是一个自由四元数：轨道相机只有两个旋转自由度，
/// 这样表示既不可能产生翻滚，也让"把某点对到光标下"变成两维牛顿迭代。
///
/// 相机姿态只用两个角度描述（星下点经纬度），因此不存在"翻滚"自由度，也不会
/// 与地轴对齐发生万向节死锁。不变量：`pitch_deg` 位于 `[-85, 85]`（避免极点处
/// 的 up 向量退化），`distance` 位于
/// `[EARTH_RADIUS + GLOBE_MIN_ALTITUDE, GLOBE_MAX_DISTANCE]`。
#[derive(Clone, Debug)]
pub struct GlobeCamera {
    /// 星下点经度（度），即视图中心的经度。
    pub yaw_deg: f64,
    /// 星下点纬度（度）。
    pub pitch_deg: f64,
    /// 视点到地心的距离（米）。注意不是高度：高度见 `altitude()`。
    pub distance: f64,
    /// 竖直视场角（度）。默认 42°，比平面相机宽，便于看到地球的弧面。
    pub fov_y_deg: f64,
}

impl Default for GlobeCamera {
    /// 默认轨道视角：东经 110°、北纬 25°，轨道半径 3.2 R。
    ///
    /// 该高度下每像素约 0.11°（见 `orbit_degrees_per_pixel`），能完整看到地球
    /// 圆面又保留足够的地形细节。
    fn default() -> Self {
        Self {
            yaw_deg: 110.0,
            pitch_deg: 25.0,
            distance: EARTH_RADIUS * 3.2,
            fov_y_deg: 42.0,
        }
    }
}

impl GlobeCamera {
    /// 按平面相机的位置与缩放建立轨道相机。
    ///
    /// 视点高度 1:1 搬过来（只在轨道限制范围内钳制），因此 2D → 3D → 2D 往返
    /// 会保持原来的缩放级别，而不会像旧版那样每次切换都乘上 1.5 倍的"尺度感"
    /// 系数，导致来回切换时缩放不断漂移。纬度被钳制到 ±80°，给轨道姿态留出
    /// 余量（相机自身的极限是 ±85°）。
    pub fn from_plane(plane: &PlaneCamera) -> Self {
        Self {
            yaw_deg: plane.center_lon,
            pitch_deg: plane.center_lat.clamp(-80.0, 80.0),
            distance: (EARTH_RADIUS + plane.height)
                .clamp(EARTH_RADIUS + GLOBE_MIN_ALTITUDE, GLOBE_MAX_DISTANCE),
            ..Default::default()
        }
    }

    /// 把平面相机移到当前轨道的方向与高度上。
    ///
    /// 是 [`Self::from_plane`] 在轨道限制范围内的逆运算：高度由
    /// `distance − R` 得到，并钳制到平面自己的缩放范围（而不是更窄的范围），
    /// 因此来回切换不会产生累积漂移。
    pub fn apply_to_plane(&self, plane: &mut PlaneCamera) {
        plane.center_lon = self.yaw_deg;
        plane.center_lat = self.pitch_deg;
        plane.height = (self.distance - EARTH_RADIUS).clamp(PLANE_MIN_HEIGHT, PLANE_MAX_HEIGHT);
        plane.clamp_center();
    }

    /// 视图需要转过多少度，才能让抓住的地面点正好移动一个像素。
    ///
    /// 离相机最近的地面点距视点 `distance − R`，投影焦距为
    /// `f = (h/2)/tan(fov/2)`，因此光标移动一个像素对应
    /// `(distance − R) / (R · f)` 弧度的旋转。
    ///
    /// 固定速率无法跟手：默认 2.2 R 高度下正确速率约 0.11°/px，而 0.2 R 时只有
    /// 约 0.01°/px；用常数会让低空时"拖不动"、高空时"太滑"。
    ///
    /// 结果被钳制到 `[0.01, 0.30]`：靠近地面时 1:1 速率会趋近于 0，而分母里的
    /// `focal_px` 在极小窗口下也可能退化，钳制保证速率始终有限且可用。
    pub fn orbit_degrees_per_pixel(&self, viewport_height: f64) -> f64 {
        let half_height = (viewport_height.max(1.0)) * 0.5;
        let focal_px = half_height / (self.fov_y_deg.to_radians() * 0.5).tan();
        let depth = (self.distance - EARTH_RADIUS).max(EARTH_RADIUS * 0.02);
        (depth / (EARTH_RADIUS * focal_px))
            .to_degrees()
            .clamp(0.01, 0.30)
    }

    /// 按像素拖拽旋转轨道：`dx` 增大向右拖，`dy` 增大向下拖。
    ///
    /// 经度用 `rem_euclid` 回绕到 `[0, 360)` 后再折算到 `[-180, 180)`，因此
    /// 可以无限绕地球旋转；纬度钳制在 ±85°，避免在极点处 up 向量与视线平行
    /// 造成矩阵退化。
    pub fn orbit_pixels(&mut self, dx: f64, dy: f64, viewport_height: f64) {
        let rate = self.orbit_degrees_per_pixel(viewport_height);
        self.yaw_deg = (self.yaw_deg - dx * rate).rem_euclid(360.0);
        if self.yaw_deg > 180.0 {
            self.yaw_deg -= 360.0;
        }
        self.pitch_deg = (self.pitch_deg + dy * rate).clamp(-85.0, 85.0);
    }

    /// 每格滚轮按 [`GLOBE_WHEEL_E_FOLD`] 改变**高度**（不是轨道距离）。
    ///
    /// 缩放高度而不是轨道距离，才能让每一格的手感成比例：距离里包含地球半径，
    /// 对距离做固定比例每次都会额外加上约 `R · fold` ≈ 380 km，在地面附近点
    /// 一下就会直接跳到轨道。结果再钳制到
    /// `[R + GLOBE_MIN_ALTITUDE, GLOBE_MAX_DISTANCE]`。
    pub fn zoom_wheel(&mut self, line_delta: f32) {
        let factor = (-line_delta as f64 * GLOBE_WHEEL_E_FOLD).exp();
        let altitude = self.altitude() * factor;
        self.distance =
            (EARTH_RADIUS + altitude).clamp(EARTH_RADIUS + GLOBE_MIN_ALTITUDE, GLOBE_MAX_DISTANCE);
    }

    /// 锚定在某个像素上的滚轮缩放：指针下方的地表点在缩放后仍停在指针下方，
    /// 与 Cesium 3D 的 `zoomEventTypes` 行为一致。
    ///
    /// 只绕视线轴缩放会让目标点滑向窗口中心，用户会把这种现象描述为"缩放
    /// 不认鼠标"。这里因此先拾取锚点、改变高度，再用迭代把锚点重新对准光标。
    ///
    /// 之所以要迭代：像素到角度的比率随纬度变化，也随正在改变的距离变化，
    /// 没有可用的解析解。
    pub fn zoom_wheel_at(
        &mut self,
        line_delta: f32,
        cursor: [f64; 2],
        screen: [f64; 2],
        aspect: f64,
        ellipsoid: Ellipsoid,
    ) {
        let anchor = self.surface_point_at(cursor, screen, aspect, ellipsoid);
        self.zoom_wheel(line_delta);
        let Some(anchor) = anchor else {
            // 指针没有落在地球上（指向边缘上方的太空）：没有可固定的地表点，
            // 此时退化为纯轴向缩放才是正确的。
            return;
        };
        self.recenter_on(anchor, cursor, screen, aspect, ellipsoid);
    }

    /// 通过旋转轨道把 `anchor`（ECEF 米）重新放回 `cursor` 之下。
    ///
    /// 查看器在滚轮缩放缓动的每一帧都会调用它，因此整个滑动过程中锚点始终停在
    /// 指针下方。求解失败时静默放弃（姿态保持不变），见 `try_recenter_on`。
    pub fn recenter_on(
        &mut self,
        anchor: [f64; 3],
        cursor: [f64; 2],
        screen: [f64; 2],
        aspect: f64,
        ellipsoid: Ellipsoid,
    ) {
        let _ = self.try_recenter_on(anchor, cursor, screen, aspect, ellipsoid);
    }

    /// [`Self::recenter_on`] 的带返回值版本：报告锚点是否真的落到了光标下方。
    ///
    /// 拖拽用 `false` 分支回退到增量旋转，而不是在抓取点离开可见圆面时把视图
    /// 冻住。三种结局：第一次对齐成功；先直指锚点再对齐成功；两次都不收敛则
    /// 恢复原姿态并返回 `false`。
    pub fn try_recenter_on(
        &mut self,
        anchor: [f64; 3],
        cursor: [f64; 2],
        screen: [f64; 2],
        aspect: f64,
        ellipsoid: Ellipsoid,
    ) -> bool {
        let saved = (self.yaw_deg, self.pitch_deg);
        if self.align_anchor(anchor, cursor, screen, aspect, ellipsoid) {
            return true;
        }
        // 一次大幅滚轮可能把锚点甩到几百像素之外，超出了阻尼牛顿法的收敛域。
        // 先把视线直接对准锚点，后续修正就只剩下光标偏移那一小段。
        let (anchor_lon, anchor_lat, _anchor_height) = ellipsoid.to_geodetic(anchor);
        self.yaw_deg = anchor_lon;
        self.pitch_deg = anchor_lat.clamp(-85.0, 85.0);
        if self.align_anchor(anchor, cursor, screen, aspect, ellipsoid) {
            return true;
        }
        // 两个收敛域都没成功（例如锚点落在了纬度限制之外）。保留新的距离，但把
        // 朝向恢复原状：半解出的姿态会表现为地球横向跳动，而这正是锚定缩放要
        // 避免的现象。
        self.yaw_deg = saved.0;
        self.pitch_deg = saved.1;
        false
    }

    /// 旋转轨道直到 `anchor` 投影到 `cursor` 上，误差在四分之一个像素以内。
    /// 迭代不收敛时返回 `false`。
    ///
    /// 这里对两个轨道角做牛顿迭代，直接用投影本身当误差函数：像素到角度的比率
    /// 并非常数（在边缘附近急剧增大），用解析的"每像素 FOV"步长会在那里振荡。
    /// 步长还要乘阻尼系数，因为当锚点离视点很近、投影强非线性时，完整牛顿步
    /// 会过冲。
    ///
    /// 每次迭代用 0.05° 的差分求 2×2 雅可比矩阵；行列式过小（两轴退化）或
    /// 投影落到视点背后时立即放弃。最多 24 次迭代，单步限幅 ±5°。
    fn align_anchor(
        &mut self,
        anchor: [f64; 3],
        cursor: [f64; 2],
        screen: [f64; 2],
        aspect: f64,
        ellipsoid: Ellipsoid,
    ) -> bool {
        // 阻尼系数：0.7 在"收敛快"与"不过冲"之间取了折中，实测 3~5 次迭代
        // 即可把误差压到 0.25 px 以内。
        const DAMPING: f64 = 0.7;
        for _ in 0..24 {
            let Some(pixel) = self.project_point(anchor, aspect, screen, ellipsoid) else {
                return false;
            };
            let error_x = pixel[0] - cursor[0];
            let error_y = pixel[1] - cursor[1];
            if error_x.abs() < 0.25 && error_y.abs() < 0.25 {
                return true;
            }
            // 差分步长（度）：取 0.05° 既能压住浮点噪声，又小到足以当作
            // 局部导数。分别扰动 yaw 与 pitch 得到雅可比的两列。
            let step = 0.05;
            let (yaw, pitch) = (self.yaw_deg, self.pitch_deg);
            self.yaw_deg = yaw + step;
            let shifted_yaw = self.project_point(anchor, aspect, screen, ellipsoid);
            self.yaw_deg = yaw;
            self.pitch_deg = pitch + step;
            let shifted_pitch = self.project_point(anchor, aspect, screen, ellipsoid);
            self.yaw_deg = yaw;
            self.pitch_deg = pitch;
            let (Some(shifted_yaw), Some(shifted_pitch)) = (shifted_yaw, shifted_pitch) else {
                return false;
            };
            let j11 = (shifted_yaw[0] - pixel[0]) / step;
            let j21 = (shifted_yaw[1] - pixel[1]) / step;
            let j12 = (shifted_pitch[0] - pixel[0]) / step;
            let j22 = (shifted_pitch[1] - pixel[1]) / step;
            // 雅可比行列式接近 0 意味着两个自由度在当前姿态下几乎无法区分
            // （例如锚点正好在地心方向），此时不猜，直接失败交由调用方回退。
            let det = j11 * j22 - j12 * j21;
            if det.abs() < 1.0e-9 {
                return false;
            }
            let yaw_step = DAMPING * (-j22 * error_x + j12 * error_y) / det;
            let pitch_step = DAMPING * (j21 * error_x - j11 * error_y) / det;
            self.yaw_deg = (yaw + yaw_step.clamp(-5.0, 5.0)).rem_euclid(360.0);
            if self.yaw_deg > 180.0 {
                self.yaw_deg -= 360.0;
            }
            self.pitch_deg = (pitch + pitch_step.clamp(-5.0, 5.0)).clamp(-85.0, 85.0);
        }
        false
    }

    /// ECEF 点在该相机下的像素位置；点位于视点背后时返回 `None`。
    ///
    /// `w <= 1e-9` 即判定为"背后或退化"，因为裁剪空间的 w 就是视空间深度。
    /// 屏幕坐标以左上角为原点、y 向下（与窗口系统一致）。
    pub fn project_point(
        &self,
        point: [f64; 3],
        aspect: f64,
        screen: [f64; 2],
        ellipsoid: Ellipsoid,
    ) -> Option<[f64; 2]> {
        let clip =
            self.view(aspect, ellipsoid).view_proj * DVec4::new(point[0], point[1], point[2], 1.0);
        if clip.w <= 1.0e-9 {
            return None;
        }
        Some([
            (clip.x / clip.w * 0.5 + 0.5) * screen[0],
            (0.5 - clip.y / clip.w * 0.5) * screen[1],
        ])
    }

    /// 像素下方椭球面上的 ECEF 点（拾取）。
    ///
    /// 做法是反投影：把像素换算成 NDC，用 view-projection 的逆矩阵取近/远两点
    /// 得到射线，再与椭球求交。`w` 接近 0（点在相机平面上）或射线退化时跳过，
    /// 指针指向太空时返回 `None`。
    pub fn surface_point_at(
        &self,
        cursor: [f64; 2],
        screen: [f64; 2],
        aspect: f64,
        ellipsoid: Ellipsoid,
    ) -> Option<[f64; 3]> {
        let inverse = self.view(aspect, ellipsoid).view_proj.inverse();
        let ndc = [
            cursor[0] / screen[0].max(1.0) * 2.0 - 1.0,
            1.0 - cursor[1] / screen[1].max(1.0) * 2.0,
        ];
        let near = inverse * DVec4::new(ndc[0], ndc[1], 0.0, 1.0);
        let far = inverse * DVec4::new(ndc[0], ndc[1], 1.0, 1.0);
        if near.w.abs() < 1.0e-12 || far.w.abs() < 1.0e-12 {
            return None;
        }
        let origin = near.truncate() / near.w;
        let target = far.truncate() / far.w;
        let direction = (target - origin).normalize_or_zero();
        if direction.length_squared() < 0.5 {
            return None;
        }
        ellipsoid.ray_intersection(origin.to_array(), direction.to_array())
    }

    /// 中键拖拽控制高度：`dy` 是指针位移（像素），向下为正。
    ///
    /// 向下拖升高（缩小），向上拖下降。高度按指数缩放，因此贴近地面与在最外
    /// 轨道极限处的手感一致。`dy` 非有限或为 0 时直接返回，避免 NaN 进入距离。
    pub fn drag_height(&mut self, dy: f64) {
        if !dy.is_finite() || dy == 0.0 {
            return;
        }
        let altitude = self.altitude().max(GLOBE_MIN_ALTITUDE);
        let factor = (dy / HEIGHT_DRAG_E_FOLD_PX).exp();
        let altitude = (altitude * factor).clamp(
            GLOBE_MIN_ALTITUDE,
            (GLOBE_MAX_DISTANCE - EARTH_RADIUS).max(GLOBE_MIN_ALTITUDE),
        );
        self.distance = EARTH_RADIUS + altitude;
    }

    /// 视点相对椭球面的高度（米）。`distance < R`（数值异常）时返回 0。
    pub fn altitude(&self) -> f64 {
        (self.distance - EARTH_RADIUS).max(0.0)
    }

    /// 视点的 ECEF 坐标（米）：相机下方测地曲面点，沿测地法线方向加上
    /// `altitude`。
    ///
    /// 因此轨道半径在赤道处正好等于 `distance`，而在极点上方会小约 21 km
    /// （扁率造成的极半径差），这是 WGS84 与球体最直观的区别。
    pub fn eye_ecef(&self, ellipsoid: Ellipsoid) -> [f64; 3] {
        let surface = ellipsoid.surface(self.yaw_deg, self.pitch_deg);
        let normal = ellipsoid.normal(self.yaw_deg, self.pitch_deg);
        let altitude = self.altitude();
        [
            surface[0] + normal[0] * altitude,
            surface[1] + normal[1] * altitude,
            surface[2] + normal[2] * altitude,
        ]
    }

    /// 允许固定缩放的锚点距离"地球视半径"的最大比例。
    ///
    /// 固定一个几乎贴在地球边缘上的点，会让瞄准方向每一步缩放都摆动好几度，
    /// 看起来就像地球在横向跳动；超过这个比例后缩放回退到沿视线轴进行，与
    /// Cesium 在指针离开椭球时的行为一致。0.7 是"跟手"与"稳定"的折中。
    pub const MAX_ANCHOR_RADIUS_RATIO: f64 = 0.7;

    /// 判断 `point` 是否离地球边缘太近，不适合做稳定的锚定缩放。
    ///
    /// 在**屏幕**上而不是在曲面上度量：透视会压缩边缘之前的最后几度，所以一个
    /// 偏离视线轴 15° 的点可能已经位于地球可见半径的 82% 处。判据是
    /// `sin(离轴角) / sin(视半径) > MAX_ANCHOR_RADIUS_RATIO`，其中视半径用极
    /// 半径计算以保持保守。
    pub fn anchor_is_near_limb(&self, point: [f64; 3], ellipsoid: Ellipsoid) -> bool {
        let eye = self.eye_ecef(ellipsoid);
        let to_point = [point[0] - eye[0], point[1] - eye[1], point[2] - eye[2]];
        let point_length =
            (to_point[0] * to_point[0] + to_point[1] * to_point[1] + to_point[2] * to_point[2])
                .sqrt();
        let eye_length = (eye[0] * eye[0] + eye[1] * eye[1] + eye[2] * eye[2]).sqrt();
        if point_length <= 0.0 || eye_length <= 0.0 || eye_length <= ellipsoid.min_radius() {
            return true;
        }
        // "视点→点"与"视点→地心"两个方向的夹角余弦：-1 表示点在正前方，
        // 0 表示偏离视线轴 90°。
        let cosine = -(to_point[0] * eye[0] + to_point[1] * eye[1] + to_point[2] * eye[2])
            / (point_length * eye_length);
        let off_axis = cosine.clamp(-1.0, 1.0).acos();
        let apparent_radius = (ellipsoid.min_radius() / eye_length).clamp(0.0, 1.0).asin();
        if apparent_radius <= 1.0e-6 {
            return false;
        }
        off_axis.sin() / apparent_radius.sin() > Self::MAX_ANCHOR_RADIUS_RATIO
    }

    /// 地球投影的近/远平面。
    ///
    /// 深度方案（按第二阶段规格记录）：标准的 `[0,1]` 投影 + `Less` 比较 +
    /// `Depth32Float` 目标。评估过 Reverse-Z，这里不需要：椭球网格是单层壳，
    /// 没有共面表面；唯一在深度上重叠的几何是裙边条带，而它是故意藏在所遮蔽
    /// 曲面之后的。
    ///
    /// 取 `near = altitude × 0.08` 时，2 km 下限处曲面上最小的深度步长仍为
    /// `near / altitude²` ≈ 每米 4e-5，远大于 `f32` 的 epsilon，所以近处地面
    /// 不会 z-fighting。沿用标准投影也让 2D 的瓦片/图标通道完全不受影响。
    ///
    /// 远平面取 `distance + 2·max_radius`，保证地球背面与背面的裙边都在视锥内；
    /// 近平面再钳到 `[20, 2e6]` 米，防止极低轨道时近平面过小导致精度不足。
    pub fn near_far(&self, ellipsoid: Ellipsoid) -> (f32, f32) {
        let altitude = self.altitude();
        let near = (altitude * 0.08).clamp(20.0, 2_000_000.0) as f32;
        let far = (self.distance + ellipsoid.max_radius() * 2.0) as f32;
        (near, far)
    }

    /// 解算一帧的相机：`f64` 的 ECEF 视点、view-projection，以及 uniform 需要
    /// 的 `f32` 值。
    ///
    /// 每帧只应调用一次：结果同时供 LOD 剔除、网格构建与绘制使用，重复调用既
    /// 浪费三角函数，也可能让三者拿到不完全一致的矩阵。整个函数不分配内存。
    pub fn view(&self, aspect: f64, ellipsoid: Ellipsoid) -> GlobeView {
        let eye = self.eye_ecef(ellipsoid);
        let eye_vec = DVec3::from_array(eye);
        // 屏幕向上的方向取局部"北"切向量，而不是径向：当 `pitch_deg == 0` 时
        // 径向与视线方向平行，`look_at` 会退化产生 NaN。在支持的 ±85° 纬度范围
        // 内，"北"始终与椭球相切、且垂直于"视点→地心"。
        let lat = self.pitch_deg.to_radians();
        let lon = self.yaw_deg.to_radians();
        let up_hint = DVec3::new(-lat.sin() * lon.cos(), -lat.sin() * lon.sin(), lat.cos());
        let dir = (DVec3::ZERO - eye_vec).normalize_or_zero();
        // 把北向量投影到与视线垂直的平面上（Gram-Schmidt 正交化），
        // 得到屏幕 up；`normalize_or_zero` 在退化时返回零向量，交给下面的兜底。
        let up = (up_hint - dir * up_hint.dot(dir)).normalize_or_zero();
        let up = if up.length_squared() > 0.5 {
            up
        } else {
            // 极区兜底：上面的北向量在极点附近会退化，改用局部"东"切向量。
            let east = DVec3::new(-lon.sin(), lon.cos(), 0.0);
            (east - dir * east.dot(dir)).normalize_or_zero()
        };
        let (near, far) = self.near_far(ellipsoid);
        // 视图与投影都在 f64 下相乘，只有最终的乘积降为 f32（见 `view_proj_f32`）。
        let view = DMat4::look_at_rh(eye_vec, DVec3::ZERO, up);
        let proj = DMat4::perspective_rh(
            (self.fov_y_deg * DEG_TO_RAD) as f64,
            aspect.max(0.01),
            near as f64,
            far as f64,
        );
        GlobeView {
            eye,
            eye_relative: [eye[0] as f32, eye[1] as f32, eye[2] as f32],
            view_proj: proj * view,
        }
    }
}

/// 六个归一化的裁剪空间平面（`n·p + d >= 0` 表示点在内部）。
///
/// 平面法线已归一化，因此 `n·p + d` 直接就是"点到平面的有符号距离"，包围球
/// 测试可以直接与半径比较，不需要再除以法线长度。平面顺序为
/// 左、右、下、上、近、远。
#[derive(Clone, Copy, Debug)]
pub struct Frustum {
    /// 六个平面，每个为 `(nx, ny, nz, d)`。
    planes: [DVec4; 6],
}

impl Frustum {
    /// 用 Gribb/Hartmann 方法从 view-projection 矩阵提取六个平面，适配 wgpu
    /// 风格投影（透视除法后 `z` 位于 `0..1`）。
    ///
    /// 这里按行取矩阵元素：`m.x_axis[index]` 等拼出第 `index` 行，再用行向量
    /// 的加减得到各平面，最后逐个归一化。复杂度 O(1)。
    pub fn from_view_proj(m: DMat4) -> Self {
        let row = |index: usize| {
            let r = DVec4::new(
                m.x_axis[index],
                m.y_axis[index],
                m.z_axis[index],
                m.w_axis[index],
            );
            r
        };
        let r0 = row(0);
        let r1 = row(1);
        let r2 = row(2);
        let r3 = row(3);
        let raw = [
            r3 + r0, // left
            r3 - r0, // right
            r3 + r1, // bottom
            r3 - r1, // top
            r2,      // near (clip z >= 0)
            r3 - r2, // far (clip z <= w)
        ];
        let mut planes = [DVec4::ZERO; 6];
        for (index, plane) in raw.iter().enumerate() {
            let normal = DVec3::new(plane.x, plane.y, plane.z);
            let length = normal.length().max(1e-30);
            planes[index] = DVec4::new(
                plane.x / length,
                plane.y / length,
                plane.z / length,
                plane.w / length,
            );
        }
        Self { planes }
    }

    /// 保守的包围球测试：只有球体完全落在某个平面之外时才返回 `false`。
    ///
    /// 因为法线已归一化，`n·center + d < -radius` 即"球心到平面的距离超过半径
    /// 且在外侧"，此时可以安全剔除；反之宁可保留。
    pub fn intersects_sphere(&self, center: DVec3, radius: f64) -> bool {
        for plane in &self.planes {
            let normal = DVec3::new(plane.x, plane.y, plane.z);
            if normal.dot(center) + plane.w < -radius {
                return false;
            }
        }
        true
    }
}

/// 视点的地平线（地球自遮挡）测试。
///
/// 原理：过视点作地球的切平面，该平面之外（背离地球一侧）的一切都被地球挡
/// 住。包围球只有在完全位于切平面之外时才被剔除；计算用**极半径**而不是赤道
/// 半径，因此测试永不误剔除可见目标（漏剔除只损失性能）。
#[derive(Clone, Copy, Debug)]
pub struct HorizonOccluder {
    /// 视点 ECEF 坐标（米）。
    eye: DVec3,
    /// 视点到地心的距离，构造时钳到至少 1 米以避免除零。
    eye_length: f64,
    /// 极半径的平方，避免每次测试都做乘方。
    radius_sq: f64,
}

impl HorizonOccluder {
    /// 由视点与参考椭球构造遮挡测试器。
    ///
    /// `eye_length` 的下限是 1 米：即使视点恰好在地心（数值异常），后续除法
    /// 也不会产生无穷大。
    pub fn new(eye: DVec3, ellipsoid: Ellipsoid) -> Self {
        let radius = ellipsoid.min_radius();
        Self {
            eye,
            eye_length: eye.length().max(1.0),
            radius_sq: radius * radius,
        }
    }

    /// 球心到地平线平面的有符号距离为 `(C·E − r²) / |E|`；当球体在远侧且距离
    /// 超过自身半径时判定为被遮挡。
    ///
    /// 该式来自"切平面上任意点 P 满足 P·E = r²"这一事实（E 为视点向量、r 为
    /// 极半径），因此不需要显式构造平面方程，也不做归一化。
    pub fn sphere_visible(&self, center: DVec3, radius: f64) -> bool {
        (center.dot(self.eye) - self.radius_sq) / self.eye_length >= -radius
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::geo::TileId;

    /// 可见范围必须与视点高度成正比：高度翻倍，半宽半高都翻倍。
    #[test]
    fn plane_half_extent_is_proportional_to_height() {
        let a = PlaneCamera::default();
        let mut b = a.clone();
        b.height *= 2.0;
        let (ax, ay) = a.half_extent(16.0 / 9.0);
        let (bx, by) = b.half_extent(16.0 / 9.0);
        assert!((bx / ax - 2.0).abs() < 1e-9);
        assert!((by / ay - 2.0).abs() < 1e-9);
    }

    /// 纬度钳制要保证【可见范围】不越过极点：中心被推到 `90 − 半跨度` 处为止。
    #[test]
    fn plane_latitude_clamp_keeps_the_visible_span_inside_the_poles() {
        let mut camera = PlaneCamera::default();
        // 9 000 km 高度下的"高窗口"：可见半跨度约 21.7°。
        let half = camera.latitude_half_span_deg();
        assert!((half - 21.7).abs() < 0.5, "half span {half}");
        camera.center_lat = 89.0;
        camera.clamp_center();
        assert!((camera.center_lat - (90.0 - half)).abs() < 1e-9);
        assert!(camera.center_lat + half <= 90.0 + 1e-9);
        camera.center_lat = -89.0;
        camera.clamp_center();
        assert!((camera.center_lat + (90.0 - half)).abs() < 1e-9);
    }

    /// 中心经度回绕到 `[-180, 180)`，因此向东拖拽可以无限进行而不会撞墙。
    #[test]
    fn plane_center_longitude_wraps_so_panning_never_stops() {
        let mut camera = PlaneCamera::default();
        camera.center_lon = 181.0;
        camera.clamp_center();
        assert!((camera.center_lon - -179.0).abs() < 1e-9);
        camera.center_lon = -181.0;
        camera.clamp_center();
        assert!((camera.center_lon - 179.0).abs() < 1e-9);

        // 向东拖拽可以永远进行下去：中心会回绕到 [-180, 180)，但每一步拖拽仍然
        // 把地图推进同样的距离，所以平移在反子午线处永远不会撞墙。
        camera.center_lon = 170.0;
        let step_mpp = camera.meters_per_pixel(900.0);
        let step_deg = 2000.0 * step_mpp / (EARTH_RADIUS * DEG_TO_RAD);
        let mut unwrapped = 170.0;
        for _ in 0..24 {
            camera.pan_pixels(-2000.0, 0.0, 900.0);
            // 向左拖拽（dx 为负）是向东看，中心经度随之增大。
            unwrapped += step_deg;
            let expected = (unwrapped + 180.0).rem_euclid(360.0) - 180.0;
            assert!((camera.center_lon - expected).abs() < 1e-9);
            assert!(camera.center_lon >= -180.0 && camera.center_lon < 180.0);
        }
        assert!(unwrapped > 180.0, "the drag travelled past the seam");
    }

    /// 锚定缩放在放大与缩小两个方向上都要让光标下的点保持不动（1 米容差）。
    #[test]
    fn plane_zoom_at_the_cursor_keeps_the_point_under_it() {
        let mut camera = PlaneCamera::default();
        let screen = [1600.0, 900.0];
        let cursor = [1180.0, 260.0];
        let before = camera.world_point_at(cursor, screen);
        let aspect = screen[0] / screen[1];
        camera.zoom_wheel_at(2.5, cursor, screen, aspect);
        let after = camera.world_point_at(cursor, screen);
        assert!(camera.height < PlaneCamera::default().height);
        assert!(
            (after[0] - before[0]).abs() < 1.0 && (after[1] - before[1]).abs() < 1.0,
            "anchored point moved: {before:?} -> {after:?}"
        );

        // 围绕同一个像素缩小，同样要保持锚定。
        camera.zoom_wheel_at(-6.0, cursor, screen, aspect);
        let after_out = camera.world_point_at(cursor, screen);
        assert!(
            (after_out[0] - before[0]).abs() < 1.0 && (after_out[1] - before[1]).abs() < 1.0,
            "anchored point moved while zooming out: {before:?} -> {after_out:?}"
        );
    }

    /// 缩到可见整个世界时，纬度无法再偏移，中心必须被强制到赤道。
    #[test]
    fn plane_zoom_out_centres_the_equator() {
        let aspect = 16.0 / 9.0;
        let mut camera = PlaneCamera::default();
        camera.center_lat = 60.0;
        camera.height = camera.max_height(aspect);
        camera.clamp_center();
        assert_eq!(camera.center_lat, 0.0);
        assert!(camera.latitude_half_span_deg() >= PLANE_LAT_LIMIT);
    }

    /// 不断缩小后可见半宽恰好等于一个世界的半宽；比宽还窄的视口则停在绝对上限。
    #[test]
    fn plane_zoom_out_stops_at_one_world_of_longitude() {
        let half_world = std::f64::consts::PI * EARTH_RADIUS;
        let aspect = 16.0 / 9.0;
        let mut camera = PlaneCamera::default();
        for _ in 0..200 {
            camera.zoom_wheel(-10.0);
            camera.clamp_height(aspect);
        }
        let (half_x, _) = camera.half_extent(aspect);
        assert!(
            (half_x - half_world).abs() < 1.0,
            "half width {half_x} should equal one world half width {half_world}"
        );
        assert_eq!(camera.center_lat, 0.0);

        // "不比宽还宽"的视口要装下 360° 需要高于绝对上限的视点，因此它只会停在
        // 不足一个世界的位置，而不会显示出超过一个世界。
        let tall = 0.6;
        let mut tall_camera = PlaneCamera::default();
        tall_camera.height = 1.0e9;
        tall_camera.clamp_height(tall);
        assert_eq!(tall_camera.height, PLANE_MAX_HEIGHT);
        let (half_x, _) = tall_camera.half_extent(tall);
        assert!(half_x < half_world);
    }

    /// 竖直拖拽按 e 指数改变高度，并在到达上下限时饱和。
    #[test]
    fn plane_height_drag_is_exponential_and_clamped() {
        let mut camera = PlaneCamera::default();
        let start = camera.height;
        camera.drag_height(HEIGHT_DRAG_E_FOLD_PX);
        assert!((camera.height / start - std::f64::consts::E).abs() < 1e-9);
        camera.drag_height(-2.0 * HEIGHT_DRAG_E_FOLD_PX);
        assert!((camera.height / start - 1.0 / std::f64::consts::E).abs() < 1e-9);
        camera.drag_height(1.0e6);
        assert_eq!(camera.height, PLANE_MAX_HEIGHT);
        camera.drag_height(-1.0e6);
        assert_eq!(camera.height, PLANE_MIN_HEIGHT);
    }

    /// 地球轨道的高度拖拽同样是指数的，且被钳制在最小高度与最远距离之间。
    #[test]
    fn globe_height_drag_moves_the_orbit_between_its_limits() {
        let mut camera = GlobeCamera::default();
        let start = camera.altitude();
        camera.drag_height(HEIGHT_DRAG_E_FOLD_PX);
        assert!((camera.altitude() / start - std::f64::consts::E).abs() < 1e-6);
        camera.drag_height(-2.0 * HEIGHT_DRAG_E_FOLD_PX);
        assert!((camera.altitude() / start - 1.0 / std::f64::consts::E).abs() < 1e-6);
        camera.drag_height(1.0e6);
        assert!((camera.distance - GLOBE_MAX_DISTANCE).abs() < 1.0);
        camera.drag_height(-1.0e6);
        assert!((camera.altitude() - GLOBE_MIN_ALTITUDE).abs() < 1.0);
    }

    /// 地球的锚定滚轮缩放（放大与缩小）都必须把光标下的锚点保持在原地。
    #[test]
    fn globe_zoom_at_the_cursor_keeps_the_point_under_it() {
        let ellipsoid = Ellipsoid::WGS84;
        let screen = [1600.0, 900.0];
        let aspect = 16.0 / 9.0;
        let cursor = [1043.0, 377.0];
        for lines in [1.0, 3.0, -2.0] {
            let mut camera = GlobeCamera::default();
            camera.yaw_deg = 118.0;
            camera.pitch_deg = 27.0;
            let anchor = camera
                .surface_point_at(cursor, screen, aspect, ellipsoid)
                .expect("the cursor looks at the globe");
            let before = camera
                .project_point(anchor, aspect, screen, ellipsoid)
                .expect("the anchor projects");
            assert!(
                (before[0] - cursor[0]).abs() < 0.5 && (before[1] - cursor[1]).abs() < 0.5,
                "the pick must round-trip: ({:.1},{:.1})",
                before[0],
                before[1]
            );
            camera.zoom_wheel_at(lines as f32, cursor, screen, aspect, ellipsoid);
            let after = camera
                .project_point(anchor, aspect, screen, ellipsoid)
                .expect("the anchor still projects");
            assert!(
                (after[0] - cursor[0]).abs() < 0.5 && (after[1] - cursor[1]).abs() < 0.5,
                "zoom {lines} moved the anchor to ({:.1},{:.1})",
                after[0],
                after[1]
            );
        }
    }

    /// 地球中心附近的锚点可以做稳定缩放，而靠近可见边缘（约 82% 半径）的锚点必须被拒绝。
    #[test]
    fn globe_anchor_is_rejected_near_the_limb() {
        let ellipsoid = Ellipsoid::WGS84;
        let screen = [1600.0, 900.0];
        let aspect = 16.0 / 9.0;
        let camera = GlobeCamera::default();
        // 地球正中心：这里的锚点足够稳定，可以固定。
        let centre = [800.0, 450.0];
        let anchor = camera
            .surface_point_at(centre, screen, aspect, ellipsoid)
            .expect("the centre looks at the globe");
        assert!(!camera.anchor_is_near_limb(anchor, ellipsoid));
        // 位于可见半径的 82% 处：固定它会让瞄准方向每步缩放都摆动好几度，
        // 因此锚定路径必须拒绝。
        let near_limb = [520.0, 300.0];
        let anchor = camera
            .surface_point_at(near_limb, screen, aspect, ellipsoid)
            .expect("the limb still looks at the globe");
        assert!(camera.anchor_is_near_limb(anchor, ellipsoid));
    }

    /// 默认高度下拖拽速率约为 0.11°/px，且纬度在极点处停止推进而不是回绕。
    #[test]
    fn orbit_drag_rate_is_calm() {
        let screen_height = 900.0;
        let mut camera = GlobeCamera::default();
        camera.yaw_deg = 0.0;
        let rate = camera.orbit_degrees_per_pixel(screen_height);
        camera.orbit_pixels(400.0, 0.0, screen_height);
        assert!(
            (camera.yaw_deg + 400.0 * rate).abs() < 1.0e-9,
            "a 400 px drag should turn {}°, not {}",
            400.0 * rate,
            camera.yaw_deg
        );
        assert!(
            (0.09..=0.13).contains(&rate),
            "the default 2.2 R view should turn about 0.11°/px, got {rate}"
        );
        let mut camera = GlobeCamera::default();
        camera.orbit_pixels(0.0, -10_000.0, screen_height);
        assert!(
            (camera.pitch_deg + 85.0).abs() < 1.0e-9,
            "pitch must stop at the pole instead of wrapping"
        );
    }

    /// 轨道拖拽速率随视点高度变化：贴近地面时每像素转过的角度更小，并有 0.01°/px 下限。
    #[test]
    fn orbit_rate_follows_the_eye_height() {
        let screen_height = 900.0;
        let mut camera = GlobeCamera::default();
        let far = camera.orbit_degrees_per_pixel(screen_height);
        camera.distance = EARTH_RADIUS * 1.2;
        let near = camera.orbit_degrees_per_pixel(screen_height);
        assert!(
            near < far * 0.5,
            "close to the surface one pixel is a smaller turn ({near} vs {far})"
        );
        camera.distance = EARTH_RADIUS * 1.0001;
        assert!(
            (camera.orbit_degrees_per_pixel(screen_height) - 0.01).abs() < 1.0e-9,
            "the 1:1 rate must be clamped at the low end"
        );
    }

    /// 2D → 3D → 2D 往返必须保留视图中心经纬度。
    #[test]
    fn globe_plane_roundtrip_keeps_center() {
        let mut plane = PlaneCamera::default();
        plane.center_lon = 12.0;
        plane.center_lat = -33.0;
        let globe = GlobeCamera::from_plane(&plane);
        globe.apply_to_plane(&mut plane);
        assert!((plane.center_lon - 12.0).abs() < 1e-9);
        assert!((plane.center_lat + 33.0).abs() < 1e-9);
    }

    /// 2D 与 3D 之间的往返切换必须保留缩放级别（高度误差在 1 米以内）。
    #[test]
    fn mode_switch_round_trip_keeps_the_zoom() {
        for height in [3_000_000.0, 9_000_000.0, 30_000_000.0] {
            let mut plane = PlaneCamera::default();
            plane.height = height;
            plane.center_lon = 121.0;
            plane.center_lat = 31.0;
            plane.clamp_center();
            let globe = GlobeCamera::from_plane(&plane);
            globe.apply_to_plane(&mut plane);
            assert!(
                (plane.height - height).abs() < 1.0,
                "2D height {height} came back as {}",
                plane.height
            );
            assert!((plane.center_lon - 121.0).abs() < 1.0e-9);
        }
    }

    /// 解算出的视点必须位于椭球面之上，且地心距与 `distance` 相差不超过 30 km（扁率）。
    #[test]
    fn globe_eye_is_above_the_surface() {
        let camera = GlobeCamera::default();
        let ellipsoid = Ellipsoid::WGS84;
        let eye = camera.eye_ecef(ellipsoid);
        let radius = (eye[0] * eye[0] + eye[1] * eye[1] + eye[2] * eye[2]).sqrt();
        assert!((radius - camera.distance).abs() < 30_000.0);
        assert!(radius > ellipsoid.min_radius());
    }

    /// 视锥必须保留地球与相机下方的面片，同时剔除视点上方远处的球体。
    #[test]
    fn frustum_keeps_the_globe_and_rejects_the_far_side() {
        let camera = GlobeCamera::default();
        let ellipsoid = Ellipsoid::WGS84;
        let view = camera.view(16.0 / 9.0, ellipsoid);
        let frustum = view.frustum();
        assert!(frustum.intersects_sphere(DVec3::ZERO, ellipsoid.min_radius() * 0.5));
        // 相机正下方的面片必须可见。
        let center = ellipsoid.surface(camera.yaw_deg, camera.pitch_deg);
        assert!(frustum.intersects_sphere(DVec3::from_array(center), 200_000.0));
        // 相机正上方很远处的一点应当在视锥之外。
        let eye = view.eye_vec3();
        let above = eye + view.eye_vec3().normalize() * 10_000_000.0;
        assert!(!frustum.intersects_sphere(above, 10_000.0));
    }

    /// 地平线测试必须保留近侧目标、剔除地球背面的目标（包括对跖点附近的瓦片）。
    #[test]
    fn horizon_occluder_hides_the_far_side() {
        let camera = GlobeCamera::default();
        let ellipsoid = Ellipsoid::WGS84;
        let eye = DVec3::from_array(camera.eye_ecef(ellipsoid));
        let occluder = HorizonOccluder::new(eye, ellipsoid);
        let near = ellipsoid.surface(camera.yaw_deg, camera.pitch_deg);
        assert!(occluder.sphere_visible(DVec3::from_array(near), 100_000.0));
        let far = ellipsoid.surface(camera.yaw_deg + 180.0, -camera.pitch_deg);
        assert!(!occluder.sphere_visible(DVec3::from_array(far), 100_000.0));
        // 相机正对跖点附近的瓦片应得到同样的"不可见"结论。
        let id = TileId::new(2, 0, 2);
        let b = crate::math::geo::tile_bounds(id);
        let c = ellipsoid.surface(b.center().0, b.center().1);
        assert!(!occluder.sphere_visible(DVec3::from_array(c), 300_000.0));
    }

    /// 赤道与两极附近的 view 矩阵必须全部是有限值（回归 `pitch_deg == 0` 时 look_at 产生 NaN 的缺陷）。
    #[test]
    fn globe_view_at_the_equator_and_poles_is_finite() {
        // 过去 `pitch_deg == 0` 会让径向 up 向量与视线方向平行，产生 NaN 的
        // `look_at`；改用北切向量作 up 修复了这个问题。
        for pitch in [0.0, 0.5, -0.5, 85.0, -85.0] {
            let camera = GlobeCamera {
                yaw_deg: 0.0,
                pitch_deg: pitch,
                distance: EARTH_RADIUS * 3.0,
                fov_y_deg: 42.0,
            };
            let view = camera.view(16.0 / 9.0, Ellipsoid::WGS84);
            assert!(
                view.view_proj
                    .to_cols_array()
                    .iter()
                    .all(|value| value.is_finite()),
                "view matrix is not finite at pitch {pitch}"
            );
            assert!(view.eye.iter().all(|value| value.is_finite()));
        }
    }
}
