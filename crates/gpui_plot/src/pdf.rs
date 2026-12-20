//! 轻量 PDF 导出。

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::PlotError;

/// 将 SVG 渲染为单页 PDF。
/// 输入：`svg`、`width`、`height`。
/// 返回：成功时返回结果，失败时返回 PlotError。
/// 行为：将输入转换为渲染结果。
/// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
/// 用途：作为内部实现使用。
/// 相关：`render_pdf` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `render_pdf` 的实现时请同步检查调用方与回归测试。
pub(crate) fn render_pdf(svg: &str, width: f32, height: f32) -> Result<Vec<u8>, PlotError> {
    let width = width.max(64.0) as u32;
    let height = height.max(64.0) as u32;
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default())
        .map_err(|error| error.to_string())?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| "invalid PDF size".to_string())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );

    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    for pixel in pixmap.data().chunks_exact(4) {
        let alpha = u32::from(pixel[3]);
        for channel in &pixel[..3] {
            let value = (u32::from(*channel) * alpha + 255 * (255 - alpha)) / 255;
            rgb.push(value as u8);
        }
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&rgb).map_err(|error| error.to_string())?;
    let compressed = encoder.finish().map_err(|error| error.to_string())?;

    let content = format!("q {} 0 0 {} 0 0 cm /Im0 Do Q\n", width, height);
    let mut pdf = Vec::new();
    let mut offsets = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    push_object(
        &mut pdf,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>\n",
    );
    push_object(
        &mut pdf,
        &mut offsets,
        2,
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>\n",
    );
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << /XObject << /Im0 5 0 R >> >> /Contents 4 0 R >>\n"
    );
    push_object(&mut pdf, &mut offsets, 3, page.as_bytes());

    let mut content_stream = Vec::new();
    content_stream
        .extend_from_slice(format!("<< /Length {} >>\nstream\n", content.len()).as_bytes());
    content_stream.extend_from_slice(content.as_bytes());
    content_stream.extend_from_slice(b"endstream\n");
    push_object(&mut pdf, &mut offsets, 4, &content_stream);

    let image_header = format!(
        "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
        compressed.len()
    );
    let mut image = image_header.into_bytes();
    image.extend_from_slice(&compressed);
    image.extend_from_slice(b"\nendstream\n");
    push_object(&mut pdf, &mut offsets, 5, &image);

    let start_xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start_xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    Ok(pdf)
}

/// 功能：追加object（`push_object`）。
/// 输入：`pdf`、`offsets`、`number`、`body`。
/// 返回：无返回值。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
/// 相关：`push_object` 的结果或状态变化由当前模块的调用方继续处理。
/// 备注：修改 `push_object` 的实现时请同步检查调用方与回归测试。
fn push_object(pdf: &mut Vec<u8>, offsets: &mut Vec<usize>, number: usize, body: &[u8]) {
    offsets.push(pdf.len());
    pdf.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
    pdf.extend_from_slice(body);
    pdf.extend_from_slice(b"endobj\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `pdf_has_valid_startxref_and_objects` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    /// 相关：该用例验证 `pdf_has_valid_startxref_and_objects` 对应的行为路径。
    /// 备注：调整 `pdf_has_valid_startxref_and_objects` 的断言时请保持测试意图一致。
    #[test]
    fn pdf_has_valid_startxref_and_objects() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64" fill="#123456"/></svg>"##;
        let pdf = render_pdf(svg, 64.0, 64.0).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let marker = b"startxref\n";
        let start = pdf
            .windows(marker.len())
            .rposition(|window| window == marker)
            .expect("startxref");
        let tail = &pdf[start + marker.len()..];
        let end = tail
            .iter()
            .position(|byte| *byte == b'\n')
            .unwrap_or(tail.len());
        let offset = std::str::from_utf8(&tail[..end])
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert!(pdf[offset..].starts_with(b"xref\n0 6\n"));
        assert_eq!(
            pdf.windows(b" 0 obj\n".len())
                .filter(|window| *window == b" 0 obj\n")
                .count(),
            5
        );
    }
}
