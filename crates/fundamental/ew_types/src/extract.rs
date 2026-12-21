//! 从 Rust 源码提取类型卡。用 `syn` 解析，不依赖 nightly 的 rustdoc JSON。
//!
//! # 处理流程
//! 1. [`collect_files`] 递归收集候选 `.rs` 文件（优先 `src/`，跳过 `target` 等目录）；
//! 2. 逐文件 `syn::parse_file`，得到 AST 与相对路径；
//! 3. [`walk_items`] 深度遍历条目，把结构体 / 枚举 / 类型别名转成 [`Card`]，
//!    同时把 `impl` 里的构造入口收集到旁路表；
//! 4. 遍历结束后把旁路表里的构造入口回填到对应卡片，排序并返回。
//!
//! # 为什么不新增字段
//! 只使用 `syn` 的既有 AST，不引入编译器插件，因此解析速度只取决于源码体积；
//! 代价是拿不到跨文件名称解析，构造入口只能按"类型名"回填（见 [`extract_all`] 注释）。
//!
//! # 不变量
//! - 提取过程不 panic：任何单文件失败都进 [`ExtractResult::errors`] 并继续下一个文件。
//! - `Card::src` 的行号指向类型标识符本身（不是 `pub` 也不是 `struct` 关键字）。
//! - 提取只读源码，不生成中间文件。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use quote::ToTokens;
use syn::punctuated::Punctuated;
use syn::{Attribute, Fields, ImplItem, Item, Meta, Token, Type};

use crate::docparse::{parse_doc, parse_field_doc};
use crate::model::{Card, Ctor, Field, Variant};

/// 一次全量提取的结果。
///
/// # 不变量
/// - `cards` 已排序，排序键为 (`path`, `name`)，同一批源码必然得到同一顺序。
/// - `errors` 与 `cards` 相互独立：有错误的文件不会产出卡片，但也不影响其它文件。
pub struct ExtractResult {
    /// 提取成功的类型卡，按 `path` + `name` 升序。
    pub cards: Vec<Card>,
    /// 逐文件的读取 / 语法错误，格式为 `路径: 原因`。
    pub errors: Vec<String>,
}

/// 递归收集 `src/` 下的 `.rs` 文件；没有 `src/` 就扫根目录（跳过 target 与隐藏目录）。
///
/// # 参数
/// - `root`：项目根目录。
///
/// # 返回
/// 已排序的 `.rs` 文件绝对（或相对传入根目录解析后）路径列表。
/// 排序保证同一目录树在任何平台的文件系统顺序下产出相同结果。
///
/// # 目录选择
/// 有 `src/` 时只扫 `src/`：`examples/`、`benches/` 里的类型通常不是对外契约；
/// 没有 `src/` 时退回扫根本身，方便扫描单文件脚本或非 cargo 布局。
pub fn collect_files(root: &Path) -> Vec<PathBuf> {
    let src = root.join("src");
    let base = if src.is_dir() {
        src
    } else {
        root.to_path_buf()
    };
    let mut out = Vec::new();
    walk(&base, &mut out);
    out.sort();
    out
}

/// 深度优先遍历目录，收集 `.rs` 文件。
///
/// # 参数
/// - `dir`：当前目录；不可读时静默返回（权限问题不该让整次提取失败）。
/// - `out`：结果累加器。
///
/// # 跳过规则
/// 目录名恰为 `target` / `.git` / `node_modules` 时整棵跳过，
/// 避免把构建产物与依赖缓存里的源码当成本项目类型。
/// 其它隐藏目录（如 `.config`）会被正常遍历：它们可能含合法的源码模块。
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if name == "target" || name == ".git" || name == "node_modules" {
                continue;
            }
            walk(&path, out);
        } else if name.ends_with(".rs") {
            out.push(path);
        }
    }
}

/// 全量提取。
///
/// # 参数
/// - `root`：项目根目录，通常由 CLI 的 `--root` 或 MCP 启动参数给出。
///
/// # 返回
/// [`ExtractResult`]：卡片与逐文件错误。
///
/// # 构造入口的回填
/// 构造入口定义在 `impl` 块里，与类型定义不在同一次匹配分支中；
/// 因此这里用 `BTreeMap<类型名, Vec<Ctor>>` 做旁路收集，最后按类型名回填第一项。
/// 这样做的代价是"不同模块的同名类型会共享构造入口"，
/// 好处是不需要引入名称解析就能覆盖绝大多数项目布局。
pub fn extract_all(root: &Path) -> ExtractResult {
    let mut cards: Vec<Card> = Vec::new();
    // 旁路表：类型名 → 候选构造入口（按出现顺序）。
    let mut ctors: BTreeMap<String, Vec<Ctor>> = BTreeMap::new();
    let mut errors = Vec::new();

    for file in collect_files(root) {
        // 读取失败（权限 / 编码 / 并发删除）只记录，不中断整次提取。
        let text = match fs::read_to_string(&file) {
            Ok(t) => t,
            Err(e) => {
                errors.push(format!("{}: 读取失败 {}", file.display(), e));
                continue;
            }
        };
        // 语法错误（例如尚未写完的文件）同样只记录：其余文件仍可产出卡片。
        let ast = match syn::parse_file(&text) {
            Ok(a) => a,
            Err(e) => {
                errors.push(format!("{}: 解析失败 {}", file.display(), e));
                continue;
            }
        };
        // 对外展示统一用 `/` 分隔，避免 Windows 路径泄漏进卡片，影响跨平台快照对比。
        let rel = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        let module = module_path(&rel);
        walk_items(&ast.items, &module, &rel, &mut cards, &mut ctors);
    }

    for card in &mut cards {
        // 只回填"没有直接构造入口"的卡片：目前卡片在提取阶段都不会自带 ctor，
        // 保留 `is_none()` 判断是为了将来支持内联收集时不覆盖已有结果。
        if card.ctor.is_none() {
            if let Some(list) = ctors.get(&card.name) {
                card.ctor = list.first().cloned();
            }
        }
    }

    // 排序键固定为 (模块路径, 类型名)：`ls` 的输出顺序与文件系统无关。
    cards.sort_by(|a, b| a.path.cmp(&b.path).then(a.name.cmp(&b.name)));
    ExtractResult { cards, errors }
}

/// `src/domain/order.rs` → `domain::order`
///
/// # 参数
/// - `rel`：相对项目根目录的文件路径，允许使用 `/` 或已被规范化。
///
/// # 返回
/// 用 `::` 连接的模块路径。
///
/// # 规则
/// 去掉 `src/` 前缀与 `.rs` 后缀；`mod` / `lib` / `main` 三个文件名不参与路径
/// （`src/lib.rs` 是 crate 根，`src/domain/mod.rs` 与 `src/domain.rs` 等价）。
fn module_path(rel: &str) -> String {
    let mut s = rel.to_string();
    if let Some(rest) = s.strip_prefix("src/") {
        s = rest.to_string();
    }
    if let Some(rest) = s.strip_suffix(".rs") {
        s = rest.to_string();
    }
    let comps: Vec<&str> = s.split('/').filter(|c| !c.is_empty()).collect();
    let comps: Vec<&str> = comps
        .into_iter()
        .filter(|c| *c != "mod" && *c != "lib" && *c != "main")
        .collect();
    comps.join("::")
}

/// 遍历一组条目，把关注的类型写进 `cards`，把构造入口写进 `ctors`。
///
/// # 参数
/// - `items`：当前层级的条目（文件顶层或内联 `mod` 的内容）。
/// - `module`：`items` 所在模块路径，用于填 `Card::path`。
/// - `file`：相对文件路径，用于拼 `Card::src`。
/// - `cards`：卡片输出。
/// - `ctors`：构造入口旁路表。
///
/// # 递归
/// 只递归"内联模块"（`mod foo { ... }`）。`mod foo;` 的实际内容在另一个文件里，
/// 那个文件会被 [`collect_files`] 单独扫到，模块路径自然正确，无需在这里跟进去。
///
/// # 忽略的条目
/// 函数、trait、const、static、宏等一律跳过：类型卡只描述数据契约，
/// 行为由源码本身与调用方负责。
fn walk_items(
    items: &[Item],
    module: &str,
    file: &str,
    cards: &mut Vec<Card>,
    ctors: &mut BTreeMap<String, Vec<Ctor>>,
) {
    for item in items {
        match item {
            Item::Mod(m) => {
                // 只有带 `{ ... }` 的内联模块才需要在这里递归。
                if let Some((_, inner)) = &m.content {
                    let sub = if module.is_empty() {
                        m.ident.to_string()
                    } else {
                        format!("{}::{}", module, m.ident)
                    };
                    walk_items(inner, &sub, file, cards, ctors);
                }
            }
            Item::Struct(s) => {
                let doc = parse_doc(&doc_lines(&s.attrs));
                // 三种字段形态分别映射：
                // - 命名字段 → struct；
                // - 单个匿名字段 → newtype（语义上是"带类型标签的标量"）；
                // - 多个匿名字段 → struct（元组结构体，字段名用下标代替）。
                let (kind, mut fields) = match &s.fields {
                    Fields::Named(named) => ("struct", fields_of(named.named.iter())),
                    Fields::Unnamed(unnamed) => {
                        let f = fields_of(unnamed.unnamed.iter());
                        if f.len() == 1 {
                            ("newtype", f)
                        } else {
                            ("struct", f)
                        }
                    }
                    Fields::Unit => ("struct", Vec::new()),
                };
                // newtype 的内层字段没有独立注释时，用类型摘要补上它的含义
                if kind == "newtype" {
                    if let Some(f) = fields.first_mut() {
                        if f.doc.trim().is_empty() {
                            f.meaning = doc.summary.clone();
                        }
                    }
                }
                cards.push(Card {
                    name: s.ident.to_string(),
                    kind: kind.to_string(),
                    path: module.to_string(),
                    doc: doc.summary.clone(),
                    invariants: doc.invariants.clone(),
                    generics: generic_names(&s.generics),
                    fields,
                    variants: Vec::new(),
                    transitions: Vec::new(),
                    ctor: None,
                    derives: derives(&s.attrs),
                    non_exhaustive: has_attr(&s.attrs, "non_exhaustive"),
                    src: format!("{}:{}", file, line_of(&s.ident)),
                });
            }
            Item::Enum(e) => {
                let doc = parse_doc(&doc_lines(&e.attrs));
                // 变体注释只取首行摘要：枚举的语义主要由"何时进入"决定，
                // 变体内部的细节留在载荷字段上。
                let variants: Vec<Variant> = e
                    .variants
                    .iter()
                    .map(|v| {
                        let vdoc = parse_doc(&doc_lines(&v.attrs));
                        Variant {
                            name: v.ident.to_string(),
                            doc: vdoc.summary,
                            payload: match &v.fields {
                                Fields::Named(n) => fields_of(n.named.iter()),
                                Fields::Unnamed(u) => fields_of(u.unnamed.iter()),
                                Fields::Unit => Vec::new(),
                            },
                        }
                    })
                    .collect();
                cards.push(Card {
                    name: e.ident.to_string(),
                    kind: "enum".to_string(),
                    path: module.to_string(),
                    doc: doc.summary.clone(),
                    invariants: doc.invariants.clone(),
                    generics: generic_names(&e.generics),
                    fields: Vec::new(),
                    variants,
                    transitions: doc.transitions.clone(),
                    ctor: None,
                    derives: derives(&e.attrs),
                    non_exhaustive: has_attr(&e.attrs, "non_exhaustive"),
                    src: format!("{}:{}", file, line_of(&e.ident)),
                });
            }
            Item::Type(t) => {
                let doc = parse_doc(&doc_lines(&t.attrs));
                // 类型别名没有字段，但为了复用同一套渲染与检查，
                // 合成一个名为 `target` 的伪字段承载"别名指向什么"。
                cards.push(Card {
                    name: t.ident.to_string(),
                    kind: "alias".to_string(),
                    path: module.to_string(),
                    doc: doc.summary.clone(),
                    invariants: doc.invariants.clone(),
                    generics: generic_names(&t.generics),
                    fields: vec![Field {
                        name: "target".to_string(),
                        ty: ty_string(&t.ty),
                        doc: String::new(),
                        meaning: doc.summary.clone(),
                        unit: None,
                        range: None,
                        precision: None,
                        default: None,
                        nullable: false,
                        note: None,
                        missing: Vec::new(),
                    }],
                    variants: Vec::new(),
                    transitions: Vec::new(),
                    ctor: None,
                    derives: Vec::new(),
                    non_exhaustive: false,
                    src: format!("{}:{}", file, line_of(&t.ident)),
                });
            }
            Item::Impl(i) => {
                // 只关心"为某个具名类型实现的方法"，trait 实现（`impl Trait for T`）
                // 里的同名函数不是构造入口，因此 `self_ty` 必须是路径类型。
                let Type::Path(tp) = &*i.self_ty else {
                    continue;
                };
                let Some(seg) = tp.path.segments.last() else {
                    continue;
                };
                let tyname = seg.ident.to_string();
                for it in &i.items {
                    if let ImplItem::Fn(f) = it {
                        let name = f.sig.ident.to_string();
                        // 白名单：只认这四种约定俗成的构造入口。
                        // 用白名单而非"返回 Self"的判断，是为了避免把 getter 也算进来。
                        if !matches!(name.as_str(), "try_new" | "new" | "create" | "from_parts") {
                            continue;
                        }
                        // 签名只留参数名与返回类型，并把 `Self` 换成真实类型名，
                        // 这样模型不必回头查 `impl` 头部。
                        let sig = format!("({}) -> {}", param_names(&f.sig), return_type(&f.sig))
                            .replace("Self", &tyname);
                        let fdoc = parse_doc(&doc_lines(&f.attrs));
                        let entry = Ctor {
                            name,
                            sig,
                            checks: fdoc.errors.clone(),
                        };
                        ctors.entry(tyname.clone()).or_default().push(entry);
                    }
                }
            }
            _ => {}
        }
    }
}

/// 把一个字段迭代器转换成 [`Field`] 列表。
///
/// # 参数
/// - `iter`：命名字段或匿名字段的迭代器，元素来自 `syn`。
///
/// # 返回
/// 与源码顺序一致的字段列表。
///
/// # 字段名与注释
/// - 匿名字段没有标识符，用下标（`0`、`1`…）当名字；
/// - 多行字段注释用 `@@` 拼成单行再交给 [`parse_field_doc`]，
///   这样 `parse_field_doc` 不必关心换行；
/// - `missing` 记录三个必写段（单位 / 范围 / 默认值）里没出现的那些，
///   由 `check` 折算成 `FD-02` / `FD-03` / `FD-04`。
fn fields_of<'a>(iter: impl Iterator<Item = &'a syn::Field>) -> Vec<Field> {
    let mut out = Vec::new();
    for (idx, f) in iter.enumerate() {
        let name = f
            .ident
            .as_ref()
            .map(|i| i.to_string())
            .unwrap_or_else(|| idx.to_string());
        let raw = doc_lines(&f.attrs).join("@@");
        let parts = parse_field_doc(&raw);
        let mut missing = Vec::new();
        // 顺序固定为 unit / range / default，保证违规报告稳定。
        if !parts.has_unit {
            missing.push("unit".to_string());
        }
        if !parts.has_range {
            missing.push("range".to_string());
        }
        if !parts.has_default {
            missing.push("default".to_string());
        }
        out.push(Field {
            name,
            ty: ty_string(&f.ty),
            doc: raw,
            meaning: parts.meaning,
            unit: parts.unit,
            range: parts.range,
            precision: parts.precision,
            default: parts.default,
            nullable: parts.nullable,
            note: parts.note.clone(),
            missing,
        });
    }
    out
}

/// 取函数签名里的参数名列表。
///
/// # 参数
/// - `sig`：关联函数的签名。
///
/// # 返回
/// 逗号 + 空格连接的参数名；`self` 接收者写作 `self`，
/// 解构模式（非常规标识符模式）统一写作 `_`，因为这里只用于展示。
fn param_names(sig: &syn::Signature) -> String {
    let mut out = Vec::new();
    for input in &sig.inputs {
        match input {
            syn::FnArg::Receiver(_) => out.push("self".to_string()),
            syn::FnArg::Typed(pt) => {
                let name = match &*pt.pat {
                    syn::Pat::Ident(pi) => pi.ident.to_string(),
                    _ => "_".to_string(),
                };
                out.push(name);
            }
        }
    }
    out.join(", ")
}

/// 取函数签名的返回类型文本。
///
/// # 参数
/// - `sig`：函数签名。
///
/// # 返回
/// 显式返回类型经 [`ty_string`] 规范化后的文本；省略返回类型时返回 `()`。
fn return_type(sig: &syn::Signature) -> String {
    match &sig.output {
        syn::ReturnType::Default => "()".to_string(),
        syn::ReturnType::Type(_, ty) => ty_string(ty),
    }
}

/// 取泛型声明里的类型参数名。
///
/// # 参数
/// - `g`：类型或别名的泛型参数表。
///
/// # 返回
/// 只保留类型参数（如 `T`），忽略生命周期与常量泛型——
/// 卡片描述的是"数据形状"，生命周期与常量不改变形状。
fn generic_names(g: &syn::Generics) -> Vec<String> {
    g.params
        .iter()
        .filter_map(|p| match p {
            syn::GenericParam::Type(t) => Some(t.ident.to_string()),
            _ => None,
        })
        .collect()
}

/// 取出属性里的 `///` 文档行。
///
/// # 参数
/// - `attrs`：条目上的全部属性。
///
/// # 返回
/// 按出现顺序收集的文档行，每行已 trim。
///
/// # 说明
/// `///` 在 AST 里是 `#[doc = "..."]`，因此这里按 `path == doc` 且值为字符串字面量
/// 来判断。`#[doc(hidden)]` 这类列表形式会被自然跳过。
fn doc_lines(attrs: &[Attribute]) -> Vec<String> {
    let mut out = Vec::new();
    for a in attrs {
        if !a.path().is_ident("doc") {
            continue;
        }
        if let Meta::NameValue(nv) = &a.meta {
            if let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(s),
                ..
            }) = &nv.value
            {
                out.push(s.value().trim().to_string());
            }
        }
    }
    out
}

/// 取 `derive` 列表里的 trait 名。
///
/// # 参数
/// - `attrs`：类型上的全部属性。
///
/// # 返回
/// 每个 derive 的末段标识符（如 `Clone`、`Serialize`），保留源码顺序；
/// 带路径的写法（`serde::Serialize`）只取 `Serialize`。
///
/// # 容错
/// 属性参数解析失败时跳过该条 `derive`，不影响其它 derive——
/// 注释提取不应该因为一个宏参数格式奇怪就整体失败。
fn derives(attrs: &[Attribute]) -> Vec<String> {
    let mut out = Vec::new();
    for a in attrs {
        if !a.path().is_ident("derive") {
            continue;
        }
        let Ok(list) = a.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)
        else {
            continue;
        };
        for p in list {
            if let Some(seg) = p.segments.last() {
                out.push(seg.ident.to_string());
            }
        }
    }
    out
}

/// 判断条目上是否有指定名字的属性。
///
/// # 参数
/// - `attrs`：条目属性。
/// - `name`：属性名，如 `non_exhaustive`。
///
/// # 返回
/// 存在同名属性返回 `true`。只比名字不看参数，因此 `#[non_exhaustive]`
/// 与 `#[non_exhaustive(...)]` 都算命中。
fn has_attr(attrs: &[Attribute], name: &str) -> bool {
    attrs.iter().any(|a| a.path().is_ident(name))
}

/// 取标识符在源码中的起始行号（1 基）。
///
/// # 参数
/// - `ident`：类型标识符，其 span 带有位置信息（依赖 `proc-macro2` 的 `span-locations`）。
///
/// # 返回
/// 行号。用于拼 `Card::src`，便于人直接跳到定义处。
fn line_of(ident: &syn::Ident) -> usize {
    ident.span().start().line
}

/// 规范化类型文本：收敛空格，去掉尖括号与逗号两侧的空白。
///
/// # 参数
/// - `ty`：`syn` 类型节点。
///
/// # 返回
/// 单行、空格规范的类型文本。
///
/// # 为什么要手工收敛
/// `ToTokens` 输出的相邻 token 之间会插入空格（`Vec < T >`），
/// 直接展示既丑又会让同一类型出现多种文本形式，影响卡片对比与反查。
/// 这里只做空白层面的收敛，不改写任何标识符。
fn ty_string(ty: &Type) -> String {
    let raw = ty.to_token_stream().to_string();
    let mut t = raw;
    while t.contains("  ") {
        t = t.replace("  ", " ");
    }
    // 逐条替换"紧贴写法的多余空格"；顺序无关，每条都是幂等的。
    for (from, to) in [
        (" <", "<"),
        ("< ", "<"),
        (" >", ">"),
        (" ::", "::"),
        (":: ", "::"),
        (" ,", ","),
        ("& ", "&"),
    ] {
        t = t.replace(from, to);
    }
    t.trim().to_string()
}
