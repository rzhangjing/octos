//! 可绘制图元协议。

use ecolor::Color32;

use crate::{bounds::PlotBounds, shape::PlotShape, transform::PlotTransform};

/// 绘图中的一个图元。
///
/// 对应 `egui_plot::PlotItem`，但输出使用本库的 `PlotShape`，不依赖 egui。
pub trait PlotItem: 'static {
    /// 图例名称。
    fn name(&self) -> Option<&str> {
        None
    }

    /// 图例颜色。
    fn color(&self) -> Option<Color32> {
        None
    }

    /// 数据范围；返回 `None` 表示无法在绘制前确定，例如动态生成器。
    fn bounds(&self) -> Option<PlotBounds>;

    /// 为当前变换生成形状。
    fn shapes(&self, transform: &PlotTransform, shapes: &mut Vec<PlotShape>);
}
