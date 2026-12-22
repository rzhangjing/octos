//! `#[ordpack(json)]` 示例：纯 JSON 输出与 JSON 类型嵌套。

use ew_ordpack::{Decode, Encode};
use serde::{Deserialize, Serialize};

/// JSON 模式结构体。
#[derive(Encode, Decode, Serialize, Deserialize, PartialEq, Debug)]
#[ordpack(json)]
struct Config {
    id: u64,
    name: String,
    enabled: bool,
}

/// JSON 容器中嵌套另一个 JSON 类型（由 serde 递归序列化）。
#[derive(Encode, Decode, Serialize, Deserialize, PartialEq, Debug)]
#[ordpack(json)]
struct Envelope {
    kind: u8,
    config: Config,
}

fn main() -> Result<(), ew_ordpack::Error> {
    let config = Config {
        id: 7,
        name: "demo".into(),
        enabled: true,
    };

    // 纯 JSON：没有长度前缀，可以直接写入 .json 文件。
    let json = ew_ordpack::to_vec(&config)?;
    println!("json      = {}", String::from_utf8_lossy(&json));
    let decoded: Config = ew_ordpack::from_slice(&json)?;
    assert_eq!(decoded, config);

    // JSON 类型可以嵌套在另一个 JSON 类型中；仍然没有长度前缀。
    let envelope = Envelope { kind: 1, config };
    let bytes = ew_ordpack::to_vec(&envelope)?;
    println!("envelope  = {}", String::from_utf8_lossy(&bytes));
    let back: Envelope = ew_ordpack::from_slice(&bytes)?;
    assert_eq!(back, envelope);

    println!("OK");
    Ok(())
}
