//! 简单基准：`cargo run --release --example bench`
//!
//! 写入 2 万条操作记录，然后测一次「按操作人查询 100 条」的耗时，
//! 最后打印数据库体积与平均每条占用的字节数。用 release 构建才有意义。
//!
//! 三个阶段各自计时，互不包含：
//! 1. 写入：从第一次 `log` 到 `flush` 返回（含排队 + 落库）；
//! 2. 查询：一次 `limit(100)` 的读取（另外单独跑一次 `count`）；
//! 3. 体积：`checkpoint` 之后主库 + WAL 的字节数。
//!
//! 这是**参考性**基准，不是严谨的 benchmark：没有预热、没有多轮取中位数，
//! 只用来观察量级与参数（容量/批大小）的影响。

use std::time::Instant;

use ew_operate_record::{OperationLog, Options, Query, Recorder};

/// 基准写入的总条数。
///
/// 2 万条足以让「合批」明显便宜于逐条提交，同时把运行时间控制在秒级；
/// 调大它能看出吞吐随批量增长的趋势。
const TOTAL: usize = 20_000;

/// 基准入口：写入、查询、统计体积，然后关闭记录器。
///
/// 返回 `Err` 表示打开数据库、写入或查询失败；所有错误都直接向上传播。
/// 输出共五行：写入耗时与吞吐、查询耗时与命中数、库体积与每条字节数、
/// 以及最终的运行统计。
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 每次运行前清空目录，保证体积统计只反映本次写入。
    let directory = std::env::temp_dir().join("ew_operate_record_bench");
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory)?;
    let database = directory.join("bench.db");

    // 容量放大到 65536、批大小 1024：让 2 万次入队几乎不会遇到队列满，
    // 从而把测量重点放在写入吞吐而不是背压上。
    let recorder = Recorder::open_with(
        &database,
        Options::default().queue_capacity(65_536).batch_size(1_024),
    )?;

    // 计时从第一次入队开始：这段时间包含「入队 + 后台合批 + 事务提交」，
    // 也就是调用方真正感知到的写入成本。
    let started = Instant::now();
    for index in 0..TOTAL {
        // 操作人取模到 50 个，既制造热点也保证每个操作人都有足量记录，
        // 便于后面按操作人查询时命中。
        recorder.log(
            OperationLog::new(format!("u-{}", index % 50), "删除订单")
                .target(format!("order:{index}"))
                .result("成功")
                .detail("客户重复下单，已退款 12.5 元"),
        )?;
    }
    // flush 之后的耗时才包含真正的落库时间。
    recorder.flush()?;
    let elapsed = started.elapsed();
    println!(
        "写入 {TOTAL} 条: {:?}，{:.0} 条/秒",
        elapsed,
        TOTAL as f64 / elapsed.as_secs_f64()
    );

    // 查询延迟：命中数用 count 单独统计，避免把分页与计数混在一起测。
    let query_started = Instant::now();
    let entries = recorder.query(&Query::new().user("u-7").limit(100))?;
    println!(
        "按操作人查询 100 条: {:?}（命中 {} 条，本页 {} 条）",
        query_started.elapsed(),
        recorder.count(&Query::new().user("u-7"))?,
        entries.len()
    );

    // 先把 WAL 并回主库，再统计体积，避免 WAL 尚未落盘导致数字偏小；
    // 统计口径是「主库 + WAL」两个文件之和。
    recorder.checkpoint()?;
    let size = std::fs::metadata(&database)?.len()
        + std::fs::metadata(format!("{}-wal", database.display())).map_or(0, |meta| meta.len());
    println!(
        "数据库 {:.1} MiB，平均 {:.0} 字节/条",
        size as f64 / 1_048_576.0,
        size as f64 / TOTAL as f64
    );
    println!("统计: {:?}", recorder.stats());

    recorder.close()?;
    Ok(())
}
