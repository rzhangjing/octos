//! 基于 `data_core` 的友好访问层。
//!
//! 提供类型化 CRUD、整体对象 guard、批量读取和过滤清除。

// 类型化句柄、对象 guard、注册表和命名 Key 分别成模块。
mod handle;
mod key_schema;
// DataManager 负责注册与多类型清除。
mod manager;
mod object;

pub use data_core::{
    ContainerKind, DataError, IndexField, IndexRole, Key8, KeyFilter, KeyRule, ObjectId, TypeId,
    TypeSchema,
};
// 业务模块主要使用 TypeHandle 和 DataManager。
pub use handle::TypeHandle;
pub use key_schema::KeySchema;
// 清除报告类型随注册表一起导出。
pub use manager::{ClearReport, DataManager, TypeClear, object_ref};
// 对象引用/元数据与快照对外暴露。
pub use object::{
    BatchRead, ObjectMeta, ObjectReadGuard, ObjectRef, ObjectWriteGuard, TypeSnapshot,
};
