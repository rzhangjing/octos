//! 演示用领域模型。新类型按《Rust 结构与枚举定义规范》书写；旧字段注释保留 `。` 以覆盖兼容性。
//!
//! 该 crate 只用于 `ew-types` 的正向/负向演示，不参与生产构建。

// 演示模型的部分字段只用于展示类型卡结构，不会在 demo crate 内被读取。
#![allow(dead_code)]

// 领域模块：order 与 user 分别覆盖订单和用户两类结构。
pub mod domain;

// 统一从 crate 根重导出领域类型，方便外部按 `demo::Order` 使用。
pub use domain::order::{
    Currency, LineItem, Money, Order, OrderError, OrderId, OrderResult, OrderStatus, PaymentState,
};
pub use domain::user::{Load, Role, User, UserId};
