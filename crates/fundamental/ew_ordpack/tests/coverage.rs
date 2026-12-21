//! 全面覆盖每一个 `Encode` / `Decode` 实现，以及它们周边的边界情况。
//!
//! 组织方式：按「类型族」分组，每组既验证往返一致，也验证**冻结下来的线格式
//! 细节**（字节长度、错误种类）。这样一旦有人改动编码规则（例如把 `u8` 改成
//! varint、把字段数从 `u16` 改成 varint），这里会立刻失败。
//!
//! 约定：所有测试都以「编码 → 解码 → 与原值比较」为主线；涉及错误的分支则断言
//! 具体的 [`ErrorKind`]，避免错误的种类被悄悄弱化。
//!
//! # 覆盖矩阵
//!
//! | 分组 | 覆盖内容 | 关注点 |
//! |---|---|---|
//! | 基础类型 | `()`、`bool`、全部整数极值、浮点位模式、`char` | 边界值与最短 / 最长编码 |
//! | 引用与字符串 | `&T`、`&mut T`、`str`、`String`、`&[u8]` | 透明性、UTF-8 校验、零拷贝 |
//! | 顺序容器 | `Vec`、`VecDeque`、`LinkedList`、`BinaryHeap`、`[T; N]` | 长度前缀、`BinaryHeap` 顺序不稳定 |
//! | 映射与集合 | `BTreeMap`、`BTreeSet`、`HashMap`、`HashSet` | 顺序语义、空容器 |
//! | 可选与结果 | `Option`、`Result`、四层嵌套容器 | tag 严格性、嵌套深度计数 |
//! | 指针与包装 | `Box`、`Rc`、`Arc`、`Cow`、`Wrapping`、`Reverse`、`Cell`、`RefCell`、锁 | 透明性、仅编码的 unsized 内容 |
//! | 不变量类型 | `NonZero*`、`Duration`、`SystemTime`、IP / 套接字、路径、C 字符串 | 解码期重新校验 |
//! | 健壮性 | 逐字节截断、超大长度、字段数不符、尾随字节 | 不 panic、不巨量分配 |
//! | 路径一致性 | `encoded_len` 精确性、`to_vec` 与 `to_slice` 一致 | 三条编码路径行为不漂移 |
//!
//! # 新增测试的放置规则
//!
//! * **线格式**（具体字节）→ `tests/golden.rs`。那里冻结字节，改动即警报。
//! * **类型面**（某个类型能不能往返）→ `tests/roundtrip.rs`。
//! * **边界与错误种类**（必须精确断言 `ErrorKind`）→ 本文件。
//! * **属性语义**（`skip` / `transparent` / `packed` / `sort` / `compat`）→
//!   对应专题文件（`sort.rs`、`compat.rs`）或本文件的属性用例。
//! * **健壮性**（截断、超大长度、随机字节）→ 本文件的 Robustness 段或
//!   `tests/fuzz_smoke.rs`。
//!
//! 写断言时的两条纪律：
//!
//! 1. **错误的种类要断言**，不要只写 `is_err()`——否则错误被弱化成「随便一个
//!    错误」也不会被发现。只有「不同截断点命中不同检查点」时才允许只断言失败。
//! 2. **不要断言未定义的行为**：例如 `BinaryHeap` 的迭代顺序、`HashMap` 的
//!    字节顺序。这类断言会随标准库实现变化而假失败（flaky）。

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, LinkedList, VecDeque};
use std::ffi::{CStr, CString, OsStr, OsString};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::num::{
    NonZeroI128, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI8, NonZeroIsize, NonZeroU128,
    NonZeroU16, NonZeroU32, NonZeroU64, NonZeroU8, NonZeroUsize, Wrapping,
};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, UNIX_EPOCH};

use ew_ordpack::{Bytes, Decode, Encode, ErrorKind};

/// 通用往返助手：编码到 `Vec` 再解码回来。
///
/// 用 `for<'de> Decode<'de>`（而非某个具体生命周期）约束，确保只测试「拥有
/// 所有权」的类型——借用型解码的结果无法活过 `bytes` 这个局部变量。
fn roundtrip<T>(value: &T) -> T
where
    T: Encode + for<'de> Decode<'de>,
{
    let bytes = ew_ordpack::to_vec(value).unwrap();
    ew_ordpack::from_slice(&bytes).unwrap()
}

// ---------------------------------------------------------------------------
// 基础类型与边界值
// ---------------------------------------------------------------------------

/// 零大小类型（ZST）不占线宽，但必须能正确往返。
///
/// 重点检查两处：
/// * `Vec<()>` 的长度前缀不能因为「元素不占字节」而丢失（否则长度信息全丢）；
/// * `[(); 4]` 与 `[0u8; 0]` 这类零长度数组不能把长度误写进字节流。
#[test]
fn unit_and_zero_sized() {
    assert_eq!(roundtrip(&()), ());
    assert_eq!(
        roundtrip(&core::marker::PhantomData::<String>),
        core::marker::PhantomData
    );
    assert_eq!(roundtrip(&Vec::<()>::new()), Vec::<()>::new());
    assert_eq!(roundtrip(&vec![(), (), ()]), vec![(), (), ()]);
    assert_eq!(roundtrip(&[(); 4]), [(); 4]);
    assert_eq!(roundtrip(&[0u8; 0]), [0u8; 0]);
}

/// 所有整数类型的极值与 0 / 1 边界。
///
/// 这些值分别对应 varint 的最短编码（0、1）、最长编码（`MAX`）以及有符号
/// 类型 zigzag 的两个极端（`MIN` 占满宽度、`MAX` 少一位），是溢出检查最容易
/// 出错的位置。
#[test]
fn integer_boundaries() {
    // 逐类型展开：MIN / MAX / 0 / 1 各往返一次。
    macro_rules! check {
        ($($ty:ty),* $(,)?) => {
            $(
                for value in [<$ty>::MIN, <$ty>::MAX, 0 as $ty, 1 as $ty] {
                    assert_eq!(roundtrip(&value), value);
                }
            )*
        };
    }
    check!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);
}

/// 浮点按**位模式**往返，而不是按数值相等。
///
/// `NaN != NaN`，所以这类测试必须比较 `to_bits()`；它同时能发现「把 f64 写成
/// 十进制文本」之类的实现偏差（那会丢掉 NaN 载荷与 `-0.0` 的符号）。
#[test]
fn float_bit_patterns() {
    // f64：8 字节小端 IEEE-754，逐位还原。
    for value in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -0.0,
        f64::MIN_POSITIVE,
        5e-324,
        f64::MAX,
        f64::MIN,
    ] {
        let bytes = ew_ordpack::to_vec(&value).unwrap();
        let decoded: f64 = ew_ordpack::from_slice(&bytes).unwrap();
        assert_eq!(decoded.to_bits(), value.to_bits());
    }
    // f32：4 字节小端 IEEE-754。
    for value in [
        f32::NAN,
        f32::NEG_INFINITY,
        -0.0,
        f32::MIN_POSITIVE,
        f32::MAX,
    ] {
        let bytes = ew_ordpack::to_vec(&value).unwrap();
        let decoded: f32 = ew_ordpack::from_slice(&bytes).unwrap();
        assert_eq!(decoded.to_bits(), value.to_bits());
    }
}

/// `char` 的边界：NUL、最大标量值、多字节 UTF-8、ASCII 边界。
#[test]
fn char_boundaries() {
    for value in ['\0', '\u{10FFFF}', 'é', '🦀', '\u{7F}'] {
        assert_eq!(roundtrip(&value), value);
    }
    // UTF-16 代理区（0xD800）不是合法 Unicode 标量值。
    // 0x80 0xB0 0x03 是 0xD800 的 LEB128 编码，解码必须拒绝而不是产生 UB。
    let err = ew_ordpack::from_slice::<char>(&[0x80, 0xB0, 0x03]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidChar(0xD800));
}

/// `bool` 与 `()` 的线格式被冻结在此：`true` 为 `0x01`、`false` 为 `0x00`、
/// `()` 为空。
///
/// 同时验证 `bool` 的严格性：`0x02` 必须报错，不能被当作 `true`。
#[test]
fn bool_and_unit_tags() {
    assert_eq!(ew_ordpack::to_vec(&true).unwrap(), vec![1]);
    assert_eq!(ew_ordpack::to_vec(&false).unwrap(), vec![0]);
    assert_eq!(ew_ordpack::to_vec(&()).unwrap(), Vec::<u8>::new());
    assert_eq!(
        ew_ordpack::from_slice::<bool>(&[2]).unwrap_err().kind(),
        ErrorKind::InvalidBool(2)
    );
}

/// 引用与 `?Sized` 目标的编码：`&T` / `&mut T` 不引入任何额外字节。
///
/// 这里用 `to_vec` 而不是 `roundtrip`，因为引用本身不可解码（解码返回拥有
/// 所有权的值）。
#[test]
fn references() {
    let value = 7u32;
    assert_eq!(ew_ordpack::to_vec(&&value).unwrap(), vec![7]);

    let mut owned = 7u32;
    let mut_ref: &mut u32 = &mut owned;
    assert_eq!(ew_ordpack::to_vec(&mut_ref).unwrap(), vec![7]);

    // str 与切片：长度前缀 + 内容（str 为 `\x03abc`，切片为 `\x03 01 02 03`）。
    assert_eq!(ew_ordpack::to_vec::<str>("abc").unwrap(), b"\x03abc");
    assert_eq!(
        ew_ordpack::to_vec::<[u32]>(&[1, 2, 3][..]).unwrap(),
        vec![3, 1, 2, 3]
    );
}

/// 字符串的往返与两类解码错误。
///
/// 长度较长（10 万字符）的用例用于覆盖「长度前缀超过 1 字节」的情形，
/// 也就是 varint 的多字节路径。
#[test]
fn strings_and_bytes() {
    for value in ["", "a", "héllo", "日本語", "🦀🦀"] {
        assert_eq!(roundtrip(&value.to_string()), value);
    }
    let long = "x".repeat(100_000);
    assert_eq!(roundtrip(&long), long);

    // 非法 UTF-8 必须被拒绝（不能产生非法 `str`）。
    assert_eq!(
        ew_ordpack::from_slice::<String>(&[0x01, 0xFF])
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidUtf8
    );
    // 声明的长度（5）超过剩余输入（1），必须提前判为 EOF。
    assert_eq!(
        ew_ordpack::from_slice::<String>(&[0x05, b'a'])
            .unwrap_err()
            .kind(),
        ErrorKind::UnexpectedEof
    );
}

// ---------------------------------------------------------------------------
// 容器
// ---------------------------------------------------------------------------

// 容器测试的三个共同关注点：
//
// 1. **长度前缀的存在与否**：`Vec` / `VecDeque` / `LinkedList` / `BinaryHeap`
//    带 `varint(len)`；`[T; N]` 不带。因此同一个 `[1, 2, 3]` 在 `Vec<u8>` 里
//    编码为 `03 01 02 03`，在 `[u8; 3]` 里是 `01 02 03`——两者**不兼容**。
// 2. **空容器的形状**：空序列只写 1 字节 `0x00`；空映射同样。这是长度前缀
//    路径的最小用例，也常被用来发现「空容器被当成 0 字节」这类错误。
// 3. **元素顺序**：`VecDeque` 先 `push_back` 再 `push_front`，因此逻辑顺序是
//    `[0, 1]`，而内存中可能是 `[1, 0]`。编码必须按逻辑顺序，解码也必须还原
//    逻辑顺序，不能暴露内部的环形缓冲布局。
//
// `BinaryHeap` 是唯一「不能逐字节比较」的容器：堆只保证首元素最大，其余元素的
// 相对顺序取决于插入 / 弹出历史。因此这里比较 `into_sorted_vec()`，而不是堆
// 本身。需要确定性字节时应先转成 `Vec`。
//
// 元组另有一个特性：没有任何头部（没有元素个数、没有长度前缀），因此元组的
// 字节就是各元素字节的直接拼接。这让元组非常适合「定长小记录」，但也意味着
// 一旦改变元数或元素顺序，格式立即不兼容。

/// 各类顺序容器的往返。
///
/// `BinaryHeap` 只能比较「排序后的内容」：堆的内部数组顺序不是稳定契约，
/// 因此断言用 `into_sorted_vec()` 而不是逐位相等。
#[test]
fn sequences() {
    assert_eq!(roundtrip(&Vec::<u8>::new()), Vec::<u8>::new());
    assert_eq!(roundtrip(&vec![1u32, 2, 3]), vec![1, 2, 3]);
    assert_eq!(roundtrip(&[1u16, 2, 3]), [1, 2, 3]);
    assert_eq!(roundtrip(&Vec::<String>::new()), Vec::<String>::new());

    // VecDeque：先 push_back 再 push_front，验证顺序按逻辑顺序而非内存布局。
    let mut deque = VecDeque::new();
    deque.push_back(1u8);
    deque.push_front(0);
    assert_eq!(roundtrip(&deque), deque);
    assert_eq!(roundtrip(&VecDeque::<u8>::new()), VecDeque::new());

    let mut list = LinkedList::new();
    list.push_back(1u32);
    list.push_back(2);
    assert_eq!(roundtrip(&list), list);
    assert_eq!(roundtrip(&LinkedList::<u8>::new()), LinkedList::new());

    let mut heap = BinaryHeap::new();
    heap.push(3u32);
    heap.push(1);
    heap.push(2);
    assert_eq!(roundtrip(&heap).into_sorted_vec(), vec![1, 2, 3]);
    assert_eq!(
        roundtrip(&BinaryHeap::<u8>::new()).into_sorted_vec(),
        Vec::<u8>::new()
    );
}

/// 1～12 元组全部可往返（覆盖 `impl_tuple!` 展开的每一档元数）。
///
/// 元组不写元素个数，因此元数信息完全由类型提供；这条测试确认各元数的编码
/// 都能被同元数的解码器还原。
#[test]
fn tuples_all_arities() {
    // 逐档构造元组并往返；尾部逗号保证 1 元组也合法。
    macro_rules! check {
        ($($value:expr),+ $(,)?) => {{
            let tuple = ($($value,)+);
            assert_eq!(roundtrip(&tuple), tuple);
        }};
    }

    check!(1u8);
    check!(1u8, 2u16);
    check!(1u8, 2u16, 3u32);
    check!(1u8, 2u16, 3u32, 4u64);
    check!(1u8, 2u16, 3u32, 4u64, 5i8);
    check!(1u8, 2u16, 3u32, 4u64, 5i8, 6i16);
    check!(1u8, 2u16, 3u32, 4u64, 5i8, 6i16, 7i32);
    check!(1u8, 2u16, 3u32, 4u64, 5i8, 6i16, 7i32, 8i64);
    check!(1u8, 2u16, 3u32, 4u64, 5i8, 6i16, 7i32, 8i64, 9f32);
    check!(1u8, 2u16, 3u32, 4u64, 5i8, 6i16, 7i32, 8i64, 9f32, 10f64);
    check!(1u8, 2u16, 3u32, 4u64, 5i8, 6i16, 7i32, 8i64, 9f32, 10f64, 'x');
    check!(1u8, 2u16, 3u32, 4u64, 5i8, 6i16, 7i32, 8i64, 9f32, 10f64, 'x', true);
}

/// 映射与集合的往返（含空容器）。
///
/// 空容器只写 1 字节长度前缀 `0x00`，是长度前缀路径的最小用例。
#[test]
fn maps_and_sets() {
    let mut btree = BTreeMap::new();
    btree.insert("a".to_string(), 1u32);
    btree.insert("b".to_string(), 2);
    assert_eq!(roundtrip(&btree), btree);
    assert_eq!(roundtrip(&BTreeMap::<u8, u8>::new()), BTreeMap::new());

    let mut hash = HashMap::new();
    hash.insert("key".to_string(), 42u64);
    assert_eq!(roundtrip(&hash), hash);
    assert_eq!(roundtrip(&HashMap::<u8, u8>::new()), HashMap::new());

    let bset: BTreeSet<u32> = [3, 1, 2].into_iter().collect();
    assert_eq!(roundtrip(&bset), bset);
    assert_eq!(roundtrip(&BTreeSet::<u8>::new()), BTreeSet::new());

    let hset: HashSet<String> = ["x".to_string()].into_iter().collect();
    assert_eq!(roundtrip(&hset), hset);
    assert_eq!(roundtrip(&HashSet::<u8>::new()), HashSet::new());
}

/// `Option` / `Result` 的嵌套往返与非法 tag 拒绝。
///
/// tag 只允许 0/1；其它值必须报 [`ErrorKind::InvalidTag`]，否则损坏数据会被
/// 解成一个「看起来合法」的值。
#[test]
fn option_and_result() {
    assert_eq!(roundtrip(&None::<u32>), None);
    assert_eq!(roundtrip(&Some(Some(5u32))), Some(Some(5)));
    assert_eq!(roundtrip(&Ok::<u32, String>(1)), Ok(1));
    assert_eq!(roundtrip(&Err::<u32, String>("e".into())), Err("e".into()));

    assert_eq!(
        ew_ordpack::from_slice::<Option<u8>>(&[2])
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidTag { got: 2, max: 1 }
    );
    assert_eq!(
        ew_ordpack::from_slice::<Result<u8, u8>>(&[2])
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidTag { got: 2, max: 1 }
    );
}

/// 多层嵌套容器（映射 → 序列 → 可选 → 结果）的往返。
///
/// 这是「嵌套深度」计数的代表用例：每层容器都会调用一次 `enter`/`leave`，
/// 层数远低于 [`ew_ordpack::MAX_DEPTH`]，因此必须成功。
#[test]
fn nested_containers() {
    /// 覆盖嵌套容器与 `Result` 的测试用类型别名。
    type Nested = HashMap<String, Vec<Option<Result<u32, String>>>>;
    let mut value = Nested::new();
    value.insert(
        "k".into(),
        vec![Some(Ok(1)), Some(Err("e".into())), None, Some(Ok(u32::MAX))],
    );
    assert_eq!(roundtrip(&value), value);
}

// ---------------------------------------------------------------------------
// 指针、包装类型与智能构造
// ---------------------------------------------------------------------------

/// 智能指针的往返与 `?Sized` 内容的编码。
///
/// `Box<str>` / `Rc<str>` / `Arc<str>` 只能编码（无法从字节流解出未定长的
/// 借用目标），因此只断言字节形态。
#[test]
fn smart_pointers() {
    assert_eq!(*roundtrip(&Box::new(5u32)), 5);
    assert_eq!(*roundtrip(&Rc::new("x".to_string())), "x");
    assert_eq!(*roundtrip(&Arc::new([1u8, 2, 3])), [1, 2, 3]);

    // 仅编码的 unsized 内容：线格式必须与裸 `str` 一致（长度 + UTF-8）。
    let boxed: Box<str> = "boxed".into();
    let rc: Rc<str> = Rc::from("rc");
    let arc: Arc<str> = Arc::from("arc");
    assert_eq!(ew_ordpack::to_vec(&boxed).unwrap(), b"\x05boxed");
    assert_eq!(ew_ordpack::to_vec(&rc).unwrap(), b"\x02rc");
    assert_eq!(ew_ordpack::to_vec(&arc).unwrap(), b"\x03arc");
}

/// `Cow` 的两种形态编码相同，解码统一返回 `Cow::Owned`。
///
/// 线格式不区分「借用」与「拥有」，因此往返只保证逻辑值相等。
#[test]
fn cow() {
    for value in [Cow::Borrowed("cow"), Cow::Owned(String::from("owned"))] {
        let bytes = ew_ordpack::to_vec(&value).unwrap();
        let decoded: Cow<'_, str> = ew_ordpack::from_slice(&bytes).unwrap();
        assert_eq!(decoded, value);
    }
}

/// 透明包装类型（`Wrapping` / `Reverse` / `Cell` / `RefCell` / 锁）的往返。
///
/// 这些类型的线格式都与其内部值一致；测试只需确认包装层不引入额外字节。
#[test]
fn wrappers() {
    assert_eq!(roundtrip(&Wrapping(5u32)), Wrapping(5));
    assert_eq!(roundtrip(&Reverse(5u32)), Reverse(5));
    assert_eq!(roundtrip(&Cell::new(5u32)).get(), 5);
    assert_eq!(*roundtrip(&RefCell::new(5u32)).borrow(), 5);
    assert_eq!(*roundtrip(&Mutex::new(5u32)).lock().unwrap(), 5);
    assert_eq!(*roundtrip(&RwLock::new(5u32)).read().unwrap(), 5);
}

/// 全部 12 个 `NonZero*` 类型：往返成功，且 0 值必须被拒绝。
///
/// 拒绝零值是类型不变量的关键——若解码出一个「值为 0 的 NonZero」，后续逻辑
/// 就可能出现除零等问题。
#[test]
fn non_zero_integers() {
    // 每个类型：构造 1、往返、再从单字节 0x00 解码并期望 NonZero 错误。
    macro_rules! check {
        ($($ty:ident => $inner:ty),* $(,)?) => {
            $(
                let value = <$ty>::new(1 as $inner).unwrap();
                assert_eq!(roundtrip(&value).get(), 1 as $inner);
                assert_eq!(
                    ew_ordpack::from_slice::<$ty>(&[0]).unwrap_err().kind(),
                    ErrorKind::NonZero
                );
            )*
        };
    }

    check!(
        NonZeroU8 => u8,
        NonZeroU16 => u16,
        NonZeroU32 => u32,
        NonZeroU64 => u64,
        NonZeroU128 => u128,
        NonZeroUsize => usize,
        NonZeroI8 => i8,
        NonZeroI16 => i16,
        NonZeroI32 => i32,
        NonZeroI64 => i64,
        NonZeroI128 => i128,
        NonZeroIsize => isize,
    );
}

// ---------------------------------------------------------------------------
// 时间、网络、路径与 FFI 字符串
// ---------------------------------------------------------------------------

// 这一组类型的共性是：**解码必须重新建立类型不变量**，因为线格式里没有地方
// 保存「这是不是一个合法值」。逐个说明：
//
// * `Duration` / `SystemTime`：拆成「秒 + 纳秒」两个整数。解码时要检查
//   纳秒 < 1e9，否则 `Duration::new` 会做进位归一化（甚至 panic）。`SystemTime`
//   还要处理纪元之前的负时间，且用 `checked_*` 防止极端值溢出表示范围。
// * `IpAddr` / `SocketAddr`：单字节族标记决定后续字节数。非法标记（如 `5`）
//   必须报 `InvalidTag`；端口是 `u16`、flowinfo / scope_id 是 `u32`，都要
//   `try_from` 校验宽度。
// * `Path` / `OsStr`：编码期就要求内容可转 UTF-8。这一点在 Windows 上尤其
//   重要——未配对的 UTF-16 代理项是合法 `OsString` 但不是合法 UTF-8，必须
//   报 `Unsupported` 而不是有损转换（有损转换会让路径指向别的文件）。
// * `CStr` / `CString`：线上字节不含结尾 NUL；解码时若内容含内部 NUL，
//   `CString::new` 会失败，必须映射为错误而不是截断。
//
// 这些用例的共同断言风格是：先验证「合法值往返」，再验证「非法输入被拒绝」，
// 两者缺一不可——只测前者会让校验逻辑的退化无法被发现。

/// 时间类型的往返：`Duration` 与 `SystemTime`（含纪元之前的负时间）。
///
/// 负时间戳是这里的关键边界：编码会把「负秒 + 正纳秒」规范化为唯一表示，
/// 解码必须能精确还原（包括 `UNIX_EPOCH - 0.000000001s` 这种极端情况）。
#[test]
fn time_types() {
    for value in [
        Duration::ZERO,
        Duration::new(0, 999_999_999),
        Duration::new(3, 500),
        Duration::MAX,
    ] {
        assert_eq!(roundtrip(&value), value);
    }

    for value in [
        UNIX_EPOCH,
        UNIX_EPOCH + Duration::new(10, 20),
        UNIX_EPOCH - Duration::new(10, 500),
        UNIX_EPOCH - Duration::new(0, 1),
    ] {
        assert_eq!(roundtrip(&value), value);
    }
}

/// 网络类型的往返与族标记校验。
///
/// `IpAddr` / `SocketAddr` 用单字节族标记（4 / 6），非法标记必须报错。
#[test]
fn networking() {
    for value in [
        IpAddr::V4(Ipv4Addr::new(1, 2, 3, 4)),
        IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::UNSPECIFIED),
    ] {
        assert_eq!(roundtrip(&value), value);
    }

    let v4 = SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 8080);
    assert_eq!(roundtrip(&SocketAddr::V4(v4)), SocketAddr::V4(v4));

    // scope_id / flowinfo 非零，确保这两个字段确实被写出。
    let v6 = SocketAddrV6::new(Ipv6Addr::LOCALHOST, 443, 7, 9);
    assert_eq!(roundtrip(&SocketAddr::V6(v6)), SocketAddr::V6(v6));

    // 标记 5 既不是 V4 也不是 V6。
    assert_eq!(
        ew_ordpack::from_slice::<IpAddr>(&[5]).unwrap_err().kind(),
        ErrorKind::InvalidTag { got: 5, max: 6 }
    );
    assert_eq!(
        ew_ordpack::from_slice::<SocketAddr>(&[5])
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidTag { got: 5, max: 6 }
    );
}

/// 路径与 OS 字符串：`PathBuf` 与 `Path`、`OsString` 与 `OsStr` 的字节必须
/// 完全一致（前者是后者的拥有所有权版本）。
#[test]
fn paths_and_os_strings() {
    let path = PathBuf::from("some/dir/file.txt");
    assert_eq!(roundtrip(&path), path);
    assert_eq!(
        ew_ordpack::to_vec(&path).unwrap(),
        ew_ordpack::to_vec::<Path>(path.as_path()).unwrap()
    );

    let os = OsString::from("hello");
    assert_eq!(roundtrip(&os), os);
    assert_eq!(
        ew_ordpack::to_vec(&os).unwrap(),
        ew_ordpack::to_vec::<OsStr>(os.as_os_str()).unwrap()
    );
}

/// C 字符串：`CString` 与 `CStr` 字节一致，且内部 NUL 必须被拒绝。
///
/// 线上不写结尾 `\0`（`to_bytes` 已去掉），因此长度前缀就是内容长度。
/// 若线上内容里出现 `\0`，`CString::new` 会失败，这里断言该失败被映射为
/// [`ErrorKind::Custom`]。
#[test]
fn c_strings() {
    let cstring = CString::new("hello").unwrap();
    assert_eq!(roundtrip(&cstring), cstring);
    assert_eq!(
        ew_ordpack::to_vec(&cstring).unwrap(),
        ew_ordpack::to_vec::<CStr>(cstring.as_c_str()).unwrap()
    );

    // 线上的 2 字节内容里含内部 NUL，无法构造 CString。
    assert_eq!(
        ew_ordpack::from_slice::<CString>(&[0x02, b'a', 0x00])
            .unwrap_err()
            .kind(),
        ErrorKind::Custom("interior NUL in CString")
    );
}

/// Windows 专有的非 UTF-8 `OsString`（未配对代理项）必须被拒绝编码。
///
/// 该用例只在 Windows 上编译：其它平台难以构造「合法 OsString 但非 UTF-8」的值。
#[cfg(windows)]
#[test]
fn non_utf8_os_string_is_rejected() {
    use std::os::windows::ffi::OsStringExt;

    // 未配对的代理项是合法 OsString，但不是合法 UTF-8。
    let bad = OsString::from_wide(&[0xD800]);
    assert!(bad.to_str().is_none());
    assert_eq!(
        ew_ordpack::to_vec(&bad).unwrap_err().kind(),
        ErrorKind::Unsupported("non-UTF-8 OsStr")
    );

    let bad_path = PathBuf::from(bad);
    assert_eq!(
        ew_ordpack::to_vec(&bad_path).unwrap_err().kind(),
        ErrorKind::Unsupported("non-UTF-8 path")
    );
}

// ---------------------------------------------------------------------------
// 派生类型
// ---------------------------------------------------------------------------

// 派生类型的测试重点不是「字段值」，而是「类型形态」与「类型系统集成」：
//
// * **递归类型**：`enum Tree { Leaf, Node(Vec<Tree>) }`。指纹计算必须能在不展开
//   自身字段的前提下完成（靠 `KIND` 的浅层哈希），否则 `FINGERPRINT` 会无限
//   递归。同时解码的嵌套深度会随层数增长，用来验证 `MAX_DEPTH` 生效。
// * **const 泛型**：`FixedArray<4>` 与 `FixedArray<0>`。后者是边界——数组不占
//   字节，只剩尾部字段，用来确认「零长度数组不写长度前缀」。
// * **类型参数**：派生实现必须为 `T` 自动补上 `Encode` / `Decode<'__de>` 约束，
//   否则 `Generic<Vec<Option<String>>>` 这样的嵌套类型会编译失败。
// * **额外约束**：`#[ordpack(bound = "T: Copy")]` 追加谓词；`#[ordpack(crate =
//   "...")]` 改写 crate 路径。
// * **字段重命名**：只影响诊断信息，字节必须不变（这条断言是「零字段元数据」
//   的直接证据）。
//
// 这些用例共同保证：派生宏在「类型形态的维度」上没有遗漏，而不是只在最简单
// 的具名结构体上正确。

/// 递归枚举：用于验证递归类型的指纹仍可计算、且能正常往返。
#[derive(Encode, Decode, PartialEq, Debug)]
enum Tree {
    /// 叶子变体（无载荷）。
    Leaf,
    /// 内部节点，携带子节点列表。
    Node(Vec<Tree>),
}

/// 递归类型必须能往返，而不需要 `Box`（`Vec` 在这里承担间接层）。
#[test]
fn recursive_enum() {
    let value = Tree::Node(vec![
        Tree::Leaf,
        Tree::Node(vec![Tree::Leaf, Tree::Node(vec![])]),
    ]);
    assert_eq!(roundtrip(&value), value);

    // 递归类型的指纹必须是非零且可计算（KIND 机制避免了无限递归）。
    assert_ne!(Tree::FINGERPRINT, 0);
}

/// 嵌套深度限制：超过 [`ew_ordpack::MAX_DEPTH`] 必须报错，而不是栈溢出。
///
/// 构造 140 层嵌套（每层占 1 层深度：`Vec` + `Option`-less 的枚举载荷），
/// 超过上限 128；再验证 10 层嵌套可以正常解码，确认限制不会过严。
#[test]
fn nesting_limit_is_enforced() {
    /// 构造 `depth` 层嵌套的 `Tree`。
    fn deep(depth: usize) -> Tree {
        if depth == 0 {
            Tree::Leaf
        } else {
            Tree::Node(vec![deep(depth - 1)])
        }
    }

    let bytes = ew_ordpack::to_vec(&deep(140)).unwrap();
    assert_eq!(
        ew_ordpack::from_slice::<Tree>(&bytes).unwrap_err().kind(),
        ErrorKind::NestingLimit
    );

    // 上限之内应能正常解码。
    let bytes = ew_ordpack::to_vec(&deep(10)).unwrap();
    assert!(ew_ordpack::from_slice::<Tree>(&bytes).is_ok());
}

/// 带 const 泛型参数的派生类型。
#[derive(Encode, Decode, PartialEq, Debug)]
struct FixedArray<const N: usize> {
    /// 定长字节数组（线上不写长度）。
    data: [u8; N],
    /// 尾随标记字节。
    tag: u8,
}

/// const 泛型：`N = 4` 与 `N = 0` 都要能正确解码。
///
/// `N = 0` 是边界：数组不占字节，只剩 `tag` 一个字段。
#[test]
fn const_generics() {
    let value = FixedArray::<4> {
        data: [1, 2, 3, 4],
        tag: 9,
    };
    assert_eq!(roundtrip(&value), value);
    assert_eq!(roundtrip(&FixedArray::<0> { data: [], tag: 1 }).tag, 1);
}

/// 带类型参数的派生结构体。
#[derive(Encode, Decode, PartialEq, Debug)]
struct Generic<T> {
    /// 泛型字段。
    value: T,
    /// 固定字段，用于验证泛型与具体类型混排。
    count: u32,
}

/// 泛型结构体：派生出的实现会为 `T` 自动加上 `Encode` / `Decode` 约束。
#[test]
fn generic_struct() {
    let value = Generic {
        value: vec![Some("x".to_string())],
        count: 2,
    };
    assert_eq!(roundtrip(&value), value);
}

/// 通过 `#[ordpack(bound = "...")]` 追加额外约束的结构体。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(bound = "T: Copy")]
struct Bounded<T> {
    /// 泛型字段（额外要求 `Copy`）。
    value: T,
}

/// 通过 `#[ordpack(crate = "...")]` 指定 crate 路径的结构体。
///
/// 用于在 `ew_ordpack` 被重命名引入时仍能生成正确的路径。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(crate = "ew_ordpack")]
struct WithCrate {
    /// 单个字段，便于核对字节。
    value: u8,
}

/// 字段重命名：仅用于诊断信息，不影响字节。
#[derive(Encode, Decode, PartialEq, Debug)]
struct Renamed {
    /// 声明为 `value`，但 `rename` 只改变错误信息里的字段名。
    #[ordpack(rename = "wire_name_is_not_written")]
    value: u32,
}

/// 容器级属性的行为验证：`bound` / `crate` 不影响线格式，`rename` 不产生字节。
///
/// `Renamed { value: 7 }` 的字节是 `01 00 07`（字段数 2 字节 + varint 7），
/// 与没有 `rename` 时完全相同——这条断言正是「零字段元数据」的直接证据。
#[test]
fn attributes() {
    assert_eq!(roundtrip(&Bounded { value: 5u32 }), Bounded { value: 5 });
    assert_eq!(roundtrip(&WithCrate { value: 7 }), WithCrate { value: 7 });

    // 重命名只影响诊断信息，字节不变。
    assert_eq!(
        ew_ordpack::to_vec(&Renamed { value: 7 }).unwrap(),
        vec![1, 0, 7]
    );
}

// ---------------------------------------------------------------------------
// 健壮性
// ---------------------------------------------------------------------------

// 健壮性测试的共同目标：**把不可信输入变成可预期的错误，而不是 panic 或巨量
// 分配**。四类攻击面各有对应用例：
//
// 1. **截断**：在任意位置截断，解码器必须在读到不足时返回 `UnexpectedEof`。
//    这是覆盖率最高的一类测试——它同时覆盖所有长度前缀与所有字段的读取路径。
// 2. **超大长度前缀**：声明 40 亿元素但只给 5 字节输入。防线是
//    `read_seq_len` / `read_bytes` 的「长度 vs 剩余字节」校验，因此不会真的
//    分配 40 亿个元素。
// 3. **字段数不符**：声明 9 个字段但类型只有 2 个。严格模式必须报
//    `FieldCount`，绝不能「尽力解析」。
// 4. **尾随字节**：`from_slice` 要求输入被完整消费，多余字节报
//    `TrailingBytes`；需要允许多条记录串接时改用 `from_slice_prefix`。
//
// 断言方式的选择：截断测试只断言 `is_err()`（不同截断点命中不同检查点），
// 其余测试断言具体 `ErrorKind`，以便错误种类退化时能被发现。

/// 用于截断测试的复合结构体：覆盖多种字段编码。
#[derive(Encode, Decode, PartialEq, Debug)]
struct Complex {
    /// 多字节 varint。
    a: u64,
    /// 长度前缀字符串。
    b: String,
    /// 长度前缀序列。
    c: Vec<u16>,
    /// 带 tag 的可选值。
    d: Option<char>,
    /// 元组（无长度前缀）。
    e: (i8, bool),
}

/// 对编码结果做「逐字节截断」，每个前缀都必须解码失败且不得 panic。
///
/// 这是最重要的健壮性测试：任何长度前缀导致的越界读、任何 `unwrap`、任何
/// 切片越界都会在这里暴露。注意断言的是「失败」而非具体错误种类，因为不同
/// 截断位置命中不同的检查点。
#[test]
fn truncation_sweep_never_panics() {
    let value = Complex {
        a: u64::MAX,
        b: "hello".into(),
        c: vec![1, 2, 3],
        d: Some('x'),
        e: (-1, true),
    };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    for prefix in 0..bytes.len() {
        let result = ew_ordpack::from_slice::<Complex>(&bytes[..prefix]);
        assert!(result.is_err(), "prefix of {prefix} bytes decoded");
    }
}

/// 伪造的超大长度前缀必须被拒绝，且**不进行**巨量内存分配。
///
/// 两个用例：
/// * `Vec<u8>` 声明约 40 亿个元素，远超剩余字节数；
/// * `String` 声明一个放不进 `usize` 的 64 位长度（在 32 位平台会走到
///   `LengthOverflow`，在 64 位平台则先被剩余字节数拦住）。
#[test]
fn oversized_lengths_are_rejected() {
    // 声明的向量长度远超剩余输入。
    let err = ew_ordpack::from_slice::<Vec<u8>>(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);

    // 长度无法放进 usize。
    let err = ew_ordpack::from_slice::<String>(&[
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01,
    ])
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);
}

/// 字段数多于声明时必须拒绝（严格模式不支持「忽略未知尾部字段」）。
///
/// 若允许忽略，旧解码器就会静默丢弃新版本追加的数据，从而掩盖版本不兼容；
/// 需要「跳过未知尾部」的场景应显式使用 `#[ordpack(compat)]`。
#[test]
fn field_count_mismatch_is_rejected() {
    /// 两个字段的结构体。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct Pair {
        /// 第一个字段。
        a: u8,
        /// 第二个字段。
        b: u8,
    }

    // 声明字段数为 9，实际类型只有 2 个字段。
    assert_eq!(
        ew_ordpack::from_slice::<Pair>(&[0x09, 0x00])
            .unwrap_err()
            .kind(),
        ErrorKind::FieldCount {
            got: 9,
            expected: 2
        }
    );
}

/// 尾随字节必须被 `from_slice` 拒绝，而 `from_slice_prefix` 只消费自己的部分。
#[test]
fn trailing_bytes_are_rejected() {
    assert_eq!(
        ew_ordpack::from_slice::<u8>(&[1, 2]).unwrap_err().kind(),
        ErrorKind::TrailingBytes
    );
    let (value, used) = ew_ordpack::from_slice_prefix::<u8>(&[1, 2]).unwrap();
    assert_eq!((value, used), (1, 1));
}

/// `Bytes<T>` 与等价的原生类型必须产生**逐字节相同**的输出。
///
/// 这是「包装类型不改变线格式」的契约：可以在不破坏兼容性的前提下把热路径
/// 字段换成 `Bytes`。
#[test]
fn bulk_and_element_wire_formats_match() {
    assert_eq!(
        ew_ordpack::to_vec(&vec![1u8, 2, 3]).unwrap(),
        ew_ordpack::to_vec(&Bytes(vec![1u8, 2, 3])).unwrap()
    );
    assert_eq!(
        ew_ordpack::to_vec(&[1u8, 2, 3]).unwrap(),
        ew_ordpack::to_vec(&Bytes([1u8, 2, 3])).unwrap()
    );

    // 借用切片同样与 `Bytes<&[u8]>` 一致。
    let slice: &[u8] = &[1, 2, 3];
    assert_eq!(
        ew_ordpack::to_vec(&slice).unwrap(),
        ew_ordpack::to_vec(&Bytes(slice)).unwrap()
    );
}

/// 借用解码是零拷贝：结果的指针必须落在输入缓冲区内部。
///
/// 用指针相等（而不是只比较内容）才能证明「没有额外分配并复制」。
#[test]
fn decode_into_borrowed_slices_is_zero_copy() {
    let bytes = ew_ordpack::to_vec(&"borrowed".to_string()).unwrap();
    let text: &str = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(text, "borrowed");
    assert_eq!(text.as_ptr(), bytes[1..].as_ptr());
}

// ---------------------------------------------------------------------------
// 编码路径一致性：`to_vec`、`to_slice` 与 `encoded_len`
// ---------------------------------------------------------------------------

/// 自定义编解码器：把 `u32` 写成固定 4 字节小端（而非 varint）。
///
/// 供 `#[ordpack(with = "raw_u32")]` 使用，验证自定义长度与原生的差异不会
/// 破坏其余字段的编解码。
mod raw_u32 {
    use ew_ordpack::{Decoder, Encoder, Error, Reader, Writer};

    /// 把 `u32` 写成 4 字节小端原始字节。
    pub fn encode<W: Writer>(value: &u32, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_raw(&value.to_le_bytes())
    }

    /// 读取 4 字节小端并还原 `u32`。
    pub fn decode<'de, R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<u32, Error> {
        let bytes = decoder.read_raw(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
}

/// 使用自定义编解码器的结构体。
#[derive(Encode, Decode, PartialEq, Debug)]
struct WithCustom {
    /// 采用 `raw_u32`（固定 4 字节），因此整个类型的 `encoded_len` 不可预计算。
    #[ordpack(with = "raw_u32")]
    value: u32,
}

/// 使用 `compat` 长度前缀模式的结构体（允许旧版本跳过尾部字段）。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct CompatRecord {
    /// 固定字段。
    id: u64,
    /// 长度前缀字符串。
    name: String,
    /// 后追加的字段，旧数据缺失时取默认值。
    #[ordpack(default)]
    score: u32,
}

/// `encoded_len` 必须是**精确**长度，而不是上界。
///
/// `to_vec` 用它预分配、`unchecked` 路径用它做安全性依据，因此精确性很关键。
/// 这里对一大票类型逐一比较 `encoded_len()` 与实际字节数。
#[test]
fn encoded_len_is_exact() {
    // 对每个值：编码后比较 `encoded_len()` 与字节数。
    macro_rules! check {
        ($($value:expr),* $(,)?) => {$(
            {
                let value = $value;
                let bytes = ew_ordpack::to_vec(&value).unwrap();
                assert_eq!(
                    value.encoded_len(),
                    Some(bytes.len()),
                    "encoded_len mismatch for {}",
                    stringify!($value)
                );
            }
        )*};
    }

    check!(
        0u8,
        u64::MAX,
        i64::MIN,
        1.5f64,
        true,
        '🦀',
        String::new(),
        "hello".to_string(),
        vec![1u8, 2, 3],
        vec![Some(1u32), None],
        Bytes(vec![1u8, 2, 3]),
        [1u8, 2, 3],
        (1u8, 2u16, "x".to_string()),
        Some(300u32),
        Ok::<u8, String>(1),
        Err::<u8, String>("e".into()),
        Complex {
            a: 1,
            b: "x".into(),
            c: vec![1],
            d: Some('y'),
            e: (1, false),
        },
        CompatRecord {
            id: 1,
            name: "n".into(),
            score: 2,
        },
        {
            let mut map = BTreeMap::new();
            map.insert("k".to_string(), 1u64);
            map
        },
    );

    // `with` 字段的长度无法预计算，必须返回 `None`（而不是错误的上界）。
    assert!(WithCustom { value: 7 }.encoded_len().is_none());
}

/// `to_vec` 与 `to_slice` 必须产生完全相同的字节与长度。
///
/// 两条路径共用 `Encode::encode`，但写入目标不同（`Vec` 会扩容、切片会做边界
/// 检查），因此需要这条一致性测试防止两者行为分叉。
#[test]
fn to_vec_and_to_slice_agree() {
    // 对每个值：`to_slice` 的字节与长度都要等于 `to_vec` 的结果。
    macro_rules! check {
        ($($value:expr),* $(,)?) => {$(
            {
                let value = $value;
                let bytes = ew_ordpack::to_vec(&value).unwrap();
                let mut buf = vec![0u8; bytes.len()];
                let used = ew_ordpack::to_slice(&value, &mut buf).unwrap();
                assert_eq!(used, bytes.len(), "used mismatch for {}", stringify!($value));
                assert_eq!(buf, bytes, "bytes mismatch for {}", stringify!($value));
            }
        )*};
    }

    check!(
        0u8,
        u64::MAX,
        "hello".to_string(),
        vec![1u8, 2, 3],
        Bytes(vec![1u8, 2, 3]),
        [1u8, 2, 3],
        (1u8, "x".to_string()),
        Some(300u32),
        Complex {
            a: 1,
            b: "x".into(),
            c: vec![1],
            d: Some('y'),
            e: (1, false),
        },
        CompatRecord {
            id: 1,
            name: "n".into(),
            score: 2,
        },
        WithCustom { value: 7 },
    );
}
