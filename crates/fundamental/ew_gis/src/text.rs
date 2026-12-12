//! 标签通道的文字排版与字形图集。
//!
//! 字形整形（shaping）与字体回退来自 `cosmic-text`（它自带 `swash` 光栅化
//! 器），字形被打包进一张 R8 用途的 RGBA 图集供标签管线采样。图集原点处
//! 固定放一个白色纹素，于是标签底板与引线可以复用与文字相同的纹理、管线
//! 和绘制调用。
//!
//! 字体在运行时加载：默认使用系统 `msyh.ttc`（微软雅黑，因此中文标签能
//! 正确整形），`--font <path>` 可以替换。两者都读不到时回退到系统
//! sans-serif。
//!
//! # 图集布局
//!
//! 图集是一张 1024² 的 RGBA8 纹理，用货架算法（shelf packing）分配：
//!
//! * 纹素 (0, 0) 固定为白色不透明，供底板与引线采样（`white_uv`）；
//! * 字形以“白色 + 覆盖率 alpha”写入，因此可用实例颜色任意染色；
//! * 图标以原始 RGBA 写入，tint 为白色时保持原配色；
//! * 槽位之间留 1 纹素空隙，避免线性过滤跨槽采样出彩色边缘。
//!
//! 一张 1024² 图集在 14 px 字号下约可容纳 3000 个 CJK 字形；标签很多时
//! 会溢出，此时 `layout_line_with_family` 清空图集并要求调用方重排整帧，
//! 而不是把“一半字形丢失”的残缺帧上传给 GPU。
//!
//! # 线程约束
//!
//! `FontSystem` 与 `SwashCache` 都不是 `Sync`，`TextEngine` 只能在渲染
//! 线程内使用；如果需要跨线程预排版，应在各自线程内各建一个引擎。
//!
//! # 溢出与重排
//!
//! `Atlas::allocate` 在纵向放不下时置 `overflowed`，`layout_line_with_family`
//! 检测到后清空图集并丢弃本批字形。代价是这一帧要重排全部标签，但换来
//! 两个保证：
//!
//! * 上报给 GPU 的图集永远是“完整的一批”，不会出现某个标签引用了已被
//!   覆盖的 UV；
//! * 重排后字号与内容不变，只是图集中的位置变了，因此画面不会闪烁。
//!
//! 触发条件很罕见（1024² 大约能放 3000 个 CJK 字形），通常只发生在超长
//! 详情表或大量不同字号的文档里。

use std::path::{Path, PathBuf};

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache};
use std::collections::HashMap;

/// 图集边长，单位纹素。1024² 在约 16 px 字号下能容纳数千个字形。
pub const ATLAS_SIZE: u32 = 1024;
/// 内置系统字体在本机的位置。
pub const DEFAULT_FONT: &str = r"C:\Windows\Fonts\msyh.ttc";

/// 一个已光栅化并放入图集的字形。
///
/// 坐标都是相对标签原点的屏幕像素，因此绘制端只需把标签框的位置加上
/// `offset` 即可，不必知道整形过程的内部坐标。
///
/// 之所以存成四边形而不是“位置 + 图集槽位”：标签渲染需要把每个字形展开
/// 成四个顶点并带 UV，预先算好 UV 矩形可以让渲染层只做顶点拼装，不必回查
/// 图集布局。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphQuad {
    /// 相对标签原点的左上角，单位像素。
    pub offset: [f32; 2],
    /// 四边形尺寸，单位像素。
    pub size: [f32; 2],
    /// 图集 UV 矩形 `(u0, v0, u1, v1)`。
    pub uv: [f32; 4],
    /// 着色颜色（RGBA）；字形在图集里是白色，由它染色。
    pub color: [f32; 4],
}

/// 一行已排版文字的结果。
///
/// `quads` 是该行全部可见字形，`width` 是排版后的实际宽度（可能大于
/// `text` 的“自然宽度”，因为多个字体 run 会各报告一次），`height` 是
/// 行高（`px × 1.35` 向上取整）。三者一起构成标签布局所需的全部输入。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLineLayout {
    /// 该行的全部字形四边形。
    pub quads: Vec<GlyphQuad>,
    /// 行宽（前进宽度），单位像素。
    pub width: f32,
    /// 行高，单位像素。
    pub height: f32,
}

/// 单张 RGBA 图集上的货架式（shelf）打包器。
///
/// 字形覆盖率存成 `(1, 1, 1, coverage)`，因此着色器只需把采样值乘以实例
/// 颜色。彩色图标（PNG 或光栅化的 SVG）原样打包、以白色染色，这正是文字、
/// 图标图片、标签底板与引线能共用一张图集和一次绘制调用的原因。
struct Atlas {
    /// 行优先 RGBA8 像素，长度恒为 `ATLAS_SIZE² × 4`。
    data: Vec<u8>,
    /// 当前货架的写入 x 坐标，单位纹素。
    shelf_x: u32,
    /// 当前货架的起始 y 坐标，单位纹素。
    shelf_y: u32,
    /// 当前货架已用高度（用于换行时跳过整条货架），单位纹素。
    shelf_height: u32,
    /// 自上次上传以来是否新增了字形。
    dirty: bool,
    /// 图集是否曾因空间不足被重置；调用方需要据此重新排版整帧。
    overflowed: bool,
}

impl Atlas {
    /// 创建空图集：在左上角写入一个白色纹素，货架从它右侧开始。
    ///
    /// 货架起点设为 `x = 2`（白色纹素占 0..1，再留 1 个纹素的间隔），
    /// 这样后续分配永远不会覆盖白色纹素。
    fn new() -> Self {
        let mut data = vec![0u8; (ATLAS_SIZE * ATLAS_SIZE * 4) as usize];
        // 左上角的白色纹素：底板与引线都用它。
        data[0..4].copy_from_slice(&[255, 255, 255, 255]);
        Self {
            data,
            // 从白色纹素之后开始。
            shelf_x: 2,
            shelf_y: 0,
            shelf_height: 1,
            dirty: true,
            overflowed: false,
        }
    }

    /// 清空图集并把货架状态复位（保留白色纹素）。
    ///
    /// 溢出后的重排依赖这个操作：清空后所有已排版的字形都必须重新打包。
    fn clear(&mut self) {
        self.data.fill(0);
        self.data[0..4].copy_from_slice(&[255, 255, 255, 255]);
        self.shelf_x = 2;
        self.shelf_y = 0;
        self.shelf_height = 1;
        self.dirty = true;
    }

    /// 白色纹素的 UV 矩形，严格限制在 (0, 0) 一个纹素内部。
    ///
    /// 不能跨两个纹素：线性过滤会把相邻透明纹素混进来，底板、引线和选框
    /// 都会被稀释成半透明（此前 `0.5..1.5` 的纹素范围正是这个 bug）。
    fn white_uv(&self) -> [f32; 4] {
        let size = ATLAS_SIZE as f32;
        let near = 0.25 / size;
        let far = 0.75 / size;
        [near, near, far, far]
    }

    /// 预留一个 `width × height` 的槽位；图集放不下时返回 `None`。
    ///
    /// 货架算法：当前行剩余宽度不够就另起一行（`shelf_y` 跳过当前行的
    /// 最大高度）；纵向也放不下时置 `overflowed` 并返回 `None`。
    /// 每个槽位之间留 1 个纹素间隔，避免线性过滤跨槽采样。
    ///
    /// 为什么不做过期回收：字形一旦排好就会在整个文档生命周期内被反复
    /// 使用（不同帧、不同缩放），回收会让同一字形每帧重新光栅化，代价
    /// 远高于偶尔的整图集重排。
    ///
    /// 复杂度 O(1)（只是指针推进与两次比较）。
    fn allocate(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        // 零尺寸只可能来自调用错误，直接拒绝而不是写坏图集。
        if width == 0 || height == 0 {
            return None;
        }
        if self.shelf_x + width + 1 > ATLAS_SIZE {
            self.shelf_y += self.shelf_height + 1;
            self.shelf_x = 0;
            self.shelf_height = 0;
        }
        if self.shelf_y + height + 1 > ATLAS_SIZE {
            self.overflowed = true;
            return None;
        }
        let slot = (self.shelf_x, self.shelf_y);
        self.shelf_x += width + 1;
        // 货架高度取本行已分配槽位的最大值，换行时按它跳过整行。
        self.shelf_height = self.shelf_height.max(height);
        self.dirty = true;
        Some(slot)
    }

    /// 槽位在图集纹理坐标中的 UV 矩形。
    fn uv_rect(x: u32, y: u32, width: u32, height: u32) -> [f32; 4] {
        let size = ATLAS_SIZE as f32;
        [
            x as f32 / size,
            y as f32 / size,
            (x + width) as f32 / size,
            (y + height) as f32 / size,
        ]
    }

    /// 把一个覆盖率位图打包成“白色纹素 + 覆盖率 alpha”。
    ///
    /// 逐行逐像素写入：RGB 固定 255，A 取覆盖率。这样任何颜色都能通过
    /// 实例颜色乘出来，同一份字形可被不同颜色的标签复用。
    /// 复杂度 O(width × height)。
    fn pack(&mut self, width: u32, height: u32, coverage: &[u8]) -> Option<[f32; 4]> {
        let (x, y) = self.allocate(width, height)?;
        for row in 0..height {
            let dst = (((y + row) * ATLAS_SIZE + x) * 4) as usize;
            let src = (row * width) as usize;
            for column in 0..width as usize {
                let alpha = coverage[src + column];
                self.data[dst + column * 4] = 255;
                self.data[dst + column * 4 + 1] = 255;
                self.data[dst + column * 4 + 2] = 255;
                self.data[dst + column * 4 + 3] = alpha;
            }
        }
        Some(Self::uv_rect(x, y, width, height))
    }
}

/// 标签文字的整形、光栅化与图集打包。
///
/// 内部持有 `FontSystem` 与 `SwashCache`，二者都不实现 `Sync`，因此
/// `TextEngine` 必须在渲染线程内使用（这也是它没有被放进 `Arc` 的原因）。
pub struct TextEngine {
    /// cosmic-text 的字体系统：负责字体发现、整形与回退。
    font_system: FontSystem,
    /// swash 光栅化缓存，避免同一字形重复光栅化。
    swash_cache: SwashCache,
    /// 共用的字形/图标图集。
    atlas: Atlas,
    /// 图集溢出次数；标签布局用它判断是否需要整帧重排。
    atlas_overflows: u64,
    /// 已打包字形的 UV 缓存，键包含字体、字号、子像素位置与字形 id。
    ///
    /// 图标页一次绘制 400 个图标时，同一字形会被请求几百次。没有缓存时
    /// 每次请求都会重新 `pack`，图集很快溢出并整图清空，随后部分图标在
    /// 下一帧被丢弃，表现就是图标闪烁。
    glyph_uv: HashMap<cosmic_text::CacheKey, [f32; 4]>,
    /// 默认字体族。
    family: Family<'static>,
    /// 已解析的具名字体族缓存，避免每次排版都泄漏一个新的 `&'static str`。
    families: HashMap<String, Family<'static>>,
    /// 描述当前字体的可读标签（路径或 “system sans-serif”）。
    font_label: String,
    /// 默认标签字号，单位像素。
    font_px: f32,
    /// 默认行高，单位像素（`font_px × 1.35` 向上取整）。
    line_px: f32,
}

impl TextEngine {
    /// 创建文字引擎。`font_path` 覆盖系统字体；`font_px` 是标签文字大小。
    ///
    /// 字体加载失败只记警告并保留 `Family::SansSerif`：标签显示为系统
    /// 无衬线体总比整个查看器启动失败要好。
    /// 行高固定为字号的 1.35 倍并向上取整，保证中文字形的上下伸部不被
    /// 相邻行裁掉。
    pub fn new(font_path: Option<&Path>, font_px: f32) -> Self {
        let mut font_system = FontSystem::new();
        let mut family = Family::SansSerif;
        let mut font_label = String::from("system sans-serif");

        let path: PathBuf = match font_path {
            Some(path) => path.to_path_buf(),
            None => PathBuf::from(DEFAULT_FONT),
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                let name = path
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_else(|| "custom".to_string());
                font_system.db_mut().load_font_data(bytes);
                // `msyh.ttc` 暴露的族名是 "Microsoft YaHei"；自定义文件沿用
                // 文件名作为族名，这样整形仍能通过回退找到它。
                // `Box::leak` 是必要的：`Family::Name` 要求 `'static`，而
                // 每处理一个新字体只泄漏一次短字符串。
                if name.to_lowercase().starts_with("msyh") {
                    family = Family::Name("Microsoft YaHei");
                } else {
                    family = Family::Name(Box::leak(name.clone().into_boxed_str()));
                }
                font_label = path.display().to_string();
            }
            Err(error) => {
                log::warn!(
                    "label font {} unavailable ({error}); falling back to the system sans-serif",
                    path.display()
                );
            }
        }

        let line_px = (font_px * 1.35).ceil();
        Self {
            font_system,
            swash_cache: SwashCache::new(),
            atlas: Atlas::new(),
            atlas_overflows: 0,
            glyph_uv: HashMap::new(),
            family,
            families: HashMap::new(),
            font_label,
            font_px,
            line_px,
        }
    }

    /// 当前字体的可读描述（文件路径或 “system sans-serif”）。
    pub fn font_label(&self) -> &str {
        &self.font_label
    }

    /// 默认标签字号，单位像素。
    pub fn font_px(&self) -> f32 {
        self.font_px
    }

    /// 默认行高，单位像素。
    pub fn line_px(&self) -> f32 {
        self.line_px
    }

    /// 自上次 [`Self::atlas_data`] 调用以来图集是否变化。
    ///
    /// 渲染层据此决定这帧是否需要重新上传整张图集（1024² 大约 4 MiB，
    /// 每帧上传代价明显，所以必须按需）。
    pub fn atlas_dirty(&self) -> bool {
        self.atlas.dirty
    }

    /// 图集像素的只读视图（RGBA8）。
    pub fn atlas_data(&self) -> &[u8] {
        &self.atlas.data
    }

    /// 标记图集已上传（GPU 那份拷贝由渲染层拥有）。
    pub fn atlas_uploaded(&mut self) {
        self.atlas.dirty = false;
    }

    /// 图集溢出次数。每次溢出后图集被清空，调用方应重排整帧。
    pub fn atlas_overflow_count(&self) -> u64 {
        self.atlas_overflows
    }

    /// 白色纹素的 UV 矩形，用于底板与引线。
    pub fn white_uv(&self) -> [f32; 4] {
        self.atlas.white_uv()
    }

    /// 解析字体族名称，`None` 或空串返回默认族。
    ///
    /// 解析结果缓存在 `families` 里：`Family::Name` 需要 `'static` 字符串，
    /// 若每次都 `Box::leak` 会随排版次数无限增长内存。缓存之后每种字体名
    /// 只泄漏一次，并且后续查询是 O(1)。
    pub fn family_for(&mut self, name: Option<&str>) -> Family<'static> {
        let Some(name) = name.filter(|name| !name.is_empty()) else {
            return self.family;
        };
        if let Some(family) = self.families.get(name) {
            return *family;
        }
        let family = Family::Name(Box::leak(name.to_owned().into_boxed_str()));
        self.families.insert(name.to_owned(), family);
        family
    }

    /// 用默认字体族排版一行文字，返回相对 `origin` 的字形四边形、
    /// 前进宽度与行高。
    ///
    /// 这是 [`Self::layout_line_with_family`] 的便捷包装（`family = None`）。
    pub fn layout_line(
        &mut self,
        text: &str,
        px: f32,
        color: [f32; 4],
        origin: [f32; 2],
    ) -> TextLineLayout {
        self.layout_line_with_family(text, px, color, origin, None)
    }

    /// 用指定字体族排版一行文字。
    ///
    /// 步骤：
    /// 1. 按 `px` 与 1.35 倍行高建立 `Buffer`，不设尺寸上限（单行不换行）；
    /// 2. `Shaping::Advanced` 整形，按需触发字体回退（拉丁 + 中日韩混排）；
    /// 3. 逐字形取 swash 图像，覆盖率或颜色光栅化后打包进图集；
    /// 4. 把字形位置换算成相对 `origin` 的屏幕坐标。
    ///
    /// 溢出处理：一旦图集满，就清空图集并丢弃本批已排版的四边形，由调用方
    /// 在干净图集上重新排版整帧——绝不会上传“一半字形在图集里、一半丢失”
    /// 的残缺帧。
    ///
    /// 空字符串直接返回零宽零字形，避免无谓地构造 `Buffer`。
    /// 复杂度 O(字符数)。
    pub fn layout_line_with_family(
        &mut self,
        text: &str,
        px: f32,
        color: [f32; 4],
        origin: [f32; 2],
        family: Option<&str>,
    ) -> TextLineLayout {
        let mut layout = TextLineLayout {
            quads: Vec::new(),
            width: 0.0,
            height: (px * 1.35).ceil(),
        };
        if text.is_empty() {
            return layout;
        }

        let family = self.family_for(family);
        let metrics = Metrics::new(px, layout.height);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        // `None` 尺寸表示不换行；换行是上层标签布局的职责。
        buffer.set_size(&mut self.font_system, None, None);
        buffer.set_text(
            &mut self.font_system,
            text,
            Attrs::new().family(family),
            Shaping::Advanced,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);

        for run in buffer.layout_runs() {
            // 字形位置是缓冲区内的绝对坐标，因此用最后一个字形的右边缘
            // 作为宽度比 `run.line_w` 更可靠：一行若由多个字体 run 组成
            // （拉丁 + 中文回退），`line_w` 只报告其中一个 run 的宽度。
            layout.width = layout.width.max(run.line_w);
            // 每个 run 的字形都带有自己的字体（可能是回退字体），逐个取
            // swash 图像即可，无需关心它来自哪个字体文件。
            for glyph in run.glyphs.iter() {
                let physical = glyph.physical((0.0, 0.0), 1.0);
                // 空白字符没有图像，`get_image` 返回 `None`，直接跳过。
                let Some(image) = self
                    .swash_cache
                    .get_image(&mut self.font_system, physical.cache_key)
                else {
                    continue;
                };
                let placement = image.placement;
                let uv = if let Some(uv) = self.glyph_uv.get(&physical.cache_key) {
                    Some(*uv)
                } else {
                    let packed = match image.content {
                        // 普通字形：仅覆盖率（单通道掩码）。
                        cosmic_text::SwashContent::Mask => {
                            self.atlas
                                .pack(placement.width, placement.height, &image.data)
                        }
                        cosmic_text::SwashContent::Color => {
                            // 彩色字形（emoji）在这里被压成覆盖率：标签通道按
                            // `color` 着色，不按字形自带颜色着色。
                            let coverage: Vec<u8> =
                                image.data.chunks_exact(4).map(|pixel| pixel[3]).collect();
                            self.atlas
                                .pack(placement.width, placement.height, &coverage)
                        }
                        // 其它内容类型（例如子像素掩码）不支持，跳过。
                        _ => None,
                    };
                    if let Some(uv) = packed {
                        self.glyph_uv.insert(physical.cache_key, uv);
                    }
                    packed
                };
                let Some(uv) = uv else {
                    continue;
                };
                // swash 的 y 轴向上（`line_y` 是基线），屏幕 y 轴向下，
                // 因此这里用减法把基线相对坐标转成左上角坐标。
                let x = physical.x as f32 + placement.left as f32;
                let y = run.line_y - physical.y as f32 - placement.top as f32;
                layout.quads.push(GlyphQuad {
                    offset: [origin[0] + x, origin[1] + y],
                    size: [placement.width as f32, placement.height as f32],
                    uv,
                    color,
                });
                layout.width = layout.width.max(x + placement.width as f32);
            }
        }

        if self.atlas.overflowed {
            // 丢弃已累积的这一批：调用方会在清空后的图集上重新排版全部
            // 内容，因此永远不会上传残缺帧。
            log::warn!("label atlas overflowed; clearing and re-laying out");
            self.atlas_overflows = self.atlas_overflows.wrapping_add(1);
            self.atlas.clear();
            self.glyph_uv.clear();
            self.atlas.overflowed = false;
            layout.quads.single_clear();
        }
        layout
    }
}

/// 一个微小辅助 trait，让上面的溢出分支保持单行写法。
///
/// 直接调用 `Vec::clear` 也能工作，但包一层可以让“清空四边形”的意图
/// 在调用点显式可读。
trait ClearQuads {
    /// 清空全部字形四边形。
    fn single_clear(&mut self);
}

impl ClearQuads for Vec<GlyphQuad> {
    /// 委托给 `Vec::clear`，保留已分配的容量供重排复用。
    fn single_clear(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 具名字体族可以被解析并用于排版，且产生非空结果。
    ///
    /// 该用例依赖系统装有微软雅黑；缺字体时 cosmic-text 会回退到其它字体，
    /// 因此断言只要求“有宽度、有字形”，不校验具体字形。
    #[test]
    fn layout_can_select_a_named_family() {
        let mut engine = TextEngine::new(None, 14.0);
        let layout = engine.layout_line_with_family(
            "Unit A",
            14.0,
            [1.0; 4],
            [0.0, 0.0],
            Some("Microsoft YaHei"),
        );
        assert!(layout.width > 0.0);
        assert!(!layout.quads.is_empty());
    }

    /// 默认排版报告正宽度与多个字形，并且把图集标记为脏。
    #[test]
    fn line_layout_reports_width_and_quads() {
        let mut engine = TextEngine::new(None, 14.0);
        let layout = engine.layout_line("Unit A", 14.0, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0]);
        assert!(layout.width > 0.0);
        assert!(!layout.quads.is_empty());
        assert!(engine.atlas_dirty());
    }

    /// 空文本不产生字形、宽度为 0，也不触碰图集。
    #[test]
    fn empty_text_has_no_quads() {
        let mut engine = TextEngine::new(None, 14.0);
        let layout = engine.layout_line("", 14.0, [1.0; 4], [0.0, 0.0]);
        assert!(layout.quads.is_empty());
        assert_eq!(layout.width, 0.0);
    }

    /// 图集左上角必须是可用的白色纹素，且其 UV 矩形非退化。
    #[test]
    fn atlas_has_a_usable_white_texel() {
        let engine = TextEngine::new(None, 14.0);
        assert_eq!(engine.atlas_data()[0], 255);
        let uv = engine.white_uv();
        assert!(uv[0] < uv[2] && uv[1] < uv[3]);
    }
    #[test]
    fn should_reuse_atlas_uv_for_many_identical_icon_glyphs() {
        let mut engine = TextEngine::new(None, 14.0);
        let first = engine.layout_line("★", 18.0, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0]);
        assert!(!first.quads.is_empty());
        let uv = first.quads[0].uv;
        for _ in 0..400 {
            let layout = engine.layout_line("★", 18.0, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0]);
            assert_eq!(layout.quads.len(), first.quads.len());
            assert_eq!(layout.quads[0].uv, uv);
        }
    }
}
