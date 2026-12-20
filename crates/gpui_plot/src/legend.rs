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
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：判断条件是否成立。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`is_outside` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `is_outside` 的实现时请同步检查调用方与回归测试。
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
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`default` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `default` 的实现时请同步检查调用方与回归测试。
    fn default() -> Self {
        Self::right()
    }
}

impl Legend {
    /// 隐藏图例。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`hidden` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `hidden` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`top_right` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `top_right` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`top` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `top` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`bottom` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `bottom` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`left` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `left` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`right` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `right` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`inside_top_right` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `inside_top_right` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`inside_top_left` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `inside_top_left` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`inside_bottom_left` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `inside_bottom_left` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`inside_bottom_right` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `inside_bottom_right` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`top_left` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `top_left` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`bottom_right` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `bottom_right` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`bottom_left` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `bottom_left` 的实现时请同步检查调用方与回归测试。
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
    /// 输入：`self`、`title`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`title` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `title` 的实现时请同步检查调用方与回归测试。
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// 设置是否显示图例。
    /// 输入：`self`、`visible`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`visible` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `visible` 的实现时请同步检查调用方与回归测试。
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// 设置图例位置。
    /// 输入：`self`、`position`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`position` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `position` 的实现时请同步检查调用方与回归测试。
    pub fn position(mut self, position: LegendPosition) -> Self {
        self.position = position;
        self
    }

    /// 设置图例排列方向。
    /// 输入：`self`、`orientation`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`orientation` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `orientation` 的实现时请同步检查调用方与回归测试。
    pub fn orientation(mut self, orientation: LegendOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// 设置水平排列。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`horizontal` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `horizontal` 的实现时请同步检查调用方与回归测试。
    pub fn horizontal(mut self) -> Self {
        self.orientation = LegendOrientation::Horizontal;
        self
    }

    /// 设置图例区域宽度（像素）。
    /// 输入：`self`、`width`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`width` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `width` 的实现时请同步检查调用方与回归测试。
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(1.0));
        self
    }

    /// 设置是否显示“全部显示 / 全部隐藏”按钮。
    /// 输入：`self`、`show`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`show_controls` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `show_controls` 的实现时请同步检查调用方与回归测试。
    pub fn show_controls(mut self, show: bool) -> Self {
        self.show_controls = show;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `builder_preserves_position_and_title` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `builder_preserves_position_and_title` 对应的行为路径。
    /// 备注：调整 `builder_preserves_position_and_title` 的断言时请保持测试意图一致。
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
