//! 图内文字。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::PlotItem,
    shape::{PlotShape, TextAlign},
    transform::PlotTransform,
};

/// 文本图元。
pub struct Text {
    position: PlotPoint,
    text: String,
    name: Option<String>,
    color: Color32,
    size: f32,
    align: TextAlign,
}

impl Text {
    /// 创建文本。
    pub fn new(position: PlotPoint, text: impl Into<String>) -> Self {
        Self {
            position,
            text: text.into(),
            name: None,
            color: Color32::from_rgb(212, 212, 212),
            size: 12.0,
            align: TextAlign::Left,
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置颜色。
    pub fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    /// 设置字号。
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// 设置对齐。
    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }
}

impl PlotItem for Text {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        Some(PlotBounds::from_points(self.position, self.position))
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        shapes.push(PlotShape::Text {
            position: transform.position_from_point(self.position),
            text: self.text.clone(),
            color: self.color,
            size: self.size,
            align: self.align,
        });
    }
}
