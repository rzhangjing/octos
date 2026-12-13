//! 存储核与访问层共用的错误类型。
//!
//! 错误枚举保持简单、可比较，方便调用方匹配和测试断言。

/// 存储与访问操作返回的错误。
///
/// 每个变体都对应一个明确的失败原因，调用方可以据此决定是提示用户、
/// 重试查询，还是视为程序错误。
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DataError {
    /// 请求的 TypeId 没有在 [`crate::TypeId`] 注册表中。
    #[error("type {0:?} is not registered")]
    TypeNotFound(crate::TypeId),

    /// 按 Key 查询时对象不存在。
    #[error("object key is not present")]
    KeyNotFound,

    /// 插入或换键时目标 Key 已经被占用。
    #[error("object key already exists")]
    DuplicateKey,

    /// ObjectId 存在过，但对象已经被删除或整体替换。
    #[error("object id is stale or removed")]
    StaleObject,

    /// 过滤器的字段下标不在 `0..8`。
    #[error("key field index must be in 0..8")]
    InvalidKeyField,

    /// 同一个字段被配置了两个不同的限制。
    #[error("the filter contains conflicting rules for the same field")]
    ConflictingFilter,

    /// 需要受限过滤器，但调用方传入了空过滤器。
    #[error("a restricted filter is required; use clear_type for an unrestricted clear")]
    UnrestrictedClear,

    /// 多类型操作中同一个 TypeId 出现了多次。
    #[error("a type id appears more than once in the target list")]
    DuplicateTypeTarget,

    /// `update_if` 的期望版本与当前对象版本不一致。
    #[error("the expected object version does not match")]
    VersionConflict,

    /// 容器下标越界。
    #[error("the index is outside the container")]
    IndexOutOfBounds,

    /// 在同一个线程中重入了同一类型的锁。
    #[error("the storage cell is already borrowed by this thread")]
    ReentrantAccess,

    /// 查询过于宽泛，既没有可用前缀，也没有显式允许扫描。
    #[error("the query is too broad; provide an indexed prefix or raise the limit")]
    QueryTooBroad,

    /// 类型 schema 与请求的操作不匹配。
    #[error("the type schema does not describe the requested operation")]
    SchemaMismatch,
}
