//! 单条记录持久化示例：文件头（magic + 格式版本 + schema 指纹）。
//!
//! 运行：`cargo run --example demo_file`
//!
//! 为什么要自己加文件头：`ew_ordpack` 的线格式不含字段元数据，因此「字节能否
//! 被当前类型解析」完全取决于 schema。没有头部时，schema 变更只能表现为
//! 莫名其妙的解码错误；加上 magic / 格式版本 / 指纹后，加载阶段就能给出明确
//! 诊断（见 [`load`]）。
//!
//! # 头部布局
//!
//! ```text
//! 偏移  长度  内容
//! 0     4     magic "EWOP"
//! 4     1     FORMAT_VERSION（u8）
//! 5     8     Config::FINGERPRINT（u64，小端）
//! 13    ..    ew_ordpack 载荷
//! ```
//!
//! 三段的职责各不相同：magic 确认「这是本格式的文件」，版本号确认「线格式没
//! 有代际变化」，指纹确认「字段布局与当前类型一致」。三者都在解码**之前**
//! 校验，因此不兼容的数据不会进入解码器，也就不会产生难以理解的解码错误。
//!
//! # 指纹的边界
//!
//! 指纹只覆盖「线上相关的形状」（类型路径、字段数、字段类型的浅层 KIND），
//! **不覆盖字段名**。因此：
//!
//! * 重命名字段不会让旧文件失效（这是有意的）；
//! * 改变字段类型、顺序或数量会让指纹变化（这也是有意的）；
//! * 指纹不是加密校验，不能替代哈希 / 签名——它只防「误用不兼容的 schema」，
//!   不防恶意篡改（篡改者可以同时改指纹）。

use std::fs;

use ew_ordpack::{Decode, Encode};

/// 4 字节 magic + 1 字节格式版本 + 8 字节类型指纹。
const MAGIC: &[u8; 4] = b"EWOP";
/// 头部总长度：4 + 1 + 8。
const HEADER_LEN: usize = 13;

/// 被持久化的配置类型。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(packed)]
struct Config {
    /// 配置 ID。
    id: u64,
    /// 配置名称。
    name: String,
    /// 重试次数。
    retries: u32,
}

/// 把 `value` 连同文件头写入 `path`。
///
/// 头部布局：`MAGIC` + `FORMAT_VERSION`（1 字节）+ `FINGERPRINT`（8 字节小端），
/// 之后才是 `ew_ordpack` 的载荷。指纹是小端写入，保证跨平台一致。
///
/// # 参数
///
/// * `path` —— 目标文件路径；
/// * `value` —— 要保存的值。
///
/// # 返回
///
/// 编码或 I/O 失败时返回错误。
fn save(path: &str, value: &Config) -> Result<(), Box<dyn std::error::Error>> {
    let payload = ew_ordpack::to_vec(value)?;
    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    out.extend_from_slice(MAGIC);
    out.push(ew_ordpack::FORMAT_VERSION);
    out.extend_from_slice(&Config::FINGERPRINT.to_le_bytes());
    out.extend_from_slice(&payload);
    fs::write(path, out)?;
    Ok(())
}

/// 从 `path` 读取并校验文件头，然后解码载荷。
///
/// 校验顺序刻意从「粗」到「细」：
/// 1. 长度与 magic —— 确认这确实是本格式的文件；
/// 2. 格式版本 —— 确认线格式没有代际变化；
/// 3. schema 指纹 —— 确认字段布局与当前类型一致。
///
/// 三者都在解码之前完成，因此不会出现「读到一半才发现不兼容」的情况。
///
/// # 参数
///
/// * `path` —— 源文件路径。
///
/// # 返回
///
/// 解码出的 [`Config`]，或头部校验 / 解码错误。
fn load(path: &str) -> Result<Config, Box<dyn std::error::Error>> {
    let bytes = fs::read(path)?;
    if bytes.len() < HEADER_LEN || &bytes[..4] != MAGIC {
        return Err("bad magic or truncated header".into());
    }
    if bytes[4] != ew_ordpack::FORMAT_VERSION {
        return Err("format version mismatch".into());
    }
    let fingerprint = u64::from_le_bytes(bytes[5..HEADER_LEN].try_into()?);
    if fingerprint != Config::FINGERPRINT {
        return Err("schema fingerprint mismatch".into());
    }
    Ok(ew_ordpack::from_slice(&bytes[HEADER_LEN..])?)
}

/// 示例入口：保存 → 加载 → 篡改头部 → 观察错误。
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 写到系统临时目录，避免污染工作区。
    let path = std::env::temp_dir().join("ew_ordpack_demo_file.bin");
    let path = path.to_str().expect("temporary path must be UTF-8");

    let config = Config {
        id: 7,
        name: "demo".into(),
        retries: 3,
    };

    save(path, &config)?;
    println!(
        "saved: {} bytes (header {HEADER_LEN} + payload {})",
        fs::metadata(path)?.len(),
        fs::metadata(path)?.len() as usize - HEADER_LEN
    );

    let loaded = load(path)?;
    println!("loaded: {loaded:?}");
    assert_eq!(loaded, config);

    // 篡改指纹：加载时能在解码前发现 schema 不匹配。
    let mut bytes = fs::read(path)?;
    bytes[5] ^= 0xFF;
    fs::write(path, &bytes)?;
    println!("tampered header -> {:?}", load(path).err());

    fs::remove_file(path).ok();
    Ok(())
}
