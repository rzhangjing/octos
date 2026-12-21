//! 类型卡的数据模型。字段顺序即 JSON 输出顺序，不要随意调整。
//!
//! 本模块只放"数据"，不含任何提取或渲染逻辑：所有结构体都直接实现 `Serialize`，
//! 成为卡片 JSON 的一部分。可空项统一用 `Option` 表达，序列化时省略 `None`，
//! 让输出既保留"未声明"的语义，又不会把大段空值塞给模型。
//!
//! # 不变量
//! - 字段声明顺序就是 JSON 键顺序；调整顺序会改变对外契约，属于破坏性改动。
//! - `Option` 为 `None` 一律表示"源码注释里未声明"，绝不表示"值恰好是空"。

use serde::Serialize;

/// `bool` 字段的序列化判据：值为 `false` 时省略该键。
///
/// 仅用于 `#[serde(skip_serializing_if = "is_false")]`。目前只有
/// `Card::non_exhaustive` 使用：绝大多数类型不是 `#[non_exhaustive]`，
/// 省略该键可以让模型看到的输出更短。
fn is_false(b: &bool) -> bool {
    !*b
}

/// 一个类型（结构体 / 枚举 / 别名）的完整卡片。
///
/// 卡片是 `ew-types` 对外的核心产物：`ls` 输出索引（[`IndexEntry`]），
/// `get` 输出完整卡片（`Card`），两者共享 `name` / `kind` / `path` / `doc` / `src`
/// 这五个字段，便于模型先用索引初筛、再按需取细节。
///
/// # 不变量
/// - `kind` 只取 `struct` / `newtype` / `enum` / `alias` 四值之一。
/// - `fields` 与 `variants` 互斥：结构体有字段无变体，枚举有变体无字段。
/// - `src` 形如 `src/domain/order.rs:121`，行号指向类型标识符所在行。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// 类型名，不含路径。
    pub name: String,
    /// `struct` / `newtype` / `enum` / `alias`。
    pub kind: String,
    /// 模块路径，如 `domain::order`。
    pub path: String,
    /// 首行摘要。
    pub doc: String,
    /// `# 不变量` 段，逐条。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub invariants: Vec<String>,
    /// 泛型参数名。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub generics: Vec<String>,
    /// 结构体字段。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<Field>,
    /// 枚举变体。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Variant>,
    /// 枚举状态流转。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub transitions: Vec<Transition>,
    /// 构造入口。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ctor: Option<Ctor>,
    /// derive 列表，原样保留顺序。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub derives: Vec<String>,
    /// 是否 `#[non_exhaustive]`。
    #[serde(skip_serializing_if = "is_false")]
    pub non_exhaustive: bool,
    /// 定义所在位置，`文件:行号`。
    pub src: String,
}

/// 字段或枚举变体载荷字段。
///
/// 一个 `Field` 对应源码里的一行字段声明。除 `name` / `ty` / `doc` 三个"原始信息"外，
/// 其余字段全部来自对 `doc` 的五段式解析（见 `docparse::parse_field_doc`）；
/// 解析不出来的段保持 `None`，并在 `missing` 里记账，交给 `check` 报错。
///
/// # 不变量
/// - `meaning` 是 `doc` 里"关键段之前"的部分，不含单位 / 范围 / 默认值。
/// - `missing` 只可能包含 `unit` / `range` / `default` 三个值，且顺序固定。
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    /// 字段名（不含 `pub` 与类型）。
    pub name: String,
    /// 类型源码原文，已规范化空白。
    #[serde(rename = "type")]
    pub ty: String,
    /// 注释原文。
    pub doc: String,
    /// 注释里的含义段。
    pub meaning: String,
    /// 单位。`null` 表示注释未声明。
    pub unit: Option<String>,
    /// 范围。`null` 表示注释未声明。
    pub range: Option<String>,
    /// 精度。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precision: Option<String>,
    /// 默认值。`null` 表示注释未声明。
    pub default: Option<String>,
    /// 是否可空，来自注释的"可为空"表述。
    pub nullable: bool,
    /// 五段之外的自由说明，如"保持下单顺序"。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// 注释里缺失的必写段，如 `["unit","range"]`。
    /// 空数组表示三段都写了；`null` 值 + 空数组表示"明确没有"。
    ///
    /// 注意语义区别：`unit: None` + `missing` 里没有 `unit`，
    /// 表示作者显式写了"单位：—"；而 `missing` 里含 `unit` 才是"没写"。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
}

/// 枚举变体。
///
/// `doc` 取自变体上方的 `///` 首行——按规范，这里应写"何时进入该状态"，
/// 而不是重复状态名。
///
/// # 不变量
/// - `payload` 为空表示无载荷变体（unit variant）；带载荷时元素顺序与源码一致。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Variant {
    /// 变体名，与源码一致（含大小写）。
    pub name: String,
    /// 变体摘要，取自变体注释首行；规范要求写"何时进入该状态"。
    pub doc: String,
    /// 载荷字段；无载荷变体为空数组。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub payload: Vec<Field>,
}

/// 状态流转的一条边。
///
/// 由 `# 流转` 段解析而来：`from` / `to` 是变体名，`via` 是触发条件的中文描述；
/// 触发条件缺失时 `via` 为空串，而不是 `None`，以保持三元组结构简单。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    /// 起点变体名。
    pub from: String,
    /// 终点变体名。
    pub to: String,
    /// 触发条件；未写明时为空串。
    pub via: String,
}

/// 构造入口。
///
/// 只收录 `impl` 块里名字为 `new` / `try_new` / `create` / `from_parts` 的关联函数，
/// 因为字段私有的类型只能经这些入口构造，它们的 `# 错误` 段就是全部校验点。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ctor {
    /// 关联函数名，如 `try_new`。
    pub name: String,
    /// 参数与返回值，如 `(id, items) -> Result<Order, OrderError>`。
    ///
    /// 只保留参数名与返回类型，刻意省掉参数类型：模型关心"要先准备什么"，
    /// 完整的类型签名可以回源码看，放进卡片反而占 token。
    pub sig: String,
    /// 构造时校验的内容，取自构造方法的 `# 错误` 段。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<String>,
}

/// 索引条目，只够判断"要不要取这张卡"。
///
/// `ls` / `search` 的输出单元。相比 [`Card`]，这里只保留定位信息与规模信息
/// （字段数、变体数），既不泄露字段细节，也能让模型据此决定是否 `get`。
///
/// # 不变量
/// - `fields` 与 `variants` 为 0 时省略，读作"该类型没有这类成员"。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    /// 类型名，不含路径。
    pub name: String,
    /// `struct` / `newtype` / `enum` / `alias`。
    pub kind: String,
    /// 模块路径，与 [`Card::path`] 一致。
    pub path: String,
    /// 首行摘要，与 [`Card::doc`] 一致。
    pub doc: String,
    /// 字段数量；为 0 时省略。
    #[serde(skip_serializing_if = "is_zero")]
    pub fields: usize,
    /// 变体数量；为 0 时省略。
    #[serde(skip_serializing_if = "is_zero")]
    pub variants: usize,
    /// 定义位置，`文件:行号`，与 [`Card::src`] 一致。
    pub src: String,
}

/// `usize` 字段的序列化判据：值为 0 时省略该键。
///
/// 供 `IndexEntry::fields` / `IndexEntry::variants` 使用。
fn is_zero(n: &usize) -> bool {
    *n == 0
}

impl Card {
    /// 把完整卡片压缩成索引条目。
    ///
    /// # 返回
    /// 复制 `name` / `kind` / `path` / `doc` / `src`，并把 `fields` / `variants`
    /// 的长度填进计数位；不保留字段细节。
    pub fn index_entry(&self) -> IndexEntry {
        IndexEntry {
            name: self.name.clone(),
            kind: self.kind.clone(),
            path: self.path.clone(),
            doc: self.doc.clone(),
            fields: self.fields.len(),
            variants: self.variants.len(),
            src: self.src.clone(),
        }
    }

    /// 该类型直接引用到的类型名，用于反查。
    ///
    /// 扫描范围：所有字段类型、所有变体载荷字段类型、构造入口签名。
    /// 只做词法切分，不做名称解析——同名的第三方类型也会被列出，
    /// 因此结果适合"提示影响面"，不适合当作精确依赖图。
    ///
    /// # 返回
    /// 去重并按字典序升序排列的类型名列表；内置标量与关键字已被过滤。
    pub fn referenced_types(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut push = |ty: &str| {
            collect_idents(ty, &mut out);
        };
        for f in &self.fields {
            push(&f.ty);
        }
        for v in &self.variants {
            for f in &v.payload {
                push(&f.ty);
            }
        }
        if let Some(c) = &self.ctor {
            collect_idents(&c.sig, &mut out);
        }
        out.sort();
        out.dedup();
        out
    }
}

/// 从类型文本里抽出可能引用的类型名：跳过内置标量与关键字。
///
/// 切分规则：以"非字母数字下划线"为分隔符逐个取出标识符，只保留首字母大写的
/// 那些（Rust 类型名惯例），再剔除 [`SKIP`] 里的内置类型与语法关键字。
///
/// # 参数
/// - `ty`：类型源码文本，如 `Option<Vec<LineItem>>`。
/// - `out`：结果累加器；调用方负责去重与排序。
///
/// # 已知局限
/// 纯词法判断，因此 `std::string::String` 这类路径会按末段 `String` 被跳过，
/// 而 `my_crate::Thing` 会保留 `Thing`。
fn collect_idents(ty: &str, out: &mut Vec<String>) {
    // 内置标量、标准库容器与 Rust 关键字：它们不是项目内类型，反查时会被噪声淹没。
    const SKIP: &[&str] = &[
        "i8",
        "i16",
        "i32",
        "i64",
        "i128",
        "isize",
        "u8",
        "u16",
        "u32",
        "u64",
        "u128",
        "usize",
        "f32",
        "f64",
        "bool",
        "char",
        "str",
        "String",
        "Vec",
        "Option",
        "Result",
        "Box",
        "Arc",
        "Rc",
        "Cow",
        "HashMap",
        "BTreeMap",
        "HashSet",
        "BTreeSet",
        "VecDeque",
        "Duration",
        "Instant",
        "SystemTime",
        "Self",
        "self",
        "dyn",
        "impl",
        "mut",
        "ref",
        "and",
        "where",
        "Result",
        "Ok",
        "Err",
        "Some",
        "None",
    ];
    let mut cur = String::new();
    for ch in ty.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            // 标识符字符：先攒起来，遇到分隔符再结算。
            cur.push(ch);
        } else {
            if !cur.is_empty() {
                let id = std::mem::take(&mut cur);
                let is_type_like = id.chars().next().map(|c| c.is_uppercase()).unwrap_or(false);
                if is_type_like && !SKIP.contains(&id.as_str()) {
                    out.push(id);
                }
            }
        }
    }
    // 收尾：最后一个标识符后面没有分隔符，需要单独结算。
    if !cur.is_empty() {
        let is_type_like = cur
            .chars()
            .next()
            .map(|c| c.is_uppercase())
            .unwrap_or(false);
        if is_type_like && !SKIP.contains(&cur.as_str()) {
            out.push(cur);
        }
    }
}
