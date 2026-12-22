//! `unchecked` feature 的快速验证。
//!
//! 开启 `unchecked` 后，`to_slice_unchecked` 省略每次写入的边界检查：它先信任
//! 调用方给出的缓冲区长度，再用裸指针写入。本测试确认「无检查路径」与「有检查
//! 路径」产生完全相同的字节，从而保证优化没有改变语义。
//!
//! # `unchecked` 的安全前提（调用方责任）
//!
//! `to_slice_unchecked` 是 `unsafe fn`，安全条件有两条，缺一不可：
//!
//! 1. `out.len() >= value.encoded_len()`；
//! 2. 该类型的 `encoded_len()` **精确**（不是上界）。
//!
//! 第二条容易被忽略：若某个类型的 `encoded_len` 只返回上界，`to_slice` 仍然
//! 安全（它每次写入都检查边界），但 `to_slice_unchecked` 会写出缓冲区之外。
//! 因此只有在本 crate 保证「所有 `encoded_len` 精确」的前提下才能启用该
//! feature——`#[ordpack(json)]` 模式的 `encoded_len()` 返回 `None`，正因如此。
//!
//! 本测试之所以能用「恰好长度的缓冲区」，就是因为它只用了二进制派生类型；对
//! JSON 模式，`encoded_len()` 返回 `None`，此时应改用 `to_slice`。
//!
//! # 性能预期
//!
//! 关闭边界检查的收益随载荷增大而增大：对 4 字节的小结构体，分支预测几乎总能
//! 命中，收益接近零；对大块字节串，省下的每字节比较才有意义。因此默认不启用
//! 该 feature，只有 profiling 证明边界检查是热点时才打开。

#![cfg(feature = "unchecked")]

use ew_ordpack::{Decode, Encode};

/// 覆盖多种字段类型的载荷：varint、字符串、字节向量。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct Payload {
    /// 多字节 varint 字段。
    id: u64,
    /// 长度前缀字符串。
    name: String,
    /// 长度前缀字节序列。
    data: Vec<u8>,
}

/// `to_slice_unchecked` 与 `to_slice` 的输出必须逐字节一致。
///
/// # Safety
///
/// 两个缓冲区都按 `encoded_len()` 精确分配，因此满足 `to_slice_unchecked` 的
/// 前置条件（缓冲区长度不小于 `encoded_len`）。
#[test]
fn unchecked_matches_checked_encoding() {
    let value = Payload {
        id: 42,
        name: "unchecked".into(),
        data: vec![1, 2, 3, 4, 5],
    };
    let len = value.encoded_len().unwrap();
    // 前提：`encoded_len` 精确，`to_vec` 的长度与之一致。
    assert_eq!(ew_ordpack::to_vec(&value).unwrap().len(), len);

    let mut checked = vec![0u8; len];
    let mut unchecked = vec![0u8; len];
    let checked_len = ew_ordpack::to_slice(&value, &mut checked).unwrap();
    // SAFETY: 缓冲区长度恰好等于 `encoded_len`。
    let unchecked_len = unsafe { ew_ordpack::to_slice_unchecked(&value, &mut unchecked) }.unwrap();

    assert_eq!(checked_len, unchecked_len);
    assert_eq!(checked, unchecked);
    // 无检查路径写出的字节同样可以正常解码。
    let decoded: Payload = ew_ordpack::from_slice(&unchecked).unwrap();
    assert_eq!(decoded, value);
}
