//! 可绘制图元协议。

use ecolor::Color32;
use emath::Pos2;

use crate::{bounds::PlotBounds, shape::PlotShape, transform::PlotTransform};

/// 鼠标悬停命中结果。
#[derive(Clone, Debug)]
pub struct PlotHit {
    /// 数据点。
    pub point: crate::PlotPoint,
    /// 屏幕点。
    pub screen: Pos2,
    /// 显示标签。
    pub label: String,
}

/// 图元所属的额外坐标轴。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisSide {
    /// 左侧主 Y 轴。
    Left,
    /// 右侧独立 Y 轴。
    Right,
    /// 顶部独立 X 轴。
    Top,
}

/// 绘图中的一个图元。
///
/// 对应 `egui_plot::PlotItem`，但输出使用本库的 `PlotShape`，不依赖 egui。
pub trait PlotItem: 'static {
    /// 图元所属的额外坐标轴，默认左侧主 Y 轴。
    /// 输入：`self`。
    /// 返回：返回 `AxisSide`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn axis_side(&self) -> AxisSide {
        AxisSide::Left
    }

    /// 是否使用 3D 相机投影。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：判断条件是否成立。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn is_3d(&self) -> bool {
        false
    }

    /// 图例名称。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn name(&self) -> Option<&str> {
        None
    }

    /// 图例颜色。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn color(&self) -> Option<Color32> {
        None
    }

    /// 数据范围；返回 `None` 表示无法在绘制前确定，例如动态生成器。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn bounds(&self) -> Option<PlotBounds>;

    /// 为当前变换生成形状。
    /// 输入：`self`、`transform`、`shapes`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>);

    /// 查找距离鼠标最近的数据点。
    /// 输入：`self`、`_cursor`、`_transform`、`_radius`。
    /// 返回：返回可选值。
    /// 行为：在候选集合中查找匹配项。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn find_closest(
        &self,
        _cursor: Pos2,
        _transform: &PlotTransform,
        _radius: f32,
    ) -> Option<PlotHit> {
        None
    }
}
