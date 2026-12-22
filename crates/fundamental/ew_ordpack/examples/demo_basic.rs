//! 基础用法示例：结构体、枚举、容器、借用解码、批量字节。
//!
//! 运行：`cargo run --example demo_basic`
//!
//! 本示例按「线格式由类型定义决定」这条主线组织：每一步都打印实际字节，
//! 便于对照理解 `packed` 的顺序字段布局，以及 `compat` 的字段数 + 长度头。
//!
//! 阅读顺序建议：
//!
//! 1. 结构体 → 看到 packed 的字段顺序（无头部）；
//! 2. 嵌套容器 → 看到长度前缀如何逐层嵌套；
//! 3. `to_slice` → 确认可以不分配；
//! 4. 借用解码 → 确认结果是输入缓冲区的一部分；
//! 5. 枚举 → 确认只有 tag 而没有字段名；
//! 6. `Bytes` → 确认批量路径的字节与 `Vec<u8>` 相同；
//! 7. `BTreeMap` → 确认有序容器的输出确定；
//! 8. 错误 → 确认错误带种类与字节偏移。
//!
//! # 输出怎么读
//!
//! `hex()` 打印的是**真实线格式**，可以直接对照下面的规律核对：
//!
//! * packed 结构体没有头部；`compat` 结构体才写 `u16le(字段数)` + `u64le(长度)`；
//! * 字符串 / 序列前缀是 1 字节（小值）长度，随后才是内容；
//! * 枚举只支持 `packed`：先写 tag（`00` / `01` / …），再写该变体的字段；
//! * 定长数组没有长度前缀，字节长度恰好等于 `N`；
//! * `Bytes` 与 `Vec<u8>` 的输出必须逐字节相同（第 6 步与第 7 步可对比）。
//!
//! 最后一步故意用一个残缺输入（只有 1 个 `0xFF` 字节）触发错误，演示
//! `err.kind()`（错误种类）与 `err.offset()`（出错字节位置）如何配合排查。

use std::collections::BTreeMap;

use ew_ordpack::{Bytes, Decode, Encode};

/// 把字节格式化为大写十六进制（空格分隔），用于打印线格式。
///
/// # 参数
///
/// * `bytes` —— 待格式化的字节。
///
/// # 返回
///
/// 形如 `"03 00 01"` 的字符串。
fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// 最小结构体：两个 `i32`（zigzag varint）。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct Point {
    /// 横坐标。
    x: i32,
    /// 纵坐标。
    y: i32,
}

/// 混合字段结构体：演示 varint、长度前缀字符串与序列。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct User {
    /// 用户 ID。
    id: u64,
    /// 用户名。
    name: String,
    /// 是否激活。
    active: bool,
    /// 标签列表（长度前缀 + 各元素）。
    tags: Vec<String>,
}

/// 三种变体形态的枚举。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
enum Message {
    /// 无载荷变体（只写 tag）。
    Ping,
    /// 具名字段变体。
    Move { x: i32, y: i32 },
    /// 单字段变体。
    Text(String),
}

/// 示例入口。
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1) 结构体：packed，按声明顺序直接写字段
    let point = Point { x: 1, y: -2 };
    let bytes = ew_ordpack::to_vec(&point)?;
    println!("Point   : {}", hex(&bytes));
    assert_eq!(ew_ordpack::from_slice::<Point>(&bytes)?, point);

    // 2) 嵌套与容器
    let user = User {
        id: 1,
        name: "ab".into(),
        active: true,
        tags: vec!["x".into()],
    };
    let bytes = ew_ordpack::to_vec(&user)?;
    println!(
        "User    : {} bytes, 前 6 字节 {}",
        bytes.len(),
        hex(&bytes[..6])
    );
    assert_eq!(ew_ordpack::from_slice::<User>(&bytes)?, user);

    // 3) 编码到已有缓冲区：零分配
    let mut buf = [0u8; 128];
    let used = ew_ordpack::to_slice(&user, &mut buf)?;
    assert_eq!(&buf[..used], bytes.as_slice());
    println!("to_slice: {used} bytes（无堆分配）");

    // 4) 零拷贝借用解码
    let wire = ew_ordpack::to_vec(&"hello".to_string())?;
    let borrowed: &str = ew_ordpack::from_slice(&wire)?;
    println!(
        "borrowed: {borrowed}，零拷贝 = {}",
        borrowed.as_ptr() == wire[1..].as_ptr()
    );

    // 5) 枚举：变体序号 + 变体内的字段
    for message in [
        Message::Ping,
        Message::Move { x: 1, y: 2 },
        Message::Text("hi".into()),
    ] {
        let bytes = ew_ordpack::to_vec(&message)?;
        println!("Enum    : {}", hex(&bytes));
        assert_eq!(ew_ordpack::from_slice::<Message>(&bytes)?, message);
    }

    // 6) 批量字节：与 Vec<u8> 线格式相同，但走批量 memcpy
    let blob = Bytes(vec![0u8, 1, 2, 3]);
    let wire = ew_ordpack::to_vec(&blob)?;
    println!("Bytes   : {}", hex(&wire));

    // 7) 有序 map（输出确定性）
    let mut map = BTreeMap::new();
    map.insert("a".to_string(), 1u32);
    map.insert("b".to_string(), 2);
    let wire = ew_ordpack::to_vec(&map)?;
    println!("BTreeMap: {}", hex(&wire));

    // 8) 错误带类型和偏移
    let err = ew_ordpack::from_slice::<u32>(&[0xFF]).unwrap_err();
    println!("error   : {:?} at byte {}", err.kind(), err.offset());

    println!("OK");
    Ok(())
}
