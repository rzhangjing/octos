//! `#[ordpack(struct)]`：固定宽度字段 + `u32le(payload_len)` 头部。
//!
//! 字段使用固定宽度小端编码；头部负载长度允许新结构读取旧数据，也允许旧结构
//! 跳过新版本追加的尾部字段。

use ew_ordpack::{Decode, Encode, ErrorKind};

/// 旧版结构：只有一个字段。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(struct)]
struct PointV1 {
    x: i32,
}

/// 新版结构：尾部追加了带默认值的字段。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(struct)]
struct PointV2 {
    x: i32,
    #[ordpack(default)]
    y: i32,
}

/// 追加字段但没有默认值；解码旧数据时应报 `MissingField`。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(struct)]
struct PointV2Required {
    x: i32,
    y: i32,
}

/// 所有字段都有默认值，用于测试“长度落在字段中间”的拒绝逻辑。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(struct)]
struct DefaultPair {
    #[ordpack(default)]
    x: u32,
    #[ordpack(default)]
    y: u32,
}

/// 固定宽度的其他基础类型。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(struct)]
struct FixedScalars {
    flag: bool,
    letter: char,
    pair: [u16; 2],
    big: u128,
}

/// 零字段结构体。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(struct)]
struct EmptyStruct;

/// 泛型固定宽度类型与定长数组。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(struct)]
struct GenericFixed<T, const N: usize> {
    value: T,
    list: [T; N],
}

/// 超过 32 个元素的定长数组仍应支持固定宽度解码。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(struct)]
struct LargeArray {
    bytes: [u8; 64],
}

/// `compat` 外层结构，内层是 `struct` 模式。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct Envelope {
    id: u8,
    point: PointV2,
}

/// 旧版 `compat` 外层结构，内层是旧版 `struct`。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct OldEnvelope {
    id: u8,
    point: PointV1,
}

/// 固定字段区的精确字节布局。
#[test]
fn struct_mode_wire_bytes_are_fixed_width() {
    let v1 = PointV1 { x: 1 };
    assert_eq!(
        ew_ordpack::to_vec(&v1).unwrap(),
        vec![4, 0, 0, 0, 1, 0, 0, 0]
    );
    assert_eq!(Encode::encoded_len(&v1), Some(8));

    let v2 = PointV2 { x: 1, y: 2 };
    assert_eq!(
        ew_ordpack::to_vec(&v2).unwrap(),
        vec![8, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0]
    );
    assert_eq!(Encode::encoded_len(&v2), Some(12));
}

/// 新版结构能读取旧版尾部缺失的数据。
#[test]
fn struct_mode_old_data_works_in_new_schema() {
    let old = ew_ordpack::to_vec(&PointV1 { x: 1 }).unwrap();
    let decoded: PointV2 = ew_ordpack::from_slice(&old).unwrap();
    assert_eq!(decoded, PointV2 { x: 1, y: 0 });
}

/// 旧版结构能跳过新版追加的尾部字段。
#[test]
fn struct_mode_new_data_works_in_old_schema() {
    let new = ew_ordpack::to_vec(&PointV2 { x: 1, y: 2 }).unwrap();
    let decoded: PointV1 = ew_ordpack::from_slice(&new).unwrap();
    assert_eq!(decoded, PointV1 { x: 1 });
}

/// 缺失的追加字段如果没有默认值，必须明确报错。
#[test]
fn struct_mode_missing_required_tail_field_is_an_error() {
    let old = ew_ordpack::to_vec(&PointV1 { x: 1 }).unwrap();
    let err = ew_ordpack::from_slice::<PointV2Required>(&old).unwrap_err();
    assert!(matches!(err.kind(), ErrorKind::MissingField("y")));
}

/// 长度不能落在字段内部。
#[test]
fn struct_mode_rejects_length_inside_a_field() {
    let bytes = [2, 0, 0, 0, 0, 0];
    let err = ew_ordpack::from_slice::<DefaultPair>(&bytes).unwrap_err();
    assert!(matches!(
        err.kind(),
        ErrorKind::Custom("struct payload length mismatch")
    ));
}

/// 声明的负载长度超过剩余输入时按截断处理。
#[test]
fn struct_mode_rejects_truncated_payload() {
    let bytes = [4, 0, 0, 0, 0];
    let err = ew_ordpack::from_slice::<PointV1>(&bytes).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);
}

/// 基础类型、数组和宽整数都能按固定宽度往返。
#[test]
fn struct_mode_fixed_type_set_roundtrips() {
    let value = FixedScalars {
        flag: true,
        letter: 'A',
        pair: [0x1234, 0xabcd],
        big: 0x0102_0304_0506_0708_090a_0b0c_0d0e_0f10,
    };
    assert_eq!(Encode::encoded_len(&value), Some(4 + 1 + 4 + 4 + 16));
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: FixedScalars = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded, value);
}

/// 非法 bool 字节在固定解码时被拒绝。
#[test]
fn struct_mode_validates_bool_bytes() {
    let mut bytes = vec![25, 0, 0, 0, 2];
    bytes.resize(4 + 25, 0);
    let err = ew_ordpack::from_slice::<FixedScalars>(&bytes).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidBool(2));
}

/// 零字段结构体只有 4 字节负载长度头。
#[test]
fn struct_mode_unit_struct_has_empty_payload() {
    assert_eq!(ew_ordpack::to_vec(&EmptyStruct).unwrap(), vec![0, 0, 0, 0]);
    let decoded: EmptyStruct = ew_ordpack::from_slice(&[0, 0, 0, 0]).unwrap();
    assert_eq!(decoded, EmptyStruct);
}

/// 泛型固定宽度字段与定长数组可以正常派生和往返。
#[test]
fn struct_mode_supports_generic_fixed_fields() {
    let value = GenericFixed {
        value: 0x1234u16,
        list: [0x0102u16, 0x0304, 0x0506],
    };
    assert_eq!(Encode::encoded_len(&value), Some(4 + 2 + 6));
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: GenericFixed<u16, 3> = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded, value);
}

/// 大数组的初始化不依赖 `[T; N]: Default`（标准库只覆盖到 32）。
#[test]
fn struct_mode_supports_large_fixed_arrays() {
    let value = LargeArray { bytes: [0x5a; 64] };
    assert_eq!(Encode::encoded_len(&value), Some(4 + 64));
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: LargeArray = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded, value);
}

/// `struct` 模式类型作为 `compat` 字段时，两个方向的内部演进都可用。
#[test]
fn struct_mode_nested_in_compat_supports_versioning() {
    let old_outer = OldEnvelope {
        id: 5,
        point: PointV1 { x: 1 },
    };
    let old_bytes = ew_ordpack::to_vec(&old_outer).unwrap();

    // 新外层（PointV2）读取旧外层数据：y 取默认值。
    let new_from_old: Envelope = ew_ordpack::from_slice(&old_bytes).unwrap();
    assert_eq!(
        new_from_old,
        Envelope {
            id: 5,
            point: PointV2 { x: 1, y: 0 },
        }
    );

    // 旧外层（PointV1）读取新外层数据：跳过新增的 y 字段。
    let new_outer = Envelope {
        id: 5,
        point: PointV2 { x: 1, y: 2 },
    };
    let new_bytes = ew_ordpack::to_vec(&new_outer).unwrap();
    let old_from_new: OldEnvelope = ew_ordpack::from_slice(&new_bytes).unwrap();
    assert_eq!(
        old_from_new,
        OldEnvelope {
            id: 5,
            point: PointV1 { x: 1 },
        }
    );
}

/// `struct` 负载在 `compat` 内部的字节布局保持自定界。
#[test]
fn struct_mode_inside_compat_wire_bytes() {
    let value = Envelope {
        id: 9,
        point: PointV2 { x: 1, y: 2 },
    };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let expected = vec![
        2, 0, // 字段数
        13, 0, 0, 0, 0, 0, 0, 0, // 外层 payload 长度
        9, // id
        8, 0, 0, 0, // PointV2 负载长度
        1, 0, 0, 0, // x
        2, 0, 0, 0, // y
    ];
    assert_eq!(bytes, expected);
}
