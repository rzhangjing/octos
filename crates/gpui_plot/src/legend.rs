//! 图例配置。

/// 图例位置；默认与 ECharts 类似，放置在绘图区外侧。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LegendPosition {
    /// 绘图区上方左侧。
    TopLeft,
    /// 绘图区上方居中。
    Top,
    /// 绘图区上方右侧。
    #[default]
    TopRight,
    /// 绘图区左侧。
    Left,
    /// 绘图区右侧。
    Right,
    /// 绘图区下方左侧。
    BottomLeft,
    /// 绘图区下方居中。
    Bottom,
    /// 绘图区下方右侧。
    BottomRight,
    /// 绘图区内部左上角。
    InsideTopLeft,
    /// 绘图区内部右上角。
    InsideTopRight,
    /// 绘图区内部左下角。
    InsideBottomLeft,
    /// 绘图区内部右下角。
    InsideBottomRight,
}

impl LegendPosition {
    /// 是否位于绘图区外侧并占用布局空间。
    pub fn is_outside(&self) -> bool {
        !matches!(
            self,
            Self::InsideTopLeft
                | Self::InsideTopRight
                | Self::InsideBottomLeft
                | Self::InsideBottomRight
        )
    }
}

/// 图例排列方向。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LegendOrientation {
    /// 垂直排列。
    #[default]
    Vertical,
    /// 水平排列。
    Horizontal,
}

/// 图例配置。
#[derive(Clone, Debug, PartialEq)]
pub struct Legend {
    /// 是否显示。
    pub visible: bool,
    /// 位置。
    pub position: LegendPosition,
    /// 图例标题。
    pub title: Option<String>,
    /// 排列方向。
    pub orientation: LegendOrientation,
    /// 图例面板宽度；None 时按符号和最长文本自动计算。
    pub width: Option<f32>,
    /// 是否显示“全部显示 / 全部隐藏”按钮。
    pub show_controls: bool,
}

impl Default for Legend {
    fn default() -> Self {
        Self::right()
    }
}

impl Legend {
    /// 隐藏图例。
    pub const fn hidden() -> Self {
        Self {
            visible: false,
            position: LegendPosition::TopRight,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 右上角图例。
    pub const fn top_right() -> Self {
        Self {
            visible: true,
            position: LegendPosition::TopRight,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 上方居中图例。
    pub const fn top() -> Self {
        Self {
            visible: true,
            position: LegendPosition::Top,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 下方居中图例。
    pub const fn bottom() -> Self {
        Self {
            visible: true,
            position: LegendPosition::Bottom,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 左侧图例。
    pub const fn left() -> Self {
        Self {
            visible: true,
            position: LegendPosition::Left,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 右侧图例。
    pub const fn right() -> Self {
        Self {
            visible: true,
            position: LegendPosition::Right,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 绘图区内部右上角图例。
    pub const fn inside_top_right() -> Self {
        Self {
            visible: true,
            position: LegendPosition::InsideTopRight,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 绘图区内部左上角图例。
    pub const fn inside_top_left() -> Self {
        Self {
            visible: true,
            position: LegendPosition::InsideTopLeft,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 绘图区内部左下角图例。
    pub const fn inside_bottom_left() -> Self {
        Self {
            visible: true,
            position: LegendPosition::InsideBottomLeft,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 绘图区内部右下角图例。
    pub const fn inside_bottom_right() -> Self {
        Self {
            visible: true,
            position: LegendPosition::InsideBottomRight,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 左上角图例。
    pub const fn top_left() -> Self {
        Self {
            visible: true,
            position: LegendPosition::TopLeft,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 右下角图例。
    pub const fn bottom_right() -> Self {
        Self {
            visible: true,
            position: LegendPosition::BottomRight,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 左下角图例。
    pub const fn bottom_left() -> Self {
        Self {
            visible: true,
            position: LegendPosition::BottomLeft,
            title: None,
            orientation: LegendOrientation::Vertical,
            width: None,
            show_controls: true,
        }
    }

    /// 设置图例标题。
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// 设置是否显示图例。
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// 设置图例位置。
    pub fn position(mut self, position: LegendPosition) -> Self {
        self.position = position;
        self
    }

    /// 设置图例排列方向。
    pub fn orientation(mut self, orientation: LegendOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// 设置水平排列。
    pub fn horizontal(mut self) -> Self {
        self.orientation = LegendOrientation::Horizontal;
        self
    }

    /// 设置图例区域宽度（像素）。
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(1.0));
        self
    }

    /// 设置是否显示“全部显示 / 全部隐藏”按钮。
    pub fn show_controls(mut self, show: bool) -> Self {
        self.show_controls = show;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_preserves_position_and_title() {
        let legend = Legend::bottom_left().title("Series");
        assert!(legend.visible);
        assert_eq!(legend.position, LegendPosition::BottomLeft);
        assert_eq!(legend.title.as_deref(), Some("Series"));
        assert_eq!(legend.orientation, LegendOrientation::Vertical);
        let horizontal = legend.horizontal();
        assert_eq!(horizontal.orientation, LegendOrientation::Horizontal);
        let moved = horizontal
            .position(LegendPosition::InsideBottomRight)
            .visible(false);
        assert_eq!(moved.position, LegendPosition::InsideBottomRight);
        assert!(!moved.visible);
        assert_eq!(Legend::hidden().title, None);
        assert!(LegendPosition::Top.is_outside());
        assert!(!LegendPosition::InsideTopRight.is_outside());
        let sized = Legend::right().width(160.0);
        assert_eq!(sized.position, LegendPosition::Right);
        assert_eq!(sized.width, Some(160.0));
        assert!(sized.show_controls);
        assert!(!sized.show_controls(false).show_controls);
        assert_eq!(Legend::default().position, LegendPosition::Right);
    }
}
