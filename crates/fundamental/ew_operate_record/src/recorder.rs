//! 记录器：有界队列 + 后台批量写库。
//!
//! 结构分为三部分：
//!
//! * [`Recorder`] —— 面向调用方的轻量句柄（内部是 `Arc`，克隆廉价）；
//! * 后台写入线程 —— 由 `start()` 拉起，循环执行「收命令 -> 合批 -> 提交」；
//! * 命令通道 —— `Record` 携带待写记录，`Flush` 携带一个用于同步的 ack 通道。
//!
//! 关键取舍：`log()` 只做 `try_send`，队列满时立刻返回 [`Error::QueueFull`]，
//! 绝不在调用线程上等待数据库。这样界面与请求线程永远不会被写库拖慢，
//! 代价是极端积压时会丢弃记录（丢弃次数可在 [`Stats::dropped`] 中看到）。

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use time::OffsetDateTime;

use crate::error::{Error, Result};
use crate::log::{LogEntry, OperationLog, PendingLog};
use crate::query::Query;
use crate::store::Store;

/// 队列默认容量（最大待写条数）。
///
/// 4096 条足以吸收一次界面批量操作或一次导入的突发流量，
/// 而占用的内存仍然很小。
pub const DEFAULT_QUEUE_CAPACITY: usize = 4096;
/// 单批默认最大条数。
///
/// 256 条摊薄一次事务的开销，同时让单次提交的延迟保持在毫秒级。
pub const DEFAULT_BATCH_SIZE: usize = 256;

// ---------------------------------------------------------------------------
// 参数与统计
// ---------------------------------------------------------------------------

/// 记录器参数。
///
/// 通过 [`Options::new`] 或 `Options::default()` 取得默认值，再用构建器方法调整。
/// 参数在 [`Recorder::open_with`] 时一次性生效，运行期间不可变。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// 队列容量：积压超过该值后，新记录被丢弃并计入 [`Stats::dropped`]。
    ///
    /// 必须大于 0，否则 `open_with` 返回 [`Error::Invalid`]。
    pub queue_capacity: usize,
    /// 单个事务最多写入多少条（有积压时才合批）。
    ///
    /// 必须大于 0，否则 `open_with` 返回 [`Error::Invalid`]。
    pub batch_size: usize,
}

impl Default for Options {
    /// 默认参数：容量 [`DEFAULT_QUEUE_CAPACITY`]、批大小 [`DEFAULT_BATCH_SIZE`]。
    fn default() -> Self {
        Self {
            queue_capacity: DEFAULT_QUEUE_CAPACITY,
            batch_size: DEFAULT_BATCH_SIZE,
        }
    }
}

impl Options {
    /// 默认参数。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置队列容量。
    ///
    /// 容量越大，抗突发能力越强，但积压时占用的内存也越多；
    /// 为 0 属于非法配置，会在打开记录器时被拒绝。
    #[must_use]
    pub fn queue_capacity(mut self, queue_capacity: usize) -> Self {
        self.queue_capacity = queue_capacity;
        self
    }

    /// 设置单批条数。
    ///
    /// 批量越大，单位写入成本越低，但单次提交的延迟与内存峰值也越高。
    #[must_use]
    pub fn batch_size(mut self, batch_size: usize) -> Self {
        self.batch_size = batch_size;
        self
    }
}

/// 运行统计。
///
/// 所有计数器都是「自打开以来」的累计值，单调递增，不会因清理或查询而清零。
/// 四个计数器满足：`accepted == written + failed + (仍在队列中待写的条数)`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// 成功入队条数。
    pub accepted: u64,
    /// 成功写库条数。
    pub written: u64,
    /// 写库失败条数（重试一次后仍失败）。
    pub failed: u64,
    /// 因队列满被丢弃条数。
    pub dropped: u64,
}

// ---------------------------------------------------------------------------
// 内部状态：原子计数器、命令通道与共享句柄
// ---------------------------------------------------------------------------

/// 原子计数器集合，由调用线程与写入线程共享。
///
/// 全部使用 `Relaxed` 顺序：这些数字只用于观测，彼此之间不需要排序保证。
#[derive(Default)]
struct Counters {
    /// 成功入队条数。
    accepted: AtomicU64,
    /// 成功写库条数。
    written: AtomicU64,
    /// 写库失败条数。
    failed: AtomicU64,
    /// 因队列满被丢弃条数。
    dropped: AtomicU64,
}

/// 写入线程接收的命令。
enum Command {
    /// 一条待写入的记录。
    Record(PendingLog),
    /// 一次刷盘请求：写入线程处理到它时通过 ack 通道通知调用方。
    Flush(Sender<()>),
}

/// 记录器的共享内部状态。
///
/// 所有字段都放在 `Arc<Inner>` 里，因此 [`Recorder`] 的克隆只是增加引用计数。
/// 锁的持有时间都很短（只用于取走 `Option` 或读取错误文本），不会在持锁期间
/// 做 IO，因此不存在锁顺序问题。
struct Inner {
    /// 命令发送端；`None` 表示已关闭（关闭时会 `take()` 掉）。
    sender: Mutex<Option<SyncSender<Command>>>,
    /// 底层存储，查询与写入共用。
    store: Arc<Store>,
    /// 后台写入线程的句柄；`None` 表示已经 join 过或尚未启动。
    writer: Mutex<Option<JoinHandle<()>>>,
    /// 串行化 `close()`，保证重复调用不会重复 join。
    join_lock: Mutex<()>,
    /// 运行统计计数器。
    counters: Arc<Counters>,
    /// 最近一次写库失败的原因，供 [`Recorder::last_error`] 读取。
    last_error: Arc<Mutex<Option<String>>>,
    /// 队列容量，用于构造 [`Error::QueueFull`]。
    capacity: usize,
    /// 是否已关闭；置位后所有写入路径都返回 [`Error::Closed`]。
    closed: AtomicBool,
}

impl Drop for Inner {
    /// 即使调用方忘了 `close()`，也要把队列里的记录刷完。
    ///
    /// 做法与 `close()` 相同：先丢弃发送端（让写入线程的 `recv` 返回错误从而
    /// 退出循环），再 join 线程。这里忽略 join 的错误，因为析构函数无法上报。
    fn drop(&mut self) {
        // 即使调用方忘了 close，也要把队列里的记录刷完。
        if let Ok(mut guard) = self.sender.lock() {
            guard.take();
        }
        if let Ok(mut guard) = self.writer.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 记录器：对外句柄
// ---------------------------------------------------------------------------

/// 用户操作记录器。克隆是廉价的，多个线程 / 模块共享同一个队列。
///
/// 所有克隆指向同一份内部状态（同一个队列、同一个写入线程、同一组计数器），
/// 因此可以放心地把它放进 `Arc` 之外的结构里逐层传递。
#[derive(Clone)]
pub struct Recorder {
    /// 共享内部状态。
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Recorder {
    /// 只打印当前统计，避免在日志里泄漏内部锁与连接。
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Recorder")
            .field("stats", &self.stats())
            .finish()
    }
}

impl Recorder {
    /// 用默认参数打开（不存在则创建）数据库。
    ///
    /// 等价于 `open_with(path, Options::default())`。
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with(path, Options::default())
    }

    /// 指定参数打开数据库。
    ///
    /// 会创建缺失的父目录、按需建表 / 迁移，并启动后台写入线程。
    /// 参数非法（容量或批大小为 0）时返回 [`Error::Invalid`]。
    pub fn open_with(path: impl AsRef<Path>, options: Options) -> Result<Self> {
        let store = Arc::new(Store::open(path.as_ref())?);
        Self::start(store, options)
    }

    /// 使用内存数据库（测试、演示；进程退出即丢失）。
    ///
    /// 不会创建任何文件，适合单元测试与示例。
    pub fn open_in_memory() -> Result<Self> {
        let store = Arc::new(Store::open_in_memory()?);
        Self::start(store, Options::default())
    }

    /// 校验参数、创建命令通道并拉起后台写入线程。
    ///
    /// 这是所有打开方式的公共尾部逻辑；线程名固定为 `ewor-writer`，
    /// 便于在调试器或线程转储里识别。
    fn start(store: Arc<Store>, options: Options) -> Result<Self> {
        if options.queue_capacity == 0 {
            return Err(Error::Invalid("queue_capacity 必须大于 0".to_owned()));
        }
        if options.batch_size == 0 {
            return Err(Error::Invalid("batch_size 必须大于 0".to_owned()));
        }

        // 有界同步通道：容量即队列容量，满了就 try_send 失败，绝不阻塞调用方。
        let (sender, receiver) = mpsc::sync_channel(options.queue_capacity);
        let counters = Arc::new(Counters::default());
        let last_error = Arc::new(Mutex::new(None));

        let writer_store = Arc::clone(&store);
        let writer_counters = Arc::clone(&counters);
        let writer_error = Arc::clone(&last_error);
        let batch_size = options.batch_size;
        let writer = thread::Builder::new()
            .name("ewor-writer".to_owned())
            .spawn(move || {
                writer_loop(
                    receiver,
                    writer_store,
                    batch_size,
                    writer_counters,
                    writer_error,
                )
            })
            .map_err(|error| Error::Invalid(format!("无法启动写入线程: {error}")))?;

        Ok(Self {
            inner: Arc::new(Inner {
                sender: Mutex::new(Some(sender)),
                store,
                writer: Mutex::new(Some(writer)),
                join_lock: Mutex::new(()),
                counters,
                last_error,
                capacity: options.queue_capacity,
                closed: AtomicBool::new(false),
            }),
        })
    }

    /// 记录一条用户操作：只入队，立即返回。
    ///
    /// 记录时间由本方法打点，写入时保证严格递增（微秒精度），因此时间戳可作主键。
    /// 队列满时返回 [`Error::QueueFull`]（本条被丢弃，见 [`Recorder::stats`]）。
    /// **系统自身执行的动作不要调用它。**
    ///
    /// 入队前会先做内容规范化，因此非法内容不会占用队列位置。
    pub fn log(&self, log: OperationLog) -> Result<()> {
        let pending = PendingLog {
            occurred_at: OffsetDateTime::now_utc(),
            log: log.normalize()?,
        };
        let sender = self.sender()?;
        match sender.try_send(Command::Record(pending)) {
            Ok(()) => {
                self.inner.counters.accepted.fetch_add(1, Ordering::Relaxed);
                Ok(())
            }
            Err(TrySendError::Full(_)) => {
                self.inner.counters.dropped.fetch_add(1, Ordering::Relaxed);
                Err(Error::QueueFull {
                    capacity: self.inner.capacity,
                })
            }
            Err(TrySendError::Disconnected(_)) => Err(Error::Closed),
        }
    }

    /// 常见场景的简写：只给操作人和动作。
    ///
    /// 需要对象、结果、详情时直接构造 [`OperationLog`] 并调用 [`Recorder::log`]。
    pub fn log_user(&self, user_id: impl Into<String>, action: impl Into<String>) -> Result<()> {
        self.log(OperationLog::new(user_id, action))
    }

    /// 等待此前所有入队记录写库。
    ///
    /// 会阻塞调用线程；只在关键节点或退出前使用。
    ///
    /// 实现方式：把一条 `Flush` 命令排进同一队列，写入线程处理到它时先提交
    /// 之前累积的记录，再通过 ack 通道回通知，因此「返回即代表已落库」。
    pub fn flush(&self) -> Result<()> {
        let sender = self.sender()?;
        let (ack, receiver) = mpsc::channel();
        sender
            .send(Command::Flush(ack))
            .map_err(|_| Error::Closed)?;
        receiver.recv().map_err(|_| Error::Closed)
    }

    /// 关闭记录器：排空队列、刷盘、停止写入线程。可重复调用。
    ///
    /// 关闭后写入类操作返回 [`Error::Closed`]，查询仍可继续使用。
    /// 内部用 `join_lock` 串行化，因此多线程同时调用也是安全的。
    pub fn close(&self) -> Result<()> {
        let _guard = self
            .inner
            .join_lock
            .lock()
            .map_err(|_| Error::Invalid("记录器内部锁已损坏".to_owned()))?;
        // 幂等：已经关闭过就直接返回。
        if self.inner.closed.load(Ordering::SeqCst) {
            return Ok(());
        }
        self.inner.closed.store(true, Ordering::SeqCst);
        // 丢弃发送端会让写入线程在排空队列后退出循环。
        if let Ok(mut guard) = self.inner.sender.lock() {
            guard.take();
        }
        if let Ok(mut guard) = self.inner.writer.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
        Ok(())
    }

    /// 条件查询，最新在前。
    ///
    /// 直接读库，不经过写入队列；因此刚 `log()` 但尚未 `flush()` 的记录
    /// 可能查不到。返回值按 `occurred_at` 倒序。
    pub fn query(&self, query: &Query) -> Result<Vec<LogEntry>> {
        self.inner.store.query(query)
    }

    /// 条件计数。
    ///
    /// 忽略 `limit` 与 `before_us`，统计满足其余条件的全部记录数，
    /// 适合做分页总数。
    pub fn count(&self, query: &Query) -> Result<u64> {
        self.inner.store.count(query)
    }

    /// 删除发生时间早于 `cutoff` 的记录，返回删除条数。
    ///
    /// 建议启动时调用一次，例如 `prune_before(now - 90 天)`。
    pub fn prune_before(&self, cutoff: OffsetDateTime) -> Result<u64> {
        self.inner.store.prune_before(cutoff)
    }

    /// 把 WAL 内容并回主库并截断 WAL。
    ///
    /// 适合在批量导入结束或进程退出前调用，可避免 WAL 文件无限增长。
    pub fn checkpoint(&self) -> Result<()> {
        self.inner.store.checkpoint()
    }

    /// 运行统计。
    ///
    /// 读取的是各计数器的当前快照，四个数字之间可能存在瞬时不一致
    /// （例如写入线程正在累加），用于观测已足够。
    pub fn stats(&self) -> Stats {
        let counters = &self.inner.counters;
        Stats {
            accepted: counters.accepted.load(Ordering::Relaxed),
            written: counters.written.load(Ordering::Relaxed),
            failed: counters.failed.load(Ordering::Relaxed),
            dropped: counters.dropped.load(Ordering::Relaxed),
        }
    }

    /// 最近一次写库失败的原因（成功写入不会清除它）。
    ///
    /// 返回 `None` 表示自打开以来从未失败；一旦失败过，该文本会一直保留，
    /// 便于事后诊断。
    pub fn last_error(&self) -> Option<String> {
        self.inner
            .last_error
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
    }

    /// 取出命令发送端；已关闭时返回 [`Error::Closed`]。
    ///
    /// 每次调用都克隆一个发送端而不是长期持有，这样 `close()` 丢弃原句柄后，
    /// 后续调用会立刻看到 `None` 并失败。
    fn sender(&self) -> Result<SyncSender<Command>> {
        if self.inner.closed.load(Ordering::SeqCst) {
            return Err(Error::Closed);
        }
        self.inner
            .sender
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
            .ok_or(Error::Closed)
    }
}

// ---------------------------------------------------------------------------
// 后台写入线程
// ---------------------------------------------------------------------------

/// 后台写入线程的主循环：收命令、合批、提交、回应 flush。
///
/// 循环不变量：`records` 与 `flushes` 在每轮末尾都会被清空或处理完，
/// 因此不会跨轮累积内存。退出条件是通道断开（发送端全部丢弃且已排空）。
fn writer_loop(
    receiver: Receiver<Command>,
    store: Arc<Store>,
    batch_size: usize,
    counters: Arc<Counters>,
    last_error: Arc<Mutex<Option<String>>>,
) {
    let mut records: Vec<PendingLog> = Vec::with_capacity(batch_size);
    let mut flushes: Vec<Sender<()>> = Vec::new();

    loop {
        match receiver.recv() {
            Ok(command) => push(command, &mut records, &mut flushes),
            // 发送端已全部丢弃，且队列已排空。
            Err(_) => break,
        }
        // 有积压才合批；排空立即提交。
        while records.len() < batch_size {
            match receiver.try_recv() {
                Ok(command) => push(command, &mut records, &mut flushes),
                Err(_) => break,
            }
        }

        if !records.is_empty() {
            let count = u64::try_from(records.len()).unwrap_or(u64::MAX);
            match persist(&store, &records) {
                Ok(()) => {
                    counters.written.fetch_add(count, Ordering::Relaxed);
                }
                Err(error) => {
                    // 失败整批计入 failed：不做部分重试，避免重复写入。
                    counters.failed.fetch_add(count, Ordering::Relaxed);
                    if let Ok(mut guard) = last_error.lock() {
                        *guard = Some(error.to_string());
                    }
                }
            }
            records.clear();
        }
        // 提交完成后才回应 flush，保证「flush 返回 == 之前记录已落库」。
        for ack in flushes.drain(..) {
            let _ = ack.send(());
        }
    }
}

/// 把一条命令分派到对应的暂存集合。
///
/// `Record` 进待写列表，`Flush` 进待回应列表；两者顺序不敏感，
/// 因为 flush 一定在本轮提交之后才被回应。
fn push(command: Command, records: &mut Vec<PendingLog>, flushes: &mut Vec<Sender<()>>) {
    match command {
        Command::Record(pending) => records.push(pending),
        Command::Flush(ack) => flushes.push(ack),
    }
}

/// 提交一批记录，瞬时错误重试一次。
///
/// 只在第一次失败时重试一次：数据库 `BUSY` 往往是短暂的（清理任务占着写锁），
/// 但持续失败时反复重试只会拖慢队列，交给上层计数更合适。
fn persist(store: &Store, records: &[PendingLog]) -> Result<()> {
    match store.insert_batch(records) {
        Ok(()) => Ok(()),
        // 瞬时 BUSY（例如清理任务占着写锁）重试一次。
        Err(_) => store.insert_batch(records),
    }
}
