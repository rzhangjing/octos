//! 流式读写示例：多条记录追加、逐条解码、干净结束与截断检测。
//!
//! 运行：`cargo run --example demo_streaming`
//!
//! 本示例演示「把文件当作记录序列」的做法：每条记录独立编码后依次追加，
//! 读取时用 [`StreamDecoder`] 逐条解码。关键在于区分两种「读到结尾」：
//!
//! * **干净的结束**：`UnexpectedEof` 且 `is_eof()` 为真、缓冲区已空；
//! * **记录被截断**：`UnexpectedEof` 但缓冲区里还有半条记录的字节。
//!
//! 若把两者混为一谈，数据损坏就会被当成正常结束而静默丢数据。
//!
//! 三步流程：
//!
//! 1. 用 `BufWriter` 逐条追加，记录之间没有任何分隔符；
//! 2. 用 `StreamDecoder` 逐条解码，并严格区分「干净结束」与「截断」；
//! 3. 人为截掉最后一个字节，确认解码器报错而不是静默结束。
//!
//! 注意 `StreamDecoder` 会预读底层 reader，因此若需要「已读但未解码」的剩余
//! 字节，应使用 `into_parts()`（见 `tests/streaming.rs`）而不是直接读 reader。
//!
//! # 这种「裸记录流」的代价
//!
//! 每条记录只有自己的线格式，没有额外的帧头 / 校验和 / 长度前缀，因此：
//!
//! * **优点**：写入端可以「编码一条、追加一条」，不需要事先知道总长度；
//! * **代价 1**：损坏一个字节就可能导致后续记录全部错位（没有帧同步点）；
//! * **代价 2**：无法随机访问第 N 条记录，只能从头顺序解码。
//!
//! 若业务需要随机访问或损坏隔离，应在记录之间自己加一层帧（长度 + 校验和），
//! 或者用 `compat` 模式为每条记录加长度前缀。本示例保持最朴素的形态，是为了
//! 说明 `StreamDecoder` 本身的能力边界。

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};

use ew_ordpack::{Decode, Encode, ErrorKind, StreamDecoder};

/// 被流式写入的记录类型。
#[derive(Encode, Decode, PartialEq, Debug)]
#[ordpack(compat)]
struct Row {
    /// 行号。
    id: u32,
    /// 行内容。
    name: String,
}

/// 示例入口。
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::temp_dir().join("ew_ordpack_demo_stream.bin");
    let path = path.to_str().expect("temporary path must be UTF-8");

    let rows = vec![
        Row {
            id: 1,
            name: "alpha".into(),
        },
        Row {
            id: 2,
            name: "beta".into(),
        },
        Row {
            id: 3,
            name: "gamma".into(),
        },
    ];

    // 1) 逐条追加到文件
    {
        // `BufWriter` 把多次小写入合并成少量系统调用；每条记录本身不带分隔符，
        // 因此「记录边界」完全由解码器按线格式自行确定。
        let mut writer = BufWriter::new(File::create(path)?);
        for row in &rows {
            let bytes = ew_ordpack::to_vec(row)?;
            writer.write_all(&bytes)?;
        }
        writer.flush()?;
    }
    println!(
        "wrote {} records, {} bytes",
        rows.len(),
        fs::metadata(path)?.len()
    );

    // 2) 逐条解码；只有"EOF 且缓冲区为空"才算干净结束
    //
    // 三个条件缺一不可：
    // * `UnexpectedEof` —— 数据不足；
    // * `is_eof()` —— 底层流确实已经结束（否则只是「暂时不够」，应继续读）；
    // * `buffered().is_empty()` —— 缓冲区里没有半条记录（否则说明记录被截断）。
    let mut decoder = StreamDecoder::new(BufReader::new(File::open(path)?));
    let mut read_back = Vec::new();
    loop {
        match decoder.decode::<Row>() {
            Ok(row) => read_back.push(row),
            // 干净的结束：流已到末尾，且缓冲区里没有半条记录。
            Err(err)
                if err.kind() == ErrorKind::UnexpectedEof
                    && decoder.is_eof()
                    && decoder.buffered().is_empty() =>
            {
                break;
            }
            // 其它任何错误（含「截断」）都必须上抛。
            Err(err) => return Err(err.into()),
        }
    }
    assert_eq!(read_back, rows);
    println!("streamed back: {read_back:?}");

    // 3) 截断一条记录后，必须报错而不是静默结束
    let mut bytes = fs::read(path)?;
    bytes.pop();
    fs::write(path, &bytes)?;
    let mut decoder = StreamDecoder::new(BufReader::new(File::open(path)?));
    let mut seen = 0usize;
    let result: Result<(), ew_ordpack::Error> = loop {
        match decoder.decode::<Row>() {
            Ok(_) => seen += 1,
            // 这里不会做「干净结束」判断：截断必须表现为错误。
            Err(err) => break Err(err),
        }
    };
    println!(
        "truncated file: decoded {seen} records then {:?}",
        result.map_err(|err| err.kind()).err()
    );

    fs::remove_file(path).ok();
    Ok(())
}
