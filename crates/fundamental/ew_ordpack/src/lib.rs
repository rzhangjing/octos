//! # ew_ordpack
//!
//! 由 schema 驱动的序列化框架：二进制模式在线格式中不携带字段元数据，
//! JSON 模式则直接使用纯 JSON。
//!
//! 每个派生类型必须从三种模式中显式选择一种：`compat`、`json` 或 `struct`。
//! `compat` 写字段数与 8 字节负载长度，`json` 直接使用纯 JSON，`struct` 使用
//! 固定宽度字段与 `u32le` 负载长度。枚举只能使用 `json`。字段名与字段编号不会
//! 写入二进制模式；解码器完全依据类型定义还原布局。
//!
//! ```no_run
//! use ew_ordpack::{Decode, Encode};
//!
//! #[derive(Encode, Decode)]
//! #[ordpack(compat)]
//! struct User {
//!     id: u64,
//!     name: String,
//!     active: bool,
//! }
//!
//! let user = User { id: 1, name: "ab".into(), active: true };
//! let bytes = ew_ordpack::to_vec(&user).unwrap();
//! // 03 00 | 05 00 00 00 00 00 00 00 | 01 | 02 61 62 | 01
//! let decoded: User = ew_ordpack::from_slice(&bytes).unwrap();
//! ```
//!
//! ## 线格式（v5）
//!
//! | Rust 类型 | 编码方式 |
//! |---|---|
//! | `u8` / `i8` | 原始单字节 |
//! | `u16`..`u128` | LEB128 无符号变长整数（varint） |
//! | `i16`..`i128` | zigzag 变长整数 |
//! | `f32` / `f64` | IEEE-754 位模式，小端 |
//! | `bool` | `0x00` / `0x01` |
//! | `char` | 变长整数表示的 Unicode 标量值 |
//! | `String` / `&str` | `varint(len)` + UTF-8 字节 |
//! | `Vec<T>` / `&[T]` | `varint(len)` + 各元素 |
//! | `[T; N]` | 仅元素，不写长度 |
//! | `Option<T>` | `0x00` / `0x01` + `T` |
//! | 结构体（`compat`） | `u16le(字段数)` + `u64le(负载长度)` + 各字段 |
//! | 结构体（`struct`） | `u32le(负载长度)` + 固定宽度字段 |
//! | 结构体 / 枚举（`json`） | 纯 UTF-8 JSON |
//!
//! 哈希表 / 哈希集合的迭代顺序不稳定，因此逐字节可复现的输出仅对确定性容器
//! （`BTreeMap`、`BTreeSet`）成立；`HashMap` / `HashSet` 需要确定性字节时
//! 必须加 `#[ordpack(sort)]`（见 [`SortedEncode`]）。
//!
//! ## 设计要点
//!
//! * **零字段元数据**：二进制模式不写字段名、不写字段 id，节省空间但要求收发双方
//!   schema 一致；版本兼容由 `#[ordpack(compat)]` 或 `#[ordpack(struct)]` 提供。
//!   JSON 的结构语义由 serde 负责。所有模式都提供 [`Encode::FINGERPRINT`] 用于
//!   加载期校验。
//! * **两级防护**：解码器对长度前缀做「与剩余字节数比较」的校验、对嵌套深度做
//!   [`MAX_DEPTH`] 限制，避免恶意输入触发巨额预分配或栈溢出。
//! * **零拷贝**：借用型目标（`&'de str`、`&'de [u8]`）直接指向输入缓冲区，
//!   不产生额外分配。
//! * **no_std**：关闭 `std` feature 后仅依赖 `core`（配合 `alloc` 使用容器类型）。
//!   `json` feature 需要 `std`，因此不参与 no_std 构建。

#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(not(feature = "unchecked"), forbid(unsafe_code))]
#![deny(unsafe_op_in_unsafe_fn)]

// 只有在 `alloc` feature 打开时才引入堆分配容器；`no_std` + 无 `alloc` 时
// 仅标量与定长数组可用。
#[cfg(feature = "alloc")]
extern crate alloc;

use core::fmt;
use core::marker::PhantomData;

// `derive` feature 打开时把派生宏重新导出到 crate 根部，调用方只需要
// `use ew_ordpack::{Encode, Decode};` 即可同时拿到 trait 和 derive 宏。
#[cfg(feature = "derive")]
pub use ew_ordpack_derive::{Decode, Encode};

mod impls;
mod struct_value;

pub use struct_value::StructValue;

/// 纯 JSON 模式的辅助函数与 serde trait 重导出。
///
/// 通过启用 `json` feature 使用。`#[ordpack(json)]` 类型必须实现
/// [`Serialize`](serde::Serialize) 与
/// [`DeserializeOwned`](serde::de::DeserializeOwned)。
///
/// 纯 JSON 值没有长度前缀，适合作为顶层值或 JSON 类型内部字段；它不能嵌入
/// `compat`（`encoded_len` 为 `None`）或 `struct`（固定宽度约束）。JSON 本身
/// 依靠语法自定界，因此 `from_slice_prefix` 与 `StreamDecoder` 可以处理连续
/// 多个 JSON 值。
#[cfg(feature = "json")]
pub mod json {
    pub use serde::de::DeserializeOwned;
    pub use serde::Serialize;

    use crate::{Encoder, Error, ErrorKind, Writer};

    /// 把 serde 错误转换成本库的统一错误种类。
    pub(crate) fn error_kind(err: &serde_json::Error) -> ErrorKind {
        ErrorKind::Json {
            line: u32::try_from(err.line()).unwrap_or(u32::MAX),
            column: u32::try_from(err.column()).unwrap_or(u32::MAX),
        }
    }

    /// 将 `value` 序列化为纯 JSON 并写入 `encoder`。
    ///
    /// 输出没有任何长度前缀；嵌套在二进制字段中时，解码端依靠 JSON 语法
    /// 判断结束位置。
    pub fn encode<T: Serialize, W: Writer>(
        value: &T,
        encoder: &mut Encoder<W>,
    ) -> Result<(), Error> {
        let bytes = serde_json::to_vec(value).map_err(|err| Error::new(error_kind(&err)))?;
        encoder.write_raw(&bytes)
    }
}

/// 线格式版本号。
///
/// 该常量会参与 [`fingerprint`] 的计算，因此任何线格式变更都会让已存储的
/// 指纹全部失效，从而在加载阶段就能发现「旧数据 + 新编码器」这种不匹配。
///
/// v2：`compat` 的负载长度由 varint 改为固定 8 字节小端 `u64`。
/// v3：删除默认字段数模式和 transparent，只保留 `packed` / `compat`；
/// 枚举只能使用 `packed`。
/// v4：新增 `json`（纯 JSON）与 `struct`（固定宽度 + `u32le` 负载长度）；
/// 派生类型的指纹加入模式标记。
/// v5：移除 `packed` 模式；枚举只能使用 `json`，结构体使用
/// `compat` / `json` / `struct`。
pub const FORMAT_VERSION: u8 = 5;

/// 解码器允许的最大嵌套深度。
///
/// 每个序列、映射、可选值以及枚举载荷都算作一层。超过该深度返回
/// [`ErrorKind::NestingLimit`]。设置上限的原因是解码是递归的：恶意构造的
/// 深层嵌套输入会线性消耗栈空间，最终导致栈溢出而不是可恢复的错误。
pub const MAX_DEPTH: u16 = 128;

/// 单次序列解码允许的零大小元素（ZST）个数上限。
///
/// 零大小类型在线上不占字节，无法用「剩余字节数」限制长度前缀，因此这里给出
/// 一个硬上限（约 1677 万），既防止长度前缀导致的巨量循环，又远大于正常使用场景。
const MAX_ZST_SEQ: usize = 1 << 24;

// ---------------------------------------------------------------------------
// 错误类型
// ---------------------------------------------------------------------------

/// 编码或解码过程中产生的错误。
///
/// 错误由「种类 + 字节偏移」两部分组成：种类用于程序分支判断，偏移用于定位
/// 出错位置（便于排查损坏的数据文件）。错误本身很小（8 字节），可以按值传递。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error {
    /// 错误种类。
    kind: ErrorKind,
    /// 检测到错误时的输入字节偏移；`0` 同时也表示「未知位置」。
    offset: u32,
}

/// [`Error`] 的具体种类。
///
/// 标记为 `#[non_exhaustive]`：后续版本可能新增种类，调用方的 `match` 必须
/// 带上通配分支，从而保持向后兼容。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// 值尚未解码完成，输入就已结束。
    UnexpectedEof,
    /// `bool` 的编码字节不是 `0` 或 `1`。
    InvalidBool(u8),
    /// `char` 不是合法的 Unicode 标量值（例如 UTF-16 代理区）。
    InvalidChar(u32),
    /// 字符串不是合法的 UTF-8。
    InvalidUtf8,
    /// 枚举 tag 超出解码器已知的变体范围。
    InvalidVariant {
        /// 实际读到的 tag。
        got: u64,
        /// 解码器已知的变体个数。
        variants: u64,
    },
    /// 单字节 tag 超出允许范围（用于 `Option` / `Result` / `IpAddr` 等）。
    InvalidTag {
        /// 实际读到的 tag。
        got: u8,
        /// 允许的最大 tag。
        max: u8,
    },
    /// JSON 序列化或语法错误。
    Json {
        /// 出错行号（1 开始）。
        line: u32,
        /// 出错列号（1 开始）。
        column: u32,
    },
    /// 字段数与预期不符（保留用于兼容性错误诊断）。
    FieldCount {
        /// 实际读到的字段数。
        got: u16,
        /// 解码器期望的字段数。
        expected: u16,
    },
    /// 解码所必需的字段缺失（旧数据缺少新字段且该字段没有默认值）。
    MissingField(&'static str),
    /// 长度无法放入 `usize`（在 32 位平台上可能发生）。
    LengthOverflow,
    /// 嵌套深度超过 [`MAX_DEPTH`]。
    NestingLimit,
    /// varint 溢出目标整数类型。
    VarintOverflow,
    /// 输出缓冲区空间不足。
    BufferFull,
    /// 值解码完成后输入仍有剩余字节。
    TrailingBytes,
    /// `NonZero*` 类型解码出了零。
    NonZero,
    /// 该值无法用线格式表示（例如非 UTF-8 的路径）。
    Unsupported(&'static str),
    /// 用户自定义编解码器返回的失败。
    Custom(&'static str),
    /// 底层 reader 报错。
    #[cfg(feature = "std")]
    Io(std::io::ErrorKind),
}

impl Error {
    /// 创建一个不带位置信息的错误（偏移记为 0）。
    #[inline]
    pub const fn new(kind: ErrorKind) -> Self {
        Self { kind, offset: 0 }
    }

    /// 在指定字节偏移处创建一个错误。
    #[inline]
    pub const fn at(kind: ErrorKind, offset: u32) -> Self {
        Self { kind, offset }
    }

    /// 返回错误种类。
    #[inline]
    pub const fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// 返回检测到错误时的输入字节偏移（若已知）。
    #[inline]
    pub const fn offset(&self) -> u32 {
        self.offset
    }

    /// 仅当尚未记录偏移时补上 `offset`。
    ///
    /// 标为 `#[cold]`：错误路径不在正常执行流上，这样可以把代码排到一边，
    /// 避免影响热路径的指令缓存。已记录的偏移不会被覆盖，因为越早的位置
    /// 通常越接近真正的出错点。
    #[cold]
    fn with_offset(self, offset: u32) -> Self {
        if self.offset == 0 {
            Self {
                kind: self.kind,
                offset,
            }
        } else {
            self
        }
    }
}

impl fmt::Display for Error {
    /// 输出人类可读的错误描述；偏移信息由调用方按需另行显示。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            ErrorKind::UnexpectedEof => write!(f, "unexpected end of input"),
            ErrorKind::InvalidBool(v) => write!(f, "invalid bool tag {v}"),
            ErrorKind::InvalidChar(v) => write!(f, "invalid char scalar {v:#x}"),
            ErrorKind::InvalidUtf8 => write!(f, "invalid UTF-8"),
            ErrorKind::InvalidVariant { got, variants } => {
                write!(f, "invalid variant tag {got} (expected < {variants})")
            }
            ErrorKind::InvalidTag { got, max } => {
                write!(f, "invalid tag {got} (expected <= {max})")
            }
            ErrorKind::Json { line, column } => {
                write!(f, "JSON error at line {line}, column {column}")
            }
            ErrorKind::FieldCount { got, expected } => {
                write!(f, "field count {got} does not match expected {expected}")
            }
            ErrorKind::MissingField(name) => write!(f, "missing field `{name}`"),
            ErrorKind::LengthOverflow => write!(f, "length does not fit in usize"),
            ErrorKind::NestingLimit => write!(f, "nesting limit exceeded"),
            ErrorKind::VarintOverflow => write!(f, "varint overflow"),
            ErrorKind::BufferFull => write!(f, "output buffer too small"),
            ErrorKind::TrailingBytes => write!(f, "trailing bytes after value"),
            ErrorKind::NonZero => write!(f, "expected non-zero value"),
            ErrorKind::Unsupported(what) => write!(f, "unsupported: {what}"),
            ErrorKind::Custom(what) => write!(f, "custom codec error: {what}"),
            #[cfg(feature = "std")]
            ErrorKind::Io(kind) => write!(f, "I/O error: {kind:?}"),
        }
    }
}

// 只有 `std` 环境下才实现标准错误 trait；`core` 中没有 `std::error::Error`。
#[cfg(feature = "std")]
impl std::error::Error for Error {}

// ---------------------------------------------------------------------------
// 写入器 / 读取器
// ---------------------------------------------------------------------------

/// 字节输出目标（sink）。
///
/// 编码器只依赖该 trait，因此可以输出到 `Vec<u8>`、调用方提供的定长切片
/// （[`SliceWriter`]）或任何自定义目标。实现者必须保证 `write` 要么完整写入，
/// 要么返回错误且不留下部分写入的状态，编码器依赖这一点来维护已写字节计数。
pub trait Writer {
    /// 写入全部字节；缓冲区不足时返回 [`ErrorKind::BufferFull`]。
    fn write(&mut self, bytes: &[u8]) -> Result<(), Error>;

    /// 写入单个字节。
    ///
    /// 默认实现退化为一次单元素切片写入；具体实现（如 `Vec<u8>`、[`SliceWriter`]）
    /// 会覆盖它以避免构造临时切片。
    #[inline]
    fn write_u8(&mut self, value: u8) -> Result<(), Error> {
        self.write(&[value])
    }

    /// 返回剩余可写容量（未知时返回 `None`）。
    ///
    /// 该信息只用于优化，编码正确性不依赖它。
    #[inline]
    fn remaining(&self) -> Option<usize> {
        None
    }
}

// `Vec<u8>` 是容量不受限的写入目标：`extend_from_slice` 会自动扩容，
// 因此永远不会返回 `BufferFull`。
#[cfg(feature = "alloc")]
impl Writer for alloc::vec::Vec<u8> {
    /// 把字节追加到末尾（必要时扩容）。
    #[inline]
    fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.extend_from_slice(bytes);
        Ok(())
    }

    /// 追加单个字节。
    #[inline]
    fn write_u8(&mut self, value: u8) -> Result<(), Error> {
        self.push(value);
        Ok(())
    }

    /// `Vec` 无固定容量上限，剩余空间视为未知。
    #[inline]
    fn remaining(&self) -> Option<usize> {
        None
    }
}

// 允许把 `&mut W` 当作 `Writer` 使用，这样 `Encoder::new(&mut out)` 之类的
// 库内部写法不必为每个具体类型单独泛型化。
impl<W: Writer + ?Sized> Writer for &mut W {
    /// 转发到内部 writer。
    #[inline]
    fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        (**self).write(bytes)
    }

    /// 转发到内部 writer。
    #[inline]
    fn write_u8(&mut self, value: u8) -> Result<(), Error> {
        (**self).write_u8(value)
    }

    /// 转发到内部 writer。
    #[inline]
    fn remaining(&self) -> Option<usize> {
        (**self).remaining()
    }
}

/// 基于可变切片、带游标的位置感知 writer。
///
/// 每次写入都做越界检查；切片写满后返回 [`ErrorKind::BufferFull`]，
/// 且游标不会前进，因此已写内容保持完整（不会出现「写了一半」的状态）。
pub struct SliceWriter<'a> {
    /// 目标缓冲区。
    buf: &'a mut [u8],
    /// 当前写入游标（同时也是已写字节数）。
    pos: usize,
}

impl<'a> SliceWriter<'a> {
    /// 在 `buf` 上创建一个游标从 0 开始的 writer。
    #[inline]
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// 返回目前为止已写入的字节数。
    #[inline]
    pub fn position(&self) -> usize {
        self.pos
    }

    /// 返回已写入的那部分切片（`buf[..pos]`），用于取出编码结果。
    #[inline]
    pub fn written(&self) -> &[u8] {
        &self.buf[..self.pos]
    }
}

impl<'a> Writer for SliceWriter<'a> {
    /// 整段写入；空间不足时返回 `BufferFull` 且不移动游标。
    #[inline]
    fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        // 用加法前先判断是否越界：片长和游标都远小于 usize::MAX，
        // 实际不会溢出，因此这里用简单比较比 checked_add 更省。
        let end = self.pos + bytes.len();
        if end > self.buf.len() {
            return Err(Error::at(ErrorKind::BufferFull, self.pos as u32));
        }
        self.buf[self.pos..end].copy_from_slice(bytes);
        self.pos = end;
        Ok(())
    }

    /// 写入单字节；比走 `write` 少一次切片构造。
    #[inline]
    fn write_u8(&mut self, value: u8) -> Result<(), Error> {
        if self.pos >= self.buf.len() {
            return Err(Error::at(ErrorKind::BufferFull, self.pos as u32));
        }
        self.buf[self.pos] = value;
        self.pos += 1;
        Ok(())
    }

    /// 返回 `buf.len() - pos`，可用于预先判断剩余空间。
    #[inline]
    fn remaining(&self) -> Option<usize> {
        Some(self.buf.len() - self.pos)
    }
}

/// `to_slice` 在 `unchecked` feature 下使用的 writer。
///
/// 总长度已经用 [`Encode::encoded_len`] 校验过一次，因此每次写入都跳过边界检查。
/// 这是纯性能优化路径：一旦 `encoded_len` 不精确，就会越界写内存，所以
/// 只在该类型的 `encoded_len` 保证精确时才应启用 `unchecked`。
#[cfg(feature = "unchecked")]
struct UncheckedWriter<'a> {
    /// 目标缓冲区（长度已由调用方保证足够）。
    buf: &'a mut [u8],
    /// 当前写入游标。
    pos: usize,
}

#[cfg(feature = "unchecked")]
impl<'a> UncheckedWriter<'a> {
    /// 在 `buf` 上创建 writer；调用方负责保证容量充足。
    #[inline]
    fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// 返回目前为止已写入的字节数。
    #[inline]
    fn position(&self) -> usize {
        self.pos
    }
}

#[cfg(feature = "unchecked")]
impl Writer for UncheckedWriter<'_> {
    /// 不做边界检查地整段写入。
    #[inline]
    fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        // SAFETY: `to_slice` 已验证 `buf` 至少有 `encoded_len` 字节，且该类型的
        // 编码器不会写出超过 `encoded_len` 的长度。`pos + bytes.len()` 因此
        // 始终落在 `buf` 之内。
        unsafe {
            core::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                self.buf.as_mut_ptr().add(self.pos),
                bytes.len(),
            );
        }
        self.pos += bytes.len();
        Ok(())
    }

    /// 不做边界检查地写入单字节。
    #[inline]
    fn write_u8(&mut self, value: u8) -> Result<(), Error> {
        // SAFETY: 同 `write`。
        unsafe {
            *self.buf.get_unchecked_mut(self.pos) = value;
        }
        self.pos += 1;
        Ok(())
    }
}

/// 可借用其内容的字节输入源。
///
/// 生命周期参数 `'de` 表示返回的切片与输入同寿命，这是零拷贝解码的基础：
/// `&'de str` / `&'de [u8]` 能直接指向输入缓冲区。
pub trait Reader<'de> {
    /// 精确读取 `len` 字节；不足时返回 [`ErrorKind::UnexpectedEof`]。
    fn read(&mut self, len: usize) -> Result<&'de [u8], Error>;

    /// 读取单个字节。
    #[inline]
    fn read_u8(&mut self) -> Result<u8, Error> {
        Ok(self.read(1)?[0])
    }

    /// 返回剩余可读字节数。
    fn remaining(&self) -> usize;

    /// 如果底层输入是一块连续切片，返回尚未消费的部分。
    ///
    /// 这是纯 JSON 模式在无长度前缀时判断「一个 JSON 值到哪里结束」所需的
    /// 能力。自定义 Reader 若不实现它，仍可用于所有二进制模式；JSON 解码会
    /// 返回 [`ErrorKind::Unsupported`]。
    #[inline]
    fn remaining_slice(&self) -> Option<&'de [u8]> {
        None
    }

    /// 跳过 `len` 字节。
    ///
    /// 默认实现借助 `read` 完成（保持在 trait 约束之内）；具体实现可以覆盖为
    /// 只移动游标的版本，避免不必要的边界检查开销。
    #[inline]
    fn skip(&mut self, len: usize) -> Result<(), Error> {
        self.read(len)?;
        Ok(())
    }

    /// 返回目前为止已消费的字节数；未知时返回 0。
    fn position(&self) -> usize {
        0
    }
}

/// 基于借用切片的 reader。
pub struct SliceReader<'de> {
    /// 输入缓冲区。
    buf: &'de [u8],
    /// 已消费的字节数。
    pos: usize,
}

impl<'de> SliceReader<'de> {
    /// 在 `buf` 上创建游标从 0 开始的 reader。
    #[inline]
    pub fn new(buf: &'de [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// 返回目前为止已消费的字节数。
    #[inline]
    pub fn position(&self) -> usize {
        self.pos
    }
}

impl<'de> Reader<'de> for SliceReader<'de> {
    /// 借用式读取：返回指向输入缓冲区的子切片，不复制数据。
    #[inline]
    fn read(&mut self, len: usize) -> Result<&'de [u8], Error> {
        // `checked_add` 防止 `pos + len` 溢出（长度前缀来自不可信输入时可能极大）。
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| Error::at(ErrorKind::LengthOverflow, self.pos as u32))?;
        if end > self.buf.len() {
            return Err(Error::at(ErrorKind::UnexpectedEof, self.pos as u32));
        }
        let out = &self.buf[self.pos..end];
        self.pos = end;
        Ok(out)
    }

    /// 用 `get` 做一次范围检查，比「先比较长度再索引」少一条分支。
    #[inline]
    fn read_u8(&mut self) -> Result<u8, Error> {
        match self.buf.get(self.pos) {
            Some(&byte) => {
                self.pos += 1;
                Ok(byte)
            }
            None => Err(Error::at(ErrorKind::UnexpectedEof, self.pos as u32)),
        }
    }

    /// 返回剩余字节数。
    #[inline]
    fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    /// 返回尚未消费的切片，供 JSON 等自定界格式解析。
    #[inline]
    fn remaining_slice(&self) -> Option<&'de [u8]> {
        Some(&self.buf[self.pos..])
    }

    /// 只移动游标，不做任何拷贝（跳过多余的尾部字段时使用）。
    #[inline]
    fn skip(&mut self, len: usize) -> Result<(), Error> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| Error::at(ErrorKind::LengthOverflow, self.pos as u32))?;
        if end > self.buf.len() {
            return Err(Error::at(ErrorKind::UnexpectedEof, self.pos as u32));
        }
        self.pos = end;
        Ok(())
    }

    /// 返回已消费字节数。
    #[inline]
    fn position(&self) -> usize {
        self.pos
    }
}

// ---------------------------------------------------------------------------
// 编码器
// ---------------------------------------------------------------------------

/// 面向 [`Writer`] 的编码器。
///
/// 编码器自身维护已写字节数（`pos`），因为部分 `Writer` 实现不提供位置信息。
/// 所有 `write_*` 辅助方法都直接对应 v1 线格式中的一个基本单元，派生代码
/// 只通过它们写字节，从而保证格式集中在一处。
pub struct Encoder<W> {
    /// 底层输出目标。
    writer: W,
    /// 已写字节数，用于 [`Encoder::position`] 与错误偏移。
    pos: usize,
}

impl<W: Writer> Encoder<W> {
    /// 在 `writer` 上创建编码器。
    #[inline]
    pub fn new(writer: W) -> Self {
        Self { writer, pos: 0 }
    }

    /// 取回底层 writer（例如编码完成后取出 `Vec<u8>`）。
    #[inline]
    pub fn into_inner(self) -> W {
        self.writer
    }

    /// 返回目前为止已写入的字节数。
    #[inline]
    pub fn position(&self) -> usize {
        self.pos
    }

    /// 内部单段写入：写入成功后同步更新计数器。
    ///
    /// 只在 `write` 成功时才增加 `pos`，保证失败时计数与实际输出一致。
    #[inline]
    fn put(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.writer.write(bytes)?;
        self.pos += bytes.len();
        Ok(())
    }

    /// 写入一个原始字节。
    #[inline]
    pub fn write_u8(&mut self, value: u8) -> Result<(), Error> {
        self.writer.write_u8(value)?;
        self.pos += 1;
        Ok(())
    }

    /// 写入定长小端 `u16`（用于 `compat` 结构体的字段数）。
    ///
    /// 字段数固定用 2 字节而非 varint：结构体头部长度因此恒定，解码时可以
    /// 无条件读 2 字节，派生代码更简单也更快。
    #[inline]
    pub fn write_u16(&mut self, value: u16) -> Result<(), Error> {
        self.put(&value.to_le_bytes())
    }

    /// 写入定长小端 `u32`（用于 `struct` 的负载长度）。
    #[inline]
    pub fn write_u32_le(&mut self, value: u32) -> Result<(), Error> {
        self.put(&value.to_le_bytes())
    }

    /// 写入定长小端 `u64`（用于 `compat` 的负载长度）。
    ///
    /// 普通 `u64` 字段仍使用 varint 编码；本方法只提供固定宽度写入。
    #[inline]
    pub fn write_u64_le(&mut self, value: u64) -> Result<(), Error> {
        self.put(&value.to_le_bytes())
    }

    /// 写入无符号 LEB128 变长整数。
    ///
    /// 每字节低 7 位存放数据，最高位表示「还有后续字节」。小数值只占 1 字节，
    /// 这是线格式紧凑性的主要来源。
    #[inline]
    pub fn write_varint(&mut self, mut value: u64) -> Result<(), Error> {
        // 常见情况（0..128）直接写一字节，避免进入循环。
        if value < 0x80 {
            return self.write_u8(value as u8);
        }
        while value >= 0x80 {
            // 取低 7 位并置续位标志。
            self.write_u8((value as u8) | 0x80)?;
            value >>= 7;
        }
        self.write_u8(value as u8)
    }

    /// 写入 128 位无符号 LEB128 变长整数。
    ///
    /// 最多 19 字节（128 / 7 向上取整）。
    #[inline]
    pub fn write_varint_u128(&mut self, mut value: u128) -> Result<(), Error> {
        if value < 0x80 {
            return self.write_u8(value as u8);
        }
        while value >= 0x80 {
            self.write_u8((value as u8) | 0x80)?;
            value >>= 7;
        }
        self.write_u8(value as u8)
    }

    /// 写入 zigzag 编码后的有符号整数。
    ///
    /// zigzag 把符号位搬到最低位：`0 -> 0, -1 -> 1, 1 -> 2, -2 -> 3`。
    /// 这样绝对值小的负数也只占很少字节，而直接强转 `u64` 会让负数恒定占 10 字节。
    #[inline]
    pub fn write_zigzag(&mut self, value: i64) -> Result<(), Error> {
        // 右移 63 位得到全 0（非负）或全 1（负数）的掩码，与左移一位的值异或。
        self.write_varint(((value as u64) << 1) ^ ((value >> 63) as u64))
    }

    /// 写入 zigzag 编码后的 128 位有符号整数。
    #[inline]
    pub fn write_zigzag_i128(&mut self, value: i128) -> Result<(), Error> {
        self.write_varint_u128(((value as u128) << 1) ^ ((value >> 127) as u128))
    }

    /// 以小端 IEEE-754 位模式写入 `f32`。
    ///
    /// 用位模式而不是十进制文本，保证 NaN / -0.0 等特殊值可以逐位往返。
    #[inline]
    pub fn write_f32(&mut self, value: f32) -> Result<(), Error> {
        self.put(&value.to_bits().to_le_bytes())
    }

    /// 以小端 IEEE-754 位模式写入 `f64`。
    #[inline]
    pub fn write_f64(&mut self, value: f64) -> Result<(), Error> {
        self.put(&value.to_bits().to_le_bytes())
    }

    /// 写入带长度前缀的字节串（`varint(len)` + 原始字节）。
    #[inline]
    pub fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.write_varint(bytes.len() as u64)?;
        self.put(bytes)
    }

    /// 写入不带长度前缀的原始字节。
    ///
    /// 调用方必须自行保证接收端知道长度（例如定长数组 `[u8; N]` 的 `N`）。
    #[inline]
    pub fn write_raw(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.put(bytes)
    }

    /// 写入带长度前缀的 UTF-8 字符串。
    #[inline]
    pub fn write_str(&mut self, value: &str) -> Result<(), Error> {
        self.write_bytes(value.as_bytes())
    }

    /// 写入序列长度（与字节串长度使用同一种 varint 编码）。
    #[inline]
    pub fn write_len(&mut self, len: usize) -> Result<(), Error> {
        self.write_varint(len as u64)
    }

    /// 写入 `compat` 结构体的字段数。
    #[inline]
    pub fn write_field_count(&mut self, count: u16) -> Result<(), Error> {
        self.write_u16(count)
    }

    /// 写入一个 varint tag（通用辅助方法；派生枚举已改用 JSON 模式）。
    #[inline]
    pub fn write_tag(&mut self, tag: u64) -> Result<(), Error> {
        self.write_varint(tag)
    }
}

// ---------------------------------------------------------------------------
// 解码器
// ---------------------------------------------------------------------------

/// 面向 [`Reader`] 的解码器。
///
/// 除转发读取外，解码器还持有两项全局状态：
/// * `depth`：当前嵌套深度，用于执行 [`MAX_DEPTH`] 限制；
/// * `marker`：把 `'de` 生命周期参数与实际字段关联起来（否则该参数在结构体上
///   是「未使用」的）。
///
/// 注意：`depth` 的递增 / 递减是由各实现通过 [`Decoder::enter`] /
/// [`Decoder::leave`] 手工配对的，因此这些调用必须成对出现，出错提前返回时
/// 也要保证不会残留计数。
pub struct Decoder<'de, R> {
    /// 底层输入源。
    reader: R,
    /// 当前嵌套深度。
    depth: u16,
    /// 绑定 `'de` 生命周期参数的零大小标记。
    marker: PhantomData<&'de [u8]>,
}

impl<'de, R: Reader<'de>> Decoder<'de, R> {
    /// 在 `reader` 上创建解码器，初始深度为 0。
    #[inline]
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            depth: 0,
            marker: PhantomData,
        }
    }

    /// 取回底层 reader。
    #[inline]
    pub fn into_inner(self) -> R {
        self.reader
    }

    /// 返回目前为止已消费的字节数。
    #[inline]
    pub fn consumed(&self) -> usize {
        self.reader.position()
    }

    /// 返回输入中剩余的字节数。
    #[inline]
    pub fn remaining(&self) -> usize {
        self.reader.remaining()
    }

    /// 以当前位置为偏移构造一个错误。
    ///
    /// 标为 `#[cold]` 以保持热路径紧凑。
    #[cold]
    pub fn err(&self, kind: ErrorKind) -> Error {
        Error::at(kind, self.reader.position() as u32)
    }

    /// 构造 [`ErrorKind::MissingField`] 错误。
    #[cold]
    pub fn missing(&self, name: &'static str) -> Error {
        self.err(ErrorKind::MissingField(name))
    }

    /// 精确读取 `len` 字节，并在失败时补上位置偏移。
    #[inline]
    fn read_exact(&mut self, len: usize) -> Result<&'de [u8], Error> {
        self.reader
            .read(len)
            .map_err(|err| err.with_offset(self.reader.position() as u32))
    }

    /// 读取一个字节。
    #[inline]
    pub fn read_u8(&mut self) -> Result<u8, Error> {
        self.reader
            .read_u8()
            .map_err(|err| err.with_offset(self.reader.position() as u32))
    }

    /// 读取定长小端 `u16`（`compat` 结构体的字段数）。
    #[inline]
    pub fn read_u16(&mut self) -> Result<u16, Error> {
        let bytes = self.read_exact(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// 读取定长小端 `u32`（用于 `struct` 的负载长度）。
    #[inline]
    pub fn read_u32_le(&mut self) -> Result<u32, Error> {
        let bytes = self.read_exact(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// 读取定长小端 `u64`（用于 `compat` 的负载长度）。
    ///
    /// 普通 `u64` 字段仍使用 varint 解码；本方法只读取固定宽度头部。
    #[inline]
    pub fn read_u64_le(&mut self) -> Result<u64, Error> {
        let bytes = self.read_exact(8)?;
        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// 读取无符号 LEB128 变长整数。
    ///
    /// 对溢出的处理分两处：
    /// * 已移到第 63 位时，续字节只能是 `0` 或 `1`，否则超出 `u64` 范围；
    /// * 位移超过 63 位仍未终止，同样视为溢出。
    ///
    /// 这两处检查使解码器对任意字节串都不会停滞或产生未定义结果。
    #[inline]
    pub fn read_varint(&mut self) -> Result<u64, Error> {
        let first = self.read_u8()?;
        // 单字节快速路径。
        if first < 0x80 {
            return Ok(first as u64);
        }
        let mut result = (first & 0x7f) as u64;
        let mut shift = 7u32;
        loop {
            let byte = self.read_u8()?;
            // 第 63 位只允许放 1 位有效数据。
            if shift == 63 && byte > 1 {
                return Err(self.err(ErrorKind::VarintOverflow));
            }
            result |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
            shift += 7;
            if shift > 63 {
                return Err(self.err(ErrorKind::VarintOverflow));
            }
        }
    }

    /// 读取 128 位无符号 LEB128 变长整数。
    ///
    /// 与 [`Decoder::read_varint`] 同理，只是边界换成第 126 位（最多 19 字节）。
    #[inline]
    pub fn read_varint_u128(&mut self) -> Result<u128, Error> {
        let first = self.read_u8()?;
        if first < 0x80 {
            return Ok(first as u128);
        }
        let mut result = (first & 0x7f) as u128;
        let mut shift = 7u32;
        loop {
            let byte = self.read_u8()?;
            // 第 126 位之后只剩 2 位有效数据，故续字节最大为 3。
            if shift == 126 && byte > 3 {
                return Err(self.err(ErrorKind::VarintOverflow));
            }
            result |= ((byte & 0x7f) as u128) << shift;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
            shift += 7;
            if shift > 126 {
                return Err(self.err(ErrorKind::VarintOverflow));
            }
        }
    }

    /// 读取 zigzag 编码的有符号整数。
    ///
    /// 逆变换：右移一位得到绝对值部分，最低位为 1 时取反补 1（即 `-(x)`）。
    #[inline]
    pub fn read_zigzag(&mut self) -> Result<i64, Error> {
        let value = self.read_varint()?;
        Ok(((value >> 1) as i64) ^ -((value & 1) as i64))
    }

    /// 读取 zigzag 编码的 128 位有符号整数。
    #[inline]
    pub fn read_zigzag_i128(&mut self) -> Result<i128, Error> {
        let value = self.read_varint_u128()?;
        Ok(((value >> 1) as i128) ^ -((value & 1) as i128))
    }

    /// 从小端 IEEE-754 位模式读取 `f32`。
    #[inline]
    pub fn read_f32(&mut self) -> Result<f32, Error> {
        let bytes = self.read_exact(4)?;
        Ok(f32::from_bits(u32::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3],
        ])))
    }

    /// 从小端 IEEE-754 位模式读取 `f64`。
    #[inline]
    pub fn read_f64(&mut self) -> Result<f64, Error> {
        let bytes = self.read_exact(8)?;
        Ok(f64::from_bits(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ])))
    }

    /// 读取序列长度，并用剩余输入量对其进行校验。
    ///
    /// `min_elem_bytes` 是单个元素在线上的最小字节数（零大小元素传 `0`）。
    /// 该校验是抵御「声明 40 亿个元素」这类内存耗尽攻击的关键：任何长度只要
    /// 大于「剩余字节数 / 最小元素大小」就必然读不完，直接判为
    /// [`ErrorKind::UnexpectedEof`]，不进行任何预分配。
    ///
    /// 零大小元素无法用字节数约束（`checked_div` 返回 `None`），改用
    /// [`MAX_ZST_SEQ`] 作为硬上限。
    #[inline]
    pub fn read_seq_len(&mut self, min_elem_bytes: usize) -> Result<usize, Error> {
        let len = self.read_len()?;
        let max = self
            .remaining()
            .checked_div(min_elem_bytes)
            .unwrap_or(MAX_ZST_SEQ);
        if len > max {
            return Err(self.err(ErrorKind::UnexpectedEof));
        }
        Ok(len)
    }

    /// 读取一个长度前缀并转换为 `usize`。
    #[inline]
    pub fn read_len(&mut self) -> Result<usize, Error> {
        let value = self.read_varint()?;
        usize::try_from(value).map_err(|_| self.err(ErrorKind::LengthOverflow))
    }

    /// 读取带长度前缀的字节串。
    ///
    /// 先比较长度与剩余字节数，避免把巨大长度直接传给 `read` 时浪费一次
    /// 越界检查之外的额外工作。
    #[inline]
    pub fn read_bytes(&mut self) -> Result<&'de [u8], Error> {
        let len = self.read_len()?;
        if len > self.remaining() {
            return Err(self.err(ErrorKind::UnexpectedEof));
        }
        self.read_exact(len)
    }

    /// 读取不带长度前缀的原始字节（长度由类型决定）。
    #[inline]
    pub fn read_raw(&mut self, len: usize) -> Result<&'de [u8], Error> {
        self.read_exact(len)
    }

    /// 读取带长度前缀的 UTF-8 字符串。
    ///
    /// 返回借用自输入的 `&'de str`，不做拷贝；UTF-8 校验由 `core::str::from_utf8`
    /// 完成。
    #[inline]
    pub fn read_str(&mut self) -> Result<&'de str, Error> {
        let bytes = self.read_bytes()?;
        core::str::from_utf8(bytes).map_err(|_| self.err(ErrorKind::InvalidUtf8))
    }

    /// 读取 `compat` 结构体的字段数。
    #[inline]
    pub fn read_field_count(&mut self) -> Result<u16, Error> {
        self.read_u16()
    }

    /// 读取一个 varint tag（通用辅助方法；派生枚举已改用 JSON 模式）。
    #[inline]
    pub fn read_tag(&mut self) -> Result<u64, Error> {
        self.read_varint()
    }

    /// 从当前剩余输入中解析一个纯 JSON 值，并恰好消费它占用的字节。
    ///
    /// 只对能提供连续剩余切片的 Reader（例如 [`SliceReader`] 以及
    /// [`StreamDecoder`] 内部的切片尝试）可用。JSON 未闭合导致的 EOF 会映射为
    /// [`ErrorKind::UnexpectedEof`]，以便流式解码器继续补充数据。
    #[cfg(feature = "json")]
    #[inline]
    pub fn read_json<T>(&mut self) -> Result<T, Error>
    where
        T: crate::json::DeserializeOwned,
    {
        let bytes = match self.reader.remaining_slice() {
            Some(bytes) => bytes,
            None => return Err(self.err(ErrorKind::Unsupported("json requires a slice reader"))),
        };
        let mut stream = serde_json::Deserializer::from_slice(bytes).into_iter::<T>();
        match stream.next() {
            Some(Ok(value)) => {
                let used = stream.byte_offset();
                self.reader
                    .skip(used)
                    .map_err(|err| err.with_offset(self.reader.position() as u32))?;
                Ok(value)
            }
            Some(Err(err)) if err.is_eof() => Err(self.err(ErrorKind::UnexpectedEof)),
            Some(Err(err)) => Err(self.err(crate::json::error_kind(&err))),
            None => Err(self.err(ErrorKind::UnexpectedEof)),
        }
    }

    /// 返回当前输入字节位置。
    #[inline]
    pub fn position(&self) -> usize {
        self.reader.position()
    }

    /// 跳过 `len` 字节输入。
    #[inline]
    pub fn skip(&mut self, len: usize) -> Result<(), Error> {
        self.reader
            .skip(len)
            .map_err(|err| err.with_offset(self.reader.position() as u32))
    }

    /// 进入一层嵌套，并在超过 [`MAX_DEPTH`] 时报错。
    ///
    /// 由容器 / 可选值 / 数组的解码实现调用，必须与 [`Decoder::leave`] 配对。
    /// 允许暂时超过上限：报错后计数仍会增加，但因为错误立即向上传播并终止
    /// 解码，不会继续累积。
    #[inline]
    pub(crate) fn enter(&mut self) -> Result<(), Error> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.err(ErrorKind::NestingLimit));
        }
        Ok(())
    }

    /// 离开一层嵌套，与 [`Decoder::enter`] 配对。
    #[inline]
    pub(crate) fn leave(&mut self) {
        self.depth -= 1;
    }
}

// ---------------------------------------------------------------------------
// 核心 trait
// ---------------------------------------------------------------------------

/// 可编码为线格式的类型。
///
/// 实现者需要提供结构指纹（用于 schema 校验）与实际编码逻辑。`derive` feature
/// 下的 `#[derive(Encode)]` 会生成全部成员。
pub trait Encode {
    /// 该类型的结构指纹：类型路径、模式与各字段「线上相关的形状」的哈希。
    ///
    /// 二进制的 `compat` / `struct` 模式不包含字段名，因为线格式
    /// 本身不写字段名：仅改字段名不会改变字节含义，不应让旧数据失效。JSON 模式
    /// 的指纹会把模式、字段名与类型文本作为辅助信息混入，但 serde 的 `rename`
    /// 等属性不由二进制指纹负责，JSON schema 的演进仍需由 serde 自身处理。
    ///
    /// 指纹包含 [`FORMAT_VERSION`] 与容器模式；改变模式或格式版本会使旧指纹失效。
    ///
    /// 默认值 `0` 表示「未提供指纹」，调用方应把 0 视作「无法校验」。
    const FINGERPRINT: u64 = 0;

    /// 浅层类型标签，用于在不递归进入自身字段的前提下构建
    /// [`Encode::FINGERPRINT`]。
    ///
    /// 这样递归类型（如 `enum Tree { Leaf, Node(Vec<Tree>) }`）的指纹仍可计算：
    /// `Vec<Tree>::KIND` 只需要 `Tree::KIND`，而后者只是类型路径的哈希，
    /// 不含字段信息，因此不会形成无限递归。
    const KIND: u64 = 0;

    /// 返回 [`Encode::encode`] 将产生的精确字节数（能廉价算出时）。
    ///
    /// 返回 `None` 表示长度无法预计算（典型情况是该类型使用
    /// `#[ordpack(json)]` 纯 JSON 模式）。
    /// `unchecked` 路径要求该值精确；`compat` 字段也要求精确长度。
    #[inline]
    fn encoded_len(&self) -> Option<usize> {
        None
    }

    /// 把 `self` 编码进 `encoder`。
    fn encode<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error>;
}

/// 可以从生命周期为 `'de` 的字节切片中解码的类型。
///
/// 借用型实现（`&'de str`、`&'de [u8]`）只允许输入活到 `'de`，
/// 因此解码结果可以零拷贝指向输入缓冲区。
pub trait Decode<'de>: Sized {
    /// 从 `decoder` 解码出一个值。
    fn decode<R: Reader<'de>>(decoder: &mut Decoder<'de, R>) -> Result<Self, Error>;
}

/// 为无序容器提供确定性编码。
///
/// 由 `#[ordpack(sort)]` 使用：各条目按其**编码后的 key 字节**排序，因此输出
/// 不依赖哈希表的迭代顺序，可跨进程、跨版本复现。注意排序基于字节而非逻辑
/// 比较，因此 `10` 的 varint 字节会排在 `2` 之前——这是有意的：解码端只需
/// 按字节顺序恢复，无需再次比较键。
#[cfg(feature = "alloc")]
pub trait SortedEncode {
    /// 按编码后 key 字节排序写出整个容器。
    fn encode_sorted<W: Writer>(&self, encoder: &mut Encoder<W>) -> Result<(), Error>;
}

/// 字节缓冲区包装类型，编码 / 解码时使用批量拷贝。
///
/// 线格式与被包装类型完全一致，因此可以与 `Vec<u8>`、`&[u8]`、`[u8; N]`
/// 互换：
///
/// ```rust
/// use ew_ordpack::Bytes;
///
/// let plain = ew_ordpack::to_vec(&vec![1u8, 2, 3]).unwrap();
/// let bulk = ew_ordpack::to_vec(&Bytes(vec![1u8, 2, 3])).unwrap();
/// assert_eq!(plain, bulk);
/// ```
///
/// 适用于二进制大块数据（哈希值、压缩载荷、文件分块等）：通用实现会逐元素
/// 走一遍 `Encode`/`Decode`（每个字节一次边界检查），而 `Bytes` 直接调用
/// `write_bytes` / `read_bytes` 做一次 `memcpy`。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bytes<T>(pub T);

impl<T> Bytes<T> {
    /// 包装一个值。
    #[inline]
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// 取出内部值。
    #[inline]
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> core::ops::Deref for Bytes<T> {
    /// 实现 `Deref` 时暴露的目标类型。
    type Target = T;

    /// 解引用到内部值，使 `Bytes<T>` 可以直接使用 `T` 的方法。
    #[inline]
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> core::ops::DerefMut for Bytes<T> {
    /// 可变解引用到内部值。
    #[inline]
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T> From<T> for Bytes<T> {
    /// 从内部值直接构造。
    #[inline]
    fn from(value: T) -> Self {
        Self(value)
    }
}

/// 把两个可选长度相加；任一未知则返回 `None`。
///
/// 派生代码用它累加各字段的 `encoded_len`：只要有一个字段的长度未知，
/// 整个结构体的长度就未知（返回 `None`）。`checked_add` 同时防止溢出回绕。
#[inline]
pub const fn optional_add(left: Option<usize>, right: Option<usize>) -> Option<usize> {
    match (left, right) {
        (Some(left), Some(right)) => left.checked_add(right),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 公共 API
// ---------------------------------------------------------------------------

/// 把 `value` 编码到新分配的 `Vec` 中。
///
/// 若类型提供了精确的 [`Encode::encoded_len`]，会预先按该长度分配，通常只
/// 触发一次分配；否则从空 `Vec` 开始按需增长。
#[cfg(feature = "alloc")]
#[inline]
pub fn to_vec<T: Encode + ?Sized>(value: &T) -> Result<alloc::vec::Vec<u8>, Error> {
    let mut out = alloc::vec::Vec::with_capacity(value.encoded_len().unwrap_or(0));
    {
        let mut encoder = Encoder::new(&mut out);
        value.encode(&mut encoder)?;
    }
    Ok(out)
}

/// 把 `value` 编码进调用方提供的 `out`，返回写入的字节数。
///
/// 缓冲区不足时返回 [`ErrorKind::BufferFull`]，此时 `out` 的前缀可能已被部分
/// 写入——调用方应把该结果整体丢弃。此函数不做堆分配。
#[inline(always)]
pub fn to_slice<T: Encode + ?Sized>(value: &T, out: &mut [u8]) -> Result<usize, Error> {
    let mut writer = SliceWriter::new(out);
    {
        let mut encoder = Encoder::new(&mut writer);
        value.encode(&mut encoder)?;
    }
    Ok(writer.position())
}

/// 把 `value` 编码进 `out`，跳过每次写入的边界检查。
///
/// # Safety
///
/// `out` 的长度必须至少为 `Encode::encoded_len(value)`，且 `encoded_len`
/// 对该类型必须是精确值（不能只保证上界）。除非性能分析表明边界检查确实是
/// 瓶颈，否则应优先使用 [`to_slice`]。
#[cfg(feature = "unchecked")]
#[inline]
pub unsafe fn to_slice_unchecked<T: Encode + ?Sized>(
    value: &T,
    out: &mut [u8],
) -> Result<usize, Error> {
    // 仅在调试构建中校验前置条件；发布构建不做任何检查（这正是性能来源）。
    debug_assert!(value.encoded_len().map_or(true, |len| out.len() >= len));
    let mut writer = UncheckedWriter::new(out);
    {
        let mut encoder = Encoder::new(&mut writer);
        value.encode(&mut encoder)?;
    }
    Ok(writer.position())
}

/// 从 `bytes` 解码一个 `T`，要求输入被完整消费。
///
/// 若解码结束后仍有剩余字节，返回 [`ErrorKind::TrailingBytes`]。需要允许
/// 尾随数据时改用 [`from_slice_prefix`]。
#[inline(always)]
pub fn from_slice<'de, T: Decode<'de>>(bytes: &'de [u8]) -> Result<T, Error> {
    let mut decoder = Decoder::new(SliceReader::new(bytes));
    let value = T::decode(&mut decoder)?;
    if decoder.remaining() != 0 {
        return Err(decoder.err(ErrorKind::TrailingBytes));
    }
    Ok(value)
}

/// 从 `bytes` 前端解码一个 `T`，同时返回消费掉的字节数。
///
/// 用于「一个缓冲区里串接多条记录」的场景；也用于流式解码器先尝试解析、
/// 失败后再补充数据。
pub fn from_slice_prefix<'de, T: Decode<'de>>(bytes: &'de [u8]) -> Result<(T, usize), Error> {
    let mut decoder = Decoder::new(SliceReader::new(bytes));
    let value = T::decode(&mut decoder)?;
    Ok((value, decoder.consumed()))
}

// ---------------------------------------------------------------------------
// 流式解码
// ---------------------------------------------------------------------------

/// 可从字节流中解码的类型。
///
/// 所有满足 `T: for<'de> Decode<'de>` 的类型都自动实现它，即「不借用输入」的
/// 类型。`&'de str` 之类的借用类型刻意不实现该 trait，因此 [`from_reader`]
/// 无法用它们实例化——这是必要的：`std::io::Read` 的缓冲区无法保证与
/// 解码结果同寿命。
#[cfg(feature = "std")]
pub trait DecodeOwned: Sized {
    /// 从 `decoder` 解码一个值。
    ///
    /// 默认实现（由 blanket impl 提供）会反复向流中补充字节，直到值完整或
    /// 流结束。
    fn decode_owned<R: std::io::Read>(decoder: &mut StreamDecoder<R>) -> Result<Self, Error>;
}

// blanket impl：任何 `for<'de> Decode<'de>` 类型都能从流中解码。
#[cfg(feature = "std")]
impl<T> DecodeOwned for T
where
    T: for<'de> Decode<'de>,
{
    /// 委托给 [`StreamDecoder::decode`]。
    #[inline]
    fn decode_owned<R: std::io::Read>(decoder: &mut StreamDecoder<R>) -> Result<Self, Error> {
        decoder.decode()
    }
}

/// 基于 [`std::io::Read`] 的带缓冲流式解码器。
///
/// 字节按块拉取，并使用与 [`from_slice`] 相同的线格式解码。一个
/// `StreamDecoder` 可以连续解码多个首尾相接的值：已读入但尚未消费的字节
/// 会留在缓冲区中供下次调用使用。
///
/// ```no_run
/// use std::io::Cursor;
/// use ew_ordpack::{Decode, Encode, StreamDecoder};
///
/// #[derive(Encode, Decode)]
/// #[ordpack(compat)]
/// struct Row { id: u32, name: String }
///
/// let mut bytes = ew_ordpack::to_vec(&Row { id: 1, name: "a".into() }).unwrap();
/// bytes.extend(ew_ordpack::to_vec(&Row { id: 2, name: "b".into() }).unwrap());
///
/// let mut decoder = StreamDecoder::new(Cursor::new(bytes));
/// let first: Row = decoder.decode().unwrap();
/// let second: Row = decoder.decode().unwrap();
/// assert_eq!((first.id, second.id), (1, 2));
/// ```
#[cfg(feature = "std")]
pub struct StreamDecoder<R> {
    /// 底层字节流。
    reader: R,
    /// 已读入内存的字节（可能包含多条记录）。
    buf: alloc::vec::Vec<u8>,
    /// `buf` 中尚未消费部分的起始下标。
    start: usize,
    /// 底层流是否已到达末尾。
    eof: bool,
}

#[cfg(feature = "std")]
impl<R> StreamDecoder<R> {
    /// 在 `reader` 上创建流式解码器（此时缓冲区为空）。
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            buf: alloc::vec::Vec::new(),
            start: 0,
            eof: false,
        }
    }

    /// 返回已读入但尚未解码的字节。
    pub fn buffered(&self) -> &[u8] {
        &self.buf[self.start..]
    }

    /// 底层 reader 是否已报告文件结束。
    ///
    /// 与「缓冲区是否为空」配合可区分「干净的结束」和「记录被截断」。
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    /// 消费解码器，返回底层 reader 以及尚未解码的剩余字节。
    ///
    /// 注意 `reader` 已经预读过数据（可能越过逻辑边界），因此真正的「逻辑剩余
    /// 数据」应以第二个返回值 `Vec<u8>` 为准。
    pub fn into_parts(mut self) -> (R, alloc::vec::Vec<u8>) {
        let rest = self.buf.split_off(self.start);
        (self.reader, rest)
    }
}

#[cfg(feature = "std")]
impl<R: std::io::Read> StreamDecoder<R> {
    /// 解码一个值，必要时从流中继续读取字节。
    ///
    /// 若流在值解码完成前结束，返回 [`ErrorKind::UnexpectedEof`]。一次解码只
    /// 消费属于该值的字节，其后的数据保留在缓冲区中供下次调用。
    ///
    /// 实现方式：对缓冲区做「尝试解码 → 若报 EOF 且未到文件末尾则补充数据 →
    /// 重试」的循环。这种「先试后补」策略让解码器不必提前知道记录长度。
    pub fn decode<T>(&mut self) -> Result<T, Error>
    where
        T: for<'de> Decode<'de>,
    {
        loop {
            match from_slice_prefix::<T>(&self.buf[self.start..]) {
                Ok((value, used)) => {
                    self.consume(used);
                    return Ok(value);
                }
                Err(err) => {
                    // 只有「数据不够」且流还没读完时才值得继续读；
                    // 其他错误（格式错误、非法 UTF-8 等）再读也没有意义。
                    if err.kind() == ErrorKind::UnexpectedEof && !self.eof {
                        self.fill()?;
                        continue;
                    }
                    return Err(err);
                }
            }
        }
    }

    /// 标记 `used` 字节已消费，并在合适时机压缩缓冲区。
    ///
    /// 两种回收策略：
    /// * 全部消费完：直接清空，把 `start` 复位（最常见的情况，零成本）；
    /// * 已消费部分超过 64 KiB 且占总量一半以上：把剩余部分前移。加这个下限
    ///   是为了避免每次小步消费都搬移数据，使摊还成本保持线性。
    fn consume(&mut self, used: usize) {
        self.start += used;
        if self.start == self.buf.len() {
            self.buf.clear();
            self.start = 0;
        } else if self.start >= 64 * 1024 && self.start * 2 >= self.buf.len() {
            self.buf.drain(..self.start);
            self.start = 0;
        }
    }

    /// 从底层流再读一块数据追加到缓冲区。
    ///
    /// 采用几何增长（每次至少翻倍，最小 8192 字节）：跨越多次读才凑齐的大值
    /// 只需 O(log n) 次解码尝试，而不是 O(n) 次。读取前先把 `Vec` 扩到目标
    /// 长度，从而可以直接把可写切片交给 `Read::read`，避免额外的临时缓冲区。
    fn fill(&mut self) -> Result<(), Error> {
        let old_len = self.buf.len();
        // 增长量取「已有长度」与 8192 的较大者：小缓冲区快速长大，
        // 大缓冲区继续翻倍以摊还拷贝成本。
        let extra = core::cmp::max(old_len, 8192);
        self.buf.resize(old_len + extra, 0);
        match std::io::Read::read(&mut self.reader, &mut self.buf[old_len..]) {
            Ok(0) => {
                // 读 0 字节表示文件结束；回退多余容量并记下状态。
                self.buf.truncate(old_len);
                self.eof = true;
                Ok(())
            }
            Ok(n) => {
                // 只保留实际读到的字节。
                self.buf.truncate(old_len + n);
                Ok(())
            }
            Err(err) => {
                // 出错时不保留未初始化的扩容部分。
                self.buf.truncate(old_len);
                Err(io_error(err))
            }
        }
    }
}

/// 读到 `reader` 末尾后解码单个值。
///
/// 该值必须消费全部输入；若输入中串接了多个值，应改用 [`StreamDecoder`]。
#[cfg(feature = "std")]
pub fn from_reader<R, T>(mut reader: R) -> Result<T, Error>
where
    R: std::io::Read,
    T: for<'de> Decode<'de>,
{
    let mut buf = alloc::vec::Vec::new();
    std::io::Read::read_to_end(&mut reader, &mut buf).map_err(io_error)?;
    from_slice(&buf)
}

/// 把 [`std::io::Error`] 转成 [`Error`]，只保留错误种类。
///
/// 标为 `#[cold]`：I/O 失败是异常路径。
#[cfg(feature = "std")]
#[cold]
fn io_error(err: std::io::Error) -> Error {
    Error::new(ErrorKind::Io(err.kind()))
}

// ---------------------------------------------------------------------------
// 指纹
// ---------------------------------------------------------------------------

/// FNV-1a 哈希的初始偏移基准（64 位）。
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a 哈希的质数乘子。
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// 为具名类型开始计算指纹。
///
/// 计算中混入了线格式版本号，因此任何格式变更都会让已存储的指纹全部失效。
///
/// 采用 `const fn` + FNV-1a 而不是标准库 `Hasher`：这样指纹可以在编译期算成
/// 常量，运行时零成本；同时算法简单、跨平台稳定（不依赖随机种子）。
pub const fn fingerprint_init(name: &str) -> u64 {
    let mut hash = FNV_OFFSET ^ (FORMAT_VERSION as u64);
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    hash
}

/// 与 [`fingerprint_init`] 相同，但把容器模式也混入基线指纹。
///
/// 派生容器用它区分 `compat` / `json` / `struct`，避免把一种模式的
/// 数据误认为另一种模式。
pub const fn fingerprint_init_mode(name: &str, mode: &str) -> u64 {
    let mut hash = FNV_OFFSET ^ (FORMAT_VERSION as u64);
    let name_bytes = name.as_bytes();
    let mut i = 0;
    while i < name_bytes.len() {
        hash ^= name_bytes[i] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    // 用 0 分隔名称与模式，避免两个字符串拼接后产生歧义。
    hash ^= 0;
    hash = hash.wrapping_mul(FNV_PRIME);
    let mode_bytes = mode.as_bytes();
    let mut i = 0;
    while i < mode_bytes.len() {
        hash ^= mode_bytes[i] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    hash
}

/// 用各字段的指纹（枚举还包括变体 tag）扩展已有指纹。
///
/// 逐项异或后再乘质数，使字段顺序影响结果（换个顺序会得到不同指纹），
/// 因此「重排字段」这种破坏线格式的改动也能被检测到。
pub const fn fingerprint_combine(base: u64, fields: &[u64]) -> u64 {
    let mut hash = base;
    let mut i = 0;
    while i < fields.len() {
        hash ^= fields[i];
        hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    hash
}

/// 便捷函数：由具名类型与其字段指纹计算完整指纹。
pub const fn fingerprint(name: &str, fields: &[u64]) -> u64 {
    fingerprint_combine(fingerprint_init(name), fields)
}

/// 便捷函数：由具名类型、模式与字段指纹计算完整指纹。
pub const fn fingerprint_mode(name: &str, mode: &str, fields: &[u64]) -> u64 {
    fingerprint_combine(fingerprint_init_mode(name, mode), fields)
}

/// 无符号 64 位 varint 占用的字节数。
///
/// 用分段比较代替循环，使其可以在编译期作为 `const fn` 求值，也让
/// `encoded_len` 保持 O(1)。
#[inline]
pub const fn varint_len(value: u64) -> usize {
    if value < 0x80 {
        1
    } else if value < 0x4000 {
        2
    } else if value < 0x20_0000 {
        3
    } else if value < 0x1000_0000 {
        4
    } else if value < 0x8_0000_0000 {
        5
    } else if value < 0x400_0000_0000 {
        6
    } else if value < 0x2_0000_0000_0000 {
        7
    } else if value < 0x100_0000_0000_0000 {
        8
    } else if value < 0x8000_0000_0000_0000 {
        9
    } else {
        10
    }
}

/// 无符号 128 位 varint 占用的字节数。
#[inline]
pub const fn varint_len_u128(mut value: u128) -> usize {
    let mut len = 1;
    while value >= 0x80 {
        value >>= 7;
        len += 1;
    }
    len
}

/// zigzag 变长整数占用的字节数（先做 zigzag 变换再算长度）。
#[inline]
pub const fn zigzag_len(value: i64) -> usize {
    varint_len(((value as u64) << 1) ^ ((value >> 63) as u64))
}

/// 128 位 zigzag 变长整数占用的字节数。
#[inline]
pub const fn zigzag_len_i128(value: i128) -> usize {
    varint_len_u128(((value as u128) << 1) ^ ((value >> 127) as u128))
}
