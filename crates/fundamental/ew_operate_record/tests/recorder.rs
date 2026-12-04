//! 中间件行为：写入、查询、翻页、校验、丢弃、关闭、清理。
//!
//! 所有用例都用临时目录里的真实 SQLite 文件（或内存库），
//! 因此覆盖的是完整的「入队 -> 后台线程 -> 落库 -> 查询」链路，
//! 而不是对存储层打桩。
//!
//! 大多数用例以 `recorder.close()` 结尾：它会排空队列并 join 写入线程，
//! 避免临时目录在后台线程仍持锁时被删除（Windows 上会失败）。
//!
//! # 用例分组
//!
//! * 读路径：全量/按人/按动作/关键字查询、时间范围过滤、游标翻页；
//! * 写路径：入队即返回、`close` 兜底刷盘、队列满丢弃、并发写入不丢失；
//! * 约束：非法内容在入队前被拒、超长详情被截断、关闭后写入被拒；
//! * 运维：`prune_before` 清理与 v1 -> v2 表结构迁移。
//!
//! # 为什么不用 mock
//!
//! 这套中间件的正确性主要来自「线程 + 队列 + 事务」三者的配合，
//! 用 mock 替换存储层恰好会绕开最需要验证的部分。临时库的创建成本很低
//! （毫秒级），因此每个用例都开真实数据库。
//!
//! # 稳定性约定
//!
//! * 需要「等待后台线程」的地方一律用 `flush()`，不靠 `sleep`；
//! * 唯一使用 `sleep` 的地方是并发用例里让写线程先跑起来的时机控制，
//!   且该用例的断言不依赖 sleep 的精确时长；
//! * 文件名固定为 `ops.db`，但每个用例各自持有独立的 `TempDir`，
//!   因此并行执行时不会互相干扰。

use std::path::PathBuf;
use std::time::Duration;

use ew_operate_record::{Error, OperationLog, Options, Query, Recorder};
use time::OffsetDateTime;

/// 在临时目录里生成一个数据库路径，并返回目录句柄以延长其生命周期。
///
/// 返回的 `TempDir` 必须被调用方持有到用例结束：一旦它被丢弃，
/// 目录会被递归删除，后续打开就会失败。
///
/// 用例里通常写成 `let (_dir, path) = temp_path("ops.db");`——下划线前缀
/// 只是为了避免「未使用变量」告警，句柄本身仍然活到作用域结束。
fn temp_path(name: &str) -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("tempdir");
    let path = directory.path().join(name);
    (directory, path)
}

/// 按操作人、动作、关键字查询，并验证最新的记录排在最前。
///
/// 这是「一次写入、多种读法」的汇总用例：同一批三条数据分别用
/// 无过滤、按人、按动作、关键字、计数五种方式读取，交叉验证过滤条件
/// 与排序都正确。
///
/// 数据里刻意让两条记录的动作相同（「删除订单」）而操作人不同，
/// 这样「按动作」应该返回 2 条、「按人」应该返回 2 条，能区分两个维度。
#[test]
fn records_and_queries_by_user_and_action() {
    let (_dir, path) = temp_path("ops.db");
    let recorder = Recorder::open(&path).expect("open");

    // 三条记录分别覆盖：带全部字段、只带结果、以及另一个操作人。
    // 顺序有讲究——最后写入的那条应当排在最前（倒序查询）。
    recorder
        .log(
            OperationLog::new("u-1", "删除订单")
                .with_user_name("李雷")
                .target("order:1")
                .result("成功")
                .detail("订单已退款"),
        )
        .expect("log");
    recorder
        .log(OperationLog::new("u-1", "登录").result("成功"))
        .expect("log");
    recorder
        .log(OperationLog::new("u-2", "删除订单").result("失败"))
        .expect("log");
    // 入队是异步的，查询前必须 flush，否则可能读到空结果。
    recorder.flush().expect("flush");

    // 无条件查询：三条全在，且最新一条排在最前。
    // 若时间戳单调性失效（例如同一微秒），这里的顺序就会不稳定，
    // 因此这条断言同时守护了写入侧的排序保证。
    let all = recorder.query(&Query::new()).expect("query");
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].action, "删除订单", "最新在前");

    // 按操作人过滤：u-1 有两条，较早的一条应带显示名。
    // 下标 1 是较早那条（登录取代了显示名），用来验证 user_name 的存取。
    let by_user = recorder.query(&Query::new().user("u-1")).expect("query");
    assert_eq!(by_user.len(), 2);
    assert_eq!(by_user[1].user_name.as_deref(), Some("李雷"));

    // 按动作过滤：两个操作人各一条。
    // 与「按人过滤」的 2 条形成对照：同为 2 条，但来自不同维度。
    let by_action = recorder
        .query(&Query::new().action("删除订单"))
        .expect("query");
    assert_eq!(by_action.len(), 2);

    // 关键字命中详情（「订单已退款」里的「退款」），并能带回对象字段。
    // 关键字会同时匹配动作、对象、详情、操作人四个字段，这里命中的是详情。
    let keyword = recorder
        .query(&Query::new().keyword("退款"))
        .expect("query");
    assert_eq!(keyword.len(), 1);
    assert_eq!(keyword[0].target.as_deref(), Some("order:1"));

    // 计数忽略 limit，得到满足条件的总数。
    assert_eq!(recorder.count(&Query::new().user("u-2")).expect("count"), 1);

    recorder.close().expect("close");
}

/// 用时间戳游标从新到旧翻页，保证不重复、不遗漏。
///
/// 翻页语义是「严格小于上一页最后一条的时间」，而不是 SQL `OFFSET`：
/// 这样即使翻页期间有新记录写入，也不会造成重复或跳过。
///
/// 用例生成 10 条记录，按每页 4 条走三页（4 + 4 + 2），最后把三页的
/// 时间戳合并去重，必须恰好 10 个——这是「不重不漏」的直接判据。
#[test]
fn pagination_walks_backwards_with_timestamp_cursor() {
    let (_dir, path) = temp_path("ops.db");
    let recorder = Recorder::open(&path).expect("open");
    for index in 0..10 {
        recorder
            .log_user("u-1", format!("动作{index}"))
            .expect("log");
    }
    recorder.flush().expect("flush");

    // 第一页：4 条，且严格按时间倒序。
    // 首条与末条的时间比较，用来确认排序方向（不是按写入顺序或主键升序）。
    let first = recorder.query(&Query::new().limit(4)).expect("page 1");
    assert_eq!(first.len(), 4);
    assert!(first[0].occurred_at > first[3].occurred_at);

    // 第二页：以第一页最后一条的时间为游标，结果整体更早。
    // 两个判断分别验证「跨页边界」与「页内顺序」。
    let second = recorder
        .query(&Query::new().limit(4).before(first[3].occurred_at))
        .expect("page 2");
    assert_eq!(second.len(), 4);
    assert!(second[0].occurred_at < first[3].occurred_at);
    assert!(second[0].occurred_at > second[3].occurred_at);

    // 第三页只剩 2 条。
    let third = recorder
        .query(&Query::new().limit(4).before(second[3].occurred_at))
        .expect("page 3");
    assert_eq!(third.len(), 2);

    // 三页合并后去重应恰好等于 10 条：既不重复也不遗漏。
    // 用 sort + dedup 而不是 HashSet，保持用例无额外依赖。
    let mut times: Vec<_> = first
        .iter()
        .chain(second.iter())
        .chain(third.iter())
        .map(|entry| entry.occurred_at)
        .collect();
    times.sort_unstable();
    times.dedup();
    assert_eq!(times.len(), 10, "分页不能重复或漏行");

    recorder.close().expect("close");
}

/// 时间范围过滤只保留区间内的记录。
///
/// 为了造「历史数据」而不等待 30 天，这里直接用第二个连接执行原始 SQL
/// 插入一条旧时间戳的记录；随后重新打开记录器（读取新的最大时间戳）。
///
/// 注意写入走的是记录器 API、历史数据走的是裸 SQL：后者绕过了时间戳
/// 单调性逻辑，正好用来验证「读路径能正确处理外部写入的旧数据」。
///
/// 断言同时检查条数与内容：只有「新操作」一条，且动作字段正确，
/// 避免出现「条数对了但取错了行」的假通过。
#[test]
fn time_range_filters_entries() {
    let (_dir, path) = temp_path("ops.db");
    {
        let recorder = Recorder::open(&path).expect("open");
        recorder
            .log(OperationLog::new("u-1", "新操作"))
            .expect("log");
        recorder.close().expect("close");
    }
    let now = OffsetDateTime::now_utc();
    // 直接写一条 30 天前的记录（记录时间由 log() 打点，测试里用 SQL 造历史数据）。
    // 数据库存的是微秒级 Unix 时间戳，所以要先把 `OffsetDateTime` 换算成 i64。
    let old = i64::try_from((now - time::Duration::days(30)).unix_timestamp_nanos() / 1_000)
        .expect("micros");
    let connection = rusqlite::Connection::open(&path).expect("db");
    connection
        .execute(
            "INSERT INTO operation_log (occurred_at, user_id, action) VALUES (?1, 'u-1', '旧操作')",
            [old],
        )
        .expect("insert old");
    // 先释放连接，避免与随后 `Recorder::open` 的写者争锁。
    drop(connection);

    // 只查最近一天：30 天前的旧记录必须被过滤掉。
    let recorder = Recorder::open(&path).expect("reopen");
    let recent = recorder
        .query(&Query::new().time_range(now - time::Duration::days(1), now))
        .expect("query");
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].action, "新操作");

    recorder.close().expect("close");
}

/// 非法内容（空操作人 / 空动作）必须在入队之前就被拒绝。
///
/// 关键点是「之前」：非法记录既不能占用队列位置，也不能计入 `accepted`，
/// 因此返回的错误是 [`Error::Invalid`] 而不是 `QueueFull` / `Closed`。
///
/// 两个断言分别针对「空字符串」与「纯空白」：后者会被 trim 成空串，
/// 同样必须被拒绝，不能因为非空字面量就放行。
#[test]
fn invalid_records_are_rejected_before_queueing() {
    let recorder = Recorder::open_in_memory().expect("open");
    // 空操作人。
    assert!(matches!(
        recorder.log(OperationLog::new("", "登录")),
        Err(Error::Invalid(_))
    ));
    // 纯空白的动作名。
    assert!(matches!(
        recorder.log(OperationLog::new("u-1", " ")),
        Err(Error::Invalid(_))
    ));
    // 用内存库，close 后不会有残留文件需要清理。
    recorder.close().expect("close");
}

/// 超长详情会被截断成 `<文本>…`，长度不超过 `MAX_DETAIL + 1`。
///
/// 详情是唯一「只截断、不拒绝」的字段：审计留痕宁可保留前 4096 个字符，
/// 也不该因为内容太长而丢掉整条记录。
#[test]
fn oversized_detail_is_truncated() {
    let recorder = Recorder::open_in_memory().expect("open");
    recorder
        .log(OperationLog::new("u-1", "导入").detail("x".repeat(10_000)))
        .expect("log");
    recorder.flush().expect("flush");

    let entries = recorder.query(&Query::new()).expect("query");
    let detail = entries[0].detail.as_deref().expect("detail");
    // 截断标记是单字符省略号，且总长度不超过 4096 + 1。
    // 用 `chars().count()` 而不是 `len()`：中文字符按字节算会偏大。
    assert!(detail.ends_with('…'));
    assert!(detail.chars().count() <= 4097);

    recorder.close().expect("close");
}

/// `close()` 会把队列里剩余记录刷完，并且重复调用是幂等的。
///
/// 500 条记录远小于容量，因此应该全部入队成功；`close` 之后计数应等于 500，
/// 第二次调用不应报错也不应重复处理。
///
/// 本用例故意**不调用** `flush`：它验证的正是「忘记 flush 也能靠 close 兜底」。
#[test]
fn close_flushes_queued_records_and_is_idempotent() {
    let (_dir, path) = temp_path("ops.db");
    let recorder =
        Recorder::open_with(&path, Options::default().queue_capacity(2048)).expect("open");
    for index in 0..500 {
        recorder
            .log_user("u-1", format!("动作{index}"))
            .expect("log");
    }
    // 第一个 close：排空队列、flush、join 写入线程。
    recorder.close().expect("close");
    // 第二次 close 走幂等分支，直接返回 Ok。
    recorder.close().expect("close again");
    // 全部 500 条都应已落库，即使从未显式 flush。
    // 同时检查 count（读库）与 written（计数器），两者互为印证。
    assert_eq!(recorder.count(&Query::new()).expect("count"), 500);
    assert_eq!(recorder.stats().written, 500);
}

/// 队列满时应返回 `QueueFull` 并计入 `dropped`，而不是阻塞或 panic。
///
/// 构造手法：容量设为 4、批大小为 1，并用另一个连接持有 `BEGIN IMMEDIATE`
/// 写锁，让写入线程卡在 INSERT 上；主线程继续写就会把队列撑满。
///
/// 释放写锁后还要验证「恢复」：`flush` 能成功，且此前入队的记录确实落库。
///
/// 这里同时是「不阻塞」的回归测试：整个循环是同步的、没有超时保护，
/// 如果 `log` 改成阻塞式写入，用例会直接卡死而不是变慢。
#[test]
fn queue_full_is_reported_and_counted() {
    let (_dir, path) = temp_path("ops.db");
    let recorder = Recorder::open_with(
        &path,
        Options {
            queue_capacity: 4,
            batch_size: 1,
        },
    )
    .expect("open");

    // 用另一个连接占住写锁，让写入线程阻塞在 INSERT 上。
    // busy_timeout 设短一些，避免阻塞连接自己等太久。
    let blocker = rusqlite::Connection::open(&path).expect("blocker");
    blocker
        .busy_timeout(Duration::from_millis(200))
        .expect("timeout");
    blocker.execute_batch("BEGIN IMMEDIATE;").expect("lock");

    // 最多尝试 200 次，出现 QueueFull 就立刻停止——证明背压生效。
    let mut full = false;
    for index in 0..200 {
        match recorder.log_user("u-1", format!("动作{index}")) {
            Ok(()) => {}
            Err(Error::QueueFull { .. }) => {
                full = true;
                break;
            }
            Err(other) => panic!("unexpected error: {other}"),
        }
    }
    assert!(full, "队列应当被写满");
    assert!(recorder.stats().dropped >= 1);

    // 释放写锁后，写入线程应继续推进，队列里的记录最终落库。
    blocker.execute_batch("ROLLBACK;").expect("unlock");
    drop(blocker);

    recorder.flush().expect("flush after unlock");
    assert!(
        !recorder
            .query(&Query::new().limit(10))
            .expect("query")
            .is_empty()
    );
    recorder.close().expect("close");
}

/// 多个线程并发 `log()` 时，所有成功入队的记录都必须落库。
///
/// 这是对「克隆共享同一队列 + 单写入线程」的验证：多个 `Recorder`
/// 句柄指向同一份内部状态，写入不会互相覆盖或丢失。
///
/// 容量放大到 8192，确保失败只会来自真正的逻辑错误（而不是丢弃），
/// 这样 400 条的断言才有意义。
///
/// 线程闭包按值捕获自己的 `Recorder` 克隆与 `worker` 下标，
/// 因此各线程写出的操作人名不同（`u-0..u-3`），失败时便于定位来源。
#[test]
fn concurrent_logging_keeps_every_record() {
    let (_dir, path) = temp_path("ops.db");
    let recorder = Recorder::open_with(
        &path,
        Options {
            queue_capacity: 8192,
            batch_size: 64,
        },
    )
    .expect("open");

    // 4 个线程各写 100 条：容量足够大，不应出现 QueueFull。
    let mut handles = Vec::new();
    for worker in 0..4 {
        // 每个线程持有自己的克隆，但底层是同一个队列。
        let recorder = recorder.clone();
        handles.push(std::thread::spawn(move || {
            for index in 0..100 {
                recorder
                    .log_user(format!("u-{worker}"), format!("动作{index}"))
                    .expect("log");
            }
        }));
    }
    // 先 join 所有写线程，再 flush：确保所有入队都已发生。
    for handle in handles {
        handle.join().expect("join");
    }
    recorder.flush().expect("flush");

    // 400 条一条不少；written 与 count 一致说明没有重复写入。
    assert_eq!(recorder.count(&Query::new()).expect("count"), 400);
    assert_eq!(recorder.stats().written, 400);

    recorder.close().expect("close");
}

/// `prune_before` 只删除早于截止时间的记录，返回删除条数。
///
/// 三条历史记录分别是 30/31/32 天前，全部早于 7 天前的截止点，
/// 而刚写入的那条应当保留。
///
/// 这条用例同时验证「删除条数」与「剩余条数」：只看前者可能漏掉误删，
/// 只看后者可能漏掉多删。
#[test]
fn prune_removes_only_records_older_than_cutoff() {
    let (_dir, path) = temp_path("ops.db");
    {
        let recorder = Recorder::open(&path).expect("open");
        recorder
            .log(OperationLog::new("u-1", "新操作"))
            .expect("log");
        recorder.close().expect("close");
    }

    let now = OffsetDateTime::now_utc();
    // 直接插入 30/31/32 天前的三条历史记录。
    // 每次都带 `30 + index`，因此三条时间戳互不相同，便于确认它们都被删。
    let connection = rusqlite::Connection::open(&path).expect("db");
    for index in 0..3 {
        let old =
            i64::try_from((now - time::Duration::days(30 + index)).unix_timestamp_nanos() / 1_000)
                .expect("micros");
        connection
            .execute(
                "INSERT INTO operation_log (occurred_at, user_id, action) \
                 VALUES (?1, 'u-1', '旧操作')",
                [old],
            )
            .expect("insert old");
    }
    drop(connection);

    // 以 7 天前为界：三条历史记录被删，只留下刚写的那条。
    // `deleted` 是 SQL 影响行数，`count` 是剩余总数，两个视角都要对上。
    let recorder = Recorder::open(&path).expect("reopen");
    let deleted = recorder
        .prune_before(now - time::Duration::days(7))
        .expect("prune");
    assert_eq!(deleted, 3);
    assert_eq!(recorder.count(&Query::new()).expect("count"), 1);

    recorder.close().expect("close");
}

/// 关闭之后所有写入路径都应返回 `Closed`。
///
/// `log_user` 与 `flush` 是两条不同的写入入口，都必须检查关闭标志，
/// 否则会给调用方「还能写」的错误信号。
///
/// 注意查询并没有被禁止：关闭只影响写入路径，读仍然可用（连接还在）。
#[test]
fn operations_after_close_are_rejected() {
    let recorder = Recorder::open_in_memory().expect("open");
    recorder.close().expect("close");

    // 写入：应当被 Closed 拒绝。
    assert!(matches!(
        recorder.log_user("u-1", "登录"),
        Err(Error::Closed)
    ));
    // 同步刷盘：同样应当被 Closed 拒绝，而不是永久阻塞。
    assert!(matches!(recorder.flush(), Err(Error::Closed)));
}

/// v1（自增 id + 毫秒时间列）数据库必须能无损迁移到 v2（微秒时间戳主键）。
///
/// 迁移涉及重建表与逐行搬运，因此额外验证两件事：记录条数不变、
/// 同一毫秒内的多条记录迁移后时间戳互不相同（否则主键冲突）。
///
/// 打开迁移后的库仍走 `Recorder::open`：迁移由存储层自动完成，
/// 调用方无需感知版本。
///
/// 旧表结构里 `occurred_at` 是普通列且单位为毫秒，所以两条记录可以
/// 共享 `1761300000000`；新表要求它唯一，这正是迁移需要「顺延」的原因。
#[test]
fn migrates_legacy_id_schema_to_timestamp_primary_key() {
    let (_dir, path) = temp_path("ops.db");
    {
        // 手工造一个 v1 库：两条记录共享同一毫秒，迁移时必须被顺延。
        let connection = rusqlite::Connection::open(&path).expect("legacy db");
        connection
            .execute_batch(
                "CREATE TABLE operation_log (
                    id          INTEGER PRIMARY KEY AUTOINCREMENT,
                    user_id     TEXT NOT NULL,
                    user_name   TEXT,
                    action      TEXT NOT NULL,
                    target      TEXT,
                    result      TEXT,
                    detail      TEXT,
                    occurred_at INTEGER NOT NULL
                );
                CREATE INDEX idx_operation_log_user ON operation_log (user_id, id DESC);
                INSERT INTO operation_log (user_id, action, occurred_at) VALUES
                    ('u-1', '登录', 1761300000000),
                    ('u-1', '删除订单', 1761300000000);
                PRAGMA user_version = 1;",
            )
            .expect("legacy schema");
    }

    // 打开即触发迁移；两条旧记录都应保留。
    let recorder = Recorder::open(&path).expect("open migrated database");
    let entries = recorder.query(&Query::new()).expect("query");
    assert_eq!(entries.len(), 2, "旧库记录必须迁移过来");

    // 同一毫秒的旧记录迁移后被顺延，主键仍然唯一。
    let mut times: Vec<OffsetDateTime> = entries.iter().map(|entry| entry.occurred_at).collect();
    times.sort_unstable();
    times.dedup();
    assert_eq!(times.len(), 2, "同一毫秒的旧记录迁移时顺延");

    recorder.close().expect("close");
}
