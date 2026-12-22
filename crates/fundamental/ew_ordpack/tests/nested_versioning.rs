//! 多层嵌套结构的编解码与内层字段演进测试。
//!
//! 覆盖以下场景：
//!
//! * 三层嵌套结构（Root -> Mid -> Leaf）的完整 roundtrip；
//! * 内层结构追加字段后，旧数据可以被新结构读取（新字段取默认值）；
//! * 内层结构追加字段后，新数据可以被旧结构读取（内层 `compat` 跳过未知尾部）；
//! * 嵌套容器（`Vec` / `Option` / `String`）中的结构正常编解码；
//! * 仅在外层开启 `compat`、内层为 `packed` 时，内层新增字段不能被旧结构跳过，
//!   必须明确失败。

use ew_ordpack::{Decode, Encode, ErrorKind};

/// 旧版最内层结构，两个字段。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct LeafV1 {
    /// 名称。
    name: String,
    /// 计数。
    count: u32,
}

/// 新版最内层结构：在尾部追加 `note`。
///
/// 新旧两版都需要 `compat`：新版写出长度前缀，旧版才能跳过不认识的
/// 尾部字段；新版读取旧数据时，则依靠 `default` 补齐缺失字段。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct LeafV2 {
    /// 名称。
    name: String,
    /// 计数。
    count: u32,
    /// 新增字段；旧数据里不存在时为空字符串。
    #[ordpack(default)]
    note: String,
}

/// 旧版中间层结构。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct MidV1 {
    /// 中间层标识。
    id: u64,
    /// 最内层结构。
    leaf: LeafV1,
    /// 中间层尾部字段，用来检查内层长度前缀没有吞掉后续字节。
    mid_tail: u32,
}

/// 新版中间层结构。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct MidV2 {
    /// 中间层标识。
    id: u64,
    /// 最内层结构。
    leaf: LeafV2,
    /// 中间层尾部字段。
    mid_tail: u32,
}

/// 旧版顶层结构。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct RootV1 {
    /// 顶层标题。
    title: String,
    /// 中间层结构。
    mid: MidV1,
    /// 顶层尾部字段。
    tail: u32,
}

/// 新版顶层结构。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct RootV2 {
    /// 顶层标题。
    title: String,
    /// 中间层结构。
    mid: MidV2,
    /// 顶层尾部字段。
    tail: u32,
}

fn old_value() -> RootV1 {
    RootV1 {
        title: "root".into(),
        mid: MidV1 {
            id: 10,
            leaf: LeafV1 {
                name: "leaf".into(),
                count: 7,
            },
            mid_tail: 20,
        },
        tail: 30,
    }
}

fn new_value() -> RootV2 {
    RootV2 {
        title: "root".into(),
        mid: MidV2 {
            id: 10,
            leaf: LeafV2 {
                name: "leaf".into(),
                count: 7,
                note: "new field".into(),
            },
            mid_tail: 20,
        },
        tail: 30,
    }
}

/// 三层嵌套结构完整 roundtrip。
#[test]
fn three_level_nested_roundtrip_works() {
    let value = new_value();
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: RootV2 = ew_ordpack::from_slice(&bytes).unwrap();

    assert_eq!(decoded, value);
}

/// 旧数据 -> 新结构：内层新增字段用 default 补齐。
#[test]
fn old_data_decodes_into_new_nested_schema() {
    let old = old_value();
    let bytes = ew_ordpack::to_vec(&old).unwrap();
    let decoded: RootV2 = ew_ordpack::from_slice(&bytes).unwrap();

    assert_eq!(
        decoded,
        RootV2 {
            title: "root".into(),
            mid: MidV2 {
                id: 10,
                leaf: LeafV2 {
                    name: "leaf".into(),
                    count: 7,
                    note: String::new(),
                },
                mid_tail: 20,
            },
            tail: 30,
        }
    );
}

/// 新数据 -> 旧结构：旧的内层 `compat` 类型跳过新增字段。
#[test]
fn new_data_decodes_into_old_nested_schema() {
    let new = new_value();
    let bytes = ew_ordpack::to_vec(&new).unwrap();
    let decoded: RootV1 = ew_ordpack::from_slice(&bytes).unwrap();

    assert_eq!(decoded, old_value());
}

/// 嵌套容器中的结构体正常编解码。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct ArchiveV2 {
    /// 容器标签。
    label: String,
    /// 多条嵌套记录。
    records: Vec<MidV2>,
    /// 可选的嵌套记录。
    pinned: Option<MidV2>,
}

#[test]
fn nested_containers_roundtrip_works() {
    let value = ArchiveV2 {
        label: "archive".into(),
        records: vec![new_value().mid, new_value().mid],
        pinned: Some(new_value().mid),
    };

    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: ArchiveV2 = ew_ordpack::from_slice(&bytes).unwrap();

    assert_eq!(decoded, value);
}

// 下面的类型故意只在“外壳”加 compat，内层使用 packed（没有长度前缀）。
// 它们用于验证：外壳的 payload 长度只能跳过外壳自己的未知尾部字段，
// 无法让旧的外壳跳过内层新增字段。

/// packed 的内层旧结构。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct StrictLeafV1 {
    /// 唯一字段。
    value: u32,
}

/// packed 的内层新结构：在尾部追加字段。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct StrictLeafV2 {
    /// 原有字段。
    value: u32,
    /// 新增字段。
    #[ordpack(default)]
    extra: u32,
}

/// 使用 compat 外壳包装旧内层的结构。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct CompatOuterV1 {
    /// 内层结构。
    inner: StrictLeafV1,
}

/// 使用 compat 外壳包装新内层的结构。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct CompatOuterV2 {
    /// 内层结构。
    inner: StrictLeafV2,
}

/// 旧外壳 + packed 旧内层无法读取新外壳 + packed 新内层：外层长度检查会发现
/// 内层多出的字段没有被消费。
#[test]
fn outer_compat_alone_cannot_skip_unknown_inner_fields() {
    let new = CompatOuterV2 {
        inner: StrictLeafV2 { value: 1, extra: 2 },
    };
    let bytes = ew_ordpack::to_vec(&new).unwrap();
    let err = ew_ordpack::from_slice::<CompatOuterV1>(&bytes).unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Custom("compat length mismatch"));
}
