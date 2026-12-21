//! 用 demo 目录做端到端断言：提取、流转解析、合规检查。
//!
//! # 测试夹具
//! - `ew_types/demo`：完全符合规范的领域模型（订单 + 用户），用于验证"该提取的都提取到了"；
//! - `ew_types/demo/bad`：故意不合规的样本，用于验证检查器"该报的都报了"。
//!
//! 两套夹具都按真实 crate 的布局放在 `demo/src/`，因此测试同时覆盖了目录发现、
//! 模块路径推导与 `mod.rs` 处理。所有断言只依赖夹具内容，不依赖运行环境。
//!
//! # 不变量
//! - 每个测试都从 `extract_all` 重新提取，测试之间不共享可变状态。
//! - 断言里出现的数量（字段数、变体数、边数）与夹具源码一一对应；
//!   改夹具就必须同步改断言，这是有意为之的耦合。
//!
//! # 断言策略
//! - 正向用例（`demo`）与负向用例（`demo/bad`）成对出现：
//!   只证明"合规能通过"不够，还要证明"不合规会被抓住"。
//! - 断言尽量落在具体字段而不是整段字符串，这样失败信息能直接指出是哪条规则变了；
//!   需要整段比较时用 `{:?}` 打印违规清单，避免只看到"期望 0 实际 3"。
//! - 渲染测试只验证关键片段（键名、分隔符、中文标签），不锁定完整输出，
//!   这样排版微调不会误伤测试，而契约变化仍会被发现。

use std::path::PathBuf;

use ew_types::api::{self, Format};
use ew_types::check::check;
use ew_types::extract::extract_all;

/// 合规夹具的根目录。
///
/// # 返回
/// `CARGO_MANIFEST_DIR/demo` 的绝对路径。
///
/// # 说明
/// 用 `CARGO_MANIFEST_DIR` 而不是相对路径，保证 `cargo test` 从任意工作目录
/// 启动都能找到夹具。
fn demo_root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/demo"))
}

/// 不合规夹具的根目录。
///
/// # 返回
/// `CARGO_MANIFEST_DIR/demo/bad` 的绝对路径。
///
/// # 说明
/// 该目录下没有 `src/` 之外的内容，`bad.rs` 是唯一的源文件，
/// 用来触发 `TY-01` / `FD-01` / `FD-02` / `EN-01` / `EN-02`。
fn bad_root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/demo/bad"))
}

/// 结构体的字段元数据应被完整解析。
///
/// 覆盖点：模块路径推导、字段数量、不变量提取，以及"单位 / 范围 / 精度 / 默认值"
/// 四类注释段各自的落点。
#[test]
fn extracts_struct_with_field_metadata() {
    let r = extract_all(&demo_root());
    // 夹具是合法 Rust，不应有任何读取或语法错误。
    assert!(r.errors.is_empty(), "解析不应有错误：{:?}", r.errors);

    let order = r
        .cards
        .iter()
        .find(|c| c.name == "Order")
        .expect("应有 Order");

    // 结构体类别与模块路径来自文件位置 `demo/src/domain/order.rs`。
    assert_eq!(order.kind, "struct");
    assert_eq!(order.path, "domain::order");
    // 六个字段：id / buyer / items / status / total / created_at。
    assert_eq!(order.fields.len(), 6);
    // `# 不变量` 段的第一条含"非空"字样。
    assert!(order.invariants.iter().any(|i| i.contains("非空")));

    // total 字段覆盖"五段齐全"的正例：单位、范围、精度都有值，missing 为空。
    let total = order.fields.iter().find(|f| f.name == "total").unwrap();
    assert_eq!(total.ty, "Money");
    assert_eq!(total.unit.as_deref(), Some("分"));
    assert_eq!(total.range.as_deref(), Some("≥ 1"));
    assert_eq!(total.precision.as_deref(), Some("两位小数"));
    assert!(total.missing.is_empty());

    // status 字段验证默认值段的解析。
    let status = order.fields.iter().find(|f| f.name == "status").unwrap();
    assert_eq!(status.default.as_deref(), Some("Pending"));

    // created_at 的单位写成 UTC，而非中文单位，验证单位段原样保留。
    let created = order
        .fields
        .iter()
        .find(|f| f.name == "created_at")
        .unwrap();
    assert_eq!(created.unit.as_deref(), Some("UTC"));
}

/// 构造入口应被识别，并从 `# 错误` 段取到校验清单。
///
/// 覆盖点：`impl` 块里 `try_new` 的识别、`Self` 替换成真实类型名、错误列表收集。
#[test]
fn extracts_ctor_and_checks() {
    let r = extract_all(&demo_root());
    let order = r.cards.iter().find(|c| c.name == "Order").unwrap();
    let ctor = order.ctor.as_ref().expect("应识别到 try_new");
    assert_eq!(ctor.name, "try_new");
    // 签名只保留参数名与返回类型，`Self` 应已被替换为 `Order`。
    assert!(
        ctor.sig.contains("Result<Order, OrderError>"),
        "sig = {}",
        ctor.sig
    );
    // `# 错误` 段有两条：空明细与币种不一致。
    assert!(
        ctor.checks.len() >= 2,
        "应取到 # 错误 段：{:?}",
        ctor.checks
    );
}

/// 两种流转写法都应解析成边。
///
/// - `OrderStatus` 用 `- From -> To：触发` 的列表写法，应得 3 条边；
/// - `Role` 用 `A ──触发──▶ B` 的链式写法，应得 2 条边。
#[test]
fn parses_transitions_in_both_forms() {
    let r = extract_all(&demo_root());

    let status = r.cards.iter().find(|c| c.name == "OrderStatus").unwrap();
    assert_eq!(status.transitions.len(), 3, "bullet 形式应解析出 3 条边");
    assert!(status
        .transitions
        .iter()
        .any(|t| t.from == "Pending" && t.to == "Paid" && t.via == "支付成功"));

    // 链式写法按相邻节点切边，顺序与源码一致。
    let role = r.cards.iter().find(|c| c.name == "Role").unwrap();
    assert_eq!(role.transitions.len(), 2, "链式图应解析出 2 条边");
    assert_eq!(role.transitions[0].from, "Guest");
    assert_eq!(role.transitions[0].to, "Member");
    assert_eq!(role.transitions[1].to, "Verified");
}

/// 泛型枚举的泛型参数与载荷字段应被提取。
///
/// 覆盖点：`Load<T>` 的泛型名、5 个变体、`Ready` 的 `Vec<T>` 载荷。
#[test]
fn handles_generic_enum_with_payload() {
    let r = extract_all(&demo_root());
    let load = r.cards.iter().find(|c| c.name == "Load").unwrap();
    assert_eq!(load.generics, vec!["T".to_string()]);
    // 五个变体：Idle / Loading / Ready / Empty / Failed。
    assert_eq!(load.variants.len(), 5);
    let ready = load.variants.iter().find(|v| v.name == "Ready").unwrap();
    assert_eq!(ready.payload.len(), 1);
    assert_eq!(ready.payload[0].ty, "Vec<T>");
}

/// newtype（单字段元组结构体）应被识别为独立类别。
///
/// 覆盖点：`OrderId(String)` 的 kind 为 `newtype`，内层字段名为 `0`，类型为 `String`。
#[test]
fn detects_newtype() {
    let r = extract_all(&demo_root());
    let id = r.cards.iter().find(|c| c.name == "OrderId").unwrap();
    // newtype 与单字段结构体的区别就在 kind 上：前者强调"带标签的标量"。
    assert_eq!(id.kind, "newtype");
    assert_eq!(id.fields.len(), 1);
    assert_eq!(id.fields[0].ty, "String");
}

/// 分支流转、带载荷变体与类型别名应被正确建模。
///
/// 覆盖点：`PaymentState` 的分叉边、`Failed` 变体两个载荷字段的注释解析、
/// `OrderResult<T>` 别名的合成 `target` 字段，以及"别名不触发 FD-01"。
#[test]
fn parses_branch_transitions_and_alias() {
    let r = extract_all(&demo_root());

    let state = r
        .cards
        .iter()
        .find(|c| c.name == "PaymentState")
        .expect("应有 PaymentState");
    assert_eq!(state.kind, "enum");
    assert_eq!(state.transitions.len(), 4);
    // Created 有两条出边，验证"分支"而不是"直链"。
    assert_eq!(
        state
            .transitions
            .iter()
            .filter(|t| t.from == "Created")
            .count(),
        2,
        "Created 应有两条出边：Authorized 与 Failed"
    );
    assert!(state
        .transitions
        .iter()
        .any(|t| t.from == "Created" && t.to == "Failed"));

    // Failed 的载荷：reason 与 retryable 各带一段注释。
    let failed = state
        .variants
        .iter()
        .find(|v| v.name == "Failed")
        .expect("应有 Failed 变体");
    assert_eq!(failed.payload.len(), 2);
    let reason = &failed.payload[0];
    // reason 注释里单位写成 `—`：已声明但无值，应解析成 None 且不进 missing。
    assert_eq!(reason.unit, None);
    assert_eq!(reason.range.as_deref(), Some("[1, 200] 字符"));
    // `默认值：无` 是字面值"无"，不是 None。
    assert_eq!(reason.default.as_deref(), Some("无"));
    assert!(reason.missing.is_empty());
    assert!(!reason.nullable);

    let retryable = &failed.payload[1];
    assert_eq!(retryable.default.as_deref(), Some("false"));
    // 范围段写 `—`，解析为 None。
    assert_eq!(retryable.range, None);
    assert!(!retryable.nullable);

    // 类型别名：kind 为 alias，泛型 T 保留，合成字段名为 target。
    let alias = r
        .cards
        .iter()
        .find(|c| c.name == "OrderResult")
        .expect("应有 OrderResult 别名");
    assert_eq!(alias.kind, "alias");
    assert_eq!(alias.generics, vec!["T".to_string()]);
    assert_eq!(alias.fields.len(), 1);
    assert_eq!(alias.fields[0].name, "target");
    assert_eq!(alias.fields[0].ty, "Result<T, OrderError>");

    // 别名与 newtype 的内层字段没有独立注释，不应被报 FD-01。
    let report = check(&r.cards);
    assert_eq!(
        report.errors(),
        0,
        "别名不应触发 FD-01，实际违规：{:?}",
        report
            .violations
            .iter()
            .map(|v| format!("{} {} {}", v.rule, v.target, v.message))
            .collect::<Vec<_>>()
    );
}

/// 合规夹具应零错误。
///
/// 这是检查器的"不应误报"基线：任何规则收紧都必须先让 demo 继续保持 0 错误。
#[test]
fn compliant_demo_has_no_errors() {
    let r = extract_all(&demo_root());
    let report = check(&r.cards);
    // 只断言 errors：警告（EN-02）不代表不合规，不应阻断 CI。
    assert_eq!(
        report.errors(),
        0,
        "demo 应完全合规，实际违规：{:?}",
        report
            .violations
            .iter()
            .map(|v| format!("{} {} {}", v.rule, v.target, v.message))
            .collect::<Vec<_>>()
    );
}

/// 不合规夹具应触发全部五类规则。
///
/// 这是检查器的"不应漏报"基线：`bad.rs` 里每个瑕疵都对应一条规则。
#[test]
fn non_compliant_tree_is_caught() {
    let r = extract_all(&bad_root());
    let report = check(&r.cards);
    let rules: Vec<&str> = report.violations.iter().map(|v| v.rule).collect();
    // TY-01：NoDocs 没有类型注释。
    assert!(rules.contains(&"TY-01"), "应报类型缺注释");
    // FD-01：Sloppy 的字段 a 没有注释。
    assert!(rules.contains(&"FD-01"), "应报字段缺注释");
    // FD-02：注释存在但缺「单位」段。
    assert!(rules.contains(&"FD-02"), "应报缺单位段");
    // EN-01：BadStatus 的变体没有注释。
    assert!(rules.contains(&"EN-01"), "应报变体缺注释");
    // EN-02：存在 Other 兜底变体（警告级）。
    assert!(rules.contains(&"EN-02"), "应报兜底变体");
}

/// JSON 与紧凑两种渲染都应包含关键信息。
///
/// 覆盖点：JSON 键名（`fields[4].unit`）、`null` 落点、紧凑行的分隔符与中文标签。
#[test]
fn json_and_compact_render() {
    let r = extract_all(&demo_root());
    let order = r.cards.iter().find(|c| c.name == "Order").unwrap();

    let json = api::get(&r.cards, "Order", Format::Json).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).expect("应是合法 JSON");
    assert_eq!(value["name"], "Order");
    // 第 5 个字段（total）的单位是"分"。
    assert_eq!(value["fields"][4]["unit"], "分");
    // 第 1 个字段（id）的单位写成 `—`，应序列化为 null 而不是省略或空串。
    assert!(value["fields"][0]["unit"].is_null());

    let compact = api::get(&r.cards, "Order", Format::Compact).unwrap();
    // 标题行用 `·` 分隔四个定位字段。
    assert!(compact.contains("Order · struct · domain::order"));
    // 字段行用中文标签 `单位:` 而不是裸值，便于人眼扫读。
    assert!(compact.contains("单位:分"));
    // 紧凑格式不改变卡片内容，字段数应与标记格式一致。
    assert_eq!(order.fields.len(), 6);
}

/// 反查应列出所有引用方，且不把定义自身算进去。
///
/// 覆盖点：`Order.total`、`LineItem.price` 都引用 `Money`。
#[test]
fn refs_finds_referencing_types() {
    let r = extract_all(&demo_root());
    let text = api::refs(&r.cards, "Money");
    // `referencedBy` 每项结构固定为 from / path / field / type / src。
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    // 只取引用方名字，忽略字段与出处等附加信息。
    let names: Vec<String> = value["referencedBy"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["from"].as_str().unwrap().to_string())
        .collect();
    assert!(names.iter().any(|n| n == "Order"), "Order 引用了 Money");
    assert!(
        names.iter().any(|n| n == "LineItem"),
        "LineItem 引用了 Money"
    );
}

/// 查不到类型时必须报错，而不是返回"最像"的卡片。
///
/// 这是"绝不猜"原则的回归测试：模糊匹配只用于给出候选，长度为零就应失败。
#[test]
fn unknown_type_returns_error_not_guess() {
    let r = extract_all(&demo_root());
    let err = api::get(&r.cards, "NotExist", Format::Json).unwrap_err();
    // 错误文本必须含"未找到"，调用方与 MCP 客户端都据此判断是"没这个人"还是"别的问题"。
    assert!(err.contains("未找到"));
}
