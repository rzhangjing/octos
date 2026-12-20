//! Origin 风格的 GraphPage / Layer 容器。

use std::sync::Arc;

use gpui::{Div, IntoElement, ParentElement as _, Pixels, Size, Styled as _, div, px, relative};
use gpui_plot_core::{ColumnValues, DataTable, GraphType, PlotBounds, Project};
pub use gpui_plot_core::{NormalizedRect, PageLayout, Template};

use crate::{DataPlot, Plot, PlotAreaAlignment};

/// 页面中的一个图层。
pub struct Layer {
    plot: Plot,
    rect: NormalizedRect,
    visible: bool,
}

impl Layer {
    /// 创建铺满页面的图层。
    pub fn new(plot: Plot) -> Self {
        Self {
            plot,
            rect: NormalizedRect::FULL,
            visible: true,
        }
    }

    /// 设置图层在页面中的位置。
    pub fn rect(mut self, rect: NormalizedRect) -> Self {
        self.rect = rect;
        self
    }

    /// 图层中的图形只读访问。
    pub fn plot(&self) -> &Plot {
        &self.plot
    }

    /// 图层中的图形可变访问。
    pub fn plot_mut(&mut self) -> &mut Plot {
        &mut self.plot
    }

    /// 图层在页面中的归一化矩形。
    pub fn normalized_rect(&self) -> NormalizedRect {
        self.rect
    }

    /// 设置图层在页面中的归一化矩形。
    pub fn set_rect(&mut self, rect: NormalizedRect) {
        self.rect = rect;
    }

    /// 图层是否可见。
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// 设置图层是否可见。
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// 链式设置图层是否可见。
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

/// 一个多图层页面。
pub struct GraphPage {
    name: Option<String>,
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
            name: None,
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

    /// 设置页面名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 当前页面名称。
    pub fn name_text(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// 设置多面板模板。
    pub fn template(mut self, template: Template) -> Self {
        self.template = Some(template);
        self
    }

    /// 当前页面模板。
    pub fn selected_template(&self) -> Option<Template> {
        self.template
    }

    /// 当前显式页面大小。
    pub fn page_size(&self) -> Option<Size<Pixels>> {
        self.page_size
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

    /// 页面图层数量。
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// 页面图层只读访问。
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// 按索引只读访问图层。
    pub fn layer(&self, index: usize) -> Option<&Layer> {
        self.layers.get(index)
    }

    /// 页面图层可变访问。
    pub fn layers_mut(&mut self) -> &mut [Layer] {
        &mut self.layers
    }

    /// 按索引可变访问图层。
    pub fn layer_mut(&mut self, index: usize) -> Option<&mut Layer> {
        self.layers.get_mut(index)
    }

    /// 删除指定索引的图层。
    pub fn remove_layer(&mut self, index: usize) -> Option<Layer> {
        if index < self.layers.len() {
            Some(self.layers.remove(index))
        } else {
            None
        }
    }

    /// 清空全部图层。
    pub fn clear_layers(&mut self) {
        self.layers.clear();
    }

    /// 将图层移动到指定索引；越界时返回 false。
    pub fn move_layer(&mut self, from: usize, to: usize) -> bool {
        if from >= self.layers.len() || to >= self.layers.len() {
            return false;
        }
        if from == to {
            return true;
        }
        let layer = self.layers.remove(from);
        self.layers.insert(to, layer);
        true
    }

    /// 将整个页面导出为 SVG。
    pub fn to_svg(&self, width: f32, height: f32) -> String {
        let width = width.max(64.0);
        let height = height.max(64.0);
        let mut output = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" viewBox=\"0 0 {width:.0} {height:.0}\">"
        );
        if let Some(name) = &self.name {
            output.push_str(&format!("<title>{}</title>", crate::export::escape(name)));
        }
        if let Some(first) = self.layers.first() {
            let color = first.plot.theme.background;
            let [r, g, b, _] = color.to_array();
            output.push_str(&format!(
                "<rect width=\"100%\" height=\"100%\" fill=\"#{r:02x}{g:02x}{b:02x}\"/>"
            ));
        }
        for (index, layer) in self.layers.iter().enumerate() {
            if !layer.visible {
                continue;
            }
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
            name: self.name.clone(),
            template: self.template,
            layers: self.layers.iter().map(|layer| layer.rect).collect(),
            layer_ids: self
                .layers
                .iter()
                .map(|layer| layer.plot.id.to_string())
                .collect(),
            visible: self.layers.iter().map(|layer| layer.visible).collect(),
            page_size: self
                .page_size
                .map(|size| [size.width.as_f32(), size.height.as_f32()]),
        }
    }

    /// 应用页面布局；图层数量不一致时只应用重叠部分。
    pub fn apply_layout(&mut self, layout: &PageLayout) {
        self.name = layout.name.clone();
        self.template = layout.template;
        if let Some([width, height]) = layout.page_size {
            self.page_size = Some(gpui::size(gpui::px(width), gpui::px(height)));
        }
        for (index, layer) in self.layers.iter_mut().enumerate() {
            let layout_index = layout
                .layer_ids
                .iter()
                .position(|id| id == layer.plot.id.as_ref())
                .or_else(|| (index < layout.layers.len()).then_some(index));
            if let Some(rect) = layout_index.and_then(|index| layout.layers.get(index)) {
                layer.rect = *rect;
            }
            if let Some(visible) = layout_index.and_then(|index| layout.visible.get(index)) {
                layer.visible = *visible;
            }
        }
    }

    /// 将当前页面布局保存到 Project。
    pub fn save_to_project(&self, project: &mut Project) -> usize {
        project.pages.push(self.layout());
        project.pages.len() - 1
    }

    /// 从 Project 按索引加载页面布局。
    pub fn load_from_project(&mut self, project: &Project, index: usize) -> bool {
        let Some(page) = project.page(index) else {
            return false;
        };
        self.apply_layout(page);
        true
    }

    /// 从 Project 按名称加载页面布局。
    pub fn load_from_project_by_name(&mut self, project: &Project, name: &str) -> bool {
        let Some(page) = project.page_by_name(name) else {
            return false;
        };
        self.apply_layout(page);
        true
    }

    /// 让页面内所有图层共享 X 轴范围。
    pub fn link_x(self) -> Self {
        let initial = self
            .layers
            .first()
            .map(|layer| layer.plot.initial_bounds())
            .unwrap_or_default();
        self.link_x_with(Plot::shared_x_handle(initial))
    }

    /// 使用给定的共享句柄链接页面内所有图层的 X 轴。
    pub fn link_x_with(mut self, handle: std::sync::Arc<std::sync::Mutex<PlotBounds>>) -> Self {
        for layer in &mut self.layers {
            layer.plot.shared_x = Some(handle.clone());
            for overlay in &mut layer.plot.overlays {
                overlay.shared_x = Some(handle.clone());
            }
        }
        self
    }

    /// 让页面内所有图层使用相同的图显区域水平留白。
    pub fn align_plot_areas(self) -> Self {
        self.align_plot_areas_with(PlotAreaAlignment::shared())
    }

    /// 使用给定的对齐状态对齐页面内所有图层。
    pub fn align_plot_areas_with(
        mut self,
        handle: std::sync::Arc<std::sync::Mutex<PlotAreaAlignment>>,
    ) -> Self {
        for layer in &mut self.layers {
            layer.plot.area_alignment = Some(handle.clone());
        }
        self
    }

    /// 让页面内所有图层共享 Y 轴范围。
    pub fn link_y(self) -> Self {
        let initial = self
            .layers
            .first()
            .map(|layer| layer.plot.initial_bounds())
            .unwrap_or_default();
        self.link_y_with(Plot::shared_y_handle(initial))
    }

    /// 使用给定的共享句柄链接页面内所有图层的 Y 轴。
    pub fn link_y_with(mut self, handle: std::sync::Arc<std::sync::Mutex<PlotBounds>>) -> Self {
        for layer in &mut self.layers {
            layer.plot.shared_y = Some(handle.clone());
            for overlay in &mut layer.plot.overlays {
                overlay.shared_y = Some(handle.clone());
            }
        }
        self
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
            if !layer.visible {
                continue;
            }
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
            .name("Exported page")
            .template(Template::FourPanel)
            .add_plot(plot("a"))
            .add_plot(plot("b"));
        let output = page.to_svg(640.0, 480.0);
        assert!(output.starts_with("<svg"));
        assert!(output.contains("<title>Exported page</title>"));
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
        let mut page = GraphPage::new()
            .name("Layout page")
            .template(Template::FourPanel)
            .size(gpui::px(900.0), gpui::px(700.0))
            .add_plot(plot("a"))
            .add_plot(plot("b"));
        page.layer_mut(0).unwrap().set_visible(false);
        let layout = page.layout();
        let json = layout.to_json();
        let parsed = PageLayout::from_json(&json).unwrap();
        let mut target = GraphPage::new().add_plot(plot("a")).add_plot(plot("b"));
        target.apply_layout(&parsed);
        assert_eq!(target.name_text(), Some("Layout page"));
        assert_eq!(target.page_size(), page.page_size());
        assert_eq!(target.layout(), parsed);
    }

    #[test]
    fn save_and_load_project_page() {
        let page = GraphPage::new()
            .name("Project page")
            .template(Template::FourPanel)
            .size(gpui::px(900.0), gpui::px(700.0))
            .add_plot(plot("a"))
            .add_plot(plot("b"));
        let mut project = Project::new("Demo");
        let index = page.save_to_project(&mut project);
        assert_eq!(index, 0);
        assert_eq!(project.pages.len(), 1);
        assert_eq!(project.page(0), Some(&page.layout()));
        let mut loaded = GraphPage::new().add_plot(plot("a")).add_plot(plot("b"));
        assert!(loaded.load_from_project(&project, index));
        assert_eq!(loaded.layout(), page.layout());
        let mut by_name = GraphPage::new().add_plot(plot("a")).add_plot(plot("b"));
        assert!(by_name.load_from_project_by_name(&project, "Project page"));
        assert_eq!(by_name.name_text(), Some("Project page"));
        assert!(!by_name.load_from_project(&project, 9));
        assert!(!by_name.load_from_project_by_name(&project, "missing"));
    }

    #[test]
    fn layer_index_accessors() {
        let mut page = GraphPage::new().add_plot(plot("a")).add_plot(plot("b"));
        assert_eq!(page.layer(0).map(|layer| layer.plot().id()), Some("a"));
        assert_eq!(page.layer(1).map(|layer| layer.plot().id()), Some("b"));
        assert!(page.layer(2).is_none());
        assert_eq!(page.layers_mut().len(), 2);
        page.layer_mut(1).unwrap().set_visible(false);
        assert!(!page.layer(1).unwrap().is_visible());
    }

    #[test]
    fn apply_layout_matches_layer_ids() {
        let rect_a = NormalizedRect::new(0.0, 0.0, 0.5, 0.5);
        let rect_b = NormalizedRect::new(0.5, 0.0, 0.5, 0.5);
        let layout = PageLayout {
            name: None,
            template: Some(Template::Grid {
                rows: 1,
                columns: 2,
            }),
            layers: vec![rect_a, rect_b],
            layer_ids: vec!["a".into(), "b".into()],
            visible: vec![true, true],
            page_size: None,
        };
        let mut page = GraphPage::new().add_plot(plot("b")).add_plot(plot("a"));
        page.apply_layout(&layout);
        let applied = page.layout();
        assert_eq!(applied.layers, vec![rect_b, rect_a]);
    }

    #[test]
    fn layout_save_and_load_file() {
        let page = GraphPage::new()
            .template(Template::Horizontal2Panel)
            .add_plot(plot("save"))
            .add_plot(plot("load"));
        let path =
            std::env::temp_dir().join(format!("gpui_plot_layout_{}.json", std::process::id()));
        page.layout().save(&path).unwrap();
        let loaded = PageLayout::load(&path).unwrap();
        assert_eq!(loaded, page.layout());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn extended_templates_grid() {
        assert_eq!(Template::ThreeByTwo.grid(), (3, 2));
        assert_eq!(Template::TwoByThree.grid(), (2, 3));
        assert_eq!(Template::ThreeByOne.grid(), (3, 1));
        assert_eq!(Template::OneByThree.grid(), (1, 3));
        assert_eq!(Template::OneByFour.grid(), (1, 4));
        assert_eq!(Template::FourByOne.grid(), (4, 1));
        assert_eq!(Template::TwoByFour.grid(), (2, 4));
        assert_eq!(Template::FourByTwo.grid(), (4, 2));
    }

    #[test]
    fn graph_page_reports_template_and_size() {
        let page = GraphPage::new()
            .name("Page A")
            .template(Template::TwoByFour)
            .size(gpui::px(800.0), gpui::px(600.0));
        assert_eq!(page.selected_template(), Some(Template::TwoByFour));
        assert!(page.page_size().is_some());
        assert_eq!(page.name_text(), Some("Page A"));
    }

    #[test]
    fn layer_management_methods() {
        let mut page = GraphPage::new().add_plot(plot("one")).add_plot(plot("two"));
        assert_eq!(page.layer_count(), 2);
        assert_eq!(page.layers().len(), 2);
        assert_eq!(page.layers()[0].plot().id, "one");
        let rect = NormalizedRect::new(0.0, 0.0, 0.5, 0.5);
        page.layers[0].set_rect(rect);
        assert_eq!(page.layers()[0].normalized_rect(), rect);
        let rect2 = NormalizedRect::new(0.1, 0.2, 0.3, 0.4);
        page.layer_mut(0).unwrap().set_rect(rect2);
        assert_eq!(page.layers()[0].normalized_rect(), rect2);
        assert!(page.layer_mut(9).is_none());
        assert!(page.remove_layer(0).is_some());
        assert_eq!(page.layer_count(), 1);
        assert!(page.remove_layer(9).is_none());
        page.clear_layers();
        assert_eq!(page.layer_count(), 0);
    }

    #[test]
    fn move_layer_reorders_layers() {
        let mut page = GraphPage::new()
            .add_plot(plot("one"))
            .add_plot(plot("two"))
            .add_plot(plot("three"));
        assert!(page.move_layer(0, 2));
        assert_eq!(page.layers()[0].plot().id, "two");
        assert_eq!(page.layers()[1].plot().id, "three");
        assert_eq!(page.layers()[2].plot().id, "one");
        assert!(page.move_layer(1, 1));
        assert!(!page.move_layer(0, 3));
        assert!(!page.move_layer(3, 0));
    }

    #[test]
    fn hidden_layer_is_excluded_from_svg() {
        let mut page = GraphPage::new().add_plot(plot("one")).add_plot(plot("two"));
        assert!(page.layers()[0].is_visible());
        page.layer_mut(0).unwrap().set_visible(false);
        assert!(!page.layers()[0].is_visible());
        let output = page.to_svg(640.0, 480.0);
        assert!(!output.contains("gpui-plot-area-0"));
        assert!(output.contains("gpui-plot-area-1"));
        page.layer_mut(0).unwrap().set_visible(true);
        let output = page.to_svg(640.0, 480.0);
        assert!(output.contains("gpui-plot-area-0"));
    }

    #[test]
    fn link_x_shares_all_layer_handles() {
        let page = GraphPage::new()
            .add_plot(plot("one"))
            .add_plot(plot("two"))
            .link_x();
        assert!(std::sync::Arc::ptr_eq(
            page.layers[0].plot.shared_x.as_ref().unwrap(),
            page.layers[1].plot.shared_x.as_ref().unwrap()
        ));
    }

    #[test]
    fn align_plot_areas_shares_all_layer_handles() {
        let page = GraphPage::new()
            .add_plot(plot("one"))
            .add_plot(plot("two"))
            .align_plot_areas();
        assert!(std::sync::Arc::ptr_eq(
            page.layers[0].plot.area_alignment.as_ref().unwrap(),
            page.layers[1].plot.area_alignment.as_ref().unwrap()
        ));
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
