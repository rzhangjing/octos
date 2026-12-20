//! 图例配置。

/// 图例在绘图区中的位置。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LegendPosition {
    /// 右上角。
    #[default]
    TopRight,
    /// 左上角。
    TopLeft,
    /// 右下角。
    BottomRight,
    /// 左下角。
    BottomLeft,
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Legend {
    /// 是否显示。
    pub visible: bool,
    /// 位置。
    pub position: LegendPosition,
    /// 图例标题。
    pub title: Option<String>,
    /// 排列方向。
    pub orientation: LegendOrientation,
}

impl Default for Legend {
    fn default() -> Self {
        Self::top_right()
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
        }
    }

    /// 右上角图例。
    pub const fn top_right() -> Self {
        Self {
            visible: true,
            position: LegendPosition::TopRight,
            title: None,
            orientation: LegendOrientation::Vertical,
        }
    }

    /// 左上角图例。
    pub const fn top_left() -> Self {
        Self {
            visible: true,
            position: LegendPosition::TopLeft,
            title: None,
            orientation: LegendOrientation::Vertical,
        }
    }

    /// 右下角图例。
    pub const fn bottom_right() -> Self {
        Self {
            visible: true,
            position: LegendPosition::BottomRight,
            title: None,
            orientation: LegendOrientation::Vertical,
        }
    }

    /// 左下角图例。
    pub const fn bottom_left() -> Self {
        Self {
            visible: true,
            position: LegendPosition::BottomLeft,
            title: None,
            orientation: LegendOrientation::Vertical,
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
            .position(LegendPosition::BottomRight)
            .visible(false);
        assert_eq!(moved.position, LegendPosition::BottomRight);
        assert!(!moved.visible);
        assert_eq!(Legend::hidden().title, None);
    }
}
