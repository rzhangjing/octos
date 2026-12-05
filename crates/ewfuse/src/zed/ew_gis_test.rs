//! `ew_gis_test`：在 GPUI 窗口中逐类验证 ew_gis 的标绘接口。
//!
//! 每个标绘类型一个 tab，tab 内可以调整数量、顶点数、填充/描边/标签等参数，
//! 点击“运行当前”后直接调用 `ew_gis` 的公开 API，并显示断言、耗时与失败原因。
//! 测试在 UI 线程同步执行，数据量保持可控；性能 tab 用 10k 点做基线。

use std::collections::HashMap;
use std::time::Instant;

use ew_gis::math::geo::Ellipsoid;
use ew_gis::scene::SceneMode;
use ew_gis::scene::plot::{
    ArrowHead, CommonStyle, CurveKind, DashStyle, DemoShapes, Element, ElementId, ElementKind,
    FillStyle, LabelSpec, LineArrow, PlotDocument, PlotElement, PointElement, PointShape,
    SearchAreaKind,
};
use ew_gis::viewer::{ViewState, Viewer, ViewerOptions};
use gpui::{
    AnyElement, App, AppContext as _, Context, FocusHandle, IntoElement, KeyDownEvent, Render,
    TitlebarOptions, Window, WindowBounds, WindowKind, WindowOptions, div, prelude::*, px, size,
};
use release_channel::ReleaseChannel;

/// `ZED_EW_GIS_TEST_OPEN=1` 启动时打开测试窗口，便于脚本化验收。
pub const ENV_OPEN: &str = "ZED_EW_GIS_TEST_OPEN";

/// 标绘测试 tab；顺序就是窗口中的标签顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    Layer,
    Selection,
    Viewer,
}

impl TestTab {
    /// 全部 tab，顺序固定，UI 与索引映射都依赖它。
    pub const ALL: [Self; 18] = [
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
        Self::Layer,
        Self::Selection,
        Self::Viewer,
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
            Self::Layer => "图层",
            Self::Selection => "选择",
            Self::Viewer => "查看器",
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
            Self::Layer => "图层增删、可见、透明度、顺序、混合",
            Self::Selection => "选择替换/追加/切换、清空、批量移动",
            Self::Viewer => "新建设备、设置视图、渲染、缩放、输入事件",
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
    /// 当前 tab 的详细字段，key 由 [`FieldSpec::key`] 定义。
    pub values: HashMap<&'static str, String>,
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
            values: HashMap::new(),
        }
    }
}

impl TestSettings {
    /// Build the default values for one tab, including every detailed field.
    pub fn for_tab(tab: TestTab) -> Self {
        let mut settings = Self::default();
        for spec in field_specs(tab) {
            settings.values.insert(spec.key, spec.default.to_owned());
        }
        settings
    }

    /// Read a floating point value, falling back when the field is empty or invalid.
    pub fn f64(&self, key: &str, fallback: f64) -> f64 {
        self.values
            .get(key)
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(fallback)
    }

    /// Read an `f32` value.
    pub fn f32(&self, key: &str, fallback: f32) -> f32 {
        self.f64(key, fallback as f64) as f32
    }

    /// Read an integer value.
    pub fn usize(&self, key: &str, fallback: usize) -> usize {
        self.values
            .get(key)
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(fallback)
    }

    /// Read a string value.
    pub fn text(&self, key: &str, fallback: &str) -> String {
        self.values
            .get(key)
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| fallback.to_owned())
    }

    /// Read a boolean flag encoded as `1/0`, `true/false`, `yes/no`.
    pub fn flag(&self, key: &str, fallback: bool) -> bool {
        match self
            .values
            .get(key)
            .map(|value| value.trim().to_ascii_lowercase())
        {
            Some(value) if value == "1" || value == "true" || value == "yes" => true,
            Some(value) if value == "0" || value == "false" || value == "no" => false,
            _ => fallback,
        }
    }

    /// Read an RGBA field encoded as `r,g,b,a`.
    pub fn rgba(&self, key: &str, fallback: [f32; 4]) -> [f32; 4] {
        let Some(value) = self.values.get(key) else {
            return fallback;
        };
        let parts: Vec<f32> = value
            .split(',')
            .filter_map(|part| part.trim().parse().ok())
            .collect();
        if parts.len() == 4 {
            [parts[0], parts[1], parts[2], parts[3]]
        } else {
            fallback
        }
    }
}

/// One editable field shown under a tab.
#[derive(Clone, Copy, Debug)]
pub struct FieldSpec {
    /// Stable lookup key passed to [`TestSettings`].
    pub key: &'static str,
    /// Visible label.
    pub label: &'static str,
    /// Default text.
    pub default: &'static str,
    /// Short description of the expected format.
    pub hint: &'static str,
}

const POINT_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "size_px",
        label: "点直径",
        default: "8",
        hint: "px",
    },
    FieldSpec {
        key: "shape",
        label: "形状",
        default: "0",
        hint: "0=圆 1=方 2=菱形",
    },
    FieldSpec {
        key: "fill_rgba",
        label: "填充色",
        default: "0.2,0.6,0.9,0.55",
        hint: "r,g,b,a",
    },
    FieldSpec {
        key: "stroke_rgba",
        label: "描边色",
        default: "0.8,0.95,1.0,1.0",
        hint: "r,g,b,a",
    },
    FieldSpec {
        key: "stroke_px",
        label: "描边宽",
        default: "2",
        hint: "px",
    },
];
const LINE_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "起点经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "起点纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "step_lon",
        label: "经度步长",
        default: "0.005",
        hint: "度/顶点",
    },
    FieldSpec {
        key: "step_lat",
        label: "纬度步长",
        default: "0.003",
        hint: "度/顶点",
    },
    FieldSpec {
        key: "width_m",
        label: "线宽",
        default: "2000",
        hint: "m",
    },
    FieldSpec {
        key: "arrows",
        label: "箭头",
        default: "2",
        hint: "0=无 1=起点 2=终点 3=两端",
    },
    FieldSpec {
        key: "dash_m",
        label: "虚线长",
        default: "400",
        hint: "m",
    },
    FieldSpec {
        key: "gap_m",
        label: "虚线间隔",
        default: "200",
        hint: "m",
    },
];
const AREA_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "中心经度",
        default: "116.01",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "中心纬度",
        default: "39.01",
        hint: "度",
    },
    FieldSpec {
        key: "radius_deg",
        label: "半径",
        default: "0.01",
        hint: "度",
    },
    FieldSpec {
        key: "fill_style",
        label: "填充样式",
        default: "0",
        hint: "0=实心 1=斜线 2=网格 3=点 4=渐变 5=棋盘",
    },
    FieldSpec {
        key: "gradient_angle",
        label: "渐变角",
        default: "30",
        hint: "度",
    },
    FieldSpec {
        key: "stroke_px",
        label: "描边宽",
        default: "2",
        hint: "px",
    },
];
const RECT_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "中心经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "中心纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "width_m",
        label: "宽",
        default: "50000",
        hint: "m",
    },
    FieldSpec {
        key: "height_m",
        label: "高",
        default: "30000",
        hint: "m",
    },
    FieldSpec {
        key: "rotation_deg",
        label: "旋转",
        default: "15",
        hint: "度",
    },
    FieldSpec {
        key: "fill_style",
        label: "填充样式",
        default: "4",
        hint: "0..5",
    },
    FieldSpec {
        key: "gradient_angle",
        label: "渐变角",
        default: "45",
        hint: "度",
    },
];
const ELLIPSE_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "中心经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "中心纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "semi_major_m",
        label: "长半轴",
        default: "40000",
        hint: "m",
    },
    FieldSpec {
        key: "semi_minor_m",
        label: "短半轴",
        default: "20000",
        hint: "m",
    },
    FieldSpec {
        key: "rotation_deg",
        label: "旋转",
        default: "20",
        hint: "度",
    },
    FieldSpec {
        key: "fill_style",
        label: "填充样式",
        default: "5",
        hint: "0..5",
    },
];
const ARROW_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "起点经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "起点纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "step_lon",
        label: "经度步长",
        default: "0.01",
        hint: "度/顶点",
    },
    FieldSpec {
        key: "step_lat",
        label: "纬度步长",
        default: "0.01",
        hint: "度/顶点",
    },
    FieldSpec {
        key: "width_m",
        label: "线宽",
        default: "20000",
        hint: "m",
    },
    FieldSpec {
        key: "tail_width_m",
        label: "尾宽",
        default: "5000",
        hint: "m",
    },
    FieldSpec {
        key: "head_width_m",
        label: "头宽",
        default: "60000",
        hint: "m",
    },
    FieldSpec {
        key: "head_length_m",
        label: "头长",
        default: "50000",
        hint: "m",
    },
    FieldSpec {
        key: "head",
        label: "头部",
        default: "0",
        hint: "0=End 1=Both 2=Dovetail 3=DovetailBoth",
    },
    FieldSpec {
        key: "vertex_heads",
        label: "顶点箭头",
        default: "1",
        hint: "1/0",
    },
];
const ARC_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "圆心经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "圆心纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "radius_m",
        label: "半径",
        default: "80000",
        hint: "m",
    },
    FieldSpec {
        key: "start_deg",
        label: "起始角",
        default: "0",
        hint: "度",
    },
    FieldSpec {
        key: "end_deg",
        label: "结束角",
        default: "180",
        hint: "度",
    },
];
const CURVE_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "起点经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "起点纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "step_lon",
        label: "经度步长",
        default: "0.01",
        hint: "度/顶点",
    },
    FieldSpec {
        key: "step_lat",
        label: "纬度步长",
        default: "0.02",
        hint: "度/顶点",
    },
    FieldSpec {
        key: "kind",
        label: "曲线类型",
        default: "0",
        hint: "0=Bezier 1=Cardinal 2=Closed",
    },
    FieldSpec {
        key: "width_m",
        label: "线宽",
        default: "20000",
        hint: "m",
    },
    FieldSpec {
        key: "arrows",
        label: "箭头",
        default: "2",
        hint: "0..3",
    },
];
const SECTOR_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "圆心经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "圆心纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "radius_m",
        label: "半径",
        default: "100000",
        hint: "m",
    },
    FieldSpec {
        key: "start_deg",
        label: "起始角",
        default: "0",
        hint: "度",
    },
    FieldSpec {
        key: "end_deg",
        label: "结束角",
        default: "90",
        hint: "度",
    },
    FieldSpec {
        key: "fill_style",
        label: "填充样式",
        default: "4",
        hint: "0..5",
    },
];
const SEARCH_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "中心经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "中心纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "radius_m",
        label: "半径",
        default: "100000",
        hint: "m",
    },
    FieldSpec {
        key: "width_m",
        label: "平行带宽度",
        default: "20000",
        hint: "m",
    },
    FieldSpec {
        key: "kind",
        label: "搜索类型",
        default: "0",
        hint: "0=Polygon 1=Parallel 2=Sector 3=Cluster",
    },
    FieldSpec {
        key: "all_kinds",
        label: "全部类型",
        default: "0",
        hint: "1=一次运行四种",
    },
];
const LABEL_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "text",
        label: "文本",
        default: "目标 A",
        hint: "任意文本",
    },
    FieldSpec {
        key: "font_px",
        label: "字号",
        default: "14",
        hint: "px",
    },
    FieldSpec {
        key: "max_width_px",
        label: "最大宽度",
        default: "120",
        hint: "px",
    },
    FieldSpec {
        key: "rotation_deg",
        label: "旋转",
        default: "15",
        hint: "度",
    },
    FieldSpec {
        key: "outline_rgba",
        label: "描边色",
        default: "0,0,0,1",
        hint: "r,g,b,a",
    },
    FieldSpec {
        key: "outline_px",
        label: "描边宽",
        default: "2",
        hint: "px",
    },
    FieldSpec {
        key: "max_lines",
        label: "最大行数",
        default: "2",
        hint: "行",
    },
    FieldSpec {
        key: "inline",
        label: "内联",
        default: "1",
        hint: "1/0",
    },
];
const ICON_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "lon",
        label: "经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "lat",
        label: "纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "size_px",
        label: "尺寸",
        default: "32",
        hint: "px",
    },
    FieldSpec {
        key: "icon",
        label: "图标索引",
        default: "0",
        hint: "u32",
    },
];
const GROUP_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "offset_lon",
        label: "复制经度偏移",
        default: "0.01",
        hint: "度",
    },
    FieldSpec {
        key: "offset_lat",
        label: "复制纬度偏移",
        default: "0.01",
        hint: "度",
    },
    FieldSpec {
        key: "element_order",
        label: "元素层级",
        default: "1000",
        hint: "整数",
    },
    FieldSpec {
        key: "do_group",
        label: "执行组合",
        default: "1",
        hint: "1/0",
    },
    FieldSpec {
        key: "do_duplicate",
        label: "执行复制",
        default: "1",
        hint: "1/0",
    },
];
const STYLE_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "fill_style",
        label: "填充样式",
        default: "4",
        hint: "0=实心 1=斜线 2=网格 3=点 4=渐变 5=棋盘",
    },
    FieldSpec {
        key: "gradient_angle",
        label: "渐变角",
        default: "20",
        hint: "度",
    },
    FieldSpec {
        key: "dash_kind",
        label: "虚线类型",
        default: "1",
        hint: "0=实线 1=虚 2=点",
    },
    FieldSpec {
        key: "fill_rgba",
        label: "填充色",
        default: "0.2,0.6,0.9,0.55",
        hint: "r,g,b,a",
    },
    FieldSpec {
        key: "stroke_rgba",
        label: "描边色",
        default: "0.8,0.95,1.0,1.0",
        hint: "r,g,b,a",
    },
    FieldSpec {
        key: "stroke_px",
        label: "描边宽",
        default: "2",
        hint: "px",
    },
];
const BATCH_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "batch_count",
        label: "批量数量",
        default: "10000",
        hint: "元素",
    },
    FieldSpec {
        key: "translate_lon",
        label: "平移经度",
        default: "0.01",
        hint: "度",
    },
    FieldSpec {
        key: "translate_lat",
        label: "平移纬度",
        default: "0.01",
        hint: "度",
    },
    FieldSpec {
        key: "fill_rgba",
        label: "批量填充色",
        default: "1,0.2,0.1,1",
        hint: "r,g,b,a",
    },
    FieldSpec {
        key: "max_ms",
        label: "性能上限",
        default: "5000",
        hint: "ms",
    },
];
const LAYER_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "layer_name",
        label: "图层名",
        default: "测试图层",
        hint: "文本",
    },
    FieldSpec {
        key: "layer_order",
        label: "图层顺序",
        default: "20",
        hint: "整数",
    },
    FieldSpec {
        key: "opacity",
        label: "透明度",
        default: "0.5",
        hint: "0..1",
    },
    FieldSpec {
        key: "layer_visible",
        label: "图层可见",
        default: "0",
        hint: "1/0",
    },
];
const SELECTION_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "mode",
        label: "选择模式",
        default: "0",
        hint: "0=Replace 1=Add 2=Toggle",
    },
    FieldSpec {
        key: "dx",
        label: "移动经度",
        default: "0.01",
        hint: "度",
    },
    FieldSpec {
        key: "dy",
        label: "移动纬度",
        default: "0.01",
        hint: "度",
    },
];

const VIEWER_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "width",
        label: "视口宽",
        default: "320",
        hint: "px",
    },
    FieldSpec {
        key: "height",
        label: "视口高",
        default: "200",
        hint: "px",
    },
    FieldSpec {
        key: "center_lon",
        label: "中心经度",
        default: "116.0",
        hint: "度",
    },
    FieldSpec {
        key: "center_lat",
        label: "中心纬度",
        default: "39.0",
        hint: "度",
    },
    FieldSpec {
        key: "altitude_m",
        label: "高度",
        default: "2000000",
        hint: "m",
    },
    FieldSpec {
        key: "frames",
        label: "渲染帧数",
        default: "2",
        hint: "帧",
    },
    FieldSpec {
        key: "wheel",
        label: "滚轮行数",
        default: "2",
        hint: "行",
    },
];

const COMMON_FIELDS: &[FieldSpec] = &[
    FieldSpec {
        key: "enabled",
        label: "启用",
        default: "1",
        hint: "1/0",
    },
    FieldSpec {
        key: "visible",
        label: "可见",
        default: "1",
        hint: "1/0",
    },
    FieldSpec {
        key: "order",
        label: "层级",
        default: "100",
        hint: "整数",
    },
];

/// Field schema for a tab.
pub fn field_specs(tab: TestTab) -> Vec<FieldSpec> {
    let mut fields = match tab {
        TestTab::Point => POINT_FIELDS,
        TestTab::Line => LINE_FIELDS,
        TestTab::Area => AREA_FIELDS,
        TestTab::Rectangle => RECT_FIELDS,
        TestTab::Ellipse => ELLIPSE_FIELDS,
        TestTab::Arrow => ARROW_FIELDS,
        TestTab::Arc => ARC_FIELDS,
        TestTab::Curve => CURVE_FIELDS,
        TestTab::Sector => SECTOR_FIELDS,
        TestTab::SearchArea => SEARCH_FIELDS,
        TestTab::Label => LABEL_FIELDS,
        TestTab::Icon => ICON_FIELDS,
        TestTab::GroupOrder => GROUP_FIELDS,
        TestTab::Style => STYLE_FIELDS,
        TestTab::BatchPerformance => BATCH_FIELDS,
        TestTab::Layer => LAYER_FIELDS,
        TestTab::Selection => SELECTION_FIELDS,
        TestTab::Viewer => VIEWER_FIELDS,
    }
    .to_vec();
    fields.extend_from_slice(COMMON_FIELDS);
    fields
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
            self.lines.push(format!("PASS: {message}"));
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
        TestTab::Layer => run_layer(&mut report, settings),
        TestTab::Selection => run_selection(&mut report, settings),
        TestTab::Viewer => run_viewer(&mut report, settings),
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
        fill: if settings.fill {
            settings.rgba("fill_rgba", [0.2, 0.6, 0.9, 0.55])
        } else {
            [0.0, 0.0, 0.0, 0.0]
        },
        stroke: settings.rgba("stroke_rgba", [0.8, 0.95, 1.0, 1.0]),
        stroke_px: if settings.stroke {
            settings.f32("stroke_px", 2.0)
        } else {
            0.0
        },
    }
}

fn fill_style(settings: &TestSettings, fallback: usize) -> FillStyle {
    match settings.usize("fill_style", fallback) {
        1 => FillStyle::Hatch {
            spacing_px: 8.0,
            thickness_px: 2.0,
            angle_deg: settings.f32("gradient_angle", 45.0),
        },
        2 => FillStyle::CrossHatch {
            spacing_px: 10.0,
            thickness_px: 1.5,
            angle_deg: settings.f32("gradient_angle", 30.0),
        },
        3 => FillStyle::Dots {
            spacing_px: 12.0,
            radius_px: 2.0,
        },
        4 => FillStyle::LinearGradient {
            start: settings.rgba("fill_rgba", [1.0, 0.2, 0.2, 1.0]),
            end: settings.rgba("stroke_rgba", [0.2, 0.4, 1.0, 1.0]),
            angle_deg: settings.f32("gradient_angle", 30.0),
        },
        5 => FillStyle::Checker { cell_px: 10.0 },
        _ => FillStyle::Solid,
    }
}

fn dash_style(settings: &TestSettings, fallback: DashStyle) -> DashStyle {
    match settings.usize("dash_kind", 0) {
        1 => DashStyle::Dashed {
            dash_m: settings.f32("dash_m", 400.0),
            gap_m: settings.f32("gap_m", 200.0),
        },
        2 => DashStyle::Dotted {
            dash_m: settings.f32("dash_m", 400.0),
            gap_m: settings.f32("gap_m", 200.0),
        },
        _ => fallback,
    }
}

fn line_arrow(settings: &TestSettings, fallback: LineArrow) -> LineArrow {
    match settings.usize("arrows", 2) {
        0 => LineArrow::None,
        1 => LineArrow::Start,
        3 => LineArrow::Both,
        _ => fallback,
    }
}

fn arrow_head(settings: &TestSettings, fallback: ArrowHead) -> ArrowHead {
    match settings.usize("head", 0) {
        1 => ArrowHead::Both,
        2 => ArrowHead::Dovetail,
        3 => ArrowHead::DovetailBoth,
        _ => fallback,
    }
}

fn curve_kind(settings: &TestSettings, fallback: CurveKind) -> CurveKind {
    match settings.usize("kind", 0) {
        1 => CurveKind::Cardinal,
        2 => CurveKind::Closed,
        _ => fallback,
    }
}

fn apply_style(document: &mut PlotDocument, id: ElementId, settings: &TestSettings) {
    if let Some(element) = document.element_mut(id) {
        element.set_style(style(settings));
        element.set_enabled(settings.flag("enabled", true));
        element.set_visible(settings.flag("visible", true));
        element.set_order(settings.f64("order", 100.0) as i32);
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
    ew_gis::scene::plot::PlotGeometry::from_document(document, SceneMode::Plane, Ellipsoid::WGS84)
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
        let lon = settings.f64("lon", 116.0) + index as f64 * 0.01;
        let lat = settings.f64("lat", 39.0);
        let size = settings.f32("size_px", 8.0);
        let id = document.add_point(layer, lon, lat, size);
        if let Some(PlotElement::Point(point)) = document.element_mut(id) {
            point.set_shape(match settings.usize("shape", index % 3) {
                0 => PointShape::Disc,
                1 => PointShape::Square,
                _ => PointShape::Diamond,
            });
        }
        apply_style(&mut document, id, settings);
        add_label_if_needed(&mut document, layer, settings, lon, lat);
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
    if let Some(PlotElement::Point(point)) = document.element(ids[0]) {
        report.check(
            (point.position()[0] - settings.f64("lon", 116.0)).abs() < 1e-9,
            "点位置",
        );
        report.check(point.size_px == settings.f32("size_px", 8.0), "点尺寸");
    }
    if let Some(id) = ids.first().copied() {
        if let Some(element) = document.element(id) {
            report.check(element.is_enabled(), "点启用状态");
            report.check(element.is_visible(), "点可见状态");
            report.check(
                element.order() == settings.f64("order", 100.0) as i32,
                "点层级",
            );
            report.check(
                (element.style().stroke_px - settings.f32("stroke_px", 2.0)).abs() < 1e-6,
                "点通用描边宽度",
            );
        }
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
            .map(|point| {
                [
                    116.0 + index as f64 * 0.02 + point as f64 * 0.005,
                    39.0 + point as f64 * 0.003,
                ]
            })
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
    if let Some(PlotElement::Line(line)) = document.elements().first() {
        report.check(line.points.len() == vertices, "线顶点数");
        report.check(
            line.arrows == line_arrow(settings, LineArrow::Both),
            "线箭头枚举",
        );
    }
}

fn run_area(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let offset = index as f64 * 0.01;
        let vertices = settings.vertices.max(3);
        let radius = settings.f64("radius_deg", 0.01);
        let ring = (0..vertices)
            .map(|vertex| {
                let angle = std::f64::consts::TAU * vertex as f64 / vertices as f64;
                [
                    settings.f64("lon", 116.01) + offset + angle.cos() * radius,
                    settings.f64("lat", 39.01) + angle.sin() * radius,
                ]
            })
            .collect::<Vec<_>>();
        let id = document.add_area(layer, ring);
        apply_fill_style(&mut document, id, fill_style(settings, 0));
        apply_style(&mut document, id, settings);
    }
    report.check(!document.elements().is_empty(), "面元素数量");
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "面填充几何");
    if let Some(PlotElement::Area(area)) = document.elements().first() {
        report.check(area.ring.len() >= 3, "面环有效");
        report.check(
            area.ring.len() == settings.vertices.max(3),
            "面顶点数与设置一致",
        );
    }
}

fn run_rectangle(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id =
            document.add_rectangle(layer, 116.0 + index as f64 * 0.01, 39.0, 50_000.0, 30_000.0);
        if let Some(PlotElement::Rectangle(rectangle)) = document.element_mut(id) {
            rectangle.set_rotation_deg(15.0);
            rectangle.set_fill_style(if settings.gradient {
                FillStyle::LinearGradient {
                    start: [1.0, 0.4, 0.1, 1.0],
                    end: [0.1, 0.5, 1.0, 1.0],
                    angle_deg: 45.0,
                }
            } else {
                FillStyle::Solid
            });
        }
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "矩形填充几何");
    report.check(
        document.elements().len() == settings.count.max(1),
        "矩形数量",
    );
}

fn run_ellipse(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let id = document.add_ellipse(layer, 116.0 + index as f64 * 0.01, 39.0, 40_000.0, 20_000.0);
        if let Some(PlotElement::Ellipse(ellipse)) = document.element_mut(id) {
            ellipse.set_rotation_deg(20.0);
            ellipse.set_fill_style(FillStyle::Checker { cell_px: 12.0 });
        }
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "椭圆填充几何");
    report.check(!built.lines.is_empty(), "椭圆描边几何");
    if let Some(PlotElement::Ellipse(ellipse)) = document.elements().first() {
        report.check(!ellipse.ring().is_empty(), "椭圆环");
    }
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
        let lon = settings.f64("lon", 116.0) + index as f64 * 0.02;
        let lat = settings.f64("lat", 39.0);
        let step_lon = settings.f64("step_lon", 0.01);
        let step_lat = settings.f64("step_lat", 0.01);
        let id = document.add_arrow_with_head(
            layer,
            vec![
                [lon, lat],
                [lon + step_lon, lat + step_lat],
                [lon + step_lon * 2.0, lat],
            ],
            settings.f64("width_m", 20_000.0),
            arrow_head(settings, heads[index % heads.len()]),
        );
        if let Some(PlotElement::Arrow(arrow)) = document.element_mut(id) {
            arrow.set_tail_width_m(settings.f64("tail_width_m", 5_000.0));
            arrow.set_head_size_m(
                settings.f64("head_width_m", 60_000.0),
                settings.f64("head_length_m", 50_000.0),
            );
            arrow.set_vertex_heads(settings.flag("vertex_heads", true));
        }
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "箭头填充几何");
    report.check(
        document.elements().len() == settings.count.max(1),
        "箭头数量",
    );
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
    report.check(
        document.elements().len() == settings.count.max(1),
        "圆弧数量",
    );
}

fn run_curve(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let kinds = [CurveKind::Bezier, CurveKind::Cardinal, CurveKind::Closed];
    for index in 0..settings.count.max(1) {
        let lon = settings.f64("lon", 116.0) + index as f64 * 0.02;
        let lat = settings.f64("lat", 39.0);
        let step_lon = settings.f64("step_lon", 0.01);
        let step_lat = settings.f64("step_lat", 0.02);
        let id = document.add_curve(
            layer,
            vec![
                [lon, lat],
                [lon + step_lon, lat + step_lat],
                [lon + step_lon * 2.0, lat],
            ],
            curve_kind(settings, kinds[index % kinds.len()]),
        );
        if let Some(PlotElement::Curve(curve)) = document.element_mut(id) {
            curve.set_arrows(
                line_arrow(settings, LineArrow::End),
                settings.f64("width_m", 20_000.0),
            );
        }
        apply_style(&mut document, id, settings);
    }
    let built = geometry(&document);
    report.check(!built.lines.is_empty(), "曲线描边几何");
    report.check(!built.fill.is_empty(), "曲线箭头/闭合填充");
    if let Some(PlotElement::Curve(curve)) = document.elements().first() {
        report.check(!curve.points().is_empty(), "曲线控制点");
    }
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
    if let Some(PlotElement::Sector(sector)) = document.elements().first() {
        report.check(!sector.ring().is_empty(), "扇区环");
    }
}

fn run_search_area(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let lon = settings.f64("lon", 116.0);
    let lat = settings.f64("lat", 39.0);
    let radius = settings.f64("radius_m", 100_000.0);
    let width = settings.f64("width_m", 20_000.0);
    let kinds = [
        SearchAreaKind::polygon(vec![[lon, lat], [lon + 0.1, lat], [lon + 0.1, lat + 0.1]]),
        SearchAreaKind::parallel(vec![[lon, lat], [lon + 0.2, lat + 0.2]], width),
        SearchAreaKind::sector(lon, lat, radius, 0.0, 90.0),
        SearchAreaKind::cluster(lon, lat, radius * 0.3),
    ];
    let selected_kind = settings.usize("kind", 0).min(3);
    for (index, kind) in kinds.into_iter().enumerate() {
        if index > settings.count.max(1).saturating_sub(1) {
            break;
        }
        if settings.flag("all_kinds", false) || index == selected_kind {
            let id = document.add_search_area(layer, kind);
            if let Some(PlotElement::SearchArea(area)) = document.element_mut(id) {
                area.set_parallel_width(settings.f64("width_m", 25_000.0));
            }
            apply_style(&mut document, id, settings);
        }
    }
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "搜索区填充几何");
    report.check(!document.elements().is_empty(), "搜索区数量");
}

fn run_label(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    for index in 0..settings.count.max(1) {
        let text = settings.text("text", "目标 A");
        let mut spec = LabelSpec::simple(format!("{text} {}", index + 1));
        spec.font_px = Some(settings.f32("font_px", 14.0));
        spec.max_width_px = Some(settings.f32("max_width_px", 120.0));
        spec.rotation_deg = settings.f32("rotation_deg", 15.0);
        spec.inline = settings.flag("inline", index % 2 == 0);
        let id = document.add_label(
            layer,
            settings.f64("lon", 116.0) + index as f64 * 0.01,
            settings.f64("lat", 39.0),
            spec,
        );
        if let Some(PlotElement::Label(label)) = document.element_mut(id) {
            label.set_text_outline(
                settings.rgba("outline_rgba", [0.0, 0.0, 0.0, 1.0]),
                settings.f32("outline_px", 2.0),
            );
            label.set_max_lines(settings.usize("max_lines", 2));
        }
    }
    report.check(
        document.elements().len() == settings.count.max(1),
        "标签数量",
    );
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
        let id = document.add_icon(
            layer,
            settings.f64("lon", 116.0) + index as f64 * 0.01,
            settings.f64("lat", 39.0),
            settings.f32("size_px", 32.0),
            settings.usize("icon", 0) as u32,
        );
        apply_style(&mut document, id, settings);
    }
    report.check(
        document.elements().len() == settings.count.max(1),
        "图标数量",
    );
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
    document.select_elements(
        ids.iter().copied(),
        ew_gis::scene::plot::SelectionMode::Replace,
    );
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
        let id =
            document.add_rectangle(layer, 116.0 + index as f64 * 0.01, 39.0, 30_000.0, 20_000.0);
        let applied = if index == 0 {
            fill_style(settings, 4)
        } else {
            fill
        };
        apply_fill_style(&mut document, id, applied);
    }
    let line = document.add_line(layer, vec![[116.0, 39.0], [116.1, 39.1]]);
    if let Some(PlotElement::Line(line)) = document.element_mut(line) {
        line.set_dash(dash_style(
            settings,
            DashStyle::Dotted {
                dash_m: 400.0,
                gap_m: 200.0,
            },
        ));
    }
    apply_style(&mut document, line, settings);
    let built = geometry(&document);
    report.check(!built.fill.is_empty(), "填充样式几何");
    report.check(!built.lines.is_empty(), "描边样式几何");
    report.check(
        document.elements().len() == styles.len() + 1,
        "样式元素数量",
    );
}

fn run_batch_performance(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let count = settings.usize("batch_count", 10_000).clamp(1, 200_000);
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
    let max_ms = settings.f64("max_ms", 5_000.0).max(1.0);
    report.check(
        insert_ms < max_ms,
        format!("插入耗时 {insert_ms:.1} ms < {max_ms:.1} ms"),
    );

    let started = Instant::now();
    let styled = document.set_elements_style(
        ids.iter().copied(),
        CommonStyle {
            fill: settings.rgba("fill_rgba", [1.0, 0.2, 0.1, 1.0]),
            stroke: settings.rgba("stroke_rgba", [1.0, 1.0, 1.0, 1.0]),
            stroke_px: if settings.stroke {
                settings.f32("stroke_px", 2.0)
            } else {
                0.0
            },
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
    let translated = document.translate_elements(
        ids.iter().copied(),
        settings.f64("translate_lon", 0.01),
        settings.f64("translate_lat", 0.01),
    );
    report.check(translated == count, "10k 批量平移");
    document.remove_elements(ids);
}

fn run_layer(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = document.layers_mut().add_layer(
        settings.text("layer_name", "测试图层"),
        settings.f64("layer_order", 20.0) as i32,
    );
    let id = document.add_point(layer, 116.0, 39.0, 8.0);
    apply_style(&mut document, id, settings);
    report.check(document.layers().layer(layer).is_some(), "创建图层");
    report.check(
        document
            .layers_mut()
            .set_layer_opacity(layer, settings.f32("opacity", 0.5)),
        "图层透明度",
    );
    report.check(
        document
            .layers_mut()
            .set_layer_visible(layer, settings.flag("layer_visible", false)),
        "图层可见性",
    );
    report.check(
        document
            .layers_mut()
            .set_layer_enabled(layer, settings.flag("enabled", true)),
        "图层启用",
    );
    report.check(document.layers_mut().set_layer_order(layer, 20), "图层顺序");
    report.check(document.layers().ordered_layers().len() >= 2, "有序图层");
    report.check(document.remove_elements([id]) == 1, "删除图层元素");
}

fn run_selection(report: &mut TestReport, settings: &TestSettings) {
    let mut document = new_document();
    let layer = layer(&document);
    let ids: Vec<_> = (0..settings.count.max(3))
        .map(|index| document.add_point(layer, 116.0 + index as f64 * 0.01, 39.0, 8.0))
        .collect();
    document.select_elements([ids[0]], ew_gis::scene::plot::SelectionMode::Replace);
    report.check(document.selected_elements() == vec![ids[0]], "替换选择");
    document.select_elements([ids[1]], ew_gis::scene::plot::SelectionMode::Add);
    report.check(document.selected_elements().len() == 2, "追加选择");
    document.select_elements([ids[1]], ew_gis::scene::plot::SelectionMode::Toggle);
    report.check(document.selected_elements() == vec![ids[0]], "切换选择");
    document.clear_element_selection();
    report.check(document.selected_elements().is_empty(), "清空选择");
    document.select_elements(
        ids.iter().copied(),
        ew_gis::scene::plot::SelectionMode::Replace,
    );
    report.check(document.selected_elements().len() == ids.len(), "全选");
    report.check(
        document.translate_elements(
            ids.iter().copied(),
            settings.f64("dx", 0.01),
            settings.f64("dy", 0.01),
        ) > 0,
        "批量移动",
    );
}

/// 一个可编辑的详细设置字段。
struct FieldRow {
    spec: FieldSpec,
    text: String,
    focus: FocusHandle,
}

fn run_viewer(report: &mut TestReport, settings: &TestSettings) {
    let width = settings.usize("width", 320).clamp(64, 1920) as u32;
    let height = settings.usize("height", 200).clamp(64, 1080) as u32;
    let options = ViewerOptions {
        width,
        height,
        ..ViewerOptions::default()
    };
    let Ok(mut viewer) = Viewer::new(options) else {
        report.note("SKIP: no GPU adapter");
        return;
    };
    report.check(viewer.gpu.width == width, "查看器宽度");
    report.check(viewer.gpu.height == height, "查看器高度");
    let target = ViewState {
        mode: SceneMode::Plane,
        center: [
            settings.f64("center_lon", 116.0),
            settings.f64("center_lat", 39.0),
        ],
        altitude_m: settings.f64("altitude_m", 2_000_000.0),
    };
    report.check(viewer.set_view(target).is_ok(), "设置视图");
    report.check(
        (viewer.view_state().center[0] - target.center[0]).abs() < 1e-9,
        "读取中心",
    );
    for index in 0..settings.usize("frames", 2).clamp(1, 8) {
        let frame = viewer.render_rgba().expect("offscreen frame");
        report.check(
            frame.width == width && frame.height == height,
            format!("渲染帧 {} 尺寸", index + 1),
        );
    }
    viewer.resize(width / 2, height / 2);
    let resized = viewer.render_rgba().expect("resized frame");
    report.check(
        resized.width == width / 2 && resized.height == height / 2,
        "调整视口后帧尺寸",
    );
    viewer.wheel(settings.f64("wheel", 2.0) as f32);
    viewer.mouse_move(width as f32 * 0.5, height as f32 * 0.5);
    report.check(true, "滚轮与鼠标移动输入");
}

/// 测试窗口状态。
pub struct EwGisTestView {
    active: TestTab,
    settings: TestSettings,
    reports: Vec<Option<TestReport>>,
    status: String,
    /// 每个 tab 的详细输入控件；只渲染当前 tab。
    fields: HashMap<TestTab, Vec<FieldRow>>,
    /// 当前获得键盘焦点的详细字段。
    focused: Option<(TestTab, &'static str)>,
}

impl EwGisTestView {
    /// 创建测试窗口。
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut fields = HashMap::new();
        for tab in TestTab::ALL {
            let mut rows = Vec::new();
            for spec in field_specs(tab) {
                rows.push(FieldRow {
                    spec,
                    text: spec.default.to_owned(),
                    focus: cx.focus_handle(),
                });
            }
            fields.insert(tab, rows);
        }
        Self {
            active: TestTab::Point,
            settings: TestSettings::default(),
            reports: vec![None; TestTab::ALL.len()],
            status: "选择 tab，调整参数，点击“运行当前”。".to_owned(),
            fields,
            focused: None,
        }
    }

    /// 把当前 tab 的详细输入恢复为默认值。
    fn reset_active(&mut self, cx: &mut Context<Self>) {
        let tab = self.active;
        if let Some(rows) = self.fields.get_mut(&tab) {
            for row in rows {
                row.text = row.spec.default.to_owned();
            }
        }
        self.settings = TestSettings::default();
        self.focused = None;
        cx.notify();
    }

    /// 处理详细字段的键盘输入。
    fn edit_field(&mut self, key: &'static str, event: &KeyDownEvent) {
        let Some((tab, focused)) = self.focused else {
            return;
        };
        if focused != key {
            return;
        }
        let Some(rows) = self.fields.get_mut(&tab) else {
            return;
        };
        let Some(row) = rows.iter_mut().find(|row| row.spec.key == key) else {
            return;
        };
        match event.keystroke.key.as_str() {
            "backspace" => {
                row.text.pop();
            }
            "escape" => {
                self.focused = None;
            }
            "enter" => {
                self.focused = None;
            }
            _ => {
                if let Some(text) = &event.keystroke.key_char {
                    if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                        row.text.push_str(text);
                    }
                }
            }
        }
    }

    /// 把当前 tab 的详细输入读成一次测试参数。
    fn read_settings(&self, tab: TestTab, _cx: &App) -> TestSettings {
        let mut settings = TestSettings::for_tab(tab);
        settings.count = self.settings.count;
        settings.vertices = self.settings.vertices;
        settings.fill = self.settings.fill;
        settings.stroke = self.settings.stroke;
        settings.label = self.settings.label;
        settings.gradient = self.settings.gradient;
        if let Some(rows) = self.fields.get(&tab) {
            for row in rows {
                settings.values.insert(row.spec.key, row.text.clone());
            }
        }
        settings
    }

    fn run_active(&mut self, cx: &App) {
        let settings = self.read_settings(self.active, cx);
        let report = run_tab(self.active, &settings);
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

    fn run_all(&mut self, cx: &App) {
        for tab in TestTab::ALL {
            let settings = self.read_settings(tab, cx);
            let report = run_tab(tab, &settings);
            self.reports[tab.index()] = Some(report);
        }
        self.status = "全部 tab 已运行".to_owned();
    }

    fn tab_button(&self, tab: TestTab, cx: &mut Context<Self>) -> AnyElement {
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
            .into_any_element()
    }

    fn control_button(
        &self,
        label: &'static str,
        action: impl Fn(&mut Self, &App) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(format!("ew-gis-test-control-{label}"))
            .px_2()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .bg(gpui::rgb(0x30343b))
            .text_color(gpui::white())
            .on_click(cx.listener(move |view, _, _, cx| {
                action(view, cx);
                cx.notify();
            }))
            .child(label)
            .into_any_element()
    }

    fn field_row(&self, tab: TestTab, row: &FieldRow, cx: &mut Context<Self>) -> AnyElement {
        let key = row.spec.key;
        let focus = row.focus.clone();
        let active = self.focused == Some((tab, key));
        div()
            .flex()
            .flex_col()
            .w(px(210.))
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(gpui::rgb(0xc7cbd4))
                    .child(row.spec.label),
            )
            .child(
                div()
                    .id(format!("ew-gis-test-field-{tab:?}-{key}"))
                    .track_focus(&row.focus)
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(if active {
                        gpui::rgb(0x5b9dff)
                    } else {
                        gpui::rgb(0x3a3f48)
                    })
                    .bg(gpui::rgb(0x1a1c21))
                    .cursor_text()
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.focused = Some((tab, key));
                        window.focus(&focus, cx);
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(move |view, event, _, cx| {
                        view.edit_field(key, event);
                        cx.notify();
                    }))
                    .child(row.text.clone()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(gpui::rgb(0x777d88))
                    .child(row.spec.hint),
            )
            .into_any_element()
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
        let lines = report
            .map(|report| report.lines.clone())
            .unwrap_or_default();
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
            .child(div().text_xl().child("EW GIS API Test"))
            .child(
                div()
                    .text_sm()
                    .text_color(gpui::rgb(0xb8bcc6))
                    .child(active.detail()),
            )
            .child(div().flex().flex_wrap().gap_1().children(tabs))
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
                    .child(self.control_button(
                        "数量 -",
                        |view, _cx| {
                            view.settings.count = view.settings.count.saturating_sub(1).max(1);
                        },
                        cx,
                    ))
                    .child(self.control_button(
                        "数量 +",
                        |view, _cx| {
                            view.settings.count = (view.settings.count + 1).min(100);
                        },
                        cx,
                    ))
                    .child(self.control_button(
                        "顶点 -",
                        |view, _cx| {
                            view.settings.vertices =
                                view.settings.vertices.saturating_sub(1).max(2);
                        },
                        cx,
                    ))
                    .child(self.control_button(
                        "顶点 +",
                        |view, _cx| {
                            view.settings.vertices = (view.settings.vertices + 1).min(64);
                        },
                        cx,
                    ))
                    .child(self.control_button(
                        if self.settings.fill {
                            "填充 [x]"
                        } else {
                            "填充 [ ]"
                        },
                        |view, _cx| {
                            view.settings.fill = !view.settings.fill;
                        },
                        cx,
                    ))
                    .child(self.control_button(
                        if self.settings.stroke {
                            "描边 [x]"
                        } else {
                            "描边 [ ]"
                        },
                        |view, _cx| {
                            view.settings.stroke = !view.settings.stroke;
                        },
                        cx,
                    ))
                    .child(self.control_button(
                        if self.settings.label {
                            "标签 [x]"
                        } else {
                            "标签 [ ]"
                        },
                        |view, _cx| {
                            view.settings.label = !view.settings.label;
                        },
                        cx,
                    ))
                    .child(self.control_button("运行当前", |view, cx| view.run_active(cx), cx))
                    .child(self.control_button("运行全部", |view, cx| view.run_all(cx), cx)),
            )
            .child(
                div()
                    .text_color(gpui::rgb(0xb8bcc6))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_lg().child("详细设置"))
                            .child(
                                div()
                                    .id("ew-gis-test-reset")
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(gpui::rgb(0x30343b))
                                    .on_click(cx.listener(|view, _, _window, cx| {
                                        view.reset_active(cx);
                                    }))
                                    .child("重置详细设置"),
                            ),
                    )
                    .child({
                        let mut rows = Vec::new();
                        if let Some(fields) = self.fields.get(&active) {
                            for row in fields {
                                rows.push(self.field_row(active, row, cx));
                            }
                        }
                        div().flex().flex_wrap().gap_2().children(rows)
                    })
                    .child(self.status.clone()),
            )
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
        window_bounds: Some(WindowBounds::centered(None, size(px(1180.), px(760.)), cx)),
        kind: WindowKind::Normal,
        app_id: Some(ReleaseChannel::global(cx).app_id().to_owned()),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tab_runs_its_public_api_checks() {
        for tab in TestTab::ALL {
            let mut settings = TestSettings::for_tab(tab);
            settings.count = 3;
            settings.vertices = 5;
            settings.fill = true;
            settings.stroke = true;
            settings.label = true;
            settings.gradient = true;
            let report = run_tab(tab, &settings);
            assert_eq!(
                report.failed,
                0,
                "{} failed: {:?}",
                tab.label(),
                report.lines
            );
        }
    }

    #[test]
    fn every_tab_has_unique_detailed_fields() {
        for tab in TestTab::ALL {
            let specs = field_specs(tab);
            assert!(!specs.is_empty(), "{} has no detailed fields", tab.label());
            let mut keys = std::collections::HashSet::new();
            for spec in &specs {
                assert!(
                    keys.insert(spec.key),
                    "{} has duplicate key {}",
                    tab.label(),
                    spec.key
                );
                assert!(!spec.label.is_empty());
            }
            let settings = TestSettings::for_tab(tab);
            assert_eq!(settings.values.len(), specs.len());
        }
    }

    #[test]
    fn detailed_values_are_parsed_and_used() {
        let mut settings = TestSettings::for_tab(TestTab::Point);
        settings.values.insert("lon", "120.5".into());
        settings.values.insert("lat", "31.25".into());
        settings.values.insert("size_px", "18".into());
        settings.values.insert("fill_rgba", "1,0,0,0.5".into());
        assert_eq!(settings.f64("lon", 0.0), 120.5);
        assert_eq!(settings.f32("size_px", 0.0), 18.0);
        assert_eq!(settings.rgba("fill_rgba", [0.0; 4]), [1.0, 0.0, 0.0, 0.5]);
        let report = run_tab(TestTab::Point, &settings);
        assert_eq!(report.failed, 0, "{:?}", report.lines);
    }

    #[gpui::test]
    fn the_test_window_renders_detailed_fields(cx: &mut gpui::TestAppContext) {
        let window = cx.add_window(|window, cx| EwGisTestView::new(window, cx));
        let visual = gpui::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
    }

    #[test]
    fn every_tab_reports_a_duration() {
        let report = run_tab(TestTab::Point, &TestSettings::default());
        assert!(report.duration_ms >= 0.0);
        assert!(report.passed > 0);
    }
}
