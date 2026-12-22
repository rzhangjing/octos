#![cfg(feature = "json")]

//! `#[ordpack(json)]`：直接使用纯 JSON 作为线格式。
//!
//! 这些测试同时覆盖纯 JSON 的自定界解析：值后面没有长度前缀，解码器需要
//! 依靠 JSON 语法判断一条记录在哪里结束。

use ew_ordpack::{Decode, Encode, ErrorKind};
use serde::{Deserialize, Serialize};

/// 具有普通字段的 JSON 结构体。
#[derive(Encode, Decode, Serialize, Deserialize, PartialEq, Debug)]
#[ordpack(json)]
struct JsonConfig {
    id: u32,
    name: String,
    active: bool,
}

/// JSON 字段属性由 serde 决定，而不是由 ordpack 的字段属性决定。
#[derive(Encode, Decode, Serialize, Deserialize, PartialEq, Debug)]
#[ordpack(json)]
struct RenamedJson {
    #[serde(rename = "n")]
    name: String,
    #[serde(skip)]
    skipped: u8,
}

/// JSON 模式也支持枚举。
#[derive(Encode, Decode, Serialize, Deserialize, PartialEq, Debug)]
#[ordpack(json)]
enum JsonEvent {
    Tick,
    Key(u32),
    Pair(i32, i32),
    Resize { w: u16, h: u16 },
}

/// 递归 JSON 枚举：验证 serde 的递归表示。
#[derive(Encode, Decode, Serialize, Deserialize, PartialEq, Debug)]
#[ordpack(json)]
enum JsonTree {
    Leaf,
    Node(Vec<JsonTree>),
}

/// 泛型 JSON 类型使用 serde 的 `Serialize` / `DeserializeOwned` 约束。
#[derive(Encode, Decode, Serialize, Deserialize, PartialEq, Debug)]
#[ordpack(json)]
struct JsonGeneric<T> {
    value: T,
}

/// 每次最多返回一个字节的 Reader，用来验证 JSON 流式解码的分片补数据。
struct OneByteReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl std::io::Read for OneByteReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos == self.bytes.len() || buf.is_empty() {
            return Ok(0);
        }
        buf[0] = self.bytes[self.pos];
        self.pos += 1;
        Ok(1)
    }
}

/// JSON 模式直接输出纯 JSON，不添加长度前缀。
#[test]
fn json_mode_emits_pure_json() {
    let value = JsonConfig {
        id: 1,
        name: "ab".into(),
        active: true,
    };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    assert_eq!(bytes, br#"{"id":1,"name":"ab","active":true}"#.to_vec());
    assert!(Encode::encoded_len(&value).is_none());

    let decoded: JsonConfig = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded, value);
}

/// serde 的字段属性直接控制 JSON 字段。
#[test]
fn json_mode_uses_serde_attributes() {
    let value = RenamedJson {
        name: "x".into(),
        skipped: 9,
    };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    assert_eq!(bytes, br#"{"n":"x"}"#.to_vec());

    let decoded: RenamedJson = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(
        decoded,
        RenamedJson {
            name: "x".into(),
            skipped: 0,
        }
    );
}

/// 纯 JSON 值本身可以界定结束位置；`from_slice_prefix` 返回消费字节数。
#[test]
fn json_mode_is_self_delimiting() {
    let first = JsonConfig {
        id: 1,
        name: "a".into(),
        active: true,
    };
    let second = JsonConfig {
        id: 2,
        name: "b".into(),
        active: false,
    };
    let first_bytes = ew_ordpack::to_vec(&first).unwrap();
    let mut bytes = first_bytes.clone();
    bytes.extend_from_slice(&ew_ordpack::to_vec(&second).unwrap());

    let (decoded, used): (JsonConfig, usize) = ew_ordpack::from_slice_prefix(&bytes).unwrap();
    assert_eq!(used, first_bytes.len());
    assert_eq!(decoded, first);
}

/// 流式解码可以在多个连续 JSON 值之间切分。
#[test]
fn json_mode_works_with_stream_decoder() {
    use std::io::Cursor;

    let first = JsonConfig {
        id: 1,
        name: "a".into(),
        active: true,
    };
    let second = JsonConfig {
        id: 2,
        name: "b".into(),
        active: false,
    };
    let mut bytes = ew_ordpack::to_vec(&first).unwrap();
    bytes.extend_from_slice(&ew_ordpack::to_vec(&second).unwrap());

    let mut decoder = ew_ordpack::StreamDecoder::new(Cursor::new(bytes.as_slice()));
    let first_out: JsonConfig = decoder.decode().unwrap();
    let second_out: JsonConfig = decoder.decode().unwrap();
    assert_eq!(first_out, first);
    assert_eq!(second_out, second);

    // 逐字节提供数据时，未闭合的 JSON 必须映射为 UnexpectedEof，触发补读重试。
    let mut fragmented = ew_ordpack::StreamDecoder::new(OneByteReader {
        bytes: &bytes,
        pos: 0,
    });
    let first_fragment: JsonConfig = fragmented.decode().unwrap();
    let second_fragment: JsonConfig = fragmented.decode().unwrap();
    assert_eq!(first_fragment, first);
    assert_eq!(second_fragment, second);
}

/// 枚举的四种变体形态都使用 serde 的 JSON 表示。
#[test]
fn json_mode_handles_enums() {
    let cases = [
        (JsonEvent::Tick, br#""Tick""#.as_slice()),
        (JsonEvent::Key(7), br#"{"Key":7}"#.as_slice()),
        (JsonEvent::Pair(1, -2), br#"{"Pair":[1,-2]}"#.as_slice()),
        (
            JsonEvent::Resize { w: 800, h: 600 },
            br#"{"Resize":{"w":800,"h":600}}"#.as_slice(),
        ),
    ];
    for (event, expected) in cases {
        let bytes = ew_ordpack::to_vec(&event).unwrap();
        assert_eq!(bytes, expected);
        let decoded: JsonEvent = ew_ordpack::from_slice(&bytes).unwrap();
        assert_eq!(decoded, event);
    }
}

/// 递归 JSON 枚举可以往返。
#[test]
fn json_mode_handles_recursive_enums() {
    let value = JsonTree::Node(vec![JsonTree::Leaf, JsonTree::Node(vec![JsonTree::Leaf])]);
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: JsonTree = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded, value);
}

/// 泛型 JSON 类型的派生约束可以正确解析。
#[test]
fn json_mode_supports_generic_types() {
    let value = JsonGeneric { value: 7u32 };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    assert_eq!(bytes, br#"{"value":7}"#.to_vec());
    let decoded: JsonGeneric<u32> = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded, value);
}

/// 截断的 JSON 映射为 `UnexpectedEof`，供流式解码器继续补数据。
#[test]
fn json_mode_truncated_input_is_unexpected_eof() {
    let err = ew_ordpack::from_slice::<JsonConfig>(br#"{"id":1"#).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);
}

/// 顶层 `from_slice` 仍然要求消费全部字节。
#[test]
fn json_mode_top_level_trailing_bytes_are_rejected() {
    let value = JsonConfig {
        id: 1,
        name: "a".into(),
        active: true,
    };
    let mut bytes = ew_ordpack::to_vec(&value).unwrap();
    bytes.extend_from_slice(b"x");
    let err = ew_ordpack::from_slice::<JsonConfig>(&bytes).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::TrailingBytes);
}

/// 语法错误的 JSON 使用专门的错误种类。
#[test]
fn json_mode_malformed_input_is_reported() {
    let err = ew_ordpack::from_slice::<JsonConfig>(b"not json").unwrap_err();
    assert!(matches!(err.kind(), ErrorKind::Json { .. }));
}

/// `compat` 需要精确的字段长度，纯 JSON 的 `encoded_len` 为 `None`。
#[test]
fn json_mode_cannot_be_embedded_in_compat() {
    #[derive(Encode, Decode)]
    #[ordpack(compat)]
    struct BadCompat {
        config: JsonConfig,
    }

    let value = BadCompat {
        config: JsonConfig {
            id: 1,
            name: "a".into(),
            active: true,
        },
    };
    let err = ew_ordpack::to_vec(&value).unwrap_err();
    assert!(matches!(
        err.kind(),
        ErrorKind::Unsupported("compat requires exact field lengths")
    ));
}
