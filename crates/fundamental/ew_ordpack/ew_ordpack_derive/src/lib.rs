//! `ew_ordpack` 的派生宏。
//!
//! 本 crate 只包含两个 proc-macro：`#[derive(Encode)]` 与 `#[derive(Decode)]`。
//! 它们的职责是把「类型定义」翻译成**与类型布局一致的字节读写代码**。
//!
//! # 展开策略
//!
//! * **`Encode`**：生成 `FINGERPRINT` / `KIND` 两个常量、`encoded_len()` 与
//!   `encode()`。编码顺序严格按字段声明顺序，头部是 `u16le(参与编码的字段数)`。
//! * **`Decode`**：生成 `decode()`。分两条路径：
//!   - *快路径*：线上字段数恰好等于当前类型的字段数，直接顺序解码，不做逐字段
//!     存在性判断；
//!   - *慢路径*：线上字段数更少（旧版本数据），按 `wire_index` 逐字段判断
//!     「还有没有该字段」，缺失时取 `#[ordpack(default)]` 或报错。
//!
//! # 展开细节：快路径与慢路径
//!
//! 结构体解码生成的是「两段代码 + 一个分支」：
//!
//! ```text
//! let n = 读字段数();
//! if n == 当前字段数 { 逐个解码全部字段 }        // 快路径
//! else              { 逐字段判断 __n > wire_index }  // 慢路径
//! ```
//!
//! 快路径没有逐字段存在性判断，因此这是稳态下唯一执行的路径；慢路径只在读取
//! 旧版本数据时才会走到，它按 `wire_index` 判断「线上是否还有这个字段」，缺失
//! 时回退到 `default`（或报 `MissingField`）。
//!
//! `packed` 类型没有字段数头，因此只有快路径；`compat` 类型在两条路径之外还有
//! 第三条分支（线上字段更多时，解完已知字段后按 payload 长度跳过未知尾部）。
//!
//! # 展开细节：泛型与生命周期
//!
//! * `Encode` 实现：为每个类型参数加 `: Encode`，不需要生命周期约束；
//! * `Decode` 实现：插入 `'__de`，为每个类型参数加 `: Decode<'__de>`，并为
//!   每个**已有**生命周期加 `'__de: 'lt`——这正是带借用字段的类型能够解码的
//!   原因（输入缓冲区必须活得比借用结果更久）。
//!
//! # 展开细节：临时变量命名
//!
//! 生成代码使用 `__e`（编码器）、`__d`（解码器）、`__n`（字段数）、`__p`
//! （payload 长度）、`__len`（长度累加）、`__f0`/`__f1`（元组字段绑定）等双下
//! 划线前缀的名字。前缀的作用是避免与用户字段名冲突——尤其是元组结构体的字段
//! 没有名字，必须凭空生成绑定名。
//!
//! # 不写字段名
//!
//! 生成代码里**没有任何字段名 / 字段 id 的字节**。字段重命名（`rename`）只影响
//! 诊断信息（缺失字段的错误文案），不影响线格式。
//!
//! # 属性总表
//!
//! 容器级：
//!
//! | 属性 | 作用 |
//! |---|---|
//! | `crate = "path"` | 指定要生成代码调用的 crate 路径 |
//! | `transparent` | 只写唯一字段的内容，不写字段数头 |
//! | `packed` | 省掉字段数头（不支持版本演进） |
//! | `compat` | 追加 `varint(payload_len)`，允许跳过未知尾部 |
//! | `bound = "..."` | 追加 where 谓词 |
//! | `rename = "..."` | 仅用于诊断信息 |
//!
//! 字段级：`skip`（不参与编码，解码取默认值）、`default[ = "path"]`（缺失时
//! 的回退值）、`with = "module"`（自定义编解码函数对）、`rename`（诊断名）、
//! `sort`（按编码字节排序，用于哈希容器）。
//!
//! 变体级：`tag = N`（固定变体号）、`rename`（诊断名）。
//!
//! # 校验与错误
//!
//! 属性组合非法时会在**宏展开期**报错（而不是生成出错误的运行时代码）：
//! 例如 `compat` + `packed`、`transparent` 用于多字段类型、`compat` 用于枚举、
//! 在字段上写类型级属性、未知属性名。错误位置用 `Span::call_site()`，因此会
//! 指向 `#[derive(...)]` 这一行。
//!
//! # 修改本 crate 时的检查清单
//!
//! 1. **编码与解码必须对称**：任何影响 `encode` 输出形状的改动（头部、字段数、
//!    tag、长度前缀）都必须同步改 `struct_decode_parts` / `enum_decode_parts`，
//!    否则会产出「能写不能读」的数据。判断方法：对着本文件的「展开细节」逐项
//!    比对两条路径生成的代码。
//! 2. **指纹要跟着形状变**：新增一种影响线格式的属性时，务必把它的影响计入
//!    `FINGERPRINT`；否则两个布局不同的类型可能得到同一指纹，加载期的 schema
//!    校验就失效了。
//! 3. **`skip` 字段的序号**：`wire_index` 只在非 `skip` 字段上递增。新增任何
//!    遍历字段的代码都要复用 `encoded_count` / `wire_index`，不要自己数。
//! 4. **不要引入非确定性的输出**：`quote!` 里禁止用 `HashMap` 迭代顺序来决定
//!    生成的代码顺序，否则同一个输入可能展开出不同代码（影响增量编译与可复现
//!    构建）。
//! 5. **错误优先于静默忽略**：属性解析走「未知键即报错」；遇到无法支持的类型
//!    形态（union）也直接报错。宏最怕的是「看起来生效了但什么也没做」。
//!
//! # 一个具体例子：`packed` 与 `compat` 为什么互斥
//!
//! `packed` 的语义是「没有字段数头，字段紧邻」；`compat` 的语义是「在字段数
//! 之后追加 payload 长度，以便跳过未知尾部」。前者要求解码端假定字段数固定，
//! 后者要求解码端按长度前进——两者对「如何确定字段边界」的假设直接冲突，因此
//! 在 `struct_encode_parts` 里显式拒绝该组合，而不是生成一段自相矛盾的代码。

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{quote, ToTokens};
use syn::{
    parse_macro_input, parse_quote, punctuated::Punctuated, Attribute, Data, DeriveInput, Fields,
    GenericParam, Generics, Ident, Index, LitStr, Path, Token, Type, Variant, WhereClause,
    WherePredicate,
};

// ---------------------------------------------------------------------------
// 属性解析
// ---------------------------------------------------------------------------

// 属性解析的设计原则：**只消费自己认识的键，未知键一律报错**。
//
// 为什么不能忽略未知属性：属性是纯文本，拼写错误（`#[ordpack(defualt)]`）在
// 宏里只能靠「不认识这个键」发现。若静默忽略，用户会得到「属性没生效但没有
// 任何提示」的结果——例如 `default` 拼错后，缺失字段会在运行时变成
// `MissingField` 错误，排查成本远高于编译期报错。
//
// 为什么字段级解析要拒绝类型级属性：`transparent` / `packed` 需要看整个类型
// 的字段集合才能生效。写在字段上不仅无效，还容易让读者误以为该字段「被透明
// 处理了」。因此显式报 `type-level attribute used on a field`。
//
// 三组属性结构体都用 `Default` 作为「全部关闭」的基线，解析时逐项覆盖。这样
// 新增属性只要加一个字段，不必改所有调用点。

/// 容器级（结构体 / 枚举）属性 `#[ordpack(...)]` 的解析结果。
///
/// 所有字段都是「默认关闭」的布尔开关或可选值，因此 `Default` 就代表
/// 「没有任何容器级属性」的基线行为。
#[derive(Default)]
struct ContainerAttrs {
    /// `crate = "..."`：自定义 crate 路径（默认 `::ew_ordpack`）。
    ///
    /// 用于本 crate 被重命名引入、或宏在 crate 内部使用时。
    krate: Option<Path>,
    /// `transparent`：只写唯一字段的内容，不写字段数头。
    transparent: bool,
    /// `packed`：省掉字段数头，字段紧邻写出。
    ///
    /// 代价是**没有任何自描述能力**：解码端无法判断字段数，因此不支持版本演进。
    packed: bool,
    /// `compat`：在字段数之后追加 `varint(payload_len)`，允许旧版本跳过未知尾部。
    compat: bool,
    /// `bound = "..."`：追加到 where 子句的额外约束。
    bound: Option<Punctuated<WherePredicate, Token![,]>>,
}

/// `#[ordpack(default)]` 的两种形态。
///
/// * `Trait`：使用 `<T as Default>::default()`；
/// * `Path(...)`：使用指定的无参函数，例如 `#[ordpack(default = "my_default")]`。
#[derive(Clone, Default)]
enum DefaultKind {
    /// 使用 `Default::default()`。
    #[default]
    Trait,
    /// 使用给定路径的函数（无参调用）。
    Path(Path),
}

/// 字段级属性 `#[ordpack(...)]` 的解析结果。
#[derive(Default)]
struct FieldAttrs {
    /// `skip`：该字段不参与线格式，解码时取默认值。
    skip: bool,
    /// `default`：字段缺失时的回退值来源。
    default: Option<DefaultKind>,
    /// `with = "module"`：使用自定义编解码函数对。
    with: Option<Path>,
    /// `rename = "..."`：仅用于错误信息中的字段名（不写进线格式）。
    rename: Option<String>,
    /// `sort`：编码前按字节序排序（用于 `HashMap` / `HashSet`）。
    sort: bool,
}

/// 变体级属性 `#[ordpack(...)]` 的解析结果。
#[derive(Default)]
struct VariantAttrs {
    /// `tag = N`：固定变体号（默认按声明顺序从 0 开始）。
    tag: Option<u64>,
    /// `rename = "..."`：诊断用名称。
    rename: Option<String>,
}

/// 解析容器上的全部 `#[ordpack(...)]` 属性。
///
/// 只处理路径为 `ordpack` 的属性，其它属性（`serde`、`doc` 等）原样忽略。
/// 每个已知键都会被消费；未知键返回编译错误，避免「拼写错了却静默失效」。
///
/// # 参数
///
/// * `attrs` —— 容器上的属性列表。
///
/// # 返回
///
/// 解析成功的 [`ContainerAttrs`]，或带有精确位置的 `syn::Error`。
fn parse_container_attrs(attrs: &[Attribute]) -> syn::Result<ContainerAttrs> {
    let mut out = ContainerAttrs::default();
    for attr in attrs {
        // 跳过非 `ordpack` 属性，交给其它宏处理。
        if !attr.path().is_ident("ordpack") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("crate") {
                let value = meta.value()?;
                let s: LitStr = value.parse()?;
                out.krate = Some(s.parse()?);
                Ok(())
            } else if meta.path.is_ident("transparent") {
                out.transparent = true;
                Ok(())
            } else if meta.path.is_ident("packed") {
                out.packed = true;
                Ok(())
            } else if meta.path.is_ident("bound") {
                // `bound` 的值是一段字符串形式的 where 谓词，先补上 `where`
                // 关键字再交给 syn 解析，从而复用标准谓词语法。
                let value = meta.value()?;
                let s: LitStr = value.parse()?;
                let clause: WhereClause = syn::parse_str(&format!("where {}", s.value()))?;
                out.bound = Some(clause.predicates);
                Ok(())
            } else if meta.path.is_ident("rename") {
                // 容器级 rename 目前只做语法接受，不参与线格式；解析并丢弃，
                // 以便用户写下它时不会报「未知属性」。
                let _: LitStr = meta.value()?.parse()?;
                Ok(())
            } else if meta.path.is_ident("compat") {
                out.compat = true;
                Ok(())
            } else {
                Err(meta.error("unknown ew_ordpack container attribute"))
            }
        })?;
    }
    Ok(out)
}

/// 解析字段上的全部 `#[ordpack(...)]` 属性。
///
/// 与容器级解析的关键差异：`transparent` / `packed` 是类型级开关，出现在字段上
/// 属于误用，因此显式报错（而不是悄悄忽略）。
///
/// # 参数
///
/// * `attrs` —— 字段上的属性列表。
///
/// # 返回
///
/// 解析成功的 [`FieldAttrs`]，或 `syn::Error`。
fn parse_field_attrs(attrs: &[Attribute]) -> syn::Result<FieldAttrs> {
    let mut out = FieldAttrs::default();
    for attr in attrs {
        if !attr.path().is_ident("ordpack") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("skip") {
                out.skip = true;
                Ok(())
            } else if meta.path.is_ident("default") {
                // `default` 有两种写法：不带值（用 Default trait）与
                // `default = "path"`（用自定义函数）。用 `=` 预读来区分。
                if meta.input.peek(Token![=]) {
                    let s: LitStr = meta.value()?.parse()?;
                    out.default = Some(DefaultKind::Path(s.parse()?));
                } else {
                    out.default = Some(DefaultKind::Trait);
                }
                Ok(())
            } else if meta.path.is_ident("with") {
                let s: LitStr = meta.value()?.parse()?;
                out.with = Some(s.parse()?);
                Ok(())
            } else if meta.path.is_ident("rename") {
                let s: LitStr = meta.value()?.parse()?;
                out.rename = Some(s.value());
                Ok(())
            } else if meta.path.is_ident("sort") {
                out.sort = true;
                Ok(())
            } else if meta.path.is_ident("transparent") || meta.path.is_ident("packed") {
                Err(meta.error("type-level attribute used on a field"))
            } else {
                Err(meta.error("unknown ew_ordpack field attribute"))
            }
        })?;
    }
    Ok(out)
}

/// 解析变体上的全部 `#[ordpack(...)]` 属性。
///
/// # 参数
///
/// * `attrs` —— 枚举变体上的属性列表。
///
/// # 返回
///
/// 解析成功的 [`VariantAttrs`]，或 `syn::Error`。
fn parse_variant_attrs(attrs: &[Attribute]) -> syn::Result<VariantAttrs> {
    let mut out = VariantAttrs::default();
    for attr in attrs {
        if !attr.path().is_ident("ordpack") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("tag") {
                let value = meta.value()?;
                // tag 只接受十进制整数字面量，避免出现 0x 前缀带来的歧义。
                let lit: syn::LitInt = value.parse()?;
                out.tag = Some(lit.base10_parse()?);
                Ok(())
            } else if meta.path.is_ident("rename") {
                let s: LitStr = meta.value()?.parse()?;
                out.rename = Some(s.value());
                Ok(())
            } else {
                Err(meta.error("unknown ew_ordpack variant attribute"))
            }
        })?;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// 字段模型
// ---------------------------------------------------------------------------

/// 单个字段在派生代码中的完整描述。
///
/// `wire_index` 是**只统计参与编码的字段**的序号，慢路径解码用它判断
/// 「线上还剩几个字段」。这就是 `skip` 字段不占用线上位置的原因。
struct FieldInfo {
    /// 具名字段的标识符；元组 / 新类型字段为 `None`。
    ident: Option<Ident>,
    /// 字段在声明中的位置（用于 `&self.0` 这类按索引访问）。
    index: usize,
    /// 字段类型（生成读写代码时使用）。
    ty: Type,
    /// 诊断名（`rename` 或字段名，或元组字段的序号字符串）。
    name: String,
    /// 是否跳过编码。
    skip: bool,
    /// 缺失时的回退值来源。
    default: Option<DefaultKind>,
    /// 自定义编解码函数路径。
    with: Option<Path>,
    /// 编码前是否按字节序排序。
    sort: bool,
    /// 线上字段序号（跳过 `skip` 字段递增）。
    wire_index: u16,
}

impl FieldInfo {
    /// 生成「取出该字段引用」的代码片段。
    ///
    /// 具名字段生成 `&self.name`，元组字段生成 `&self.0` 形式的索引访问。
    /// 返回引用而不是值，避免对 `Copy` 之外的类型产生移动。
    fn bound_access(&self) -> TokenStream2 {
        match &self.ident {
            Some(ident) => quote!(&self.#ident),
            None => {
                let index = Index::from(self.index);
                quote!(&self.#index)
            }
        }
    }
}

/// 字段列表的形态（决定构造表达式的写法）。
#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldsKind {
    /// 具名字段：`Self { a, b }`。
    Named,
    /// 元组字段：`Self(a, b)`。
    Unnamed,
    /// 单元：`Self`。
    Unit,
}

/// 收集字段信息，并分配线上字段序号。
///
/// 遍历时维护 `wire_index`：只有**参与编码**的字段才会让它自增，因此
/// `skip` 字段不会在线上占据位置（后续字段的序号也不会被它挤后）。
///
/// # 参数
///
/// * `fields` —— `syn` 的字段列表。
///
/// # 返回
///
/// `(字段信息列表, 字段形态)`。
fn collect_fields(fields: &Fields) -> syn::Result<(Vec<FieldInfo>, FieldsKind)> {
    // 先把 syn 的三态映射成便于比较的小枚举。
    let kind = match fields {
        Fields::Named(_) => FieldsKind::Named,
        Fields::Unnamed(_) => FieldsKind::Unnamed,
        Fields::Unit => FieldsKind::Unit,
    };
    let mut out = Vec::new();
    let mut wire_index = 0u16;
    for (index, field) in fields.iter().enumerate() {
        let attrs = parse_field_attrs(&field.attrs)?;
        // 诊断名的优先级：rename > 字段名 > 元组序号。
        let name = match (&field.ident, attrs.rename.clone()) {
            (_, Some(rename)) => rename,
            (Some(ident), None) => ident.to_string(),
            (None, None) => index.to_string(),
        };
        out.push(FieldInfo {
            ident: field.ident.clone(),
            index,
            ty: field.ty.clone(),
            name,
            skip: attrs.skip,
            default: attrs.default,
            with: attrs.with,
            sort: attrs.sort,
            wire_index,
        });
        // 只有参与编码的字段才占用一个线上位置。
        if !attrs.skip {
            wire_index += 1;
        }
    }
    Ok((out, kind))
}

/// 统计**参与编码**的字段个数（即写在结构体头部的字段数）。
///
/// 上限是 `u16`，因为头部就是 `u16le`；超过 65535 个字段的类型不受支持。
fn encoded_count(fields: &[FieldInfo]) -> u16 {
    fields.iter().filter(|field| !field.skip).count() as u16
}

// ---------------------------------------------------------------------------
// 泛型
// ---------------------------------------------------------------------------

/// 为 `Encode` 实现生成泛型参数与 where 子句。
///
/// 对每个类型参数追加 `Encode` 约束，从而把「字段类型必须可编码」这件事交给
/// 类型检查器；生命周期参数不额外处理（编码不需要生命周期约束）。
///
/// # 参数
///
/// * `generics` —— 原始泛型参数；
/// * `krate` —— crate 路径（生成 `#krate::Encode` 时使用）；
/// * `extra` —— 来自 `#[ordpack(bound = "...")]` 的额外谓词。
///
/// # 返回
///
/// `(impl 泛型, where 子句, 空占位)`。第三个返回值保持与 `decode_generics`
/// 的签名一致，当前没有使用。
fn encode_generics(
    generics: &Generics,
    krate: &Path,
    extra: Option<Punctuated<WherePredicate, Token![,]>>,
) -> (TokenStream2, TokenStream2, TokenStream2) {
    let mut generics = generics.clone();
    for param in generics.params.iter_mut() {
        if let GenericParam::Type(param) = param {
            param.bounds.push(parse_quote!(#krate::Encode));
        }
    }
    if let Some(extra) = extra {
        generics.make_where_clause().predicates.extend(extra);
    }
    let (impl_generics, _, where_clause) = generics.split_for_impl();
    (
        impl_generics.to_token_stream(),
        where_clause.to_token_stream(),
        TokenStream2::new(),
    )
}

/// 为 `Decode` 实现生成泛型参数与 where 子句。
///
/// 与编码相比多了两件事：
/// * 在最前面插入生命周期参数 `'__de`（解码借用的生命周期）；
/// * 对所有**已有**的生命周期追加 `'__de: 'lt` 约束——这样带借用字段的类型
///   （如 `struct S<'a> { name: &'a str }`）要求输入缓冲区活得更久。
///
/// # 参数
///
/// * `generics` —— 原始泛型参数；
/// * `krate` —— crate 路径；
/// * `extra` —— 额外 where 谓词。
///
/// # 返回
///
/// `(impl 泛型, where 子句, 空占位)`。
fn decode_generics(
    generics: &Generics,
    krate: &Path,
    extra: Option<Punctuated<WherePredicate, Token![,]>>,
) -> (TokenStream2, TokenStream2, TokenStream2) {
    let mut generics = generics.clone();
    // `'__de` 放在最前面：生命周期参数必须排在类型 / 常量参数之前。
    generics.params.insert(0, parse_quote!('__de));
    let mut extra_predicates: Vec<WherePredicate> = Vec::new();
    for param in generics.params.iter_mut() {
        match param {
            GenericParam::Type(param) => {
                param.bounds.push(parse_quote!(#krate::Decode<'__de>));
            }
            GenericParam::Lifetime(param) => {
                // 借用字段的生存期必须覆盖 `'__de`。
                let lifetime = param.lifetime.clone();
                extra_predicates.push(parse_quote!('__de: #lifetime));
            }
            // 常量参数（如 `const N: usize`）不需要额外约束。
            GenericParam::Const(_) => {}
        }
    }
    if !extra_predicates.is_empty() {
        generics
            .make_where_clause()
            .predicates
            .extend(extra_predicates);
    }
    if let Some(extra) = extra {
        generics.make_where_clause().predicates.extend(extra);
    }
    let (impl_generics, _, where_clause) = generics.split_for_impl();
    (
        impl_generics.to_token_stream(),
        where_clause.to_token_stream(),
        TokenStream2::new(),
    )
}

/// 生成类型参数部分（用于 `impl ... for Name<T>` 中的 `Name<T>`）。
fn type_generics(generics: &Generics) -> TokenStream2 {
    let (_, ty_generics, _) = generics.split_for_impl();
    ty_generics.to_token_stream()
}

// ---------------------------------------------------------------------------
// 编码展开
// ---------------------------------------------------------------------------

/// 一次 `Encode` 派生所需的四段生成代码。
///
/// 拆成字段而不是直接拼一个大 `quote!`，是为了让「结构体」与「枚举」两条路径
/// 复用同一个装配函数的尾部。
struct EncodeParts {
    /// `FINGERPRINT` 常量表达式。
    fingerprint: TokenStream2,
    /// `KIND` 常量表达式。
    kind: TokenStream2,
    /// `encoded_len` 函数体。
    encoded_len: TokenStream2,
    /// `encode` 函数体。
    encode: TokenStream2,
}

/// 为结构体生成编码实现。
///
/// 依次决定：是否透明、是否有 `compat` 长度前缀、是否 `packed`，然后生成
/// 指纹、长度计算与写入语句。
///
/// # 参数
///
/// * `fields` —— 字段信息；
/// * `kind` —— 字段形态；
/// * `attrs` —— 容器属性；
/// * `krate` —— crate 路径；
/// * `name` —— 类型名（拼进指纹与 `KIND`）。
///
/// # 返回
///
/// [`EncodeParts`]，或在属性组合非法时返回编译错误。
fn struct_encode_parts(
    fields: &[FieldInfo],
    kind: FieldsKind,
    attrs: &ContainerAttrs,
    krate: &Path,
    name: &str,
) -> syn::Result<EncodeParts> {
    let count = encoded_count(fields);
    // 只保留参与编码的字段，后续所有代码都基于这个子集。
    let encoded: Vec<&FieldInfo> = fields.iter().filter(|field| !field.skip).collect();

    // 指纹按「字段的 KIND」累积——用 KIND 而非 FINGERPRINT 是为了避免递归
    // 类型（如 `Vec<Tree>`）在计算指纹时无限展开。
    let fingerprint_fields = encoded.iter().map(|field| {
        let ty = &field.ty;
        quote!(<#ty as #krate::Encode>::KIND)
    });

    // 单字段元组结构体（newtype）自动透明；显式 `transparent` 必须恰好一字段。
    let is_transparent =
        attrs.transparent || (kind == FieldsKind::Unnamed && count == 1 && fields.len() == 1);
    if attrs.transparent && count != 1 {
        return Err(syn::Error::new(
            proc_macro2::Span::call_site(),
            "`transparent` requires exactly one encoded field",
        ));
    }

    // `compat` 与其它模式存在语义冲突，先做前置校验，尽早给出清晰错误。
    if attrs.compat {
        if attrs.packed {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "`compat` and `packed` are mutually exclusive",
            ));
        }
        if is_transparent {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "`compat` cannot be used on a transparent type",
            ));
        }
        // `compat` 依赖「能精确算出 payload 长度」，而 `with` 字段的长度未知。
        if encoded.iter().any(|field| field.with.is_some()) {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "`compat` requires exact field lengths; remove `with` fields",
            ));
        }
    }

    // 指纹 = hash(模块路径::类型名, [字段数, 每个字段的 KIND...])。
    // 把字段数也混进去，这样「删掉一个字段」也能改变指纹。
    let fingerprint = quote!(#krate::fingerprint(
        concat!(module_path!(), "::", #name),
        &[#count as u64, #(#fingerprint_fields),*],
    ));
    let kind = quote!(#krate::fingerprint_init(concat!(module_path!(), "::", #name)));

    // 透明类型：完全委托给唯一字段，连指纹都直接用字段的 KIND，
    // 从而与「裸字段」在 schema 层面等价。
    if is_transparent {
        let field = encoded[0];
        let access = field.bound_access();
        let ty = &field.ty;
        return Ok(EncodeParts {
            fingerprint,
            kind: quote!(<#ty as #krate::Encode>::KIND),
            encoded_len: quote!(#krate::Encode::encoded_len(#access)),
            encode: quote!(#krate::Encode::encode(#access, __e)),
        });
    }

    // 头部长度：非 packed 时是 2 字节字段数，packed 时没有头部。
    let base = if attrs.packed { 0usize } else { 2usize };

    // 每个字段的写入语句：sort 优先（无序遍历容器）、其次 with、最后默认路径。
    let writes = encoded.iter().map(|field| {
        let access = field.bound_access();
        if field.sort {
            quote!(#krate::SortedEncode::encode_sorted(#access, __e)?;)
        } else {
            match &field.with {
                Some(with) => quote!(#with::encode(#access, __e)?;),
                None => quote!(#krate::Encode::encode(#access, __e)?;),
            }
        }
    });

    // 只要有一个 `with` 字段，长度就无法预计算，`encoded_len` 返回 None。
    let has_custom = encoded.iter().any(|field| field.with.is_some());
    let plain_encoded_len = if has_custom {
        quote!(::core::option::Option::None)
    } else {
        let lens = encoded.iter().map(|field| {
            let access = field.bound_access();
            quote!(__len = __len.checked_add(#krate::Encode::encoded_len(#access)?)?;)
        });
        if attrs.packed {
            quote!({
                let mut __len = 0usize;
                #(#lens)*
                ::core::option::Option::Some(__len)
            })
        } else {
            quote!({
                let mut __len = #base;
                #(#lens)*
                ::core::option::Option::Some(__len)
            })
        }
    };

    // `compat` 模式：头部变成 `u16(字段数) + varint(payload 长度)`，
    // 长度让旧版本解码器可以跳过它不认识的尾部字段。
    if attrs.compat {
        let payload_lens: Vec<TokenStream2> = encoded
            .iter()
            .map(|field| {
                let access = field.bound_access();
                quote!(__p = #krate::optional_add(__p, #krate::Encode::encoded_len(#access));)
            })
            .collect();

        let encoded_len = quote!({
            let mut __p = ::core::option::Option::Some(0usize);
            #(#payload_lens)*
            match __p {
                ::core::option::Option::Some(__p) => ::core::option::Option::Some(
                    2 + #krate::varint_len(__p as u64) + __p,
                ),
                ::core::option::Option::None => ::core::option::Option::None,
            }
        });

        let encode = quote!({
            let mut __p = ::core::option::Option::Some(0usize);
            #(#payload_lens)*
            let __p = match __p {
                ::core::option::Option::Some(__p) => __p,
                ::core::option::Option::None => {
                    // 长度未知就无法写出 compat 头部，只能拒绝编码。
                    return ::core::result::Result::Err(#krate::Error::new(
                        #krate::ErrorKind::Unsupported(
                            "compat requires exact field lengths",
                        ),
                    ));
                }
            };
            __e.write_field_count(#count)?;
            __e.write_varint(__p as u64)?;
            #(#writes)*
            ::core::result::Result::Ok(())
        });

        return Ok(EncodeParts {
            fingerprint,
            kind,
            encoded_len,
            encode,
        });
    }

    // 普通路径：packed 时不写字段数，否则先写 `u16` 字段数。
    let count_write = if attrs.packed {
        quote!()
    } else {
        quote!(__e.write_field_count(#count)?;)
    };

    Ok(EncodeParts {
        fingerprint,
        kind,
        encoded_len: plain_encoded_len,
        encode: quote!({
            #count_write
            #(#writes)*
            ::core::result::Result::Ok(())
        }),
    })
}

/// 为枚举生成编码实现。
///
/// 每个变体生成一个 match 分支：写 `varint(tag)`，再按 `packed` 与否写字段数，
/// 最后写各字段。单元变体只写 tag（没有字段数头），这是解码端必须一致遵守的
/// 约定。
///
/// # 参数
///
/// * `variants` —— 变体列表；
/// * `attrs` —— 容器属性；
/// * `krate` —— crate 路径；
/// * `name` —— 类型名。
///
/// # 返回
///
/// [`EncodeParts`]。
fn enum_encode_parts(
    variants: &Punctuated<Variant, Token![,]>,
    attrs: &ContainerAttrs,
    krate: &Path,
    name: &str,
) -> syn::Result<EncodeParts> {
    let mut fingerprint_items = Vec::new();
    let mut encode_arms = Vec::new();
    let mut len_arms = Vec::new();
    let variant_count = variants.len();
    // 指纹里先放变体总数，使「新增变体」也能改变指纹。
    fingerprint_items.push(quote!(#variant_count as u64));

    for (index, variant) in variants.iter().enumerate() {
        let vattrs = parse_variant_attrs(&variant.attrs)?;
        // 未显式指定 tag 时按声明顺序取 0, 1, 2, ...
        let tag = vattrs.tag.unwrap_or(index as u64);
        let (fields, kind) = collect_fields(&variant.fields)?;
        let count = encoded_count(&fields);
        let vident = &variant.ident;

        // 指纹顺序：变体 tag 后紧跟该变体各字段的 KIND，按声明顺序拼接。
        fingerprint_items.push(quote!(#tag));
        for field in fields.iter().filter(|field| !field.skip) {
            let ty = &field.ty;
            fingerprint_items.push(quote!(<#ty as #krate::Encode>::KIND));
        }

        // 无字段变体：只写 tag，不写字段数。
        if count == 0 {
            encode_arms.push(quote!(Self::#vident => {
                __e.write_tag(#tag)?;
            }));
            len_arms.push(quote!(Self::#vident => ::core::option::Option::Some(
                #krate::varint_len(#tag)
            )));
            continue;
        }

        // 绑定名：具名字段沿用字段名；元组字段生成 `__f0`, `__f1`……，
        // 避免与用户字段名或宏内临时变量冲突。
        let bindings: Vec<TokenStream2> = fields
            .iter()
            .enumerate()
            .map(|(i, field)| match &field.ident {
                Some(ident) => quote!(#ident),
                None => {
                    let ident = Ident::new(&format!("__f{}", i), proc_macro2::Span::call_site());
                    quote!(#ident)
                }
            })
            .collect();

        let pattern = if kind == FieldsKind::Named {
            quote!(Self::#vident { #(#bindings),* })
        } else {
            quote!(Self::#vident(#(#bindings),*))
        };

        // 写入语句：跳过 skip 字段；sort 与 with 的处理与结构体一致。
        let writes = fields
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.skip)
            .map(|(i, field)| {
                let binding = &bindings[i];
                if field.sort {
                    quote!(#krate::SortedEncode::encode_sorted(#binding, __e)?;)
                } else {
                    match &field.with {
                        Some(with) => quote!(#with::encode(#binding, __e)?;),
                        None => quote!(#krate::Encode::encode(#binding, __e)?;),
                    }
                }
            });

        let count_write = if attrs.packed {
            quote!()
        } else {
            quote!(__e.write_field_count(#count)?;)
        };

        encode_arms.push(quote!(#pattern => {
            __e.write_tag(#tag)?;
            #count_write
            #(#writes)*
        }));

        // 长度计算：有 `with` 字段则整体未知，否则累加 tag + 头部 + 各字段。
        let has_custom = fields.iter().any(|field| field.with.is_some());
        if has_custom {
            len_arms.push(quote!(#pattern => ::core::option::Option::None));
        } else {
            let lens = fields
                .iter()
                .enumerate()
                .filter(|(_, f)| !f.skip)
                .map(|(i, _)| {
                    let binding = &bindings[i];
                    quote!(__len = __len.checked_add(#krate::Encode::encoded_len(#binding)?)?;)
                });
            let base = if attrs.packed { 0usize } else { 2usize };
            len_arms.push(quote!(#pattern => {
                let mut __len = #krate::varint_len(#tag) + #base;
                #(#lens)*
                ::core::option::Option::Some(__len)
            }));
        }
    }

    Ok(EncodeParts {
        fingerprint: quote!(#krate::fingerprint(
            concat!(module_path!(), "::", #name),
            &[#(#fingerprint_items),*],
        )),
        kind: quote!(#krate::fingerprint_init(concat!(module_path!(), "::", #name))),
        encoded_len: quote!(match self {
            #(#len_arms),*
        }),
        encode: quote!({
            match self {
                #(#encode_arms),*
            }
            ::core::result::Result::Ok(())
        }),
    })
}

/// `#[derive(Encode)]` 的完整展开。
///
/// 流程：解析容器属性 → 解析 crate 路径 → 生成泛型 → 按结构体 / 枚举生成
/// 主体 → 拼装 `impl`。联合体（union）与 `compat` 用在枚举上都会报错。
///
/// # 参数
///
/// * `input` —— 被派生的类型定义。
///
/// # 返回
///
/// 生成的 `impl Encode` 代码，或编译错误。
fn expand_encode(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let attrs = parse_container_attrs(&input.attrs)?;
    // 默认路径是绝对路径 `::ew_ordpack`，因此调用方无需 `use` 具体模块。
    let krate = attrs
        .krate
        .clone()
        .unwrap_or_else(|| parse_quote!(::ew_ordpack));
    let name = &input.ident;
    let name_str = name.to_string();
    let (impl_generics, where_clause, _) =
        encode_generics(&input.generics, &krate, attrs.bound.clone());
    let ty_generics = type_generics(&input.generics);

    let parts = match &input.data {
        Data::Struct(data) => {
            let (fields, kind) = collect_fields(&data.fields)?;
            struct_encode_parts(&fields, kind, &attrs, &krate, &name_str)?
        }
        Data::Enum(data) => {
            if attrs.compat {
                return Err(syn::Error::new(
                    proc_macro2::Span::call_site(),
                    "`compat` is only supported on structs",
                ));
            }
            enum_encode_parts(&data.variants, &attrs, &krate, &name_str)?
        }
        Data::Union(_) => {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "unions are not supported",
            ))
        }
    };

    let EncodeParts {
        fingerprint,
        kind,
        encoded_len,
        encode,
    } = parts;

    Ok(quote! {
        // `automatically_derived` 让 lint / 覆盖率工具知道这段代码来自宏。
        #[automatically_derived]
        impl #impl_generics #krate::Encode for #name #ty_generics #where_clause {
            const FINGERPRINT: u64 = #fingerprint;
            const KIND: u64 = #kind;

            #[inline]
            fn encoded_len(&self) -> ::core::option::Option<usize> {
                #encoded_len
            }

            // `encode` 走内联：字段访问与外层调用点在同一个代码块里，
            // 不内联会多一次函数调用开销。
            #[inline(always)]
            #[allow(unused_variables)]
            fn encode<__W: #krate::Writer>(
                &self,
                __e: &mut #krate::Encoder<__W>,
            ) -> ::core::result::Result<(), #krate::Error> {
                #encode
            }
        }
    })
}

// ---------------------------------------------------------------------------
// 解码展开
// ---------------------------------------------------------------------------

// 解码展开比编码多一层「字段可能不存在」的复杂度，因此这里单独说明生成代码的
// 形状。以 `struct S { a: u8, b: String }` 为例，生成的主体是：
//
// ```text
// let __n = __d.read_field_count()?;      // 2 字节字段数
// if __n == 2 {
//     let a = <u8 as Decode>::decode(__d)?;
//     let b = <String as Decode>::decode(__d)?;
//     Ok(S { a, b })
// } else {
//     if __n > 2 { return Err(FieldCount { got: __n, expected: 2 }); }
//     let a = if __n > 0 { <u8 as Decode>::decode(__d)? } else { default };
//     let b = if __n > 1 { <String as Decode>::decode(__d)? } else { missing("b") };
//     Ok(S { a, b })
// }
// ```
//
// 三个值得注意的点：
//
// * `wire_index` 是**跳过字段之后**的序号，因此 `skip` 字段既不消费字节，也
//   不会让后面的字段序号错位。
// * 慢路径优先「解出已存在的字段」，因此旧数据的字段顺序必须与新类型的前缀
//   一致——这是「只能尾部追加字段」这条兼容规则的来源。
// * `compat` 模式额外读一个 `varint(payload_len)`，并在最后强制
//   `position() == end`：既防止「声明的长度小于实际内容」（错位读），也防止
//   「声明的长度大于实际内容」（漏读）。

/// 为结构体生成解码实现。
///
/// 三种模式：
/// * **透明**：只解码唯一字段；
/// * **packed**：无字段数头，直接顺序解码；
/// * **普通 / compat**：先读字段数，字段数相等走快路径，否则走「逐字段判断存在性」
///   的慢路径（缺失字段取默认值或报错）。
///
/// # 参数
///
/// * `fields` —— 字段信息；
/// * `kind` —— 字段形态；
/// * `attrs` —— 容器属性；
/// * `krate` —— crate 路径。
///
/// # 返回
///
/// `decode` 函数体，或属性组合非法时的编译错误。
fn struct_decode_parts(
    fields: &[FieldInfo],
    kind: FieldsKind,
    attrs: &ContainerAttrs,
    krate: &Path,
) -> syn::Result<TokenStream2> {
    let count = encoded_count(fields);
    let encoded: Vec<&FieldInfo> = fields.iter().filter(|field| !field.skip).collect();
    let is_transparent =
        attrs.transparent || (kind == FieldsKind::Unnamed && count == 1 && fields.len() == 1);

    if is_transparent {
        if count != 1 {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "`transparent` requires exactly one encoded field",
            ));
        }
        let field = encoded[0];
        let ty = &field.ty;
        let ctor = ctor_for(fields, kind);
        let binding = binding_for(field);
        return Ok(quote!({
            let #binding = <#ty as #krate::Decode<'__de>>::decode(__d)?;
            ::core::result::Result::Ok(#ctor)
        }));
    }

    let ctor = ctor_for(fields, kind);

    // 快路径：字段数恰好相等，每个字段直接解码，无需逐字段存在性检查。
    // 被 skip 的字段仍要初始化，否则结构体字面量不完整（编译不过）。
    let mut fast = Vec::new();
    for field in fields.iter().filter(|field| field.skip) {
        let binding = binding_for(field);
        let default = default_expr(field, krate)?;
        fast.push(quote!(let #binding = #default;));
    }
    for field in &encoded {
        let binding = binding_for(field);
        let ty = &field.ty;
        let expr = match &field.with {
            Some(with) => quote!(#with::decode(__d)?),
            None => quote!(<#ty as #krate::Decode<'__de>>::decode(__d)?),
        };
        fast.push(quote!(let #binding = #expr;));
    }

    // packed 没有字段数头，因此只能走「全部字段都必然存在」的快路径。
    if attrs.packed {
        return Ok(quote!({
            #(#fast)*
            ::core::result::Result::Ok(#ctor)
        }));
    }

    // 慢路径：线上字段数少于当前类型。`__n > wire_index` 表示该字段存在。
    let mut slow = Vec::new();
    slow.push(quote! {
        if __n > #count {
            return ::core::result::Result::Err(__d.err(
                #krate::ErrorKind::FieldCount { got: __n, expected: #count }
            ));
        }
    });

    for field in fields {
        let binding = binding_for(field);
        let ty = &field.ty;
        if field.skip {
            let default = default_expr(field, krate)?;
            slow.push(quote! {
                let #binding = #default;
            });
            continue;
        }
        let wire_index = field.wire_index;
        let name = &field.name;
        // 缺失时的行为：有 default 就取默认值，否则报 MissingField（带诊断名）。
        let fallback = match &field.default {
            Some(_) => default_expr(field, krate)?,
            None => quote!(return ::core::result::Result::Err(__d.missing(#name))),
        };
        match &field.with {
            Some(with) => {
                slow.push(quote! {
                    let #binding = if __n > #wire_index {
                        #with::decode(__d)?
                    } else {
                        #fallback
                    };
                });
            }
            None => {
                slow.push(quote! {
                    let #binding = if __n > #wire_index {
                        <#ty as #krate::Decode<'__de>>::decode(__d)?
                    } else {
                        #fallback
                    };
                });
            }
        }
    }

    // `compat` 模式：读完字段数与 payload 长度后，必须精确落在 `__end` 上。
    // 三种情况：
    // * 字段数相等：直接解码；
    // * 字段数更少（旧数据）：逐字段取默认值；
    // * 字段数更多（新数据）：解码自己认识的字段，然后把多出来的尾部跳过。
    if attrs.compat {
        return Ok(quote!({
            let __n = __d.read_field_count()?;
            let __len = __d.read_len()?;
            // 长度超出剩余输入，说明数据被截断。
            if __len > __d.remaining() {
                return ::core::result::Result::Err(__d.err(#krate::ErrorKind::UnexpectedEof));
            }
            let __end = match __d.position().checked_add(__len) {
                ::core::option::Option::Some(end) => end,
                ::core::option::Option::None => {
                    return ::core::result::Result::Err(
                        __d.err(#krate::ErrorKind::LengthOverflow),
                    );
                }
            };
            let __value = if __n == #count {
                #(#fast)*
                #ctor
            } else if __n < #count {
                #(#slow)*
                #ctor
            } else {
                // 新版本追加了字段：解完已知字段后跳过未知尾部。
                #(#fast)*
                let __value = #ctor;
                let __pos = __d.position();
                if __pos > __end {
                    return ::core::result::Result::Err(
                        __d.err(#krate::ErrorKind::Custom("compat payload overflow")),
                    );
                }
                __d.skip(__end - __pos)?;
                __value
            };
            // 无论走哪条分支，最终位置必须与声明的 payload 长度完全一致，
            // 否则说明头部长度与实际内容不匹配（数据损坏）。
            if __d.position() != __end {
                return ::core::result::Result::Err(
                    __d.err(#krate::ErrorKind::Custom("compat length mismatch")),
                );
            }
            ::core::result::Result::Ok(__value)
        }));
    }

    Ok(quote!({
        let __n = __d.read_field_count()?;
        if __n == #count {
            #(#fast)*
            ::core::result::Result::Ok(#ctor)
        } else {
            #(#slow)*
            ::core::result::Result::Ok(#ctor)
        }
    }))
}

/// 为枚举生成解码实现。
///
/// 先读 `varint(tag)`，再按 tag 匹配；未知 tag 返回
/// [`ew_ordpack::ErrorKind::InvalidVariant`]。单元变体不读字段数（与编码端一致），
/// 其余变体先读 `u16` 字段数，再按「字段是否存在」逐字段解码。
///
/// # 参数
///
/// * `variants` —— 变体列表；
/// * `attrs` —— 容器属性；
/// * `krate` —— crate 路径。
///
/// # 返回
///
/// `decode` 函数体。
fn enum_decode_parts(
    variants: &Punctuated<Variant, Token![,]>,
    attrs: &ContainerAttrs,
    krate: &Path,
) -> syn::Result<TokenStream2> {
    let mut arms = Vec::new();
    let variant_count = variants.len();

    for (index, variant) in variants.iter().enumerate() {
        let vattrs = parse_variant_attrs(&variant.attrs)?;
        let tag = vattrs.tag.unwrap_or(index as u64);
        let (fields, kind) = collect_fields(&variant.fields)?;
        let count = encoded_count(&fields);
        let vident = &variant.ident;

        // 单元变体：只有 tag，没有任何字段。
        if count == 0 {
            arms.push(quote!(#tag => ::core::result::Result::Ok(Self::#vident)));
            continue;
        }

        let mut statements = Vec::new();
        // packed 模式没有字段数头，所有字段都必然按顺序出现。
        if !attrs.packed {
            statements.push(quote! {
                let __n = __d.read_field_count()?;
                if __n > #count {
                    return ::core::result::Result::Err(__d.err(
                        #krate::ErrorKind::FieldCount { got: __n, expected: #count }
                    ));
                }
            });
        }

        for field in &fields {
            let binding = binding_for(field);
            let ty = &field.ty;
            if field.skip {
                let default = default_expr(field, krate)?;
                statements.push(quote! { let #binding = #default; });
                continue;
            }
            let wire_index = field.wire_index;
            let name = &field.name;
            let fallback = match &field.default {
                Some(_) => default_expr(field, krate)?,
                None => quote!(return ::core::result::Result::Err(__d.missing(#name))),
            };
            let expr = if attrs.packed {
                quote!(<#ty as #krate::Decode<'__de>>::decode(__d)?)
            } else {
                quote! {
                    if __n > #wire_index {
                        <#ty as #krate::Decode<'__de>>::decode(__d)?
                    } else {
                        #fallback
                    }
                }
            };
            statements.push(quote! { let #binding = #expr; });
        }

        let bindings: Vec<TokenStream2> = fields.iter().map(binding_for).collect();
        let ctor = match kind {
            FieldsKind::Named => quote!(Self::#vident { #(#bindings),* }),
            FieldsKind::Unnamed => quote!(Self::#vident(#(#bindings),*)),
            FieldsKind::Unit => quote!(Self::#vident),
        };
        arms.push(quote!(#tag => {
            #(#statements)*
            ::core::result::Result::Ok(#ctor)
        }));
    }

    // `variants` 既用于错误信息（合法 tag 的个数），也让越界 tag 有明确提示。
    let tag_lit = variant_count;
    Ok(quote!({
        let __tag = __d.read_tag()?;
        match __tag {
            #(#arms,)*
            _ => ::core::result::Result::Err(__d.err(
                #krate::ErrorKind::InvalidVariant {
                    got: __tag,
                    variants: #tag_lit as u64,
                }
            )),
        }
    }))
}

/// 生成字段的局部变量名。
///
/// 具名字段直接用字段名；元组字段用 `__f{index}`（双下划线前缀避免与用户
/// 变量冲突）。编码与解码两个方向必须用同一套命名，否则变量对不上。
fn binding_for(field: &FieldInfo) -> TokenStream2 {
    match &field.ident {
        Some(ident) => quote!(#ident),
        None => {
            let ident = Ident::new(
                &format!("__f{}", field.index),
                proc_macro2::Span::call_site(),
            );
            quote!(#ident)
        }
    }
}

/// 生成构造自身值的表达式。
///
/// 字段顺序严格按声明顺序（而不是线上顺序）：线上顺序与声明顺序一致是本格式的
/// 前提，因此按声明顺序写即可。
fn ctor_for(fields: &[FieldInfo], kind: FieldsKind) -> TokenStream2 {
    let bindings: Vec<TokenStream2> = fields.iter().map(binding_for).collect();
    match kind {
        FieldsKind::Named => quote!(Self { #(#bindings),* }),
        FieldsKind::Unnamed => quote!(Self(#(#bindings),*)),
        FieldsKind::Unit => quote!(Self),
    }
}

/// 生成「字段缺失时」的默认值表达式。
///
/// `#[ordpack(default = "path")]` 生成 `path()`；`#[ordpack(default)]`（或无
/// 属性但被 `skip`）生成 `<T as Default>::default()`。后者要求字段类型实现
/// `Default`，否则在此处产生编译错误（错误位置指向字段类型）。
fn default_expr(field: &FieldInfo, _krate: &Path) -> syn::Result<TokenStream2> {
    let ty = &field.ty;
    Ok(match &field.default {
        Some(DefaultKind::Path(path)) => quote!(#path()),
        _ => quote!(<#ty as ::core::default::Default>::default()),
    })
}

/// `#[derive(Decode)]` 的完整展开。
///
/// 与编码端对称：解析属性、生成泛型（含 `'__de`）、按结构体 / 枚举生成主体，
/// 最后拼装 `impl Decode<'__de>`。
///
/// # 参数
///
/// * `input` —— 被派生的类型定义。
///
/// # 返回
///
/// 生成的 `impl` 代码，或编译错误。
fn expand_decode(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let attrs = parse_container_attrs(&input.attrs)?;
    let krate = attrs
        .krate
        .clone()
        .unwrap_or_else(|| parse_quote!(::ew_ordpack));
    let name = &input.ident;
    let (impl_generics, where_clause, _) =
        decode_generics(&input.generics, &krate, attrs.bound.clone());
    let ty_generics = type_generics(&input.generics);

    let body = match &input.data {
        Data::Struct(data) => {
            let (fields, kind) = collect_fields(&data.fields)?;
            struct_decode_parts(&fields, kind, &attrs, &krate)?
        }
        Data::Enum(data) => {
            // `compat` 需要长度前缀来跳过尾部，而枚举的变体载荷不支持该机制。
            if attrs.compat {
                return Err(syn::Error::new(
                    proc_macro2::Span::call_site(),
                    "`compat` is only supported on structs",
                ));
            }
            enum_decode_parts(&data.variants, &attrs, &krate)?
        }
        Data::Union(_) => {
            return Err(syn::Error::new(
                proc_macro2::Span::call_site(),
                "unions are not supported",
            ))
        }
    };

    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics #krate::Decode<'__de> for #name #ty_generics #where_clause {
            // `decode` 是泛型静态方法，跨 crate 内联收益明显（解码是热路径）。
            #[inline(always)]
            #[allow(unused_variables)]
            fn decode<__R: #krate::Reader<'__de>>(
                __d: &mut #krate::Decoder<'__de, __R>,
            ) -> ::core::result::Result<Self, #krate::Error> {
                #body
            }
        }
    })
}

// ---------------------------------------------------------------------------
// 宏入口
// ---------------------------------------------------------------------------

/// 为类型派生 [`Encode`](https://docs.rs/ew-ordpack/latest/ew_ordpack/trait.Encode.html)。
///
/// 支持的容器属性：`crate`、`transparent`、`packed`、`compat`、`bound`、`rename`；
/// 字段属性：`skip`、`default`、`with`、`rename`、`sort`；变体属性：`tag`、`rename`。
#[proc_macro_derive(Encode, attributes(ordpack))]
pub fn derive_encode(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    // 解析失败时把 syn 的错误转成 `compile_error!`，让错误定位到用户代码。
    expand_encode(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// 为类型派生 [`Decode`](https://docs.rs/ew-ordpack/latest/ew_ordpack/trait.Decode.html)。
///
/// 属性集合与 `Encode` 相同；解码端会额外生成 `'__de` 生命周期约束，
/// 因此带借用字段的类型要求输入数据活得更久。
#[proc_macro_derive(Decode, attributes(ordpack))]
pub fn derive_decode(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand_decode(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
