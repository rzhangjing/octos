//! 网络图（圆形布局）。

use ecolor::Color32;

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke, TextAlign},
    transform::PlotTransform,
};

/// 网络节点。
#[derive(Clone, Debug)]
pub struct NetworkNode {
    /// 节点标签。
    pub label: String,
}

/// 网络边。
#[derive(Clone, Copy, Debug)]
pub struct NetworkEdge {
    /// 起点。
    pub from: usize,
    /// 终点。
    pub to: usize,
    /// 权重。
    pub weight: f64,
}

/// 网络图。
pub struct Network {
    nodes: Vec<NetworkNode>,
    edges: Vec<NetworkEdge>,
    name: Option<String>,
    node_color: Color32,
    edge_color: Color32,
    radius: f32,
}

impl Network {
    /// 创建网络图。
    pub fn new(
        nodes: impl IntoIterator<Item = NetworkNode>,
        edges: impl IntoIterator<Item = NetworkEdge>,
    ) -> Self {
        Self {
            nodes: nodes.into_iter().collect(),
            edges: edges.into_iter().collect(),
            name: None,
            node_color: Color32::from_rgb(79, 143, 247),
            edge_color: Color32::from_rgb(120, 120, 130),
            radius: 5.0,
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置颜色。
    pub fn colors(mut self, node: Color32, edge: Color32) -> Self {
        self.node_color = node;
        self.edge_color = edge;
        self
    }

    /// 设置节点半径。
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
}

impl PlotItem for Network {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        Some(self.node_color)
    }

    fn bounds(&self) -> Option<PlotBounds> {
        None
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        let count = self.nodes.len();
        if count == 0 {
            return None;
        }
        let rect = transform.rect();
        let center = rect.center();
        let orbit = rect.width().min(rect.height()) * 0.36;
        (0..count)
            .filter_map(|index| {
                let angle = index as f32 / count as f32 * std::f32::consts::TAU;
                let screen = emath::pos2(
                    center.x + orbit * angle.cos(),
                    center.y - orbit * angle.sin(),
                );
                let distance = cursor.distance(screen);
                if distance > radius {
                    return None;
                }
                let degree = self
                    .edges
                    .iter()
                    .filter(|edge| {
                        edge.from < count
                            && edge.to < count
                            && edge.from != edge.to
                            && (edge.from == index || edge.to == index)
                    })
                    .count();
                let weight = self
                    .edges
                    .iter()
                    .filter(|edge| {
                        edge.from < count
                            && edge.to < count
                            && edge.from != edge.to
                            && (edge.from == index || edge.to == index)
                    })
                    .map(|edge| edge.weight.abs())
                    .sum::<f64>();
                Some((
                    distance,
                    index,
                    screen,
                    format!(
                        "{}: degree {degree}, weight {weight:.2}",
                        self.nodes[index].label
                    ),
                ))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, index, screen, label)| PlotHit {
                point: crate::PlotPoint::new(index as f64, 0.0),
                screen,
                label,
            })
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        let count = self.nodes.len();
        if count == 0 {
            return;
        }
        let rect = transform.rect();
        let center = rect.center();
        let radius = rect.width().min(rect.height()) * 0.36;
        let position = |index: usize| {
            let angle = index as f32 / count as f32 * std::f32::consts::TAU;
            emath::pos2(
                center.x + radius * angle.cos(),
                center.y - radius * angle.sin(),
            )
        };
        for edge in &self.edges {
            if edge.from >= count || edge.to >= count || edge.from == edge.to {
                continue;
            }
            let a = position(edge.from);
            let b = position(edge.to);
            shapes.push(PlotShape::Line {
                points: vec![a, b],
                stroke: PlotStroke::new(
                    (edge.weight.abs() as f32 * 0.4).clamp(0.5, 3.0),
                    self.edge_color,
                ),
            });
        }
        for (index, node) in self.nodes.iter().enumerate() {
            let p = position(index);
            shapes.push(PlotShape::Circle {
                center: p,
                radius: self.radius,
                fill: self.node_color,
                stroke: Some(PlotStroke::new(0.8, Color32::from_rgb(235, 235, 235))),
            });
            shapes.push(PlotShape::Text {
                position: emath::pos2(p.x, p.y - self.radius - 4.0),
                text: node.label.clone(),
                color: Color32::from_rgb(225, 225, 225),
                size: 10.0,
                align: TextAlign::Center,
            });
        }
    }
}
