//! Form schema for the desktop element test pages.
//!
//! The desktop UI is generated from [`ElementPage`] so every element type has
//! the same complete form structure: geometry, style, batch and test options.
//! The same schema is available to CLI/CI users and to cases through
//! [`FormState::to_settings`].

use std::{collections::BTreeMap, sync::OnceLock};

use crate::harness::{Category, Settings};

/// Kind of control used for one form field.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldKind {
    /// Floating point input.
    Float {
        /// Lower bound used for hints and validation.
        min: f64,
        /// Upper bound used for hints and validation.
        max: f64,
    },
    /// Integer input.
    Int {
        /// Lower bound.
        min: i64,
        /// Upper bound.
        max: i64,
    },
    /// Checkbox.
    Bool,
    /// Free text input.
    Text,
    /// RGBA text such as `0.2,0.6,0.9,1`.
    Color,
    /// Fixed set of options.
    Choice {
        /// Available options.
        options: Vec<ChoiceOption>,
    },
}

/// One option of a [`FieldKind::Choice`] field.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceOption {
    /// Stable value written to the form.
    pub value: String,
    /// User-facing label.
    pub label: String,
}

impl ChoiceOption {
    fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// One field in an element page.
#[derive(Clone, Debug)]
pub struct FieldSpec {
    /// Stable key used by [`FormState`] and cases.
    pub key: String,
    /// Form label.
    pub label: String,
    /// Control kind.
    pub kind: FieldKind,
    /// Default text.
    pub default: String,
    /// Short explanation shown under the field.
    pub help: String,
}

impl FieldSpec {
    fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        kind: FieldKind,
        default: impl Into<String>,
        help: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind,
            default: default.into(),
            help: help.into(),
        }
    }

    /// Float field.
    pub fn float(
        key: impl Into<String>,
        label: impl Into<String>,
        default: impl Into<String>,
        min: f64,
        max: f64,
    ) -> Self {
        Self::new(key, label, FieldKind::Float { min, max }, default, "")
    }

    /// Integer field.
    pub fn int(
        key: impl Into<String>,
        label: impl Into<String>,
        default: impl Into<String>,
        min: i64,
        max: i64,
    ) -> Self {
        Self::new(key, label, FieldKind::Int { min, max }, default, "")
    }

    /// Boolean field.
    pub fn boolean(key: impl Into<String>, label: impl Into<String>, default: bool) -> Self {
        Self::new(
            key,
            label,
            FieldKind::Bool,
            if default { "1" } else { "0" },
            "",
        )
    }

    /// Text field.
    pub fn text(
        key: impl Into<String>,
        label: impl Into<String>,
        default: impl Into<String>,
    ) -> Self {
        Self::new(key, label, FieldKind::Text, default, "")
    }

    /// RGBA text field.
    pub fn color(
        key: impl Into<String>,
        label: impl Into<String>,
        default: impl Into<String>,
    ) -> Self {
        Self::new(key, label, FieldKind::Color, default, "")
    }

    /// Choice field.
    pub fn choice(
        key: impl Into<String>,
        label: impl Into<String>,
        default: impl Into<String>,
        options: &[(&str, &str)],
    ) -> Self {
        Self::new(
            key,
            label,
            FieldKind::Choice {
                options: options
                    .iter()
                    .map(|(value, label)| ChoiceOption::new(*value, *label))
                    .collect(),
            },
            default,
            "",
        )
    }

    /// Attach help text.
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help = help.into();
        self
    }
}

/// A titled group of fields.
#[derive(Clone, Debug)]
pub struct SectionSpec {
    /// Section title.
    pub title: String,
    /// Fields in display order.
    pub fields: Vec<FieldSpec>,
}

impl SectionSpec {
    /// Create a section.
    pub fn new(title: impl Into<String>, fields: Vec<FieldSpec>) -> Self {
        Self {
            title: title.into(),
            fields,
        }
    }
}

/// Complete form schema for one element category.
#[derive(Clone, Debug)]
pub struct ElementPage {
    /// Category served by this page.
    pub category: Category,
    /// Page title.
    pub title: String,
    /// Page description.
    pub description: String,
    /// Form sections.
    pub sections: Vec<SectionSpec>,
}

impl ElementPage {
    /// All fields in display order.
    pub fn fields(&self) -> impl Iterator<Item = &FieldSpec> {
        self.sections
            .iter()
            .flat_map(|section| section.fields.iter())
    }

    /// Find a field by key.
    pub fn field(&self, key: &str) -> Option<&FieldSpec> {
        self.fields().find(|field| field.key == key)
    }

    /// Default values as a fresh form.
    pub fn defaults(&self) -> FormState {
        FormState::from_page(self)
    }
}

/// Editable values of one element page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormState {
    /// Key/value form contents.
    pub values: BTreeMap<String, String>,
}

impl FormState {
    /// Create a form populated with the page defaults.
    pub fn from_page(page: &ElementPage) -> Self {
        let values = page
            .fields()
            .map(|field| (field.key.clone(), field.default.clone()))
            .collect();
        Self { values }
    }

    /// Read a value.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// Write a value.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.values.insert(key.into(), value.into());
    }

    /// Boolean value with fallback.
    pub fn flag(&self, key: &str, fallback: bool) -> bool {
        match self.get(key).map(|value| value.trim().to_ascii_lowercase()) {
            Some(value) if value == "1" || value == "true" || value == "yes" => true,
            Some(value) if value == "0" || value == "false" || value == "no" => false,
            _ => fallback,
        }
    }

    /// Float value with fallback.
    pub fn f64(&self, key: &str, fallback: f64) -> f64 {
        self.get(key)
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(fallback)
    }

    /// Integer value with fallback.
    pub fn usize(&self, key: &str, fallback: usize) -> usize {
        self.get(key)
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(fallback)
    }

    /// RGBA value with fallback.
    pub fn rgba(&self, key: &str, fallback: [f32; 4]) -> [f32; 4] {
        let Some(value) = self.get(key) else {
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

    /// Convert this form into the harness settings consumed by cases.
    pub fn to_settings(&self) -> Settings {
        let mut settings = Settings::default();
        settings.count = self.usize("count", settings.count).max(1);
        settings.vertices = self.usize("vertices", settings.vertices).max(2);
        settings.seed = self.usize("seed", settings.seed as usize) as u64;
        settings.fill = self.flag("fill_enabled", settings.fill);
        settings.stroke = self.flag("stroke_enabled", settings.stroke);
        settings.label = self.flag("label_enabled", settings.label);
        settings.high_detail = self.flag("high_detail", settings.high_detail);
        settings.values = self.values.clone();
        settings
    }
}

fn common_style_fields() -> Vec<FieldSpec> {
    vec![
        FieldSpec::boolean("enabled", "启用", true).help("Element::set_enabled"),
        FieldSpec::boolean("visible", "可见", true).help("Element::set_visible"),
        FieldSpec::int("order", "层级", "100", -10000, 10000).help("Element::set_order"),
        FieldSpec::boolean("fill_enabled", "启用填充", true),
        FieldSpec::color("fill_rgba", "填充颜色 RGBA", "0.2,0.6,0.9,0.55"),
        FieldSpec::choice(
            "fill_style",
            "填充图案",
            "0",
            &[
                ("0", "实心"),
                ("1", "斜线"),
                ("2", "交叉线"),
                ("3", "点阵"),
                ("4", "线性渐变"),
                ("5", "棋盘"),
            ],
        ),
        FieldSpec::float("gradient_angle", "渐变角度", "30", -360.0, 360.0),
        FieldSpec::boolean("stroke_enabled", "启用描边", true),
        FieldSpec::color("stroke_rgba", "描边颜色 RGBA", "0.8,0.95,1,1"),
        FieldSpec::float("stroke_px", "描边宽度 px", "2", 0.0, 64.0),
        FieldSpec::choice(
            "dash_kind",
            "虚线类型",
            "0",
            &[("0", "实线"), ("1", "虚线"), ("2", "点线")],
        ),
        FieldSpec::float("dash_m", "线段长度 m", "400", 0.0, 100000.0),
        FieldSpec::float("gap_m", "间隔长度 m", "200", 0.0, 100000.0),
        FieldSpec::text("label_text", "标签文本", ""),
        FieldSpec::boolean("label_enabled", "启用标签", true),
    ]
}

fn batch_fields() -> Vec<FieldSpec> {
    vec![
        FieldSpec::int("count", "批量数量", "4", 1, 500),
        FieldSpec::int("seed", "随机种子", "2413", 0, 1000000),
        FieldSpec::choice(
            "layout",
            "批量布局",
            "row",
            &[
                ("row", "横向排列"),
                ("grid", "网格排列"),
                ("random", "随机散布"),
            ],
        ),
        FieldSpec::float("spacing_m", "间距 m", "2000", 0.0, 200000.0),
        FieldSpec::float("jitter_m", "随机抖动 m", "0", 0.0, 100000.0),
        FieldSpec::choice(
            "batch_style",
            "批量样式",
            "alternate",
            &[("same", "相同"), ("alternate", "交替"), ("random", "随机")],
        ),
        FieldSpec::boolean("batch_labels", "批量写入标签", true),
    ]
}

fn test_fields() -> Vec<FieldSpec> {
    vec![
        FieldSpec::boolean("high_detail", "高精度几何", false),
        FieldSpec::boolean("check_geometry", "检查几何", true),
        FieldSpec::boolean("check_style", "检查样式", true),
        FieldSpec::boolean("check_bounds", "检查包围盒", true),
        FieldSpec::boolean("check_batch", "检查批量结果", true),
    ]
}

fn geometry_fields(category: Category) -> Vec<FieldSpec> {
    use Category::*;
    let shared_position = vec![
        FieldSpec::float("lon", "中心/锚点经度", "116", -180.0, 180.0).help("WGS84 经度"),
        FieldSpec::float("lat", "中心/锚点纬度", "39", -90.0, 90.0).help("WGS84 纬度"),
    ];
    match category {
        Point => vec![
            FieldSpec::float("lon", "经度", "116", -180.0, 180.0),
            FieldSpec::float("lat", "纬度", "39", -90.0, 90.0),
            FieldSpec::float("size_px", "标记直径 px", "8", 0.0, 256.0),
            FieldSpec::choice(
                "shape",
                "标记形状",
                "0",
                &[("0", "圆点"), ("1", "方形"), ("2", "菱形")],
            ),
        ],
        Line => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::int("vertices", "顶点数", "6", 2, 128),
            FieldSpec::float("length_m", "总长度 m", "50000", 1.0, 10000000.0),
            FieldSpec::float("bearing_deg", "方位角 °", "30", -360.0, 360.0),
            FieldSpec::choice(
                "arrow",
                "两端箭头",
                "end",
                &[
                    ("none", "无"),
                    ("start", "起点"),
                    ("end", "终点"),
                    ("both", "两端"),
                ],
            ),
            FieldSpec::float("arrow_size_m", "箭头长度 m", "8000", 0.0, 1000000.0),
            FieldSpec::float("arrow_width_m", "箭头宽度 m", "0", 0.0, 1000000.0),
        ],
        Area => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::int("vertices", "顶点数", "6", 3, 256),
            FieldSpec::float("radius_m", "外接半径 m", "30000", 1.0, 10000000.0),
            FieldSpec::float("rotation_deg", "起始角 °", "0", -360.0, 360.0),
        ],
        Rectangle => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::float("width_m", "东西边长 m", "50000", 1.0, 10000000.0),
            FieldSpec::float("height_m", "南北边长 m", "30000", 1.0, 10000000.0),
            FieldSpec::float("rotation_deg", "旋转角 °", "15", -360.0, 360.0),
        ],
        Ellipse => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::float("semi_major_m", "长半轴 m", "40000", 1.0, 10000000.0),
            FieldSpec::float("semi_minor_m", "短半轴 m", "20000", 1.0, 10000000.0),
            FieldSpec::float("rotation_deg", "旋转角 °", "20", -360.0, 360.0),
        ],
        Arrow => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::int("vertices", "中心线顶点数", "3", 2, 64),
            FieldSpec::float("length_m", "总长度 m", "60000", 1.0, 10000000.0),
            FieldSpec::float("bearing_deg", "方位角 °", "45", -360.0, 360.0),
            FieldSpec::float("width_m", "箭杆宽度 m", "12000", 1.0, 1000000.0),
            FieldSpec::float("tail_width_m", "尾端宽度 m", "0", 0.0, 1000000.0),
            FieldSpec::float("head_width_m", "箭头宽度 m", "0", 0.0, 1000000.0),
            FieldSpec::float("head_length_m", "箭头长度 m", "0", 0.0, 1000000.0),
            FieldSpec::choice(
                "head",
                "箭头形态",
                "end",
                &[
                    ("none", "无"),
                    ("end", "终点"),
                    ("both", "两端"),
                    ("dovetail", "燕尾"),
                    ("dovetail_both", "双燕尾"),
                ],
            ),
            FieldSpec::boolean("vertex_heads", "顶点小箭头", false),
        ],
        Arc => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::float("radius_m", "半径 m", "30000", 1.0, 10000000.0),
            FieldSpec::float("start_deg", "起始角 °", "0", -720.0, 720.0),
            FieldSpec::float("end_deg", "结束角 °", "120", -720.0, 720.0),
        ],
        Curve => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::int("vertices", "基点数量", "6", 2, 128),
            FieldSpec::float("length_m", "总长度 m", "50000", 1.0, 10000000.0),
            FieldSpec::float("bearing_deg", "方位角 °", "30", -360.0, 360.0),
            FieldSpec::choice(
                "kind",
                "曲线类型",
                "cardinal",
                &[
                    ("bezier", "三次 Bezier"),
                    ("cardinal", "Cardinal"),
                    ("closed", "闭合"),
                ],
            ),
            FieldSpec::choice(
                "arrow",
                "两端箭头",
                "none",
                &[
                    ("none", "无"),
                    ("start", "起点"),
                    ("end", "终点"),
                    ("both", "两端"),
                ],
            ),
            FieldSpec::float("arrow_size_m", "箭头长度 m", "8000", 0.0, 1000000.0),
            FieldSpec::float("arrow_width_m", "箭头宽度 m", "0", 0.0, 1000000.0),
        ],
        Sector => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::float("radius_m", "半径 m", "30000", 1.0, 10000000.0),
            FieldSpec::float("start_deg", "起始角 °", "30", -720.0, 720.0),
            FieldSpec::float("end_deg", "结束角 °", "150", -720.0, 720.0),
        ],
        SearchArea => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::choice(
                "kind",
                "搜索区类型",
                "sector",
                &[
                    ("polygon", "多边形"),
                    ("parallel", "平行走廊"),
                    ("sector", "扇区"),
                    ("cluster", "集簇圆"),
                ],
            ),
            FieldSpec::int("vertices", "多边形/走廊顶点数", "6", 2, 256),
            FieldSpec::float("radius_m", "半径 m", "30000", 1.0, 10000000.0),
            FieldSpec::float("width_m", "走廊宽度 m", "20000", 1.0, 1000000.0),
            FieldSpec::float("start_deg", "起始角 °", "30", -720.0, 720.0),
            FieldSpec::float("end_deg", "结束角 °", "150", -720.0, 720.0),
        ],
        Label => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::text("text", "标签文本", "目标 A"),
            FieldSpec::float("font_px", "字号 px", "14", 1.0, 256.0),
            FieldSpec::float("max_width_px", "最大宽度 px", "160", 1.0, 4096.0),
            FieldSpec::int("max_lines", "最大行数", "2", 1, 64),
            FieldSpec::float("rotation_deg", "旋转角 °", "0", -360.0, 360.0),
            FieldSpec::boolean("inline", "内联标签", false),
            FieldSpec::float("offset_x", "偏移 X px", "0", -2048.0, 2048.0),
            FieldSpec::float("offset_y", "偏移 Y px", "0", -2048.0, 2048.0),
            FieldSpec::float("priority", "防重叠优先级", "0", -10000.0, 10000.0),
            FieldSpec::boolean("follow_path", "沿路径", false),
            FieldSpec::boolean("path_text", "逐字路径文字", false),
            FieldSpec::boolean("clip_to_shape", "裁剪到形状", false),
            FieldSpec::boolean("outline_enabled", "启用文字描边", true),
            FieldSpec::color("outline_rgba", "文字描边颜色", "0,0,0,1"),
            FieldSpec::float("outline_px", "文字描边宽度 px", "2", 0.0, 32.0),
        ],
        Icon => vec![
            shared_position[0].clone(),
            shared_position[1].clone(),
            FieldSpec::float("size_px", "图标边长 px", "32", 0.0, 512.0),
            FieldSpec::float("rotation_deg", "旋转角 °", "0", -360.0, 360.0),
            FieldSpec::int("icon", "字形索引", "0", 0, 65535),
            FieldSpec::boolean("use_asset", "使用图标资源", false),
            FieldSpec::int("asset", "资源下标", "0", 0, 65535),
            FieldSpec::boolean("use_tint", "启用染色", false),
            FieldSpec::color("tint_rgba", "染色 RGBA", "1,1,1,1"),
        ],
        _ => Vec::new(),
    }
}

fn page(category: Category) -> Option<ElementPage> {
    let label = category.label();
    if geometry_fields(category).is_empty() {
        return None;
    }
    Some(ElementPage {
        category,
        title: format!("{label}元素测试页"),
        description: format!("{label}的完整参数、样式、批量与测试选项"),
        sections: vec![
            SectionSpec::new("几何 / 元素参数", geometry_fields(category)),
            SectionSpec::new("样式", common_style_fields()),
            SectionSpec::new("批量设置", batch_fields()),
            SectionSpec::new("测试选项", test_fields()),
        ],
    })
}

/// All detailed element pages in UI order.
pub fn element_pages() -> &'static [ElementPage] {
    static PAGES: OnceLock<Vec<ElementPage>> = OnceLock::new();
    PAGES.get_or_init(|| Category::ALL.into_iter().filter_map(page).collect())
}

/// Find the page for a category.
pub fn element_page(category: Category) -> Option<&'static ElementPage> {
    element_pages()
        .iter()
        .find(|page| page.category == category)
}
