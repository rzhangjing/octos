//! 黄金字节（golden bytes）：把线格式**冻结**在测试里。
//!
//! 本文件的每条断言都写死了具体的十六进制字节。它们的意义不是「测试解码器」，
//! 而是「测试格式本身」：只要这些字节发生变化，就说明线格式被改动了，此时必须
//! 同步提升 [`ew_ordpack::FORMAT_VERSION`]，否则旧数据会被新编码器误读。
//!
//! 因此这里的断言失败应当被当作**协议变更警报**，而不是随便改一下期望值。
//!
//! # 更新黄金字节的正确流程
//!
//! 如果一次有意的格式变更让本文件失败，按下面的顺序处理：
//!
//! 1. 提升 [`ew_ordpack::FORMAT_VERSION`]（它会参与指纹计算，使所有已存储的
//!    指纹失效——这正是我们想要的：旧数据不会被新编码器「碰巧」读错）；
//! 2. 逐条确认新字节确实是设计想要的（而不是 bug 的副产物），并在提交信息里
//!    写清「旧字节 → 新字节」与原因；
//! 3. 更新本文件的期望值；
//! 4. 同步检查 `tests/compat.rs`（长度前缀布局）、`tests/sort.rs`（排序输出）
//!    与 README / 文档中的格式表格。
//!
//! 反过来说：**如果只是一次内部重构**（例如把某个 `impl` 拆成两个函数、把
//! `unwrap` 换成 `?`），本文件必须保持全绿。若它变红，说明重构改变了字节，
//! 那就不是重构。
//!
//! # 为什么这些断言用 `vec![...]` 而不是十六进制字符串
//!
//! `vec![0x03, 0x00, ...]` 让每个字节的位置一目了然，且比较失败时打印的是
//! 逐字节差异（比字符串差异更易读）。十六进制字符串更适合放在文档表格里。

use ew_ordpack::{Decode, Encode};

// ---------------------------------------------------------------------------
// 黄金字节：它们把线格式冻结在此。若这些字节发生变化，格式版本号
// 也必须同步变更（见 `FORMAT_VERSION`）。
// ---------------------------------------------------------------------------

/// 两个 `i32` 字段：验证 zigzag 与 `compat` 头部布局。
///
/// 布局：字段数 + 负载长度 + zigzag(x) + zigzag(y)。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct Point {
    /// 横坐标。
    x: i32,
    /// 纵坐标。
    y: i32,
}

/// 混合字段：`u64` + `String` + `bool`，代表最常见的业务结构。
///
/// 布局：compat 头部 + varint(id) + `varint(len)` + UTF-8 + `0x00/0x01`。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct User {
    /// 用户 ID（小值只占 1 字节）。
    id: u64,
    /// 用户名（长度前缀 + UTF-8）。
    name: String,
    /// 是否激活（1 字节）。
    active: bool,
}

/// 三种变体形态的 JSON 枚举（需要 `json` feature）。
///
/// * `Tick`：只有 tag；
/// * `Key(u8)`：tag + 1 字节；
/// * `Resize { w, h }`：tag + 两个 varint。
#[cfg(feature = "json")]
#[derive(Encode, Decode, serde::Serialize, serde::Deserialize, PartialEq, Debug)]
#[ordpack(json)]
enum Event {
    /// 单元变体。
    Tick,
    /// 单字段元组变体。
    Key(u8),
    /// 具名字段变体。
    Resize { w: u16, h: u16 },
}

/// `Point { x: 1, y: -2 }` 的 compat 黄金字节。
///
/// 逐字节解读：
/// * `02 00` —— 2 个字段；
/// * `02 00 00 00 00 00 00 00` —— 负载 2 字节；
/// * `0x02` —— zigzag(1) = 2；
/// * `0x03` —— zigzag(-2) = 3。
#[test]
fn golden_point() {
    let bytes = ew_ordpack::to_vec(&Point { x: 1, y: -2 }).unwrap();
    assert_eq!(
        bytes,
        vec![0x02, 0x00, 0x02, 0, 0, 0, 0, 0, 0, 0, 0x02, 0x03]
    );
}

/// `User { id: 1, name: "ab", active: true }` 的黄金字节。
///
/// 布局：compat 头部 + `01`（id）+ `02 61 62`（"ab"）+ `01`（true）。
/// 注意**没有任何字段名 / 字段 id**：解码器完全靠类型定义还原布局。
#[test]
fn golden_user() {
    let user = User {
        id: 1,
        name: "ab".into(),
        active: true,
    };
    let bytes = ew_ordpack::to_vec(&user).unwrap();
    assert_eq!(
        bytes,
        vec![0x03, 0x00, 0x05, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x02, 0x61, 0x62, 0x01]
    );
}

/// 枚举的 JSON 黄金字节（需要 `json` feature）。
///
/// * `Tick` → `"Tick"`；
/// * `Key(65)` → `{"Key":65}`；
/// * `Resize { w: 800, h: 600 }` → `{"Resize":{"w":800,"h":600}}`。
#[cfg(feature = "json")]
#[test]
fn golden_enum() {
    assert_eq!(
        ew_ordpack::to_vec(&Event::Tick).unwrap(),
        br#""Tick""#.to_vec()
    );
    assert_eq!(
        ew_ordpack::to_vec(&Event::Key(65)).unwrap(),
        br#"{"Key":65}"#.to_vec()
    );
    assert_eq!(
        ew_ordpack::to_vec(&Event::Resize { w: 800, h: 600 }).unwrap(),
        br#"{"Resize":{"w":800,"h":600}}"#.to_vec()
    );
}

/// 基础类型的黄金字节：把 varint / zigzag / 长度前缀 / 数组「无长度前缀」
/// 这几条最核心的编码规则各自钉死。
#[test]
fn golden_primitives() {
    // Option: tag 0x01 表示 Some，随后是 varint(300) = AC 02。
    assert_eq!(
        ew_ordpack::to_vec(&Some(300u32)).unwrap(),
        vec![0x01, 0xAC, 0x02]
    );
    // u32 varint：300 = 0b1_0010_1100 → AC 02。
    assert_eq!(ew_ordpack::to_vec(&300u32).unwrap(), vec![0xAC, 0x02]);
    // i32 zigzag：-2 → 3（单字节，负号只花 1 位）。
    assert_eq!(ew_ordpack::to_vec(&-2i32).unwrap(), vec![0x03]);
    // 字符串：长度前缀 0x05 + "hello"。
    assert_eq!(ew_ordpack::to_vec(&"hello").unwrap(), b"\x05hello");
    // 切片 / Vec：长度前缀 + 各元素（此处 u16 小值各占 1 字节）。
    assert_eq!(
        ew_ordpack::to_vec(&vec![1u16, 2, 3]).unwrap(),
        vec![0x03, 0x01, 0x02, 0x03]
    );
    // 定长数组：**没有**长度前缀，只有元素。
    assert_eq!(
        ew_ordpack::to_vec(&[1u8, 2, 3]).unwrap(),
        vec![0x01, 0x02, 0x03]
    );
    // 单元类型：0 字节。
    assert_eq!(ew_ordpack::to_vec(&()).unwrap(), Vec::<u8>::new());
    // bool：0x01 表示 true。
    assert_eq!(ew_ordpack::to_vec(&true).unwrap(), vec![0x01]);
    // char：写 Unicode 标量值本身（'A' = 0x41）。
    assert_eq!(ew_ordpack::to_vec(&'A').unwrap(), vec![0x41]);
}
