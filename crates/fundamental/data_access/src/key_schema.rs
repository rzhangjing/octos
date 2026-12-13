//! 命名 Key schema。
//!
//! 每个数据族定义一个小的 `Copy` 结构体，调用方不必记住 8 个裸整数的顺序。

use data_core::Key8;

/// [`Key8`] 的类型化、命名字段视图。
pub trait KeySchema: Copy {
    /// 按 Key 顺序排列的字段名。
    const FIELDS: [&'static str; 8];

    fn to_key8(self) -> Key8;

    fn from_key8(key: Key8) -> Self;
}
