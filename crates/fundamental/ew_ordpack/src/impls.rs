//! 标准库类型（以及 `core` / `alloc` 中的类型）的 `Encode` / `Decode` 实现。
//!
//! 本模块集中定义 v1 线格式对「非派生类型」的具体映射规则。派生代码只处理
//! 结构体与枚举的骨架，字段值最终都会落到这里的实现上，因此本文件的编码方式
//! 就是整个线格式的权威定义。
//!
//! 两条贯穿全文件的不变量：
//!
//! 1. **长度前缀先行**：所有变长容器（字符串、切片、`Vec`、映射……）都先写
//!    `varint(len)`，再写元素。解码时先用长度与剩余字节数比对，避免按不可信
//!    长度预分配内存。
//! 2. **不写类型信息**：`Option` 的 tag、`IpAddr` 的 4/6 标记等是线格式的一
//!    部分（对端需要它才能解析），但没有任何字段名 / 字段 id。
//!
//! # 逐类型线格式一览
//!
//! 下表是本模块所有实现的权威摘要；括号中的「边界」列写的是解码侧必须执行的
//! 校验，缺少任何一条都会让损坏数据被当成合法值。
//!
//! | 类型 | 线格式 | 解码边界 |
//! |---|---|---|
//! | `()` | 0 字节 | 无 |
//! | `bool` | 1 字节 `0x00` / `0x01` | 其它值报 `InvalidBool` |
//! | `u8` / `i8` | 1 字节原始位模式 | 无 |
//! | `u16` / `u32` / `u64` / `usize` | LEB128 varint | 超出目标宽度报 `VarintOverflow` |
//! | `u128` | 128 位 LEB128（≤19 字节） | 第 126 位之后只允许 2 位数据 |
//! | `i16`..`i64` / `isize` | zigzag + varint | 同上 |
//! | `i128` | 128 位 zigzag varint | 同上 |
//! | `f32` / `f64` | 小端 IEEE-754 位模式（4 / 8 字节） | 不做数值校验，可逐位往返 |
//! | `char` | varint 标量值 | 非标量值（含代理区）报 `InvalidChar` |
//! | `&T` / `&mut T` | 与 `T` 完全相同 | 无 |
//! | `str` / `String` | `varint(len)` + UTF-8 | 非法 UTF-8 报 `InvalidUtf8` |
//! | `&[u8]` | `varint(len)` + 字节 | 长度超过剩余输入报 `UnexpectedEof` |
//! | `[T]` / `Vec<T>` / `VecDeque<T>` / `LinkedList<T>` | `varint(len)` + 元素 | 长度按最小元素字节数校验 |
//! | `BinaryHeap<T>` | 同序列，但顺序不稳定 | 同上 |
//! | `[T; N]` | 仅 N 个元素（无长度前缀） | 长度由类型决定 |
//! | `BTreeMap` / `BTreeSet` | `varint(len)` + 升序元素 | 重复键后者覆盖 |
//! | `HashMap` / `HashSet` | `varint(len)` + 迭代顺序元素 | 顺序不稳定 |
//! | `Option<T>` | `0x00`，或 `0x01` + `T` | tag 非 0/1 报 `InvalidTag` |
//! | `Result<T, E>` | `0x00` + `Ok`，或 `0x01` + `Err` | 同上 |
//! | 元组（1～12 元） | 各元素顺序拼接，无个数前缀 | 元数由类型决定 |
//! | `Box` / `Rc` / `Arc` / `Cow` | 透明（与内部值相同） | 无 |
//! | `PhantomData<T>` | 0 字节 | 无 |
//! | `Wrapping` / `Reverse` / `Cell` / `RefCell` | 透明 | 无 |
//! | `Mutex` / `RwLock` | 加锁后透明 | 锁中毒报 `Custom` |
//! | `NonZero*` | 与内部整数相同 | 零值报 `NonZero` |
//! | `Duration` | `varint(秒)` + `varint(纳秒)` | 纳秒 ≥ 1e9 报 `Custom` |
//! | `SystemTime` | `zigzag(秒)` + `varint(纳秒)` | 溢出报 `Custom` |
//! | `IpAddr` | `4` + 4 字节，或 `6` + 16 字节 | 其它族标记报 `InvalidTag` |
//! | `SocketAddr` | 族标记 + IP + `varint` 端口（v6 另有 flowinfo / scope id） | 宽度溢出报 `VarintOverflow` |
//! | `Path` / `PathBuf` / `OsStr` / `OsString` | UTF-8 字符串 | 非 UTF-8 内容拒绝编码 |
//! | `CStr` / `CString` | `varint(len)` + 不含结尾 NUL 的字节 | 内部 NUL 报 `Custom` |
//! | `Bytes<Vec<u8>>` / `Bytes<&[u8]>` / `Bytes<Box<[u8]>>` | 同 `Vec<u8>`（批量 memcpy） | 长度校验同序列 |
//! | `Bytes<[u8; N]>` | 仅 N 字节（无长度前缀） | 长度由类型决定 |
//!
//! # 解码侧的统一防护
//!
//! 本模块的每个 `decode` 都只通过 [`Decoder`] 的辅助方法读数据，因此自动获得
//! 下列防护。这也是「不要绕开 `Decoder` 直接读 reader」的原因：
//!
//! * **长度 vs 剩余字节**：`read_bytes` / `read_seq_len` 先比较再读，避免
//!   `Vec::with_capacity(40 亿)` 这类内存耗尽；
//! * **嵌套深度**：容器 / 数组 / `Option` 的解码都成对调用 `enter` / `leave`，
//!   超过 [`crate::MAX_DEPTH`] 立即报错；
//! * **整数范围**：所有窄化转换都用 `try_from`，溢出即报 `VarintOverflow`；
//! * **错误定位**：所有错误都带上当前字节偏移，便于定位损坏的数据文件；
//! * **类型不变量**：`NonZero*`、`char`、`CString`、`Duration` 在解码时重新
//!   校验，绝不依赖「编码器不会产生非法值」这一假设。
//!
//! # 维护指南
//!
//! 新增一个标准库类型的支持时，按下面的清单逐项确认：
//!
//! 1. **feature 门控**：`core` 类型无门控；用到 `alloc` 容器（`Vec`、`String`、
//!    `Box`、`Rc`、`Arc`、`Cow`、`BTreeMap`…）的加 `#[cfg(feature = "alloc")]`；
//!    用到 `std` 独有类型（哈希容器、`Path`、`OsStr`、`CStr`、锁、`SystemTime`）
//!    的加 `#[cfg(feature = "std")]`。漏掉门控会让 `no_std` 构建直接编译失败。
//! 2. **KIND 与 FINGERPRINT**：容器 / 包装类型必须把内部类型的 `KIND` 混入
//!    自己的 `KIND`、把内部类型的 `FINGERPRINT` 混入自己的 `FINGERPRINT`；
//!    透明类型（`&T`、`Box<T>`、`Cow`、`Wrapping`、`Reverse`）直接转发，
//!    以便与内部类型在 schema 层面等价。
//! 3. **`encoded_len` 的精确性**：能算出就必须精确（它是 `to_vec` 预分配与
//!    `unchecked` 路径的安全依据）；算不出就返回 `None`，绝不能返回上界。
//! 4. **解码边界**：长度前缀是否做了「与剩余字节比较」的校验？窄化转换是否用
//!    了 `try_from`？是否需要在 `enter()` / `leave()` 之间维护嵌套深度？
//! 5. **往返测试**：至少补一条往返用例、一条非法输入用例（错误的种类要断言），
//!    否则校验逻辑退化时无人察觉。
//!
//! 不变量：**同一个值必须只有一种字节表示**（`HashMap` / `HashSet` 的迭代顺序
//! 是唯一例外，需要确定性时必须走 `SortedEncode`）。这条性质是「字节可比较、
//! 可哈希、可签名」的前提；破坏它会让相等判断、缓存键与增量同步全部失效。
//!
//! 另一个容易忽略的约束：**解码器接受的集合必须包含编码器产生的集合**。若编码
//! 器能产出解码器读不回来的字节（例如 `compat` 模式下长度计算错误），数据就会
//! 在持久化后静默丢失。`tests/fuzz_smoke.rs` 的「解码后再编码」性质正是为此。

use core::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use core::time::Duration;

use crate::{
    varint_len, varint_len_u128, zigzag_len, zigzag_len_i128, Decode, Decoder, Encode, Encoder,
    Error, ErrorKind, Reader, Writer,
};

// 堆分配容器的导入：全部受 `alloc` feature 控制。
#[cfg(feature = "alloc")]
use alloc::{
    borrow::{Cow, ToOwned},
    boxed::Box,
    collections::{BTreeMap, BTreeSet, BinaryHeap, LinkedList, VecDeque},
    rc::Rc,
    string::String,
    sync::Arc,
    vec::Vec,
};

// 仅 `std` 才有的类型：哈希容器、OS 字符串、文件系统路径、锁、系统时间。
#[cfg(feature = "std")]
use std::{
    collections::{HashMap, HashSet},
    ffi::{CStr, CString, OsStr, OsString},
    path::{Path, PathBuf},
    sync::{Mutex, RwLock},
    time::{SystemTime, UNIX_EPOCH},
};

// ---------------------------------------------------------------------------
// 基础标量
// ---------------------------------------------------------------------------

// 标量编码的三条决策（这些选择直接决定了格式的紧凑性与可移植性）：
//
// 1. **定长类型定长写**：`u8` / `i8` 永远是 1 字节，`f32` / `f64` 永远是 4 / 8
//    字节。定长意味着解码时可以直接做固定长度的读取，不需要长度前缀，也不会
//    因为数值大小而改变布局——这对定长记录（数组、共享内存布局）很重要。
//
// 2. **整数一律变长**：除 `u8` / `i8` 外，无符号整数用 LEB128，有符号整数用
//    zigzag + LEB128。理由是业务数据中大量数值远小于类型上限（ID、计数、端口、
//    长度），varint 让这些值只占 1～2 字节；代价是比较两侧的字节序语义（见下）。
//
// 3. **浮点写位模式**：`f32` / `f64` 写的是 `to_bits()` 的小端字节，而不是
//    「字符串」或「整数部分 + 小数部分」。只有这样才能保证 NaN 载荷、`-0.0`、
//    非规格化数逐位往返；用文本表示会丢失这些信息，也无法保证跨语言一致。
//
// 关于「字节序语义」：varint 的字节与数值大小不是单调对应的（例如 300 的
// 编码 `AC 02` 与 301 的 `AD 02` 在字节上确实有序，但 127 的 `7F` 与 128 的
// `80 01` 就不是）。因此 `#[ordpack(sort)]` 的排序依据是**编码字节序**而不是
// 数值序；这在本模块的 `SortedEncode` 实现里有详细说明。
//
// 关于 `usize` / `isize`：线上按 64 位处理，与 `u64` / `i64` 完全同构。这让
// 32 位与 64 位平台可以互相读数据；32 位平台解码超范围的值时由 `try_from`
// 报 `LengthOverflow` / `VarintOverflow`，而不是截断。
//
// 关于 `char`：写的是 Unicode 标量值（码点）而非 UTF-8 字节序列，因此 `char`
// 恒占 1～3 字节（UTF-8 最多 4 字节）。解码必须拒绝代理区 `0xD800..=0xDFFF`，
// 否则会构造出无效的 `char`。

/// `()` 的编码：不写任何字节。
///
/// 即使不占线宽，`KIND` 仍然是一个由类型名派生的稳定哈希，因此空类型可以参与
/// 上层结构体的指纹计算，不会与其它类型混淆。
impl Encode for () {
    const KIND: u64 = crate::fingerprint_init("()");

    /// 长度恒为 0。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(0)
    }

    /// 不写任何字节。
    #[inline]
    fn encode<W: Writer>(&self, _encoder: &mut Encoder<W>) -> Result<(), Error> {
        Ok(())
    }
}

/// `()` 的解码：不读任何字节。
impl<'de> Decode<'de> for () {
    /// 直接返回 `()`。
    #[inline]
    fn decode<R: Reader<'de>>(_decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(())
    }
}

/// `bool` 的编码：`false` 写 `0x00`，`true` 写 `0x01`。
impl Encode for bool {
    const KIND: u64 = crate::fingerprint_init("bool");

    /// 固定 1 字节。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(1)
    }

    /// 写入 0 或 1。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_u8(*self as u8)
    }
}

/// `bool` 的解码：只接受 `0` 与 `1`。
///
/// 其它字节一律返回 [`ErrorKind::InvalidBool`]，而不是宽松地按「非零为真」
/// 处理——宽松解码会让损坏数据静默通过，破坏「字节即真值」的契约。
impl<'de> Decode<'de> for bool {
    /// 读取 1 字节并严格校验。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        match decoder.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(decoder.err(ErrorKind::InvalidBool(other))),
        }
    }
}

/// `u8` 的编码：直接写原始字节，不做任何变换（最省空间）。
impl Encode for u8 {
    const KIND: u64 = crate::fingerprint_init("u8");

    /// 固定 1 字节。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(1)
    }

    /// 写入原始字节。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_u8(*self)
    }
}

/// `u8` 的解码：读 1 字节。
impl<'de> Decode<'de> for u8 {
    /// 读取 1 字节。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        decoder.read_u8()
    }
}

/// `i8` 的编码：按补码位模式写原始字节（与 `u8` 同一套字节）。
impl Encode for i8 {
    const KIND: u64 = crate::fingerprint_init("i8");

    /// 固定 1 字节。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(1)
    }

    /// 以 `as u8` 强转写原始字节（保留补码位模式）。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_u8(*self as u8)
    }
}

/// `i8` 的解码：按补码位模式还原符号。
impl<'de> Decode<'de> for i8 {
    /// 读 1 字节并 `as i8`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(decoder.read_u8()? as i8)
    }
}

/// 为无符号整数批量实现 `Encode` / `Decode`（LEB128 varint）。
///
/// 生成的实现有两个细节：
/// * `encoded_len` 用编译期可求值的 [`varint_len`]，因此可以配合 `to_slice`
///   精确预分配；
/// * 解码时用 `try_from` 检查范围——例如 5 字节 varint 解码到 `u16` 会得到
///   [`ErrorKind::VarintOverflow`]，而不是静默截断。
macro_rules! impl_varint_unsigned {
    ($($ty:ty),* $(,)?) => {
        $(
            /// 无符号整数的编码：LEB128 varint。
            impl Encode for $ty {
                const KIND: u64 = crate::fingerprint_init(stringify!($ty));

                /// 该值的 LEB128 字节数。
                #[inline]
                fn encoded_len(&self) -> Option<usize> {
                    Some(varint_len(*self as u64))
                }

                /// 写 varint。
                #[inline]
                fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
                    encoder.write_varint(*self as u64)
                }
            }

            /// 无符号整数的解码：读 varint 并检查是否落在目标类型范围内。
            impl<'de> Decode<'de> for $ty {
                /// 读 varint 后 `try_from`，越界即报溢出。
                #[inline]
                fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
                    let value = decoder.read_varint()?;
                    <$ty>::try_from(value).map_err(|_| decoder.err(ErrorKind::VarintOverflow))
                }
            }
        )*
    };
}

// u16/u32/u64 共用 64 位 varint 路径。
impl_varint_unsigned!(u16, u32, u64);

/// `u128` 的编码：使用 128 位 varint。
///
/// 单独实现（不并入宏）是因为 128 位值超出 `u64`，必须走
/// `write_varint_u128` / `read_varint_u128`，否则高位会被截断。
impl Encode for u128 {
    const FINGERPRINT: u64 = crate::fingerprint("u128", &[]);
    const KIND: u64 = crate::fingerprint_init("u128");

    /// 128 位 LEB128 的字节数（最多 19 字节）。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(varint_len_u128(*self))
    }

    /// 写 128 位 varint。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_varint_u128(*self)
    }
}

/// `u128` 的解码：读 128 位 varint。
impl<'de> Decode<'de> for u128 {
    /// 读 128 位 varint（自带溢出检查）。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        decoder.read_varint_u128()
    }
}

/// `usize` 的编码：按 `u64` 写 varint。
///
/// 线格式上 `usize` 与 `u64` 完全一致，因此 32 位与 64 位平台可以互相读数据；
/// 解码端的 `try_from` 负责在 32 位平台上拒绝超范围的值。
impl Encode for usize {
    const KIND: u64 = crate::fingerprint_init("usize");

    /// 同 `u64`。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(varint_len(*self as u64))
    }

    /// 按 `u64` 写 varint。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_varint(*self as u64)
    }
}

/// `usize` 的解码：读 varint 并检查是否超出平台字宽。
impl<'de> Decode<'de> for usize {
    /// 读 varint，`try_from` 失败时返回 [`ErrorKind::LengthOverflow`]。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let value = decoder.read_varint()?;
        usize::try_from(value).map_err(|_| decoder.err(ErrorKind::LengthOverflow))
    }
}

/// 为有符号整数批量实现 `Encode` / `Decode`（zigzag + varint）。
///
/// 之所以用 zigzag 而不是补码：补码负数最高位为 1，按 `u64` 写 varint 恒定占
/// 10 字节；zigzag 把符号搬到最低位，`-1` 只占 1 字节，小负数的编码效率与
/// 小正数相同。
macro_rules! impl_varint_signed {
    ($($ty:ty),* $(,)?) => {
        $(
            /// 有符号整数的编码：zigzag 后写 varint。
            impl Encode for $ty {
                const KIND: u64 = crate::fingerprint_init(stringify!($ty));

                /// zigzag 变换后的字节数。
                #[inline]
                fn encoded_len(&self) -> Option<usize> {
                    Some(zigzag_len(*self as i64))
                }

                /// 先 zigzag 再写 varint。
                #[inline]
                fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
                    encoder.write_zigzag(*self as i64)
                }
            }

            /// 有符号整数的解码：读 zigzag varint 并检查范围。
            impl<'de> Decode<'de> for $ty {
                /// 读 zigzag 后 `try_from`，越界即报溢出。
                #[inline]
                fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
                    let value = decoder.read_zigzag()?;
                    <$ty>::try_from(value).map_err(|_| decoder.err(ErrorKind::VarintOverflow))
                }
            }
        )*
    };
}

// i16/i32/i64 共用 64 位 zigzag 路径。
impl_varint_signed!(i16, i32, i64);

/// `i128` 的编码：128 位 zigzag varint。
///
/// 单独实现的原因与 `u128` 相同：需要 128 位版本的变换函数。
impl Encode for i128 {
    const FINGERPRINT: u64 = crate::fingerprint("i128", &[]);
    const KIND: u64 = crate::fingerprint_init("i128");

    /// 128 位 zigzag 的字节数。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(zigzag_len_i128(*self))
    }

    /// 写 128 位 zigzag varint。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_zigzag_i128(*self)
    }
}

/// `i128` 的解码：读 128 位 zigzag varint。
impl<'de> Decode<'de> for i128 {
    /// 读 128 位 zigzag varint。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        decoder.read_zigzag_i128()
    }
}

/// `isize` 的编码：按 `i64` 做 zigzag。
///
/// 与 `usize` 同理，线格式与 `i64` 一致，保证跨字宽可读。
impl Encode for isize {
    const KIND: u64 = crate::fingerprint_init("isize");

    /// 同 `i64`。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(zigzag_len(*self as i64))
    }

    /// 按 `i64` 写 zigzag varint。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_zigzag(*self as i64)
    }
}

/// `isize` 的解码：读 zigzag varint 并检查平台字宽。
impl<'de> Decode<'de> for isize {
    /// 读 zigzag，`try_from` 失败时报溢出。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let value = decoder.read_zigzag()?;
        isize::try_from(value).map_err(|_| decoder.err(ErrorKind::VarintOverflow))
    }
}

/// `f32` 的编码：固定 4 字节小端 IEEE-754 位模式。
///
/// 用位模式而非十进制文本，保证 NaN 载荷、`-0.0`、非规格化数都能逐位往返；
/// 代价是跨语言的可读性（但对二进制协议无影响）。
impl Encode for f32 {
    const KIND: u64 = crate::fingerprint_init("f32");

    /// 固定 4 字节。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(4)
    }

    /// 写小端位模式。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_f32(*self)
    }
}

/// `f32` 的解码：读 4 字节小端位模式。
impl<'de> Decode<'de> for f32 {
    /// 读 4 字节并按位模式还原。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        decoder.read_f32()
    }
}

/// `f64` 的编码：固定 8 字节小端 IEEE-754 位模式。
impl Encode for f64 {
    const KIND: u64 = crate::fingerprint_init("f64");

    /// 固定 8 字节。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(8)
    }

    /// 写小端位模式。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_f64(*self)
    }
}

/// `f64` 的解码：读 8 字节小端位模式。
impl<'de> Decode<'de> for f64 {
    /// 读 8 字节并按位模式还原。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        decoder.read_f64()
    }
}

/// `char` 的编码：Unicode 标量值按 varint 写入。
///
/// 只写标量值（码点），不写 UTF-8 字节序列，因此 `char` 恒占 1～3 字节；
/// 解码端必须校验它是合法标量值（代理区 `0xD800..=0xDFFF` 非法）。
impl Encode for char {
    const KIND: u64 = crate::fingerprint_init("char");

    /// 标量值作为 varint 的字节数。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(varint_len(*self as u32 as u64))
    }

    /// 写标量值 varint。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_varint(*self as u32 as u64)
    }
}

/// `char` 的解码：读 varint 并校验为合法 Unicode 标量值。
///
/// 先检查是否超出 `u32`（此时报 [`ErrorKind::InvalidChar`] 并带上 `u32::MAX`
/// 作为占位值），再用 `char::from_u32` 排除代理区。
impl<'de> Decode<'de> for char {
    /// 读 varint 并校验。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let value = decoder.read_varint()?;
        let value =
            u32::try_from(value).map_err(|_| decoder.err(ErrorKind::InvalidChar(u32::MAX)))?;
        char::from_u32(value).ok_or_else(|| decoder.err(ErrorKind::InvalidChar(value)))
    }
}

// ---------------------------------------------------------------------------
// 引用
// ---------------------------------------------------------------------------

/// `&T` 的编码：透明转发给 `T`。
///
/// 引用不增加任何线格式开销，且指纹 / 类型标签与 `T` 完全一致——这正是
/// 「引用与非引用可互换」的基础。
impl<T: Encode + ?Sized> Encode for &T {
    const FINGERPRINT: u64 = T::FINGERPRINT;
    const KIND: u64 = T::KIND;

    /// 返回内部值的长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        (**self).encoded_len()
    }

    /// 转发给内部值。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        (**self).encode(encoder)
    }
}

/// `&mut T` 的编码：与 `&T` 完全相同（可变性不体现在线格式上）。
impl<T: Encode + ?Sized> Encode for &mut T {
    const FINGERPRINT: u64 = T::FINGERPRINT;
    const KIND: u64 = T::KIND;

    /// 返回内部值的长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        (**self).encoded_len()
    }

    /// 转发给内部值。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        (**self).encode(encoder)
    }
}

// ---------------------------------------------------------------------------
// 字符串与字节串
// ---------------------------------------------------------------------------

// 字符串与字节串共用同一套「长度前缀 + 载荷」结构，因此二者在字节层面是
// **同构**的：`Vec<u8>` 与 `String` 的编码只差一层 UTF-8 校验。
//
// 关键性质：
//
// * 长度前缀统计的是**字节数**，不是字符数。`"中文"` 是 6 字节而不是 2，
//   这是跨语言互通的必要条件（多数语言按字节处理）。
// * 借用解码（`&'de str` / `&'de [u8]`）返回输入缓冲区的子切片，零拷贝；
//   因此 UTF-8 校验只能「就地验证」，不能重新编码后比较。
// * 引用本身不产生任何字节：`&T` / `&mut T` 的线格式与 `T` 完全一致，
//   这使「引用字段」与「拥有字段」在 schema 层面等价（差异只体现在 Rust 的
//   生命周期上，与字节无关）。
//
// 长度前缀的上限：`read_bytes` 会先比较长度与剩余字节数，因此损坏的 10 亿长度
// 不会导致一次 1 GB 的分配尝试，而是直接报 `UnexpectedEof`。

/// `str` 的编码：`varint(len)` + UTF-8 字节。
///
/// `str` 本身是 `?Sized`，因此该实现让 `to_vec::<str>(...)` 这类调用无需先
/// 分配 `String`。
impl Encode for str {
    const KIND: u64 = crate::fingerprint_init("str");

    /// 长度前缀 + 原始字节数。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let len = self.len();
        varint_len(len as u64).checked_add(len)
    }

    /// 写长度前缀与 UTF-8 字节。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_str(self)
    }
}

/// `&str` 的零拷贝解码：结果直接指向输入缓冲区。
///
/// `'de: 'a` 约束表示输入必须活得比借用结果更久；这是 `from_slice` 能从
/// `&'de [u8]` 解出 `&'a str` 的关键。
impl<'de: 'a, 'a> Decode<'de> for &'a str {
    /// 读长度前缀 + UTF-8 字节，并做 UTF-8 校验。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        decoder.read_str()
    }
}

/// `&[u8]` 的零拷贝解码：返回输入缓冲区的子切片。
impl<'de: 'a, 'a> Decode<'de> for &'a [u8] {
    /// 读长度前缀，返回对应子切片。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        decoder.read_bytes()
    }
}

/// `String` 的编码：与 `str` 线格式一致（长度前缀 + UTF-8）。
#[cfg(feature = "alloc")]
impl Encode for String {
    const FINGERPRINT: u64 = crate::fingerprint("String", &[]);
    const KIND: u64 = crate::fingerprint_init("String");

    /// 委托给 `str` 的实现。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.as_str().encoded_len()
    }

    /// 委托给 `str` 的实现。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_str(self)
    }
}

/// `String` 的解码：读借用字符串后转成拥有所有权的 `String`。
#[cfg(feature = "alloc")]
impl<'de> Decode<'de> for String {
    /// 读 UTF-8 字符串并拷贝。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(decoder.read_str()?.into())
    }
}

// ---------------------------------------------------------------------------
// 顺序容器
// ---------------------------------------------------------------------------

// 容器编码备忘（顺序容器 vs 数组 vs 映射）：
//
// * **有长度前缀**：`[T]`、`Vec<T>`、`VecDeque<T>`、`LinkedList<T>`、
//   `BinaryHeap<T>`、`BTreeMap`、`BTreeSet`、`HashMap`、`HashSet`。前缀一律是
//   无符号 LEB128，因此空容器只占 1 字节（`0x00`）。
// * **无长度前缀**：`[T; N]` 与 `Bytes<[u8; N]>`。长度来自类型参数 `N`，写进
//   字节流反而是浪费；代价是「改变 N 就改变了线格式」。
//
// 解码时的两道防线（缺一不可）：
//
// 1. `read_seq_len(min_elem_bytes)` 用「剩余字节数 ÷ 最小元素字节数」限制长度。
//    例如 `Vec<u64>` 的每个元素至少 1 字节，若长度前缀声明 10 亿而输入只剩
//    100 字节，立刻报 `UnexpectedEof`，绝不会先 `with_capacity(10 亿)`。
// 2. 预分配容量再取 `min(len, 剩余字节数 + 1)` 作上限。即使长度校验被绕过（例如
//    零大小元素），实际分配量也只与输入规模同阶。
//
// 为什么零大小元素要单独处理：`read_seq_len(0)` 无法用字节数约束长度，因此
// 退回 `MAX_ZST_SEQ`（约 1677 万）这一硬上限。这是「元素不占字节」与「防止
// 无限循环」之间的折中：`Vec<()>` 的长度信息只能来自前缀，不设上限就能让一个
// 1 字节的输入触发 40 亿次循环。
//
// 迭代顺序问题：`VecDeque` 按逻辑顺序（front → back）写出，不暴露内部环形缓冲
// 的物理布局；`BinaryHeap` 只能按堆的内部数组顺序写出，因此其字节流**不稳定**
// （同样的元素集合可能产生不同字节）。需要确定性时请用 `into_sorted_vec()` 转
// 成 `Vec`，或对映射 / 集合使用 `#[ordpack(sort)]`。

/// `[T]` 的编码：`varint(len)` + 各元素。
///
/// 长度前缀让切片成为自描述结构；元素本身不带任何标记。
impl<T: Encode> Encode for [T] {
    // KIND 只用元素的浅层 KIND，避免递归类型（如 `Vec<Tree>`）形成无限递归。
    const KIND: u64 = crate::fingerprint_combine(crate::fingerprint_init("slice"), &[T::KIND]);

    /// 长度前缀 + 所有元素长度之和；任一无素长度未知则返回 `None`。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let mut len = varint_len(self.len() as u64);
        for item in self {
            len = len.checked_add(item.encoded_len()?)?;
        }
        Some(len)
    }

    /// 先写长度，再逐个写元素。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_len(self.len())?;
        for item in self {
            item.encode(encoder)?;
        }
        Ok(())
    }
}

/// `Vec<T>` 的编码：转发到切片实现，线格式与 `[T]` / `&[T]` 完全一致。
#[cfg(feature = "alloc")]
impl<T: Encode> Encode for Vec<T> {
    const FINGERPRINT: u64 = crate::fingerprint("Vec", &[T::FINGERPRINT]);
    const KIND: u64 = crate::fingerprint_combine(crate::fingerprint_init("Vec"), &[T::KIND]);

    /// 委托给切片实现。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.as_slice().encoded_len()
    }

    /// 委托给切片实现。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.as_slice().encode(encoder)
    }
}

/// `Vec<T>` 的解码：读长度、校验、预分配、逐个解码。
///
/// 预分配容量取 `min(len, 剩余字节数 + 1)`：即使长度前缀被伪造成天文数字，
/// 也最多按剩余字节数分配，从而避免「几字节输入触发数 GB 分配」。
#[cfg(feature = "alloc")]
impl<'de, T: Decode<'de>> Decode<'de> for Vec<T> {
    /// 解码一个长度前缀序列。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let len = decoder.read_seq_len(min_element_size::<T>())?;
        let capacity = core::cmp::min(len, decoder.remaining().saturating_add(1));
        decoder.enter()?;
        let mut out = Vec::with_capacity(capacity);
        for _ in 0..len {
            out.push(T::decode(decoder)?);
        }
        decoder.leave();
        Ok(out)
    }
}

/// 返回元素类型 `T` 在线格式上占用的最小字节数。
///
/// 只用于给预分配设上界，因此「零大小类型返回 0，其余返回 1」这样保守的估计
/// 就足够了：它保证上界不会小于真实的元素数量上限。
#[cfg(feature = "alloc")]
#[inline]
const fn min_element_size<T>() -> usize {
    if core::mem::size_of::<T>() == 0 {
        0
    } else {
        1
    }
}

/// `[T; N]` 的编码：只写 N 个元素，**不写长度**。
///
/// 长度由类型中的 `N` 决定，对端无需读取即可知道要解多少个，因此省掉长度前缀。
/// 这也意味着两个长度不同的数组类型线格式不兼容。
impl<T: Encode, const N: usize> Encode for [T; N] {
    const FINGERPRINT: u64 = crate::fingerprint("Array", &[T::FINGERPRINT]);
    const KIND: u64 = crate::fingerprint_combine(crate::fingerprint_init("Array"), &[T::KIND]);

    /// 所有元素长度之和（无长度前缀）。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let mut len = 0usize;
        for item in self {
            len = len.checked_add(item.encoded_len()?)?;
        }
        Some(len)
    }

    /// 逐个写元素。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        for item in self {
            item.encode(encoder)?;
        }
        Ok(())
    }
}

/// `[T; N]` 的解码：读固定 N 个元素后转成数组。
///
/// 借助 `Vec` 中转再 `try_into`，因为 `[T; N]` 无法逐元素原地初始化；
/// 长度必然匹配，`try_into` 失败只是防御性分支。
#[cfg(feature = "alloc")]
impl<'de, T: Decode<'de>, const N: usize> Decode<'de> for [T; N] {
    /// 解码 N 个元素。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        decoder.enter()?;
        let mut out = Vec::with_capacity(N);
        for _ in 0..N {
            out.push(T::decode(decoder)?);
        }
        decoder.leave();
        out.try_into()
            .map_err(|_| decoder.err(ErrorKind::Custom("array length mismatch")))
    }
}

/// `VecDeque<T>` 的编码：与 `Vec<T>` 相同的线格式（长度前缀 + 顺序元素）。
#[cfg(feature = "alloc")]
impl<T: Encode> Encode for VecDeque<T> {
    const FINGERPRINT: u64 = crate::fingerprint("VecDeque", &[T::FINGERPRINT]);
    const KIND: u64 = crate::fingerprint_combine(crate::fingerprint_init("VecDeque"), &[T::KIND]);

    /// 长度前缀 + 元素长度之和。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let mut len = varint_len(self.len() as u64);
        for item in self {
            len = len.checked_add(item.encoded_len()?)?;
        }
        Some(len)
    }

    /// 按进出顺序写元素（不暴露内部环形缓冲布局）。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_len(self.len())?;
        for item in self {
            item.encode(encoder)?;
        }
        Ok(())
    }
}

/// `VecDeque<T>` 的解码：按顺序推入尾部，保持元素顺序不变。
#[cfg(feature = "alloc")]
impl<'de, T: Decode<'de>> Decode<'de> for VecDeque<T> {
    /// 解码为双端队列。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let len = decoder.read_seq_len(min_element_size::<T>())?;
        let capacity = core::cmp::min(len, decoder.remaining().saturating_add(1));
        decoder.enter()?;
        let mut out = VecDeque::with_capacity(capacity);
        for _ in 0..len {
            out.push_back(T::decode(decoder)?);
        }
        decoder.leave();
        Ok(out)
    }
}

/// `LinkedList<T>` 的编码：与 `Vec<T>` 相同的线格式。
#[cfg(feature = "alloc")]
impl<T: Encode> Encode for LinkedList<T> {
    const FINGERPRINT: u64 = crate::fingerprint("LinkedList", &[T::FINGERPRINT]);
    const KIND: u64 = crate::fingerprint_combine(crate::fingerprint_init("LinkedList"), &[T::KIND]);

    /// 长度前缀 + 元素长度之和。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let mut len = varint_len(self.len() as u64);
        for item in self {
            len = len.checked_add(item.encoded_len()?)?;
        }
        Some(len)
    }

    /// 按链表顺序写元素。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_len(self.len())?;
        for item in self {
            item.encode(encoder)?;
        }
        Ok(())
    }
}

/// `LinkedList<T>` 的解码：逐个追加到尾部。
#[cfg(feature = "alloc")]
impl<'de, T: Decode<'de>> Decode<'de> for LinkedList<T> {
    /// 解码为链表。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let len = decoder.read_seq_len(min_element_size::<T>())?;
        decoder.enter()?;
        let mut out = LinkedList::new();
        for _ in 0..len {
            out.push_back(T::decode(decoder)?);
        }
        decoder.leave();
        Ok(out)
    }
}

/// `BinaryHeap<T>` 的编码：按堆的内部迭代顺序写出元素。
///
/// **顺序不保证稳定**：堆只保证「第一个元素是最大值」，其余元素的相对顺序
/// 取决于插入 / 弹出历史。因此逐字节可复现的输出不能依赖 `BinaryHeap`，
/// 需要确定性字节时应先 `into_sorted_vec()` 转成 `Vec` 再编码。
#[cfg(feature = "alloc")]
impl<T: Encode + Ord> Encode for BinaryHeap<T> {
    const FINGERPRINT: u64 = crate::fingerprint("BinaryHeap", &[T::FINGERPRINT]);
    const KIND: u64 = crate::fingerprint_combine(crate::fingerprint_init("BinaryHeap"), &[T::KIND]);

    /// 长度前缀 + 元素长度之和。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let mut len = varint_len(self.len() as u64);
        for item in self {
            len = len.checked_add(item.encoded_len()?)?;
        }
        Some(len)
    }

    /// 按堆的迭代顺序写元素。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_len(self.len())?;
        for item in self {
            item.encode(encoder)?;
        }
        Ok(())
    }
}

/// `BinaryHeap<T>` 的解码：重新构建堆（`push` 会恢复堆性质）。
///
/// 解码后的堆在逻辑上与原堆等价（元素集合相同），但内部数组布局不保证一致。
#[cfg(feature = "alloc")]
impl<'de, T: Decode<'de> + Ord> Decode<'de> for BinaryHeap<T> {
    /// 解码为二叉堆。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let len = decoder.read_seq_len(min_element_size::<T>())?;
        decoder.enter()?;
        let mut out =
            BinaryHeap::with_capacity(core::cmp::min(len, decoder.remaining().saturating_add(1)));
        for _ in 0..len {
            out.push(T::decode(decoder)?);
        }
        decoder.leave();
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// 映射与集合
// ---------------------------------------------------------------------------

// 映射 / 集合的编码顺序：交替写 key 与 value，元素之间**没有**分隔符，也没有
// 每个条目的长度前缀。解码端完全依赖 key / value 类型自身的线格式来确定边界，
// 因此键值类型一旦变化，整个映射的字节流就不可互读。
//
// 顺序语义分两类：
//
// * `BTreeMap` / `BTreeSet`：按 key 的 `Ord` 升序迭代，输出天然确定。同样的
//   内容永远得到同样的字节，因此可以直接用于哈希、签名、diff。
// * `HashMap` / `HashSet`：迭代顺序由哈希种子与插入 / 删除历史共同决定，同一
//   进程内不同实例都可能不同（标准库的随机种子还按实例变化）。输出**不确定**，
//   只能用于「解码回等价容器」这类场景。
//
// 需要确定性字节时的三种选择：
//
// 1. `#[ordpack(sort)]` —— 走 `SortedEncode`，按编码后的 key 字节排序；
// 2. 改用 `BTreeMap` / `BTreeSet`；
// 3. 先转成 `Vec<(K, V)>` 并自行排序后再编码。
//
// 为什么 `sort` 按「编码字节」而不是 `Ord` 排序：解码端只需按字节顺序读取，
// 无需键类型实现 `Ord`，也无需在解码前把 key 解出来再比较。代价是顺序与数值
// 顺序可能不同（`10` 的 varint 字节排在 `2` 之前），但这不影响正确性——排序
// 的唯一目的是「确定性」，而不是「有序语义」。
//
// 重复 key 的处理：解码时统一用「后者覆盖前者」的语义（`insert`）。这样同一
// 逻辑映射的多种字节表示都能被接受，而编码器始终只产生一种表示。

/// 为有序映射批量实现 `Encode`。
///
/// 有序容器按 key 升序迭代，因此输出天然确定，无需排序模式。
#[cfg(feature = "alloc")]
macro_rules! impl_btree_map {
    ($ty:ident) => {
        /// 有序映射的编码：`varint(len)` + 交替的 key / value。
        #[cfg(feature = "alloc")]
        impl<K: Encode, V: Encode> Encode for $ty<K, V> {
            const FINGERPRINT: u64 =
                crate::fingerprint(stringify!($ty), &[K::FINGERPRINT, V::FINGERPRINT]);
            const KIND: u64 = crate::fingerprint_combine(
                crate::fingerprint_init(stringify!($ty)),
                &[K::KIND, V::KIND],
            );

            /// 长度前缀 + 所有键值对长度之和。
            #[inline]
            fn encoded_len(&self) -> Option<usize> {
                let mut len = varint_len(self.len() as u64);
                for (key, value) in self {
                    len = len.checked_add(key.encoded_len()?)?;
                    len = len.checked_add(value.encoded_len()?)?;
                }
                Some(len)
            }

            /// 按 key 升序写 `key, value` 对。
            #[inline]
            fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
                encoder.write_len(self.len())?;
                for (key, value) in self {
                    key.encode(encoder)?;
                    value.encode(encoder)?;
                }
                Ok(())
            }
        }
    };
}

// BTreeMap 使用上面的宏。
#[cfg(feature = "alloc")]
impl_btree_map!(BTreeMap);

/// `BTreeMap` 的解码：交替读出 key / value 并插入。
///
/// 若线上出现重复 key，后者覆盖前者——不会报错。这样解码端对「同一逻辑映射
/// 的不同字节表示」保持宽容，而编码端始终产生唯一表示。
#[cfg(feature = "alloc")]
impl<'de, K: Decode<'de> + Ord, V: Decode<'de>> Decode<'de> for BTreeMap<K, V> {
    /// 解码为有序映射。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let len = decoder.read_seq_len(1)?;
        decoder.enter()?;
        let mut out = BTreeMap::new();
        for _ in 0..len {
            let key = K::decode(decoder)?;
            let value = V::decode(decoder)?;
            out.insert(key, value);
        }
        decoder.leave();
        Ok(out)
    }
}

/// 为有序集合批量实现 `Encode`。
#[cfg(feature = "alloc")]
macro_rules! impl_btree_set {
    ($ty:ident) => {
        /// 有序集合的编码：`varint(len)` + 升序元素。
        #[cfg(feature = "alloc")]
        impl<T: Encode> Encode for $ty<T> {
            const FINGERPRINT: u64 = crate::fingerprint(stringify!($ty), &[T::FINGERPRINT]);
            const KIND: u64 =
                crate::fingerprint_combine(crate::fingerprint_init(stringify!($ty)), &[T::KIND]);

            /// 长度前缀 + 元素长度之和。
            #[inline]
            fn encoded_len(&self) -> Option<usize> {
                let mut len = varint_len(self.len() as u64);
                for item in self {
                    len = len.checked_add(item.encoded_len()?)?;
                }
                Some(len)
            }

            /// 按升序写元素。
            #[inline]
            fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
                encoder.write_len(self.len())?;
                for item in self {
                    item.encode(encoder)?;
                }
                Ok(())
            }
        }
    };
}

// BTreeSet 使用上面的宏。
#[cfg(feature = "alloc")]
impl_btree_set!(BTreeSet);

/// `BTreeSet` 的解码：逐个插入（重复元素自动去重）。
#[cfg(feature = "alloc")]
impl<'de, T: Decode<'de> + Ord> Decode<'de> for BTreeSet<T> {
    /// 解码为有序集合。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let len = decoder.read_seq_len(min_element_size::<T>())?;
        decoder.enter()?;
        let mut out = BTreeSet::new();
        for _ in 0..len {
            out.insert(T::decode(decoder)?);
        }
        decoder.leave();
        Ok(out)
    }
}

/// `HashMap<K, V>` 的编码：`varint(len)` + 交替的 key / value。
///
/// **输出顺序不稳定**：顺序取决于哈希种子与插入历史。需要确定性字节时用
/// `#[ordpack(sort)]`（走 [`crate::SortedEncode`]）或改用 `BTreeMap`。
#[cfg(feature = "std")]
impl<K: Encode, V: Encode> Encode for HashMap<K, V> {
    const FINGERPRINT: u64 = crate::fingerprint("HashMap", &[K::FINGERPRINT, V::FINGERPRINT]);
    const KIND: u64 =
        crate::fingerprint_combine(crate::fingerprint_init("HashMap"), &[K::KIND, V::KIND]);

    /// 长度前缀 + 键值对长度之和。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let mut len = varint_len(self.len() as u64);
        for (key, value) in self {
            len = len.checked_add(key.encoded_len()?)?;
            len = len.checked_add(value.encoded_len()?)?;
        }
        Some(len)
    }

    /// 按当前迭代顺序写键值对。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_len(self.len())?;
        for (key, value) in self {
            key.encode(encoder)?;
            value.encode(encoder)?;
        }
        Ok(())
    }
}

/// `HashMap` 的解码：交替读出 key / value 并插入。
#[cfg(feature = "std")]
impl<'de, K, V> Decode<'de> for HashMap<K, V>
where
    K: Decode<'de> + Eq + core::hash::Hash,
    V: Decode<'de>,
{
    /// 解码为哈希映射；重复 key 以后者为准。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let len = decoder.read_seq_len(1)?;
        decoder.enter()?;
        let mut out =
            HashMap::with_capacity(core::cmp::min(len, decoder.remaining().saturating_add(1)));
        for _ in 0..len {
            let key = K::decode(decoder)?;
            let value = V::decode(decoder)?;
            out.insert(key, value);
        }
        decoder.leave();
        Ok(out)
    }
}

/// `HashSet<T>` 的编码：`varint(len)` + 元素。
///
/// 与 `HashMap` 一样，迭代顺序不稳定；需要确定字节时使用排序模式或 `BTreeSet`。
#[cfg(feature = "std")]
impl<T: Encode> Encode for HashSet<T> {
    const FINGERPRINT: u64 = crate::fingerprint("HashSet", &[T::FINGERPRINT]);
    const KIND: u64 = crate::fingerprint_combine(crate::fingerprint_init("HashSet"), &[T::KIND]);

    /// 长度前缀 + 元素长度之和。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let mut len = varint_len(self.len() as u64);
        for item in self {
            len = len.checked_add(item.encoded_len()?)?;
        }
        Some(len)
    }

    /// 按当前迭代顺序写元素。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_len(self.len())?;
        for item in self {
            item.encode(encoder)?;
        }
        Ok(())
    }
}

/// `HashSet` 的解码：逐个插入（重复元素自动去重）。
#[cfg(feature = "std")]
impl<'de, T> Decode<'de> for HashSet<T>
where
    T: Decode<'de> + Eq + core::hash::Hash,
{
    /// 解码为哈希集合。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let len = decoder.read_seq_len(min_element_size::<T>())?;
        decoder.enter()?;
        let mut out =
            HashSet::with_capacity(core::cmp::min(len, decoder.remaining().saturating_add(1)));
        for _ in 0..len {
            out.insert(T::decode(decoder)?);
        }
        decoder.leave();
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// 确定性编码（`#[ordpack(sort)]`）
// ---------------------------------------------------------------------------

/// `HashMap` 的确定性编码：按编码后 key 字节排序。
///
/// 实现要点（内存与复杂度）：
/// * 只缓存 **key 的编码字节**，value 不缓存，因此额外内存与原图大小相关而与
///   值类型大小无关；
/// * 用一个连续的 `key_buf` 存放所有 key 字节，`entries` 只保存
///   `(start, end, &V)` 区间，排序时比较切片即可；
/// * 排序后把「key 字节 + 现场编码的 value」直接写入输出，全程两次分配。
///
/// 排序依据是 **key 的字节序**（不是 `Ord`）：这样解码端拿到的顺序与字节顺序
/// 一致，且不需要键类型实现 `Ord`。
#[cfg(feature = "std")]
impl<K: Encode, V: Encode> crate::SortedEncode for HashMap<K, V> {
    /// 按 key 的编码字节排序后写出。
    fn encode_sorted<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        // 先逐 key 编码到 key_buf，并记录每段在缓冲区中的区间。
        let mut key_buf = Vec::new();
        let mut entries: Vec<(usize, usize, &V)> = Vec::with_capacity(self.len());
        for (key, value) in self {
            let start = key_buf.len();
            {
                let mut inner = Encoder::new(&mut key_buf);
                key.encode(&mut inner)?;
            }
            entries.push((start, key_buf.len(), value));
        }

        // 排序时借用不可变的 key_buf，避免移动字节。
        let keys = &key_buf;
        entries.sort_unstable_by(|left, right| keys[left.0..left.1].cmp(&keys[right.0..right.1]));

        encoder.write_len(entries.len())?;
        for &(start, end, value) in &entries {
            // key 已编码好，直接原始写入；value 现场编码。
            encoder.write_raw(&keys[start..end])?;
            value.encode(encoder)?;
        }
        Ok(())
    }
}

/// `HashSet` 的确定性编码：按元素编码字节排序。
///
/// 与 `HashMap` 版本同构，只是没有 value 需要现场编码。
#[cfg(feature = "std")]
impl<T: Encode> crate::SortedEncode for HashSet<T> {
    /// 按元素编码字节排序后写出。
    fn encode_sorted<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        let mut key_buf = Vec::new();
        let mut spans: Vec<(usize, usize)> = Vec::with_capacity(self.len());
        for item in self {
            let start = key_buf.len();
            {
                let mut inner = Encoder::new(&mut key_buf);
                item.encode(&mut inner)?;
            }
            spans.push((start, key_buf.len()));
        }

        let keys = &key_buf;
        spans.sort_unstable_by(|left, right| keys[left.0..left.1].cmp(&keys[right.0..right.1]));

        encoder.write_len(spans.len())?;
        for &(start, end) in &spans {
            encoder.write_raw(&keys[start..end])?;
        }
        Ok(())
    }
}

/// `BTreeMap` 本身有序，排序编码等同于普通编码。
#[cfg(feature = "alloc")]
impl<K: Encode, V: Encode> crate::SortedEncode for BTreeMap<K, V> {
    /// 直接转发给 `Encode::encode`。
    #[inline]
    fn encode_sorted<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.encode(encoder)
    }
}

/// `BTreeSet` 本身有序，排序编码等同于普通编码。
#[cfg(feature = "alloc")]
impl<T: Encode> crate::SortedEncode for BTreeSet<T> {
    /// 直接转发给 `Encode::encode`。
    #[inline]
    fn encode_sorted<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.encode(encoder)
    }
}

// ---------------------------------------------------------------------------
// 可选值与结果
// ---------------------------------------------------------------------------

// 可选值与结果类型用**单字节 tag**，而不是「长度前缀为 0 表示空」：
//
// * `Option<T>`：`0x00` 表示 `None`，`0x01` + `T` 表示 `Some`。`None` 恒定占
//   1 字节，`Some` 没有额外开销（不像长度前缀那样需要多 1 字节）。
// * `Result<T, E>`：`0x00` + `Ok`，`0x01` + `Err`。tag 与 `Option` 相反，
//   因为「成功」更常见，`0x00` 作为成功标记符合直觉（也便于快速判断）。
//
// 解码时 tag 必须严格为 0 或 1：其它值报 `InvalidTag { max: 1 }`。这里刻意不做
// 「非零即 Some」的宽松处理——宽松会让损坏数据静默通过，且掩盖了「tag 空间被
// 占用」的问题（未来若要扩展 tag，宽松解码会直接冲突）。
//
// 嵌套计数的细节：`Some` 分支会 `enter()` / `leave()` 一层，因此
// `Option<Option<Option<...>>>` 的深度也受 `MAX_DEPTH` 约束。`None` 不进入
// 分支，不增加深度——这让「大部分为 None 的深链」不会误触发上限。

/// `Option<T>` 的编码：`0x00` 表示 `None`，`0x01` + 值表示 `Some`。
///
/// 用 1 字节 tag 而不是「长度前缀为 0」：tag 语义明确，且 `Some` 的情形没有
/// 额外长度开销。
impl<T: Encode> Encode for Option<T> {
    const FINGERPRINT: u64 = crate::fingerprint("Option", &[T::FINGERPRINT]);
    const KIND: u64 = crate::fingerprint_combine(crate::fingerprint_init("Option"), &[T::KIND]);

    /// `None` 占 1 字节；`Some` 为 1 + 内部长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        match self {
            None => Some(1),
            Some(value) => Some(value.encoded_len()?.checked_add(1)?),
        }
    }

    /// 写 tag（必要时再写值）。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        match self {
            None => encoder.write_u8(0),
            Some(value) => {
                encoder.write_u8(1)?;
                value.encode(encoder)
            }
        }
    }
}

/// `Option<T>` 的解码：tag 必须为 0 或 1。
impl<'de, T: Decode<'de>> Decode<'de> for Option<T> {
    /// 先读 tag，`Some` 时再解码内部值（并计一层嵌套）。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        match decoder.read_u8()? {
            0 => Ok(None),
            1 => {
                decoder.enter()?;
                let value = T::decode(decoder)?;
                decoder.leave();
                Ok(Some(value))
            }
            other => Err(decoder.err(ErrorKind::InvalidTag { got: other, max: 1 })),
        }
    }
}

/// `Result<T, E>` 的编码：`0x00` + `Ok` 值，或 `0x01` + `Err` 值。
///
/// tag 归属与 `Option` 相反（0 = Ok），以便与「成功是常态」的直觉一致。
impl<T: Encode, E: Encode> Encode for Result<T, E> {
    const FINGERPRINT: u64 = crate::fingerprint("Result", &[T::FINGERPRINT, E::FINGERPRINT]);
    const KIND: u64 =
        crate::fingerprint_combine(crate::fingerprint_init("Result"), &[T::KIND, E::KIND]);

    /// tag + 实际分支值的长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        match self {
            Ok(value) => Some(value.encoded_len()?.checked_add(1)?),
            Err(error) => Some(error.encoded_len()?.checked_add(1)?),
        }
    }

    /// 写 tag 与对应分支的值。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        match self {
            Ok(value) => {
                encoder.write_u8(0)?;
                value.encode(encoder)
            }
            Err(error) => {
                encoder.write_u8(1)?;
                error.encode(encoder)
            }
        }
    }
}

/// `Result<T, E>` 的解码：tag 决定解码目标类型。
impl<'de, T: Decode<'de>, E: Decode<'de>> Decode<'de> for Result<T, E> {
    /// 读 tag 后解码对应分支。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        match decoder.read_u8()? {
            0 => Ok(Ok(T::decode(decoder)?)),
            1 => Ok(Err(E::decode(decoder)?)),
            other => Err(decoder.err(ErrorKind::InvalidTag { got: other, max: 1 })),
        }
    }
}

// ---------------------------------------------------------------------------
// 元组
// ---------------------------------------------------------------------------

// 元组的两个格式决策：
//
// 1. **不写元素个数**：元数是类型的一部分（`(u8, u16)` 恒为 2 个元素），写进
//    字节流纯属浪费；这也与 `[T; N]` 的处理方式一致。
// 2. **不写字段数头**：与结构体不同，元组没有 `u16le` 头部。因此
//    `(u8, u16)` 的字节就是 `u8` 的字节接 `u16` 的字节，没有 2 字节前缀。
//
// 这意味着「元组的线格式 == 去掉字段数头的元组结构体」。反过来说，把
// `struct Pair(u8, u16)` 改成普通结构体（具名或带头部）会改变字节，属于不兼容
// 变更；而元组与元组结构体之间可以互读（因为单字段元组结构体是透明的，
// 多字段元组结构体则带 `u16le` 头部，二者不同）。
//
// 上限是 12 元：标准库的 `Debug` 等 trait 也只覆盖到 12 元，超过该元数请改用
// 结构体（可读性与指纹稳定性都更好）。

/// 为 1～12 元组批量实现 `Encode` / `Decode`。
///
/// 元组**不写元素个数**：元数由类型决定，与 `[T; N]` 同理。各元素按序直接
/// 写出，因此元组的线格式与「按字段顺序排列的结构体去掉了字段数头」相同。
///
/// 指纹里带上完整类型名拼接（`concat!("tuple", ...)`），使不同元数 / 不同元素
/// 类型的元组得到不同指纹。
macro_rules! impl_tuple {
    ($(($idx:tt, $ty:ident)),+ $(,)?) => {
        /// 元组编码：按顺序写各元素，无长度 / 个数前缀。
        impl<$($ty: Encode),+> Encode for ($($ty,)+) {
            const FINGERPRINT: u64 = crate::fingerprint(
                concat!("tuple", stringify!($($ty),+)),
                &[$($ty::FINGERPRINT),+],
            );
            const KIND: u64 = crate::fingerprint_combine(
                crate::fingerprint_init("tuple"),
                &[$($ty::KIND),+],
            );

            /// 各元素长度之和。
            #[inline]
            fn encoded_len(&self) -> Option<usize> {
                let mut len = 0usize;
                $(len = len.checked_add(self.$idx.encoded_len()?)?;)+
                Some(len)
            }

            /// 按索引顺序写各元素。
            #[inline]
            fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
                $(self.$idx.encode(encoder)?;)+
                Ok(())
            }
        }

        /// 元组解码：按索引顺序读各元素。
        impl<'de, $($ty: Decode<'de>),+> Decode<'de> for ($($ty,)+) {
            /// 逐个解码并构造元组。
            #[inline]
            fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
                Ok(($($ty::decode(decoder)?,)+))
            }
        }
    };
}

// 依次为 1 元组到 12 元组生成实现。
impl_tuple!((0, A));
impl_tuple!((0, A), (1, B));
impl_tuple!((0, A), (1, B), (2, C));
impl_tuple!((0, A), (1, B), (2, C), (3, D));
impl_tuple!((0, A), (1, B), (2, C), (3, D), (4, E));
impl_tuple!((0, A), (1, B), (2, C), (3, D), (4, E), (5, F));
impl_tuple!((0, A), (1, B), (2, C), (3, D), (4, E), (5, F), (6, G));
impl_tuple!(
    (0, A),
    (1, B),
    (2, C),
    (3, D),
    (4, E),
    (5, F),
    (6, G),
    (7, H)
);
impl_tuple!(
    (0, A),
    (1, B),
    (2, C),
    (3, D),
    (4, E),
    (5, F),
    (6, G),
    (7, H),
    (8, I)
);
impl_tuple!(
    (0, A),
    (1, B),
    (2, C),
    (3, D),
    (4, E),
    (5, F),
    (6, G),
    (7, H),
    (8, I),
    (9, J)
);
impl_tuple!(
    (0, A),
    (1, B),
    (2, C),
    (3, D),
    (4, E),
    (5, F),
    (6, G),
    (7, H),
    (8, I),
    (9, J),
    (10, K)
);
impl_tuple!(
    (0, A),
    (1, B),
    (2, C),
    (3, D),
    (4, E),
    (5, F),
    (6, G),
    (7, H),
    (8, I),
    (9, J),
    (10, K),
    (11, L)
);

// ---------------------------------------------------------------------------
// 智能指针与包装类型
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Bytes（批量字节缓冲区）
// ---------------------------------------------------------------------------

/// `Bytes<Vec<u8>>` 的编码：一次批量写入，线格式与 `Vec<u8>` 完全相同。
///
/// 指纹刻意取 `<Vec<u8> as Encode>::FINGERPRINT`，因此 `Bytes<Vec<u8>>` 与
/// `Vec<u8>` 可以互换读写，加不加包装不影响 schema 兼容性。
#[cfg(feature = "alloc")]
impl Encode for crate::Bytes<Vec<u8>> {
    const FINGERPRINT: u64 = <Vec<u8> as Encode>::FINGERPRINT;
    const KIND: u64 = <Vec<u8> as Encode>::KIND;

    /// 长度前缀 + 载荷长度，一次算清。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let len = self.0.len();
        Some(varint_len(len as u64) + len)
    }

    /// 调用 `write_bytes`，避免逐字节走元素级编码。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_bytes(&self.0)
    }
}

/// `Bytes<Vec<u8>>` 的解码：一次性读取并拷贝为一个 `Vec`。
#[cfg(feature = "alloc")]
impl<'de> Decode<'de> for crate::Bytes<Vec<u8>> {
    /// 读长度前缀 + 载荷并转换为 `Vec<u8>`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(crate::Bytes(decoder.read_bytes()?.to_vec()))
    }
}

/// `Bytes<&[u8]>` 的编码：与 `Bytes<Vec<u8>>` 同一线格式（借用不需拷贝）。
#[cfg(feature = "alloc")]
impl Encode for crate::Bytes<&[u8]> {
    const FINGERPRINT: u64 = <Vec<u8> as Encode>::FINGERPRINT;
    const KIND: u64 = <Vec<u8> as Encode>::KIND;

    /// 长度前缀 + 载荷长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let len = self.0.len();
        Some(varint_len(len as u64) + len)
    }

    /// 批量写入载荷。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_bytes(self.0)
    }
}

/// `Bytes<&[u8]>` 的零拷贝解码：返回指向输入缓冲区的切片。
#[cfg(feature = "alloc")]
impl<'de> Decode<'de> for crate::Bytes<&'de [u8]> {
    /// 直接借用输入中的载荷部分。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(crate::Bytes(decoder.read_bytes()?))
    }
}

/// `Bytes<Box<[u8]>>` 的编码：与 `Bytes<Vec<u8>>` 同一线格式。
#[cfg(feature = "alloc")]
impl Encode for crate::Bytes<Box<[u8]>> {
    const FINGERPRINT: u64 = <Vec<u8> as Encode>::FINGERPRINT;
    const KIND: u64 = <Vec<u8> as Encode>::KIND;

    /// 长度前缀 + 载荷长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let len = self.0.len();
        Some(varint_len(len as u64) + len)
    }

    /// 批量写入载荷。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_bytes(&self.0)
    }
}

/// `Bytes<Box<[u8]>>` 的解码：读取后拷贝并收窄为 boxed slice。
#[cfg(feature = "alloc")]
impl<'de> Decode<'de> for crate::Bytes<Box<[u8]>> {
    /// 读载荷并转为 `Box<[u8]>`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(crate::Bytes(
            decoder.read_bytes()?.to_vec().into_boxed_slice(),
        ))
    }
}

/// `Bytes<[u8; N]>` 的编码：`N` 由类型决定，因此**不写长度前缀**。
///
/// 定长场景（哈希值、MAC、UUID）下省掉长度字节；代价是与 `Vec<u8>` 的
/// 线格式不兼容（后者带长度前缀）。
impl<const N: usize> Encode for crate::Bytes<[u8; N]> {
    const FINGERPRINT: u64 = <[u8; N] as Encode>::FINGERPRINT;
    const KIND: u64 = <[u8; N] as Encode>::KIND;

    /// 恒为 N 字节。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(N)
    }

    /// 原始写入 N 字节，无长度前缀。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_raw(&self.0)
    }
}

/// `Bytes<[u8; N]>` 的解码：读固定 N 字节并拷贝进数组。
impl<'de, const N: usize> Decode<'de> for crate::Bytes<[u8; N]> {
    /// 读 N 字节构造定长数组。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let bytes = decoder.read_raw(N)?;
        let mut out = [0u8; N];
        out.copy_from_slice(bytes);
        Ok(crate::Bytes(out))
    }
}

/// `Box<T>` 的编码：透明转发（不写任何「指针」信息，内容即线格式）。
#[cfg(feature = "alloc")]
impl<T: Encode + ?Sized> Encode for Box<T> {
    const FINGERPRINT: u64 = T::FINGERPRINT;
    const KIND: u64 = T::KIND;

    /// 返回内部值的长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        (**self).encoded_len()
    }

    /// 转发给内部值。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        (**self).encode(encoder)
    }
}

/// `Box<T>` 的解码：解码内部值后装箱。
#[cfg(feature = "alloc")]
impl<'de, T: Decode<'de>> Decode<'de> for Box<T> {
    /// 解码并装箱。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(Box::new(T::decode(decoder)?))
    }
}

/// `Rc<T>` 的编码：透明转发（共享所有权不体现在线格式上）。
#[cfg(feature = "alloc")]
impl<T: Encode + ?Sized> Encode for Rc<T> {
    const FINGERPRINT: u64 = T::FINGERPRINT;
    const KIND: u64 = T::KIND;

    /// 返回内部值的长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        (**self).encoded_len()
    }

    /// 转发给内部值。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        (**self).encode(encoder)
    }
}

/// `Rc<T>` 的解码：解码内部值后包进新的 `Rc`。
///
/// 注意：若原结构中有多处共享同一个 `Rc`，解码后会得到各自独立的副本
/// （线格式不做指针去重）。
#[cfg(feature = "alloc")]
impl<'de, T: Decode<'de>> Decode<'de> for Rc<T> {
    /// 解码并包装为 `Rc`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(Rc::new(T::decode(decoder)?))
    }
}

/// `Arc<T>` 的编码：透明转发。
#[cfg(feature = "alloc")]
impl<T: Encode + ?Sized> Encode for Arc<T> {
    const FINGERPRINT: u64 = T::FINGERPRINT;
    const KIND: u64 = T::KIND;

    /// 返回内部值的长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        (**self).encoded_len()
    }

    /// 转发给内部值。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        (**self).encode(encoder)
    }
}

/// `Arc<T>` 的解码：解码内部值后包进新的 `Arc`（同样不做共享去重）。
#[cfg(feature = "alloc")]
impl<'de, T: Decode<'de>> Decode<'de> for Arc<T> {
    /// 解码并包装为 `Arc`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(Arc::new(T::decode(decoder)?))
    }
}

/// `Cow<'a, T>` 的编码：透明转发（借用与拥有两种形态线格式相同）。
#[cfg(feature = "alloc")]
impl<'a, T> Encode for Cow<'a, T>
where
    T: ToOwned + ?Sized + Encode,
{
    const FINGERPRINT: u64 = T::FINGERPRINT;
    const KIND: u64 = T::KIND;

    /// 返回内部值的长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.as_ref().encoded_len()
    }

    /// 转发给内部值。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.as_ref().encode(encoder)
    }
}

/// `Cow<'de, T>` 的解码：总是解出拥有所有权的形态。
///
/// 解码器拿不到「原值当时是否为借用」的信息，因此统一返回 `Cow::Owned`；
/// 逻辑值相同，代价是一次分配。
#[cfg(feature = "alloc")]
impl<'de, T> Decode<'de> for Cow<'de, T>
where
    T: ToOwned + ?Sized,
    T::Owned: Decode<'de>,
{
    /// 解码为拥有所有权的 `Cow`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(Cow::Owned(T::Owned::decode(decoder)?))
    }
}

/// `PhantomData<T>` 的编码：不写任何字节（纯类型层面的标记）。
impl<T: Encode> Encode for core::marker::PhantomData<T> {
    /// 恒为 0 字节。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(0)
    }

    /// 不写字节。
    #[inline]
    fn encode<W: Writer>(&self, _encoder: &mut Encoder<W>) -> Result<(), Error> {
        Ok(())
    }
}

/// `PhantomData<T>` 的解码：不读字节，直接构造。
impl<'de, T> Decode<'de> for core::marker::PhantomData<T> {
    /// 直接返回 `PhantomData`。
    #[inline]
    fn decode<R: Reader<'de>>(_decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(core::marker::PhantomData)
    }
}

/// `Wrapping<T>` 的编码：透明转发（回绕语义只影响运算，不影响字节）。
impl<T: Encode> Encode for core::num::Wrapping<T> {
    const FINGERPRINT: u64 = T::FINGERPRINT;

    /// 返回内部值的长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.0.encoded_len()
    }

    /// 转发给内部值。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.0.encode(encoder)
    }
}

/// `Wrapping<T>` 的解码：解码并包装。
impl<'de, T: Decode<'de>> Decode<'de> for core::num::Wrapping<T> {
    /// 解码并包装为 `Wrapping`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(core::num::Wrapping(T::decode(decoder)?))
    }
}

/// `Reverse<T>` 的编码：透明转发（仅改变比较顺序，不改变字节）。
impl<T: Encode> Encode for core::cmp::Reverse<T> {
    const FINGERPRINT: u64 = T::FINGERPRINT;

    /// 返回内部值的长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.0.encoded_len()
    }

    /// 转发给内部值。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.0.encode(encoder)
    }
}

/// `Reverse<T>` 的解码：解码并包装。
impl<'de, T: Decode<'de>> Decode<'de> for core::cmp::Reverse<T> {
    /// 解码并包装为 `Reverse`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(core::cmp::Reverse(T::decode(decoder)?))
    }
}

/// `Cell<T>` 的编码：读取当前值后转发（要求 `T: Copy`）。
impl<T: Copy + Encode> Encode for core::cell::Cell<T> {
    /// 返回当前值的长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.get().encoded_len()
    }

    /// 取当前值编码。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.get().encode(encoder)
    }
}

/// `Cell<T>` 的解码：解码后放入新的 `Cell`。
impl<'de, T: Decode<'de>> Decode<'de> for core::cell::Cell<T> {
    /// 解码并构造 `Cell`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(core::cell::Cell::new(T::decode(decoder)?))
    }
}

/// `RefCell<T>` 的编码：借用内部值后转发。
impl<T: Encode> Encode for core::cell::RefCell<T> {
    /// 返回内部值长度（借用期间计算）。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.borrow().encoded_len()
    }

    /// 借用并转发编码。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.borrow().encode(encoder)
    }
}

/// `RefCell<T>` 的解码：解码后放入新的 `RefCell`。
impl<'de, T: Decode<'de>> Decode<'de> for core::cell::RefCell<T> {
    /// 解码并构造 `RefCell`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(core::cell::RefCell::new(T::decode(decoder)?))
    }
}

// ---------------------------------------------------------------------------
// 非零整数
// ---------------------------------------------------------------------------

// 类型不变量在解码侧的维护：这是「零字段元数据」格式的安全底线。
//
// 线格式不携带任何类型标记，因此解码器看到的就是一串裸字节。一旦解码器按
// 「编码器不会产生非法值」这一假设跳过校验，损坏或被篡改的数据就能构造出
// 违反类型不变量的值（值为 0 的 `NonZero`、非法 `char`、含内部 NUL 的
// `CString`、纳秒溢出的 `Duration`……），进而在下游触发除零、越界或 UB。
//
// 因此本模块对所有带不变量的类型都在 `decode` 里重新校验：
// * `NonZero*` —— `new` 返回 `None` 时报 `ErrorKind::NonZero`；
// * `char` —— `from_u32` 返回 `None` 时报 `InvalidChar`；
// * `CString` —— `CString::new` 失败时报 `Custom`；
// * `Duration` / `SystemTime` —— 纳秒范围与时间戳溢出都显式检查；
// * `Path` / `OsStr` —— 编码期就拒绝非 UTF-8 内容（线格式只承载字符串）。
//
// 这些检查的成本可以忽略：它们只在对应的类型出现时才执行，且都是常数时间。

/// 为全部 `NonZero*` 类型批量实现 `Encode` / `Decode`。
///
/// 编码时退化为内部整数（不写额外字节）；解码时必须重新校验非零约束，
/// 零值会返回 [`ErrorKind::NonZero`]。这保证类型不变量即使面对损坏输入也成立。
macro_rules! impl_nonzero {
    ($($ty:ty => $inner:ty),* $(,)?) => {
        $(
            /// `NonZero` 整数的编码：透明转发内部整数。
            impl Encode for $ty {
                /// 与内部整数等长。
                #[inline]
                fn encoded_len(&self) -> Option<usize> {
                    self.get().encoded_len()
                }

                /// 转发给内部整数。
                #[inline]
                fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
                    self.get().encode(encoder)
                }
            }

            /// `NonZero` 整数的解码：解码后校验非零。
            impl<'de> Decode<'de> for $ty {
                /// 解码内部整数并 `new`，零值报错。
                #[inline]
                fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
                    let value = <$inner>::decode(decoder)?;
                    <$ty>::new(value).ok_or_else(|| decoder.err(ErrorKind::NonZero))
                }
            }
        )*
    };
}

// 12 种 NonZero 类型（无符号 + 有符号，含平台字宽版本）。
impl_nonzero!(
    core::num::NonZeroU8 => u8,
    core::num::NonZeroU16 => u16,
    core::num::NonZeroU32 => u32,
    core::num::NonZeroU64 => u64,
    core::num::NonZeroU128 => u128,
    core::num::NonZeroUsize => usize,
    core::num::NonZeroI8 => i8,
    core::num::NonZeroI16 => i16,
    core::num::NonZeroI32 => i32,
    core::num::NonZeroI64 => i64,
    core::num::NonZeroI128 => i128,
    core::num::NonZeroIsize => isize,
);

// ---------------------------------------------------------------------------
// 时间
// ---------------------------------------------------------------------------

// 时间编码的两个关键细节：
//
// 1. `Duration` 拆成「秒 + 亚秒纳秒」两个无符号 varint，而不是「总纳秒数」。
//    `Duration::MAX` 的总纳秒数超出 `u64`，拆开就没有溢出风险；同时也与
//    `Duration::new(secs, nanos)` 的结构一一对应，解码端不必做除法还原。
//
// 2. `SystemTime` 支持纪元之前的时间，因此秒部分用 zigzag。负时间戳的规范化
//    是这里最容易出错的边界：对「纪元前 10.5 秒」这样的值，编码为
//    `zigzag(-11)` + `varint(5e8)`，即「向上取整到负秒 + 剩余纳秒」，保证
//    纳秒部分恒为非负、且每个时刻只有唯一表示（否则同一个时刻会有多种字节，
//    破坏「同值同字节」的可比较性）。
//
// 解码侧的防护：
// * 纳秒必须 < 1e9，否则 `Duration::new` 会 panic（它会做进位归一化）；
// * `SystemTime` 的加减全部用 `checked_*`，因为 `i64::MIN` 秒这类极端值会超出
//   其表示范围；超出时报 `Custom` 而不是 panic。

/// `Duration` 的编码：`varint(秒)` + `varint(纳秒)`。
///
/// 拆成两个 unsigned varint 而不是「总纳秒数」：`Duration::MAX` 的总纳秒数
/// 会溢出 `u64`，而「秒 + 亚秒纳秒」天然无溢出，且结构上直接对应
/// `Duration::new(secs, nanos)`。
impl Encode for Duration {
    /// 两个 varint 的字节数之和。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(varint_len(self.as_secs()) + varint_len(self.subsec_nanos() as u64))
    }

    /// 先写秒，再写亚秒纳秒。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_varint(self.as_secs())?;
        encoder.write_varint(self.subsec_nanos() as u64)
    }
}

/// `Duration` 的解码：读秒与纳秒，并校验纳秒 < 10^9。
///
/// 若不校验，`Duration::new` 会 panic（纳秒进位除零问题），因此必须在解码阶段
/// 拦住非法值。
impl<'de> Decode<'de> for Duration {
    /// 读秒与纳秒并构造 `Duration`。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let secs = decoder.read_varint()?;
        let nanos = decoder.read_varint()?;
        if nanos >= 1_000_000_000 {
            return Err(decoder.err(ErrorKind::Custom("invalid Duration nanoseconds")));
        }
        Ok(Duration::new(secs, nanos as u32))
    }
}

/// `SystemTime` 的编码：相对 UNIX 纪元的「有符号秒 + 正纳秒」。
///
/// 负时间戳（纪元之前）的处理是这里的边界重点：
/// * 恰好落在整秒上：写 `-secs` 与 `0`；
/// * 落在亚秒区间：写成 `-(secs + 1)` + `(10^9 - nanos)`，从而让纳秒部分始终
///   为非负，避免出现「负秒 + 正纳秒」之外的第三种表示。
///
/// 这样任意时刻只有唯一编码，解码端也能精确还原。
#[cfg(feature = "std")]
impl Encode for SystemTime {
    /// 编码为 `zigzag(秒) + varint(纳秒)`。
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        match self.duration_since(UNIX_EPOCH) {
            Ok(duration) => {
                encoder.write_zigzag(duration.as_secs() as i64)?;
                encoder.write_varint(duration.subsec_nanos() as u64)
            }
            Err(err) => {
                let duration = err.duration();
                let secs = duration.as_secs() as i64;
                let nanos = duration.subsec_nanos();
                if nanos == 0 {
                    encoder.write_zigzag(-secs)?;
                    encoder.write_varint(0)
                } else {
                    encoder.write_zigzag(-secs - 1)?;
                    encoder.write_varint((1_000_000_000 - nanos) as u64)
                }
            }
        }
    }
}

/// `SystemTime` 的解码：按「有符号秒 + 纳秒」重建时刻。
///
/// 所有运算都用 `checked_add` / `checked_sub`，因为极端值（例如 `i64::MIN` 秒）
/// 会超出 `SystemTime` 能表示的范围；此时返回
/// [`ErrorKind::Custom`] 而不是 panic。
#[cfg(feature = "std")]
impl<'de> Decode<'de> for SystemTime {
    /// 读秒与纳秒并重建 `SystemTime`。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let secs = decoder.read_zigzag()?;
        let nanos = decoder.read_varint()?;
        if nanos >= 1_000_000_000 {
            return Err(decoder.err(ErrorKind::Custom("invalid SystemTime nanoseconds")));
        }
        let base = if secs >= 0 {
            UNIX_EPOCH.checked_add(Duration::new(secs as u64, 0))
        } else {
            // `-secs` 在 secs == i64::MIN 时会溢出，故先加 1 取反再加 1，
            // 用无符号运算得到绝对值。
            let magnitude = (-(secs + 1)) as u64 + 1;
            UNIX_EPOCH.checked_sub(Duration::new(magnitude, 0))
        };
        let base = base.ok_or_else(|| decoder.err(ErrorKind::Custom("SystemTime overflow")))?;
        base.checked_add(Duration::from_nanos(nanos))
            .ok_or_else(|| decoder.err(ErrorKind::Custom("SystemTime overflow")))
    }
}

// ---------------------------------------------------------------------------
// 网络
// ---------------------------------------------------------------------------

// 网络地址的编码选择：**显式族标记**，而不是靠长度推断。
//
// 为什么不能用「4 字节就是 v4、16 字节就是 v6」：
// * 在 `Option<IpAddr>` 里，前缀已被 tag 占用，长度推断拿不到边界；
// * 在序列里，相邻元素之间没有分隔符，长度推断会误吞下一个元素的字节。
//
// 因此统一写成「1 字节族标记（4 或 6）+ 定长地址字节」。这和 `Option` 的 tag
// 是同一思路：自描述的成本是 1 字节，换来的是可组合性。
//
// `SocketAddr` 在此基础上追加端口；v6 还要追加 `flowinfo` 与 `scope_id`，两者
// 都用 varint（绝大多数场景为 0，只占 1 字节）。解码时这些值都要 `try_from`：
// 端口是 `u16`，flowinfo / scope_id 是 `u32`，超出宽度必须报 `VarintOverflow`，
// 而不是截断成错误地址。

/// `IpAddr` 的编码：`4` + 4 字节，或 `6` + 16 字节。
///
/// 用 1 字节显式族标记，而不是靠长度推断：长度推断在 `Option` / 序列等
/// 嵌套场景下无法可靠工作。
impl Encode for IpAddr {
    /// V4 占 5 字节，V6 占 17 字节。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        Some(match self {
            IpAddr::V4(_) => 5,
            IpAddr::V6(_) => 17,
        })
    }

    /// 写族标记与地址字节。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        match self {
            IpAddr::V4(addr) => {
                encoder.write_u8(4)?;
                encoder.write_raw(&addr.octets())
            }
            IpAddr::V6(addr) => {
                encoder.write_u8(6)?;
                encoder.write_raw(&addr.octets())
            }
        }
    }
}

/// `IpAddr` 的解码：按族标记读 4 或 16 字节。
impl<'de> Decode<'de> for IpAddr {
    /// 读族标记与地址字节。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        match decoder.read_u8()? {
            4 => {
                let bytes = decoder.read_raw(4)?;
                Ok(IpAddr::V4(Ipv4Addr::new(
                    bytes[0], bytes[1], bytes[2], bytes[3],
                )))
            }
            6 => {
                let bytes = decoder.read_raw(16)?;
                let mut octets = [0u8; 16];
                octets.copy_from_slice(bytes);
                Ok(IpAddr::V6(Ipv6Addr::from(octets)))
            }
            other => Err(decoder.err(ErrorKind::InvalidTag { got: other, max: 6 })),
        }
    }
}

/// `SocketAddr` 的编码：族标记 + IP 字节 + 端口（V6 还有流标签与 scope id）。
///
/// 端口 / 流标签 / scope id 都用 varint，常见端口号（< 16384）只占 2 字节。
impl Encode for SocketAddr {
    /// 按族计算精确长度。
    fn encoded_len(&self) -> Option<usize> {
        Some(match self {
            SocketAddr::V4(addr) => 1 + 4 + varint_len(addr.port() as u64),
            SocketAddr::V6(addr) => {
                1 + 16
                    + varint_len(addr.port() as u64)
                    + varint_len(addr.flowinfo() as u64)
                    + varint_len(addr.scope_id() as u64)
            }
        })
    }

    /// 写族标记、IP 字节与各数值字段。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        match self {
            SocketAddr::V4(addr) => {
                encoder.write_u8(4)?;
                encoder.write_raw(&addr.ip().octets())?;
                encoder.write_varint(addr.port() as u64)
            }
            SocketAddr::V6(addr) => {
                encoder.write_u8(6)?;
                encoder.write_raw(&addr.ip().octets())?;
                encoder.write_varint(addr.port() as u64)?;
                encoder.write_varint(addr.flowinfo() as u64)?;
                encoder.write_varint(addr.scope_id() as u64)
            }
        }
    }
}

/// `SocketAddr` 的解码：按族标记读取对应字段。
///
/// 端口 / flowinfo / scope_id 都用 `try_from` 校验宽度，越界时报
/// [`ErrorKind::VarintOverflow`]（这些都是 `u16` / `u32` 字段）。
impl<'de> Decode<'de> for SocketAddr {
    /// 读族标记与各字段。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        match decoder.read_u8()? {
            4 => {
                let bytes = decoder.read_raw(4)?;
                let ip = Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]);
                let port = u16::try_from(decoder.read_varint()?)
                    .map_err(|_| decoder.err(ErrorKind::VarintOverflow))?;
                Ok(SocketAddr::V4(SocketAddrV4::new(ip, port)))
            }
            6 => {
                let bytes = decoder.read_raw(16)?;
                let mut octets = [0u8; 16];
                octets.copy_from_slice(bytes);
                let ip = Ipv6Addr::from(octets);
                let port = u16::try_from(decoder.read_varint()?)
                    .map_err(|_| decoder.err(ErrorKind::VarintOverflow))?;
                let flowinfo = u32::try_from(decoder.read_varint()?)
                    .map_err(|_| decoder.err(ErrorKind::VarintOverflow))?;
                let scope_id = u32::try_from(decoder.read_varint()?)
                    .map_err(|_| decoder.err(ErrorKind::VarintOverflow))?;
                Ok(SocketAddr::V6(SocketAddrV6::new(
                    ip, port, flowinfo, scope_id,
                )))
            }
            other => Err(decoder.err(ErrorKind::InvalidTag { got: other, max: 6 })),
        }
    }
}

// ---------------------------------------------------------------------------
// 路径与 OS 字符串
// ---------------------------------------------------------------------------

// 路径与 OS 字符串的编码约束：**只支持 UTF-8 内容**。
//
// 这是有意的限制，而不是遗漏：
// * Unix 上 `Path` 本质是任意字节串（`OsStrExt::as_bytes`），可能不是 UTF-8；
// * Windows 上 `OsStr` 是 WTF-8 编码的 UTF-16，可能含未配对代理项。
//
// 若把这些字节原样写进线格式，就需要额外的「是否 UTF-8」标记，否则解码端无法
// 知道该用哪种解释；而且跨平台传输时两种表示并不同构。因此这里选择在编码期
// 直接拒绝：`to_str()` 返回 `None` 就报 `ErrorKind::Unsupported`，绝不悄悄
// 做有损转换（有损转换会让路径指向不同文件，属于静默错误）。
//
// `CStr` / `CString` 则走另一条路：C 字符串天然是「不含内部 NUL 的字节序列」，
// 因此按 `varint(len) + 原始字节` 编码，解码时再校验不含内部 NUL。

/// `Path` 的编码：按 UTF-8 字符串写出。
///
/// 路径在 Unix 上本质是任意字节串，Windows 上可能是非 UTF-8 的 UTF-16，
/// 因此这里明确只支持可转成 `&str` 的路径；否则返回
/// [`ErrorKind::Unsupported`]，绝不悄悄丢失信息。
#[cfg(feature = "std")]
impl Encode for Path {
    /// 无法转成 UTF-8 时返回 `None`（表示长度不可预计算）。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.to_str().and_then(|s| s.encoded_len())
    }

    /// 以字符串形式写出路径。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        let s = self
            .to_str()
            .ok_or_else(|| Error::new(ErrorKind::Unsupported("non-UTF-8 path")))?;
        encoder.write_str(s)
    }
}

/// `PathBuf` 的编码：委托给 `Path`。
#[cfg(feature = "std")]
impl Encode for PathBuf {
    /// 委托给 `Path`。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.as_path().encoded_len()
    }

    /// 委托给 `Path`。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.as_path().encode(encoder)
    }
}

/// `PathBuf` 的解码：从 UTF-8 字符串构造。
#[cfg(feature = "std")]
impl<'de> Decode<'de> for PathBuf {
    /// 读字符串并转换。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(PathBuf::from(decoder.read_str()?))
    }
}

/// `OsStr` 的编码：与 `Path` 相同，仅支持 UTF-8 内容。
#[cfg(feature = "std")]
impl Encode for OsStr {
    /// 非 UTF-8 时返回 `None`。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.to_str().and_then(|s| s.encoded_len())
    }

    /// 以字符串形式写出。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        let s = self
            .to_str()
            .ok_or_else(|| Error::new(ErrorKind::Unsupported("non-UTF-8 OsStr")))?;
        encoder.write_str(s)
    }
}

/// `OsString` 的编码：委托给 `OsStr`。
#[cfg(feature = "std")]
impl Encode for OsString {
    /// 委托给 `OsStr`。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.as_os_str().encoded_len()
    }

    /// 委托给 `OsStr`。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.as_os_str().encode(encoder)
    }
}

/// `OsString` 的解码：从 UTF-8 字符串构造。
#[cfg(feature = "std")]
impl<'de> Decode<'de> for OsString {
    /// 读字符串并转换。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(OsString::from(decoder.read_str()?))
    }
}

/// `CStr` 的编码：`varint(len)` + 不含结尾 NUL 的原始字节。
///
/// `CStr::to_bytes()` 不含结尾的 `\0`，因此不需要处理「结尾必须为 NUL」的问题。
#[cfg(feature = "std")]
impl Encode for CStr {
    /// 长度前缀 + 字节长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        let len = self.to_bytes().len();
        varint_len(len as u64).checked_add(len)
    }

    /// 写长度前缀与字节（不含结尾 NUL）。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        encoder.write_bytes(self.to_bytes())
    }
}

/// `CString` 的编码：委托给 `CStr`。
#[cfg(feature = "std")]
impl Encode for CString {
    /// 委托给 `CStr`。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.as_c_str().encoded_len()
    }

    /// 委托给 `CStr`。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        self.as_c_str().encode(encoder)
    }
}

/// `CString` 的解码：读字节并校验不含内部 NUL。
///
/// `CString::new` 会拒绝内部 `\0`（因为 C 字符串以 NUL 结尾，内部 NUL 会截断
/// 语义），这里把该失败映射为 [`ErrorKind::Custom`]。
#[cfg(feature = "std")]
impl<'de> Decode<'de> for CString {
    /// 读字节并构造 `CString`。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        let bytes = decoder.read_bytes()?;
        CString::new(bytes).map_err(|_| decoder.err(ErrorKind::Custom("interior NUL in CString")))
    }
}

// ---------------------------------------------------------------------------
// 锁
// ---------------------------------------------------------------------------

// 锁类型的编码：加锁后按内部值写，**不写任何锁状态**。
//
// 两个刻意的行为：
//
// 1. **中毒即失败**：`Mutex` / `RwLock` 中毒说明此前有线程持锁 panic，内部值
//    可能处于不一致状态。这里返回 `Custom("poisoned Mutex")` 而不是 `unwrap`
//    或「忽略中毒继续读」，避免把潜在损坏的数据写进持久化格式。
// 2. **长度不可预计算时返回 `None`**：`encoded_len` 需要加锁才能读到内部值，
//    加锁失败时返回 `None`（而非猜测一个长度），这样 `to_vec` 会退化为按需
//    增长，而不会因为长度错误导致越界写。
//
// 解码侧则直接构造新的锁，不做任何加锁——此时还没有其它线程能访问它。

/// `Mutex<T>` 的编码：加锁后编码内部值。
///
/// 锁中毒（`poisoned`）说明此前有线程在持锁时 panic，内部状态可能不一致；
/// 这里选择报错而不是 `unwrap`，避免把潜在损坏的数据写出去。
#[cfg(feature = "std")]
impl<T: Encode> Encode for Mutex<T> {
    /// 加锁失败时返回 `None`（长度未知）。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.lock().ok()?.encoded_len()
    }

    /// 加锁后转发编码。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        let guard = self
            .lock()
            .map_err(|_| Error::new(ErrorKind::Custom("poisoned Mutex")))?;
        guard.encode(encoder)
    }
}

/// `Mutex<T>` 的解码：解码后放入新的互斥锁。
#[cfg(feature = "std")]
impl<'de, T: Decode<'de>> Decode<'de> for Mutex<T> {
    /// 解码并构造 `Mutex`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(Mutex::new(T::decode(decoder)?))
    }
}

/// `RwLock<T>` 的编码：获取读锁后编码内部值（中毒时同样报错）。
#[cfg(feature = "std")]
impl<T: Encode> Encode for RwLock<T> {
    /// 读锁失败时返回 `None`。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        self.read().ok()?.encoded_len()
    }

    /// 读锁后转发编码。
    #[inline]
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error> {
        let guard = self
            .read()
            .map_err(|_| Error::new(ErrorKind::Custom("poisoned RwLock")))?;
        guard.encode(encoder)
    }
}

/// `RwLock<T>` 的解码：解码后放入新的读写锁。
#[cfg(feature = "std")]
impl<'de, T: Decode<'de>> Decode<'de> for RwLock<T> {
    /// 解码并构造 `RwLock`。
    #[inline]
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error> {
        Ok(RwLock::new(T::decode(decoder)?))
    }
}
