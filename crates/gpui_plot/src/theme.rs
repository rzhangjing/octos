//! 绘图默认配色。

use ecolor::Color32;

/// 绘图配色。
#[derive(Clone, Copy, Debug)]
pub struct PlotTheme {
    /// 绘图背景。
    pub background: Color32,
    /// 主文字色。
    pub foreground: Color32,
    /// 轴线和刻度色。
    pub axis: Color32,
    /// 网格线色。
    pub grid: Color32,
    /// 默认系列颜色。
    pub series: [Color32; 6],
}

impl Default for PlotTheme {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    /// 相关：`default` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `default` 的实现时请同步检查调用方与回归测试。
    fn default() -> Self {
        Self::dark()
    }
}

impl PlotTheme {
    /// ewfuse 风格的灰黑主题。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`dark` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `dark` 的实现时请同步检查调用方与回归测试。
    pub const fn dark() -> Self {
        Self {
            background: Color32::from_rgb(30, 30, 30),
            foreground: Color32::from_rgb(212, 212, 212),
            axis: Color32::from_rgb(74, 74, 74),
            grid: Color32::from_rgb(45, 45, 45),
            series: [
                Color32::from_rgb(79, 143, 247),
                Color32::from_rgb(78, 201, 176),
                Color32::from_rgb(206, 145, 120),
                Color32::from_rgb(197, 134, 192),
                Color32::from_rgb(220, 220, 170),
                Color32::from_rgb(244, 135, 113),
            ],
        }
    }

    /// 浅色主题。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`light` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `light` 的实现时请同步检查调用方与回归测试。
    pub const fn light() -> Self {
        Self {
            background: Color32::WHITE,
            foreground: Color32::from_rgb(51, 51, 51),
            axis: Color32::from_rgb(153, 153, 153),
            grid: Color32::from_rgb(229, 229, 229),
            series: [
                Color32::from_rgb(47, 111, 235),
                Color32::from_rgb(46, 139, 87),
                Color32::from_rgb(196, 106, 27),
                Color32::from_rgb(143, 74, 184),
                Color32::from_rgb(138, 122, 0),
                Color32::from_rgb(192, 57, 43),
            ],
        }
    }

    /// 图例/系列颜色。
    /// 输入：`self`、`index`。
    /// 返回：返回 `Color32`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    /// 相关：`series_color` 的结果或状态变化由当前模块的调用方继续处理。
    /// 备注：修改 `series_color` 的实现时请同步检查调用方与回归测试。
    pub fn series_color(&self, index: usize) -> Color32 {
        self.series[index % self.series.len()]
    }
}
