//! 故意不合规的示例，仅用于演示 `ew-types check`。
//!
//! 下面的 `NoDocs` 故意不写 rustdoc，用来验证检查器能报出缺失文档。

/// 缺字段注释的结构体。
pub struct Sloppy {
    pub a: i64,
    /// 备注。
    pub b: i64,
}

// 负例：故意不写 `///`，不要在此处补文档，否则负向测试会失效。
pub struct NoDocs {
    pub x: u32,
}

/// 状态。
pub enum BadStatus {
    A,
    Other(String),
}
