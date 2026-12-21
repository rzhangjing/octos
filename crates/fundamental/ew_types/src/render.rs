//! 输出渲染：JSON（默认）与紧凑文本（备用）。
//!
//! 两种格式服务于不同场景：
//! - JSON 是权威形态，字段齐全、键名稳定，供模型或程序解析；
//! - 紧凑文本按"一行一个成员"排版，用 ` | ` 分隔而不是空格对齐，
//!   因为中文是宽字符，空格对齐在等宽字体下也会错位。
//!
//! # 不变量
//! - 渲染是纯函数：不读文件、不写 stdout，只把 [`Card`] 转成字符串。
//! - 序列化失败不 panic：返回 `{"error": "..."}` 形式的 JSON，让调用方总能拿到可解析文本。

use crate::model::Card;

/// 渲染单张完整卡片为 JSON。
///
/// # 参数
/// - `card`：要渲染的类型卡。
///
/// # 返回
/// 带两空格缩进的 JSON 文本。字段顺序由 [`Card`] 的声明顺序决定。
///
/// # 失败处理
/// `Card` 全部字段都可序列化，正常情况下不会失败；万一失败也返回合法 JSON
/// （`{"error": "..."}`），而不是空串——调用方与模型都假定拿到的是 JSON。
pub fn card_json(card: &Card) -> String {
    serde_json::to_string_pretty(card).unwrap_or_else(|e| format!("{{\"error\":\"{}\"}}", e))
}

/// 渲染类型索引为 JSON。
///
/// # 参数
/// - `cards`：要渲染的类型卡列表。
///
/// # 返回
/// 形如 `{ "count": N, "types": [IndexEntry, ...] }` 的 JSON 文本。
/// 每项只含定位信息与成员计数，不含字段细节，因此体积远小于逐张渲染完整卡片。
///
/// # 失败处理
/// 与 [`card_json`] 一致：失败时降级为 `{"error": "..."}`。
pub fn cards_json(cards: &[Card]) -> String {
    // 先转成索引条目再序列化：直接序列化 `Vec<Card>` 会把字段细节全带出去。
    let entries: Vec<_> = cards.iter().map(|c| c.index_entry()).collect();
    let value = serde_json::json!({ "count": entries.len(), "types": entries });
    serde_json::to_string_pretty(&value).unwrap_or_else(|e| format!("{{\"error\":\"{}\"}}", e))
}

/// 紧凑文本：给上下文紧张时用，每字段一行，用 ` | ` 分隔，不靠空格对齐（中文是宽字符）。
///
/// # 参数
/// - `card`：要渲染的类型卡。
///
/// # 返回
/// 多行文本，固定顺序为：标题行 → 摘要 → `inv:` → `ctor:` → `derives:`
/// → `fields:` → `variants:` → `transitions:`；空段整体省略。
///
/// # 格式约定
/// - 标题行：`名字 · 类别 · 模块 · 出处`；
/// - 字段行：`名字 | 类型 | 含义 | 单位:… | 范围:… | 默认值:…`，
///   精度与"可为空"按需追加；
/// - 缺失值统一显示 `—`（与注释里的"已声明但无值"保持同一符号）。
pub fn card_compact(card: &Card) -> String {
    let mut out = String::new();
    // 标题行：四个定位字段一次给全，方便模型决定是否继续读。
    out.push_str(&format!(
        "{} · {} · {} · {}\n",
        card.name, card.kind, card.path, card.src
    ));
    if !card.doc.is_empty() {
        out.push_str(&format!("  {}\n", card.doc));
    }
    if !card.invariants.is_empty() {
        out.push_str(&format!("  inv: {}\n", card.invariants.join(" | ")));
    }
    if let Some(c) = &card.ctor {
        // 构造入口压成一行：`ctor: try_new(id, items, total) -> Result<Order, OrderError>`。
        out.push_str(&format!("  ctor: {}{}\n", c.name, c.sig));
    }
    if !card.derives.is_empty() {
        out.push_str(&format!("  derives: {}\n", card.derives.join(", ")));
    }
    if !card.fields.is_empty() {
        out.push_str("  fields:\n");
        for f in &card.fields {
            // 每个字段严格一行：含义为空时用 `-` 占位，避免出现连续两个分隔符。
            out.push_str(&format!(
                "    {} | {} | {} | 单位:{} | 范围:{} | 默认值:{}{}{}\n",
                f.name,
                f.ty,
                if f.meaning.is_empty() {
                    "-"
                } else {
                    &f.meaning
                },
                opt(&f.unit),
                opt(&f.range),
                opt(&f.default),
                f.precision
                    .as_ref()
                    .map(|p| format!(" | 精度:{}", p))
                    .unwrap_or_default(),
                if f.nullable { " | 可为空" } else { "" },
            ));
        }
    }
    if !card.variants.is_empty() {
        out.push_str("  variants:\n");
        for v in &card.variants {
            // 载荷只有存在时才写花括号，无载荷变体保持最简形式。
            let payload = if v.payload.is_empty() {
                String::new()
            } else {
                let names: Vec<String> = v
                    .payload
                    .iter()
                    .map(|p| format!("{}: {}", p.name, p.ty))
                    .collect();
                format!(" {{{}}}", names.join(", "))
            };
            out.push_str(&format!(
                "    {}{} | {}\n",
                v.name,
                payload,
                if v.doc.is_empty() { "-" } else { &v.doc }
            ));
        }
    }
    if !card.transitions.is_empty() {
        out.push_str("  transitions:\n");
        for t in &card.transitions {
            // 边的展示与源码写法一致：`From -> To | 触发条件`。
            out.push_str(&format!("    {} -> {} | {}\n", t.from, t.to, t.via));
        }
    }
    out
}

/// 把可空字符串渲染成紧凑文本里的显示值。
///
/// # 参数
/// - `v`：注释里解析出的可空值。
///
/// # 返回
/// `Some(s)` 时返回 `s` 的借用；`None` 时返回 `—`，表示"未声明 / 已声明但无值"。
/// 这里刻意复用注释规范里的破折号，让两种输出读起来是同一套符号。
fn opt(v: &Option<String>) -> &str {
    v.as_deref().unwrap_or("—")
}
