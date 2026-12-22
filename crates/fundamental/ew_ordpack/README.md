# ew_ordpack

**编译期 schema 驱动的序列化：每个类型显式选择 `compat`（字段数 + 8 字节长度头）、`struct`（固定宽度字段 + 4 字节长度头）或 `json`（纯 UTF-8 JSON）；二进制模式在线格式里不写字段名或字段 ID。枚举只能使用 `json`。**

[用户手册](docs/manual.md) · [设计文档](docs/design.md) · [基准](examples/bench.rs)

```rust
use ew_ordpack::{Decode, Encode};

#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct User {
    id: u64,
    name: String,
    active: bool,
}

let user = User { id: 1, name: "ab".into(), active: true };
let bytes = ew_ordpack::to_vec(&user).unwrap();

// u16le(字段数) | u64le(负载长度) | 字段
// 03 00 | 05 00 00 00 00 00 00 00 | 01 | 02 61 62 | 01
//                                  id   "ab"      active
let decoded: User = ew_ordpack::from_slice(&bytes).unwrap();
assert_eq!(decoded, user);
```

## 设计要点

- **三种容器模式，三选一**：`compat` 在字段前写 `u16le(字段数)` 和 `u64le(负载长度)`；`struct` 写 `u32le(负载长度)` 加固定宽度小端字段区；`json` 直接输出纯 UTF-8 JSON（需要 `json` feature 与 `serde`/`serde_json`）。枚举只能使用 `json`，`compat` / `struct` 仅支持结构体。
- **解码全靠类型定义**：二进制模式没有运行期形状表、没有 visitor，全部单态化后被 LLVM 内联；JSON 模式把编解码委托给 serde。
- **演进方式**：`compat` 结构体在尾部追加字段；`struct` 结构体在固定宽度字段尾部追加字段（缺失字段需要默认值，长度必须落在字段边界上）；`json` 的结构演进由 serde 决定。
- **零拷贝**：`&'de str` / `&'de [u8]` 直接借用输入切片。
- **默认零 `unsafe`**；`no_std` 可用（core-only 或 +alloc）；JSON 模式需要 `std`，不参与 `no_std` 构建。
- **feature**：默认仍是 `std`、`derive`；`json`（纯 JSON 模式）与 `unchecked` 需要显式启用。

## 线格式（v5）

| Rust 类型 | 编码 |
|---|---|
| `u8` / `i8` | 原始字节 |
| `u16`..`u128` | LEB128 varint |
| `i16`..`i128` | zigzag varint |
| `f32` / `f64` | IEEE-754 小端 |
| `bool` | `0x00` / `0x01` |
| `char` | varint 标量 |
| `String` / `&str` | `varint(len)` + UTF-8 |
| `Vec<T>` / `&[T]` | `varint(len)` + 元素 |
| `[T; N]` | 元素（无长度） |
| `Option` / `Result` | 1 字节 tag |
| 结构体（`compat`） | `u16le(字段数)` + `u64le(负载长度)` + 字段 |
| 结构体（`struct`） | `u32le(负载长度)` + 固定宽度小端字段区 |
| 结构体 / 枚举（`json`） | 纯 UTF-8 JSON，无长度前缀 |

每个派生结构体和枚举都必须显式选择 `compat`、`json`、`struct` 之一（枚举只能选择 `json`），三者互斥；缺少模式或同时选择多个都会编译报错。`#[ordpack(packed)]` 与 `#[ordpack(transparent)]` 均已移除，newtype 也必须显式选择一种模式。

当前 `FORMAT_VERSION` 为 5。v2 把 `compat` 的负载长度从 varint 改为固定 8 字节小端 `u64`；v3 移除了默认字段数模式和 `transparent`，并把枚举限制为 `packed`；v4 新增 `json` 与 `struct` 模式，并把容器模式混入派生类型指纹（`fingerprint_init_mode` / `fingerprint_mode`）；v5 移除了 `packed` 模式，枚举只能使用 `json`，结构体使用 `compat` / `json` / `struct`，指纹的模式标记只剩 `compat` / `json` / `struct`。v5 及更早的旧指纹可能失效；旧 `packed` 数据无法由新代码解码（该模式已不存在）。

## 属性

```rust
#[derive(Encode, Decode)]
#[ordpack(compat)]
struct Config {
    id: u64,
    #[ordpack(default)]              // 旧数据缺这个字段时用 Default 补齐
    retries: u32,
    #[ordpack(skip)]                 // 不编码，解码用默认值
    cache: Option<String>,
}

#[derive(Encode, Decode)]
#[ordpack(compat)]                   // 写字段数与 8 字节负载长度：新数据可被旧类型解码
struct Record {
    id: u64,
    #[ordpack(default)]
    score: u32,
}

#[derive(Encode, Decode)]
#[ordpack(compat)]
struct Registry {
    #[ordpack(sort)]                 // 按编码后的键排序，输出与哈希顺序无关
    entries: HashMap<String, u64>,
}

#[derive(Encode, Decode, serde::Serialize, serde::Deserialize)]
#[ordpack(json)]
#[serde(rename_all = "camelCase")]
enum Event {
    Tick,
    Key(u32),
    Resize { w: u16, h: u16 },
}

#[derive(Encode, Decode, serde::Serialize, serde::Deserialize)]
#[ordpack(json)]                     // 纯 JSON：没有长度前缀，字段行为由 serde 属性决定
struct Profile {
    id: u64,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Encode, Decode)]
#[ordpack(struct)]                   // 固定宽度字段 + u32le 负载长度，支持尾部追加
struct HeaderV4 {
    magic: u32,
    #[ordpack(default)]
    flags: u32,
}
```

完整清单：容器级 `crate`、`compat`、`json`、`struct`、`bound`、`rename`（当前仅解析，不生效）；字段级 `skip`、`default`、`default = "path"`、`rename`、`sort`；变体级没有任何 `#[ordpack(...)]` 属性。`#[ordpack(with = ...)]` 已随 `packed` 模式一起移除，宏会报 “`with` is no longer supported because `packed` mode was removed”；`struct` 字段不允许 `skip`、`sort`；`json` 模式下字段与变体不能写 `#[ordpack(...)]`，JSON 字段行为使用 `serde` 属性（如 `rename`、`skip`、`default`、枚举表示）。

## 性能

`cargo run --release --example bench`（x86_64，release + thin LTO，多轮本机运行的代表值）：

| 负载 | 大小 | encode | decode |
|---|---|---|---|
| `Point` | 12 B | **1.6 ns** | **4.3 ns** |
| `User` | 30 B | 3.0 ns | 33.2 ns |
| `Vec<Point>` × 1000 | 13873 B | 3715.1 ns | 4643.2 ns |
| `Vec<u32>` × 1000 | 1874 B | 663.3 ns | 1864.7 ns |
| `Vec<u8>` × 1 KiB | 1026 B | 17.7 ns | 653.6 ns |
| `Vec<u8>` × 64 KiB | 65539 B | 1006.0 ns | 51971.1 ns |
| `Bytes<Vec<u8>>` × 1 KiB | 1026 B | 8.1 ns | **35.9 ns** |
| `Bytes<Vec<u8>>` × 64 KiB | 65539 B | 950.6 ns | **6831.0 ns** |
| `String` × 1 KiB | 1026 B | 7.9 ns | 61.7 ns |
| `u32`（单个 varint） | 2 B | 1.0 ns | 2.8 ns |
| `Vec<u32>` × 1 | 3 B | 1.4 ns | 33.5 ns |
| `HashMap` plain | 801 B | 418.9 ns | 5190.7 ns |
| `HashMap` sorted | 801 B | 3393.9 ns | 5177.0 ns |
| `User`（`to_vec`） | 30 B | to_vec 33.1 ns | — |
| `Vec<u32>` × 1000（`to_vec`） | 1874 B | to_vec 1442.1 ns | — |
| `Point`（无检查手写） | 12 B | 1.5 ns | 1.7 ns |
| `Point`（bincode 2 对照） | 2 B | 3.5 ns | 6.8 ns |

`Point` 与 `User` 都使用 `compat`；`Point` 的 compat 负载是 12 B（10 字节头 + 2 字节字段），而 bincode 2 的 `Point` 是 2 B。手写与 bincode 行只是**时间参照**，线格式与头部不同，不代表字节数或格式等价。

- 与 bincode 2 相比（时间比值，线格式/头部不同）：编码 **0.44×**，解码 **0.62×**。
- 与无检查手写相比：编码 **1.05×**，解码 **2.50×**（差在 `Result` 传播与边界检查）。
- `Point` 的 `compat` 固定带 10 字节头部（2 字节字段数 + 8 字节长度）；`struct` 结构体则是 4 字节 `u32le` 负载长度加固定宽度字段区。
- 二进制 blob 用 `Bytes<T>`：解码比 `Vec<u8>` 快约 18.19 倍（1 KiB）到 7.61 倍（64 KiB）。
- 需要再压编码时可用 `unchecked` feature + `to_slice_unchecked`（约再快 25%，但需保证缓冲区足够大）。

## 性能技巧

```rust
// 1. 编码到已有缓冲区：零分配
let mut buf = [0u8; 32];
let used = ew_ordpack::to_slice(&value, &mut buf)?;

// 2. 二进制数据用批量包装
let frame = Frame { payload: Bytes(bytes), .. };

// 3. 极端热路径（需自行保证 out.len() >= encoded_len）
#[cfg(feature = "unchecked")]
let used = unsafe { ew_ordpack::to_slice_unchecked(&value, &mut out)? };
```

## 流式解码

```rust
use std::io::Cursor;
use ew_ordpack::StreamDecoder;

let mut bytes = ew_ordpack::to_vec(&a).unwrap();
bytes.extend(ew_ordpack::to_vec(&b).unwrap());

let mut decoder = StreamDecoder::new(Cursor::new(bytes));
let first: Row = decoder.decode()?;   // 只消费自己的字节
let second: Row = decoder.decode()?;  // 剩下的仍在缓冲区里
```

- `from_reader(reader)`：读到结尾解一个值，要求全部字节被消费。
- `StreamDecoder::decode()`：逐条解码，内部缓冲区按需几何增长。
- `json` 值没有长度前缀：`StreamDecoder` / `from_slice_prefix` 通过 `Reader::remaining_slice()` 和 serde 的 `StreamDeserializer` 做自定界解析，需要 `json` feature。对象、数组、字符串天然自定界。
- `json` 类型只适合顶层值，或作为另一个 JSON 类型内部的字段（由 serde 递归序列化）；它不能嵌入 `compat` / `struct` 等二进制模式。
- `DecodeOwned` 对所有权类型自动成立；`&str` / `&[u8]` 不能满足 `for<'de> Decode<'de>`，编译期即被拒绝。
- I/O 失败映射为 `ErrorKind::Io(io::ErrorKind)`。

## 当前限制

- `compat` 与 `struct` 只支持结构体；枚举只能使用 `json`。`packed` 模式已移除。
- `compat` 每个结构体固定多 10 字节头（`u16le` 字段数 + `u64le` 负载长度）；`struct` 固定多 4 字节 `u32le` 负载长度并只支持固定宽度字段。
- `struct` 字段只支持 `StructValue` 的固定宽度类型：`u8`/`u16`/`u32`/`u64`/`u128`、`i8`/`i16`/`i32`/`i64`/`i128`、`f32`/`f64`、`bool`、`char`、`[T; N]`；不支持 `usize`/`isize`、`NonZero*`、`String`、`Vec`、map、`Option`、`Result`、枚举，也不能嵌套另一个 `struct` 模式类型。字段区是安全可移植的固定布局，不是 Rust 结构体内存映像，不需要 `#[repr(C, packed)]`，也不使用 unsafe memcpy。`struct` 类型可以作为 `compat` 字段（自带 `u32le` 长度头、`encoded_len` 精确已知，外层 `compat` 的字段数不变），新旧结构可互相解码。
- `struct` 字段不允许 `skip`、`sort`；允许 `default` / `default = "path"`；尾部追加字段缺失默认值时旧数据会报 `MissingField`。公开 trait `StructValue` 提供字段的 `SIZE` 与 `KIND`，`struct` 字段指纹使用 `StructValue::KIND`。
- `json` 需要显式启用 `json` feature（依赖 `std`、`serde`、`serde_json`），类型必须实现 `serde::Serialize` 与 `serde::de::DeserializeOwned`（通常 `#[derive(Serialize, Deserialize)]`）；不能用于借用字段。
- `json` 的 `encoded_len()` 固定返回 `None`：`to_slice_unchecked` 不适用；作为 `compat` 字段编码时因长度未知返回 `Unsupported`；作为 `struct` 字段因固定宽度约束在编译期失败。
- `json` 不是带长度前缀的 JSON 帧：输出是纯 JSON；适合顶层值，或作为另一个 JSON 类型内部的字段（由 serde 递归序列化）。它不能作为二进制字段嵌入。`from_slice` 会验证 `TrailingBytes`，不会自动忽略顶层 JSON 尾部的换行/空白。不提供 `Reader::remaining_slice()` 的自定义 Reader 会返回 `Unsupported`。
- `json` 模式不能写字段级/变体级 `#[ordpack(...)]`（宏直接报编译错误）；JSON 指纹只作类型/形状辅助，字段名/类型文本纳入，但 serde 的 `rename` 等属性不会反映到二进制指纹，JSON schema 演进由 serde 决定。
- JSON 序列化/语法错误使用 `ErrorKind::Json { line, column }`。
- newtype（单字段元组结构体）不再自动透明，必须显式选择 `compat`、`json` 或 `struct`；`#[ordpack(transparent)]` 是编译错误。
- `#[ordpack(with = ...)]` 已随 `packed` 模式移除；`#[ordpack(packed)]` 现在也是编译错误（提示改用 `compat` / `json` / `struct`）。
- 枚举变体不解析任何 `#[ordpack(...)]` 属性；JSON 枚举的表示使用 serde 属性（如 `rename_all`、`tag` 等）。
- `ErrorKind::FieldCount` 与 `ErrorKind::InvalidVariant` 作为公开错误变体保留，但当前派生代码不再生成它们（field count 旧模式已移除，binary enum tag 已移除）。
- 字段重排 / 中间插入 = 破坏性变更；请用 `FINGERPRINT` 或 golden test 守住。
- `HashMap` / `HashSet` 默认按哈希顺序输出；需要确定性时加 `#[ordpack(sort)]` 或改用 `BTreeMap`。
- `Path` / `OsStr` 仅支持 UTF-8。

## 模糊测试

```bash
cargo test                       # 含 tests/fuzz_smoke.rs（稳定版可跑的随机属性测试）

# 可选的 cargo-fuzz 深度模糊测试（不是构建/测试的必要依赖）
cargo install cargo-fuzz
cargo +nightly fuzz run decode
cargo +nightly fuzz run roundtrip
```

> `fuzz/` 是独立的可选工程，只有运行它才需要 nightly；库本身、`cargo test` 和 CI 全部在 stable 上运行。
> Windows 上 `libfuzzer-sys` 需要 MSVC 工具链；本仓库用
> `cargo +nightly-x86_64-pc-windows-msvc check --manifest-path fuzz/Cargo.toml` 验证过目标可编译。

`fuzz/fuzz_targets/decode.rs` 对任意字节输入解码多种类型；`roundtrip.rs` 对成功解码的值重新编码并比对。

## CI 性能基线

CI **不用绝对耗时**做门槛（跨机器不可比），而是用**同进程内的比值预算**：
每个比值的分子分母都在同一次运行、同一台机器上测得。

- [`ci/budgets.txt`](ci/budgets.txt)：比值的上下界，`--check` 据此判定，违反则退出码 1。
- [`ci/baseline.json`](ci/baseline.json)：一次完整测量的快照，供对比与归档（绝对数字会随机器变化）。
- 每次 CI 运行产出 `target/bench.json` 工件，保留完整指标。

```bash
cargo run --release --example bench -- --check ci/budgets.txt
cargo run --release --example bench -- --save ci/baseline.json   # 更新快照
```

当前预算（本机实测值 → 门槛）：

| 比值 | 实测 | 预算 |
|---|---|---|
| `point_enc_vs_hand` | 1.05× | ≤ 1.50 |
| `point_dec_vs_hand` | 2.50× | ≤ 4.00 |
| `point_enc_vs_bincode` | 0.44× | ≤ 1.50 |
| `point_dec_vs_bincode` | 0.62× | ≤ 1.20 |
| `bytes_1k_dec_speedup` | 18.19× | ≥ 5.0 |
| `bytes_64k_dec_speedup` | 7.61× | ≥ 1.5 |

调整预算时改 `ci/budgets.txt`，并在 PR 中说明原因。

## 示例

| 示例 | 内容 |
|---|---|
| `cargo run --example demo_basic` | 结构体、容器、`to_slice`、零拷贝、`Bytes`、错误信息 |
| `cargo run --example demo_file` | 单条记录存文件：magic + 格式版本 + schema 指纹 |
| `cargo run --example demo_streaming` | 多条记录流式追加与逐条解码、截断检测 |
| `cargo run --example demo_versioning` | 尾部追加字段、`compat` 跳过未知尾部、schema 指纹 |
| `cargo run --example demo_json --features json` | 纯 JSON 顶层输出、serde 属性、JSON 类型嵌套 |
| `cargo run --example demo_struct` | 固定宽度字段、`u32le` 负载长度、尾部追加与嵌入 `compat` |

完整说明见[用户手册](docs/manual.md)。

`Cargo.toml` 为 `demo_json` 设置了 `required-features = ["json"]`，因此必须带 `--features json` 运行；其余示例使用默认 feature 即可。

## 测试

```bash
cargo test                                                 # 默认 98 个测试
cargo test --features json                                 # 额外 14 个 JSON 测试（共 112）
cargo test --features unchecked                            # 额外 1 个（共 99）
cargo test --features json,unchecked                       # 共 113 个
cargo build --no-default-features --features derive        # core-only
cargo build --no-default-features --features alloc,derive  # no_std + alloc
```

## License

MIT OR Apache-2.0
