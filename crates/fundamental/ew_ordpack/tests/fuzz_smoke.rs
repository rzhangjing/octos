//! 确定性的「类 fuzz」属性测试。
//!
//! 这些用例可以在 stable 上随 CI 常规运行；真正的 cargo-fuzz 靶子放在 `fuzz/`
//! 目录。相比 fuzz，这里的优势是**完全可复现**：伪随机数发生器只有几十行、
//! 种子写死，因此一旦失败，任何人都能在本地复现同一个输入。
//!
//! 覆盖三类性质：
//! 1. 任意字节串都不能让解码器 panic（安全）；
//! 2. 能解出来的值再次编码后必须仍然可解（规范性）；
//! 3. 随机生成的值编码后必须能原样解回（正确性）。
//!
//! 为什么「解码后再编码」这条性质值得单独测：解码器接受的输入集合严格大于
//! 编码器产生的集合（例如 `compat` 模式下被跳过的尾部、映射里的重复键）。若
//! 编码器对这类「合法但非规范」的值产生无法再解码的字节，就会出现「读到写不出」
//! 的状态，持久化时静默丢数据。这条性质正是用来堵住该缺口。
//!
//! 伪随机数的种子是写死的常量：失败时把种子的十六进制值抄进 `Rng::new` 即可
//! 在本地精确复现同一个输入序列，无需保存语料。
//!
//! # 迭代次数与随机源的取舍
//!
//! * 迭代次数（2 万 / 5 千 / 2 千）是在「覆盖率」与「CI 时间」之间折中：debug
//!   构建下 2 万次「8 个目标类型各解一次」大约一秒级，足够发现「某个分支永远
//!   无法到达」这类低级问题，但不足以替代真正的 coverage-guided fuzz。
//! * 输入长度上限（96 / 64 字节）刻意偏小：短输入更容易命中「长度前缀声明
//!   超出剩余字节」这类关键分支，而超长输入只会稀释命中率。
//! * 随机源是 xorshift64，不是密码学安全的——测试只需要可复现与足够均匀，
//!   不需要安全性。
//!
//! 若要在本地做更长时间的探索，把循环次数调大即可（种子不变时序列不变，
//! 因此「跑更多次」只会追加新的输入，不会改变已有输入的判定结果）。

use std::collections::HashMap;

use ew_ordpack::{Decode, Encode};

/// 结构复杂的载荷：覆盖标量、字符串、布尔、序列、元组与映射。
#[derive(Encode, Decode, Clone, PartialEq, Debug)]
#[ordpack(compat)]
struct Payload {
    /// 多字节 varint。
    id: u64,
    /// 字符串。
    name: String,
    /// 布尔标记。
    flag: bool,
    /// 变长整数序列。
    scores: Vec<u32>,
    /// 字节序列。
    tags: Vec<u8>,
    /// 元组字段（无长度前缀）。
    nested: (i32, char),
    /// 哈希映射（键值对交替编码）。
    lookup: HashMap<String, u64>,
}

/// `compat` 模式的载荷，用于验证「解码后再编码」的规范性。
#[derive(Encode, Decode, Clone, PartialEq, Debug)]
#[ordpack(compat)]
struct CompatPayload {
    /// 标识。
    id: u32,
    /// 名称。
    name: String,
    /// 可选附加字段（缺失时取 `None`）。
    #[ordpack(default)]
    extra: Option<u64>,
}

/// 递归枚举：让随机输入能构造出较深的嵌套。
#[cfg(feature = "json")]
#[derive(Encode, Decode, Clone, PartialEq, Debug)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[ordpack(json)]
enum Message {
    /// 无载荷。
    Quit,
    /// 具名字段。
    Move { x: i32, y: i32 },
    /// 字符串。
    Write(String),
    /// 递归批量。
    Batch(Vec<Message>),
}

/// 极简 xorshift64 伪随机数发生器。
///
/// 自己实现而不是引入 `rand`：这类测试对随机数质量要求很低，可复现性才是关键。
struct Rng(u64);

impl Rng {
    /// 用给定种子创建发生器。
    ///
    /// `seed | 1` 保证状态永远非零——xorshift 的状态一旦为 0 就会永远输出 0。
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// 推进状态并返回 64 位随机值。
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// 返回一个随机字节。
    fn byte(&mut self) -> u8 {
        self.next() as u8
    }

    /// 返回 `[0, bound)` 内的随机下标；`bound` 必须非零。
    fn range(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    /// 生成长度 < 24 的 ASCII 小写字符串。
    fn string(&mut self) -> String {
        let len = self.range(24);
        (0..len)
            .map(|_| (b'a' + (self.byte() % 26)) as char)
            .collect()
    }

    /// 随机生成一条 `Message`，`depth` 限制递归层数。
    ///
    /// `depth == 0` 时从 3 个非递归变体中选择，避免无限递归。
    #[cfg(feature = "json")]
    fn message(&mut self, depth: usize) -> Message {
        match self.range(if depth == 0 { 3 } else { 4 }) {
            0 => Message::Quit,
            1 => Message::Move {
                x: self.next() as i32,
                y: self.next() as i32,
            },
            2 => Message::Write(self.string()),
            _ => {
                let len = self.range(4);
                Message::Batch((0..len).map(|_| self.message(depth - 1)).collect())
            }
        }
    }

    /// 随机生成一个 `Payload`。
    fn payload(&mut self) -> Payload {
        let mut lookup = HashMap::new();
        for _ in 0..self.range(6) {
            lookup.insert(self.string(), self.next());
        }
        Payload {
            id: self.next(),
            name: self.string(),
            flag: self.next() & 1 == 1,
            scores: (0..self.range(10)).map(|_| self.next() as u32).collect(),
            tags: (0..self.range(16)).map(|_| self.byte()).collect(),
            nested: (self.next() as i32, (b'a' + (self.byte() % 26)) as char),
            lookup,
        }
    }
}

// 「任意字节」测试的强度来自两点：输入长度在 0..96 之间变化（覆盖空输入、截断
// 在各种长度前缀中间的情形），目标类型覆盖了结构体 / 递归 JSON 枚举（需
// `json` feature）/ 映射 / 元组，
// 因此解码器里每个读取分支都会被随机数据命中。20_000 次迭代在 debug 构建下
// 也能在一秒内跑完，适合放进常规 CI。
//
// 注意断言只写 `let _ = ...`：测试关心的是「不 panic」，而不是解码成功与否。
// 若某个目标类型在随机输入下**总是**失败，那也应被其它测试（golden /
// roundtrip）发现——这里刻意不做「至少成功一次」的断言，避免用统计性质去
// 掩盖确定性问题。

/// 任意字节串解码都不得 panic（安全性质）。
///
/// 覆盖多种目标类型：结构体、递归 JSON 枚举（需 `json` feature）、compat
/// 结构体、字符串、序列、映射、装箱可选值与元组。断言只要求「返回 Result」，
/// 任何 panic 都会让测试失败。
#[test]
fn arbitrary_bytes_never_panic() {
    let mut rng = Rng::new(0x1234_5678_9abc_def0);
    for _ in 0..20_000 {
        let len = rng.range(96);
        let bytes: Vec<u8> = (0..len).map(|_| rng.byte()).collect();

        // 逐个目标类型尝试解码，故意丢弃结果：只关心「不 panic」。
        let _ = ew_ordpack::from_slice::<Payload>(&bytes);
        #[cfg(feature = "json")]
        let _ = ew_ordpack::from_slice::<Message>(&bytes);
        let _ = ew_ordpack::from_slice::<CompatPayload>(&bytes);
        let _ = ew_ordpack::from_slice::<String>(&bytes);
        let _ = ew_ordpack::from_slice::<Vec<u8>>(&bytes);
        let _ = ew_ordpack::from_slice::<HashMap<String, Vec<u32>>>(&bytes);
        let _ = ew_ordpack::from_slice::<Option<Box<Payload>>>(&bytes);
        let _ = ew_ordpack::from_slice::<(u8, String, Vec<i64>)>(&bytes);
    }
}

/// 解码出的值重新编码后必须仍能解出同一个值（规范性）。
///
/// 这条性质比往返更弱、但更有价值：它对**任意**能解出来的输入都成立，包括那些
/// 编码器自己永远不会产生的字节串（例如 compat 里被跳过的尾部）。
#[test]
fn decoded_values_reencode() {
    let mut rng = Rng::new(0xdead_beef_cafe_babe);
    for _ in 0..5_000 {
        let len = rng.range(64);
        let bytes: Vec<u8> = (0..len).map(|_| rng.byte()).collect();

        // compat 结构体：解码成功则编码后再解码，结果必须一致。
        if let Ok(value) = ew_ordpack::from_slice::<CompatPayload>(&bytes) {
            let encoded = ew_ordpack::to_vec(&value).unwrap();
            assert_eq!(
                ew_ordpack::from_slice::<CompatPayload>(&encoded).unwrap(),
                value
            );
        }
        if let Ok(value) = ew_ordpack::from_slice::<String>(&bytes) {
            let encoded = ew_ordpack::to_vec(&value).unwrap();
            assert_eq!(ew_ordpack::from_slice::<String>(&encoded).unwrap(), value);
        }
        #[cfg(feature = "json")]
        if let Ok(value) = ew_ordpack::from_slice::<Message>(&bytes) {
            let encoded = ew_ordpack::to_vec(&value).unwrap();
            assert_eq!(ew_ordpack::from_slice::<Message>(&encoded).unwrap(), value);
        }
    }
}

/// 随机生成的值必须能原样往返（正确性）。
#[test]
fn random_values_roundtrip() {
    let mut rng = Rng::new(0x0bad_f00d_1234_5678);
    for _ in 0..2_000 {
        let value = rng.payload();
        let bytes = ew_ordpack::to_vec(&value).unwrap();
        let decoded: Payload = ew_ordpack::from_slice(&bytes).unwrap();
        assert_eq!(decoded, value);

        // 三层递归的 JSON 枚举同样往返。
        #[cfg(feature = "json")]
        {
            let message = rng.message(3);
            let bytes = ew_ordpack::to_vec(&message).unwrap();
            let decoded: Message = ew_ordpack::from_slice(&bytes).unwrap();
            assert_eq!(decoded, message);
        }
    }
}

/// `from_slice_prefix` 只消费属于当前值的那部分字节。
///
/// 这在「一个缓冲区里串接多条记录」时是必需的：前缀解码不能因为后面还有数据
/// 就报 `TrailingBytes`，返回的 `used` 必须精确等于该值的编码长度。
#[test]
fn prefix_decoding_consumes_only_its_value() {
    let mut rng = Rng::new(42);
    for _ in 0..1_000 {
        let value = rng.payload();
        let bytes = ew_ordpack::to_vec(&value).unwrap();

        // 在尾部追加 8 个无关字节，模拟后续记录。
        let mut extended = bytes.clone();
        extended.extend_from_slice(&[0xAA; 8]);

        let (decoded, used): (Payload, usize) = ew_ordpack::from_slice_prefix(&extended).unwrap();
        assert_eq!(decoded, value);
        assert_eq!(used, bytes.len());
    }
}
