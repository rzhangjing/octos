//! 版本演进示例：`#[ordpack(compat)]` 的尾部追加、双向兼容、schema 指纹。
//!
//! 运行：`cargo run --example demo_versioning`
//!
//! 结构体必须显式选择 `packed` 或 `compat`：
//!
//! * `packed`：按声明顺序直接写字段，布局固定，不支持增删字段；
//! * `compat`：写入字段数与 8 字节负载长度，支持尾部追加字段的双向兼容。
//!
//! 使用 `compat` 做演进时遵守两条约定：
//!
//! 1. **只在尾部追加字段**，并给新字段加 `#[ordpack(default)]`；
//! 2. **新旧两个版本都使用 `compat`**，旧类型才能按长度跳过新增尾部字段。
//!
//! # 兼容性速查
//!
//! | 改动 | 模式 | 旧数据 → 新结构 | 新数据 → 旧结构 |
//! |---|---|---|---|
//! | 重命名字段 | 任意 | 是（字节不变） | 是 |
//! | 尾部追加字段 + `default` | `compat` | 是（取默认值） | 是（跳过未知尾部） |
//! | 尾部追加字段 | `packed` | 否 | 否 |
//! | 插入 / 重排字段 | 任意 | 否（错位） | 否 |
//! | 改变字段类型 | 任意 | 否 | 否 |
//! | 固定枚举变体 tag | `packed` | 已有变体的 tag 稳定 | 已有变体的 tag 稳定 |
//!
//! 枚举只支持 `packed`，不能做字段演进；需要稳定时固定已有变体的 tag。

use ew_ordpack::{Decode, Encode};

/// 旧版本：两个字段。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct C1 {
    /// 标识。
    id: u64,
    /// 名称。
    name: String,
}

/// 新版本：尾部追加 `score`，给出默认值以兼容旧数据。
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
    // 1) 旧数据 -> 新类型：追加字段用 default 补齐。
    let old = C1 {
        id: 1,
        name: "a".into(),
    };
    let bytes = ew_ordpack::to_vec(&old)?;
    let upgraded: C2 = ew_ordpack::from_slice(&bytes)?;
    println!("C1 -> C2 : {upgraded:?} (score 默认 0)");

    // 2) 新数据 -> 旧类型：旧 compat 类型跳过新增的尾部字段。
    let new = C2 {
        id: 2,
        name: "b".into(),
        score: 9,
    };
    let bytes = ew_ordpack::to_vec(&new)?;
    let downgraded: C1 = ew_ordpack::from_slice(&bytes)?;
    println!("C2 -> C1 : {downgraded:?} (compat 跳过 score)");

    // 3) 指纹：只哈希结构，不含字段名。
    println!("C1 fingerprint = {:#018x}", C1::FINGERPRINT);
    println!("C2 fingerprint = {:#018x}", C2::FINGERPRINT);
    assert_ne!(C1::FINGERPRINT, C2::FINGERPRINT);

    // 4) 枚举变体号可以钉死，避免以后插入变体导致漂移。
    /// 变体号被显式固定的枚举。
    #[derive(Encode, Decode, PartialEq, Debug)]
    #[ordpack(packed)]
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
