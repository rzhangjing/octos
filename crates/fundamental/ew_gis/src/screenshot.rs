//! 离屏帧回读与 PNG 编码。
//!
//! 交换链纹理不能直接拷贝，所以离屏路径把同一场景渲染进一张以 COPY_SRC 创建
//! 的 Rgba8/Bgra8-sRGB 纹理。两个调用方共享它：
//!
//! * [`capture`] 渲染一帧并写成 PNG（独立程序的 `--screenshot` 路径）；
//! * [`render_rgba`] 直接返回像素，嵌入式 Zed 窗口每帧把它作为 GPUI
//!   `RenderImage` 呈现。
//!
//! 两条路径都经由 [`render_rgba_into`]，区别只在目标是每次新建还是复用；因此
//! 回读逻辑（行对齐、通道顺序）只有一份实现。
//!
//! # 为什么需要离屏目标
//!
//! 交换链纹理的 usage 由窗口系统决定，通常不含 `COPY_SRC`，而且它的内容在
//! `present` 之后不再有效。要在任意时刻拿到一张可编码的图，必须自己持有颜色
//! 目标；深度缓冲则与屏幕上那份共用（尺寸一致，见 `OffscreenTarget`）。
//!
//! # 时序
//!
//! ```text
//! 录制（renderer.render）
//!   └─► copy_texture_to_buffer（行对齐到 256 字节）
//!         └─► submit
//!               └─► map_async + poll(wait)   ← 阻塞点
//!                     └─► 去 padding / BGRA→RGBA
//!                           └─► FrameRgba
//! ```
//!
//! 因此本模块的所有公开入口（除 [`FrameRgba::to_png`]）都会阻塞，不能在 UI
//! 执行器线程上调用。
//!
//! # 错误处理
//!
//! 每个失败点都映射成 [`ScreenshotError`] 的具体变体，而不是 `unwrap`：截图是
//! 验收/展示路径，失败应当被记录并允许程序继续运行（独立窗口会记录错误再退出，
//! 嵌入式宿主可以重试下一帧）。

use std::path::{Path, PathBuf};

use crate::gpu::GpuContext;
use crate::gpu::frame::OffscreenTarget;
use crate::render::Renderer;
use crate::scene::SceneMode;
use crate::scene::globe::GlobeScene;
use crate::scene::icons::IconDemo;
use crate::scene::plot::PlotScene;

/// 离屏截图可能失败的原因。
///
/// 这些错误都会被调用方转成字符串或日志，不会 panic：截图失败不应终止一个
/// 正在运行的窗口，脚本化验收则通过退出码或缺失文件判定失败。
#[derive(Debug, thiserror::Error)]
pub enum ScreenshotError {
    /// 创建目录或写文件失败。
    #[error("screenshot I/O: {0}")]
    Io(#[from] std::io::Error),
    /// PNG 编码失败（尺寸与像素数不匹配、编码器内部错误等）。
    #[error("screenshot PNG encoding: {0}")]
    Image(#[from] image::ImageError),
    /// `map_async` 回读缓冲失败，或映射范围不可读。
    #[error("screenshot buffer mapping failed: {0}")]
    Map(String),
    /// `device.poll` 等待 GPU 完成时失败。
    #[error("screenshot device poll failed: {0}")]
    Poll(String),
    /// 目标路径没有父目录（例如传入 `""` 或平台相关的空路径）。
    #[error("screenshot path has no parent directory")]
    NoParent,
}

/// 一帧紧凑排列的 RGBA8 像素，首行为图像顶部。
///
/// 不变量：`bytes.len() == width * height * 4`，且字节序恒为 RGBA——即使源纹理
/// 是 BGRA，[`render_rgba_into`] 也会在回读时换序，下游无需再关心格式。
pub struct FrameRgba {
    /// 帧宽，像素；构造时由目标尺寸决定且至少为 1。
    pub width: u32,
    /// 帧高，像素；构造时由目标尺寸决定且至少为 1。
    pub height: u32,
    /// `width * height * 4` 字节，RGBA（无论目标纹理原本是什么格式）。
    pub bytes: Vec<u8>,
}

impl FrameRgba {
    /// 把帧编码成 PNG 字节，不接触文件系统。
    ///
    /// 返回 `Err` 的两种情况：像素数与 `width * height` 不一致（说明上游构造
    /// 了非法帧，而不是磁盘问题），以及 PNG 编码器报错。缓冲区用 `Cursor`
    /// 包住 `Vec`，因此编码结果直接留在内存里，便于宿主自行决定落盘位置。
    ///
    /// 为什么先 `from_raw` 再编码：`from_raw` 是唯一会校验长度的地方，把它放在
    /// 编码之前能给出“期望 N 字节、实际 M 字节”的明确错误，而不是编码器内部的
    /// 晦涩失败。
    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let image = image::RgbaImage::from_raw(self.width, self.height, self.bytes.clone())
            .ok_or_else(|| {
                format!(
                    "frame buffer is {} bytes, expected {}x{} RGBA",
                    self.bytes.len(),
                    self.width,
                    self.height
                )
            })?;
        // 编码器直接写入内存游标；`into_inner` 取出字节，全程没有临时文件。
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .map_err(|error| format!("PNG encode: {error}"))?;
        Ok(bytes.into_inner())
    }
}

/// 把场景渲染进一张新建的离屏目标并回读。
///
/// 目标按调用分配，所以这是“一次性截图”的便捷入口。持续渲染的宿主应自己持有
/// [`OffscreenTarget`] 并调用 [`render_rgba_into`]，否则每帧都要重新分配纹理和
/// 深度缓冲，既慢又浪费显存。
///
/// 参数：
/// * `gpu`：设备、队列与尺寸/格式来源；
/// * `renderer`：场景渲染器（持有各 pass 的管线与缓冲）；
/// * `plot`/`icons`/`globe`：三种可选图层的场景数据；
/// * `mode`：决定渲染 2D 平面还是 3D 地球；
/// * `plot_copies`：标绘几何在 2D 下需要绘制的世界拷贝数（接缝两侧）。
pub fn render_rgba(
    gpu: &GpuContext,
    renderer: &Renderer,
    plot: &PlotScene,
    icons: &IconDemo,
    globe: &GlobeScene,
    mode: SceneMode,
    plot_copies: usize,
) -> Result<FrameRgba, ScreenshotError> {
    let target = OffscreenTarget::new(&gpu.device, gpu.width, gpu.height, gpu.format);
    render_rgba_into(
        gpu,
        &target,
        renderer,
        plot,
        icons,
        globe,
        mode,
        plot_copies,
    )
}

/// 把场景渲染进既有的离屏目标并回读。
///
/// 提交一个命令缓冲区后等待设备完成，因此整个回读期间是阻塞的：它必须运行在
/// 允许阻塞的线程上——绝不能在 UI 执行器里调用，否则会卡住呈现线程。
///
/// 返回的 [`FrameRgba`] 已去掉行尾填充并把通道统一成 RGBA。
pub fn render_rgba_into(
    gpu: &GpuContext,
    target: &OffscreenTarget,
    renderer: &Renderer,
    plot: &PlotScene,
    icons: &IconDemo,
    globe: &GlobeScene,
    mode: SceneMode,
    plot_copies: usize,
) -> Result<FrameRgba, ScreenshotError> {
    // 尺寸兜底为 1：0 宽/高的纹理在 wgpu 上是校验错误，而窗口最小化时确实
    // 会传来 0；这里返回 1x1 的黑帧，让调用方继续工作而不是崩溃。
    let width = target.width.max(1);
    let height = target.height.max(1);

    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ew_gis offscreen encoder"),
        });
    renderer.render(
        &mut encoder,
        &target.color_view,
        &target.depth.view,
        mode,
        plot,
        icons,
        globe,
        plot_copies,
    );

    // 纹理行距必须按 COPY_BYTES_PER_ROW_ALIGNMENT（256 字节）对齐，否则
    // copy_texture_to_buffer 会被校验拒绝；每行末尾的填充在回读后再裁掉。
    //
    // 以 1920 宽为例：1920×4 = 7680 字节，正好是 256 的整数倍，无需填充；
    // 而 1600×4 = 6400 同样对齐。不对齐的情况（例如 1366 宽）才会产生 padding，
    // 这也是这个下取整算式唯一需要小心的地方。
    let unpadded_bytes_per_row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
    let buffer_size = padded_bytes_per_row as u64 * height as u64;
    // MAP_READ 允许 CPU 读取，COPY_DST 允许 GPU 写入（拷贝目标）。
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ew_gis offscreen readback"),
        size: buffer_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    // rows_per_image 用 height 而不是 1：这样整块拷贝被当作一个“图像”，
    // 行与行之间只有 padding，不会被误判成容量不足。
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &target.color,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );

    gpu.queue.submit(Some(encoder.finish()));

    // map_async 是异步回调：用一次性 channel 把结果同步回来，再由
    // poll(wait_indefinitely) 确保回调一定被触发，之后 rx.recv 不会永久阻塞。
    //
    // 注意顺序：先 map_async 再 poll。反过来的话 poll 可能在映射请求提交前
    // 就返回，随后 recv 会一直等一个永远不会到来的回调。
    let (tx, rx) = std::sync::mpsc::channel();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| ScreenshotError::Poll(error.to_string()))?;
    // 先等回调送达，再检查映射结果本身：两个失败点分别映射成 Map 错误。
    rx.recv()
        .map_err(|error| ScreenshotError::Map(error.to_string()))?
        .map_err(|error| ScreenshotError::Map(error.to_string()))?;

    let mapped = buffer
        .slice(..)
        .get_mapped_range()
        .map_err(|error| ScreenshotError::Map(error.to_string()))?;
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    // BGRA 目标（Windows 上很常见）需要在回读时交换红蓝通道，保证对外契约
    // 恒为 RGBA；sRGB 与线性格式的字节布局相同，所以只需判断通道顺序。
    let swap_red_blue = gpu.format == wgpu::TextureFormat::Bgra8UnormSrgb
        || gpu.format == wgpu::TextureFormat::Bgra8Unorm;
    for row in 0..height as usize {
        let src = &mapped[row * padded_bytes_per_row as usize
            ..row * padded_bytes_per_row as usize + unpadded_bytes_per_row as usize];
        let dst = &mut rgba
            [row * unpadded_bytes_per_row as usize..(row + 1) * unpadded_bytes_per_row as usize];
        dst.copy_from_slice(src);
        if swap_red_blue {
            for pixel in dst.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
        }
    }
    // 必须先释放映射视图再 unmap，否则 wgpu 会报“仍有活动映射范围”。
    drop(mapped);
    buffer.unmap();

    Ok(FrameRgba {
        width,
        height,
        bytes: rgba,
    })
}

/// 渲染一帧并写成本地 PNG 文件，返回最终路径。
///
/// 用于独立窗口的 `--screenshot`。父目录不存在时会递归创建；路径没有父目录
/// （空路径）时返回 [`ScreenshotError::NoParent`]，因为那种路径无法定位落盘
/// 位置。成功时记录一行 info 日志，包含尺寸、场景模式与纹理格式，便于核对
/// 截图是否来自预期的后端。
pub fn capture(
    gpu: &GpuContext,
    renderer: &Renderer,
    plot: &PlotScene,
    icons: &IconDemo,
    globe: &GlobeScene,
    mode: SceneMode,
    plot_copies: usize,
    path: &Path,
) -> Result<PathBuf, ScreenshotError> {
    let frame = render_rgba(gpu, renderer, plot, icons, globe, mode, plot_copies)?;

    // `Path::parent` 对裸文件名返回空串（而非 None），所以还要判断是否为空，
    // 否则会拿 "" 去 create_dir_all 并失败。
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    } else {
        return Err(ScreenshotError::NoParent);
    }
    image::save_buffer(
        path,
        &frame.bytes,
        frame.width,
        frame.height,
        image::ColorType::Rgba8,
    )?;
    // 日志里带尺寸、模式与纹理格式：格式是排查“红蓝反了”的第一手线索，模式
    // 则说明这张图来自 2D 还是 3D 管线。
    log::info!(
        "screenshot written: {} ({}x{}, mode {}, {:?})",
        path.display(),
        frame.width,
        frame.height,
        mode.label(),
        gpu.format
    );
    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::FrameRgba;

    /// 2x1 的帧编码后必须带 PNG 魔数，且解码回来的尺寸与构造时一致。
    ///
    /// 该测试只覆盖纯 CPU 路径，不需要 GPU，因此可以在任何环境运行。
    #[test]
    fn should_encode_png_bytes_with_the_frame_size() {
        let frame = FrameRgba {
            width: 2,
            height: 1,
            bytes: vec![255, 0, 0, 255, 0, 255, 0, 255],
        };
        let png = frame.to_png().unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let decoded = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(decoded.dimensions(), (2, 1));
    }
}
