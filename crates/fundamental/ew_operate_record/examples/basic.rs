//! 最小示例：`cargo run --example basic`
//!
//! 演示完整用法：打开记录器 -> 写三条用户操作 -> 等待落库 -> 按操作人查询 ->
//! 打印统计 -> 关闭。数据库写在系统临时目录下，重复运行会先删旧文件。
//!
//! 运行后可在标准输出看到三条记录（时间戳、动作、对象、结果）与统计计数；
//! 其中「导出报表」一条故意写成失败，用来展示失败原因同样会被留痕。
//!
//! 该示例只演示 API 用法，不做任何性能断言；压测请看 `bench` 示例。

use ew_operate_record::{OperationLog, Query, Recorder};
use time::format_description::well_known::Rfc3339;

/// 示例入口：写入三条记录、按操作人查询、打印统计并关闭。
///
/// 步骤：
/// 1. 在系统临时目录准备一个空库（先删旧文件）；
/// 2. 依次写入登录、删除订单、导出报表三条用户操作；
/// 3. `flush` 等待落库后按操作人查询并打印；
/// 4. 打印统计并 `close`，确保后台线程退出。
///
/// 返回 `Err` 表示打开数据库、写记录或查询失败；所有错误都直接向上传播。
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 每次运行都从空库开始，避免示例输出受上次运行影响。
    let directory = std::env::temp_dir().join("ew_operate_record_example");
    std::fs::create_dir_all(&directory)?;
    let database = directory.join("operations.db");
    let _ = std::fs::remove_file(&database);

    // 打开即建库、建表并拉起后台写入线程；这里用默认参数，
    // 演示场景的写入量远小于默认队列容量，不会触发丢弃。
    let recorder = Recorder::open(&database)?;

    // 用户发起的操作才记录；系统内部动作不要调用 log()
    recorder.log(OperationLog::new("u-1024", "登录").result("成功"))?;
    recorder.log(
        OperationLog::new("u-1024", "删除订单")
            .target("order:O-88231")
            .result("成功")
            .detail("客户重复下单，已退款 12.5 元"),
    )?;
    // 失败也是重要记录：写明原因便于事后审计。
    recorder.log(
        OperationLog::new("u-2048", "导出报表")
            .with_user_name("韩梅梅")
            .target("report:sales-2026-10")
            .result("失败：无权限"),
    )?;

    // 等三条记录都落库，后面的查询才保证能读到它们。
    recorder.flush()?;

    // 只看 u-1024 的最近 10 条，按时间倒序。
    let entries = recorder.query(&Query::new().user("u-1024").limit(10))?;
    println!("u-1024 的最近操作：");
    for entry in &entries {
        // 时间按 RFC 3339 输出；可选字段缺失时用 `-` 占位。
        println!(
            "{} {} {} {}",
            entry.occurred_at.format(&Rfc3339)?,
            entry.action,
            entry.target.as_deref().unwrap_or("-"),
            entry.result.as_deref().unwrap_or("-"),
        );
    }

    // 统计是进程内计数：accepted 为入队数、written 为落库数，
    // 演示中 dropped 与 failed 应当都是 0。
    println!("\n统计: {:?}", recorder.stats());
    // 退出前关闭：排空队列、刷盘、停止写入线程。
    recorder.close()?;
    println!("数据库: {}", database.display());
    Ok(())
}
