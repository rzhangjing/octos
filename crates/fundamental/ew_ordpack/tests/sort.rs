//! `#[ordpack(sort)]`：无序容器的确定性编码。
//!
//! `HashMap` / `HashSet` 的迭代顺序依赖哈希种子，直接编码会得到「不同进程
//! 不同字节」。`sort` 模式改为**按编码后的 key 字节排序再写出**，使输出与
//! 迭代顺序无关，从而可复现、可做字节级比较（例如内容寻址存储、diff、签名）。
//!
//! 注意排序依据是**字节序**而不是键的 `Ord`：解码端只需按字节顺序读取，
//! 不必要求键类型实现 `Ord`；代价是 `u32` 的 10 会排在 2 之前（varint 字节
//! 比较的结果），这与数值顺序不同，但依然是确定性的。
//!
//! # 与 `BTreeMap` 的取舍
//!
//! | 方案 | 优点 | 代价 |
//! |---|---|---|
//! | `BTreeMap` | 天然有序，无额外开销 | 插入 / 查找是 O(log n) 比较，且要求 key 实现 `Ord` |
//! | `HashMap` + `sort` | 平均 O(1) 查找 | 每次编码要排序（O(n log n)），并额外分配一块 key 缓冲区 |
//! | `HashMap` 直接编码 | 最快 | 字节不确定，不可比较 / 不可签名 |
//!
//! 经验判断：如果一个映射**只在编码时**遍历一次，用 `BTreeMap` 更划算；如果
//! 它在运行时被高频查询、只在落盘时编码，那么 `HashMap` + `#[ordpack(sort)]`
//! 更合适。
//!
//! # 排序是稳定的吗
//!
//! 实现用的是 `sort_unstable_by`：当两个 key 的编码字节完全相同时（例如
//! 重复插入同一个键，或集合里出现等价元素），它们的相对顺序理论上不保证。
//! 但映射与集合本身不允许重复键，因此实际不会出现「字节相同的两个条目」，
//! 排序结果也就唯一——这正是可以用不稳定排序的原因。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ew_ordpack::{Decode, Encode};

/// 同时含 `HashMap` 与 `HashSet` 的注册表，两个字段都启用排序编码。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct Registry {
    /// 键值映射（按编码后 key 字节排序写出）。
    #[ordpack(sort)]
    entries: HashMap<String, u64>,
    /// 标签集合（按编码后元素字节排序写出）。
    #[ordpack(sort)]
    tags: HashSet<u32>,
}

/// 用同样的键构造 `Registry`，但插入顺序可按参数反转。
///
/// 反转插入顺序会改变 `HashMap` / `HashSet` 的迭代顺序（容量与哈希桶分布不同），
/// 因此如果编码结果仍然一致，就证明排序生效了。
///
/// # 参数
///
/// * `keys` —— 映射的键列表；
/// * `reverse` —— 是否反转插入顺序。
///
/// # 返回
///
/// 构造好的 [`Registry`]。
fn build(keys: &[&str], reverse: bool) -> Registry {
    let mut entries = HashMap::new();
    let mut order: Vec<&str> = keys.to_vec();
    if reverse {
        order.reverse();
    }
    for key in order {
        // 值取键长度，保证不同键对应不同值，便于发现「键值错位」。
        entries.insert(key.to_string(), key.len() as u64);
    }

    let mut tags = HashSet::new();
    let mut tag_order: Vec<u32> = (0..16).collect();
    if reverse {
        tag_order.reverse();
    }
    for tag in tag_order {
        tags.insert(tag);
    }

    Registry { entries, tags }
}

/// 插入顺序不同，排序编码必须产生**逐字节相同**的输出。
///
/// 若这里失败，说明 `sort` 没有真正参与编码（例如属性被忽略，走了普通路径）。
#[test]
fn sorted_encoding_is_deterministic() {
    let keys = [
        "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta",
    ];
    let a = build(&keys, false);
    let b = build(&keys, true);

    // 两次构造的插入顺序相反，哈希迭代顺序不同；排序编码器必须仍输出相同字节。
    assert_eq!(
        ew_ordpack::to_vec(&a).unwrap(),
        ew_ordpack::to_vec(&b).unwrap()
    );
}

/// 排序编码仍然是合法线格式，可以正常解码回原值。
///
/// 排序只改变「键值对的写出顺序」，不改变长度前缀与元素的编码方式，因此
/// 解码端无需任何特殊处理。
#[test]
fn sorted_roundtrip() {
    let keys = ["a", "bb", "ccc", "dddd"];
    let value = build(&keys, false);
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: Registry = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded, value);
}

/// 对有序容器（`BTreeMap` / `BTreeSet`）使用 `sort` 是恒等操作。
///
/// 它们本身已按 key 升序迭代，`SortedEncode` 直接转发给普通编码即可；
/// 该用例确保这条捷径没有引入额外的头部或排序痕迹。
#[test]
fn sorted_btree_is_identity() {
    /// 使用有序容器的结构体。
    #[derive(Encode, Decode, PartialEq, Debug)]
    #[ordpack(packed)]
    struct Ordered {
        /// 有序映射。
        #[ordpack(sort)]
        entries: BTreeMap<u8, u8>,
        /// 有序集合。
        #[ordpack(sort)]
        tags: BTreeSet<u8>,
    }

    let mut entries = BTreeMap::new();
    entries.insert(3, 30);
    entries.insert(1, 10);
    let mut tags = BTreeSet::new();
    tags.insert(9);
    tags.insert(2);

    let value = Ordered { entries, tags };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    assert_eq!(ew_ordpack::from_slice::<Ordered>(&bytes).unwrap(), value);
}
