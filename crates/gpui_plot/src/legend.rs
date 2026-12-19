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

/// 图例配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Legend {
    /// 是否显示。
    pub visible: bool,
    /// 位置。
    pub position: LegendPosition,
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
        }
    }

    /// 右上角图例。
    pub const fn top_right() -> Self {
        Self {
            visible: true,
            position: LegendPosition::TopRight,
        }
    }

    /// 左上角图例。
    pub const fn top_left() -> Self {
        Self {
            visible: true,
            position: LegendPosition::TopLeft,
        }
    }

    /// 右下角图例。
    pub const fn bottom_right() -> Self {
        Self {
            visible: true,
            position: LegendPosition::BottomRight,
        }
    }

    /// 左下角图例。
    pub const fn bottom_left() -> Self {
        Self {
            visible: true,
            position: LegendPosition::BottomLeft,
        }
    }
}
