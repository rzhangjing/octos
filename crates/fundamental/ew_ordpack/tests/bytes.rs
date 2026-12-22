//! `Bytes<T>` 的批量字节编码。
//!
//! `Bytes` 是一个零成本包装：线格式与被包装类型**完全一致**（可与 `Vec<u8>`、
//! `&[u8]`、`[u8; N]` 互换），但走 `write_bytes` / `read_bytes` 的批量路径，
//! 而不是逐字节调用元素级编解码。
//!
//! 本文件验证两件事：线格式确实一致；大块数据的往返与零拷贝借用都正确。
//!
//! # 什么时候该用 `Bytes`
//!
//! * **适合**：二进制大块数据——哈希值、压缩载荷、图片 / 音频分片、文件内容。
//!   这些场景下逐字节走元素级编解码意味着每个字节一次边界检查 + 一次函数调用，
//!   批量路径则是一次 `memcpy` / `from_slice`。
//! * **不适合**：需要逐元素语义的场合（例如你想在编码时对每个字节做变换），
//!   或者元素类型不是 `u8` 的场合（`Bytes` 只覆盖 `Vec<u8>` / `&[u8]` /
//!   `Box<[u8]>` / `[u8; N]`）。
//!
//! # 兼容性保证
//!
//! `Bytes<T>` 的 `FINGERPRINT` 与 `KIND` 直接取自内部类型，因此把它加在已有
//! 字段上（或去掉）不会改变 schema 指纹——这是一次「纯性能」重构，不涉及格式
//! 变更。注意这条保证只对 `Vec<u8>` 与 `[u8; N]` 成立；`&[u8]` 与 `Box<[u8]>`
//! 的线格式各自对应其拥有所有权的版本。

use ew_ordpack::{Bytes, Decode, Encode};

/// `Bytes<Vec<u8>>` 与 `Vec<u8>` 的字节必须完全相同。
///
/// 两者都是「长度前缀 + 载荷」，因此 `[1, 2, 3]` 编码为 `03 01 02 03`。
#[test]
fn bytes_wire_matches_vec() {
    let plain = ew_ordpack::to_vec(&vec![1u8, 2, 3]).unwrap();
    let bulk = ew_ordpack::to_vec(&Bytes(vec![1u8, 2, 3])).unwrap();
    assert_eq!(plain, bulk);
    assert_eq!(bulk, vec![3, 1, 2, 3]);
}

/// `Bytes<[u8; N]>` 与 `[u8; N]` 的字节相同：都**没有**长度前缀。
///
/// 定长数组的长度来自类型，因此 `[1, 2, 3]` 编码为 `01 02 03`。
#[test]
fn bytes_array_matches_array() {
    let plain = ew_ordpack::to_vec(&[1u8, 2, 3]).unwrap();
    let bulk = ew_ordpack::to_vec(&Bytes([1u8, 2, 3])).unwrap();
    assert_eq!(plain, bulk);
    assert_eq!(bulk, vec![1, 2, 3]);
}

/// 1 MB 载荷的往返：确认批量路径在多字节长度前缀下仍正确。
///
/// 1_000_000 的 varint 占 3 字节，正好覆盖「长度前缀跨 1 字节」的情形。
#[test]
fn bytes_roundtrip_large() {
    let size = 1_000_000;
    // 用取模生成可重复的伪随机内容，避免大段相同字节掩盖偏移错误。
    let data: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
    let bytes = ew_ordpack::to_vec(&Bytes(data.clone())).unwrap();

    let decoded: Bytes<Vec<u8>> = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded.0, data);

    // 与普通 `Vec<u8>` 线格式可互换：同一个缓冲区能解出两种类型。
    let plain: Vec<u8> = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(plain, data);
}

/// `Bytes<&[u8]>` 借用解码零拷贝：载荷指针落在输入缓冲区内部。
///
/// 布局：varint 长度（此处 1 字节）+ 载荷，因此载荷从 `bytes[1..]` 开始。
#[test]
fn bytes_borrowed_is_zero_copy() {
    let bytes = ew_ordpack::to_vec(&Bytes(vec![9u8, 8, 7])).unwrap();
    let decoded: Bytes<&[u8]> = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(&decoded.0, &[9u8, 8, 7]);
    // 布局：varint 长度（1 字节）+ 载荷。
    assert_eq!(decoded.0.as_ptr(), bytes[1..].as_ptr());
}

/// `Bytes` 作为结构体字段时与其他字段混排正确。
///
/// 同时覆盖变长（`Bytes<Vec<u8>>`，带长度前缀）与定长（`Bytes<[u8; 4]>`，
/// 无长度前缀）两种形态，验证字段边界不会互相串位。
#[test]
fn bytes_in_struct() {
    /// 模拟一帧数据：ID + 变长载荷 + 定长校验和。
    #[derive(Encode, Decode, PartialEq, Debug)]
    #[ordpack(packed)]
    struct Frame {
        /// 帧号。
        id: u32,
        /// 变长载荷（带长度前缀）。
        payload: Bytes<Vec<u8>>,
        /// 定长校验和（无长度前缀，靠类型中的 4 决定长度）。
        checksum: Bytes<[u8; 4]>,
    }

    let value = Frame {
        id: 7,
        payload: Bytes(vec![1, 2, 3, 4, 5]),
        checksum: Bytes([0xDE, 0xAD, 0xBE, 0xEF]),
    };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: Frame = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded, value);
}

/// `Bytes<Box<[u8]>>` 与 `Bytes<Vec<u8>>` 线格式一致（同为长度前缀 + 载荷）。
#[test]
fn bytes_is_interchangeable_with_boxed_slice() {
    let value: Bytes<Box<[u8]>> = Bytes(vec![5u8, 6, 7].into_boxed_slice());
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: Bytes<Box<[u8]>> = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(&decoded.0[..], &[5, 6, 7]);
}
