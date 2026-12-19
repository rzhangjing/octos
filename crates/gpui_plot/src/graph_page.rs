//! Origin 风格的 GraphPage / Layer 容器。

use std::sync::Arc;

use gpui::{Div, IntoElement, ParentElement as _, Pixels, Size, Styled as _, div, px, relative};
use gpui_plot_core::{ColumnValues, DataTable, GraphType};
use serde::{Deserialize, Serialize};

use crate::{DataPlot, Plot};

/// 图层在页面中的归一化位置。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NormalizedRect {
    /// 左上角 X。
    pub x: f32,
    /// 左上角 Y。
    pub y: f32,
    /// 宽度。
    pub width: f32,
    /// 高度。
    pub height: f32,
}

impl NormalizedRect {
    /// 整个页面。
    pub const FULL: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };

    /// 创建归一化矩形。
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// 按行列生成网格单元。
    pub fn grid(row: usize, column: usize, rows: usize, columns: usize) -> Self {
        let rows = rows.max(1) as f32;
        let columns = columns.max(1) as f32;
        Self {
            x: column as f32 / columns,
            y: row as f32 / rows,
            width: 1.0 / columns,
            height: 1.0 / rows,
        }
    }
}

/// 页面中的一个图层。
pub struct Layer {
    plot: Plot,
    rect: NormalizedRect,
}

/// 页面模板。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Template {
    /// 单图层。
    Single,
    /// 上下两面板。
    Vertical2Panel,
    /// 左右两面板。
    Horizontal2Panel,
    /// 2×2 四面板。
    FourPanel,
    /// 3×3 九面板。
    NinePanel,
    /// 主图 + 左上角 inset。
    ZoomInset,
    /// 自定义网格。
    Grid {
        /// 行数。
        rows: usize,
        /// 列数。
        columns: usize,
    },
}

/// 可序列化的页面模板布局。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageLayout {
    /// 页面模板。
    pub template: Option<Template>,
    /// 各图层的归一化矩形。
    pub layers: Vec<NormalizedRect>,
}

impl PageLayout {
    /// 序列化为 JSON。
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// 从 JSON 反序列化。
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| error.to_string())
    }
}

impl Template {
    fn grid(self) -> (usize, usize) {
        match self {
            Self::Single => (1, 1),
            Self::Vertical2Panel => (2, 1),
            Self::Horizontal2Panel => (1, 2),
            Self::FourPanel => (2, 2),
            Self::NinePanel => (3, 3),
            Self::ZoomInset => (1, 1),
            Self::Grid { rows, columns } => (rows.max(1), columns.max(1)),
        }
    }
}

impl Layer {
    /// 创建铺满页面的图层。
    pub fn new(plot: Plot) -> Self {
        Self {
            plot,
            rect: NormalizedRect::FULL,
        }
    }

    /// 设置图层在页面中的位置。
    pub fn rect(mut self, rect: NormalizedRect) -> Self {
        self.rect = rect;
        self
    }
}

/// 一个多图层页面。
pub struct GraphPage {
    layers: Vec<Layer>,
    page_size: Option<Size<Pixels>>,
    template: Option<Template>,
}

impl Default for GraphPage {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphPage {
    /// 创建空页面。
    pub fn new() -> Self {
        Self {
            layers: Vec::new(),
            page_size: None,
            template: None,
        }
    }

    /// 显式设置页面像素大小，用于多面板布局。
    pub fn size(mut self, width: Pixels, height: Pixels) -> Self {
        self.page_size = Some(gpui::size(width, height));
        self
    }

    /// 设置多面板模板。
    pub fn template(mut self, template: Template) -> Self {
        self.template = Some(template);
        self
    }

    /// 添加一个铺满页面的图层。
    pub fn add_plot(mut self, plot: Plot) -> Self {
        self.layers.push(Layer::new(plot));
        self
    }

    /// 添加一个高层 DataPlot。
    pub fn add_data_plot(self, data_plot: DataPlot) -> Self {
        self.add_plot(data_plot.into_plot())
    }

    /// 按分组列生成 Trellis 多面板页面。
    pub fn trellis(
        graph_type: GraphType,
        table: Arc<DataTable>,
        group_column: &str,
        rows: usize,
        columns: usize,
    ) -> Self {
        let Some(column) = table.column(group_column) else {
            return Self::new();
        };
        let labels = group_labels(&column.values, table.len());
        let mut unique = Vec::new();
        for label in &labels {
            if !unique.iter().any(|value| value == label) {
                unique.push(label.clone());
            }
        }
        let mut page = Self::new().template(Template::Grid { rows, columns });
        for label in unique {
            let mask = labels
                .iter()
                .map(|value| value == &label)
                .collect::<Vec<_>>();
            let filtered = Arc::new((*table).clone().mask(mask));
            page = page.add_plot(DataPlot::new(graph_type).from_table(filtered).into_plot());
        }
        page
    }

    /// 生成散点矩阵页面。
    pub fn scatter_matrix(table: Arc<DataTable>, columns: &[&str]) -> Self {
        if columns.len() < 2 {
            return Self::new();
        }
        let size = columns.len();
        let mut page = Self::new().template(Template::Grid {
            rows: size,
            columns: size,
        });
        for x in columns {
            for y in columns {
                page = page.add_plot(
                    DataPlot::new(GraphType::Scatter)
                        .from_table(table.clone())
                        .x(*x)
                        .y(*y)
                        .into_plot(),
                );
            }
        }
        page
    }

    /// 添加一个指定位置的图层。
    pub fn add_layer(mut self, layer: Layer) -> Self {
        self.layers.push(layer);
        self
    }

    /// 将整个页面导出为 SVG。
    pub fn to_svg(&self, width: f32, height: f32) -> String {
        let width = width.max(64.0);
        let height = height.max(64.0);
        let mut output = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" viewBox=\"0 0 {width:.0} {height:.0}\">"
        );
        if let Some(first) = self.layers.first() {
            let color = first.plot.theme.background;
            let [r, g, b, _] = color.to_array();
            output.push_str(&format!(
                "<rect width=\"100%\" height=\"100%\" fill=\"#{r:02x}{g:02x}{b:02x}\"/>"
            ));
        }
        for (index, layer) in self.layers.iter().enumerate() {
            let rect = self.layer_rect(index, layer.rect);
            let x = rect.x * width;
            let y = rect.y * height;
            let layer_width = rect.width * width;
            let layer_height = rect.height * height;
            if layer_width <= 0.0 || layer_height <= 0.0 {
                continue;
            }
            let content = layer.plot.to_svg(layer_width, layer_height);
            let old_id = "gpui-plot-area";
            let new_id = format!("gpui-plot-area-{index}");
            let content = content
                .replace(&format!("id=\"{old_id}\""), &format!("id=\"{new_id}\""))
                .replace(&format!("url(#{old_id})"), &format!("url(#{new_id})"));
            output.push_str(&format!(
                "<svg x=\"{x:.2}\" y=\"{y:.2}\" width=\"{layer_width:.2}\" height=\"{layer_height:.2}\">{content}</svg>"
            ));
        }
        output.push_str("</svg>");
        output
    }

    /// 获取可序列化的页面布局。
    pub fn layout(&self) -> PageLayout {
        PageLayout {
            template: self.template,
            layers: self.layers.iter().map(|layer| layer.rect).collect(),
        }
    }

    /// 应用页面布局；图层数量不一致时只应用重叠部分。
    pub fn apply_layout(&mut self, layout: &PageLayout) {
        self.template = layout.template;
        for (layer, rect) in self.layers.iter_mut().zip(layout.layers.iter()) {
            layer.rect = *rect;
        }
    }

    /// 将页面渲染为 PNG。
    pub fn to_png(&self, width: f32, height: f32) -> Result<Vec<u8>, String> {
        let width = width.max(64.0);
        let height = height.max(64.0);
        let svg = self.to_svg(width, height);
        let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default())
            .map_err(|error| error.to_string())?;
        let mut pixmap = resvg::tiny_skia::Pixmap::new(width as u32, height as u32)
            .ok_or_else(|| "invalid PNG size".to_string())?;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::default(),
            &mut pixmap.as_mut(),
        );
        pixmap.encode_png().map_err(|error| error.to_string())
    }

    /// 将页面导出为单页 PDF。
    pub fn to_pdf(&self, width: f32, height: f32) -> Result<Vec<u8>, String> {
        let width = width.max(64.0);
        let height = height.max(64.0);
        let svg = self.to_svg(width, height);
        crate::pdf::render_pdf(&svg, width, height)
    }

    fn layer_rect(&self, index: usize, fallback: NormalizedRect) -> NormalizedRect {
        let Some(template) = self.template else {
            return fallback;
        };
        if template == Template::ZoomInset {
            return if index == 0 {
                NormalizedRect::FULL
            } else {
                NormalizedRect::new(0.58, 0.54, 0.38, 0.38)
            };
        }
        let (rows, columns) = template.grid();
        NormalizedRect::grid(index / columns, index % columns, rows, columns)
    }
}

fn group_labels(values: &ColumnValues, len: usize) -> Vec<String> {
    (0..len)
        .map(|index| match values {
            ColumnValues::F64(values) => values
                .get(index)
                .map(|value| format!("{value}"))
                .unwrap_or_default(),
            ColumnValues::DateTime(values) => values
                .get(index)
                .map(|value| value.to_string())
                .unwrap_or_default(),
            ColumnValues::Text(values) | ColumnValues::Category(values) => {
                values.get(index).cloned().unwrap_or_default()
            }
        })
        .collect()
}

impl IntoElement for GraphPage {
    type Element = Div;

    fn into_element(self) -> Self::Element {
        let mut page = div().relative();
        if let Some(size) = self.page_size {
            page = page.w(size.width).h(size.height);
        } else {
            page = page.size_full();
        }
        let page_width = self.page_size.map(|size| size.width.as_f32());
        let page_height = self.page_size.map(|size| size.height.as_f32());
        for (index, layer) in self.layers.into_iter().enumerate() {
            let rect = if let Some(template) = self.template {
                if template == Template::ZoomInset {
                    if index == 0 {
                        NormalizedRect::FULL
                    } else {
                        NormalizedRect::new(0.58, 0.54, 0.38, 0.38)
                    }
                } else {
                    let (rows, columns) = template.grid();
                    NormalizedRect::grid(index / columns, index % columns, rows, columns)
                }
            } else {
                layer.rect
            };
            let mut layer_div = div().absolute();
            let mut plot = layer.plot;
            if let (Some(width), Some(height)) = (page_width, page_height) {
                let x = width * rect.x;
                let y = height * rect.y;
                let layer_width = width * rect.width;
                let layer_height = height * rect.height;
                layer_div = layer_div
                    .left(px(x))
                    .top(px(y))
                    .w(px(layer_width))
                    .h(px(layer_height));
                plot = plot.size(px(layer_width), px(layer_height));
            } else {
                layer_div = layer_div
                    .left(relative(rect.x))
                    .top(relative(rect.y))
                    .w(relative(rect.width))
                    .h(relative(rect.height));
            }
            page = page.child(layer_div.child(plot));
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColumnRole, DataTable, Legend, Line, Plot, PlotPoint, PlotPoints};

    fn plot(name: &str) -> Plot {
        Plot::new(name).legend(Legend::hidden()).build(|ui| {
            ui.line(Line::new(PlotPoints::from(vec![
                PlotPoint::new(0.0, 0.0),
                PlotPoint::new(1.0, 1.0),
            ])));
        })
    }

    #[test]
    fn exports_multi_layer_page() {
        let page = GraphPage::new()
            .template(Template::FourPanel)
            .add_plot(plot("a"))
            .add_plot(plot("b"));
        let output = page.to_svg(640.0, 480.0);
        assert!(output.starts_with("<svg"));
        assert!(output.contains("gpui-plot-area-0"));
        assert!(output.contains("gpui-plot-area-1"));
        assert!(output.ends_with("</svg>"));
    }

    #[test]
    fn exports_png_page() {
        let page = GraphPage::new().add_plot(plot("a"));
        let png = page.to_png(320.0, 240.0).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn exports_pdf_page() {
        let page = GraphPage::new().add_plot(plot("pdf"));
        let pdf = page.to_pdf(320.0, 240.0).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
    }

    #[test]
    fn layout_json_roundtrip() {
        let page = GraphPage::new()
            .template(Template::FourPanel)
            .add_plot(plot("a"))
            .add_plot(plot("b"));
        let layout = page.layout();
        let json = layout.to_json();
        let parsed = PageLayout::from_json(&json).unwrap();
        let mut target = GraphPage::new().add_plot(plot("c")).add_plot(plot("d"));
        target.apply_layout(&parsed);
        assert_eq!(target.layout(), parsed);
    }

    #[test]
    fn scatter_matrix_builds_nine_panels() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
            .add_f64("Y", vec![1.0, 2.0, 3.0], ColumnRole::Y)
            .add_f64("Z", vec![2.0, 4.0, 6.0], ColumnRole::Y);
        let page = GraphPage::scatter_matrix(Arc::new(table), &["X", "Y", "Z"]);
        let svg = page.to_svg(900.0, 900.0);
        assert!(svg.contains("gpui-plot-area-8"));
    }
}
