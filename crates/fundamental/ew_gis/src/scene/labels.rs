//! 屏幕空间标签布局：文本、底板、避让与引线。
//!
//! 标签不能放进世界空间的 plot 批次：它们的大小以像素计，能否放下取决于
//! 相机。每帧本模块投影每个标签锚点，用 [`TextEngine`] 排布文本，再用一次
//! 小型避让（declutter）过程放置底板，最后产出单次文本绘制调用消费的屏幕
//! 空间四边形。返回的标签矩形与视图层命中测试所用的盒子是同一份，因此渲染
//! 与交互不会各说各话。
//!
//! ## 布局流水线
//!
//! 1. 从文档的绘制顺序收集“有标签、可见、非空”的元素，并附带锚点、线路径
//!    与面外环；
//! 2. 按（优先级降序，强调度降序，id 升序）排序，决定谁先占位；
//! 3. 逐标签：锚点 -> 世界坐标 -> 屏幕像素（平面模式还要在多个世界复制体
//!    中挑出落在屏幕上的那个）；
//! 4. 若启用“沿路径排字”，走另一条分支：按弧长逐字排布，不参与底板避让；
//! 5. 否则生成文本行，按内边距算出底板尺寸，交给 [`place`] 找一个不与已占
//!    矩形冲突的位置；
//! 6. 依次产出底板、四边描边、文字描边、字形、引线，并把矩形记入结果。
//!
//! ## 坐标与单位
//!
//! * 世界坐标：平面模式为米（相对 `anchor_plane`），球面模式为椭球面米；
//! * 屏幕坐标：像素，原点左上角，`y` 向下；
//! * 角度：`rotation_deg` 为度，内部转弧度；切线角由 `atan2(dy, dx)` 得到；
//! * 字号、内边距、引线宽一律以像素为单位。
//!
//! ## 降级策略
//!
//! 标签是“尽力而为”的：锚点在相机背后、所有候选位置冲突、或路径太短时，
//! 该标签本帧直接不画，而不会报错或画出错误位置。此行为保证帧时间稳定，
//! 也让缩放过程中的标签数量自然增减。
//!
//! ## 与视图层的契约
//!
//! [`LabelFrame::boxes`] 是交互层唯一的数据来源：拖拽、点击、悬停都按这些
//! 矩形判定，因此不存在“看到的标签”与“能点的标签”不一致的问题。反过来，
//! 交互层不得自行推算标签位置——要改位置就改 `LabelSpec`，让本模块统一
//! 重新布局。

use crate::gpu::pipelines::TextInstance;
use crate::math::geo::{Ellipsoid, lonlat_to_plane};
use crate::scene::SceneMode;
use crate::scene::plot::element::Element;
use crate::scene::plot::icon_image::IconLibrary;
use crate::scene::plot::{ElementId, LabelMode, PlotCamera, PlotDocument, PlotElement};
use crate::text::TextEngine;

/// 一个已放置标签的屏幕空间矩形 `[x0, y0, x1, y1]`。
///
/// 该矩形同时用于：视图层的拖拽/点击命中测试、避让占位、引线端点计算。
/// 坐标系为像素，原点在左上角，`y` 向下增长。
///
/// # 不变量
///
/// `x0 <= x1`、`y0 <= y1`，且矩形完整落在视口内（含 4 px 边距）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelBox {
    /// 标签所属元素 id，供交互层反查元素。
    pub id: ElementId,
    /// 屏幕矩形 `[x0, y0, x1, y1]`，单位像素。
    pub rect: [f32; 4],
}

/// 标签通道一帧所需的全部产物。
///
/// `instances` 直接喂给文本绘制调用；`boxes` 交给交互层。两者在同一次布局
/// 中生成，因此天然一致。
///
/// # 不变量
///
/// `boxes` 之间互不重叠；每个盒子都对应 `instances` 中至少一个字形或底板
/// 四边形，因此不存在“看得见却点不到”的标签。
#[derive(Clone, Debug, Default)]
pub struct LabelFrame {
    /// 本帧要绘制的文本/底板/描边/引线四边形。
    pub instances: Vec<TextInstance>,
    /// 本帧成功放置的标签矩形（按放置顺序）。
    pub boxes: Vec<LabelBox>,
}

// ---------------------------------------------------------------------------
// 默认样式：调用方未在 LabelSpec 中覆盖时使用这些值。
//
// 这些常量刻意保持“肉眼可读”的尺寸：正文 13 px、标题 14 px、内边距 6x4 px。
// 在 1080p 与 4K 屏幕上它们对应的物理尺寸差别不大，因此不做 DPI 缩放；若
// 将来需要缩放，应在这里乘一个统一系数，而不是散落到各处。
// ---------------------------------------------------------------------------

/// 正文默认字号（像素）。
const TEXT_PX: f32 = 13.0;
/// 标题默认字号（像素），比正文大 1 px 以形成层级。
const TITLE_PX: f32 = 14.0;
/// 底板水平内边距（像素）。
const PAD_X: f32 = 6.0;
/// 底板垂直内边距（像素）。
const PAD_Y: f32 = 4.0;
/// 多行文本的行间距（像素）。
const GAP: f32 = 3.0;
/// 球面模式下标签锚点抬离椭球面的高度（米），避免与地表几何 z-fighting。
const LIFT_M: f64 = 320.0;
/// 底板默认颜色（深蓝黑，半透明）。
const PLATE_COLOR: [f32; 4] = [0.04, 0.07, 0.12, 0.86];
/// 底板描边默认颜色（浅蓝）。
const BORDER_COLOR: [f32; 4] = [0.45, 0.62, 0.82, 0.95];
/// 正文默认颜色（近白）。
const TEXT_COLOR: [f32; 4] = [0.93, 0.96, 1.0, 1.0];
/// 标题默认颜色（纯白）。
const TITLE_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
/// 引线默认颜色（青色，半透明）。
const LEADER_COLOR: [f32; 4] = [0.55, 0.85, 1.0, 0.85];

/// 为本帧构建标签四边形与盒子。
///
/// `copies` 是平面模式下世界复制体的偏移（米，3D 模式为空），因此某个元素
/// 若位于相邻的世界复制体中，标签会被放到那个复制体里。
///
/// # 参数
///
/// - `document`：当前文档，提供绘制顺序与元素（进而提供标签规格与锚点）；
/// - `camera`：用于把世界坐标投影到屏幕；
/// - `copies`：平面模式的经度方向复制偏移，避免跨 180° 经线时标签消失；
/// - `anchor_plane`：平面模式的局部原点（米），世界坐标需减去它；
/// - `mode`：平面或球面，决定坐标换算方式；
/// - `ellipsoid`：球面模式下用于求锚点三维位置；
/// - `screen`：视口尺寸（像素）；
/// - `engine`：文本排版引擎，负责字形四边形与图集 UV。
///
/// # 返回
///
/// 本帧的 [`LabelFrame`]；没有可见标签时返回空 frame（不会报错）。
///
/// # 不变量
///
/// `frame.boxes` 中的矩形两两不重叠（避让阶段保证），并且都完整落在屏幕
/// 内边距 `4 px` 之内。
///
/// # 复杂度
///
/// 设可见标签数为 `n`，则收集与排序为 `O(n log n)`，避让为 `O(n^2)`（每个
/// 候选最多比较 7 次、每次线性扫描 `occupied`）。`n` 是屏幕上能放下的标签
/// 数，实际很小，因此不值得引入空间索引。
pub fn layout(
    document: &PlotDocument,
    camera: &PlotCamera,
    copies: &[f64],
    anchor_plane: [f64; 2],
    mode: SceneMode,
    ellipsoid: Ellipsoid,
    screen: [f32; 2],
    engine: &mut TextEngine,
) -> LabelFrame {
    let mut frame = LabelFrame::default();
    // 白色图集 UV 用于纯色四边形（底板、描边、引线）。
    let white = engine.white_uv();

    // 第一阶段：收集候选。这里只做过滤与快照，不做任何投影，因为排序之后
    // 大部分候选会被避让淘汰，提前投影是浪费。
    //
    // 排序目的：先按强调度、再按插入顺序，使重要标签在避让中优先占位，且
    // 布局结果确定（不随哈希顺序变化）。
    let mut candidates: Vec<_> = document
        .draw_list()
        .into_iter()
        .filter_map(|id| {
            let element = document.element(id)?;
            let label = element.label()?;
            // 隐藏或空文本的标签直接不参与布局。
            if !label.visible || label.text.is_empty() {
                return None;
            }
            let anchor = element.label_anchor()?;
            // 线类元素要取几何点列，供“沿路径排字”与“跟随路径方向”使用。
            let path = match element {
                PlotElement::Line(line) => Some(line.points.clone()),
                PlotElement::Curve(curve) => Some(curve.path()),
                PlotElement::Arc(arc) => Some(arc.path()),
                PlotElement::Arrow(arrow) => Some(arrow.points().to_vec()),
                PlotElement::SearchArea(area) => {
                    area.control_points().map(|points| points.to_vec())
                }
                _ => None,
            };
            // 面类元素要取外环，供“裁剪到形状内”使用。
            let clip_ring = match element {
                PlotElement::Area(area) => Some(area.ring.clone()),
                PlotElement::Rectangle(rectangle) => Some(rectangle.ring()),
                PlotElement::Ellipse(ellipse) => Some(ellipse.ring()),
                PlotElement::Sector(sector) => Some(sector.ring()),
                PlotElement::SearchArea(area) => Some(area.ring()),
                PlotElement::Curve(curve) if curve.is_closed() => Some(curve.ring()),
                PlotElement::Arrow(arrow) => Some(arrow.ring()),
                _ => None,
            };
            Some((
                id,
                label.clone(),
                anchor,
                element.emphasis().weight(),
                label.priority,
                path,
                clip_ring,
            ))
        })
        .collect();
    // 排序键：优先级降序 -> 强调度降序 -> id 升序（稳定、可复现）。
    candidates.sort_by(|a, b| {
        b.4.cmp(&a.4)
            .then_with(|| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal))
            .then(a.0.cmp(&b.0))
    });

    // 已被占用的屏幕矩形（已放置的标签 + 沿路径排布的文字包围盒）。
    //
    // 这里刻意用线性 Vec 而不是空间索引：一帧的可见标签通常在几十个量级，
    // 线性比较（O(n^2) 但 n 很小）比维护网格更简单、也更可预测。
    let mut occupied: Vec<[f32; 4]> = Vec::new();
    // 第二阶段：逐个候选放置。循环体内的 `continue` 都表示“本帧放弃该标签”，
    // 这是正常路径而非错误。
    for (id, spec, anchor_lonlat, _weight, _priority, path, clip_ring) in candidates {
        // 先把锚点的地理坐标换算到当前模式的世界坐标。
        let world: [f32; 3] = match mode {
            SceneMode::Plane => {
                let point = lonlat_to_plane(anchor_lonlat[0], anchor_lonlat[1]);
                [
                    (point[0] - anchor_plane[0]) as f32,
                    (point[1] - anchor_plane[1]) as f32,
                    0.0,
                ]
            }
            SceneMode::Globe => {
                // 球面模式抬高 LIFT_M 米，避免标签被地表几何遮挡。
                let point = ellipsoid.point(anchor_lonlat[0], anchor_lonlat[1], LIFT_M);
                [point[0] as f32, point[1] as f32, point[2] as f32]
            }
        };

        // 相机背后（w <= 0）或投影出非有限值的锚点直接丢弃。
        let Some(base) = project(camera, world, screen) else {
            continue;
        };
        let mut base = base;
        if mode == SceneMode::Plane {
            // 选择投影后仍落在屏幕上的那个世界复制体。
            let mut chosen = None;
            for offset in copies {
                let Some(shifted) = project(
                    camera,
                    [world[0] + *offset as f32, world[1], world[2]],
                    screen,
                ) else {
                    continue;
                };
                if on_screen(shifted, screen) {
                    chosen = Some(shifted);
                    break;
                }
            }
            match chosen {
                Some(pixel) => base = pixel,
                None => {
                    // 所有复制体都在屏幕外：保留原始投影（可能也离屏），
                    // 交给后续的放置阶段统一裁掉。
                    if !on_screen(base, screen) {
                        continue;
                    }
                }
            }
        }

        // 优先尝试“沿路径排字”：它自成一行，不参与底板避让。
        //
        // 若路径不可用（没有点列、投影后不足两点、总长过短），`instances`
        // 为空，控制流自然落到下面的常规标签分支。
        if spec.path_text
            && let Some(path) = path.as_deref()
        {
            let instances = path_text_instances(
                path,
                &spec,
                mode,
                ellipsoid,
                anchor_plane,
                camera,
                screen,
                engine,
            );
            if !instances.is_empty() {
                // 用所有字形四边形的并集作为占位，防止后续标签压上来。
                let mut min = [f32::INFINITY; 2];
                let mut max = [f32::NEG_INFINITY; 2];
                for instance in &instances {
                    let half_w = instance.center_size[2].abs() * 0.5;
                    let half_h = instance.center_size[3].abs() * 0.5;
                    min[0] = min[0].min(instance.center_size[0] - half_w);
                    min[1] = min[1].min(instance.center_size[1] - half_h);
                    max[0] = max[0].max(instance.center_size[0] + half_w);
                    max[1] = max[1].max(instance.center_size[1] + half_h);
                }
                if min[0].is_finite() && max[0].is_finite() {
                    occupied.push(expand([min[0], min[1], max[0], max[1]], 2.0));
                }
                frame.instances.extend(instances);
                continue;
            }
        }

        // 生成正文/标题行；空标签（例如 Detail 模式没有行）直接放弃。
        let lines = label_lines(&spec);
        if lines.is_empty() {
            continue;
        }
        // 逐标签样式：字号、底板/描边颜色、内边距与引线都回退到本通道的
        // 默认值，因此标签只为它覆盖的项“付费”。
        let pad = spec.padding.unwrap_or([PAD_X, PAD_Y]);
        let plate = spec.plate.unwrap_or(PLATE_COLOR);
        let border_color = spec.border.unwrap_or(BORDER_COLOR);
        let leader_color = spec.leader_color.unwrap_or(LEADER_COLOR);
        let leader_px = spec.leader_px.unwrap_or(1.5).clamp(0.5, 8.0);

        // 逐行排版：每行相对底板内边距定位，并累计整体宽高。
        let mut quads = Vec::new();
        let mut width = 0.0_f32;
        let mut height = 0.0_f32;
        for (index, (text, px, color)) in lines.iter().enumerate() {
            // 启用最大宽度时先做省略号截断（每次截断都重新排版测量）。
            let text = if let Some(max_width) = spec.max_width_px {
                fit_label_text(
                    engine,
                    text,
                    *px,
                    *color,
                    spec.font_family.as_deref(),
                    max_width,
                )
            } else {
                text.clone()
            };
            let line = engine.layout_line_with_family(
                &text,
                *px,
                *color,
                [pad[0], pad[1] + height],
                spec.font_family.as_deref(),
            );
            width = width.max(line.width);
            quads.extend(line.quads.iter().copied());
            height += line.height;
            if index + 1 < lines.len() {
                // 行间留 GAP，最后一行之后不留。
                height += GAP;
            }
        }
        let size = [width + pad[0] * 2.0, height + pad[1] * 2.0];
        log::debug!(
            "label {id:?}: {} lines, width {width:.1}, height {height:.1}, quad {} at {base:?}",
            lines.len(),
            quads.len()
        );
        // 作者指定的偏移即为首选位置（相对锚点的像素偏移）。
        let preferred = [spec.offset_px[0] as f32, spec.offset_px[1] as f32];

        // 避让：按候选偏移依次尝试，返回第一个既不越界也不重叠的位置。
        let Some(origin) = place(preferred, base, size, screen, &occupied) else {
            // 所有候选位置都不可用：本帧不画这个标签（可接受的有损行为）。
            continue;
        };
        let rect = [
            origin[0],
            origin[1],
            origin[0] + size[0],
            origin[1] + size[1],
        ];
        // 先占位再画，保证后续标签不会覆盖它。
        occupied.push(expand(rect, 2.0));
        // 旋转角：跟随路径时取锚点处切线方向，否则用作者指定角度。
        let rotation_deg = if spec.follow_path {
            path.as_deref()
                .and_then(|path| path_direction(path, anchor_lonlat))
                .unwrap_or(spec.rotation_deg)
        } else {
            spec.rotation_deg
        };
        let rotation = rotation_deg.to_radians();
        // 需要裁剪到形状时，把外环逐点投影成屏幕多边形；少于 3 个有效顶点
        // 视为“无法裁剪”，退化为不裁剪。
        let clip_polygon: Option<Vec<[f32; 2]>> = if spec.clip_to_shape {
            clip_ring.as_deref().and_then(|ring| {
                let polygon: Vec<[f32; 2]> = ring
                    .iter()
                    .filter_map(|point| {
                        project_lonlat(mode, ellipsoid, anchor_plane, *point, camera, screen)
                    })
                    .collect();
                if polygon.len() >= 3 {
                    Some(polygon)
                } else {
                    None
                }
            })
        } else {
            None
        };
        let label_center = [origin[0] + size[0] * 0.5, origin[1] + size[1] * 0.5];
        let (sin, cos) = rotation.sin_cos();
        // 以标签中心为轴旋转任意点；底板与字形共用同一个变换。
        let rotate_point = |point: [f32; 2]| {
            let dx = point[0] - label_center[0];
            let dy = point[1] - label_center[1];
            [
                label_center[0] + dx * cos - dy * sin,
                label_center[1] + dx * sin + dy * cos,
            ]
        };

        // 底板：非 inline 且不裁剪时画一个整块矩形。
        if !spec.inline && !spec.clip_to_shape {
            frame
                .instances
                .push(quad(label_center, size, rotation, white, plate));
        }
        // 描边：用四条 1 px 细矩形拼出边框，避免额外的线段管线。
        if !spec.inline && !spec.clip_to_shape {
            let border = 1.0;
            for (center, extent) in [
                (
                    [origin[0] + size[0] * 0.5, origin[1] + border * 0.5],
                    [size[0], border],
                ),
                (
                    [
                        origin[0] + size[0] * 0.5,
                        origin[1] + size[1] - border * 0.5,
                    ],
                    [size[0], border],
                ),
                (
                    [origin[0] + border * 0.5, origin[1] + size[1] * 0.5],
                    [border, size[1]],
                ),
                (
                    [
                        origin[0] + size[0] - border * 0.5,
                        origin[1] + size[1] * 0.5,
                    ],
                    [border, size[1]],
                ),
            ] {
                frame.instances.push(quad(
                    rotate_point(center),
                    extent,
                    rotation,
                    white,
                    border_color,
                ));
            }
        }
        // 文字描边：四个方向的偏移副本垫在字形下面，形成描边效果。
        if let Some(outline) = spec.text_outline {
            let outline_px = spec.outline_px.unwrap_or(1.5).clamp(0.5, 8.0);
            for glyph in &quads {
                for (dx, dy) in [
                    (-outline_px, 0.0),
                    (outline_px, 0.0),
                    (0.0, -outline_px),
                    (0.0, outline_px),
                ] {
                    let center = [
                        origin[0] + glyph.offset[0] + dx + glyph.size[0] * 0.5,
                        origin[1] + glyph.offset[1] + dy + glyph.size[1] * 0.5,
                    ];
                    // 裁剪模式下，形状外的描边副本直接丢弃。
                    if let Some(polygon) = &clip_polygon
                        && !screen_polygon_contains(polygon, center)
                    {
                        continue;
                    }
                    frame.instances.push(quad(
                        rotate_point(center),
                        glyph.size,
                        rotation,
                        glyph.uv,
                        outline,
                    ));
                }
            }
        }
        // 正文/标题字形：逐个字形四边形，按中心点做裁剪判定。
        for glyph in quads {
            let center = [
                origin[0] + glyph.offset[0] + glyph.size[0] * 0.5,
                origin[1] + glyph.offset[1] + glyph.size[1] * 0.5,
            ];
            if let Some(polygon) = &clip_polygon
                && !screen_polygon_contains(polygon, center)
            {
                continue;
            }
            frame.instances.push(quad(
                rotate_point(center),
                glyph.size,
                rotation,
                glyph.uv,
                glyph.color,
            ));
        }

        // 引线：锚点落在底板外时才画，从底板最近边缘连到锚点。
        if spec.leader && !rect_contains(rect, base) {
            let edge = nearest_edge_point(rect, base);
            let delta = [base[0] - edge[0], base[1] - edge[1]];
            let length = (delta[0] * delta[0] + delta[1] * delta[1]).sqrt();
            // 太短的引线（<=3 px）没有信息量，反而像噪点。
            if length > 3.0 {
                frame.instances.push(quad(
                    [edge[0] + delta[0] * 0.5, edge[1] + delta[1] * 0.5],
                    [length, leader_px],
                    delta[1].atan2(delta[0]),
                    white,
                    leader_color,
                ));
            }
        }

        frame.boxes.push(LabelBox { id, rect });
    }

    // 第三阶段：返回。注意 `frame` 中不含任何世界空间数据，后续直接上传到
    // 文本管线即可。
    frame
}

// ---------------------------------------------------------------------------
// 投影与文本行生成。
// ---------------------------------------------------------------------------

/// 把世界坐标投影到屏幕像素；在相机背后或结果非有限时返回 `None`。
///
/// 使用齐次除法后把 NDC `[-1, 1]` 映射到 `[0, width] x [height, 0]`（`y`
/// 翻转，因为屏幕坐标原点在左上角）。
///
/// # 参数
///
/// - `camera`：提供 `view_proj` 矩阵；
/// - `world`：世界坐标（米）；
/// - `screen`：视口尺寸（像素）。
///
/// # 返回
///
/// 屏幕像素坐标；`w <= 1e-6`（点在相机平面附近或背后）或结果非有限时为
/// `None`。
fn project(camera: &PlotCamera, world: [f32; 3], screen: [f32; 2]) -> Option<[f32; 2]> {
    let clip = camera.view_proj * glam::Vec4::new(world[0], world[1], world[2], 1.0);
    // w 接近 0 表示点在相机平面附近，除法会放大误差甚至产生 inf。
    if clip.w <= 1.0e-6 {
        return None;
    }
    let pixel = [
        (clip.x / clip.w * 0.5 + 0.5) * screen[0],
        (0.5 - clip.y / clip.w * 0.5) * screen[1],
    ];
    (pixel[0].is_finite() && pixel[1].is_finite()).then_some(pixel)
}

/// 判断屏幕坐标是否落在视口内（边界视为在屏幕内）。
///
/// 只看矩形边界，不考虑遮挡关系；遮挡由深度测试在 GPU 侧处理。
fn on_screen(pixel: [f32; 2], screen: [f32; 2]) -> bool {
    pixel[0] >= 0.0 && pixel[0] <= screen[0] && pixel[1] >= 0.0 && pixel[1] <= screen[1]
}

/// 把标签规格展开成逐行的 `(文本, 字号, 颜色)` 列表。
///
/// `Simple` 只有一行正文；`Detail` 先输出标题，再把表格行按“列优先”切成
/// 若干行文本（多列并排时用三个空格分隔）。`max_lines` 会截断结果。
///
/// # 返回
///
/// 至少一行的文本列表（除非 `Detail` 模式既无标题也无任何键）。
///
/// # 不变量
///
/// 字号永远被夹在合理区间内（正文 6..64、标题 6..72），因此不会出现 0 号
/// 字或溢出屏幕的巨型文字。
fn label_lines(spec: &crate::scene::plot::LabelSpec) -> Vec<(String, f32, [f32; 4])> {
    // 正文字号夹在 [6, 64]：过小不可读，过大撑爆屏幕。
    let body_px = spec.font_px.unwrap_or(TEXT_PX).clamp(6.0, 64.0);
    // 覆盖正文字号时标题跟着放大 1 px；使用默认正文大小时标题保持自己的
    // 常量，避免默认外观被无意改变。
    let title_px = spec
        .title_px
        .unwrap_or(if (body_px - TEXT_PX).abs() < f32::EPSILON {
            TITLE_PX
        } else {
            body_px + 1.0
        })
        .clamp(6.0, 72.0);
    let body_color = spec.text_color.unwrap_or(TEXT_COLOR);
    let title_color = spec.title_color.unwrap_or(TITLE_COLOR);
    let mut lines = Vec::new();
    match spec.mode {
        LabelMode::Simple => lines.push((spec.text.clone(), body_px, body_color)),
        LabelMode::Detail => {
            // 标题为空时用正文兜底，保证 Detail 标签总是有标题。
            let title = if spec.title.is_empty() {
                spec.text.clone()
            } else {
                spec.title.clone()
            };
            if !title.is_empty() {
                lines.push((title, title_px, title_color));
            }
            let columns = spec.columns.max(1) as usize;
            let per_column = spec.rows_per_column().max(1);
            // 列优先填充：同一行的多个单元格来自不同列的相同行号。
            for row in 0..per_column {
                let mut line = String::new();
                for column in 0..columns {
                    let index = column * per_column + row;
                    let Some(entry) = spec.rows.get(index) else {
                        continue;
                    };
                    if !line.is_empty() {
                        line.push_str("   ");
                    }
                    line.push_str(&entry.key);
                    // 值为空时只显示键（例如纯布尔标记）。
                    if !entry.value.is_empty() {
                        line.push_str(": ");
                        line.push_str(&entry.value);
                    }
                }
                if !line.is_empty() {
                    lines.push((line, body_px, body_color));
                }
            }
        }
    }
    // 至少保留一行：max_lines = 0 视为 1。
    if let Some(max_lines) = spec.max_lines {
        lines.truncate(max_lines.max(1));
    }
    lines
}

/// 把一段文本截断到 `max_width` 像素以内，超出部分用省略号表示。
///
/// 实现是朴素的“逐字删除 + 重新排版测量”：标签数量有限、文本很短，因此
/// 不值得引入更复杂的断行算法。保留至少一个字符，避免死循环。
///
/// # 返回
///
/// 能放进 `max_width` 的文本；若单个字符都放不下，返回该单字符加省略号。
///
/// # 不变量
///
/// 循环必然终止：每次迭代至少删除一个字符（或已到单字符下限）。
fn fit_label_text(
    engine: &mut TextEngine,
    text: &str,
    px: f32,
    color: [f32; 4],
    family: Option<&str>,
    max_width: f32,
) -> String {
    let mut candidate = text.to_owned();
    loop {
        // 用真实排版测量宽度（与最终绘制使用同一引擎，保证一致）。
        let layout = engine.layout_line_with_family(&candidate, px, color, [0.0, 0.0], family);
        if layout.width <= max_width || candidate.chars().count() <= 1 {
            return candidate;
        }
        // 去掉最后一个字符，并清掉可能残留的省略号，避免出现“……”叠字。
        let mut chars: Vec<char> = candidate.chars().collect();
        chars.pop();
        while chars.last().is_some_and(|ch| *ch == '…') {
            chars.pop();
        }
        candidate = chars.into_iter().collect::<String>() + "…";
    }
}

/// 把经纬度投影到屏幕像素，内部先按 `mode` 换算成世界坐标。
///
/// `anchor_plane` 只对平面模式有意义（米），球面模式直接取椭球面点（不抬高，
/// 因为这里用于形状轮廓，需要贴合地表）。
fn project_lonlat(
    mode: SceneMode,
    ellipsoid: Ellipsoid,
    anchor_plane: [f64; 2],
    lonlat: [f64; 2],
    camera: &PlotCamera,
    screen: [f32; 2],
) -> Option<[f32; 2]> {
    let world = match mode {
        SceneMode::Plane => {
            let point = lonlat_to_plane(lonlat[0], lonlat[1]);
            [
                (point[0] - anchor_plane[0]) as f32,
                (point[1] - anchor_plane[1]) as f32,
                0.0,
            ]
        }
        SceneMode::Globe => {
            let point = ellipsoid.point(lonlat[0], lonlat[1], 0.0);
            [point[0] as f32, point[1] as f32, point[2] as f32]
        }
    };
    project(camera, world, screen)
}

/// 射线法（奇偶规则）判断点是否在屏幕多边形内。
///
/// 多边形由顺序顶点给出，隐含闭合最后一条边；边界上的点行为未定义（取决于
/// 浮点比较），对标签裁剪来说可以接受。
///
/// 复杂度 `O(n)`，其中 `n` 是环的顶点数；调用方对每个字形调用一次，因此总
/// 代价与“字形数 × 环顶点数”成正比。
fn screen_polygon_contains(polygon: &[[f32; 2]], point: [f32; 2]) -> bool {
    let mut inside = false;
    let mut previous = polygon.len() - 1;
    for current in 0..polygon.len() {
        let a = polygon[current];
        let b = polygon[previous];
        // 只统计跨越水平射线的边，再用交点横坐标判断左右。
        if (a[1] > point[1]) != (b[1] > point[1])
            && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

// ---------------------------------------------------------------------------
// 沿路径排字：投影、弧长采样与切线方向。
// ---------------------------------------------------------------------------

/// 把标签文字沿路径逐字排布，返回字形四边形。
///
/// 先将路径投影到屏幕并累计各段长度，再按总长居中分配每个字符的弧长位置，
/// 在每个位置取切线角度旋转字形。字符间距由 `path_letter_spacing_px` 补足，
/// 垂直偏移由 `path_offset_px` 控制（正值偏向路径一侧）。
///
/// # 返回
///
/// 字形（以及可选的描边副本）四边形；路径不可投影、总长过短或文本为空时
/// 返回空向量。
///
/// # 处理阶段
///
/// 1. 投影点列并按屏幕距离累计弧长；
/// 2. 逐字符排版，累加文本总宽；
/// 3. 计算居中起点，逐字取弧长位置与切线；
/// 4. 生成字形（及描边）四边形，并推进一个字符宽度。
///
/// # 参数
///
/// 参数较多但各自独立：`path` 是地理点列，`spec` 提供文本与样式，其余为
/// 投影所需的相机/模式/视口上下文。
#[allow(clippy::too_many_arguments)]
fn path_text_instances(
    path: &[[f64; 2]],
    spec: &crate::scene::plot::LabelSpec,
    mode: SceneMode,
    ellipsoid: Ellipsoid,
    anchor_plane: [f64; 2],
    camera: &PlotCamera,
    screen: [f32; 2],
    engine: &mut TextEngine,
) -> Vec<TextInstance> {
    // 投影整个点列；投影失败的点被丢弃，路径因此可能被截短。
    //
    // 注意这里不做“跳过不可见线段”的优化：位于相机背后的点会让整条路径
    // 变短，但保留下来的点仍按原顺序排列，排字结果依旧合理。
    let points: Vec<[f32; 2]> = path
        .iter()
        .filter_map(|point| project_lonlat(mode, ellipsoid, anchor_plane, *point, camera, screen))
        .collect();
    if points.len() < 2 {
        return Vec::new();
    }
    // 累计屏幕空间长度，供按弧长定位使用。
    let mut lengths = Vec::with_capacity(points.len() - 1);
    let mut total = 0.0_f32;
    for pair in points.windows(2) {
        let length = (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
        lengths.push(length);
        total += length;
    }
    // 路径短于 1 px 时放不下任何文字。
    if total <= 1.0 {
        return Vec::new();
    }
    let px = spec.font_px.unwrap_or(engine.font_px());
    let color = spec.text_color.unwrap_or([0.95, 0.97, 1.0, 1.0]);
    let chars: Vec<char> = spec.text.chars().collect();
    // 逐字符单独排版：沿路径的文字不能用整行布局。
    let mut layouts = Vec::with_capacity(chars.len());
    let mut text_width = 0.0_f32;
    for character in chars {
        let layout = engine.layout_line_with_family(
            &character.to_string(),
            px,
            color,
            [0.0, 0.0],
            spec.font_family.as_deref(),
        );
        text_width += layout.width;
        layouts.push((character, layout));
    }
    if text_width <= 0.0 {
        return Vec::new();
    }
    // 加上字间距后重新计算总宽度，并按“居中”求出起始弧长。
    let count = layouts.len().saturating_sub(1) as f32;
    text_width += spec.path_letter_spacing_px.max(0.0) * count;
    let mut distance = ((total - text_width) * 0.5).clamp(0.0, total);
    let mut instances = Vec::new();
    for (_, layout) in layouts {
        let width = layout.width;
        // 用字形中心而不是起点作为定位基准，旋转时视觉更自然。
        let centre_distance = (distance + width * 0.5).clamp(0.0, total);
        let (point, tangent) = sample_screen_path(&points, &lengths, centre_distance);
        let (sin, cos) = tangent.sin_cos();
        // 沿法线方向偏移，避免文字压在路径线上。
        // 法线取切线逆时针旋转 90°：(-sin, cos)。
        let path_offset = spec.path_offset_px;
        let point = [point[0] - sin * path_offset, point[1] + cos * path_offset];
        let origin = [point[0] - cos * width * 0.5, point[1] - sin * width * 0.5];
        for glyph in layout.quads {
            let center = [
                origin[0] + glyph.offset[0] + glyph.size[0] * 0.5,
                origin[1] + glyph.offset[1] + glyph.size[1] * 0.5,
            ];
            // 绕字形中心旋转，使其对齐路径切线。
            let dx = center[0] - origin[0];
            let dy = center[1] - origin[1];
            let center = [
                origin[0] + dx * cos - dy * sin,
                origin[1] + dx * sin + dy * cos,
            ];
            if let Some(outline) = spec.text_outline {
                let outline_px = spec.outline_px.unwrap_or(1.5).clamp(0.5, 8.0);
                for (ox, oy) in [
                    (-outline_px, 0.0),
                    (outline_px, 0.0),
                    (0.0, -outline_px),
                    (0.0, outline_px),
                ] {
                    instances.push(quad(
                        [center[0] + ox, center[1] + oy],
                        glyph.size,
                        tangent,
                        glyph.uv,
                        outline,
                    ));
                }
            }
            instances.push(quad(center, glyph.size, tangent, glyph.uv, glyph.color));
        }
        // 前进一个字形宽度加字间距。
        distance += width + spec.path_letter_spacing_px.max(0.0);
    }
    instances
}

/// 在屏幕路径上按弧长采样，返回位置与切线角度（弧度）。
///
/// 超出总长时返回最后一个点与 0 角度（调用方通常会先 clamp，因此这是兜底）。
///
/// # 参数
///
/// - `points`：已投影的屏幕点列（至少 2 点）；
/// - `lengths`：相邻点之间的距离，长度应为 `points.len() - 1`；
/// - `distance`：从路径起点出发的弧长。
fn sample_screen_path(points: &[[f32; 2]], lengths: &[f32], distance: f32) -> ([f32; 2], f32) {
    let mut remaining = distance.max(0.0);
    for (index, length) in lengths.iter().enumerate() {
        // 命中当前段，或已到最后一组顶点：在当前段内插值。
        if remaining <= *length || index + 1 == lengths.len() {
            // 除以 max(1e-6) 避免零长度段产生 NaN。
            let t = (remaining / length.max(1.0e-6)).clamp(0.0, 1.0);
            let a = points[index];
            let b = points[index + 1];
            let point = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let angle = (b[1] - a[1]).atan2(b[0] - a[0]);
            return (point, angle);
        }
        remaining -= *length;
    }
    (*points.last().unwrap_or(&[0.0, 0.0]), 0.0)
}

/// 求锚点在线要素上最近处的切线方向（角度，度），用于“跟随路径”旋转。
///
/// 将锚点投影到每条线段上（参数 `t` 夹到 `[0, 1]`），取距离最小的线段方向。
/// 经度方向按 `cos(lat)` 修正，使角度在地理意义上不失真；极区用 0.05 兜底
/// 避免除零。
///
/// # 返回
///
/// 角度（度）；路径少于两个点时返回 `None`，由调用方回退到作者指定角度。
fn path_direction(path: &[[f64; 2]], anchor: [f64; 2]) -> Option<f32> {
    if path.len() < 2 {
        return None;
    }
    let mut best = (f64::INFINITY, [0.0, 0.0]);
    for pair in path.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let length = dx.hypot(dy).max(1.0e-9);
        // 锚点在该线段上的投影参数（0..1），用于求最近点。
        let t = (((anchor[0] - a[0]) * dx + (anchor[1] - a[1]) * dy) / (length * length))
            .clamp(0.0, 1.0);
        let px = a[0] + dx * t;
        let py = a[1] + dy * t;
        let distance = (anchor[0] - px).hypot(anchor[1] - py);
        if distance < best.0 {
            best = (distance, [dx, dy]);
        }
    }
    // 纬度越高，同样的经度差对应的实际距离越短，故此处做余弦修正。
    let cos_lat = anchor[1].to_radians().cos().max(0.05);
    Some(((-(best.1[1])).atan2(best.1[0] * cos_lat).to_degrees()) as f32)
}

/// 构造一个屏幕空间文本实例（纯色或带 UV 的四边形）。
///
/// `center_size` = `[中心x, 中心y, 宽, 高]`；宽高被下限 1.0 保护，避免退化
/// 四边形在 GPU 上不可见。`rot_pad` 的第一个分量是旋转角（弧度）。
///
/// # 参数
///
/// - `center`：四边形中心的屏幕像素坐标；
/// - `size`：未旋转时的宽高（像素）；
/// - `rotation`：绕中心旋转的弧度；
/// - `uv_rect`：图集 UV（纯色四边形传白色单元）；
/// - `color`：RGBA 颜色。
fn quad(
    center: [f32; 2],
    size: [f32; 2],
    rotation: f32,
    uv_rect: [f32; 4],
    color: [f32; 4],
) -> TextInstance {
    TextInstance {
        center_size: [center[0], center[1], size[0].max(1.0), size[1].max(1.0)],
        rot_pad: [rotation, 0.0, 0.0, 0.0],
        uv_rect,
        color,
    }
}

/// 按 `pad` 像素向四周扩张矩形（避让时留出视觉间隙）。
///
/// 扩张后的矩形只用于重叠判定，不用于绘制或命中测试，因此可以超出视口。
fn expand(rect: [f32; 4], pad: f32) -> [f32; 4] {
    [rect[0] - pad, rect[1] - pad, rect[2] + pad, rect[3] + pad]
}

/// 判断两个屏幕矩形是否重叠（严格相交；仅接触边不算重叠）。
///
/// “接触不算重叠”让相邻标签可以紧贴排列，视觉上更紧凑。
fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

/// 判断点是否落在矩形内（含边界）。
///
/// 用于引线：锚点已在底板内时无需画引线，避免出现零长度线段。
fn rect_contains(rect: [f32; 4], point: [f32; 2]) -> bool {
    point[0] >= rect[0] && point[0] <= rect[2] && point[1] >= rect[1] && point[1] <= rect[3]
}

/// 求矩形上距离给定点最近的点（即把点 clamp 到矩形范围内）。
///
/// 引线从该点连到锚点，因此引线总是从底板边缘出发；点在矩形内部时返回点
/// 本身（此时调用方通常不会画引线）。
fn nearest_edge_point(rect: [f32; 4], point: [f32; 2]) -> [f32; 2] {
    [
        point[0].clamp(rect[0], rect[2]),
        point[1].clamp(rect[1], rect[3]),
    ]
}

// ---------------------------------------------------------------------------
// 避让与几何小工具。
// ---------------------------------------------------------------------------

/// 依次尝试首选偏移与若干兜底位置，返回第一个“在屏幕内且不碰撞”的放置点。
///
/// 候选顺序为：首选位置 -> 下 -> 上 -> 右 -> 左 -> 下两行 -> 上两行。一旦
/// 命中就返回；全部失败返回 `None`（该标签本帧放弃绘制）。
///
/// # 不变量
///
/// 返回的矩形与 `occupied` 中任何矩形都不重叠，且四周留出 `4 px` 屏幕边距。
fn place(
    preferred: [f32; 2],
    anchor: [f32; 2],
    size: [f32; 2],
    screen: [f32; 2],
    occupied: &[[f32; 4]],
) -> Option<[f32; 2]> {
    // 屏幕边距与竖直方向的候选步长。
    let margin = 4.0;
    let step = size[1] + 4.0;
    // 候选顺序经过实地调参：下、上优先（沿着常见的标注排布方向扩展），
    // 左右次之，最后才尝试更远的上下位置，避免标签飞得太远。
    let candidates = [
        preferred,
        [preferred[0], preferred[1] + step],
        [preferred[0], preferred[1] - step],
        [preferred[0] + size[0] + 10.0, preferred[1]],
        [preferred[0] - size[0] - 10.0, preferred[1]],
        [preferred[0], preferred[1] + step * 2.0],
        [preferred[0], preferred[1] - step * 2.0],
    ];
    for offset in candidates {
        let origin = [anchor[0] + offset[0], anchor[1] + offset[1]];
        let rect = [
            origin[0],
            origin[1],
            origin[0] + size[0],
            origin[1] + size[1],
        ];
        // 越界（含边距）直接换下一个候选。
        if rect[0] < margin
            || rect[1] < margin
            || rect[2] > screen[0] - margin
            || rect[3] > screen[1] - margin
        {
            continue;
        }
        // 与已放置标签重叠也换下一个候选。
        if occupied.iter().any(|other| overlaps(rect, *other)) {
            continue;
        }
        return Some(origin);
    }
    None
}

// ---------------------------------------------------------------------------
// 图标：与标签共用同一套文本图集与管线。
// ---------------------------------------------------------------------------

/// 每个图标索引绘制哪个字形，循环使用这个内置集合。
///
/// 图标图集就是标签图集：一个符号字形和其他字一样是一个覆盖单元，因此两者
/// 共用一条管线和一次绘制调用。
const ICON_GLYPHS: [&str; 8] = ["●", "◆", "▲", "■", "★", "✚", "✈", "⚑"];
/// 为本帧所有可见图标元素构建屏幕四边形。
///
/// 与标签不同，图标不做避让：它们锚定在确切的地理位置，移动位置会误导
/// 用户；因此只做“投影 + 视口裁剪”。
///
/// # 参数
///
/// 与 [`layout`] 相同的相机/模式/视口上下文，外加 `library`（已加载的
/// 图标资源，用于取 UV）。
///
/// # 返回
///
/// 图标四边形列表；没有可见图标时为空。
///
/// # 与标签的差异
///
/// 图标不参与避让、不做描边合成、也不产生可交互盒子：它们只是贴在锚点上的
/// 装饰。因此本函数的逻辑比 [`layout`] 简单得多。
pub fn layout_icons(
    document: &PlotDocument,
    library: &IconLibrary,
    camera: &PlotCamera,
    copies: &[f64],
    anchor_plane: [f64; 2],
    mode: SceneMode,
    ellipsoid: Ellipsoid,
    screen: [f32; 2],
    engine: &mut TextEngine,
) -> Vec<TextInstance> {
    let mut instances = Vec::new();
    for id in document.draw_list() {
        // 只处理图标元素，其余类型直接跳过。
        //
        // 图标走绘制顺序（与 plot 其它元素一致），因此后加的图标自然压在前
        // 面图标之上，不需要额外的层级字段。
        let Some(PlotElement::Icon(icon)) = document.element(id) else {
            continue;
        };
        let world: [f32; 3] = match mode {
            SceneMode::Plane => {
                let point = lonlat_to_plane(icon.lon, icon.lat);
                [
                    (point[0] - anchor_plane[0]) as f32,
                    (point[1] - anchor_plane[1]) as f32,
                    0.0,
                ]
            }
            SceneMode::Globe => {
                // 图标与标签用同样的抬升量，保证两者深度关系一致。
                let point = ellipsoid.point(icon.lon, icon.lat, LIFT_M);
                [point[0] as f32, point[1] as f32, point[2] as f32]
            }
        };
        let mut centre = project(camera, world, screen);
        if mode == SceneMode::Plane {
            // 与标签一致：优先选择落在屏幕上的世界复制体。
            centre = copies.iter().find_map(|offset| {
                let shifted = project(
                    camera,
                    [world[0] + *offset as f32, world[1], world[2]],
                    screen,
                )?;
                on_screen(shifted, screen).then_some(shifted)
            });
        }
        let Some(centre) = centre else {
            continue;
        };
        // 投影成功但落在视口外：直接丢弃，省掉后续绘制。
        if !on_screen(centre, screen) {
            continue;
        }
        let rotation = icon.rotation_deg.to_radians();
        if let Some(uv) = icon.asset.and_then(|asset| library.uv(asset)) {
            // 已加载的 PNG/SVG 资源：一个四边形即可。`rot_pad.y` 在
            // “保留作者颜色”和“乘以着色”之间切换。
            //
            // keep = 1.0 表示着色器直接采样资源颜色；keep = 0.0 表示把 `color`
            // 乘上去。未指定 tint 时才保留原色。
            let (color, keep) = match icon.tint {
                Some(tint) => (tint, 0.0),
                None => ([1.0, 1.0, 1.0, 1.0], 1.0),
            };
            instances.push(TextInstance {
                center_size: [centre[0], centre[1], icon.size_px, icon.size_px],
                rot_pad: [rotation, keep, 0.0, 0.0],
                uv_rect: uv,
                color,
            });
            continue;
        }
        // 没有资源时回退到内置字形：按索引取模选符号。
        let glyph = ICON_GLYPHS[(icon.icon as usize) % ICON_GLYPHS.len()];
        let layout = engine.layout_line(glyph, icon.size_px, icon.resolved_stroke(), [0.0, 0.0]);
        // 字形按“中心对齐锚点”摆放，因此减去半个宽高。
        let origin = [
            centre[0] - layout.width * 0.5,
            centre[1] - layout.height * 0.5,
        ];
        for quad in layout.quads {
            instances.push(TextInstance {
                center_size: [
                    origin[0] + quad.offset[0] + quad.size[0] * 0.5,
                    origin[1] + quad.offset[1] + quad.size[1] * 0.5,
                    quad.size[0],
                    quad.size[1],
                ],
                rot_pad: [rotation, 0.0, 0.0, 0.0],
                uv_rect: quad.uv,
                color: quad.color,
            });
        }
    }
    instances
}

// ---------------------------------------------------------------------------
// 单元测试：避让、屏幕裁剪、引线方向与表格文本生成。
//
// 这里只测试纯几何/文本逻辑，不构造 GPU 资源：布局函数本身不接触 GPU，
// 因此测试可以在没有适配器的环境里跑。需要投影的用例没有覆盖——它们由
// plot 场景的集成测试负责。
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// 首选位置与已放置标签重叠时，应向下推到第一个空位。
    ///
    /// 候选序列的第二个位置正好是“向下一个步长”，因此这里期望 144。
    #[test]
    fn declutter_pushes_a_colliding_label_down() {
        let screen = [800.0, 600.0];
        // 已占用的矩形覆盖 y 100..140，因此步长 40 + 4 后的 144 是第一个空位。
        let first = [100.0, 100.0, 220.0, 140.0];
        let origin = place([0.0, 0.0], [100.0, 100.0], [120.0, 40.0], screen, &[first]);
        assert_eq!(origin, Some([100.0, 144.0]));
    }

    /// 所有候选位置都越界时应返回 `None`（本帧不画）。
    ///
    /// 注意“放弃”是合法结果，调用方必须能处理 `None`，而不是 unwrap。
    #[test]
    fn off_screen_placement_is_rejected() {
        let screen = [200.0, 200.0];
        // 锚点已在右下角，任何候选都会越过 4 px 边距。
        assert_eq!(
            place([0.0, 0.0], [190.0, 190.0], [60.0, 30.0], screen, &[]),
            None
        );
    }

    /// 锚点在外时，最近边缘点应落在矩形边界上，且 `rect_contains` 为假。
    ///
    /// 这两个函数共同决定“要不要画引线”：只有锚点在底板外才画。
    #[test]
    fn leader_direction_matches_the_anchor() {
        let rect = [0.0, 0.0, 100.0, 50.0];
        let anchor = [200.0, 25.0];
        // 锚点在矩形右侧，最近点就是右边缘同高度的点。
        assert_eq!(nearest_edge_point(rect, anchor), [100.0, 25.0]);
        assert!(!rect_contains(rect, anchor));
    }

    /// Detail 模式按列优先把表格切成行：2 列 4 项 -> 标题 + 2 行。
    ///
    /// 行号构成是 `index = column * per_column + row`，因此第 1 行（row=1）
    /// 汇总的是每列的第 2 个条目。
    #[test]
    fn detail_rows_are_split_across_columns() {
        let spec = crate::scene::plot::LabelSpec::table(
            "Unit A",
            [
                ("range", "120 km"),
                ("speed", "240 kt"),
                ("fuel", "80%"),
                ("crew", "12"),
            ],
            2,
        );
        let lines = label_lines(&spec);
        assert_eq!(lines.len(), 3); // 标题 + 每列两行
        assert!(lines[0].0.contains("Unit A"));
        // 列优先：第 2 行（索引 1）应同时包含第 1 列与第 2 列的第 1 项。
        assert!(lines[1].0.contains("range") && lines[1].0.contains("fuel"));
    }

    /// 逐标签样式覆盖：标题与正文各自使用指定的字号和颜色。
    ///
    /// 该用例保证 `LabelSpec` 的覆盖字段不会被默认值吞掉。
    #[test]
    fn label_style_sets_sizes_and_colours() {
        let mut spec = crate::scene::plot::LabelSpec::table("Unit A", [("range", "120 km")], 1);
        spec.font_px = Some(20.0);
        spec.title_px = Some(26.0);
        spec.text_color = Some([1.0, 0.0, 0.0, 1.0]);
        spec.title_color = Some([0.0, 1.0, 0.0, 1.0]);
        let lines = label_lines(&spec);
        // 第 0 行是标题，第 1 行是正文。
        assert_eq!(lines[0].1, 26.0);
        assert_eq!(lines[0].2, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(lines[1].1, 20.0);
        assert_eq!(lines[1].2, [1.0, 0.0, 0.0, 1.0]);
    }
}
