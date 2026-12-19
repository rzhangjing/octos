//! 甘特图。

use ecolor::Color32;
use emath::{Rect, pos2};

use crate::{
    bounds::PlotBounds,
    item::{PlotHit, PlotItem},
    shape::{PlotShape, PlotStroke},
    transform::PlotTransform,
};

/// 甘特任务条。
#[derive(Clone, Copy, Debug)]
pub struct GanttTask {
    /// Y 行位置。
    pub y: f64,
    /// 开始 X。
    pub start: f64,
    /// 结束 X。
    pub end: f64,
    /// 完成比例，0..1。
    pub progress: f64,
}

impl GanttTask {
    /// 创建任务条。
    pub const fn new(y: f64, start: f64, end: f64) -> Self {
        Self {
            y,
            start,
            end,
            progress: 0.0,
        }
    }

    /// 设置完成比例。
    pub fn progress(mut self, progress: f64) -> Self {
        self.progress = progress.clamp(0.0, 1.0);
        self
    }
}

/// 甘特图。
pub struct Gantt {
    tasks: Vec<GanttTask>,
    name: Option<String>,
    colors: Vec<Color32>,
    height: f64,
}

impl Gantt {
    /// 创建甘特图。
    pub fn new(tasks: impl IntoIterator<Item = GanttTask>) -> Self {
        Self {
            tasks: tasks.into_iter().collect(),
            name: None,
            colors: vec![
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
            ],
            height: 0.6,
        }
    }

    /// 设置名称。
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// 设置任务条高度。
    pub fn height(mut self, height: f64) -> Self {
        self.height = height.clamp(0.1, 1.0);
        self
    }

    /// 设置颜色。
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color32>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }
}

impl PlotItem for Gantt {
    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn color(&self) -> Option<Color32> {
        self.colors.first().copied()
    }

    fn bounds(&self) -> Option<PlotBounds> {
        if self.tasks.is_empty() {
            return None;
        }
        let min_x = self
            .tasks
            .iter()
            .map(|task| task.start.min(task.end))
            .fold(f64::INFINITY, f64::min);
        let max_x = self
            .tasks
            .iter()
            .map(|task| task.start.max(task.end))
            .fold(f64::NEG_INFINITY, f64::max);
        let min_y = self
            .tasks
            .iter()
            .map(|task| task.y)
            .fold(f64::INFINITY, f64::min)
            - self.height;
        let max_y = self
            .tasks
            .iter()
            .map(|task| task.y)
            .fold(f64::NEG_INFINITY, f64::max)
            + self.height;
        Some(PlotBounds::new(min_x, max_x, min_y, max_y))
    }

    fn find_closest(
        &self,
        cursor: emath::Pos2,
        transform: &PlotTransform,
        radius: f32,
    ) -> Option<PlotHit> {
        self.tasks
            .iter()
            .filter_map(|task| {
                let center = (task.start + task.end) * 0.5;
                let point = crate::PlotPoint::new(center, task.y);
                let screen = transform.position_from_point(point);
                let distance = cursor.distance(screen);
                (distance <= radius).then_some((distance, task, point, screen))
            })
            .min_by(|left, right| {
                left.0
                    .partial_cmp(&right.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(_, task, point, screen)| PlotHit {
                point,
                screen,
                label: format!(
                    "{} → {}  ({:.0}%)",
                    task.start,
                    task.end,
                    task.progress * 100.0
                ),
            })
    }

    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>) {
        for (index, task) in self.tasks.iter().enumerate() {
            let a = transform.position_from_point(crate::PlotPoint::new(task.start, task.y));
            let b = transform.position_from_point(crate::PlotPoint::new(task.end, task.y));
            let top = transform.screen_y(task.y + self.height * 0.5);
            let bottom = transform.screen_y(task.y - self.height * 0.5);
            let rect = Rect::from_min_max(
                pos2(a.x.min(b.x), top.min(bottom)),
                pos2(a.x.max(b.x), top.max(bottom)),
            );
            shapes.push(PlotShape::Rect {
                rect,
                radius: 2.0,
                fill: self
                    .colors
                    .get(index % self.colors.len().max(1))
                    .copied()
                    .unwrap_or(Color32::from_rgb(79, 143, 247)),
                stroke: Some(PlotStroke::new(0.5, Color32::from_rgb(30, 30, 30))),
            });
            if task.progress > 0.0 {
                let progress_end = task.start + (task.end - task.start) * task.progress;
                let mid =
                    transform.position_from_point(crate::PlotPoint::new(progress_end, task.y));
                let progress_rect = Rect::from_min_max(
                    pos2(a.x.min(mid.x), top.min(bottom)),
                    pos2(a.x.max(mid.x), top.max(bottom)),
                );
                shapes.push(PlotShape::Rect {
                    rect: progress_rect,
                    radius: 2.0,
                    fill: Color32::from_rgba_unmultiplied(255, 255, 255, 70),
                    stroke: None,
                });
            }
        }
    }
}
