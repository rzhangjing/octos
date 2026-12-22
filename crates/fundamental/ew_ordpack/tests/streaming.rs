//! 流式解码：`from_reader`、`DecodeOwned` 与 `StreamDecoder`。
//!
//! 流式场景的核心难点是：一条记录的字节可能跨越多次 `Read::read` 调用，而
//! 缓冲区里也可能同时含有多条记录。`StreamDecoder` 的做法是「先尝试解码，遇到
//! EOF 就再补充数据」，因此它不需要事先知道记录长度，也没有额外的长度帧。
//!
//! 本文件用「每次只给 3 字节」的 `Chunked` reader 与「立即报错」的 `Failing`
//! reader 覆盖这两种极端输入。
//!
//! # 三种「读到结尾」必须区分
//!
//! | 情形 | 表现 | 处理 |
//! |---|---|---|
//! | 记录边界恰好落在流末尾 | `UnexpectedEof` + `is_eof()` + 缓冲区空 | 正常结束 |
//! | 记录被截断 | `UnexpectedEof` + 缓冲区有残留 | 数据损坏，必须报错 |
//! | 底层 I/O 失败 | `ErrorKind::Io(..)` | 必须上抛，不能当成 EOF |
//!
//! 把后两者误判成第一种，就会静默丢弃尾部数据——这是流式解析最常见的 bug。
//!
//! # `StreamDecoder` 的缓冲策略与代价
//!
//! 解码器内部维护一块连续缓冲区与一个「已消费起点」：
//!
//! * 每次 `decode` 都从起点开始尝试解析；成功则前移起点；
//! * 解析失败且错误是 `UnexpectedEof`、且还没到文件末尾时，从底层流再读一块
//!   追加到缓冲区，然后重试；
//! * 缓冲区按几何级数增长（每次至少翻倍、最小 8192 字节），因此一条远超单块
//!   大小的记录只会有 O(log n) 次重试，而不是 O(n) 次；
//! * 当已消费部分超过 64 KiB 且占缓冲区一半以上时，才把剩余字节前移压缩，
//!   避免每次小步消费都搬移内存。
//!
//! 代价是**重复解析**：同一段前缀可能在多次重试中被反复解析。对于「记录很小
//! 但很多」的场景，这个开销可以忽略；若记录极大且读取块很小，重复解析会成为
//! 主要成本，此时应调大底层 reader 的缓冲（例如 `BufReader::with_capacity`）。
//!
//! 另一个代价是**内存峰值**：缓冲区必须至少容纳一条完整记录，因此解码 256 KiB
//! 的记录就需要 256 KiB（以上）的缓冲区。这是「无需长度帧」的必然结果。

use std::io::{self, Cursor, Read};

use ew_ordpack::{Decode, DecodeOwned, Encode, ErrorKind, StreamDecoder};

/// 流式测试用的记录类型。
#[derive(Encode, Decode, Clone, PartialEq, Debug)]
#[ordpack(compat)]
struct User {
    /// 记录 ID。
    id: u64,
    /// 用户名。
    name: String,
    /// 是否激活。
    active: bool,
}

/// 递归 JSON 枚举（需要 `json` feature），用于验证流式解码同样支持嵌套结构。
#[cfg(feature = "json")]
#[derive(Encode, Decode, PartialEq, Debug)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[ordpack(json)]
enum Message {
    /// 无载荷变体。
    Quit,
    /// 字符串变体。
    Write(String),
    /// 递归批量变体。
    Batch(Vec<Message>),
}

/// 构造第 `index` 条示例记录。
///
/// # 参数
///
/// * `index` —— 记录序号，同时用于生成名称与 `active` 的奇偶性。
///
/// # 返回
///
/// 可用于编码的 [`User`]。
fn sample(index: u64) -> User {
    User {
        id: index,
        name: format!("user-{index}"),
        active: index % 2 == 0,
    }
}

/// 模拟「每次 `read` 最多返回 `chunk` 字节」的 reader。
///
/// 真实的网络流 / 管道就可能这样返回：一次 `read` 拿到的字节数可能远小于
/// 记录长度，因此解码器必须能跨多次读取拼接。
struct Chunked<'a> {
    /// 完整数据。
    data: &'a [u8],
    /// 已交付的字节数。
    pos: usize,
    /// 单次 `read` 允许交付的最大字节数。
    chunk: usize,
}

impl Read for Chunked<'_> {
    /// 最多交付 `chunk` 字节；数据耗尽或调用方缓冲区为空时返回 0（EOF）。
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.data.len() || buf.is_empty() {
            return Ok(0);
        }
        let n = self.chunk.min(buf.len()).min(self.data.len() - self.pos);
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// 一读就失败的 reader，用于验证 I/O 错误能被上抛而不是被吞掉。
struct Failing;

impl Read for Failing {
    /// 恒定返回 `BrokenPipe`。
    fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "boom"))
    }
}

/// `from_reader` 读到末尾后解码单个值。
#[test]
fn from_reader_decodes_value() {
    let value = sample(7);
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let decoded: User = ew_ordpack::from_reader(Cursor::new(bytes)).unwrap();
    assert_eq!(decoded, value);
}

/// `from_reader` 要求输入被完整消费：串接两个值必须报 `TrailingBytes`。
///
/// 这与 `from_slice` 的语义一致；需要逐条读取时应改用 `StreamDecoder`。
#[test]
fn from_reader_rejects_trailing_bytes() {
    let value = sample(1);
    let mut bytes = ew_ordpack::to_vec(&value).unwrap();
    bytes.extend(ew_ordpack::to_vec(&value).unwrap());
    let err = ew_ordpack::from_reader::<_, User>(Cursor::new(bytes)).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::TrailingBytes);
}

/// `StreamDecoder` 可以连续解码多条首尾相接的记录。
///
/// 读完全部记录后，再调一次 `decode` 必须返回 `UnexpectedEof`——这是判断
/// 「流已结束」的方式；若配合 `is_eof()` + `buffered().is_empty()` 则可以区分
/// 「干净的结束」与「记录被截断」。
#[test]
fn stream_decoder_reads_multiple_records() {
    let values: Vec<User> = (0..3).map(sample).collect();
    let mut bytes = Vec::new();
    for value in &values {
        bytes.extend(ew_ordpack::to_vec(value).unwrap());
    }

    let mut decoder = StreamDecoder::new(Cursor::new(bytes));
    for expected in &values {
        let decoded: User = decoder.decode().unwrap();
        assert_eq!(&decoded, expected);
    }
    // 没有更多记录：EOF 但没有半条记录。
    let err = decoder.decode::<User>().unwrap_err();
    assert_eq!(err.kind(), ErrorKind::UnexpectedEof);
}

/// 每次只给 3 字节的 reader 也能解出一条完整记录。
///
/// 这验证了「解码失败就补充数据再试」的循环：一条记录会被拆成多次读取，
/// 而且解码器可能对同一个前缀重复尝试，直到凑够完整记录。
#[test]
fn stream_decoder_handles_tiny_chunks() {
    let value = sample(42);
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let reader = Chunked {
        data: &bytes,
        pos: 0,
        chunk: 3,
    };
    let mut decoder = StreamDecoder::new(reader);
    let decoded: User = decoder.decode().unwrap();
    assert_eq!(decoded, value);
    // 恰好读完：要么已到 EOF，要么缓冲区里没有残留字节。
    assert!(decoder.is_eof() || decoder.buffered().is_empty());
}

/// 256 KiB 的大字符串跨多个 4 KiB 块：验证几何扩容路径。
///
/// 缓冲区按「至少翻倍、最小 8192」增长，因此跨越多次读取只需 O(log n) 次解码
/// 尝试；该用例同时覆盖「记录远大于单块」的最坏情况。
#[test]
fn stream_decoder_handles_large_value() {
    let size = 256 * 1024;
    let chunk = 4096;
    let value = User {
        id: 9,
        name: "x".repeat(size),
        active: true,
    };
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let reader = Chunked {
        data: &bytes,
        pos: 0,
        chunk,
    };
    let mut decoder = StreamDecoder::new(reader);
    let decoded: User = decoder.decode().unwrap();
    assert_eq!(decoded, value);
}

/// 嵌套 JSON 枚举（含递归载荷）在流式路径上同样正确（需要 `json` feature）。
#[cfg(feature = "json")]
#[test]
fn stream_decoder_nested_enum() {
    let value = Message::Batch(vec![
        Message::Quit,
        Message::Write("hello".into()),
        Message::Batch(vec![Message::Write("inner".into())]),
    ]);
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let mut decoder = StreamDecoder::new(Cursor::new(bytes));
    let decoded: Message = decoder.decode().unwrap();
    assert_eq!(decoded, value);
}

/// 底层 I/O 错误必须被上抛为 `ErrorKind::Io`，而不是转成 EOF 或 panic。
///
/// 若把 I/O 错误当成 EOF，调用方会误以为「流正常结束」，从而静默丢弃数据。
#[test]
fn stream_decoder_surfaces_io_errors() {
    let mut decoder = StreamDecoder::new(Failing);
    let err = decoder.decode::<User>().unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Io(io::ErrorKind::BrokenPipe));
}

/// `DecodeOwned` trait 的入口与 `StreamDecoder::decode` 等价。
///
/// 该 trait 由 blanket impl 提供给所有 `for<'de> Decode<'de>` 类型，因此
/// 可以写成泛型约束 `T: DecodeOwned`。
#[test]
fn decode_owned_trait() {
    let value = sample(5);
    let bytes = ew_ordpack::to_vec(&value).unwrap();
    let mut decoder = StreamDecoder::new(Cursor::new(bytes));
    let decoded = User::decode_owned(&mut decoder).unwrap();
    assert_eq!(decoded, value);
}

/// `into_parts` 返回未消费的剩余字节。
///
/// 注意 reader 已经预读（缓冲区里可能已包含第二条记录），因此 reader 的位置
/// 会越过第一条记录；「逻辑上的剩余数据」应以返回的 `Vec<u8>` 为准。
#[test]
fn into_parts_returns_unconsumed_bytes() {
    let first = sample(1);
    let second = sample(2);
    let mut bytes = ew_ordpack::to_vec(&first).unwrap();
    let first_len = bytes.len();
    bytes.extend(ew_ordpack::to_vec(&second).unwrap());

    let mut decoder = StreamDecoder::new(Cursor::new(bytes));
    let decoded: User = decoder.decode().unwrap();
    assert_eq!(decoded, first);

    let (reader, rest) = decoder.into_parts();
    // reader 会被预读，所以它的位置已经越过第一条记录；逻辑上剩下的数据
    // 由 `rest` 单独返回。
    assert!(reader.position() >= first_len as u64);
    assert_eq!(ew_ordpack::from_slice::<User>(&rest).unwrap(), second);
}
