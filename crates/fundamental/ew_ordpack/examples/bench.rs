//! `ew_ordpack` 的微基准测试程序。
//!
//! ```text
//! cargo run --release --example bench
//! cargo run --release --example bench -- --check ci/budgets.txt
//! cargo run --release --example bench -- --json target/bench.json
//! cargo run --release --example bench -- --save ci/baseline.json
//! ```
//!
//! 编码通过 `to_slice`（预分配缓冲区、无堆分配）测量，这样得到的数字反映的是
//! 编解码器本身，而不是分配器；此外还包含一个手写的 `Point` 编解码器作为性能
//! 下界（floor）参照。
//!
//! CI 使用**比值预算**（`ci/budgets.txt`）而不是绝对耗时：每个比值的分子与
//! 分母都在同一进程、同一台机器上测得，因此闸门在不同 CI runner 上都稳定。
//! 具体做法是把 `ew_ordpack` 与「手写编码」/「bincode 2」的耗时相除，绝对性能
//! 差异被约掉，只留下实现质量差异。
//!
//! # 场景选择
//!
//! | 场景 | 度量目标 |
//! |---|---|
//! | `Point` / `Point (packed)` | 结构体头部的固定开销（2 字节字段数） |
//! | `Point (hand written)` | 理论下界：无泛型、无 trait 分发、无边界检查 |
//! | `Point (bincode 2)` | 同类格式的外部参照实现 |
//! | `User` / `Vec<Event>` | 混合字段与枚举 tag 分支的实际成本 |
//! | `Vec<u8>` vs `Bytes<Vec<u8>>` | 逐元素路径与批量 `memcpy` 路径的解码差距 |
//! | `HashMap plain` vs `HashMap sorted` | 确定性编码（排序）的额外开销 |
//! | `User (to_vec)` | 含分配成本的端到端路径 |
//! | `Point (unchecked)` | 关闭边界检查后的收益（需开 `unchecked` feature） |
//!
//! # 测量纪律
//!
//! * 每组先跑 1000 次预热，让 CPU 频率与分支预测进入稳态；
//! * 编码循环每轮都 `black_box(&mut buf)`，防止优化器把重复写入折叠；
//! * 所有输入在计时前构造完毕，避免把构造开销算进被测路径；
//! * `to_slice` 使用恰好大小的缓冲区，因此数字里没有分配器噪声。
//!
//! # 维护预算
//!
//! 改动代码后若某个比值变差，正确的处理顺序是：
//!
//! 1. 先确认不是**测量噪声**：连续跑三次，看波动幅度（同一台机器上通常 <5%）；
//! 2. 再确认不是**输入变化**：本文件的输入数据（字符串长度、映射条数）也参与
//!    基线，改了它们等于换了基准；
//! 3. 最后才考虑调整 `ci/budgets.txt`。调整时要在提交信息里写清理由（例如
//!    「新增了嵌套深度检查，编码慢 8%，换取恶意输入防护」）。
//!
//! 不要为了让闸门通过而删掉场景：`check_budgets` 对「预算里列了但没测到」的
//! 比值同样判失败，这正是为了防止「删基准」这种作弊路径。
//!
//! # 已知的测量局限
//!
//! * 单次耗时在几十纳秒量级，受 CPU 频率调节影响明显；预热只能缓解、不能消除。
//! * `to_slice` 的缓冲区是同一块内存，反复写入会一直命中 L1，比真实场景乐观。
//! * 解码基准复用同一份字节，分支预测器在重复输入上表现得比真实负载好。
//!
//! 因此本文件的比值适合做**相对回归**，不适合当作绝对性能指标对外引用。

use std::collections::HashMap;
use std::env;
use std::fs;
use std::hint::black_box;
use std::io;
use std::process;
use std::time::Instant;

use ew_ordpack::{Decode, Encode};

/// 基准用的小结构体：同时实现 `ew_ordpack` 与 `bincode` 的编解码。
///
/// 两个 `derive` 同时存在，是为了让「同一份数据、两种实现」的对比尽可能公平。
#[derive(Encode, Decode, bincode::Encode, bincode::Decode, Clone, Copy, PartialEq, Debug)]
struct Point {
    /// 横坐标（zigzag varint）。
    x: i32,
    /// 纵坐标（zigzag varint）。
    y: i32,
}

/// `Point` 的 `packed` 版本：省掉字段数头，用来测量头部开销。
#[derive(Encode, Decode, Clone, Copy, PartialEq, Debug)]
#[ordpack(packed)]
struct PackedPoint {
    /// 横坐标。
    x: i32,
    /// 纵坐标。
    y: i32,
}

/// 混合字段结构体：整数、字符串、布尔与浮点，代表「典型业务对象」。
#[derive(Encode, Decode, bincode::Encode, bincode::Decode, Clone)]
struct User {
    /// 用户 ID。
    id: u64,
    /// 用户名。
    name: String,
    /// 是否激活。
    active: bool,
    /// 评分。
    score: f64,
}

/// 枚举基准：四种变体形态（单元、单字段、具名、字符串）。
#[derive(Encode, Decode, Clone)]
enum Event {
    /// 无载荷。
    Tick,
    /// 单字段载荷。
    Key(u32),
    /// 具名字段载荷。
    Resize { w: u16, h: u16 },
    /// 字符串载荷。
    Message(String),
}

/// 使用 `compat` 模式的 `User`：多一个长度前缀，用来测量该模式的固定开销。
#[derive(Encode, Decode, Clone)]
#[ordpack(compat)]
struct CompatUser {
    /// 用户 ID。
    id: u64,
    /// 用户名。
    name: String,
    /// 是否激活。
    active: bool,
    /// 评分。
    score: f64,
}

/// 未排序的 `HashMap` 包装：迭代顺序随机。
#[derive(Encode, Decode, Clone)]
struct PlainMap {
    /// 映射本体。
    entries: HashMap<String, u64>,
}

/// 排序编码的 `HashMap` 包装：`#[ordpack(sort)]` 会多一次排序开销。
#[derive(Encode, Decode, Clone)]
struct SortedMap {
    /// 映射本体（按编码后 key 字节排序写出）。
    #[ordpack(sort)]
    entries: HashMap<String, u64>,
}

// ---------------------------------------------------------------------------
// Point 的手写编解码器（线格式相同），作为性能下界参照。
// ---------------------------------------------------------------------------

// 手写实现的作用是给出「理论上界性能」：它就是同一份线格式在不考虑抽象成本时
// 的样子。与它的比值回答的问题是「trait 抽象 + 泛型 + 边界检查到底花了多少」：
//
// * 编码：`manual_encode_point` 直接写 `u16le(2)` 再写两个 zigzag varint，
//   没有 `Encoder` 包装、没有 `Result` 传播、不检查缓冲区剩余空间。
// * 解码：`manual_decode_point` 直接按字节索引读取，不做 varint 溢出检查、
//   不维护嵌套深度、不返回带偏移的错误。
//
// 因此这个比值不可能达到 1.0（除非牺牲上述安全性），预算里通常允许它在
// 1.0～2.5 倍之间。若某次改动把这个比值推高，说明热路径上多了一层不该有的
// 抽象（例如把 `write_u8` 从内联改成动态分发）。
//
// 注意手写实现也复用了同样的 varint / zigzag 位运算，因此它测的是「框架开销」，
// 而不是「编码算法差异」。

/// 把有符号整数做 zigzag 变换（与库内部实现一致）。
#[inline]
fn zigzag(value: i64) -> u64 {
    ((value as u64) << 1) ^ ((value >> 63) as u64)
}

/// 手写 varint 写入（不做边界检查：调用方保证缓冲区足够）。
#[inline]
fn write_varint(mut value: u64, out: &mut [u8], pos: &mut usize) {
    while value >= 0x80 {
        out[*pos] = (value as u8) | 0x80;
        *pos += 1;
        value >>= 7;
    }
    out[*pos] = value as u8;
    *pos += 1;
}

/// 手写 varint 读取（假设输入合法，不做溢出检查）。
#[inline]
fn read_varint(input: &[u8], pos: &mut usize) -> u64 {
    let mut result = 0u64;
    let mut shift = 0;
    loop {
        let byte = input[*pos];
        *pos += 1;
        result |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            return result;
        }
        shift += 7;
    }
}

/// zigzag 逆变换。
#[inline]
fn unzigzag(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

/// 手写编码 `Point`：`u16le(2)` + zigzag(x) + zigzag(y)。
///
/// 这条路径刻意写成「理论最优」形态：无泛型、无 trait 分发、无边界检查，
/// 用来标定库实现的性能下界。
#[inline]
fn manual_encode_point(point: &Point, out: &mut [u8]) -> usize {
    out[0] = 2;
    out[1] = 0;
    let mut pos = 2;
    write_varint(zigzag(point.x as i64), out, &mut pos);
    write_varint(zigzag(point.y as i64), out, &mut pos);
    pos
}

/// 手写解码 `Point`：跳过 2 字节字段数，读两个 zigzag varint。
#[inline]
fn manual_decode_point(input: &[u8]) -> Point {
    let mut pos = 2;
    let x = unzigzag(read_varint(input, &mut pos)) as i32;
    let y = unzigzag(read_varint(input, &mut pos)) as i32;
    Point { x, y }
}

// ---------------------------------------------------------------------------
// 结果收集
// ---------------------------------------------------------------------------

// 结果收集与输出分三层，职责刻意分开：
//
// 1. `Row`：一行测量结果（名字、字节数、编码耗时、解码耗时、可选的 `to_vec`
//    耗时）。名字用 `&'static str`，因为它同时是 `ratios()` 里查找用的键，
//    必须是编译期常量、且在同一进程内唯一。
// 2. `Bench`：负责「测量 + 打印 + 计算比值」。测量函数只关心循环与 `black_box`，
//    不关心输出格式；比值函数只关心「哪几行相除」，不关心怎么测出来。
// 3. `check_budgets` / `write_json`：把结果与外部文件（预算、基线）对照。
//
// 为什么名字必须稳定：CI 的预算文件按名字匹配比值。若某行改名而预算文件没改，
// `check_budgets` 会报「missing ratio」并失败——这是**有意**的，防止删掉某个
// 基准就让闸门静默失效。
//
// 为什么 `throughput` 要对 `ns <= 0.0` 特判：某些行的解码耗时为 0（例如只测了
// `to_vec` 的行），直接相除会得到 `inf`，进而在 JSON 里输出 `inf` 这种非法
// 数字，导致下游解析失败。

/// 一行基准结果。
struct Row {
    /// 场景名（同时作为比值查找的键，必须唯一且稳定）。
    name: &'static str,
    /// 编码后的字节数（用于换算吞吐量）。
    size: usize,
    /// 单次编码耗时（纳秒）。
    enc_ns: f64,
    /// 单次解码耗时（纳秒）。
    dec_ns: f64,
    /// `to_vec` 路径的单次耗时；`None` 表示该行没有测这条路径。
    to_vec_ns: Option<f64>,
}

impl Row {
    /// 编码吞吐（MB/s），由 `size` 与 `enc_ns` 换算。
    fn enc_mb_s(&self) -> f64 {
        throughput(self.size, self.enc_ns)
    }

    /// 解码吞吐（MB/s），由 `size` 与 `dec_ns` 换算。
    fn dec_mb_s(&self) -> f64 {
        throughput(self.size, self.dec_ns)
    }
}

/// 由字节数与纳秒耗时换算吞吐量（MB/s）。
///
/// 耗时非正时返回 0，避免除零产生 `inf` 污染后续比值的输出。
fn throughput(size: usize, ns: f64) -> f64 {
    if ns <= 0.0 {
        0.0
    } else {
        size as f64 / ns * 1000.0
    }
}

/// 基准结果集合。
#[derive(Default)]
struct Bench {
    /// 已测得的行，按测试顺序累积。
    rows: Vec<Row>,
}

impl Bench {
    /// 测量「`to_slice` 编码」与「`from_slice` 解码」两条路径。
    ///
    /// 每个场景先做 1000 次预热（让 CPU 频率、分支预测器与指令缓存进入稳态），
    /// 再计时 `iters` 次。编码循环里每轮都 `black_box(&mut buf)`，防止优化器
    /// 把重复的相同写入合并成一次。
    ///
    /// # 参数
    ///
    /// * `name` —— 场景名；
    /// * `value` —— 被编码的值；
    /// * `iters` —— 计时循环次数。
    ///
    /// # 返回
    ///
    /// `(编码纳秒, 解码纳秒)`。
    fn measure<T>(&mut self, name: &'static str, value: &T, iters: usize) -> (f64, f64)
    where
        T: Encode + for<'de> Decode<'de>,
    {
        let bytes = ew_ordpack::to_vec(value).unwrap();
        let size = bytes.len();
        // 预先分配恰好够用的缓冲区：编码路径因此完全没有分配开销。
        let mut buf = vec![0u8; size];

        for _ in 0..1_000 {
            black_box(ew_ordpack::to_slice(black_box(value), &mut buf).unwrap());
            black_box(ew_ordpack::from_slice::<T>(black_box(&bytes)).unwrap());
        }

        // 编码计时。
        let start = Instant::now();
        for _ in 0..iters {
            // 每轮都观察缓冲区，避免重复写入被优化器折叠。
            black_box(&mut buf);
            black_box(ew_ordpack::to_slice(black_box(value), &mut buf).unwrap());
        }
        let enc = start.elapsed().as_secs_f64();

        // 解码计时。
        let start = Instant::now();
        for _ in 0..iters {
            black_box(ew_ordpack::from_slice::<T>(black_box(&bytes)).unwrap());
        }
        let dec = start.elapsed().as_secs_f64();

        let enc_ns = enc * 1e9 / iters as f64;
        let dec_ns = dec * 1e9 / iters as f64;
        self.push(Row {
            name,
            size,
            enc_ns,
            dec_ns,
            to_vec_ns: None,
        });
        (enc_ns, dec_ns)
    }

    /// 测量 `to_vec` 路径（含分配）的单次耗时。
    ///
    /// 该行只填 `to_vec_ns`，编码 / 解码两列保持为 0，`push` 会据此选择不同的
    /// 打印格式。
    ///
    /// # 返回
    ///
    /// 单次 `to_vec` 的纳秒数。
    fn measure_to_vec<T: Encode>(&mut self, name: &'static str, value: &T, iters: usize) -> f64 {
        let size = ew_ordpack::to_vec(value).unwrap().len();
        for _ in 0..1_000 {
            black_box(ew_ordpack::to_vec(black_box(value)).unwrap());
        }
        let start = Instant::now();
        for _ in 0..iters {
            black_box(ew_ordpack::to_vec(black_box(value)).unwrap());
        }
        let ns = start.elapsed().as_secs_f64() * 1e9 / iters as f64;
        self.push(Row {
            name,
            size,
            enc_ns: ns,
            dec_ns: 0.0,
            to_vec_ns: Some(ns),
        });
        ns
    }

    /// 打印一行结果并收进集合。
    ///
    /// `to_vec` 行与普通行的列不同，因此分两种格式打印。
    fn push(&mut self, row: Row) {
        match row.to_vec_ns {
            Some(ns) => println!("{:<24} {:>6} B | to_vec {:>7.1} ns", row.name, row.size, ns),
            None => println!(
                "{:<24} {:>6} B | enc {:>7.1} ns ({:>6.0} MB/s) | dec {:>7.1} ns ({:>6.0} MB/s)",
                row.name,
                row.size,
                row.enc_ns,
                row.enc_mb_s(),
                row.dec_ns,
                row.dec_mb_s()
            ),
        }
        self.rows.push(row);
    }

    /// 按名字查找一行；缺失说明基准列表与比值列表不同步，直接 panic。
    fn get(&self, name: &str) -> &Row {
        self.rows
            .iter()
            .find(|row| row.name == name)
            .unwrap_or_else(|| panic!("missing benchmark row `{name}`"))
    }

    /// 计算与机器无关的比值，作为 CI 预算的度量。
    ///
    /// 每个比值都是「本项目耗时 / 参照实现耗时」，因此与具体机器的绝对性能无关。
    /// 小于 1 表示比参照更快。
    fn ratios(&self) -> Vec<(&'static str, f64)> {
        let point = self.get("Point");
        let packed = self.get("Point (packed)");
        let hand = self.get("Point (hand written)");
        let bincode = self.get("Point (bincode 2)");
        let vec_1k = self.get("Vec<u8> 1KiB");
        let bytes_1k = self.get("Bytes<Vec<u8>> 1KiB");
        let vec_64k = self.get("Vec<u8> 64KiB");
        let bytes_64k = self.get("Bytes<Vec<u8>> 64KiB");

        vec![
            ("point_enc_vs_hand", point.enc_ns / hand.enc_ns),
            ("point_dec_vs_hand", point.dec_ns / hand.dec_ns),
            ("point_enc_vs_bincode", point.enc_ns / bincode.enc_ns),
            ("point_dec_vs_bincode", point.dec_ns / bincode.dec_ns),
            (
                "packed_point_enc_vs_bincode",
                packed.enc_ns / bincode.enc_ns,
            ),
            (
                "packed_point_dec_vs_bincode",
                packed.dec_ns / bincode.dec_ns,
            ),
            // `Bytes` 相对 `Vec<u8>` 的解码加速比：应显著大于 1（批量 memcpy）。
            ("bytes_1k_dec_speedup", vec_1k.dec_ns / bytes_1k.dec_ns),
            ("bytes_64k_dec_speedup", vec_64k.dec_ns / bytes_64k.dec_ns),
        ]
    }
}

/// 用 bincode 2 测量 `Point` 的编解码耗时，作为外部参照实现。
///
/// bincode 使用 `varint` + zigzag 的 `standard()` 配置，与 `ew_ordpack` 的
/// 整数编码方式接近，因此这两个比值最能反映实现质量差异。
fn bench_bincode_point(point: &Point, iters: usize) -> (f64, f64) {
    let config = bincode::config::standard();
    let bytes = bincode::encode_to_vec(point, config).unwrap();
    let mut out = [0u8; 16];

    // 预热：与 `Bench::measure` 保持一致的 1000 次。
    for _ in 0..1_000 {
        black_box(&mut out);
        black_box(bincode::encode_into_slice(*black_box(point), &mut out, config).unwrap());
        black_box(bincode::decode_from_slice::<Point, _>(black_box(&bytes), config).unwrap());
    }

    let start = Instant::now();
    for _ in 0..iters {
        black_box(&mut out);
        black_box(bincode::encode_into_slice(*black_box(point), &mut out, config).unwrap());
    }
    let enc = start.elapsed().as_secs_f64() * 1e9 / iters as f64;

    let start = Instant::now();
    for _ in 0..iters {
        black_box(bincode::decode_from_slice::<Point, _>(black_box(&bytes), config).unwrap());
    }
    let dec = start.elapsed().as_secs_f64() * 1e9 / iters as f64;

    (enc, dec)
}

// ---------------------------------------------------------------------------
// CI 输出
// ---------------------------------------------------------------------------

// 输出层只做「把数字写出去」和「把预算读进来」，不参与测量。两个文件的格式都
// 刻意保持人可读、可 diff：
//
// * `--save` / `--json` 写同一种 JSON：`rows` 记录绝对耗时，`ratios` 记录
//   与参照实现的比值。CI 只对 `ratios` 设闸门，因为绝对耗时依赖机器。
// * `--check` 读 `ci/budgets.txt`：每行 `name min max`，两个边界都支持 `inf`。
//
// 读取预算时有三个必须处理的细节：
//
// 1. **UTF-8 BOM**：Windows 编辑器可能给文件加 BOM，不剥掉就会拼进第一个预算
//    名，导致那个名字永远匹配不上（表现为「missing ratio」）。
// 2. **注释与空行**：允许 `#` 注释，方便在预算文件里写理由。
// 3. **缺项即失败**：预算里列了但本次没测到的比值算失败，防止「删基准绕过
//    闸门」。
//
// `parse_bound` 单独成函数，是为了让 `inf` 与非法值（报 `InvalidData`）的处理
// 集中在一处，两个边界共用同一套解析逻辑。

/// 把结果与比值写成 JSON 文件（供 CI 归档或对比历史基线）。
///
/// 手写 JSON 而不是引入序列化依赖：本 crate 的 dev-dependencies 只有 `bincode`，
/// 输出结构也足够简单。字段名与 `ci/baseline.json` 的既有格式保持一致。
fn write_json(bench: &Bench, ratios: &[(&'static str, f64)], path: &str) -> io::Result<()> {
    let mut out = String::from(
        "{\n  \"version\": 1,\n  \"note\": \"Absolute timings are machine-specific; CI gates on ci/budgets.txt ratios.\",\n  \"rows\": [\n",
    );
    for (index, row) in bench.rows.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        // `to_vec` 行为 `null`，其余为数值，便于下游用同一套解析逻辑。
        let to_vec = match row.to_vec_ns {
            Some(value) => format!("{value:.3}"),
            None => "null".to_string(),
        };
        out.push_str(&format!(
            "    {{\"name\": \"{}\", \"size\": {}, \"enc_ns\": {:.3}, \"dec_ns\": {:.3}, \"enc_mb_s\": {:.1}, \"dec_mb_s\": {:.1}, \"to_vec_ns\": {}}}",
            row.name,
            row.size,
            row.enc_ns,
            row.dec_ns,
            row.enc_mb_s(),
            row.dec_mb_s(),
            to_vec
        ));
    }
    out.push_str("\n  ],\n  \"ratios\": {");
    for (index, (name, value)) in ratios.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&format!("\n    \"{name}\": {value:.3}"));
    }
    out.push_str("\n  }\n}\n");
    fs::write(path, out)
}

/// 解析预算里的一个边界值，额外支持 `inf`（表示不设上限）。
fn parse_bound(text: &str) -> Result<f64, io::Error> {
    if text.eq_ignore_ascii_case("inf") {
        return Ok(f64::INFINITY);
    }
    text.parse::<f64>().map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid bound `{text}`"),
        )
    })
}

/// 读取预算文件，返回 `(比值名, 下界, 上界)` 列表。
///
/// 文件格式：每行 `name min max`，空行与 `#` 开头的注释行被忽略。
/// 两个边界都可以写 `inf`（通常用于只关心下界的加速比）。
///
/// 注意：Windows 编辑器可能给文件加上 UTF-8 BOM，必须先剥掉，否则 BOM 会被
/// 拼进第一个预算名，导致该名字永远匹配不上。
fn load_budgets(path: &str) -> io::Result<Vec<(String, f64, f64)>> {
    let mut out = Vec::new();
    let text = fs::read_to_string(path)?;
    for (line_no, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(name), Some(min), Some(max)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{path}:{}: expected `name min max`", line_no + 1),
            ));
        };
        out.push((name.to_string(), parse_bound(min)?, parse_bound(max)?));
    }
    Ok(out)
}

/// 对照预算文件检查当前比值。
///
/// 预算里列出但本次没有测到的比值也算失败——否则改名或删基准就能让闸门静默
/// 失效。
///
/// # 返回
///
/// 全部满足返回 `Ok(true)`；有违反项返回 `Ok(false)`（调用方据此设置退出码）。
fn check_budgets(bench: &Bench, path: &str) -> io::Result<bool> {
    let budgets = load_budgets(path)?;
    let ratios = bench.ratios();
    let mut failures = 0;
    println!("\nperformance budgets ({path})");
    for (name, min, max) in &budgets {
        match ratios.iter().find(|(ratio, _)| ratio == name) {
            Some((_, value)) => {
                let ok = *value >= *min && *value <= *max;
                if !ok {
                    failures += 1;
                }
                println!(
                    "{name:<26} {value:>8.2}x  budget [{min:.2}, {max:.2}]  {}",
                    if ok { "ok" } else { "FAIL" }
                );
            }
            None => {
                failures += 1;
                println!("{name:<26}      ???  missing ratio");
            }
        }
    }
    if failures == 0 {
        println!("all performance budgets met");
        Ok(true)
    } else {
        println!("{failures} performance budget(s) violated");
        Ok(false)
    }
}

// ---------------------------------------------------------------------------

// 程序主体的组织方式：**先构造全部输入，再统一测量**。
//
// 这样做的原因有两个：
//
// 1. 若在测量之间穿插构造（`format!`、`collect`、`clone`），构造开销会被算进
//    相邻的计时区间，尤其在「单次几十纳秒」的场景里误差可达数十个百分点；
// 2. 所有输入都在同一时刻存活，编译器无法把某个输入判定为「未使用」而提前
//    优化掉，测量的是真实的堆上数据。
//
// 迭代次数按经验选定：目标是把每个场景的测量时间控制在 10～100 毫秒量级——
// 太短会被计时器分辨率主导，太长会让整个示例跑得像测试套件。因此小对象用
// 数百万次、大对象（64 KiB 块）只用数千次。
//
// 三种参数（`--json` / `--save` / `--check`）可以同时给出：先写基线、再写结果、
// 最后对照预算，方便一次性完成「记录 + 校验」。

/// 程序入口：解析参数、跑全部基准、按需输出 JSON / 检查预算。
///
/// 支持的参数：`--json <path>`、`--save <path>`、`--check <budgets>`、`--help`。
/// 未知参数直接以退出码 2 结束，避免拼写错误被当成「无参数」而悄悄跑一遍完整
/// 基准（那会浪费 CI 时间）。
fn main() {
    let mut json_path: Option<String> = None;
    let mut save_path: Option<String> = None;
    let mut check_path: Option<String> = None;

    // 手工解析 `--flag value` 形式的参数，避免为示例引入 clap 依赖。
    let args: Vec<String> = env::args().skip(1).collect();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json_path = args.get(index + 1).cloned();
                index += 2;
            }
            "--save" => {
                save_path = args.get(index + 1).cloned();
                index += 2;
            }
            "--check" => {
                check_path = args.get(index + 1).cloned();
                index += 2;
            }
            "--help" | "-h" => {
                println!("usage: bench [--json <path>] [--save <path>] [--check <budgets>]");
                return;
            }
            other => {
                eprintln!("unknown argument `{other}` (try --help)");
                process::exit(2);
            }
        }
    }

    // ---- 准备各场景的输入数据 ----
    let point = Point { x: 1, y: -2 };
    let user = User {
        id: 42,
        name: "Aristotle".into(),
        active: true,
        score: 61.5,
    };
    // 1000 个 Point：小元素 + 大量重复，主要测长度前缀与循环开销。
    let points: Vec<Point> = (0..1_000).map(|i| Point { x: i, y: -i }).collect();
    // 1000 个 u32：单字节 varint 的密集场景。
    let numbers: Vec<u32> = (0..1_000).collect();
    // 100 项字符串键映射：哈希表迭代 + 字符串编码。
    let mut map = HashMap::new();
    for i in 0..100 {
        map.insert(format!("key-{i}"), i as u64);
    }
    // 100 个枚举：四种变体轮换，测 tag 分支预测。
    let events: Vec<Event> = (0..100)
        .map(|i| match i % 4 {
            0 => Event::Tick,
            1 => Event::Key(i),
            2 => Event::Resize {
                w: i as u16,
                h: i as u16,
            },
            _ => Event::Message(format!("msg-{i}")),
        })
        .collect();

    // ---- 二进制大块数据：对比逐元素路径与 `Bytes` 批量路径 ----
    let blob: Vec<u8> = (0..1024).map(|i| (i % 251) as u8).collect();
    let big_blob: Vec<u8> = (0..64 * 1024).map(|i| (i % 251) as u8).collect();
    let bulk_1k = ew_ordpack::Bytes(blob.clone());
    let bulk_64k = ew_ordpack::Bytes(big_blob.clone());
    let text = "x".repeat(1024);
    let compat_user = CompatUser {
        id: 42,
        name: "Aristotle".into(),
        active: true,
        score: 61.5,
    };
    let plain_map = PlainMap {
        entries: map.clone(),
    };
    let sorted_map = SortedMap {
        entries: map.clone(),
    };

    println!("ew_ordpack micro-benchmarks (encode = to_slice, no allocation)");
    println!("{}", "-".repeat(100));

    let mut bench = Bench::default();

    // ---- 核心场景：迭代次数按「单次耗时 × 总时长 ≈ 常数」粗略选定 ----
    bench.measure("Point", &point, 5_000_000);
    bench.measure("Point (packed)", &PackedPoint { x: 1, y: -2 }, 5_000_000);
    bench.measure("User", &user, 2_000_000);
    bench.measure("Vec<Point> x1000", &points, 50_000);
    bench.measure("Vec<u32> x1000", &numbers, 200_000);
    bench.measure("HashMap<String,u64>", &map, 50_000);
    bench.measure("Vec<Event> x100", &events, 200_000);
    bench.measure("Vec<u8> 1KiB", &blob, 200_000);
    bench.measure("Vec<u8> 64KiB", &big_blob, 5_000);
    bench.measure("Bytes<Vec<u8>> 1KiB", &bulk_1k, 200_000);
    bench.measure("Bytes<Vec<u8>> 64KiB", &bulk_64k, 5_000);
    bench.measure("String 1KiB", &text, 200_000);
    bench.measure("u32 (one varint)", &300u32, 20_000_000);
    bench.measure("Vec<u32> x1", &vec![300u32], 10_000_000);
    bench.measure("User (compat)", &compat_user, 2_000_000);
    bench.measure("HashMap plain", &plain_map, 50_000);
    bench.measure("HashMap sorted", &sorted_map, 20_000);
    // `to_vec` 路径单独测：包含分配成本，与 `to_slice` 的差额即分配开销。
    bench.measure_to_vec("User (to_vec)", &user, 1_000_000);
    bench.measure_to_vec("Vec<u32> x1000 (to_vec)", &numbers, 50_000);

    // ---- 手写下界（floor） ----
    let iters = 5_000_000;
    let mut buf = [0u8; 8];
    let bytes = ew_ordpack::to_vec(&point).unwrap();

    for _ in 0..1_000 {
        black_box(&mut buf);
        black_box(manual_encode_point(black_box(&point), &mut buf));
        black_box(manual_decode_point(black_box(&bytes)));
    }

    let start = Instant::now();
    for _ in 0..iters {
        black_box(&mut buf);
        black_box(manual_encode_point(black_box(&point), &mut buf));
    }
    let manual_enc = start.elapsed().as_secs_f64() * 1e9 / iters as f64;

    let start = Instant::now();
    for _ in 0..iters {
        black_box(manual_decode_point(black_box(&bytes)));
    }
    let manual_dec = start.elapsed().as_secs_f64() * 1e9 / iters as f64;

    // 手写实现的字节数是 4（`02 00 02 03`），与库实现一致。
    bench.push(Row {
        name: "Point (hand written)",
        size: 4,
        enc_ns: manual_enc,
        dec_ns: manual_dec,
        to_vec_ns: None,
    });

    // ---- bincode 2 参照实现 ----
    let (bincode_enc, bincode_dec) = bench_bincode_point(&point, iters);
    bench.push(Row {
        name: "Point (bincode 2)",
        size: bincode::encode_to_vec(point, bincode::config::standard())
            .unwrap()
            .len(),
        enc_ns: bincode_enc,
        dec_ns: bincode_dec,
        to_vec_ns: None,
    });

    // ---- 可选：`unchecked` 路径（关闭每次写入的边界检查） ----
    #[cfg(feature = "unchecked")]
    {
        let mut ubuf = [0u8; 8];
        for _ in 0..1_000 {
            // SAFETY: 缓冲区大于 Point::encoded_len()。
            unsafe {
                black_box(ew_ordpack::to_slice_unchecked(black_box(&point), &mut ubuf).unwrap())
            };
        }
        let start = Instant::now();
        for _ in 0..iters {
            // SAFETY: 同上。
            unsafe {
                black_box(ew_ordpack::to_slice_unchecked(black_box(&point), &mut ubuf).unwrap())
            };
        }
        let ns = start.elapsed().as_secs_f64() * 1e9 / iters as f64;
        println!(
            "{:<24} {:>6} B | enc {ns:>7.1} ns    | to_slice_unchecked",
            "Point", 4
        );
    }

    // ---- 打印比值 ----
    let ratios = bench.ratios();
    println!();
    for (name, value) in &ratios {
        println!("{name:<26} {value:>8.2}x");
    }

    // ---- 按参数输出 ----
    if let Some(path) = save_path {
        if let Err(err) = write_json(&bench, &ratios, &path) {
            eprintln!("failed to write `{path}`: {err}");
            process::exit(2);
        }
        println!("\nbaseline written to {path}");
    }

    if let Some(path) = json_path {
        if let Err(err) = write_json(&bench, &ratios, &path) {
            eprintln!("failed to write `{path}`: {err}");
            process::exit(2);
        }
        println!("results written to {path}");
    }

    if let Some(path) = check_path {
        match check_budgets(&bench, &path) {
            Ok(true) => {}
            // 预算被违反：非零退出码让 CI 失败。
            Ok(false) => process::exit(1),
            Err(err) => {
                eprintln!("failed to read budgets `{path}`: {err}");
                process::exit(2);
            }
        }
    }
}
