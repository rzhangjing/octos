//! 注释解析：把 `///` 文本按规范句式拆成结构化字段。
//!
//! 规范要求字段注释固定五段，段间用 `@@` 分隔：
//! `{含义}@@单位：{单位}@@范围：{范围}@@默认值：{默认值}@@{精度}@@{可空说明}。`
//!
//! 迁移期也接受旧的 `。` 分段写法。
//!
//! 解析不出来就是"未声明"，用 `Option::None` 表达，绝不猜。
//!
//! # 解析策略
//! - 类型级：按 `# 段标题` 切分（`不变量` / `流转` / `示例` / `错误`），
//!   摘要取第一个非空行；未知标题整体忽略，不污染正文。
//! - 字段级：按 `@@`（新写法）或 `。`（旧写法）切段，再按前缀关键字识别
//!   单位 / 范围 / 默认值 / 精度 / 可空，其余内容按位置归入"含义"或 `note`。
//!
//! # 不变量
//! - 函数只做字符串处理，不访问文件、不修改输入。
//! - 宁可返回 `None` 也不做语义推断：写"大约 1 到 2"不会被猜成范围 `[1, 2]`。

use crate::model::Transition;

/// 类型级注释的解析结果。
///
/// 一个 `Doc` 对应"某个类型上方的全部 `///` 行"。提取阶段只把其中的
/// `summary` / `invariants` / `transitions` / `errors` 写进类型卡，
/// `body` 与 `example` 留给人类阅读或后续扩展。
///
/// # 不变量
/// - `summary` 是第一条非空、非段标题的正文行；其余正文进 `body`。
/// - `transitions` 一定与 `transition_lines` 对应（可能为空：格式不合法时整行丢弃）。
#[derive(Debug, Default, Clone)]
pub struct Doc {
    /// 首行摘要。
    pub summary: String,
    /// 摘要之后、第一个 `#` 段之前的正文行。
    pub body: Vec<String>,
    /// `# 不变量` 段。
    pub invariants: Vec<String>,
    /// `# 流转` 段的原始行。
    pub transition_lines: Vec<String>,
    /// 状态流转解析结果。
    pub transitions: Vec<Transition>,
    /// `# 示例` 段的代码。
    pub example: Option<String>,
    /// `# 错误` 段。
    pub errors: Vec<String>,
}

/// 当前正在解析的 `# 段`。
///
/// 解析器是单遍状态机：遇到 `# 标题` 就切换状态，后续行按状态归属。
/// 之所以用枚举而不是字符串比较，是为了让"未知标题"能显式落到 [`Section::None`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    /// 不在任何已知段内：此时的行按"摘要 / 正文"规则处理。
    None,
    /// `# 不变量`：逐条收集项目符号。
    Invariants,
    /// `# 流转`：先原样收集，最后统一解析。
    Transitions,
    /// `# 示例`：收集代码块内容，跳过 ``` 围栏行。
    Example,
    /// `# 错误`：收集构造/方法可能返回的错误条目。
    Errors,
}

/// 解析一段 `///` 文本。
///
/// # 参数
/// - `lines`：已经去掉 `///` 前缀、逐行 trim 过的注释行（由 `extract::doc_lines` 提供）。
///
/// # 返回
/// [`Doc`]。任何一行都无法归类时只是被忽略，不会报错——注释解析永远不能让提取失败。
///
/// # 行为细节
/// - 段标题必须是 `# ` 开头（井号 + 空格），`#不变量` 不算标题。
/// - `Panics` / `Safety` 等标准段会被识别为标题但不收集内容，
///   这样它们的正文不会误入摘要。
/// - 摘要只取第一行；空行出现后摘要封口，后续正文进 `body`。
pub fn parse_doc(lines: &[String]) -> Doc {
    let mut doc = Doc::default();
    let mut section = Section::None;
    // 摘要是否已经封口：一旦封口，后续自由行都进 body。
    let mut summary_done = false;
    let mut example_buf: Vec<String> = Vec::new();

    for raw in lines {
        let line = raw.trim_end().to_string();
        let trimmed = line.trim();

        // 段标题：以 "# " 开头且不是代码块
        if let Some(title) = trimmed.strip_prefix("# ") {
            match title.trim() {
                "不变量" => {
                    section = Section::Invariants;
                    continue;
                }
                "流转" => {
                    section = Section::Transitions;
                    continue;
                }
                "示例" => {
                    section = Section::Example;
                    continue;
                }
                // `# 错误` 与英文 `# Errors` 都接受，方便混用中英注释的项目。
                t if t.starts_with("错误") || t.starts_with("Errors") => {
                    section = Section::Errors;
                    continue;
                }
                _ => {
                    // 其他标准段（Panics / Safety）原样忽略，不进正文
                    section = Section::None;
                    continue;
                }
            }
        }

        match section {
            Section::Invariants => {
                // 只收项目符号条目：散文式段落不算不变量。
                if let Some(item) = strip_bullet(trimmed) {
                    if !item.is_empty() {
                        doc.invariants.push(item.to_string());
                    }
                }
            }
            Section::Transitions => {
                // 原样留存，等整段读完再解析：链式写法需要看到完整一行才能切边。
                doc.transition_lines.push(trimmed.to_string());
            }
            Section::Example => {
                // 代码围栏标记本身不进示例文本。
                if trimmed.starts_with("```") {
                    continue;
                }
                example_buf.push(line.clone());
            }
            Section::Errors => {
                // 允许 `- 条目` 与纯文本两种写法：错误列表常直接抄 rustdoc 的散文。
                if let Some(item) = strip_bullet(trimmed) {
                    if !item.is_empty() {
                        doc.errors.push(item.to_string());
                    }
                } else if !trimmed.is_empty() {
                    doc.errors.push(trimmed.to_string());
                }
            }
            Section::None => {
                if trimmed.is_empty() {
                    // 空行：若已有摘要则视为"摘要段结束"。
                    if !summary_done && !doc.summary.is_empty() {
                        summary_done = true;
                    }
                    continue;
                }
                if !summary_done && doc.summary.is_empty() {
                    // 第一行非空正文就是摘要。
                    doc.summary = trimmed.to_string();
                } else {
                    summary_done = true;
                    doc.body.push(trimmed.to_string());
                }
            }
        }
    }

    // 示例正文统一去首尾空白；空示例不输出 `Some("")`，保持 `Option` 语义干净。
    let example = example_buf.join("\n").trim().to_string();
    if !example.is_empty() {
        doc.example = Some(example);
    }
    doc.transitions = parse_transitions(&doc.transition_lines);
    doc
}

/// 去掉行首的项目符号，返回条目正文。
///
/// 支持三种写法：`- xxx`、`* xxx`、`1. xxx`（有序列表）。
///
/// # 参数
/// - `s`：已 trim 的一行。
///
/// # 返回
/// 命中时返回去掉符号并 trim 的正文；不是列表项时返回 `None`。
fn strip_bullet(s: &str) -> Option<&str> {
    if let Some(rest) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")) {
        return Some(rest.trim());
    }
    // 有序列表 "1. xxx"
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && s[i..].starts_with(". ") {
        return Some(s[i + 2..].trim());
    }
    None
}

/// 支持两种写法：
/// - `- Pending -> Paid：支付成功`（推荐，分支随意写）
/// - `Pending ──支付成功──▶ Paid ──发货──▶ Shipped`（仅直链）
///
/// # 参数
/// - `lines`：`# 流转` 段的原始行，可以含列表符号与代码围栏。
///
/// # 返回
/// 解析出的边列表。无法识别的行静默跳过；同一行可以产出多条边（链式写法）。
///
/// # 判定顺序
/// 先看是否含 `->`（分支写法，一行一条边），再看是否含 `▶`（链式写法，一行多条边）。
/// 两者都没有的行既不是边也不报错——比如段里的说明文字。
pub fn parse_transitions(lines: &[String]) -> Vec<Transition> {
    let mut out = Vec::new();
    for line in lines {
        let l = line.trim();
        // 空行与代码围栏行（```text）不是边。
        if l.is_empty() || l.starts_with("```") {
            continue;
        }
        if l.contains("->") {
            if let Some(t) = parse_arrow_line(l) {
                out.push(t);
            }
            continue;
        }
        if l.contains('▶') {
            out.extend(parse_chain_line(l));
        }
    }
    out
}

/// 解析 `From -> To：触发条件` 形式的单条边。
///
/// # 参数
/// - `line`：可能带列表符号的一行。
///
/// # 返回
/// 解析成功返回 `Transition`；`from` 或 `to` 为空时返回 `None`。
/// 冒号缺失时 `via` 为空串（表示"未写触发条件"）。
fn parse_arrow_line(line: &str) -> Option<Transition> {
    let l = strip_bullet(line).unwrap_or(line).trim();
    let (left, right) = l.split_once("->")?;
    let from = left.trim().to_string();
    let right = right.trim();
    // 触发条件用全角或半角冒号分隔
    let (to, via) = match right.split_once('：').or_else(|| right.split_once(':')) {
        Some((t, v)) => (t.trim().to_string(), v.trim().to_string()),
        None => (right.to_string(), String::new()),
    };
    if from.is_empty() || to.is_empty() {
        return None;
    }
    Some(Transition { from, to, via })
}

/// 解析 `A ──触发──▶ B ──触发──▶ C` 形式的链式边。
///
/// # 参数
/// - `line`：含 `▶` 的一行，可带列表符号。
///
/// # 返回
/// 相邻两个节点之间各产出一条边；节点或触发条件缺失的边被跳过。
///
/// # 切分方式
/// 先按 `▶` 切成若干段，每段形如 `A ──触发──`；`──` 之前是起点，
/// 之前的部分去掉框线字符后是触发条件。终点取下一段中第一个 `──` 之前的内容。
fn parse_chain_line(line: &str) -> Vec<Transition> {
    let mut out = Vec::new();
    let parts: Vec<&str> = line.split('▶').collect();
    for i in 0..parts.len().saturating_sub(1) {
        let left = parts[i];
        let right = parts[i + 1];
        let lsegs: Vec<&str> = left.split("──").collect();
        let from = lsegs.first().map(|s| s.trim()).unwrap_or("");
        // 触发条件两侧可能残留框线字符与空格，统一剥掉。
        let via = lsegs
            .get(1)
            .map(|s| s.trim_matches(|c| c == '─' || c == ' ').to_string())
            .unwrap_or_default();
        let to = right.split("──").next().unwrap_or("").trim();
        if !from.is_empty() && !to.is_empty() {
            out.push(Transition {
                from: from.to_string(),
                to: to.to_string(),
                via,
            });
        }
    }
    out
}

/// 字段注释解析结果。
///
/// 与 [`Doc`] 的区别：字段注释是"一句话 + 若干键值段"，没有 Markdown 章节，
/// 因此这里只保留五段式解析所需的槽位。
///
/// # 不变量
/// - `has_unit` / `has_range` / `has_default` 记录"作者是否显式写了这一段"，
///   与 `unit.is_none()` 不同：写 `单位：—` 时 `has_unit = true` 而 `unit = None`。
/// - `meaning` 只包含第一个关键字段之前的内容。
#[derive(Debug, Default, Clone)]
pub struct FieldParts {
    /// 关键段之前的"含义"文本，多句时用 `。` 连接。
    pub meaning: String,
    /// 单位；`None` 表示未声明或写成 `—`（用 `has_unit` 区分）。
    pub unit: Option<String>,
    /// 范围；`None` 表示未声明或写成 `—`。
    pub range: Option<String>,
    /// 精度；来源可以是"精度："段，也可以是包含"小数"的自由说明。
    pub precision: Option<String>,
    /// 默认值；`无` 会作为字面值保留，`—` 视为无值。
    pub default: Option<String>,
    /// 是否可空；由"可为空 / 为空表示"等措辞判定。
    pub nullable: bool,
    /// 五段之外的自由说明，如"保持下单顺序"。
    pub note: Option<String>,
    /// 三个必写段是否出现过（用于合规检查）。
    /// 本字段对应「单位」段：写成 `单位：—` 也算出现过，只是值解析为 `None`。
    pub has_unit: bool,
    /// 是否出现过「范围」段（用于合规检查）。
    pub has_range: bool,
    /// 是否出现过「默认值」段（用于合规检查）。
    pub has_default: bool,
}

/// 解析字段注释。
///
/// 分段规则：遇到第一个关键字段（单位 / 范围 / 默认值 / 精度）之前的内容都算"含义"，
/// 之后的非关键内容归到 note，避免把"非空""两位小数"混进含义。
///
/// # 参数
/// - `text`：字段注释的原始文本。多行注释在提取阶段已用 `@@` 拼成一行，
///   这里也兼容旧的 `。` 分段写法。
///
/// # 返回
/// [`FieldParts`]：无关键段时 `has_*` 全为 `false`，由调用方折算成 `missing` 列表。
///
/// # 边界处理
/// - `尾段` 末尾的句号与空白会被剥掉，避免 `默认值：Pending。` 解析出带句号的值。
/// - 关键字可带全角/半角冒号，也可完全不带冒号（`单位 分`）。
/// - `可为空` / `为空表示` 两种措辞都识别为可空。
pub fn parse_field_doc(text: &str) -> FieldParts {
    let mut parts = FieldParts::default();
    let mut meaning: Vec<String> = Vec::new();
    let mut note: Vec<String> = Vec::new();
    // 是否已进入"关键段之后"的区域；进入后普通文本不再算含义。
    let mut tail = false;

    let mut segments: Vec<&str> = if text.contains("@@") {
        text.split("@@").collect()
    } else {
        text.split('。').collect()
    };
    // 最后一段可能带句号或尾部空白，先统一清洗，避免值里混进标点。
    if let Some(pos) = segments.len().checked_sub(1) {
        let last = segments[pos];
        segments[pos] = last.trim_end_matches('。').trim();
    }

    for seg in segments {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        // 五个关键字依次尝试；`单位` 允许不带冒号，是因为旧注释常写成 `单位 分`。
        if let Some(v) = strip_key(seg, &["单位：", "单位:", "单位"]) {
            parts.has_unit = true;
            parts.unit = non_empty(v);
            tail = true;
            continue;
        }
        if let Some(v) = strip_key(seg, &["范围：", "范围:"]) {
            parts.has_range = true;
            parts.range = non_empty(v);
            tail = true;
            continue;
        }
        if let Some(v) = strip_key(seg, &["默认值：", "默认值:", "默认值"]) {
            parts.has_default = true;
            parts.default = non_empty(v);
            tail = true;
            continue;
        }
        if let Some(v) = strip_key(seg, &["精度：", "精度:"]) {
            parts.precision = non_empty(v);
            tail = true;
            continue;
        }
        if let Some(v) = strip_key(seg, &["可空：", "可空:"]) {
            parts.nullable = v.contains("可为空") || v.contains("为空表示");
            tail = true;
            continue;
        }

        if !tail {
            // 关键段之前的普通文本：并进含义。
            meaning.push(seg.to_string());
            continue;
        }

        // 关键段之后的普通文本：按措辞归类，而不是一律塞进 note。
        if seg.contains("可为空") || seg.contains("为空表示") {
            parts.nullable = true;
            note.push(seg.to_string());
        } else if seg == "非空" {
            // 已由 nullable=false 表达，不重复记
        } else if seg.contains("小数") {
            // "两位小数"这类描述单独提升为精度，避免它只躺在 note 里。
            if parts.precision.is_none() {
                parts.precision = Some(seg.to_string());
            }
        } else {
            note.push(seg.to_string());
        }
    }

    // 含义按句号拼回一句，保留作者原有断句。
    parts.meaning = meaning.join("。");
    if !note.is_empty() {
        parts.note = Some(note.join("。"));
    }
    parts
}

/// 按前缀关键字取剩余内容。
///
/// # 参数
/// - `seg`：一个已 trim 的注释分段。
/// - `keys`：候选前缀，按顺序尝试（长的、带冒号的放前面）。
///
/// # 返回
/// 命中时返回前缀之后的 trim 结果（可能为空串）；都不命中返回 `None`。
fn strip_key<'a>(seg: &'a str, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(rest) = seg.strip_prefix(k) {
            return Some(rest.trim());
        }
    }
    None
}

/// `—` 表示"已声明但无值"，与"未声明"（None）区分；`无` 作为字面值保留。
///
/// # 参数
/// - `v`：关键字之后的内容。
///
/// # 返回
/// 空串、`—`、`-` 返回 `None`（已声明但无值）；`无` 等其它文本原样返回。
/// 这样 `默认值：无` 会得到字面值 `"无"`，便于模型区分"没有默认值"与"未说明"。
fn non_empty(v: &str) -> Option<String> {
    let v = v.trim().trim_end_matches('。').trim();
    if v.is_empty() || v == "—" || v == "-" {
        None
    } else {
        Some(v.to_string())
    }
}
