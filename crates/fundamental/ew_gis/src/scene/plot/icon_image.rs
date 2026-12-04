//! 图标资源：PNG 位图与 SVG 文档转换为图集贴片。
//!
//! 图标在启动时一次性加载、光栅化为 RGBA8，并与标签字形打包进同一张图集，
//! 因此场景中每个图标仍然只占用一次绘制调用中的一个四边形。SVG 通过
//! `resvg` 渲染，这样渐变、描边与内嵌文字都能正确呈现，而不需要第二个
//! 渲染器。
//!
//! 图集是一张带 alpha 的 RGBA 纹理：字形是白色 + 覆盖率 alpha，彩色图标
//! 则原样写入。两种内容共用图集的原因是标签通道的着色器统一按“采样值 ×
//! 实例颜色”着色，白色字形正好得到纯色文字，而彩色图标在 tint 为白色时
//! 保持原色。

use std::path::Path;

// 图标从文件到屏幕的完整链路：
//
//   1. `load_icon` 按扩展名分派到 `load_raster`（image crate 解码
//      PNG/JPEG/WebP）或 `load_svg`（resvg + tiny-skia 光栅化）；
//   2. `fit` 把长边缩到 `ICON_PX`，小图不放大（避免模糊）；
//   3. `Tree::size()` 为 0 的 SVG 直接拒绝，否则缩放系数会变成无穷大；
//   4. `IconLibrary::add_*` 把 RGBA8 交给 `TextEngine::insert_icon` 打包
//      进共享图集，返回该资源在库中的下标（同时就是 `IconElement::asset`
//      的取值）；
//   5. `assign` 在文档与库都就绪后，把资源按下标循环绑定到图标元素。
//
// # 资源名的作用
//
// `name` 是“文件名主干”，用于 `index_of` 做名称到下标的解析。它**不是**
// 路径：文档只保存 u16 下标，这样同一份文档在不同机器上打开时不会因为
// 目录结构不同而失效；查看器在启动时按名字重新绑定资源。
//
// # 失败模式
//
// | 情况 | 结果 |
// |------|------|
// | 文件不存在 | `Err`，调用方跳过该资源 |
// | 扩展名不支持 | `Err`，带支持的格式列表 |
// | SVG 视口为 0 | `Err`，避免无穷缩放 |
// | 图集已满 | `Err`，且不占用下标 |
// | 运行时资源丢失 | 元素退回字形兜底，不报错 |
//
// 所有错误都是可直接展示的 `String`：调用方通常是加载器的日志循环，
// 不需要（也不应该）匹配底层库的错误类型。资源缺失不会让元素消失——
// `IconElement` 仍保留字形兜底，`placeholder` 则提供纯色方块。
//
// # 内存与性能
//
// | 阶段 | 成本 |
// |------|------|
// | 解码 PNG | O(像素数)，与压缩率相关 |
// | 光栅化 SVG | O(输出像素数 × 路径复杂度) |
// | `fit` 缩放 | O(源像素数)，Triangle 滤波 |
// | 图集打包 | O(目标像素数)，一次 `memcpy` 级别 |
//
// 一个 128×128 图标占 64 KiB 图集空间；1024² 图集能放 64 个。加载在
// 启动时一次性完成，不进入每帧路径，因此这里的成本只影响启动时间。
// 图标位图打包后不再保留原始 RGBA（`IconBitmap` 是临时值），因此稳态
// 内存只有图集中的那份。

/// 光栅化后图标的最长边，单位纹素。
///
/// 128 px 是态势显示的经验最优点：图标按 48 px 绘制时足够清晰，同时
/// 1024² 的图集仍能放下 64 个图标，代价可控。数值也是 `load_icon` 缩放
/// 的唯一目标尺寸。
///
/// 上限而非固定尺寸：小于 128 的资源保持原尺寸（不放大），因此小图标
/// 不会因为统一放大而变糊；图集打包只看实际像素尺寸，两者互不冲突。
pub const ICON_PX: u32 = 128;

/// 一张已光栅化、可直接打包进图集的图标位图。
///
/// 不变量：`width > 0`、`height > 0`、`rgba.len() == width * height * 4`，
/// 且 `width.max(height) <= ICON_PX`。前两个由加载函数保证，第三个由
/// [`fit`] 与 SVG 的缩放系数保证。
///
/// 之所以用“最长边 ≤ ICON_PX”而不是固定尺寸：非正方形图标（旗帜、方向
/// 箭头）如果不保持宽高比就会被拉伸，而图集打包只关心实际像素尺寸，
/// 因此允许每个资源有自己的宽高。
#[derive(Clone, Debug)]
pub struct IconBitmap {
    /// 宽度，单位纹素；非零且不超过 [`ICON_PX`]。
    pub width: u32,
    /// 高度，单位纹素；非零且不超过 [`ICON_PX`]。
    pub height: u32,
    /// 行优先 RGBA8 像素，直通（非预乘）alpha。
    ///
    /// 长度恒为 `width * height * 4`；图集打包按这个布局逐行复制。
    pub rgba: Vec<u8>,
}

impl IconBitmap {
    /// 创建全透明的位图，长度按 `width * height * 4` 分配。
    ///
    /// 私有：外部只能通过加载或 [`placeholder`] 构造，避免出现尺寸与
    /// 缓冲区长度不一致的位图。
    fn empty(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        }
    }
}

/// 按扩展名加载 `.png`/`.jpg` 位图或 `.svg` 文档。
///
/// 扩展名不区分大小写；不在白名单内的扩展名返回带说明的错误字符串
/// （而不是静默失败），方便调用方把文件名一起报给用户。
/// 返回的错误都是可直接展示的文本，不包含底层库的具体类型。
///
/// 不支持 `.gif`/`.bmp`：前者需要动画帧选择策略，后者在实际资源里几乎
/// 不出现；两者都可以让调用方先用外部工具转成 PNG。
pub fn load_icon(path: &Path) -> Result<IconBitmap, String> {
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "svg" => load_svg(path),
        "png" | "jpg" | "jpeg" | "webp" => load_raster(path),
        other => Err(format!(
            "unsupported icon resource `{other}` (expected png, jpg, webp or svg)"
        )),
    }
}

/// 从内存字节加载图标。以首个非空白字符是否为 `<` 判断 SVG；否则交给
/// 位图解码器（PNG/JPEG/WebP）。
///
/// SVG 分支把视口最长边缩放到 [`ICON_PX`]，再创建 tiny-skia 画布渲染；
/// 视口为 0 时报错（否则缩放系数会是无穷大）。位图分支先解码为 RGBA8，
/// 再按同样规则缩小。
///
/// 为什么用“首字符是 `<`”而不是嗅探魔数：SVG 是文本格式，解码成 UTF-8
/// 后 `<` 是最可靠的标志；而 PNG/JPEG/WebP 的魔数都不以 `<`（0x3C）
/// 开头，因此误判概率为零，且无需引入额外的嗅探库。
pub fn load_icon_bytes(bytes: &[u8]) -> Result<IconBitmap, String> {
    let text = std::str::from_utf8(bytes).ok();
    // 只解析 UTF-8 文本且首个有效字符是 '<' 才当作 XML/SVG；
    // 二进制位图的头部不会以 '<' 开头，因此这个判定足够可靠且无需嗅探魔数。
    if text.is_some_and(|text| text.trim_start().starts_with('<')) {
        let tree = resvg::usvg::Tree::from_data(bytes, &resvg::usvg::Options::default())
            .map_err(|error| format!("inline SVG: {error}"))?;
        let size = tree.size();
        let longest = size.width().max(size.height());
        if longest <= 0.0 {
            return Err("inline SVG: empty viewport".to_owned());
        }
        // 统一按最长边缩放到 ICON_PX，保持宽高比。
        let scale = ICON_PX as f32 / longest;
        let width = (size.width() * scale).round().max(1.0) as u32;
        let height = (size.height() * scale).round().max(1.0) as u32;
        let mut pixmap =
            tiny_skia::Pixmap::new(width, height).ok_or("icon bitmap allocation failed")?;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        return Ok(IconBitmap {
            width,
            height,
            rgba: pixmap.take(),
        });
    }
    let image = image::load_from_memory(bytes)
        .map_err(|error| format!("inline raster: {error}"))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    // 大图统一缩小到图标预算，避免把原始照片塞进图集。
    let (width, height, image) = fit(width, height, image);
    Ok(IconBitmap {
        width,
        height,
        rgba: image.into_raw(),
    })
}

/// 从文件加载位图并缩放到图标预算。
///
/// 错误信息带上路径，便于一次日志就能定位是哪个资源损坏。
fn load_raster(path: &Path) -> Result<IconBitmap, String> {
    let image = image::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let image = image.to_rgba8();
    let (width, height) = image.dimensions();
    let (width, height, image) = fit(width, height, image);
    Ok(IconBitmap {
        width,
        height,
        rgba: image.into_raw(),
    })
}

/// 从磁盘读取并光栅化 SVG 文档。
///
/// 与内存版本逻辑相同，只是数据来源是文件；错误信息带路径。
///
/// 缩放策略：最长边缩放到 [`ICON_PX`]，短边按同一系数得到。若 SVG 的
/// `viewBox` 与实际 `width`/`height` 不一致，resvg 以 `Tree::size()`
/// 为准，因此这里不需要额外处理。
fn load_svg(path: &Path) -> Result<IconBitmap, String> {
    let data = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let size = tree.size();
    let longest = size.width().max(size.height());
    // 空视口无法确定缩放系数，直接报错而不是产出一张 1×1 的噪声图。
    if longest <= 0.0 {
        return Err(format!("{}: empty SVG viewport", path.display()));
    }
    let scale = ICON_PX as f32 / longest;
    let width = (size.width() * scale).round().max(1.0) as u32;
    let height = (size.height() * scale).round().max(1.0) as u32;
    let mut pixmap =
        tiny_skia::Pixmap::new(width, height).ok_or("icon bitmap allocation failed")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // `take` 直接交出 RGBA 缓冲区，避免再复制一次；SVG 像素本身是直通 alpha。
    Ok(IconBitmap {
        width,
        height,
        rgba: pixmap.take(),
    })
}

/// 把已解码位图的最长边缩放到 [`ICON_PX`]。
///
/// 原本就足够小的图直接返回，避免一次无意义的缩放（也避免放大导致模糊）。
/// 放大分支不可能走到，因为只在 `longest > ICON_PX` 时才缩放。
/// 使用 Triangle 滤波器：图标多为矢量或线稿，Triangle 比 Lanczos 更快且
/// 在缩小到 1/8 左右时几乎没有可见差异。
///
/// 缩放是“等比”的：目标宽高各自按同一 `scale` 四舍五入，误差最多半个
/// 像素，因此非正方形图标的宽高比几乎不变。
fn fit(width: u32, height: u32, image: image::RgbaImage) -> (u32, u32, image::RgbaImage) {
    let longest = width.max(height);
    if longest <= ICON_PX {
        return (width, height, image);
    }
    let scale = ICON_PX as f32 / longest as f32;
    // 每边至少 1 像素，避免极端长宽比下出现 0 尺寸图像。
    let target_width = (width as f32 * scale).round().max(1.0) as u32;
    let target_height = (height as f32 * scale).round().max(1.0) as u32;
    let resized = image::imageops::resize(
        &image,
        target_width,
        target_height,
        image::imageops::FilterType::Triangle,
    );
    (target_width, target_height, resized)
}

/// 资源加载失败时使用的纯色兜底位图。
///
/// 16×16 的纯色方块：文件损坏或缺失时仍然产生一个可见标记，而不是让元素
/// 彻底消失（后者会让用户以为数据丢了）。
///
/// 尺寸取 16 而不是 1 的原因：1×1 在放大到 48 px 时会被线性过滤成一片
/// 模糊，而 16×16 的纯色块在任意缩放比例下都保持边缘清晰（放大后仍是
/// 纯色）。纯色也意味着放大时不会出现插值噪点。
pub fn placeholder(color: [u8; 4]) -> IconBitmap {
    let mut bitmap = IconBitmap::empty(16, 16);
    for texel in bitmap.rgba.chunks_exact_mut(4) {
        texel.copy_from_slice(&color);
    }
    bitmap
}

/// 已加载的图标资源，按加载顺序排列。
///
/// [`crate::scene::plot::icon::IconElement::asset`] 保存的是这个列表的下标；
/// 图集矩形（`uv`）留在引擎侧，因为文档永远不需要知道它。
/// 三个 `Vec` 按同一顺序并行增长，因此 `index_of`、`uv`、`name` 的下标
/// 语义完全一致；任何“只 push 其中两个”的分支都会破坏这个不变量，
/// 所以 `add_*` 在没有 UV 时提前返回、不推进任何向量。
#[derive(Default)]
pub struct IconLibrary {
    // 三个向量并行增长：names[i] / sources[i] / uvs[i] 描述同一个资源。
    // 把它们拆成三个 Vec（而不是 Vec<Entry>）是为了让 `uv` 查询只触碰
    // 一个紧凑的数组，同时避免在只关心名称的路径上搬运 UV 数据。
    /// 资源名（通常是文件名主干），按加载顺序。
    names: Vec<String>,
    /// 资源来源路径；内存加载的资源为空路径。
    sources: Vec<std::path::PathBuf>,
    /// 每个资源在图集中的 UV 矩形；`None` 表示图集已满、未真正打包。
    uvs: Vec<Option<[f32; 4]>>,
}

impl IconLibrary {
    /// 空的图标库。
    ///
    /// 与 `Default::default()` 等价；提供具名构造函数是为了让调用点读起来
    /// 像“创建一个库”而不是“取默认值”。
    pub fn new() -> Self {
        Self::default()
    }

    /// 已加载资源数量。
    ///
    /// 也是 `assign` 循环取模的除数，因此非零检查由 `is_empty` 负责。
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// 是否没有任何资源。
    ///
    /// `assign` 与 `index_of` 的调用方应先检查它，避免空库上的取模运算。
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// 加载一个文件并打包进 `engine` 的图集，返回其下标。
    ///
    /// 图集已满时返回错误且**不**占用下标（三个 Vec 都不增长），因此不会
    /// 产生“有名字但没有 UV”的悬空资源。下标以 `u16` 返回，与
    /// `IconElement::asset` 的类型一致。
    ///
    /// 错误有三种：文件读不了（`load_icon` 的路径错误）、格式不支持、
    /// 图集空间不足。调用方通常只需把错误文本写进日志；区分它们没有
    /// 可执行的补救动作差异（都只能跳过这个资源）。
    pub fn add_file(
        &mut self,
        name: String,
        path: &std::path::Path,
        engine: &mut crate::text::TextEngine,
    ) -> Result<u16, String> {
        let bitmap = load_icon(path)?;
        let uv = engine.insert_icon(bitmap.width, bitmap.height, &bitmap.rgba);
        if uv.is_none() {
            return Err(format!(
                "{}: icon atlas is full; the resource was not added",
                path.display()
            ));
        }
        self.names.push(name);
        self.sources.push(path.to_path_buf());
        self.uvs.push(uv);
        Ok((self.names.len() - 1) as u16)
    }

    /// 从内存字节加载一个资源并打包进图集，返回其下标。
    ///
    /// 与 `add_file` 相同，但来源路径记录为空路径，表示“没有磁盘来源”。
    ///
    /// 典型用途：宿主把图标编译进二进制、经网络下发，或在测试里内联一段
    /// SVG。空路径只影响诊断信息（`sources` 不被渲染使用）。
    pub fn add_bytes(
        &mut self,
        name: String,
        bytes: &[u8],
        engine: &mut crate::text::TextEngine,
    ) -> Result<u16, String> {
        let bitmap = load_icon_bytes(bytes)?;
        let uv = engine.insert_icon(bitmap.width, bitmap.height, &bitmap.rgba);
        if uv.is_none() {
            return Err(format!(
                "{name}: icon atlas is full; the resource was not added"
            ));
        }
        self.names.push(name);
        self.sources.push(std::path::PathBuf::new());
        self.uvs.push(uv);
        Ok((self.names.len() - 1) as u16)
    }

    /// 按名称查找已加载资源的下标。
    ///
    /// 线性扫描并返回第一个匹配项；重名时以先加载者为准。
    /// 资源数量通常在几十个量级，线性扫描比维护 `HashMap` 索引更简单，
    /// 也避免名称与下标两份映射出现不一致。
    pub fn index_of(&self, name: &str) -> Option<u16> {
        self.names
            .iter()
            .position(|candidate| candidate == name)
            .map(|index| index as u16)
    }

    /// 加载目录下所有 `.png`/`.jpg`/`.webp`/`.svg`，资源名取文件名主干。
    ///
    /// 先收集再按路径排序，保证加载顺序（因而下标）与文件系统枚举顺序
    /// 无关、每次启动一致。单个文件失败只记警告并继续，返回成功加载的
    /// 数量；目录不可读时返回 0 并记警告（不 panic，因为图标目录缺失
    /// 不应让整个查看器启动失败）。
    ///
    /// 之所以要求顺序稳定：`IconElement::asset` 存的是下标，文档在不同
    /// 机器上打开时若枚举顺序不同，同一个下标会指向不同图标。
    pub fn add_dir(
        &mut self,
        dir: &std::path::Path,
        engine: &mut crate::text::TextEngine,
    ) -> usize {
        let Ok(entries) = std::fs::read_dir(dir) else {
            log::warn!("icon dir {} is unreadable", dir.display());
            return 0;
        };
        let mut loaded = 0;
        let mut paths: Vec<_> = entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| {
                // 扩展名白名单与 load_icon 保持一致（含大小写归一化）。
                path.extension()
                    .map(|ext| {
                        matches!(
                            ext.to_string_lossy().to_lowercase().as_str(),
                            "png" | "jpg" | "jpeg" | "webp" | "svg"
                        )
                    })
                    .unwrap_or(false)
            })
            .collect();
        paths.sort();
        for path in paths {
            let name = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
                .unwrap_or_else(|| "icon".to_string());
            match self.add_file(name.clone(), &path, engine) {
                Ok(index) => {
                    loaded += 1;
                    log::info!("icon {name} loaded from {}", path.display());
                    // 下标在这里没有用处：名称就是绑定键。
                    let _ = index;
                }
                Err(error) => log::warn!("icon {name} skipped: {error}"),
            }
        }
        loaded
    }

    /// 资源下标对应的图集 UV 矩形。
    ///
    /// 越界下标与“图集满而未真正打包”的资源都返回 `None`；调用方应把
    /// `None` 当作“退回到字形兜底”，而不是渲染空白四边形。
    pub fn uv(&self, index: u16) -> Option<[f32; 4]> {
        self.uvs.get(index as usize).copied().flatten()
    }

    /// 资源下标对应的名称。
    ///
    /// 用于把文档里的下标反解成可读名字（日志、HUD、导出）。
    pub fn name(&self, index: u16) -> Option<&str> {
        self.names.get(index as usize).map(|name| name.as_str())
    }

    /// 给每个图标元素分配一个资源，按下标循环。
    ///
    /// 文档本身不保存文件路径，因此查看器需要在两者都存在之后把资源绑定到
    /// 元素上；字形仍然保留为兜底。循环取模保证资源数量少于图标数量时
    /// 每个图标都有图可显示。
    ///
    /// 绑定是“按绘制顺序依次轮转”而不是按名称匹配：文档里没有名称信息，
    /// 这一步的目的只是让演示场景里的图标有图可看，真实业务应改用
    /// `index_of(name)` + `IconElement::set_asset`。
    pub fn assign(&self, document: &mut crate::scene::plot::PlotDocument) {
        if self.is_empty() {
            return;
        }
        // 先收集 id 再修改文档：`draw_list` 借用文档，`element_mut` 又需要
        // 可变借用，分两步可以避免同时持有两个借用。
        let ids: Vec<_> = document
            .draw_list()
            .into_iter()
            .filter(|id| {
                matches!(
                    document.element(*id),
                    Some(crate::scene::plot::PlotElement::Icon(_))
                )
            })
            .collect();
        for (slot, id) in ids.into_iter().enumerate() {
            if let Some(crate::scene::plot::PlotElement::Icon(icon)) = document.element_mut(id) {
                icon.set_asset((slot % self.len()) as u16);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // 这一组用例覆盖四条路径：兜底位图、扩展名分派、SVG 光栅化（文件与
    // 内存两种来源）、PNG 解码。它们都不依赖 GPU 或窗口，因此在任何 CI
    // 环境都能跑；唯一的副作用是会往系统临时目录写几个小文件并删除。
    use super::*;

    /// 兜底位图是 16×16 的纯色，缓冲区长度与尺寸匹配。
    #[test]
    fn placeholder_is_solid_and_sized() {
        let bitmap = placeholder([255, 0, 0, 255]);
        assert_eq!((bitmap.width, bitmap.height), (16, 16));
        assert_eq!(bitmap.rgba.len(), 16 * 16 * 4);
        assert!(
            bitmap
                .rgba
                .chunks_exact(4)
                .all(|texel| texel == [255, 0, 0, 255])
        );
    }

    /// 不支持的扩展名返回带说明的错误，而不是静默失败。
    #[test]
    fn unknown_extension_is_reported() {
        let error = load_icon(Path::new("icon.gif")).unwrap_err();
        assert!(error.contains("unsupported icon resource"), "{error}");
    }

    /// SVG 文件必须光栅化到 ICON_PX 预算内，且圆确实被填充。
    #[test]
    fn svg_resources_rasterise_to_the_icon_budget() {
        let dir = std::env::temp_dir().join("ew_gis_icon_svg_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ring.svg");
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">
            <circle cx="16" cy="16" r="12" fill="#ff8800"/>
        </svg>"##;
        std::fs::write(&path, svg).unwrap();
        let bitmap = load_icon(&path).unwrap();
        assert_eq!(bitmap.width.max(bitmap.height), ICON_PX);
        assert_eq!(
            bitmap.rgba.len(),
            (bitmap.width * bitmap.height * 4) as usize
        );
        let opaque = bitmap
            .rgba
            .chunks_exact(4)
            .filter(|texel| texel[3] > 0)
            .count();
        assert!(opaque > 100, "the filled circle should cover many texels");
        let _ = std::fs::remove_file(&path);
    }

    /// 内存中的 SVG 字节同样被识别并光栅化。
    #[test]
    fn should_load_inline_svg_bytes() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><circle cx="16" cy="16" r="10" fill="#00ff00"/></svg>"##;
        let bitmap = load_icon_bytes(svg).unwrap();
        assert_eq!(bitmap.width.max(bitmap.height), ICON_PX);
        assert!(bitmap.rgba.chunks_exact(4).any(|texel| texel[3] > 0));
    }

    /// PNG 加载后保持尺寸与 alpha 通道（小于 ICON_PX 时不缩放）。
    #[test]
    fn png_resources_load_with_alpha() {
        let dir = std::env::temp_dir().join("ew_gis_icon_png_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("square.png");
        let mut image = image::RgbaImage::new(8, 4);
        for texel in image.pixels_mut() {
            *texel = image::Rgba([10, 200, 40, 255]);
        }
        image.save(&path).unwrap();
        let bitmap = load_icon(&path).unwrap();
        assert_eq!((bitmap.width, bitmap.height), (8, 4));
        assert_eq!(&bitmap.rgba[0..4], &[10, 200, 40, 255]);
        let _ = std::fs::remove_file(&path);
    }
}
