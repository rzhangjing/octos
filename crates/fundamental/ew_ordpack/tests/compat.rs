//! `#[ordpack(compat)]`：带长度前缀的向后 / 向前兼容模式。
//!
//! `packed` 模式没有字段数头或长度头，布局固定；`compat` 模式在字段数之后
//! **追加一个固定 8 字节的 `u64le(payload_len)`**：
//!
//! * 旧数据（字段少）→ 新类型：缺失字段取 `default`；
//! * 新数据（字段多）→ 旧类型：解完自己认识的字段后，按 payload 长度跳过未知尾部；
//! * 两种方向都必须校验「实际消费的字节数 == 声明的 payload 长度」。
//!
//! 代价是每个 compat 结构体多出 8 字节长度前缀（字段数头仍然保留）。
//!
//! # 兼容性矩阵
//!
//! | 写入方 | 读取方 | 结果 |
//! |---|---|---|
//! | packed V1 | packed V2 | 不支持演进：缺少尾部字段，会解码失败或错位 |
//! | packed V2 | packed V1 | 不支持演进：多出的字段不会被跳过 |
//! | compat V1 | compat V2 | 成功，新字段取默认值 |
//! | compat V2 | compat V1 | 成功，按 payload 长度跳过未知尾部 |
//! | compat 任意 | compat 任意（长度被篡改） | 失败，末尾一致性检查兜底 |
//!
//! 也就是说：只有 `compat` 提供版本演进能力；`packed` 的布局固定，不能增删字段。
//!
//! # 为什么长度前缀不能替代字段数
//!
//! 有人会问：既然已经有明细长度了，为什么还保留 `u16le(字段数)`？原因是两者的
//! 作用不同：
//!
//! * **字段数**用于选择解码路径——相等走快路径、更少走缺省补齐、更多走跳过尾部；
//! * **payload 长度**只用于确定「这条记录到哪里结束」，它无法告诉你「少了哪个
//!   字段」。
//!
//! 只用长度的话，解码旧数据时无法判断「字段是缺失了还是恰好编码成 0 字节」，
//! 也就无法安全地应用 `default`。两者都保留，才能同时支持「缺字段补齐」与
//! 「多字段跳过」。
//!
//! 另外注意：`compat` 的头部使用固定 8 字节小端 `u64` 写长度，而不是 varint。
//! 这样头部宽度固定、读取和跳转不需要先解 varint；代价是无论 payload 大小
//! 都固定多出 8 字节。

use ew_ordpack::{Decode, Encode, ErrorKind};

// V1 与 V2 共享相同前缀；V2 在尾部追加了一个带默认值的字段。
/// 旧版本：两个字段。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct V1 {
    /// 标识。
    id: u64,
    /// 名称。
    name: String,
}

/// 新版本：在 V1 的字段之后追加一个带默认值的字段。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct V2 {
    /// 标识。
    id: u64,
    /// 名称。
    name: String,
    /// 追加字段，旧数据里不存在时取 0。
    #[ordpack(default)]
    score: u32,
}

/// `compat` 的线格式：`u16le(字段数)` + `u64le(payload 长度)` + 字段。
///
/// `V1 { id: 1, name: "a" }` 的 payload 为 3 字节（id 1 字节 + 长度前缀 1 字节
/// + `'a'` 1 字节），因此整体是：
/// `02 00 | 03 00 00 00 00 00 00 00 | 01 01 61`。
#[test]
fn compat_wire_format() {
    let v1 = V1 {
        id: 1,
        name: "a".into(),
    };
    let bytes = ew_ordpack::to_vec(&v1).unwrap();
    // 字段数 2，payload 长度 3（u64 小端），后面是 id / "a"。
    assert_eq!(
        bytes,
        vec![0x02, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x61]
    );
    assert_eq!(ew_ordpack::from_slice::<V1>(&bytes).unwrap(), v1);
}

/// 旧数据 → 新类型：缺失的尾部字段取默认值。
#[test]
fn compat_old_to_new() {
    let v1 = V1 {
        id: 7,
        name: "old".into(),
    };
    let bytes = ew_ordpack::to_vec(&v1).unwrap();
    let v2: V2 = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(
        v2,
        V2 {
            id: 7,
            name: "old".into(),
            score: 0
        }
    );
}

/// 新数据 → 旧类型：忽略（跳过）未知的尾部字段，而不是报错。
///
/// 这是 `compat` 相对 `packed` 的核心能力：依靠 payload 长度精确跳过
/// 自己不认识的部分，因此不会把后续字节读错位。
#[test]
fn compat_new_to_old_skips_unknown_tail() {
    let v2 = V2 {
        id: 9,
        name: "new".into(),
        score: 42,
    };
    let bytes = ew_ordpack::to_vec(&v2).unwrap();
    let v1: V1 = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(
        v1,
        V1 {
            id: 9,
            name: "new".into()
        }
    );
}

/// 嵌套结构体中使用 `compat`：内层的长度前缀必须与外层字段边界正确配合。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct Outer {
    /// 内层 compat 结构体。
    inner: V2,
    /// 外层自己的字段（位于内层 payload 之后）。
    tail: u8,
}

/// 嵌套往返：内层的 payload 长度必须只覆盖内层字段，不能把 `tail` 吞掉。
#[test]
fn compat_nested() {
    let value = Outer {
        inner: V2 {
            id: 1,
            name: "x".into(),
            score: 3,
        },
        tail: 4,
    };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    assert_eq!(ew_ordpack::from_slice::<Outer>(&bytes).unwrap(), value);
}

/// 篡改 payload 长度（改小）必须被检测出来。
///
/// 这里把长度字段从 3 改成 1：解码器会先把两个字段读完（位置越过声明的结尾），
/// 最终的 `position() != end` 检查必须报错，而不是静默接受。
#[test]
fn compat_length_is_checked() {
    // 字段数说 2、payload 长度说 1 字节，但后面实际跟着两个字段；
    // 末尾的一致性检查必须拒绝它，而不是错位读取。
    let mut bytes = ew_ordpack::to_vec(&V1 {
        id: 1,
        name: "a".into(),
    })
    .unwrap();
    bytes[2..10].copy_from_slice(&1u64.to_le_bytes());
    assert!(ew_ordpack::from_slice::<V1>(&bytes).is_err());
}

/// 声明的负载长度超出实际剩余字节时必须拒绝。
#[test]
fn compat_oversized_length_is_rejected() {
    let mut bytes = ew_ordpack::to_vec(&V1 {
        id: 1,
        name: "a".into(),
    })
    .unwrap();
    bytes[2..10].copy_from_slice(&1_000_000u64.to_le_bytes());

    let err = ew_ordpack::from_slice::<V1>(&bytes).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);
}

/// payload 被截断（长度前缀未变，实际数据变少）必须报错。
///
/// 解码器在读取字段时会先遇到 EOF，因此这里断言的是「失败」而非具体种类。
#[test]
fn compat_truncated_payload_is_rejected() {
    let bytes = ew_ordpack::to_vec(&V1 {
        id: 1,
        name: "hello".into(),
    })
    .unwrap();
    let truncated = &bytes[..bytes.len() - 2];
    assert!(ew_ordpack::from_slice::<V1>(truncated).is_err());
}
