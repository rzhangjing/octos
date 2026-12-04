//! SQLite 存储：建表、批量写入、条件查询、清理。
//!
//! 单表单连接：写入与查询共用同一个 [`Store`]，由一把互斥锁串行化。
//! 这不是通用的高并发设计，但对「用户操作记录」这种写少读更少、
//! 且写入已经由后台线程合批的场景足够，也避免了连接池带来的复杂度。
//!
//! 时间戳是主键：精度为微秒，由 [`Store::insert_batch`] 保证严格递增，
//! 因此排序、翻页、按时间清理都直接走主键，无需自增 id。
//!
//! # 职责边界
//!
//! 本模块只管 SQL 与数据映射，**不做**队列、线程、重试与统计：
//! 那些都在 `recorder` 里。它也不校验业务字段——校验发生在
//! [`crate::log::OperationLog::normalize`]，到这里的数据已经是规范化的。
//!
//! # 错误处理
//!
//! 所有 SQL 错误都原样转成 [`Error::Db`]；锁中毒转成 [`Error::Invalid`]。
//! 时间戳转换失败不报错，而是退化为 0 / Unix 纪元——单行坏数据不应让整次
//! 查询失败。

use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard};

use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, params, params_from_iter};
use time::OffsetDateTime;

use crate::error::{Error, Result};
use crate::log::{LogEntry, PendingLog};
use crate::query::Query;

// ---------------------------------------------------------------------------
// 表结构与 SQL
//
// 只有一张表：操作记录。主键是发生时间（微秒），另建两个复合索引覆盖
// 「按操作人翻页」与「按动作翻页」。字段刻意保持少，便于长期演进。
// ---------------------------------------------------------------------------

/// 当前表结构版本。
///
/// 写入 SQLite 的 `PRAGMA user_version`；读到更高版本说明程序比数据库旧，
/// 此时拒绝打开（见 `migrate`），避免旧代码写坏新表。
///
/// 版本历史：0 = 新库（直接建表）；1 = 自增 id + 毫秒时间列；2 = 微秒时间戳主键。
const SCHEMA_VERSION: i64 = 2;

/// 记录表：发生时间即主键。
///
/// 时间戳精确到微秒，由写入线程保证严格递增（见 [`Store::insert_batch`]），
/// 所以它天然唯一；省掉自增 id 后，排序、翻页、按时间清理都直接走主键。
///
/// 两个索引分别服务「按操作人翻页」与「按动作翻页」两种最常见的查询；
/// 关键字检索走 `LIKE` 全表扫描，数据量不大时可以接受。
const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS operation_log (
    occurred_at INTEGER PRIMARY KEY,
    user_id     TEXT    NOT NULL,
    user_name   TEXT,
    action      TEXT    NOT NULL,
    target      TEXT,
    result      TEXT,
    detail      TEXT
);
CREATE INDEX IF NOT EXISTS idx_operation_log_user   ON operation_log (user_id, occurred_at DESC);
CREATE INDEX IF NOT EXISTS idx_operation_log_action ON operation_log (action, occurred_at DESC);
"#;

/// 插入一条记录的 SQL（七个占位符，与表字段顺序一致）。
///
/// 使用编号占位符 `?1..?7` 而不是 `?`，这样绑定顺序与列表顺序显式对应，
/// 迁移代码复用它时也不依赖调用次序。`prepare_cached` 会缓存这条语句。
const INSERT_SQL: &str = "INSERT INTO operation_log \
     (occurred_at, user_id, user_name, action, target, result, detail) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";

// ---------------------------------------------------------------------------
// 连接与读写
// ---------------------------------------------------------------------------

/// 数据库连接（单写者，读写共用一把锁）。
///
/// 只有 crate 内部可见：对外暴露的是 [`crate::Recorder`]。
pub(crate) struct Store {
    /// 唯一的连接；所有访问都必须先取得这把锁。
    connection: Mutex<Connection>,
    /// 已写入的最大时间戳（微秒），保证新记录严格递增。
    ///
    /// 用原子量缓存是为了避免每条记录都做一次 `MAX(occurred_at)` 查询。
    last_timestamp: AtomicI64,
}

impl Store {
    /// 打开（不存在则创建）数据库。
    ///
    /// 会创建缺失的父目录、按需建表并执行迁移，同时把当前最大时间戳读入
    /// 内存缓存。路径为空串时不会尝试创建目录。
    pub(crate) fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut connection = Connection::open(path)?;
        configure(&mut connection, true)?;
        migrate(&mut connection)?;
        let last_timestamp = last_timestamp(&connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
            last_timestamp: AtomicI64::new(last_timestamp),
        })
    }

    /// 内存数据库（测试或临时演示；进程退出即丢失）。
    ///
    /// 与磁盘版共用同一套建表与迁移逻辑，只是 journal 模式不同。
    pub(crate) fn open_in_memory() -> Result<Self> {
        let mut connection = Connection::open_in_memory()?;
        configure(&mut connection, false)?;
        migrate(&mut connection)?;
        let last_timestamp = last_timestamp(&connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
            last_timestamp: AtomicI64::new(last_timestamp),
        })
    }

    /// 一个事务写入一批记录。
    ///
    /// 时间戳按 `max(记录时间, 上一条 + 1µs)` 生成：正常用户操作间隔远大于 1µs，
    /// 所以它等于真实发生时间；即使系统时钟粒度粗或发生回拨，也不会产生重复主键。
    ///
    /// 空批次直接返回成功（不开启事务）。整批要么全部提交、要么全部回滚：
    /// 失败时不会留下部分写入，调用方可以整批重试。
    ///
    /// 实现要点：先取锁再开事务，整个批量共用一个预编译语句；
    /// 每写成功一条就推进缓存，因此同批内的时间戳也是严格递增的。
    pub(crate) fn insert_batch(&self, entries: &[PendingLog]) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let mut connection = self.lock()?;
        let transaction = connection.transaction()?;
        {
            let mut statement = transaction.prepare_cached(INSERT_SQL)?;
            for entry in entries {
                let mut occurred_at = to_micros(entry.occurred_at);
                let previous = self.last_timestamp.load(Ordering::Relaxed);
                // 时钟回拨或同微秒多条时，顺延 1µs 以维持主键唯一。
                if occurred_at <= previous {
                    occurred_at = previous.saturating_add(1);
                }
                statement.execute(params![
                    occurred_at,
                    entry.log.user_id,
                    entry.log.user_name,
                    entry.log.action,
                    entry.log.target,
                    entry.log.result,
                    entry.log.detail,
                ])?;
                self.last_timestamp.store(occurred_at, Ordering::Relaxed);
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// 条件查询，按发生时间倒序（最新在前）。
    ///
    /// `limit` 会被夹取到 `1..=1000`；`before_us` 作为游标追加
    /// `occurred_at < ?` 条件。所有条件都以占位符绑定，不存在注入风险。
    ///
    /// 返回的行按 `occurred_at` 严格倒序，因此调用方可以直接拿最后一条的
    /// 时间作为下一页游标。
    pub(crate) fn query(&self, query: &Query) -> Result<Vec<LogEntry>> {
        let connection = self.lock()?;
        // 先夹取再绑定：既保护数据库，也让调用方的越界输入有确定行为。
        let limit = query.limit.clamp(1, 1000);
        let (filter, mut binds) = filter_clause(query);
        let mut sql = format!(
            "SELECT occurred_at, user_id, user_name, action, target, result, detail \
             FROM operation_log WHERE 1 = 1{filter}"
        );
        if let Some(before_us) = query.before_us {
            // 游标条件用严格小于，避免把上一页最后一条重复取出。
            sql.push_str(" AND occurred_at < ?");
            binds.push(SqlValue::Integer(before_us));
        }
        sql.push_str(" ORDER BY occurred_at DESC LIMIT ?");
        binds.push(SqlValue::Integer(i64::try_from(limit).unwrap_or(i64::MAX)));

        let mut statement = connection.prepare(&sql)?;
        let mut rows = statement.query(params_from_iter(binds.iter()))?;
        let mut entries = Vec::new();
        while let Some(row) = rows.next()? {
            let occurred_at: i64 = row.get(0)?;
            entries.push(LogEntry {
                occurred_at: from_micros(occurred_at),
                user_id: row.get(1)?,
                user_name: row.get(2)?,
                action: row.get(3)?,
                target: row.get(4)?,
                result: row.get(5)?,
                detail: row.get(6)?,
            });
        }
        Ok(entries)
    }

    /// 条件计数（忽略分页参数）。
    ///
    /// `limit` 与 `before_us` 不参与计数，因此得到的是满足过滤条件的总数。
    /// 计数与查询共用同一套过滤条件拼装逻辑，二者不会漂移。
    pub(crate) fn count(&self, query: &Query) -> Result<u64> {
        let connection = self.lock()?;
        let (filter, binds) = filter_clause(query);
        let sql = format!("SELECT COUNT(*) FROM operation_log WHERE 1 = 1{filter}");
        let total: i64 =
            connection.query_row(&sql, params_from_iter(binds.iter()), |row| row.get(0))?;
        Ok(u64::try_from(total).unwrap_or_default())
    }

    /// 删除发生时间早于 `cutoff` 的记录，返回删除条数。
    ///
    /// 只做一次 `DELETE`，不重置时间戳缓存：缓存里保留的更大值不会影响后续写入，
    /// 只会让新记录继续单调递增。
    pub(crate) fn prune_before(&self, cutoff: OffsetDateTime) -> Result<u64> {
        let connection = self.lock()?;
        let deleted = connection.execute(
            "DELETE FROM operation_log WHERE occurred_at < ?1",
            [to_micros(cutoff)],
        )?;
        Ok(u64::try_from(deleted).unwrap_or_default())
    }

    /// 把 WAL 内容并回主库并截断 WAL。
    ///
    /// 使用 `TRUNCATE` 模式，确保 WAL 文件在调用后变为空文件而不是仅被标记。
    pub(crate) fn checkpoint(&self) -> Result<()> {
        let connection = self.lock()?;
        connection.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }

    /// 获取连接锁。
    ///
    /// 锁中毒（某线程持锁 panic）时返回 [`Error::Invalid`]，
    /// 而不是把 panic 传染给后续调用方。
    fn lock(&self) -> Result<MutexGuard<'_, Connection>> {
        self.connection
            .lock()
            .map_err(|_| Error::Invalid("数据库连接已损坏".to_owned()))
    }
}

// ---------------------------------------------------------------------------
// 初始化与迁移
// ---------------------------------------------------------------------------

/// 打开连接后的 PRAGMA 配置。
///
/// `on_disk` 为真时使用 WAL（读写并发更好），内存库只能用 `MEMORY`。
/// `synchronous = NORMAL` 在 WAL 下已足够安全，且比 `FULL` 快得多；
/// 临时表放内存、页缓存约 8 MiB（负值表示 KiB 单位）。
///
/// `busy_timeout` 设为 5 秒：让并发的写者在遇到短时锁冲突时自动等待重试，
/// 而不是立刻返回 `SQLITE_BUSY`。
fn configure(connection: &mut Connection, on_disk: bool) -> Result<()> {
    connection.busy_timeout(std::time::Duration::from_secs(5))?;
    let journal_mode = if on_disk { "WAL" } else { "MEMORY" };
    connection.execute_batch(&format!(
        "PRAGMA journal_mode = {journal_mode};
         PRAGMA synchronous = NORMAL;
         PRAGMA temp_store = MEMORY;
         PRAGMA cache_size = -8192;"
    ))?;
    Ok(())
}

/// 读取并执行表结构迁移。
///
/// 版本 0（新库）直接建表；版本 1 需要从「自增 id + 毫秒时间列」重建为
/// 「微秒时间戳主键」。版本高于本程序支持值时报错，避免旧程序写坏新库。
///
/// 已知版本（即版本 2）不做任何事：`migrate` 是幂等的，可以安全地在每次
/// 打开数据库时调用。
fn migrate(connection: &mut Connection) -> Result<()> {
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > SCHEMA_VERSION {
        return Err(Error::Invalid(format!(
            "数据库表结构版本 {version} 高于当前程序支持的 {SCHEMA_VERSION}，请升级程序"
        )));
    }
    if version == 0 {
        connection.execute_batch(SCHEMA)?;
        connection.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        return Ok(());
    }
    if version == 1 {
        // 旧版是「自增 id + occurred_at 普通列（毫秒）」，重建为时间戳主键（微秒）。
        migrate_from_v1(connection)?;
    }
    Ok(())
}

/// 把 v1 表结构迁移到 v2（时间戳主键 + 微秒精度）。
///
/// 步骤：删除旧索引 -> 旧表改名 -> 建新表 -> 逐行搬运并顺延重复时间戳 ->
/// 删旧表 -> 版本号置 2。整个过程在一个事务里完成，中途失败会整体回滚。
///
/// 搬运按 `occurred_at, id` 排序，保证同一毫秒内的多条记录保持原先的插入
/// 顺序；这里的 `id` 只存在于旧表结构，新表没有自增列。
fn migrate_from_v1(connection: &mut Connection) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "DROP INDEX IF EXISTS idx_operation_log_user;
         DROP INDEX IF EXISTS idx_operation_log_action;
         DROP INDEX IF EXISTS idx_operation_log_time;
         ALTER TABLE operation_log RENAME TO operation_log_v1;",
    )?;
    transaction.execute_batch(SCHEMA)?;
    {
        let mut select = transaction.prepare(
            "SELECT occurred_at, user_id, user_name, action, target, result, detail \
             FROM operation_log_v1 ORDER BY occurred_at, id",
        )?;
        let mut insert = transaction.prepare_cached(INSERT_SQL)?;
        let mut rows = select.query([])?;
        let mut last: i64 = i64::MIN;
        while let Some(row) = rows.next()? {
            let original: i64 = row.get(0)?;
            // 旧表是毫秒且允许同一毫秒多条：转微秒，并顺延保证唯一。
            let occurred_at = original.saturating_mul(1_000).max(last.saturating_add(1));
            insert.execute(params![
                occurred_at,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
            ])?;
            last = occurred_at;
        }
    }
    transaction.execute_batch("DROP TABLE operation_log_v1; PRAGMA user_version = 2;")?;
    transaction.commit()?;
    Ok(())
}

/// 读取表中现有的最大时间戳（空表返回 0）。
///
/// 打开数据库时调用一次，把结果放进 [`Store::last_timestamp`] 缓存。
/// 注意这是「已有数据」的最大值，不是当前时间；新记录仍以真实时间为起点，
/// 只有当真实时间不大于它时才顺延。
fn last_timestamp(connection: &Connection) -> Result<i64> {
    let last: i64 = connection.query_row(
        "SELECT COALESCE(MAX(occurred_at), 0) FROM operation_log",
        [],
        |row| row.get(0),
    )?;
    Ok(last)
}

// ---------------------------------------------------------------------------
// 查询条件拼装与时间戳转换
// ---------------------------------------------------------------------------

/// 把 [`Query`] 翻译成 SQL 片段与绑定值列表。
///
/// 返回的 SQL 以 ` AND ...` 开头，可直接拼在 `WHERE 1 = 1` 之后；
/// 绑定值顺序与 SQL 中占位符出现顺序严格一致。
///
/// 关键字检索会同时匹配动作、对象、详情、操作人四个字段，
/// 因此同一个模式串会被绑定四次。
fn filter_clause(query: &Query) -> (String, Vec<SqlValue>) {
    let mut sql = String::new();
    let mut binds = Vec::new();
    if let Some(user_id) = &query.user_id {
        sql.push_str(" AND user_id = ?");
        binds.push(SqlValue::Text(user_id.clone()));
    }
    if let Some(action) = &query.action {
        sql.push_str(" AND action = ?");
        binds.push(SqlValue::Text(action.clone()));
    }
    if let Some(from) = query.from {
        sql.push_str(" AND occurred_at >= ?");
        binds.push(SqlValue::Integer(to_micros(from)));
    }
    if let Some(to) = query.to {
        sql.push_str(" AND occurred_at <= ?");
        binds.push(SqlValue::Integer(to_micros(to)));
    }
    if let Some(keyword) = &query.keyword {
        let pattern = format!("%{}%", escape_like(keyword));
        sql.push_str(
            " AND (action LIKE ? ESCAPE '\\' OR COALESCE(target, '') LIKE ? ESCAPE '\\' \
             OR COALESCE(detail, '') LIKE ? ESCAPE '\\' OR user_id LIKE ? ESCAPE '\\')",
        );
        // 四个字段共用同一个模式串，所以绑定四次。
        for _ in 0..4 {
            binds.push(SqlValue::Text(pattern.clone()));
        }
    }
    (sql, binds)
}

/// 转义 SQL `LIKE` 中的通配符，使关键字按字面匹配。
///
/// 反斜杠必须最先替换，否则后续插入的转义字符会被二次转义。
/// 配合 SQL 中的 `ESCAPE '\'` 使用，因此只处理 `\`、`%`、`_` 三个字符。
fn escape_like(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// 把带时区的时间点转成微秒级 Unix 时间戳（数据库存储格式）。
///
/// 溢出时退化为 0（`unwrap_or_default`），避免因极端时间值 panic。
/// 用 i128 做中间计算（`unix_timestamp_nanos` 的返回值），再收窄到 i64。
fn to_micros(at: OffsetDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos() / 1_000).unwrap_or_default()
}

/// 把微秒级 Unix 时间戳还原成 UTC 时间点。
///
/// 非法值退化为 [`OffsetDateTime::UNIX_EPOCH`]，因此读库不会因为一行坏数据
/// 而整体失败。
fn from_micros(micros: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(micros) * 1_000)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}
