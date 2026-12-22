# ew_ordpack

**编译期 schema 驱动的二进制序列化：每个类型显式选择 `packed`（无头部）或 `compat`（字段数 + 8 字节长度头），线格式里不写字段名或字段 ID。**

[用户手册](docs/manual.md) · [设计文档](docs/design.md) · [基准](examples/bench.rs)

```rust
use ew_ordpack::{Decode, Encode};

#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct User {
    id: u64,
    name: String,
    active: bool,
}

let user = User { id: 1, name: "ab".into(), active: true };
let bytes = ew_ordpack::to_vec(&user).unwrap();

// 01 | 02 61 62 | 01
// id    "ab"    active
let decoded: User = ew_ordpack::from_slice(&bytes).unwrap();
assert_eq!(decoded, user);
```

## 设计要点

- **不写字段名、不写字段 ID**：`packed` 结构体直接把字段按声明顺序写出，没有任何头部；`compat` 结构体在字段前写 `u16le(字段数)` 和 `u64le(负载长度)`。
- **解码全靠类型定义**：没有运行期形状表、没有 visitor，全部单态化后被 LLVM 内联。
- **唯一的安全演进方式：在 `compat` 结构体的尾部追加字段**。旧数据解码到新类型时，缺失字段用 `#[ordpack(default)]` 补齐；新数据解码到旧类型时，旧类型按长度跳过未知尾部。`packed` 布局固定，不支持字段演进。
- **零拷贝**：`&'de str` / `&'de [u8]` 直接借用输入切片。
- **默认零 `unsafe`**；`no_std` 可用（core-only 或 +alloc）。

## 线格式（v3）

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
| 结构体（`packed`） | 字段按声明顺序，无头部 |
| 结构体（`compat`） | `u16le(字段数)` + `u64le(负载长度)` + 字段 |
| 枚举（`packed`） | `varint(变体号)` + 该变体的字段；unit 变体只有 tag |

每个派生结构体和枚举都必须显式选择 `packed` 或 `compat`；枚举只能使用 `packed`，`compat` 仅支持结构体。`#[ordpack(transparent)]` 已移除，newtype 也必须选择一种模式。

当前 `FORMAT_VERSION` 为 3。v2 把 `compat` 的负载长度从 varint 改为固定 8 字节小端 `u64`；v3 移除了默认字段数模式和 `transparent`，并把枚举限定为 `packed`。旧数据与旧指纹都不兼容，需要迁移或保留旧读取器。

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
#[ordpack(packed)]
struct Timestamped {
    #[ordpack(with = "chrono_codec")] // 自定义字段编解码
    timestamp: MyTime,
}

#[derive(Encode, Decode)]
#[ordpack(packed)]
enum Event {
    Tick,
    #[ordpack(tag = 7)]              // 钉死变体号
    Key(u32),
    Resize { w: u16, h: u16 },
}

#[derive(Encode, Decode)]
#[ordpack(packed)]                   // 无头部：布局固定，最省最快
struct Header { magic: u32, version: u16 }

#[derive(Encode, Decode)]
#[ordpack(compat)]                   // 写字段数与 8 字节负载长度：新数据可被旧类型解码
struct Record {
    id: u64,
    #[ordpack(default)]
    score: u32,
}

#[derive(Encode, Decode)]
#[ordpack(packed)]
struct Registry {
    #[ordpack(sort)]                 // 按编码后的键排序，输出与哈希顺序无关
    entries: HashMap<String, u64>,
}
```

完整清单：容器级 `crate`、`packed`、`compat`、`bound`、`rename`（当前仅解析，不生效）；字段级 `skip`、`default`、`default = "path"`、`with`、`rename`、`sort`；变体级 `tag`、`rename`。`compat` 不能包含 `with` 字段。

## 性能

`cargo run --release --example bench`（x86_64，release + thin LTO，多轮本机运行的代表值）：

| 负载 | 大小 | encode | decode |
|---|---|---|---|
| `Point` | 2 B | **1.1 ns** | **4.1 ns** |
| `User` | 20 B | 3.0 ns | 37.3 ns |
| `User`（`compat`） | 30 B | 3.5 ns | 33.9 ns |
| `Vec<Point>` × 1000 | 3873 B | 1627 MB/s | 1082 MB/s |
| `Vec<u32>` × 1000 | 1874 B | 2863 MB/s | 1007 MB/s |
| `Vec<u8>` × 1 KiB | 1026 B | 55646 MB/s | 1573 MB/s |
| `Bytes<Vec<u8>>` × 1 KiB | 1026 B | 95424 MB/s | **28546 MB/s** |
| `Bytes<Vec<u8>>` × 64 KiB | 65539 B | 71876 MB/s | **23608 MB/s** |
| `Point`（bincode 2 对照） | 2 B | 3.4 ns | 6.7 ns |
| `Point`（无检查手写） | 2 B | 1.6 ns | 1.6 ns |

`Point` 与 `User` 使用 `packed`，`User (compat)` 使用 `compat`。

- 编码 **0.31×** bincode 2，解码 **0.61×**（快约 39%）。
- 与无检查手写相比：编码 **0.65×**（更快），解码 2.54×（差在 `Result` 传播与边界检查）。
- `Point` 现在是 `packed` 布局，2 字节，与 bincode 2 同字节数；`compat` 结构体额外带 10 字节头部（2 字节字段数 + 8 字节长度）。
- 二进制 blob 用 `Bytes<T>`：解码比 `Vec<u8>` 快约 18 倍（1 KiB）。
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
- `DecodeOwned` 对所有权类型自动成立；`&str` / `&[u8]` 不能满足 `for<'de> Decode<'de>`，编译期即被拒绝。
- I/O 失败映射为 `ErrorKind::Io(io::ErrorKind)`。

## 当前限制

- `compat` 目前只支持结构体（枚举会编译报错）。
- `compat` 每个结构体在 `u16le(字段数)` 之后固定多 8 字节 `u64le` 负载长度；`packed` 没有头部，但布局固定、不能演进。
- newtype（单字段元组结构体）不再自动透明，必须显式使用 `packed` 或 `compat`；`#[ordpack(transparent)]` 是编译错误。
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
| `point_enc_vs_hand` | 0.65× | ≤ 1.50 |
| `point_dec_vs_hand` | 2.54× | ≤ 4.00 |
| `point_enc_vs_bincode` | 0.31× | ≤ 1.50 |
| `point_dec_vs_bincode` | 0.61× | ≤ 1.20 |
| `bytes_1k_dec_speedup` | 18.36× | ≥ 5.0 |
| `bytes_64k_dec_speedup` | 7.15× | ≥ 1.5 |

调整预算时改 `ci/budgets.txt`，并在 PR 中说明原因。

## 示例

| 示例 | 内容 |
|---|---|
| `cargo run --example demo_basic` | 结构体、枚举、容器、`to_slice`、零拷贝、`Bytes`、错误信息 |
| `cargo run --example demo_file` | 单条记录存文件：magic + 格式版本 + schema 指纹 |
| `cargo run --example demo_streaming` | 多条记录流式追加与逐条解码、截断检测 |
| `cargo run --example demo_versioning` | 尾部追加字段、`compat` 跳过未知尾部、变体 tag |

完整说明见[用户手册](docs/manual.md)。

## 测试

```bash
cargo test                                                 # 90 个测试
cargo test --features unchecked                            # +1
cargo build --no-default-features --features derive        # core-only
cargo build --no-default-features --features alloc,derive  # no_std + alloc
```

## License

MIT OR Apache-2.0
