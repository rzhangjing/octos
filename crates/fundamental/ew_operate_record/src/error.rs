//! 错误类型。
//!
//! 本模块只定义中间件自己的错误枚举与结果别名：数据库错误、IO 错误、
//! 记录内容非法、记录器已关闭、队列已满。业务侧通常只需要 `Result<T>`，
//! 不必关心具体变体，但需要区分「被丢弃」与「已关闭」时可以用 `matches!` 判断。

use thiserror::Error;

/// 中间件错误。
///
/// 所有变体都携带足够定位问题的信息（底层错误或具体字段名），
/// 并实现了 `std::error::Error`，可以直接用 `?` 向上传播。
#[derive(Debug, Error)]
pub enum Error {
    /// 数据库读写失败。
    #[error("数据库错误: {0}")]
    Db(#[from] rusqlite::Error),

    /// 创建目录 / 打开文件失败。
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),

    /// 记录内容不合法（空的操作人 / 动作、字段超长等）。
    ///
    /// 这类错误在入队之前就会被发现，因此不会污染队列，也不会被计入
    /// [`crate::Stats`] 中的任何计数器。
    #[error("非法的操作记录: {0}")]
    Invalid(String),

    /// 记录器已关闭。
    ///
    /// 关闭之后 `log` / `flush` / `sender` 都会返回它；
    /// 查询类操作仍然可用（只读连接仍在）。
    #[error("记录器已关闭")]
    Closed,

    /// 队列已满，本条记录被丢弃。
    ///
    /// 这是有意为之的背压策略：宁可丢弃并计数，也不阻塞业务线程。
    /// 丢弃次数可以通过 [`crate::Recorder::stats`] 的
    /// [`crate::Stats::dropped`] 观察。
    #[error("队列已满（容量 {capacity}），本条记录被丢弃")]
    QueueFull {
        /// 队列容量（即 `Options::queue_capacity` 的取值）。
        capacity: usize,
    },
}

/// 中间件结果。
///
/// 错误类型有默认值 [`Error`]，因此写 `Result<T>` 即可；
/// 需要自定义错误类型时可以显式写成 `Result<T, E>`。
pub type Result<T, E = Error> = std::result::Result<T, E>;
