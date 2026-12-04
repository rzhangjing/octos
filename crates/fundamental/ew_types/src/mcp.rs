//! 最小 MCP 服务端：stdio + JSON-RPC 2.0，只实现 tools 能力。
//!
//! 每次调用重新扫描，保证模型看到的永远是当前源码。
//!
//! # 协议范围
//! 实现 MCP 2024-11-05 里的最小可用子集：
//! - `initialize`：返回协议版本、`tools` 能力与服务器信息；
//! - `notifications/initialized`：通知，无需回复；
//! - `ping`：健康检查；
//! - `tools/list`：暴露 `ls` / `get` / `search` / `refs` / `check` 五个只读工具；
//! - `tools/call`：执行工具，返回 MCP 内容块。
//!
//! # 传输与容错
//! 一行一条 JSON 消息（`\n` 分隔），读完 stdin 即退出。
//! 空行与无法解析的行直接跳过——stdio 上多一个调试输出不应该让整个服务挂掉；
//! 但带 `id` 的请求一定有回复，哪怕是错误回复，否则客户端会一直等。
//!
//! # 不变量
//! - 服务端不写日志到 stdout（会污染协议流），诊断信息只在启动失败时写 stderr。
//! - 每个 `tools/call` 都重新提取一次源码，绝不缓存：模型必须看到磁盘上的当前状态。

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::api::{self, Format};

/// 以 stdio 方式运行 MCP 服务，直到 stdin 关闭。
///
/// # 参数
/// - `root`：扫描目录，启动时固定，整个会话内不变。
///
/// # 返回
/// 正常读完 stdin 返回 `Ok(())`；读写 stdio 出错时返回 [`io::Error`]。
///
/// # 循环行为
/// - 空白行跳过；
/// - 非法 JSON 行跳过（保持服务存活，方便客户端夹带日志）；
/// - [`handle`] 返回 `None` 表示这是通知，不写任何字节；
/// - 每次写回后立即 flush，避免客户端因缓冲区未刷新而阻塞等待。
pub fn serve(root: PathBuf) -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(resp) = handle(&req, &root) {
            writeln!(stdout, "{}", resp)?;
            stdout.flush()?;
        }
    }
    Ok(())
}

/// 处理单条 JSON-RPC 消息。
///
/// # 参数
/// - `req`：已解析的请求对象。
/// - `root`：扫描目录。
///
/// # 返回
/// - `Some(response)`：需要回复的请求（带 `id`）；
/// - `None`：通知（无 `id`），或本服务主动忽略的通知方法。
///
/// # 错误映射
/// 方法与参数错误用 JSON-RPC 标准码：`-32601` 未知方法、`-32602` 参数非法。
/// 工具执行本身的失败（如找不到类型）不用错误码，而是返回 `isError: true`
/// 的内容块——MCP 约定让模型看到失败文本，而不是让客户端拿到协议错误。
fn handle(req: &Value, root: &Path) -> Option<Value> {
    let method = req.get("method")?.as_str()?;
    let id = req.get("id").cloned();

    // 初始化完成通知：按协议不应回复。
    if matches!(method, "notifications/initialized" | "initialized") {
        return None;
    }

    let outcome: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "ew-types", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => call_tool(req, root),
        other => Err((-32601, format!("未知方法：{}", other))),
    };

    let id = id?; // 通知不需要回复
    Some(match outcome {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message }
        }),
    })
}

/// 执行一次 `tools/call`。
///
/// # 参数
/// - `req`：完整请求，函数内部自行取 `params`。
/// - `root`：扫描目录。
///
/// # 返回
/// - `Ok(Value)`：MCP 工具结果（`content` 数组 + `isError` 标志）；
/// - `Err((code, message))`：协议级错误，如缺参数、未知工具。
///
/// # 参数与默认值
/// - `format` 非法或缺省时回退到 [`Format::Json`]，不报错；
/// - `ls` 的 `module` 可选；其余工具的名字参数缺失才算参数错误。
///
/// # 每次调用都重新提取
/// 这里是唯一访问磁盘的地方。之所以不缓存：MCP 会话可能持续数小时，
/// 模型改完代码后必须能立刻看到新契约，缓存反而会给出过期答案。
fn call_tool(req: &Value, root: &Path) -> Result<Value, (i64, String)> {
    let params = req.get("params").cloned().unwrap_or(json!({}));
    let name = params
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or((-32602, "缺少 tools/call.params.name".to_string()))?;
    let args = params.get("arguments").cloned().unwrap_or(json!({}));

    let extracted = api::load(root);
    let cards = &extracted.cards;
    // 格式参数只在每次调用内有效；非法值静默回退到 JSON。
    let fmt = args
        .get("format")
        .and_then(|v| v.as_str())
        .and_then(Format::parse)
        .unwrap_or(Format::Json);

    let text = match name {
        "ls" => {
            let module = args.get("module").and_then(|v| v.as_str());
            api::ls(cards, module, fmt, &extracted.errors)
        }
        "get" => {
            let n = args
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "get 需要 name".to_string()))?;
            match api::get(cards, n, fmt) {
                Ok(s) => s,
                Err(e) => {
                    // 找不到 / 重名属于"工具执行失败"，交给模型阅读并自行重试，
                    // 而不是升级成 JSON-RPC 错误让客户端中断会话。
                    return Ok(text_result(&e, true));
                }
            }
        }
        "search" => {
            let kw = args
                .get("keyword")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "search 需要 keyword".to_string()))?;
            api::search(cards, kw)
        }
        "refs" => {
            let ty = args
                .get("type")
                .and_then(|v| v.as_str())
                .ok_or((-32602, "refs 需要 type".to_string()))?;
            api::refs(cards, ty)
        }
        // MCP 侧的 check 固定输出 JSON：模型解析结构化报告比读文本更可靠。
        "check" => api::check_cmd(cards, &extracted.errors, true).0,
        other => return Err((-32602, format!("未知工具：{}", other))),
    };

    Ok(text_result(&text, false))
}

/// 构造 MCP 工具结果。
///
/// # 参数
/// - `text`：工具输出文本（JSON 或紧凑格式）。
/// - `is_error`：是否为"执行失败但协议正常"的结果。
///
/// # 返回
/// MCP 约定的内容块：`{"content": [{"type": "text", "text": ...}], "isError": ...}`。
fn text_result(text: &str, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error
    })
}

/// 声明本服务暴露的工具清单。
///
/// # 返回
/// `tools/list` 所需的 JSON 数组。每个工具含 `name` / `description` / `inputSchema`。
///
/// # 描述写法
/// `description` 会原样进模型上下文，因此都写成"什么时候该调它"的动作指令，
/// 并提示重名时用全名——这是减少模型猜错类型的关键信息。
fn tools() -> Value {
    json!([
        {
            "name": "ls",
            "description": "列出可用的类型索引（名字、类别、模块、一句话摘要）。不确定有什么类型时先调这个。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "module": { "type": "string", "description": "只列某个模块，如 domain::order" },
                    "format": { "type": "string", "enum": ["json", "compact"], "default": "json" }
                }
            }
        },
        {
            "name": "get",
            "description": "取单个类型的字段级定义：字段含义、单位、范围、默认值、不变量、构造入口、枚举变体与流转。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "类型名，如 Order；重名时用 domain::order::Order" },
                    "format": { "type": "string", "enum": ["json", "compact"], "default": "json" }
                },
                "required": ["name"]
            }
        },
        {
            "name": "search",
            "description": "按名字、模块或中文摘要模糊搜索类型。",
            "inputSchema": {
                "type": "object",
                "properties": { "keyword": { "type": "string" } },
                "required": ["keyword"]
            }
        },
        {
            "name": "refs",
            "description": "反查：哪些类型的字段或构造器用到了这个类型。改字段前先查影响面。",
            "inputSchema": {
                "type": "object",
                "properties": { "type": { "type": "string" } },
                "required": ["type"]
            }
        },
        {
            "name": "check",
            "description": "检查注释是否合规：缺单位、缺范围、缺默认值、变体缺注释等，返回违规清单。",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}
