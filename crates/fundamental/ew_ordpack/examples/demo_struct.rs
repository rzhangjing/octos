//! `#[ordpack(struct)]` 示例：固定宽度字段、旧数据兼容、嵌入 `compat` 外层。

use ew_ordpack::{Decode, Encode};

/// 旧版固定宽度结构。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(struct)]
struct PointV1 {
    x: i32,
}

/// 新版固定宽度结构，尾部追加字段。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(struct)]
struct PointV2 {
    x: i32,
    #[ordpack(default)]
    y: i32,
}

/// 外层 `compat` 结构体，内层使用 `struct` 模式。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct Frame {
    id: u8,
    point: PointV2,
}

fn main() -> Result<(), ew_ordpack::Error> {
    let old = ew_ordpack::to_vec(&PointV1 { x: 1 })?;
    println!("PointV1   = {old:02x?}");

    // 新代码读取旧数据：缺失的 y 使用默认值 0。
    let upgraded: PointV2 = ew_ordpack::from_slice(&old)?;
    println!("old -> V2 = {upgraded:?}");
    assert_eq!(upgraded, PointV2 { x: 1, y: 0 });

    let new = ew_ordpack::to_vec(&PointV2 { x: 1, y: 2 })?;
    println!("PointV2   = {new:02x?}");

    // 旧代码读取新数据：跳过新增的尾部字段。
    let downgraded: PointV1 = ew_ordpack::from_slice(&new)?;
    println!("new -> V1 = {downgraded:?}");
    assert_eq!(downgraded, PointV1 { x: 1 });

    let frame = Frame {
        id: 9,
        point: PointV2 { x: 1, y: 2 },
    };
    let framed = ew_ordpack::to_vec(&frame)?;
    println!("Frame     = {framed:02x?}");
    let back: Frame = ew_ordpack::from_slice(&framed)?;
    assert_eq!(back, frame);

    println!("OK");
    Ok(())
}
