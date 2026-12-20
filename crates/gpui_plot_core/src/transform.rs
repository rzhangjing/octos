//! 数据域与屏幕域的坐标变换。

use emath::{Pos2, Rect};

use crate::{bounds::PlotBounds, data::PlotPoint};

/// 把 `PlotBounds` 映射到屏幕矩形。
#[derive(Clone, Copy, Debug)]
pub struct PlotTransform {
    bounds: PlotBounds,
    rect: Rect,
    camera: (f32, f32),
    camera_zoom: f32,
    view_rect: Option<Rect>,
}

impl PlotTransform {
    /// 创建变换。
    pub fn new(bounds: PlotBounds, rect: Rect) -> Self {
        Self {
            bounds,
            rect,
            camera: (0.0, 0.0),
            camera_zoom: 1.0,
            view_rect: None,
        }
    }

    /// 设置 3D 相机附加旋转。
    pub fn with_camera(mut self, yaw: f32, pitch: f32) -> Self {
        self.camera = (yaw, pitch);
        self
    }

    /// 当前 3D 相机附加旋转。
    pub fn camera(&self) -> (f32, f32) {
        self.camera
    }

    /// 设置 3D 相机缩放。
    pub fn with_camera_zoom(mut self, zoom: f32) -> Self {
        self.camera_zoom = if zoom.is_finite() {
            zoom.clamp(0.1, 10.0)
        } else {
            1.0
        };
        self
    }

    /// 当前 3D 相机缩放。
    pub fn camera_zoom(&self) -> f32 {
        self.camera_zoom
    }

    /// 设置非笛卡尔图表视口矩形。
    pub fn with_view_rect(mut self, view_rect: Option<Rect>) -> Self {
        self.view_rect = view_rect;
        self
    }

    /// 当前非笛卡尔图表视口矩形。
    pub fn view_rect(&self) -> Option<Rect> {
        self.view_rect
    }

    /// 原始绘图区矩形，不包含非笛卡尔缩放/平移。
    pub fn base_rect(&self) -> Rect {
        self.rect
    }

    /// 当前数据范围。
    pub fn bounds(&self) -> PlotBounds {
        self.bounds
    }

    /// 当前屏幕矩形。
    pub fn rect(&self) -> Rect {
        self.view_rect.unwrap_or(self.rect)
    }

    /// 数据点 → 屏幕点。
    pub fn position_from_point(&self, point: PlotPoint) -> Pos2 {
        let x = if self.bounds.width().abs() > f64::EPSILON {
            (point.x - self.bounds.min_x) / self.bounds.width()
        } else {
            0.5
        };
        let y = if self.bounds.height().abs() > f64::EPSILON {
            (point.y - self.bounds.min_y) / self.bounds.height()
        } else {
            0.5
        };

        let screen_x = self.rect.min.x + (x as f32) * self.rect.width();
        let screen_y = self.rect.max.y - (y as f32) * self.rect.height();
        Pos2::new(screen_x, screen_y)
    }

    /// 屏幕点 → 数据点。
    pub fn plot_from_screen(&self, position: Pos2) -> PlotPoint {
        let x = if self.rect.width().abs() > f32::EPSILON {
            (position.x - self.rect.min.x) / self.rect.width()
        } else {
            0.5
        };
        let y = if self.rect.height().abs() > f32::EPSILON {
            (self.rect.max.y - position.y) / self.rect.height()
        } else {
            0.5
        };

        PlotPoint::new(
            self.bounds.min_x + f64::from(x) * self.bounds.width(),
            self.bounds.min_y + f64::from(y) * self.bounds.height(),
        )
    }

    /// 数据 X → 屏幕 X。
    pub fn screen_x(&self, x: f64) -> f32 {
        self.position_from_point(PlotPoint::new(x, self.bounds.min_y))
            .x
    }

    /// 数据 Y → 屏幕 Y。
    pub fn screen_y(&self, y: f64) -> f32 {
        self.position_from_point(PlotPoint::new(self.bounds.min_x, y))
            .y
    }
}

#[cfg(test)]
mod tests {
    use emath::{pos2, vec2};

    use super::*;

    fn transform() -> PlotTransform {
        PlotTransform::new(
            PlotBounds::new(-10.0, 10.0, -5.0, 5.0),
            Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 100.0)),
        )
    }

    #[test]
    fn data_to_screen_handles_inverted_y() {
        let transform = transform();
        assert_eq!(
            transform.position_from_point(PlotPoint::new(-10.0, 5.0)),
            pos2(10.0, 20.0)
        );
        assert_eq!(
            transform.position_from_point(PlotPoint::new(10.0, -5.0)),
            pos2(210.0, 120.0)
        );
    }

    #[test]
    fn screen_to_data_roundtrips() {
        let transform = transform();
        for point in [
            PlotPoint::new(0.0, 0.0),
            PlotPoint::new(-3.0, 2.0),
            PlotPoint::new(7.0, -4.0),
        ] {
            let screen = transform.position_from_point(point);
            let roundtrip = transform.plot_from_screen(screen);
            assert!((roundtrip.x - point.x).abs() < 1e-4);
            assert!((roundtrip.y - point.y).abs() < 1e-4);
        }
    }

    #[test]
    fn view_rect_and_camera_zoom_are_exposed() {
        let base = transform();
        let view = Rect::from_min_max(pos2(20.0, 30.0), pos2(100.0, 80.0));
        let transform = base.with_view_rect(Some(view)).with_camera_zoom(2.0);
        assert_eq!(transform.rect(), view);
        assert_eq!(transform.base_rect(), base.rect());
        assert_eq!(transform.camera_zoom(), 2.0);
        assert_eq!(transform.view_rect(), Some(view));
        assert_eq!(transform.with_camera_zoom(f32::NAN).camera_zoom(), 1.0);
    }
}
