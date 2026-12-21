//! 命令行与 MCP 共用的业务逻辑。
//!
//! 这里的每个函数都是"纯函数式"的：输入已提取好的类型卡切片与参数，返回字符串，
//! 不读文件、不写 stdout，因此 CLI（`src/main.rs`）与 MCP（`src/mcp.rs`）可以
//! 复用同一份实现，保证两条入口在同样的源码上给出同样的答案。
//!
//! # 不变量
//! - 任何查询都不猜测：`get` 找不到就报错并提示用 `ls`，重名就要求写全名。
//! - 所有错误都以 `String` 返回给调用方，由调用方决定退出码或 JSON-RPC 错误码。

use std::path::Path;

use crate::check::{check, report_json, report_text};
use crate::extract::{extract_all, ExtractResult};
use crate::model::Card;
use crate::render::{card_compact, card_json, cards_json};

/// 输出格式。
///
/// - [`Format::Json`]：默认格式，字段完整，适合模型或程序解析。
/// - [`Format::Compact`]：省 token 的纯文本，一行一个成员，适合上下文紧张时阅读。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// 结构化 JSON 输出。
    Json,
    /// 紧凑文本输出。
    Compact,
}

impl Format {
    /// 解析 `--format` 的取值。
    ///
    /// # 参数
    /// - `s`：命令行或 MCP 参数里给的格式名，只接受 `json` / `compact`。
    ///
    /// # 返回
    /// 命中时返回对应格式；无法识别时返回 `None`，交由调用方保留默认值，
    /// 而不是直接报错——格式写错时"回退到 JSON"比整个命令失败更有用。
    pub fn parse(s: &str) -> Option<Format> {
        match s {
            "json" => Some(Format::Json),
            "compact" => Some(Format::Compact),
            _ => None,
        }
    }
}

/// 扫描目录并提取全部类型卡。
///
/// # 参数
/// - `root`：项目根目录。提取器会优先扫其下的 `src/`，没有则扫根本身。
///
/// # 返回
/// [`ExtractResult`]：卡片按 `path` + `name` 排序；读取或语法错误进 `errors`，
/// 部分文件解析失败不会中断整体提取。
pub fn load(root: &Path) -> ExtractResult {
    extract_all(root)
}

/// 列类型索引。
///
/// # 参数
/// - `cards`：全量类型卡。
/// - `module`：可选的模块前缀过滤，如 `domain::order`；同时匹配该模块及其子模块。
/// - `fmt`：输出格式。
/// - `parse_errors`：提取阶段的失败信息；仅 JSON 格式会把它们挂到 `parseErrors` 键，
///   这样"没扫到类型"与"扫不动文件"在输出里可以区分开。
///
/// # 返回
/// 渲染好的文本，末尾带类型总数（紧凑格式）或 `count` 字段（JSON 格式）。
pub fn ls(cards: &[Card], module: Option<&str>, fmt: Format, parse_errors: &[String]) -> String {
    // 模块过滤：`domain` 应同时命中 `domain::order`，所以用前缀 + `::` 判断边界，
    // 避免 `dom` 误命中 `domain` 这类字符串前缀巧合。
    let filtered: Vec<Card> = cards
        .iter()
        .filter(|c| match module {
            Some(m) => c.path == m || c.path.starts_with(&format!("{}::", m)),
            None => true,
        })
        .cloned()
        .collect();

    match fmt {
        Format::Json => {
            if parse_errors.is_empty() {
                // 常见路径：没有解析失败，直接序列化索引，省一次 parse + 重排。
                cards_json(&filtered)
            } else {
                // 有解析失败时需要往 JSON 里补字段，只能先转成 `Value` 再挂键。
                // 理论上不会失败；万一失败则回退为空对象，不 panic。
                let mut v: serde_json::Value =
                    serde_json::from_str(&cards_json(&filtered)).unwrap_or_default();
                v["parseErrors"] = serde_json::json!(parse_errors);
                serde_json::to_string_pretty(&v).unwrap_or_default()
            }
        }
        Format::Compact => {
            let mut out = String::new();
            for c in &filtered {
                // 紧凑行固定五列：名字 | 类别 | 模块 | 摘要 | 出处。
                out.push_str(&format!(
                    "{} | {} | {} | {} | {}\n",
                    c.name, c.kind, c.path, c.doc, c.src
                ));
            }
            out.push_str(&format!("共 {} 个类型\n", filtered.len()));
            out
        }
    }
}

/// 取单个类型卡。名字不唯一时返回候选清单，不猜。
///
/// # 参数
/// - `cards`：全量类型卡。
/// - `name`：类型名。支持三种写法：精确名 `Order`、全名 `domain::order::Order`、
///   以及任意大小写的上述两种。
/// - `fmt`：输出格式。
///
/// # 返回
/// - `Ok(text)`：唯一命中时的卡片文本。
/// - `Err(msg)`：未找到（提示用 `ls`），或命中多个（列出候选全名）。
///
/// # 匹配顺序（不变量）
/// 1. 精确同名，直接采用；
/// 2. 否则按全名 / 大小写不敏感名匹配；
/// 3. 再否则按"名字包含关键字"兜底；
///
/// 三步都只做筛选、不做打分，因此结果多于一个时宁可报错也不选"最像"的那个。
pub fn get(cards: &[Card], name: &str, fmt: Format) -> Result<String, String> {
    let exact: Vec<&Card> = cards.iter().filter(|c| c.name == name).collect();
    let chosen: Vec<&Card> = if exact.is_empty() {
        // 支持 `domain::order::Order` 或大小写不敏感匹配
        let lower = name.to_lowercase();
        let by_path: Vec<&Card> = cards
            .iter()
            .filter(|c| {
                let full = format!("{}::{}", c.path, c.name).to_lowercase();
                full == lower || c.name.to_lowercase() == lower
            })
            .collect();
        if by_path.is_empty() {
            // 最后兜底：名字里包含关键字的都算候选，交给下面的重名分支去报错。
            let contains: Vec<&Card> = cards
                .iter()
                .filter(|c| c.name.to_lowercase().contains(&lower))
                .collect();
            contains
        } else {
            by_path
        }
    } else {
        exact
    };

    match chosen.len() {
        0 => Err(format!("未找到类型 `{}`，用 `ew-types ls` 查看全部", name)),
        1 => Ok(match fmt {
            // 唯一命中：按请求的格式渲染整张卡。
            Format::Json => card_json(chosen[0]),
            Format::Compact => card_compact(chosen[0]),
        }),
        _ => {
            // 重名：列全名让调用方重试，绝不替用户猜。
            let list: Vec<String> = chosen
                .iter()
                .map(|c| format!("  {}::{}", c.path, c.name))
                .collect();
            Err(format!(
                "`{}` 匹配到多个类型，请用全名：\n{}",
                name,
                list.join("\n")
            ))
        }
    }
}

/// 按名字、模块、摘要模糊搜索。
///
/// # 参数
/// - `cards`：全量类型卡。
/// - `keyword`：关键字，大小写不敏感；同时匹配 `name` / `path` / `doc` 三处。
///
/// # 返回
/// JSON 文本：`query` 回显关键字、`count` 命中数、`matches` 命中列表。
/// 搜索只返回索引级信息（不含字段细节），找到候选后再用 `get` 取详情。
pub fn search(cards: &[Card], keyword: &str) -> String {
    let kw = keyword.to_lowercase();
    let hits: Vec<serde_json::Value> = cards
        .iter()
        .filter(|c| {
            // 三处任一包含即命中；中文摘要也参与匹配，方便按业务词找类型。
            c.name.to_lowercase().contains(&kw)
                || c.path.to_lowercase().contains(&kw)
                || c.doc.to_lowercase().contains(&kw)
        })
        .map(|c| {
            serde_json::json!({
                "name": c.name,
                "kind": c.kind,
                "path": c.path,
                "doc": c.doc,
                "src": c.src,
            })
        })
        .collect();
    let value = serde_json::json!({ "query": keyword, "count": hits.len(), "matches": hits });
    serde_json::to_string_pretty(&value).unwrap_or_default()
}

/// 反查：谁在字段或构造器里用到了这个类型。
///
/// # 参数
/// - `cards`：全量类型卡。
/// - `ty`：被查的类型名，按"完整标识符"比较，不做子串匹配（`Money` 不会命中 `MoneyBag`）。
///
/// # 返回
/// JSON 文本：`type` 回显、`count` 命中数、`referencedBy` 命中列表。
/// 每条命中的 `from` 为引用方类型名（变体载荷会写成 `Enum::Variant`），
/// `field` 为字段名（构造器则写成 `fn try_new`），`src` 指向引用方定义位置。
///
/// # 说明
/// 类型自身的定义会被跳过，避免"自己引用自己"占满结果。
pub fn refs(cards: &[Card], ty: &str) -> String {
    let mut hits: Vec<serde_json::Value> = Vec::new();
    for c in cards {
        if c.name == ty {
            continue;
        }
        for f in &c.fields {
            if contains_type(&f.ty, ty) {
                hits.push(serde_json::json!({
                    "from": c.name, "path": c.path, "field": f.name, "type": f.ty, "src": c.src
                }));
            }
        }
        for v in &c.variants {
            for f in &v.payload {
                if contains_type(&f.ty, ty) {
                    hits.push(serde_json::json!({
                        "from": format!("{}::{}", c.name, v.name),
                        "path": c.path,
                        "field": f.name,
                        "type": f.ty,
                        "src": c.src
                    }));
                }
            }
        }
        if let Some(ctor) = &c.ctor {
            // 构造器签名里出现该类型也算引用：改类型时构造入口往往要一起改。
            if contains_type(&ctor.sig, ty) {
                hits.push(serde_json::json!({
                    "from": c.name, "path": c.path, "field": format!("fn {}", ctor.name),
                    "type": ctor.sig, "src": c.src
                }));
            }
        }
    }
    let value = serde_json::json!({
        "type": ty,
        "count": hits.len(),
        "referencedBy": hits,
    });
    serde_json::to_string_pretty(&value).unwrap_or_default()
}

/// 判断类型文本里是否以独立标识符的形式出现 `needle`。
///
/// 用"字母数字下划线"切词后逐个比较，因此：
/// - `Vec<Money>` 能命中 `Money`；
/// - `MoneyBag` 不会命中 `Money`（是另一个词）；
/// - `&'a Money` 能命中，生命周期被当成分隔符忽略。
///
/// # 参数
/// - `haystack`：类型源码文本。
/// - `needle`：目标类型名。
fn contains_type(haystack: &str, needle: &str) -> bool {
    let mut cur = String::new();
    for ch in haystack.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            cur.push(ch);
        } else {
            // 遇到分隔符：结算当前词。
            if cur == needle {
                return true;
            }
            cur.clear();
        }
    }
    // 收尾：最后一个词后面没有分隔符。
    cur == needle
}

/// 注释合规检查。返回（输出文本，错误数）。
///
/// # 参数
/// - `cards`：全量类型卡。
/// - `parse_errors`：提取阶段的失败信息；它们会让退出码变为非零，
///   因为"扫不动源码"时不敢宣称合规。
/// - `json`：`true` 输出 JSON 报告，`false` 输出人读文本。
///
/// # 返回
/// `(text, errors)`：`errors` 为规则错误数 + 解析失败数，`main.rs` 据此决定退出码
/// （MCP 则始终用 JSON 文本返回，由模型自行判断）。
pub fn check_cmd(cards: &[Card], parse_errors: &[String], json: bool) -> (String, usize) {
    let report = check(cards);
    let errors = report.errors() + parse_errors.len();
    let text = if json {
        report_json(&report, parse_errors)
    } else {
        report_text(&report, parse_errors)
    };
    (text, errors)
}
