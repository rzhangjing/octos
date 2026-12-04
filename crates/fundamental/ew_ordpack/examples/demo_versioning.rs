//! 版本演进示例：尾部追加字段、`compat` 跳过未知尾部、schema 指纹。
//!
//! 运行：`cargo run --example demo_versioning`
//!
//! 线格式不携带字段名，因此「兼容性」完全靠两条约定：
//!
//! 1. **只在尾部追加字段**，并给新字段加 `#[ordpack(default)]`，旧数据即可被
//!    新类型读取；
//! 2. 若还需要「新数据被旧类型读取」，则使用 `#[ordpack(compat)]` 的长度前缀，
//!    让旧类型跳过不认识的尾部。
//!
//! # 兼容性速查
//!
//! | 改动 | 旧数据可读？ | 旧程序可读新数据？ |
//! |---|---|---|
//! | 重命名字段 | 是（字节不变） | 是 |
//! | 尾部追加字段 + `default` | 是（取默认值） | 否（字段数变多） |
//! | 尾部追加字段 + `compat` | 是 | 是（跳过未知尾部） |
//! | 插入 / 重排字段 | 否（错位） | 否 |
//! | 改变字段类型 | 否 | 否 |
//! | 固定变体 tag | 是 | 是 |
//! | 在枚举中间插入变体（未固定 tag） | 否（tag 漂移） | 否 |
//!
//! 结论：**只在尾部追加**、**给新字段默认值**、**给枚举变体固定 tag**，这三条
//! 是这套格式的安全改动方式。其它改动都需要提升 `FORMAT_VERSION` 并迁移数据。

use ew_ordpack::{Decode, Encode};

/// 旧版本（两个字段）。
#[derive(Encode, Decode, PartialEq, Debug)]
struct V1 {
    /// 标识。
    id: u64,
    /// 名称。
    name: String,
}

/// 新版本：尾部追加 `score`，给出默认值以兼容旧数据。
#[derive(Encode, Decode, PartialEq, Debug)]
struct V2 {
    /// 标识。
    id: u64,
    /// 名称。
    name: String,
    /// 追加字段；旧数据里不存在时取 0。
    #[ordpack(default)]
    score: u32,
}

/// `compat` 模式的旧版本。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct C1 {
    /// 标识。
    id: u64,
    /// 名称。
    name: String,
}

/// `compat` 模式的新版本（尾部追加字段）。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct C2 {
    /// 标识。
    id: u64,
    /// 名称。
    name: String,
    /// 追加字段；旧数据里不存在时取 0。
    #[ordpack(default)]
    score: u32,
}

/// 示例入口。
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1) 旧数据 -> 新类型：追加字段用 default 补齐
    let old = V1 {
        id: 1,
        name: "a".into(),
    };
    let bytes = ew_ordpack::to_vec(&old)?;
    let upgraded: V2 = ew_ordpack::from_slice(&bytes)?;
    println!("V1 -> V2 : {upgraded:?} (score 默认 0)");

    // 2) 新数据 -> 旧类型：严格模式必须失败
    let new = V2 {
        id: 2,
        name: "b".into(),
        score: 9,
    };
    let bytes = ew_ordpack::to_vec(&new)?;
    match ew_ordpack::from_slice::<V1>(&bytes) {
        Ok(value) => println!("unexpected success: {value:?}"),
        Err(err) => println!("V2 -> V1 : rejected with {:?}", err.kind()),
    }

    // 3) compat：旧类型可以跳过新版本追加的尾部字段
    let c2 = C2 {
        id: 3,
        name: "c".into(),
        score: 5,
    };
    let bytes = ew_ordpack::to_vec(&c2)?;
    let c1: C1 = ew_ordpack::from_slice(&bytes)?;
    println!("C2 -> C1 : {c1:?} (compat 跳过 score)");

    // 4) 指纹：只哈希结构，不含字段名
    println!("V1 fingerprint = {:#018x}", V1::FINGERPRINT);
    println!("V2 fingerprint = {:#018x}", V2::FINGERPRINT);
    println!("C1 fingerprint = {:#018x}", C1::FINGERPRINT);
    // 字段数不同 → 指纹必须不同（可用于加载期一致性校验）。
    assert_ne!(V1::FINGERPRINT, V2::FINGERPRINT);

    // 5) 枚举变体号可以钉死，避免以后插入变体导致漂移
    /// 变体号被显式固定的枚举。
    #[derive(Encode, Decode, PartialEq, Debug)]
    enum Event {
        /// 声明顺序第 0 个，默认 tag 为 0。
        Tick,
        /// 固定 tag 为 7，因此之后在 `Tick` 与它之间插入变体也不会改变其字节。
        #[ordpack(tag = 7)]
        Key(u32),
    }

    println!("Event::Tick  = {:?}", ew_ordpack::to_vec(&Event::Tick)?);
    println!("Event::Key(1)= {:?}", ew_ordpack::to_vec(&Event::Key(1))?);
    // 单字段变体的首字节就是 tag。
    assert_eq!(ew_ordpack::to_vec(&Event::Key(1))?[0], 7);

    Ok(())
}
