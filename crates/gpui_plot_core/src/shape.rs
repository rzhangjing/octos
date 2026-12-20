//! 与 egui_plot 类似的渲染中间形状。

use ecolor::Color32;
use emath::{Pos2, Rect};

/// 文本水平对齐。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    /// 左对齐。
    #[default]
    Left,
    /// 居中。
    Center,
    /// 右对齐。
    Right,
}

/// 描边。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotStroke {
    /// 线宽。
    pub width: f32,
    /// 颜色。
    pub color: Color32,
}

impl Default for PlotStroke {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self {
            width: 1.5,
            color: Color32::from_rgb(79, 143, 247),
        }
    }
}

impl PlotStroke {
    /// 创建描边。
    /// 输入：`width`、`color`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub const fn new(width: f32, color: Color32) -> Self {
        Self { width, color }
    }
}

/// 绘图图元的中间表示。
///
/// 与 `egui_plot` 的 `egui::Shape` 类似，但不依赖 egui 的 Painter。
#[derive(Clone, Debug)]
pub enum PlotShape {
    /// 折线。
    Line {
        /// 屏幕点。
        points: Vec<Pos2>,
        /// 描边。
        stroke: PlotStroke,
    },
    /// 多边形或填充路径。
    Polygon {
        /// 屏幕点。
        points: Vec<Pos2>,
        /// 填充。
        fill: Option<Color32>,
        /// 描边。
        stroke: Option<PlotStroke>,
    },
    /// 圆点。
    Circle {
        /// 圆心。
        center: Pos2,
        /// 半径。
        radius: f32,
        /// 填充。
        fill: Color32,
        /// 描边。
        stroke: Option<PlotStroke>,
    },
    /// 矩形。
    Rect {
        /// 屏幕矩形。
        rect: Rect,
        /// 圆角半径。
        radius: f32,
        /// 填充。
        fill: Color32,
        /// 描边。
        stroke: Option<PlotStroke>,
    },
    /// 文本。
    Text {
        /// 屏幕坐标。
        position: Pos2,
        /// 文本。
        text: String,
        /// 颜色。
        color: Color32,
        /// 字号。
        size: f32,
        /// 水平对齐。
        align: TextAlign,
    },
}
