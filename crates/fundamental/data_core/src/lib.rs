//! 扁平的、按类型划分的内存存储核。
//!
//! 每个类型一个 `TypeStore`、一把锁；数据驻留到显式删除。

// 错误、过滤器、Key、schema 与存储实现分文件维护。
// 模块划分：错误、过滤、Key、schema、store。
// 公开类型是稳定契约。

mod error;
// 过滤器只处理 Key 条件，不涉及业务 payload。
mod filter;
// Key8 是稳定的八字段主键。
mod key;
// TypeSchema 约定容器语义和字段含义。
mod schema;
mod store;

pub use error::DataError;
// 过滤器类型供查询与清除共用。
pub use filter::{KeyFilter, KeyRule};
pub use key::Key8;
pub use parking_lot::{RwLockReadGuard, RwLockWriteGuard};
pub use schema::{ContainerKind, IndexField, IndexRole, TypeId, TypeSchema};
// 对外只暴露稳定类型；内部索引不直接泄露。
pub use store::{Entry, ObjectId, TypeData, TypeStore};

/// Key 中的整数字段数量。
// 字段数量是公开契约，测试和调用方都可能依赖。
pub const KEY_FIELDS: usize = 8;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_has_eight_fields() {
        assert_eq!(Key8::default().0.len(), KEY_FIELDS);
    }
}
