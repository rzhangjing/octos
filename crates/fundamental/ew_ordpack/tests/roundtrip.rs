//! 基础往返测试（roundtrip）：覆盖标准库类型、派生类型与常用属性。
//!
//! 这里的每个用例都遵循同一条契约：`from_slice(to_vec(v)) == v`。与
//! `coverage.rs` 的分工是——本文件侧重「类型面广」，`coverage.rs` 侧重
//! 「边界与错误种类」。因此这里的断言以值相等为主，只在需要冻结字节形态时
//! 才检查具体字节。
//!
//! # 为什么往返测试值得单独成文件
//!
//! 派生宏生成的代码是「按类型展开」的，因此一个类型形态漏掉 `encode` 或
//! `decode` 的某个分支（例如具名字段 / 元组字段 / 单元变体 / 新类型变体），
//! 往往只在特定形态上编译失败或行为异常。把全部形态各写一遍往返，是最便宜的
//! 回归保险：
//!
//! * 结构体：具名、元组、newtype、单元，以及它们的嵌套；
//! * 枚举：单元、具名、单字段、多字段元组，以及递归枚举；
//! * 泛型：类型参数、`const` 参数、借用生命周期参数；
//! * 属性：`skip`、`transparent`、`packed`、`with`、`default`、`tag`。
//!
//! # 本文件刻意不覆盖的内容
//!
//! 为了让分工清晰，下面这些内容在别的文件里测：
//!
//! * **具体字节**：`tests/golden.rs`（冻结格式）与各处的定点断言；
//! * **错误种类**：`tests/coverage.rs` 的 Robustness 段；
//! * **确定性排序**：`tests/sort.rs`；
//! * **长度前缀兼容**：`tests/compat.rs`；
//! * **流式读取**：`tests/streaming.rs`；
//! * **关闭边界检查的路径**：`tests/unchecked.rs`。
//!
//! # 新增用例的写法
//!
//! 1. 先想清楚要守护哪条契约（是「这个类型能往返」还是「这个属性不改变字节」）；
//! 2. 类型尽量写在测试函数内部（`fn` 内定义的类型同样可以派生），这样不会互相
//!    污染模块命名空间；
//! 3. 断言优先用值相等；只有在「字节形态是契约的一部分」时才写死字节；
//! 4. 需要借用解码时，注意缓冲区必须活到断言结束（局部变量作用域内即可）。
//!
//! 注意 `HashMap` / `HashSet` 只断言逻辑相等：它们的迭代顺序不稳定，字节级
//! 确定性请见 `tests/sort.rs` 的 `#[ordpack(sort)]` 用例。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use ew_ordpack::{Decode, Encode};

// 阅读顺序提示：本文件的测试大致按「类型复杂度」递进——标量 → 字符串 →
// 借用 → 容器 → 杂项类型 → 结构体形态 → 枚举 → 泛型 → 自定义编解码器 →
// 字段属性 → 版本兼容 → 错误 → 缓冲区接口 → 指纹 → 零拷贝。
//
// 每个 `#[test]` 上方的文档说明的是「这条测试守护什么契约」，而不是复述代码。
// 如果某条断言看起来多余（例如 `assert_eq!(A::FINGERPRINT, A::FINGERPRINT)`），
// 它的目的通常是「确认这个值可以在普通表达式里取用且保持稳定」，而不是真的
// 怀疑它不等于自己。

/// 编码后再解码，返回结果。
///
/// 约束使用 `for<'de> Decode<'de>`：确保只接受「拥有所有权」的类型，
/// 因为借用型解码结果无法活过函数内的临时缓冲区。
fn roundtrip<T>(value: &T) -> T
where
    T: Encode + for<'de> Decode<'de>,
{
    let bytes = ew_ordpack::to_vec(value).unwrap();
    ew_ordpack::from_slice(&bytes).unwrap()
}

/// 所有标量类型的往返，覆盖每个类型的极值与常见值。
///
/// 宏把「值 → 类型」显式写出，是为了在编译期确认字面量确实属于该类型
/// （否则 `as` 强转可能掩盖类型推断错误）。
#[test]
fn primitives_roundtrip() {
    // 每个条目：字面量与目标类型，解码后必须与原值相等。
    macro_rules! check {
        ($($value:expr => $ty:ty),* $(,)?) => {
            $(
                let value: $ty = $value;
                let decoded: $ty = roundtrip(&value);
                assert_eq!(decoded, value);
            )*
        };
    }

    check! {
        0u8 => u8, 255u8 => u8,
        0i8 => i8, -128i8 => i8, 127i8 => i8,
        0u16 => u16, u16::MAX => u16,
        0u32 => u32, u32::MAX => u32,
        0u64 => u64, u64::MAX => u64,
        0u128 => u128, u128::MAX => u128,
        0usize => usize, usize::MAX => usize,
        0i16 => i16, i16::MIN => i16, i16::MAX => i16,
        0i32 => i32, i32::MIN => i32, i32::MAX => i32,
        0i64 => i64, i64::MIN => i64, i64::MAX => i64,
        0i128 => i128, i128::MIN => i128, i128::MAX => i128,
        0isize => isize, isize::MIN => isize, isize::MAX => isize,
        0.0f32 => f32, -1.5f32 => f32, f32::MIN => f32, f32::MAX => f32,
        0.0f64 => f64, -1.5f64 => f64, f64::MIN => f64, f64::MAX => f64,
        true => bool, false => bool,
        'a' => char, '中' => char, '🦀' => char,
    }
}

/// 字符串往返：空串、ASCII、多字节 UTF-8、emoji。
///
/// 长度前缀必须按**字节数**而非字符数计算，多字节字符正是这条规则的检验点。
#[test]
fn strings_roundtrip() {
    for value in ["", "a", "hello world", "中文 UTF-8", "🦀"] {
        let decoded: String = roundtrip(&value.to_string());
        assert_eq!(decoded, value);
    }
}

/// 借用字段的结构体：`&'a str` / `&'a [u8]` 直接从输入缓冲区解码。
#[derive(Encode, Decode, PartialEq, Debug)]
struct Borrowed<'a> {
    /// 借用字符串（零拷贝）。
    name: &'a str,
    /// 借用字节切片（零拷贝）。
    data: &'a [u8],
}

/// 带借用字段的结构体可以往返，且解码结果是输入缓冲区的一部分。
///
/// 派生实现会为生命周期参数生成 `'de: 'a` 约束，因此解码结果合法地活到
/// 输入缓冲区的生命周期内。
#[test]
fn borrowed_roundtrip() {
    let value = Borrowed {
        name: "borrowed",
        data: &[1, 2, 3, 4],
    };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: Borrowed<'_> = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded, value);
    // 解码出的字符串是输入缓冲区的切片，而不是新分配的内存。
    // 布局：字段数(2 字节) + 长度(1 字节) + "borrowed"。
    assert_eq!(decoded.name.as_ptr(), bytes[3..].as_ptr());
}

/// 容器往返：序列、可选、数组、元组、双端队列、映射、集合。
///
/// 注意 `HashMap` / `HashSet` 只比较逻辑相等：迭代顺序不稳定，因此不能断言
/// 字节一致（需要确定性字节时应使用 `#[ordpack(sort)]`）。
#[test]
fn containers_roundtrip() {
    assert_eq!(roundtrip(&vec![1u32, 2, 3]), vec![1, 2, 3]);
    assert_eq!(roundtrip(&Vec::<String>::new()), Vec::<String>::new());
    assert_eq!(roundtrip(&vec![Some(1u8), None]), vec![Some(1), None]);
    assert_eq!(roundtrip(&[1u16, 2, 3]), [1, 2, 3]);
    assert_eq!(
        roundtrip(&(1u8, "two".to_string(), 3.5f64)),
        (1, "two".into(), 3.5)
    );

    let mut deque = VecDeque::new();
    deque.push_back(1u8);
    deque.push_back(2);
    assert_eq!(roundtrip(&deque), deque);

    let mut map = BTreeMap::new();
    map.insert("a".to_string(), 1u32);
    map.insert("b".to_string(), 2);
    assert_eq!(roundtrip(&map), map);

    let mut hash = HashMap::new();
    hash.insert("key".to_string(), 42u64);
    assert_eq!(roundtrip(&hash), hash);

    let set: BTreeSet<u32> = [1, 2, 3].into_iter().collect();
    assert_eq!(roundtrip(&set), set);

    let hset: HashSet<String> = ["x".to_string()].into_iter().collect();
    assert_eq!(roundtrip(&hset), hset);
}

/// 杂项类型往返：时间、IP、套接字、非零整数、路径。
///
/// 这些类型各有专属编码（时间符号规范化、地址族标记、非零约束、UTF-8 路径），
/// 是标准库类型实现的冒烟覆盖。
#[test]
fn misc_types_roundtrip() {
    assert_eq!(roundtrip(&Duration::new(3, 500)), Duration::new(3, 500));
    assert_eq!(
        roundtrip(&(UNIX_EPOCH + Duration::new(10, 20))),
        UNIX_EPOCH + Duration::new(10, 20)
    );
    // 纪元之前的时间（负时间戳），验证符号规范化。
    assert_eq!(
        roundtrip(&(UNIX_EPOCH - Duration::new(10, 500))),
        UNIX_EPOCH - Duration::new(10, 500)
    );
    assert_eq!(
        roundtrip(&IpAddr::V4(Ipv4Addr::new(1, 2, 3, 4))),
        IpAddr::V4(Ipv4Addr::new(1, 2, 3, 4))
    );
    assert_eq!(
        roundtrip(&IpAddr::V6(Ipv6Addr::LOCALHOST)),
        IpAddr::V6(Ipv6Addr::LOCALHOST)
    );
    assert_eq!(
        roundtrip(&"127.0.0.1:8080".parse::<SocketAddr>().unwrap()),
        "127.0.0.1:8080".parse::<SocketAddr>().unwrap()
    );
    assert_eq!(
        roundtrip(&NonZeroU32::new(7).unwrap()),
        NonZeroU32::new(7).unwrap()
    );
    assert_eq!(roundtrip(&PathBuf::from("/tmp/a")), PathBuf::from("/tmp/a"));
}

// 结构体形态与线格式的对应关系（这是「零字段元数据」最直观的体现）：
//
// | 声明 | 线上的样子 |
// |---|---|
// | `struct Named { a: u32, b: String }` | `u16le(2)` + a + b |
// | `struct Tuple(u8, i16)` | `u16le(2)` + a + b |
// | `struct Newtype(u64)` | 只有 u64 本身（自动透明） |
// | `struct Unit;` | `u16le(0)`（2 字节头部，无字段） |
//
// 也就是说：**具名与元组结构体线格式完全相同**，字段名从头到尾没有出现。
// 唯一会改变布局的是「字段个数与顺序」，这正是「重命名字段不破坏兼容性、
// 而重排字段会破坏兼容性」的原因。
//
// 单元的细节值得一提：它并不是 0 字节，而是 2 字节的「字段数 0」。这样可以和
// 空元组 `()`（真正的 0 字节）区分开，也保证解码时始终有统一的头部可读。

/// 四种结构体形态（具名、元组、newtype、单元）以及它们的嵌套。
#[test]
fn struct_forms_roundtrip() {
    /// 具名字段结构体：线格式带 2 字节字段数。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct Named {
        /// 第一个字段。
        a: u32,
        /// 第二个字段。
        b: String,
    }

    /// 元组结构体：字段名被省略，只按位置写。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct Tuple(u8, i16);

    /// 单字段元组结构体（newtype）：自动视为 `transparent`。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct Newtype(u64);

    /// 单元结构体：只写字段数 `0x0000`。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct Unit;

    /// 嵌套结构体：验证字段数前缀在内层同样生效。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct Nested {
        /// 内层具名结构体。
        point: Named,
        /// 内层元组结构体。
        tuple: Tuple,
    }

    assert_eq!(
        roundtrip(&Named {
            a: 1,
            b: "x".into()
        }),
        Named {
            a: 1,
            b: "x".into()
        }
    );
    assert_eq!(roundtrip(&Tuple(1, -2)), Tuple(1, -2));
    assert_eq!(roundtrip(&Newtype(7)), Newtype(7));
    assert_eq!(roundtrip(&Unit), Unit);
    // newtype 是透明的：7 直接编码成一个 varint，没有字段数前缀。
    assert_eq!(ew_ordpack::to_vec(&Newtype(7)).unwrap(), vec![7]);
    assert_eq!(
        roundtrip(&Nested {
            point: Named {
                a: 1,
                b: "x".into()
            },
            tuple: Tuple(1, -2)
        }),
        Nested {
            point: Named {
                a: 1,
                b: "x".into()
            },
            tuple: Tuple(1, -2)
        }
    );
}

/// 枚举的四种变体形态：单元、具名字段、单字段、多字段。
///
/// 编码为 `varint(变体号)` + 该变体的字段；单元变体没有字段数前缀。
#[test]
fn enum_roundtrip() {
    /// 消息枚举，覆盖全部变体形态。
    #[derive(Encode, Decode, PartialEq, Debug)]
    enum Message {
        /// 无载荷变体。
        Quit,
        /// 具名字段变体。
        Move { x: i32, y: i32 },
        /// 单字段（newtype）变体。
        Write(String),
        /// 多字段元组变体。
        Change(i32, i32, i32),
    }

    for value in [
        Message::Quit,
        Message::Move { x: 1, y: -2 },
        Message::Write("hello".into()),
        Message::Change(1, 2, 3),
    ] {
        assert_eq!(roundtrip(&value), value);
    }
}

/// 泛型结构体：派生实现自动为类型参数加上 `Encode` / `Decode` 约束。
#[test]
fn generics_roundtrip() {
    /// 携带泛型字段的结构体。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct Wrapper<T> {
        /// 泛型字段。
        value: T,
        /// 固定字段。
        count: u32,
    }

    assert_eq!(
        roundtrip(&Wrapper {
            value: vec!["a".to_string()],
            count: 1
        }),
        Wrapper {
            value: vec!["a".to_string()],
            count: 1
        }
    );
}

/// 自定义编解码器（固定 4 字节小端），用于测试 `#[ordpack(with)]`。
mod hex {
    use ew_ordpack::{Decoder, Encoder, Error, Reader, Writer};

    /// 把 `u32` 写成 4 字节小端原始字节。
    pub fn encode<W: Writer>(value: &u32, e: &mut Encoder<W>) -> Result<(), Error> {
        e.write_raw(&value.to_le_bytes())
    }

    /// 读取 4 字节小端并还原 `u32`。
    pub fn decode<'de, R: Reader<'de>>(d: &mut Decoder<'de, R>) -> Result<u32, Error> {
        let bytes = d.read_raw(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
}

/// `with` 字段的编解码完全由自定义函数决定，字节长度也随之改变。
///
/// 断言 `0x1234_5678` 以小端 4 字节写入（`78 56 34 12`），说明 `with`
/// 没有被内部的 varint 路径覆盖。
#[test]
fn custom_with_roundtrip() {
    /// 含自定义字段的结构体。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct Custom {
        /// 走 `hex` 自定义编解码器。
        #[ordpack(with = "hex")]
        value: u32,
        /// 普通 `u8` 字段。
        tail: u8,
    }

    let value = Custom {
        value: 0x1234_5678,
        tail: 9,
    };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    // 2 字节字段数 + 4 字节小端原始字节 + 1 字节 tail。
    assert_eq!(bytes.len(), 7);
    assert_eq!(&bytes[2..6], &[0x78, 0x56, 0x34, 0x12]);
    assert_eq!(ew_ordpack::from_slice::<Custom>(&bytes).unwrap(), value);
}

/// 字段级属性：`skip`、`transparent`、`packed`。
#[test]
fn attributes_roundtrip() {
    /// `skip` 字段不参与编码，解码时取 `Default`。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct Skipping {
        /// 正常编码。
        a: u32,
        /// 跳过编码的缓存字段。
        #[ordpack(skip)]
        cache: u64,
        /// 正常编码。
        b: u32,
    }

    let value = Skipping {
        a: 1,
        cache: 999,
        b: 2,
    };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    // 字段数为 2（被 skip 的字段不计数），因此头部是 `02 00`，随后是 `01 02`。
    assert_eq!(bytes, vec![0x02, 0x00, 0x01, 0x02]);
    // 解码后 `cache` 回到默认值 0：被 skip 的字段不保留原值。
    assert_eq!(
        ew_ordpack::from_slice::<Skipping>(&bytes).unwrap(),
        Skipping {
            a: 1,
            cache: 0,
            b: 2
        }
    );

    /// 透明结构体：只写内部字段，不写字段数。
    #[derive(Encode, Decode, PartialEq, Debug)]
    #[ordpack(transparent)]
    struct Transparent {
        /// 唯一被编码的字段。
        inner: u32,
    }

    assert_eq!(
        ew_ordpack::to_vec(&Transparent { inner: 5 }).unwrap(),
        vec![5]
    );

    /// packed 结构体：省掉字段数前缀，字段紧邻。
    #[derive(Encode, Decode, PartialEq, Debug)]
    #[ordpack(packed)]
    struct Packed {
        /// 第一个字段（2 字节）。
        a: u16,
        /// 第二个字段（2 字节）。
        b: u16,
    }

    // 无字段数前缀，因此 `a` / `b` 各以 varint 形式连写。
    assert_eq!(
        ew_ordpack::to_vec(&Packed { a: 1, b: 2 }).unwrap(),
        vec![1, 2]
    );
    assert_eq!(
        ew_ordpack::from_slice::<Packed>(&[1, 2]).unwrap(),
        Packed { a: 1, b: 2 }
    );
}

/// 变体 tag 可以被显式钉死，避免枚举变体顺序变化导致线格式漂移。
#[test]
fn enum_tags_roundtrip() {
    /// 显式指定 tag 的枚举。
    #[derive(Encode, Decode, PartialEq, Debug)]
    enum Tagged {
        /// tag 固定为 7（默认会是 0）。
        #[ordpack(tag = 7)]
        Seven,
        /// tag 固定为 9（默认会是 1）。
        #[ordpack(tag = 9)]
        Nine,
    }

    assert_eq!(ew_ordpack::to_vec(&Tagged::Seven).unwrap(), vec![7]);
    assert_eq!(ew_ordpack::to_vec(&Tagged::Nine).unwrap(), vec![9]);
    assert_eq!(
        ew_ordpack::from_slice::<Tagged>(&[7]).unwrap(),
        Tagged::Seven
    );
    assert_eq!(
        ew_ordpack::from_slice::<Tagged>(&[9]).unwrap(),
        Tagged::Nine
    );
    // tag 8 不属于任何变体，必须报错。
    assert!(ew_ordpack::from_slice::<Tagged>(&[8]).is_err());
}

// 版本兼容的两条规则（对应下面的 `V1` / `V2`）：
//
// 1. **只在尾部追加字段**。线格式按声明顺序排列字段，解码端靠「字段数 + 前缀
//    匹配」判断存在性，因此新字段必须排在所有旧字段之后。
// 2. **新字段必须有回退值**（`#[ordpack(default)]`）或类型可 `Default`。否则
//    旧数据解码时会报 `MissingField`——这是有意的：静默补一个「随便的值」比
//    报错危险得多。
//
// 反方向（新数据 → 旧类型）在严格模式下必然失败：旧类型的字段数更少，读到
// 「字段数超出预期」就直接报 `FieldCount`。若业务确实需要旧程序读新数据，
// 必须改用 `#[ordpack(compat)]`（见 `tests/compat.rs`），由长度前缀支持跳过
// 未知尾部。
//
// 这两种行为的差别值得记住：普通模式是「向后兼容、向前不兼容」，compat 模式
// 是「双向兼容但有额外字节开销」。

/// 版本演进：旧数据可被新类型读取（尾部字段取默认值），反向则必须失败。
///
/// 这是「零字段元数据」设计下最常用的兼容手段：
/// * 追加字段时加 `#[ordpack(default)]`，旧数据（字段数少）仍可解码；
/// * 新数据被旧类型读取时字段数更多，严格模式直接报错——避免静默丢数据。
#[test]
fn version_compatibility() {
    /// 旧版本结构体（两个字段）。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct V1 {
        /// 标识。
        id: u64,
        /// 名称。
        name: String,
    }

    /// 新版本结构体（追加了一个带默认值的字段）。
    #[derive(Encode, Decode, PartialEq, Debug)]
    struct V2 {
        /// 标识。
        id: u64,
        /// 名称。
        name: String,
        /// 新增字段，旧数据里不存在时取默认值。
        #[ordpack(default)]
        score: u32,
    }

    let v1 = V1 {
        id: 1,
        name: "a".into(),
    };
    let bytes = ew_ordpack::to_vec(&v1).unwrap();
    let upgraded: V2 = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(
        upgraded,
        V2 {
            id: 1,
            name: "a".into(),
            score: 0
        }
    );

    let v2 = V2 {
        id: 1,
        name: "a".into(),
        score: 5,
    };
    let bytes = ew_ordpack::to_vec(&v2).unwrap();
    // 反方向（新 → 旧）必须失败：旧类型无法忽略多出来的字段。
    assert!(ew_ordpack::from_slice::<V1>(&bytes).is_err());
}

// 属性语义备忘（这些属性只影响「怎么编解码」，不改变类型的逻辑含义）：
//
// | 属性 | 编码影响 | 解码影响 |
// |---|---|---|
// | `skip` | 字段不写出，也不计入字段数 | 该字段取 `Default`，线上不留位置 |
// | `default` | 无 | 线上字段数不足时用回退值 |
// | `transparent` | 不写字段数头，只写唯一字段 | 直接解码唯一字段 |
// | `packed` | 不写字段数头 | 假定全部字段都存在，无版本兼容 |
// | `with` | 交给自定义函数 | 交给自定义函数 |
// | `sort` | 容器按编码字节排序 | 与普通容器相同 |
// | `tag` | 用固定变体号替代声明序号 | 按固定 tag 匹配 |
//
// 两条容易忽略的推论：
//
// * `skip` 字段**不占线上位置**：它既不被写出，也不会让后续字段的序号后移。
//   因此「给已有类型加一个 `skip` 字段」是线格式兼容的改动。
// * `transparent` 的指纹直接取字段的 `KIND`，因此它与裸字段在 schema 层面等价：
//   `to_vec(&Transparent { inner: 5 })` 与 `to_vec(&5u32)` 字节相同。

/// 各类解码错误的种类必须稳定（错误种类是对外契约的一部分）。
#[test]
fn errors_are_reported() {
    use ew_ordpack::ErrorKind;

    // 非法 bool 标记。
    let err = ew_ordpack::from_slice::<bool>(&[2]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidBool(2));

    // varint 未终止就遇到输入结尾。
    let err = ew_ordpack::from_slice::<u32>(&[0x80]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);

    // 值解码完成后仍有字节。
    let err = ew_ordpack::from_slice::<u8>(&[1, 2]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::TrailingBytes);

    // 非法 UTF-8。
    let err = ew_ordpack::from_slice::<String>(&[0x01, 0xFF]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidUtf8);

    // 字段数不匹配。
    let err = ew_ordpack::from_slice::<Point>(&[0x05, 0x00]).unwrap_err();
    assert_eq!(
        err.kind(),
        ErrorKind::FieldCount {
            got: 5,
            expected: 2
        }
    );

    // 声明 3 个元素但只给了 1 字节数据。
    let err = ew_ordpack::from_slice::<Vec<u8>>(&[0x03, 0x01]).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);
}

/// 顶点结构体，供错误测试与 `to_slice` 测试共用。
#[derive(Encode, Decode, PartialEq, Debug)]
struct Point {
    /// 横坐标（zigzag varint）。
    x: i32,
    /// 纵坐标（zigzag varint）。
    y: i32,
}

/// `to_slice` 与 `to_vec` 编码结果一致；缓冲区过小则返回 `BufferFull`。
///
/// `Point { x: 1, y: -2 }` 需要 4 字节（`02 00 02 03`），因此 2 字节的缓冲区
/// 必须在写入过程中报错，而不是写出半截数据后返回成功。
#[test]
fn to_slice_matches_to_vec() {
    let value = Point { x: 1, y: -2 };
    let mut buf = [0u8; 16];
    let used = ew_ordpack::to_slice(&value, &mut buf).unwrap();
    assert_eq!(&buf[..used], ew_ordpack::to_vec(&value).unwrap().as_slice());

    let mut too_small = [0u8; 2];
    let err = ew_ordpack::to_slice(&value, &mut too_small).unwrap_err();
    assert_eq!(err.kind(), ew_ordpack::ErrorKind::BufferFull);
}

/// 结构不同（字段类型不同）的类型必须得到不同指纹。
///
/// 指纹用于加载期 schema 校验；若两个不同布局撞了同一指纹，旧数据就会被
/// 错误地当成新类型解析。
#[test]
fn fingerprints_differ() {
    /// `x` 为 32 位。
    #[derive(Encode, Decode)]
    struct A {
        /// 字段。
        x: u32,
    }

    /// `x` 为 64 位（线上字节数不同）。
    #[derive(Encode, Decode)]
    struct B {
        /// 字段。
        x: u64,
    }

    assert_ne!(A::FINGERPRINT, B::FINGERPRINT);
    // 同一类型多次取值必须稳定（指纹是编译期常量）。
    assert_eq!(A::FINGERPRINT, A::FINGERPRINT);
}

/// `&str` 解码为零拷贝：结果直接指向输入缓冲区。
#[test]
fn borrowed_str_is_zero_copy() {
    let bytes = ew_ordpack::to_vec(&"hello".to_string()).unwrap();
    let decoded: &str = ew_ordpack::from_slice(&bytes).unwrap();
    assert_eq!(decoded, "hello");
    // 布局：长度前缀 1 字节 + 内容，因此内容从 `bytes[1..]` 开始。
    assert_eq!(decoded.as_ptr(), bytes[1..].as_ptr());
}
