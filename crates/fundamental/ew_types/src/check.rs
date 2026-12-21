//! 注释合规检查。把定义规范变成可执行的闸门。
//!
//! 检查对象是"已提取好的类型卡"，因此本模块不读源码、不解析语法，只做规则判断。
//! 规则编号与语义：
//!
//! | 规则 | 级别 | 含义 |
//! |------|------|------|
//! | `TY-01` | error | 类型缺少文档注释 |
//! | `TY-02` | error | 类型注释含 TODO / 待定 / 暂时 |
//! | `FD-01` | error | 字段缺少文档注释 |
//! | `FD-02` | error | 字段注释缺「单位」段 |
//! | `FD-03` | error | 字段注释缺「范围」段 |
//! | `FD-04` | error | 字段注释缺「默认值」段 |
//! | `EN-01` | error | 枚举变体缺少注释 |
//! | `EN-02` | warn  | 存在 `Other` / `Unknown` 兜底变体 |
//!
//! # 不变量
//! - 只报事实、不自动修复：`check` 从不修改卡片。
//! - 一个字段缺注释只报 `FD-01` 一条，不会连带报三个段缺失，
//!   否则"没写"与"写了但不全"在输出里分不清。
//! - 规则编号是稳定契约，CI 与文档都按编号引用，不要复用或改号。

use crate::model::Card;

/// 一条违规记录。
///
/// # 不变量
/// - `level` 只有 `error` / `warn` 两种取值，且必须是 `'static`，便于零成本比较。
/// - `target` 是"人能找到的位置"：类型名，或 `类型.字段`，或 `枚举::变体`。
/// - `src` 指向所属类型的定义位置，精确到文件与行号。
#[derive(Debug, Clone)]
pub struct Violation {
    /// 严重级别：`error` 会让 CI 失败，`warn` 只提示。
    pub level: &'static str,
    /// 规则编号，见模块文档里的规则表。
    pub rule: &'static str,
    /// 违规目标，如 `Order.total`、`BadStatus::Other`。
    pub target: String,
    /// 定义位置，`文件:行号`。
    pub src: String,
    /// 面向人的中文说明，直接进报告正文。
    pub message: String,
}

/// 一次检查的完整结果。
///
/// # 不变量
/// - `violations` 按"类型出现顺序 + 规则检查顺序"排列，同一输入必然得到同一顺序，
///   这样才能作为快照对比。
pub struct Report {
    /// 全部违规，顺序稳定（类型顺序 + 规则顺序）。
    pub violations: Vec<Violation>,
}

impl Report {
    /// 错误级违规数量。
    ///
    /// # 返回
    /// `level == "error"` 的违规条数；为 0 才表示真正合规。
    pub fn errors(&self) -> usize {
        self.violations
            .iter()
            .filter(|v| v.level == "error")
            .count()
    }

    /// 警告级违规数量。
    ///
    /// # 返回
    /// `level == "warn"` 的违规条数；警告不会让 CI 失败。
    pub fn warns(&self) -> usize {
        self.violations.iter().filter(|v| v.level == "warn").count()
    }
}

/// 对全部类型卡跑一遍规则。
///
/// # 参数
/// - `cards`：由 `extract::extract_all` 提取的类型卡。
///
/// # 返回
/// [`Report`]，包含全部 `error` / `warn` 违规。
///
/// # 检查顺序
/// 每个类型依次检查：类型注释 → 字段注释与必写段 → 枚举变体注释 → 兜底变体。
/// 顺序固定，便于报告稳定与测试断言。
pub fn check(cards: &[Card]) -> Report {
    let mut violations = Vec::new();

    for card in cards {
        // TY-01：类型必须有一行摘要。空摘要意味着模型与人都无法判断它是什么。
        if card.doc.is_empty() {
            violations.push(Violation {
                level: "error",
                rule: "TY-01",
                target: card.name.clone(),
                src: card.src.clone(),
                message: "类型缺少文档注释".to_string(),
            });
        }
        // TY-02：注释里的 TODO 类措辞说明定义尚未定稿，不能作为契约对外消费。
        if card.doc.contains("TODO") || card.doc.contains("待定") || card.doc.contains("暂时") {
            violations.push(Violation {
                level: "error",
                rule: "TY-02",
                target: card.name.clone(),
                src: card.src.clone(),
                message: "类型注释含 TODO / 待定 / 暂时".to_string(),
            });
        }

        // 缺字段注释只报一次，不叠加三个段缺失；newtype/alias 的合成字段由类型注释说明
        for f in &card.fields {
            // 只有带真实字段的 struct 才逐字段检查：newtype 的单字段与 alias 的
            // 合成 `target` 字段在源码里通常没有独立注释，规范要求由类型注释兜住。
            if card.kind == "newtype" || card.kind == "alias" {
                break;
            }
            let target = format!("{}.{}", card.name, f.name);
            if f.doc.trim().is_empty() {
                violations.push(Violation {
                    level: "error",
                    rule: "FD-01",
                    target,
                    src: card.src.clone(),
                    message: "字段缺少文档注释".to_string(),
                });
                // 整段注释都没有时，再报"缺某个段"没有意义，直接看下一个字段。
                continue;
            }
            // FD-02 / FD-03 / FD-04：逐段核对必写项。`missing` 由提取阶段算好，
            // 这里只负责映射成规则编号。
            for seg in &f.missing {
                let (rule, name) = match seg.as_str() {
                    "unit" => ("FD-02", "单位"),
                    "range" => ("FD-03", "范围"),
                    _ => ("FD-04", "默认值"),
                };
                violations.push(Violation {
                    level: "error",
                    rule,
                    target: target.clone(),
                    src: card.src.clone(),
                    message: format!("字段注释缺「{}」段", name),
                });
            }
        }

        for v in &card.variants {
            // EN-01：变体注释应回答"何时进入这个状态"，缺了就无法还原状态机语义。
            if v.doc.trim().is_empty() {
                violations.push(Violation {
                    level: "error",
                    rule: "EN-01",
                    target: format!("{}::{}", card.name, v.name),
                    src: card.src.clone(),
                    message: "枚举变体缺少注释（应写何时进入）".to_string(),
                });
            }
            // EN-02：兜底变体把未知状态吞成 `Other`，调用方再也无法发现"协议新增了状态"。
            // 这是警告而非错误：兼容外部协议时确实偶尔不得不用。
            if v.name == "Other" || v.name == "Unknown" {
                violations.push(Violation {
                    level: "warn",
                    rule: "EN-02",
                    target: format!("{}::{}", card.name, v.name),
                    src: card.src.clone(),
                    message: "存在兜底变体，会导致未知状态被吞掉".to_string(),
                });
            }
        }
    }

    Report { violations }
}

/// 把检查结果渲染成 JSON 报告。
///
/// # 参数
/// - `report`：检查结果。
/// - `parse_errors`：提取阶段失败信息，原样放进 `parseErrors` 数组。
///
/// # 返回
/// 带缩进的 JSON 文本，结构为 `{ summary: {error, warn, parseErrors}, violations, parseErrors }`。
/// `summary` 里的计数是冗余信息，但模型不必自己数数组长度，读起来更省 token。
pub fn report_json(report: &Report, parse_errors: &[String]) -> String {
    let items: Vec<_> = report
        .violations
        .iter()
        .map(|v| {
            serde_json::json!({
                "level": v.level,
                "rule": v.rule,
                "target": v.target,
                "src": v.src,
                "message": v.message,
            })
        })
        .collect();
    let value = serde_json::json!({
        "summary": {
            "error": report.errors(),
            "warn": report.warns(),
            "parseErrors": parse_errors.len(),
        },
        "violations": items,
        "parseErrors": parse_errors,
    });
    serde_json::to_string_pretty(&value).unwrap_or_default()
}

/// 把检查结果渲染成人读文本。
///
/// # 参数
/// - `report`：检查结果。
/// - `parse_errors`：提取阶段失败信息，每行以 `[parse]` 开头排在最前。
///
/// # 返回
/// 每行一条违规，格式 `[级别] 规则 目标 出处 — 说明`，末尾附合计行。
/// 这种"一行一条"的格式便于 CI 日志里直接扫读，也便于 `grep` 规则编号。
pub fn report_text(report: &Report, parse_errors: &[String]) -> String {
    let mut out = String::new();
    // 解析失败排在违规之前：根因通常更重要，先让人看到"有文件根本没扫动"。
    for e in parse_errors {
        out.push_str(&format!("[parse] {}\n", e));
    }
    for v in &report.violations {
        out.push_str(&format!(
            "[{}] {} {} {} — {}\n",
            v.level, v.rule, v.target, v.src, v.message
        ));
    }
    out.push_str(&format!(
        "\n合计 {} 个错误，{} 个警告，{} 个解析失败\n",
        report.errors(),
        report.warns(),
        parse_errors.len()
    ));
    out
}
