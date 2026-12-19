//! 坐标域内的图像占位图元。
//!
//! GPUI 的图片资源需要通过 Element 子元素/ImageSource 加载；第一阶段先用
//! 可验证的图像占位：在数据矩形内绘制棋盘格和一个文本标签。这样
//! `PlotImage` 的坐标变换、尺寸和裁剪路径可以独立测试，后续替换为
//! 真正的 GPUI ImageSource 时不需要改动 PlotItem 的调用方。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::image::ImageData;
use crate::{
    bounds::PlotBounds,
    data::PlotPoint,
    item::PlotItem,
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 坐标域内的图像。
pub struct PlotImage {
    origin: PlotPoint,
    width: f64,
    height: f64,
    name: Option<String>,
    label: Option<String>,
    cells: usize,
    color_a: Color32,
    color_b: Color32,
    image: Option<ImageData>,
}

impl PlotImage {
    /// 创建图像；`width`/`height` 使用数据坐标。
    pub fn new(origin: PlotPoint, width: f64, height: f64) -> Self {
        Self {
            origin,
            width,
            height,
            name: None,
            label: Some("PlotImage".into()),
            cells: 12,
            color_a: Color32::from_rgb(48, 72, 112),
            color_b: Color32::from_rgb(92, 150, 225),
            image: None,
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置内部文字标签。
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// 设置棋盘格数量。
    pub fn cells(mut self, cells: usize) -> Self {
        self.cells = cells.clamp(1, 64);
        self
    }

    /// 设置图像颜色。
    pub fn colors(mut self, a: Color32, b: Color32) -> Self {
        self.color_a = a;
        self.color_b = b;
        self
    }

    /// 设置真实 RGBA 图像数据。
    pub fn image(mut self, image: ImageData) -> Self {
        self.image = Some(image);
        self
    }

    fn corner(&self, x: f64, y: f64) -> PlotPoint {
        PlotPoint::new(self.origin.x + x, self.origin.y + y)
    }
}

impl PlotItem for PlotImage {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.color_b)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        Some(PlotBounds::from_points(
            self.corner(0.0, 0.0),
            self.corner(self.width, self.height),
        ))
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        if self.width <= 0.0 || self.height <= 0.0 {
            return;
        }
        let origin = transform.position_from_point(self.corner(0.0, 0.0));
        let far = transform.position_from_point(self.corner(self.width, self.height));
        let rect = Rect::from_min_max(
            pos2(origin.x.min(far.x), origin.y.min(far.y)),
            pos2(origin.x.max(far.x), origin.y.max(far.y)),
        );
        if let Some(image) = &self.image {
            if image.width == 0 || image.height == 0 {
                return;
            }
            let cell_width = rect.width() / image.width as f32;
            let cell_height = rect.height() / image.height as f32;
            for row in 0..image.height {
                for col in 0..image.width {
                    if let Some(color) = image.pixel(col, row) {
                        let cell = Rect::from_min_size(
                            pos2(
                                rect.min.x + cell_width * col as f32,
                                rect.min.y + cell_height * row as f32,
                            ),
                            emath::vec2(cell_width, cell_height),
                        );
                        shapes.push(PlotShape::Rect {
                            rect: cell,
                            radius: 0.0,
                            fill: color,
                            stroke: None,
                        });
                    }
                }
            }
            shapes.push(PlotShape::Rect {
                rect,
                radius: 2.0,
                fill: Color32::TRANSPARENT,
                stroke: Some(PlotStroke::new(1.0, Color32::from_rgb(140, 180, 240))),
            });
            return;
        }
        let cell_width = rect.width() / self.cells as f32;
        let cell_height = rect.height() / self.cells as f32;
        for row in 0..self.cells {
            for col in 0..self.cells {
                let color = if (row + col) % 2 == 0 {
                    self.color_a
                } else {
                    self.color_b
                };
                let cell = Rect::from_min_size(
                    pos2(
                        rect.min.x + cell_width * col as f32,
                        rect.min.y + cell_height * row as f32,
                    ),
                    emath::vec2(cell_width, cell_height),
                );
                shapes.push(PlotShape::Rect {
                    rect: cell,
                    radius: 0.0,
                    fill: color,
                    stroke: None,
                });
            }
        }
        shapes.push(PlotShape::Rect {
            rect,
            radius: 2.0,
            fill: Color32::TRANSPARENT,
            stroke: Some(PlotStroke::new(1.0, Color32::from_rgb(140, 180, 240))),
        });
        if let Some(label) = &self.label {
            shapes.push(PlotShape::Text {
                position: pos2(rect.center().x, rect.center().y),
                text: label.clone(),
                color: Color32::WHITE,
                size: 14.0,
                align: TextAlign::Center,
            });
        }
    }
}
