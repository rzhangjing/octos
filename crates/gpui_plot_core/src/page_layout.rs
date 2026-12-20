//! 可序列化的页面布局类型。

use serde::{Deserialize, Serialize};

use crate::PlotError;

/// 图层在页面中的归一化位置。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NormalizedRect {
    /// 左上角 X。
    pub x: f32,
    /// 左上角 Y。
    pub y: f32,
    /// 宽度。
    pub width: f32,
    /// 高度。
    pub height: f32,
}

impl Default for NormalizedRect {
    /// 功能：返回默认值（`default`）。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn default() -> Self {
        Self::FULL
    }
}

impl NormalizedRect {
    /// 整个页面。
    pub const FULL: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };

    /// 创建归一化矩形。
    /// 输入：`x`、`y`、`width`、`height`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// 按行列生成网格单元。
    /// 输入：`row`、`column`、`rows`、`columns`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn grid(row: usize, column: usize, rows: usize, columns: usize) -> Self {
        let rows = rows.max(1) as f32;
        let columns = columns.max(1) as f32;
        Self {
            x: column as f32 / columns,
            y: row as f32 / rows,
            width: 1.0 / columns,
            height: 1.0 / rows,
        }
    }
}

/// 页面模板。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Template {
    /// 单图层。
    #[default]
    Single,
    /// 上下两面板。
    Vertical2Panel,
    /// 左右两面板。
    Horizontal2Panel,
    /// 2×2 四面板。
    FourPanel,
    /// 3×3 九面板。
    NinePanel,
    /// 3×2 六面板。
    ThreeByTwo,
    /// 2×3 六面板。
    TwoByThree,
    /// 3×1 三面板。
    ThreeByOne,
    /// 1×3 三面板。
    OneByThree,
    /// 1×4 四面板。
    OneByFour,
    /// 4×1 四面板。
    FourByOne,
    /// 2×4 八面板。
    TwoByFour,
    /// 4×2 八面板。
    FourByTwo,
    /// 主图 + 左上角 inset。
    ZoomInset,
    /// 自定义网格。
    Grid {
        /// 行数。
        rows: usize,
        /// 列数。
        columns: usize,
    },
}

impl Template {
    /// 模板的（行, 列）网格。
    /// 输入：`self`。
    /// 返回：返回 `(usize, usize)`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn grid(self) -> (usize, usize) {
        match self {
            Self::Single => (1, 1),
            Self::Vertical2Panel => (2, 1),
            Self::Horizontal2Panel => (1, 2),
            Self::FourPanel => (2, 2),
            Self::NinePanel => (3, 3),
            Self::ThreeByTwo => (3, 2),
            Self::TwoByThree => (2, 3),
            Self::ThreeByOne => (3, 1),
            Self::OneByThree => (1, 3),
            Self::OneByFour => (1, 4),
            Self::FourByOne => (4, 1),
            Self::TwoByFour => (2, 4),
            Self::FourByTwo => (4, 2),
            Self::ZoomInset => (1, 1),
            Self::Grid { rows, columns } => (rows.max(1), columns.max(1)),
        }
    }
}

/// 可序列化的页面模板布局。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PageLayout {
    /// 页面名称。
    #[serde(default)]
    pub name: Option<String>,
    /// 页面模板。
    pub template: Option<Template>,
    /// 各图层的归一化矩形。
    pub layers: Vec<NormalizedRect>,
    /// 各图层 Plot id，供应用恢复模板元数据。
    #[serde(default)]
    pub layer_ids: Vec<String>,
    /// 各图层可见性。
    #[serde(default)]
    pub visible: Vec<bool>,
    /// 显式页面像素大小。
    #[serde(default)]
    pub page_size: Option<[f32; 2]>,
}

impl PageLayout {
    /// 单面板默认布局。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn single() -> Self {
        Self {
            name: None,
            template: Some(Template::Single),
            layers: vec![NormalizedRect::FULL],
            layer_ids: Vec::new(),
            visible: vec![true],
            page_size: None,
        }
    }

    /// 序列化为 JSON。
    /// 输入：`self`。
    /// 返回：返回 `String`。
    /// 行为：将当前值转换为目标形式。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// 从 JSON 反序列化。
    /// 输入：`text`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从输入来源构造当前类型。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn from_json(text: &str) -> Result<Self, PlotError> {
        serde_json::from_str(text).map_err(PlotError::from)
    }

    /// 保存布局 JSON 到文件。
    /// 输入：`self`、`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：将当前内容写入目标存储。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn save(&self, path: impl AsRef<std::path::Path>) -> Result<(), PlotError> {
        std::fs::write(path, self.to_json()).map_err(PlotError::from)
    }

    /// 从文件加载布局 JSON。
    /// 输入：`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从外部来源读取数据并完成构造。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn load(path: impl AsRef<std::path::Path>) -> Result<Self, PlotError> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        Self::from_json(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `layout_defaults` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn layout_defaults() {
        assert_eq!(NormalizedRect::default(), NormalizedRect::FULL);
        assert_eq!(Template::default(), Template::Single);
        let page = PageLayout::single();
        assert_eq!(page.template, Some(Template::Single));
        assert_eq!(page.layers, vec![NormalizedRect::FULL]);
        assert_eq!(page.visible, vec![true]);
        assert!(PageLayout::default().layers.is_empty());
    }
}
