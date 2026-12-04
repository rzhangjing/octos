//! ew_types 库入口。CLI 与 MCP 共用同一套提取与渲染逻辑。
//!
//! 本库把 Rust 源码里的结构体、枚举与类型别名，转成"类型卡"（[`model::Card`]）：
//! 卡片按字段级别记录含义、单位、范围、默认值、不变量、枚举流转与构造入口，
//! 供大模型直接消费，避免模型凭字段名猜语义。
//!
//! # 模块分层
//! - [`extract`]：语法层。用 `syn` 解析源码，把 `Item` 转成类型卡，不判断合规性。
//! - [`docparse`]：注释层。把 `///` 文本按五段式规范拆成结构化字段，解析不出即"未声明"。
//! - [`model`]：数据层。类型卡及其子结构，字段顺序即 JSON 输出顺序。
//! - [`check`]：规则层。把定义规范变成可执行的 `TY-*` / `FD-*` / `EN-*` 违规清单。
//! - [`render`]：输出层。JSON（默认）与紧凑文本两种渲染。
//! - [`api`]：编排层。把 `ls` / `get` / `search` / `refs` / `check` 组合成纯函数，
//!   CLI（`src/main.rs`）与 MCP 服务共用，保证两条入口行为一致。
//! - [`mcp`]：协议层。stdio + JSON-RPC 2.0 的最小 MCP 服务端，只暴露 tools 能力。
//!
//! # 不变量
//! - 所有能力都是只读的：本库只读源码、只写 stdout，不修改被扫描的项目。
//! - 提取失败不 panic：文件读取或语法错误会进 `ExtractResult::errors`，由调用方决定如何呈现。

// 各模块一律 `pub`：`main.rs` 与集成测试都需要直接引用内部实现。
// 模块顺序按"从下往上"的依赖方向排列，便于阅读。
pub mod api;
pub mod check;
pub mod docparse;
pub mod extract;
pub mod mcp;
pub mod model;
pub mod render;
