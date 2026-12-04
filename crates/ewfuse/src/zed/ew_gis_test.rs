//! `ew_gis_test`：在 GPUI 窗口中逐类验证 ew_gis 的标绘接口。
//!
//! 每个标绘类型一个 tab，tab 内可以调整数量、顶点数、填充/描边/标签等参数，
//! 点击“运行当前”后直接调用 `ew_gis` 的公开 API，并显示断言、耗时与失败原因。
//! 测试在 UI 线程同步执行，数据量保持可控；性能 tab 用 10k 点做基线。

use std::time::Instant;

use ew_gis::math::geo::Ellipsoid;
use ew_gis::scene::SceneMode;
use ew_gis::scene::plot::{
    ArrowHead, CommonStyle, CurveKind, DashStyle, DemoShapes, Element, ElementId, ElementKind,
    FillStyle, LabelSpec, LineArrow, PlotDocument, PlotElement, PointElement, PointShape,
    SearchAreaKind,
};
use gpui::{
    App, AppContext as _, Context, IntoElement, Render, TitlebarOptions, Window, WindowBounds,
    WindowKind, WindowOptions, div, prelude::*, px, size,
};

/// `ZED_EW_GIS_TEST_OPEN=1` 启动时打开测试窗口，便于脚本化验收。
pub const ENV_OPEN: &str = "ZED_EW_GIS_TEST_OPEN";

/// 标绘测试 tab；顺序就是窗口中的标签顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestTab {
    Point,
    Line,
    Area,
    Rectangle,
    Ellipse,
    Arrow,
    Arc,
    Curve,
    Sector,
    SearchArea,
    Label,
    Icon,
    GroupOrder,
    Style,
    BatchPerformance,
}

impl TestTab {
    /// 全部 tab，顺序固定，UI 与索引映射都依赖它。
    pub const ALL: [Self; 15] = [
        Self::Point,
        Self::Line,
        Self::Area,
        Self::Rectangle,
        Self::Ellipse,
        Self::Arrow,
        Self::Arc,
        Self::Curve,
        Self::Sector,
        Self::SearchArea,
        Self::Label,
        Self::Icon,
        Self::GroupOrder,
        Self::Style,
        Self::BatchPerformance,
    ];

    /// 标签短名。
    pub fn label(self) -> &'static str {
        match self {
            Self::Point => "点",
            Self::Line => "线",
            Self::Area => "面",
            Self::Rectangle => "矩形",
            Self::Ellipse => "椭圆",
            Self::Arrow => "箭头",
            Self::Arc => "圆弧",
            Self::Curve => "曲线",
            Self::Sector => "扇区",
            Self::SearchArea => "搜索区",
            Self::Label => "标签",
            Self::Icon => "图标",
            Self::GroupOrder => "组合/顺序",
            Self::Style => "样式",
            Self::BatchPerformance => "批量/性能",
        }
    }

    /// tab 的索引，用于 `reports` 数组。
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|candidate| *candidate == self)
            .unwrap_or(0)
    }

    /// tab 的说明。
    pub fn detail(self) -> &'static str {
        match self {
            Self::Point => "添加、形状、尺寸、选择与删除",
            Self::Line => "折线、虚线、线端箭头、顶点",
            Self::Area => "多边形、填充样式、顶点",
            Self::Rectangle => "中心/尺寸/旋转/渐变",
            Self::Ellipse => "半轴、旋转、样式",
            Self::Arrow => "头部形态、尾宽、内顶点箭头",
            Self::Arc => "圆弧、角度、描边",
            Self::Curve => "Bezier/Cardinal/闭合曲线",
            Self::Sector => "扇区、半径、角度",
            Self::SearchArea => "Polygon/Parallel/Sector/Cluster",
            Self::Label => "字体、描边、内联、最大宽度",
            Self::Icon => "图标元素、尺寸、样式",
            Self::GroupOrder => "组合、层级、复制粘贴、撤销",
            Self::Style => "FillStyle/DashStyle/CommonStyle",
            Self::BatchPerformance => "10k 批量增删、改样式、几何构建",
        }
    }
}

/// 一次 tab 运行的参数。
#[derive(Clone, Debug)]
pub struct TestSettings {
    /// 每个 tab 创建的元素数量。
    pub count: usize,
    /// 折线/面的顶点数。
    pub vertices: usize,
    /// 是否设置填充。
    pub fill: bool,
    /// 是否设置描边。
    pub stroke: bool,
    /// 是否设置标签。
    pub label: bool,
    /// 是否使用渐变填充。
    pub gradient: bool,
}

impl Default for TestSettings {
    fn default() -> Self {
        Self {
            count: 3,
            vertices: 5,
            fill: true,
            stroke: true,
            label: false,
            gradient: false,
        }
    }
}

/// 一个 tab 的运行结果。
#[derive(Clone, Debug)]
pub struct TestReport {
    pub tab: TestTab,
    pub passed: usize,
    pub failed: usize,
    pub duration_ms: f64,
    pub lines: Vec<String>,
}

impl TestReport {
    fn new(tab: TestTab) -> Self {
        Self {
            tab,
            passed: 0,
            failed: 0,
            duration_ms: 0.0,
            lines: Vec::new(),
        }
    }

    fn check(&mut self, condition: bool, message: impl Into<String>) {
        let message = message.into();
        if condition {
            self.passed += 1;
        } else {
            self.failed += 1;
            self.lines.push(format!("FAIL: {message}"));
        }
    }

    fn note(&mut self, message: impl Into<String>) {
        self.lines.push(message.into());
    }

    fn is_ok(&self) -> bool {
        self.failed == 0
    }
}

/// 运行指定 tab。
pub fn run_tab(tab: TestTab, settings: &TestSettings) -> TestReport {
    let started = Instant::now();
    let mut report = TestReport::new(tab);
    match tab {
        TestTab::Point => run_point(&mut report, settings),
        TestTab::Line => run_line(&mut report, settings),
        TestTab::Area => run_area(&mut report, settings),
        TestTab::Rectangle => run_rectangle(&mut report, settings),
        TestTab::Ellipse => run_ellipse(&mut report, settings),
        TestTab::Arrow => run_arrow(&mut report, settings),
        TestTab::Arc => run_arc(&mut report, settings),
        TestTab::Curve => run_curve(&mut report, settings),
        TestTab::Sector => run_sector(&mut report, settings),
        TestTab::SearchArea => run_search_area(&mut report, settings),
        TestTab::Label => run_label(&mut report, settings),
        TestTab::Icon => run_icon(&mut report, settings),
        TestTab::GroupOrder => run_group_order(&mut report, settings),
        TestTab::Style => run_style(&mut report, settings),
        TestTab::BatchPerformance => run_batch_performance(&mut report, settings),
    }
    report.duration_ms = started.elapsed().as_secs_f64() * 1000.0;
    report
}

fn new_document() -> PlotDocument {
    PlotDocument::new(DemoShapes::empty())
}

fn layer(document: &PlotDocument) -> ew_gis::scene::plot::LayerId {
    document.layers().default_layer()
}

fn style(settings: &TestSettings) -> CommonStyle {
    CommonStyle {
        fill: [0.2, 0.6, 0.9, 0.55],
        stroke: [0.8, 0.95, 1.0, 1.0],
        stroke_px: if settings.stroke { 2.0 } else { 0.0 },
    }
}

fn apply_style(document: &mut PlotDocument, id: ElementId, settings: &TestSettings) {
    if let Some(element) = document.element_mut(id) {
        element.set_style(style(settings));
    }
}

fn apply_fill_style(document: &mut PlotDocument, id: ElementId, fill: FillStyle) {
    if let Some(element) = document.element_mut(id) {
        match element {
            PlotElement::Area(area) => area.set_fill_style(fill),
            PlotElement::Rectangle(rectangle) => rectangle.set_fill_style(fill),
            PlotElement::Ellipse(ellipse) => ellipse.set_fill_style(fill),
            PlotElement::Arrow(arrow) => arrow.set_fill_style(fill),
            PlotElement::Sector(sector) => sector.set_fill_style(fill),
            PlotElement::Curve(curve) => curve.set_fill_style(fill),
            _ => {}
        }
    }
}

fn geometry(document: &PlotDocument) -> ew_gis::scene::plot::PlotGeometry {
    ew_gis::scene::plot::PlotGeometry::from_document(
        document,
        SceneMode::Plane,
        Ellipsoid::WGS84,
    )
}

fn add_label_if_needed(
    document: &mut PlotDocument,
    layer: ew_gis::scene::plot::LayerId,
    settings: &TestSettings,
    lon: f64,
    lat: f64,
) {
    if settings.label {
        document.add_label(layer, lon, lat, LabelSpec::simple("测试标签"));
    }
}

fn run_point(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let mut ids = Vec::new();
    for index in 0..settings.count.max(1) {
        let lon = 116.0 + index as f64 * 0.01;
        let id = document.add_point(layer, lon, 39.0, 8.0);
        if let Some(PlotElement::Point(point)) = document.element_mut(id) {
            point.set_shape(match index % 3 {
                0 => PointShape::Disc,
                1 => PointShape::Square,
                _ => PointShape::Diamond,
            });
        }
        apply_style(&mut document, id, settings);
        add_label_if_needed(&mut document, layer, settings, lon, 39.0);
        ids.push(id);
    }
    report.check(
        document.elements().len() >= settings.count.max(1),
        "点元素数量",
    );
    let built = geometry(&document);
    report.check(
        built.points.len() >= settings.count.max(1),
        "点几何实例数量",
    );
    if let Some(id) = ids.first().copied() {
        document.select_elements([id], ew_gis::scene::plot::SelectionMode::Replace);
        report.check(document.selected_elements() == vec![id], "选择单个点");
        let duplicated = document.duplicate_elements(&[id], [0.01, 0.01]);
        report.check(duplicated.len() == 1, "复制点");
        report.check(document.undo_element_edit(), "撤销复制");
        report.check(document.remove_elements([id]) == 1, "删除点");
    }
}

fn run_line(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let vertices = settings.vertices.max(2);
    for index in 0..settings.count.max(1) {
        let points = (0..vertices)
            .map(|point| [116.0 + index as f64 * 0.02 + point as f64 * 0.005, 39.0 + point as f64 * 0.003])
            .collect();
        let id = document.add_line(layer, points);
        if let Some(PlotElement::Line(line)) = document.element_mut(id) {
            line.set_arrows(LineArrow::Both, 20_000.0);
            line.set_arrow_head_width_m(8_000.0);
            line.set_dash(DashStyle::Dashed {
                dash_m: 400.0,
                gap_m: 200.0,
            });
        }
        apply_style(&mut document, id, settings);
    }
    report.check(!document.elements().is_empty(), "线元素数量");
    let built = geometry(&document);
    report.check(!built.lines.is_empty(), "线几何实例");
    report.check(!built.fill.is_empty(), "线端箭头填充");
}

fn run_area(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let offset = index as f64 * 0.01;
        let ring = vec![
            [116.0 + offset, 39.0],
            [116.02 + offset, 39.0],
            [116.02 + offset, 39.02],
            [116.0 + offset, 39.02],
        ];
        let id = document.add_area(layer, ring);
        apply_fill_style(
            &mut document,
            id,
            if settings.gradient {
                FillStyle::LinearGradient {
                    start: [1.0, 0.2, 0.2, 1.0],
                    end: [0.2, 0.4, 1.0, 1.0],
                    angle_deg: 30.0,
                }
            } else {
                FillStyle::Solid
            },
        );
        apply_style(&mut document, id, settings);
    }
    report.check(!document.elements().is_empty(), "面元素数量");
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "面填充几何");
    if let Some(PlotElement::Area(area)) = document.elements().first().cloned() {
        report.check(area.ring.len() >= 3, "面环有效");
    }
}

fn run_rectangle(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id = document.add_rectangle(
            layer,
            116.0 + index as f64 * 0.01,
            39.0,
            50_000.0,
            30_000.0,
        );
        if let Some(PlotElement::Rectangle(rectangle)) = document.element_mut(id) {
            rectangle.set_rotation_deg(15.0);
            rectangle.set_fill_style(FillStyle::LinearGradient {
                start: [1.0, 0.4, 0.1, 1.0],
                end: [0.1, 0.5, 1.0, 1.0],
                angle_deg: 45.0,
            });
        }
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "矩形填充几何");
    report.check(document.elements().len() == settings.count.max(1), "矩形数量");
}

fn run_ellipse(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id = document.add_ellipse(
            layer,
            116.0 + index as f64 * 0.01,
            39.0,
            40_000.0,
            20_000.0,
        );
        if let Some(PlotElement::Ellipse(ellipse)) = document.element_mut(id) {
            ellipse.set_rotation_deg(20.0);
            ellipse.set_fill_style(FillStyle::Checker { cell_px: 12.0 });
        }
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "椭圆填充几何");
    report.check(!built.lines.is_empty(), "椭圆描边几何");
}

fn run_arrow(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let heads = [
        ArrowHead::End,
        ArrowHead::Both,
        ArrowHead::Dovetail,
        ArrowHead::DovetailBoth,
    ];
    for index in 0..settings.count.max(1) {
        let id = document.add_arrow_with_head(
            layer,
            vec![
                [116.0 + index as f64 * 0.02, 39.0],
                [116.01 + index as f64 * 0.02, 39.01],
                [116.02 + index as f64 * 0.02, 39.0],
            ],
            20_000.0,
            heads[index % heads.len()],
        );
        if let Some(PlotElement::Arrow(arrow)) = document.element_mut(id) {
            arrow.set_tail_width_m(5_000.0);
            arrow.set_head_size_m(60_000.0, 50_000.0);
            arrow.set_vertex_heads(true);
        }
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "箭头填充几何");
    report.check(document.elements().len() == settings.count.max(1), "箭头数量");
}

fn run_arc(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id = document.add_arc(
            layer,
            116.0 + index as f64 * 0.01,
            39.0,
            80_000.0,
            0.0,
            180.0,
        );
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.lines.is_empty(), "圆弧描边几何");
    report.check(document.elements().len() == settings.count.max(1), "圆弧数量");
}

fn run_curve(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let kinds = [CurveKind::Bezier, CurveKind::Cardinal, CurveKind::Closed];
    for index in 0..settings.count.max(1) {
        let id = document.add_curve(
            layer,
            vec![
                [116.0 + index as f64 * 0.02, 39.0],
                [116.01 + index as f64 * 0.02, 39.02],
                [116.02 + index as f64 * 0.02, 39.0],
            ],
            kinds[index % kinds.len()],
        );
        if let Some(PlotElement::Curve(curve)) = document.element_mut(id) {
            curve.set_arrows(LineArrow::End, 20_000.0);
        }
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.lines.is_empty(), "曲线描边几何");
    report.check(!built.fill.is_empty(), "曲线箭头/闭合填充");
}

fn run_sector(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id = document.add_sector(
            layer,
            116.0 + index as f64 * 0.01,
            39.0,
            100_000.0,
            0.0,
            90.0,
        );
        if let Some(PlotElement::Sector(sector)) = document.element_mut(id) {
            sector.set_sweep(15.0, 75.0);
            sector.set_fill_style(FillStyle::LinearGradient {
                start: [0.1, 0.6, 1.0, 1.0],
                end: [1.0, 0.7, 0.1, 1.0],
                angle_deg: 0.0,
            });
        }
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "扇区填充几何");
    report.check(!built.lines.is_empty(), "扇区描边几何");
}

fn run_search_area(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let kinds = [
        SearchAreaKind::polygon(vec![[116.0, 39.0], [116.1, 39.0], [116.1, 39.1]]),
        SearchAreaKind::parallel(vec![[116.0, 39.0], [116.2, 39.2]], 20_000.0),
        SearchAreaKind::sector(116.0, 39.0, 100_000.0, 0.0, 90.0),
        SearchAreaKind::cluster(116.0, 39.0, 30_000.0),
    ];
    for (index, kind) in kinds.into_iter().enumerate() {
        if index >= settings.count.max(1) {
            break;
        }
        let id = document.add_search_area(layer, kind);
        if let Some(PlotElement::SearchArea(area)) = document.element_mut(id) {
            area.set_parallel_width(25_000.0);
        }
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "搜索区填充几何");
    report.check(document.elements().len() >= settings.count.min(4).max(1), "搜索区数量");
}

fn run_label(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let mut spec = LabelSpec::simple(format!("目标 {}", index + 1));
        spec.font_px = Some(14.0);
        spec.max_width_px = Some(120.0);
        spec.rotation_deg = 15.0;
        spec.inline = index % 2 == 0;
        let id = document.add_label(layer, 116.0 + index as f64 * 0.01, 39.0, spec);
        if let Some(PlotElement::Label(label)) = document.element_mut(id) {
            label.set_text_outline([0.0, 0.0, 0.0, 1.0], 2.0);
            label.set_max_lines(2);
        }
    }
    report.check(document.elements().len() == settings.count.max(1), "标签数量");
    if let Some(PlotElement::Label(label)) = document.elements().first() {
        if let Some(spec) = label.label() {
            report.check(spec.max_width_px == Some(120.0), "标签最大宽度");
            report.check(spec.text_outline.is_some(), "标签描边");
        }
    }
}

fn run_icon(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id = document.add_icon(layer, 116.0 + index as f64 * 0.01, 39.0, 32.0, 0);
        apply_style(&mut document, id, settings);
    }
    report.check(document.elements().len() == settings.count.max(1), "图标数量");
    report.check(
        document
            .elements()
            .iter()
            .all(|element| element.kind() == ElementKind::Icon),
        "图标类型",
    );
}

fn run_group_order(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let ids: Vec<_> = (0..settings.count.max(3))
        .map(|index| document.add_point(layer, 116.0 + index as f64 * 0.01, 39.0, 8.0))
        .collect();
    document.select_elements(ids.iter().copied(), ew_gis::scene::plot::SelectionMode::Replace);
    let group = document.group_elements(&ids);
    report.check(group.is_some(), "组合元素");
    if let Some(group) = group {
        report.check(document.ungroup_elements(group) > 0, "解组元素");
    }
    report.check(document.set_element_order(ids[0], i32::MAX / 2), "调整层级");
    report.check(document.copy_selected() > 0, "复制选择");
    let pasted = document.paste_clipboard([0.01, 0.01]);
    report.check(!pasted.is_empty(), "粘贴");
    report.check(document.undo_element_edit(), "撤销粘贴");
    report.check(document.redo_element_edit(), "重做粘贴");
    let removed = document.remove_elements(ids.iter().copied());
    report.check(removed >= ids.len(), "批量删除");
}

fn run_style(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let styles = [
        FillStyle::Solid,
        FillStyle::Hatch {
            spacing_px: 8.0,
            thickness_px: 2.0,
            angle_deg: 45.0,
        },
        FillStyle::CrossHatch {
            spacing_px: 10.0,
            thickness_px: 1.5,
            angle_deg: 30.0,
        },
        FillStyle::Dots {
            spacing_px: 12.0,
            radius_px: 2.0,
        },
        FillStyle::LinearGradient {
            start: [1.0, 0.0, 0.0, 1.0],
            end: [0.0, 0.6, 1.0, 1.0],
            angle_deg: 20.0,
        },
        FillStyle::Checker { cell_px: 10.0 },
    ];
    for (index, fill) in styles.into_iter().enumerate() {
        let id = document.add_rectangle(
            layer,
            116.0 + index as f64 * 0.01,
            39.0,
            30_000.0,
            20_000.0,
        );
        apply_fill_style(&mut document, id, fill);
    }
    let line = document.add_line(layer, vec![[116.0, 39.0], [116.1, 39.1]]);
    if let Some(PlotElement::Line(line)) = document.element_mut(line) {
        line.set_dash(DashStyle::Dotted {
            dash_m: 400.0,
            gap_m: 200.0,
        });
    }
    apply_style(&mut document, line, settings);
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "填充样式几何");
    report.check(!built.lines.is_empty(), "描边样式几何");
    report.check(document.elements().len() == styles.len() + 1, "样式元素数量");
}

fn run_batch_performance(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let count = 10_000usize;
    let points = (0..count).map(|index| {
        PlotElement::Point(PointElement::new(
            ElementId(0),
            layer,
            (index % 360) as f64 - 180.0,
            (index / 360) as f64 * 0.1 - 80.0,
            4.0,
        ))
    });
    let started = Instant::now();
    let ids = document.add_elements(points);
    let insert_ms = started.elapsed().as_secs_f64() * 1000.0;
    report.check(ids.len() == count, "10k 批量插入");
    report.check(insert_ms < 5_000.0, format!("插入耗时 {insert_ms:.1} ms"));

    let started = Instant::now();
    let styled = document.set_elements_style(
        ids.iter().copied(),
        CommonStyle {
            fill: [1.0, 0.2, 0.1, 1.0],
            stroke: [1.0, 1.0, 1.0, 1.0],
            stroke_px: if settings.stroke { 2.0 } else { 0.0 },
        },
    );
    let style_ms = started.elapsed().as_secs_f64() * 1000.0;
    report.check(styled == count, "10k 批量样式");

    let started = Instant::now();
    let built = geometry(&document);
    let geometry_ms = started.elapsed().as_secs_f64() * 1000.0;
    report.check(!built.points.is_empty(), "10k 几何构建");
    report.note(format!(
        "insert {insert_ms:.1} ms, style {style_ms:.1} ms, geometry {geometry_ms:.1} ms"
    ));
    document.remove_elements(ids);
}

/// 测试窗口状态。
pub struct EwGisTestView {
    active: TestTab,
    settings: TestSettings,
    reports: Vec<Option<TestReport>>,
    status: String,
}

impl EwGisTestView {
    /// 创建测试窗口。
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self {
            active: TestTab::Point,
            settings: TestSettings::default(),
            reports: vec![None; TestTab::ALL.len()],
            status: "选择 tab，调整参数，点击“运行当前”。".to_owned(),
        }
    }

    fn run_active(&mut self) {
        let report = run_tab(self.active, &self.settings);
        self.status = format!(
            "{}: {} passed / {} failed / {:.1} ms",
            report.tab.label(),
            report.passed,
            report.failed,
            report.duration_ms
        );
        let index = report.tab.index();
        self.reports[index] = Some(report);
    }

    fn run_all(&mut self) {
        for tab in TestTab::ALL {
            let report = run_tab(tab, &self.settings);
            self.reports[tab.index()] = Some(report);
        }
        self.status = "全部 tab 已运行".to_owned();
    }

    fn tab_button(&self, tab: TestTab, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.active == tab;
        div()
            .id(format!("ew-gis-test-tab-{tab:?}"))
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(if active {
                gpui::rgb(0x2f6feb)
            } else {
                gpui::rgb(0x24262b)
            })
            .text_color(gpui::white())
            .on_click(cx.listener(move |view, _, _, cx| {
                view.active = tab;
                view.status = format!("{}: {}", tab.label(), tab.detail());
                cx.notify();
            }))
            .child(tab.label())
    }

    fn control_button(
        &self,
        label: &'static str,
        action: impl Fn(&mut Self) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(format!("ew-gis-test-control-{label}"))
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(gpui::rgb(0x30343b))
            .text_color(gpui::white())
            .on_click(cx.listener(move |view, _, _, cx| {
                action(view);
                cx.notify();
            }))
            .child(label)
    }

    fn render_report(&self) -> impl IntoElement {
        let report = self.reports[self.active.index()].as_ref();
        let (summary, color) = match report {
            Some(report) if report.is_ok() => (
                format!("PASS · {} 项 · {:.1} ms", report.passed, report.duration_ms),
                gpui::rgb(0x5bd68a),
            ),
            Some(report) => (
                format!(
                    "FAIL · {} passed / {} failed · {:.1} ms",
                    report.passed, report.failed, report.duration_ms
                ),
                gpui::rgb(0xff6b6b),
            ),
            None => ("尚未运行".to_owned(), gpui::rgb(0xb8bcc6)),
        };
        let lines = report.map(|report| report.lines.clone()).unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_color(color).child(summary))
            .child(
                div()
                    .id("ew-gis-test-report")
                    .max_h(px(280.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(
                        lines
                            .into_iter()
                            .map(|line| div().text_color(gpui::rgb(0xd7dae1)).child(line)),
                    ),
            )
    }
}

impl Render for EwGisTestView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.active;
        let mut tabs = Vec::new();
        for tab in TestTab::ALL {
            tabs.push(self.tab_button(tab, cx));
        }
        div()
            .size_full()
            .bg(gpui::rgb(0x101114))
            .text_color(gpui::white())
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xl()
                    .child("EW GIS API Test"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(gpui::rgb(0xb8bcc6))
                    .child(active.detail()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(tabs),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(format!(
                        "数量 {} / 顶点 {}",
                        self.settings.count, self.settings.vertices
                    ))
                    .child(self.control_button("数量 -", |view| {
                        view.settings.count = view.settings.count.saturating_sub(1).max(1);
                    }, cx))
                    .child(self.control_button("数量 +", |view| {
                        view.settings.count = (view.settings.count + 1).min(100);
                    }, cx))
                    .child(self.control_button("顶点 -", |view| {
                        view.settings.vertices = view.settings.vertices.saturating_sub(1).max(2);
                    }, cx))
                    .child(self.control_button("顶点 +", |view| {
                        view.settings.vertices = (view.settings.vertices + 1).min(64);
                    }, cx))
                    .child(self.control_button(
                        if self.settings.fill { "填充 [x]" } else { "填充 [ ]" },
                        |view| {
                            view.settings.fill = !view.settings.fill;
                        },
                        cx,
                    ))
                    .child(self.control_button(
                        if self.settings.stroke { "描边 [x]" } else { "描边 [ ]" },
                        |view| {
                            view.settings.stroke = !view.settings.stroke;
                        },
                        cx,
                    ))
                    .child(self.control_button(
                        if self.settings.label { "标签 [x]" } else { "标签 [ ]" },
                        |view| {
                            view.settings.label = !view.settings.label;
                        },
                        cx,
                    ))
                    .child(self.control_button("运行当前", |view| view.run_active(), cx))
                    .child(self.control_button("运行全部", |view| view.run_all(), cx)),
            )
            .child(div().text_color(gpui::rgb(0xb8bcc6)).child(self.status.clone()))
            .child(self.render_report())
    }
}

impl Drop for EwGisTestView {
    fn drop(&mut self) {}
}

/// 打开测试窗口，或将已存在的窗口置前。
pub fn open(cx: &mut App) {
    if let Some(existing) = cx
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<EwGisTestView>())
    {
        if let Err(error) = existing.update(cx, |_, window, _| window.activate_window()) {
            log::warn!("[ew-gis-test] could not focus the window: {error}");
        }
        return;
    }

    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("EW GIS API Test".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_bounds: Some(WindowBounds::centered(
            None,
            size(px(1180.), px(760.)),
            cx,
        )),
        kind: WindowKind::Normal,
        ..Default::default()
    };
    match cx.open_window(options, |window, cx| {
        cx.new(|cx| EwGisTestView::new(window, cx)).into()
    }) {
        Ok(_) => log::info!("[ew-gis-test] window opened"),
        Err(error) => log::error!("[ew-gis-test] could not open the window: {error}"),
    }
}

/// 注册启动环境变量。
pub fn init(cx: &mut App) {
    if std::env::var(ENV_OPEN).is_ok_and(|value| value != "0") {
        cx.defer(open);
    }
}
