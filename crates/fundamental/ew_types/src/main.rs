//! ew-types —— 把 Rust 结构与枚举定义变成大模型可直接消费的类型卡。
//!
//! 这是命令行入口，只做三件事：解析参数、定位项目根目录、把请求分发给 [`api`]
//! 或 [`mcp`]。所有真正的逻辑都在库里，`main` 不再重复实现，便于集成测试直接
//! 调用库函数验证同一行为。
//!
//! # 命令与输出
//! | 命令 | 输出 | 是否可失败 |
//! |------|------|------------|
//! | `ls` | 类型索引（JSON 或紧凑行） | 否 |
//! | `get <NAME>` | 单张完整卡片 | 是：未找到 / 重名 |
//! | `search <KEYWORD>` | 命中列表 JSON | 否（空结果也是成功） |
//! | `refs <TYPE>` | 引用方列表 JSON | 否（无人引用也是成功） |
//! | `check` | 违规清单 | 是：存在错误级违规 |
//! | `schema` | 卡片 JSON Schema | 否 |
//! | `mcp` | stdio 协议流 | 是：stdio 读写失败 |
//!
//! # 退出码约定
//! - `0`：成功（包括"检查通过"与"只打印帮助"）。
//! - `1`：检查发现错误，或 MCP 服务异常退出。
//! - `2`：用法错误（未知命令、缺少参数、扫描目录不存在、类型未找到）。
//!
//! # 不变量
//! - 正常结果写 stdout，诊断信息写 stderr，二者不混流，方便脚本只取 stdout。
//! - 本命令只读源码，不写任何文件。
//! - 帮助信息永远走 stdout 且退出码为 0：`-h` 是查询，不是错误。

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ew_types::api::{self, Format};
use ew_types::mcp;

/// 帮助文本。
///
/// 直接以字面量常量的形式内联，而不是用 clap 之类的框架：本工具参数少、
/// 且需要在 MCP 之外保持零依赖的启动速度，手写解析更直接。
const USAGE: &str = "\
ew-types —— Rust 类型卡工具

用法:
  ew-types [--root DIR] [--format json|compact] <命令> [参数]

命令:
  ls [--module M]     列出类型索引
  get <NAME>          取单个类型卡（字段级定义）
  search <KEYWORD>    按名字 / 模块 / 摘要模糊搜索
  refs <TYPE>         反查谁引用了这个类型
  check [--json]      注释合规检查（CI 用，有错误时退出码 1）
  schema              打印卡片 JSON Schema
  mcp                 以 MCP 服务运行（stdio）

全局选项:
  --root DIR          扫描目录，默认向上查找最近的 Cargo.toml
  --format json|compact  输出格式，默认 json；compact 为省 token 的纯文本
  -h, --help          显示本帮助
";

/// 命令行入口。
///
/// # 返回
/// [`ExitCode`]：见模块文档里的退出码约定。任何路径都不 `panic`，
/// 包括参数缺失、目录不存在、类型名有歧义等用户输入错误。
///
/// # 参数解析
/// 手写单遍扫描，支持 `--root VALUE` 与 `--root=VALUE` 两种写法；
/// 其余非选项参数按出现顺序进 `positional`，第一个是命令，第二个是命令参数。
/// 未知选项不会被拒绝，而是当作位置参数——这让 `--typo` 尽早以"未知命令"报错，
/// 而不是静默忽略。
///
/// # 为什么不用参数解析库
/// 命令集固定且只有六个，手写解析可以精确控制"未知选项当命令"的行为，
/// 也避免为 CLI 引入额外依赖；真正的业务逻辑已全部下沉到 [`api`]，
/// 这里只剩分发。
///
/// # 输出流
/// 结果一律走 stdout，用法/诊断一律走 stderr；因此
/// `ew-types ls | jq .` 这类管道不会被错误信息污染。
fn main() -> ExitCode {
    let mut positional: Vec<String> = Vec::new();
    let mut root: Option<PathBuf> = None;
    let mut format = Format::Json;
    let mut json_out = false;
    let mut module: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            // 需要取下一个参数值的选项：写成 `--root DIR`。
            "--root" => {
                if let Some(v) = args.next() {
                    root = Some(PathBuf::from(v));
                }
            }
            "--format" => {
                if let Some(v) = args.next().and_then(|s| Format::parse(&s)) {
                    format = v;
                }
            }
            // 模块过滤只被 `ls` 使用；其它命令收到 `--module` 也不报错，只是忽略。
            "--module" => module = args.next(),
            // `--json` 只影响 `check` 的输出格式，不影响其它命令。
            "--json" => json_out = true,
            // `--compact` 是 `--format compact` 的简写，后出现者生效。
            "--compact" => format = Format::Compact,
            "-h" | "--help" => {
                print!("{}", USAGE);
                return ExitCode::SUCCESS;
            }
            // 等号写法：`--root=DIR`。与空格写法等价，便于脚本拼接。
            other if other.starts_with("--root=") => {
                root = Some(PathBuf::from(other.trim_start_matches("--root=")));
            }
            other if other.starts_with("--format=") => {
                if let Some(v) = Format::parse(other.trim_start_matches("--format=")) {
                    format = v;
                }
            }
            other => positional.push(other.to_string()),
        }
    }

    // 没有命令时打印帮助并成功退出：与 `--help` 等价，而不是报用法错误。
    let Some(cmd) = positional.first().cloned() else {
        print!("{}", USAGE);
        return ExitCode::SUCCESS;
    };

    let root = resolve_root(root);
    if !root.exists() {
        eprintln!("扫描目录不存在：{}", root.display());
        return ExitCode::from(2);
    }

    // 命令名大小写敏感：`LS` 不是 `ls`，会被当成未知命令。
    match cmd.as_str() {
        "ls" => {
            // 索引是只读操作：即使有解析失败，也照样输出已提取到的类型，
            // 并把失败信息一并带上（JSON 走 `parseErrors`，紧凑格式不展示）。
            let r = api::load(&root);
            print!(
                "{}",
                api::ls(&r.cards, module.as_deref(), format, &r.errors)
            );
            // 索引命令不承担合规判断：即使有解析失败也退出 0，
            // 失败信息已经随输出交给调用方。
            ExitCode::SUCCESS
        }
        "get" => {
            let Some(name) = positional.get(1) else {
                eprintln!("用法：ew-types get <NAME>");
                return ExitCode::from(2);
            };
            let r = api::load(&root);
            match api::get(&r.cards, name, format) {
                Ok(text) => {
                    // `println!`：卡片 JSON 自身末尾没有换行，这里补一个，便于终端阅读。
                    println!("{}", text);
                    ExitCode::SUCCESS
                }
                Err(msg) => {
                    // 未找到或重名：属于用法错误，退出码 2，错误写 stderr。
                    eprintln!("{}", msg);
                    ExitCode::from(2)
                }
            }
        }
        "search" => {
            let Some(kw) = positional.get(1) else {
                eprintln!("用法：ew-types search <KEYWORD>");
                return ExitCode::from(2);
            };
            let r = api::load(&root);
            println!("{}", api::search(&r.cards, kw));
            // 搜不到不是错误：空结果同样以 0 退出，由调用方判断 `count`。
            ExitCode::SUCCESS
        }
        "refs" => {
            let Some(ty) = positional.get(1) else {
                eprintln!("用法：ew-types refs <TYPE>");
                return ExitCode::from(2);
            };
            let r = api::load(&root);
            println!("{}", api::refs(&r.cards, ty));
            // 反查只回答"有没有引用"，不校验被查类型是否存在，因此恒为 0。
            ExitCode::SUCCESS
        }
        "check" => {
            // check 是唯一的"有业务失败退出码"的命令：有错误时退出 1，供 CI 使用。
            // `--json` 只改变呈现形态，不改变判定逻辑与退出码。
            let r = api::load(&root);
            let (text, errors) = api::check_cmd(&r.cards, &r.errors, json_out);
            // `print!` 而非 `println!`：报告文本已自带结尾换行，JSON 也不希望多一行空行。
            print!("{}", text);
            if errors > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
        "schema" => {
            // Schema 在编译期内联进二进制，运行时不需要额外资源文件；
            // 它也是 `schema/card.schema.json` 的唯一来源，改 schema 只改那一份。
            print!("{}", include_str!("../schema/card.schema.json"));
            ExitCode::SUCCESS
        }
        "mcp" => match mcp::serve(root) {
            // 正常返回意味着 stdin 已关闭（客户端主动断开），属于成功结束。
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("MCP 服务退出：{}", e);
                ExitCode::from(1)
            }
        },
        other => {
            // 未知命令：先报错再打印帮助，退出码 2。
            eprintln!("未知命令：{}\n", other);
            print!("{}", USAGE);
            ExitCode::from(2)
        }
    }
}

/// 优先用显式 `--root`，否则从当前目录向上找最近的 `Cargo.toml`。
///
/// # 参数
/// - `explicit`：命令行给出的 `--root`，`None` 表示未指定。
///
/// # 返回
/// 扫描目录。向上查找最多走到文件系统根；找不到任何 `Cargo.toml` 时
/// 退回当前工作目录（而不是报错），因为"对单个源文件目录跑检查"是合法用法。
fn resolve_root(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(p) = explicit {
        return p;
    }
    // 取当前目录失败（如目录被删）时退回 `.`，保证后续 `exists()` 检查仍能给出人话错误。
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut dir: &Path = &cwd;
    // 这里不跟随符号链接判断"是不是同一个目录"，因为目标是"找到最近的 Cargo.toml"，
    // 而不是"判断唯一性"：走到根就停，不会有环。
    loop {
        if dir.join("Cargo.toml").exists() {
            return dir.to_path_buf();
        }
        match dir.parent() {
            Some(parent) => dir = parent,
            None => break,
        }
    }
    cwd
}
