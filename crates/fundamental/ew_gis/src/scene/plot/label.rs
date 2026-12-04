//! 标签元素：锚定在地理点上的屏幕空间文本。
//!
//! 标签本身由共享头部里的 [`LabelSpec`] 描述，因此点/线/面/图标都可以附带
//! 标签；这个独立元素存在的意义是承载**单独存在**的标签（地名、单位标记），
//! 并且是唯一支持用 `offset_px` 拖动的类型。
//!
//! 所有 setter 都写成“若已存在标签则修改，否则静默忽略”，因为标签可能在
//! 构造后被人为清除；与直接 `unwrap` 相比，这样调用方不必处理空标签分支，
//! 而得到一个可预期的空操作。
//!
//! # 布局流水线
//!
//! 一个标签从数据到像素要经过五步，每一步都可能被 `LabelSpec` 的字段改变：
//!
//! 1. **锚点投影**：`(lon, lat)` 经相机投影得到屏幕点；被地球挡住的锚点
//!    由标签通道直接丢弃。
//! 2. **屏幕偏移**：加上 `offset_px`。这一步在投影之后，所以拖动标签不会
//!    改变地理坐标，缩放地图时标签仍与锚点保持同样的相对关系。
//! 3. **排版**：正文交给 `text::TextEngine` 整形，得到字形四边形；`font_px`
//!    与 `font_family` 在这里生效。
//! 4. **装饰**：按 `inline`/`leader`/`plate`/`border` 决定是否画底板、边框
//!    和引线；`clip_to_shape` 与 `path_text` 会抑制其中一部分。
//! 5. **防重叠**：按 `priority` 从高到低尝试放置，与已放下的标签冲突则丢弃
//!    或降级（由标签通道决定）。
//!
//! # 组合约束
//!
//! `follow_path`、`path_text`、`clip_to_shape`、`inline` 会互相改变对方的
//! 有效性：`path_text` 与 `follow_path` 互斥（逐字符 vs 整体旋转），
//! 两者都会抑制底板/边框/引线；`clip_to_shape` 只保留落在形状内的字形，
//! 同样不画装饰；`inline` 关掉引线。这些关系在对应 setter 里显式维护，
//! 因此最终状态与调用顺序无关（后设置者清除先设置者）。
//!
//! # 不变量
//!
//! * `offset_px` 只影响屏幕位置，从不回写 `lon`/`lat`。
//! * `max_lines` 若存在则 ≥ 1；`max_width_px` 若存在则 ≥ 1 px。
//! * `text_outline` 与 `outline_px` 总是成对设置，避免出现“有颜色无宽度”。
//!
//! # `LabelSpec` 的字段分组
//!
//! 字段虽多，但可以按用途分成五组，理解这一点比逐个记字段更重要：
//!
//! | 组 | 字段 | 作用 |
//! |----|------|------|
//! | 内容 | `text`、`title`、`rows`、`columns`、`mode` | 显示什么 |
//! | 布局 | `offset_px`、`rotation_deg`、`follow_path`、`path_text`、`path_*` | 放在哪、怎么排 |
//! | 约束 | `max_width_px`、`max_lines`、`clip_to_shape` | 放不下时怎么办 |
//! | 外观 | `style`、`font_*`、`title_px`、`plate`、`border`、`text_color`、`text_outline`、`outline_px`、`title_color`、`padding` | 长什么样 |
//! | 装饰 | `leader`、`leader_color`、`leader_px`、`inline`、`visible` | 引线与显示开关 |
//!
//! 外观组的字段几乎全是 `Option`：`None` 表示继承标签通道的默认值。这样
//! 同一份文档换主题时不需要逐个元素改颜色，只有需要“钉死”的颜色才写值。
//!
//! # 与元素附带标签的区别
//!
//! 任何元素都可以通过 `Element::set_label` 带一个标签，锚点由元素几何
//! 决定；本模块的元素是“锚点自由”的独立标签。两者的 `LabelSpec` 完全
//! 相同，因此排版逻辑只有一份；差别只在谁提供锚点，以及独立标签支持
//! `drag_by` 拖动偏移。
//!
//! # 渲染顺序
//!
//! 标签属于最后一个绘制阶段（相位 4），因此总是在面、线、点、图标之上。
//! 同一阶段内按元素 `order` 排序，再按 `priority` 做防重叠取舍——前者是
//! 绘制顺序，后者是“谁能留下”。

use crate::scene::plot::element::{Element, ElementCommon, ElementId, ElementKind, LabelSpec};
use crate::scene::plot::layers::LayerId;

/// 一个独立标签元素。
///
/// `(lon, lat)` 是标签指向的地理锚点，屏幕位置 = 锚点投影 + `LabelSpec::offset_px`。
/// 拖动只改变屏幕偏移，因此把地图平移后标签依然贴在原来的地理位置上。
///
/// 与“元素附带标签”的区别：附带标签（`ElementCommon::label`）的锚点由元素
/// 几何决定（线取中点、面取重心），而独立标签的锚点是一个自由度完全由
/// 调用方掌握的坐标点——地名与单位标记用它，因为它们不依附于任何图形。
#[derive(Clone, Debug, PartialEq)]
pub struct LabelElement {
    /// 共享头部；`label` 字段在构造时被填入，后续不应为 `None`。
    pub common: ElementCommon,
    /// 锚点经度，单位度。
    pub lon: f64,
    /// 锚点纬度，单位度。
    pub lat: f64,
}

impl LabelElement {
    /// 创建标签元素，并把 `spec` 放进共享头部。
    ///
    /// 这里直接覆盖 `common.label`，而不是追加：一个元素只有一个标签，
    /// 多个标签应创建多个元素。
    ///
    /// 传入的 `spec` 被整体接管（包括 `text` 为空的情形）：调用方可能在
    /// 创建后立刻 `set_text`，因此不在这里做“空文本”校验。
    pub fn new(id: ElementId, layer: LayerId, lon: f64, lat: f64, spec: LabelSpec) -> Self {
        let mut common = ElementCommon::new(id, layer);
        common.label = Some(spec);
        Self { common, lon, lat }
    }

    /// 移动锚点（绝对经纬度）。
    pub fn set_position(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    /// 设置正文文本；标签不存在时先创建一个默认标签。
    ///
    /// 这是所有 setter 中唯一会“补建”标签的：文本是标签存在的根本理由，
    /// 而其它属性没有文本就没有意义。
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.common
            .label
            .get_or_insert_with(LabelSpec::default)
            .text = text.into();
    }

    /// 限制最多渲染的行数，至少 1 行。
    ///
    /// 0 行意味着标签不可见，与其如此不如让调用方改用 `visible` 标志。
    /// 超出部分被直接丢弃而**不是**截断成省略号——省略号由 `max_width_px`
    /// 负责，两者语义不同：一个是“不显示更多行”，一个是“这一行放不下”。
    pub fn set_max_lines(&mut self, max_lines: usize) {
        if let Some(label) = self.common.label.as_mut() {
            label.max_lines = Some(max_lines.max(1));
        }
    }

    /// 设置正文每行的最大宽度（像素），至少 1 px。
    ///
    /// 超宽的行在词边界（CJK 字符之间、拉丁单词之后）插入换行，仍超宽时
    /// 用省略号截断（由排版阶段实现）。只对面板/内联模式生效：路径文字的
    /// 长度约束来自路径本身，与这个值无关。
    pub fn set_max_width(&mut self, max_width_px: f32) {
        if let Some(label) = self.common.label.as_mut() {
            label.max_width_px = Some(max_width_px.max(1.0));
        }
    }

    /// 设置路径文字的垂直偏移与字间距（像素）。
    ///
    /// 只影响 `path_text` 模式；面板模式忽略这两个值。
    pub fn set_path_layout(&mut self, offset_px: f32, letter_spacing_px: f32) {
        if let Some(label) = self.common.label.as_mut() {
            label.path_offset_px = offset_px;
            label.path_letter_spacing_px = letter_spacing_px;
        }
    }

    /// 让文字逐字符沿路径排布；开启时会清除整标签跟随模式。
    ///
    /// 两种模式互斥：整标签旋转只用一次角度，逐字符排布需要每个字形的
    /// 切线，同时开启会让渲染端不知道该用哪套布局。
    ///
    /// 逐字符模式会沿弧长推进字形原点（`path_letter_spacing_px` 参与
    /// 计算），因此文字始终落在路径上；它也自动关闭底板/边框/引线，
    /// 因为一个矩形底板无法贴合曲线。
    pub fn set_path_text(&mut self, path_text: bool) {
        if let Some(label) = self.common.label.as_mut() {
            label.path_text = path_text;
            if path_text {
                label.follow_path = false;
            }
        }
    }

    /// 只保留中心落在所附填充形状内部的字形。
    ///
    /// 用于把文字“贴”在不规则面上（例如把一个区域名裁进国界轮廓）。
    /// 判据是字形中心而非整个字形框，因此边缘字形会被部分保留，观感更
    /// 自然；此模式下不画面板与边框（它们会露出形状之外）。
    pub fn set_clip_to_shape(&mut self, clip_to_shape: bool) {
        if let Some(label) = self.common.label.as_mut() {
            label.clip_to_shape = clip_to_shape;
        }
    }

    /// 让整个标签沿路径方向旋转；开启时会清除逐字符路径文字。
    ///
    /// 与 [`Self::set_path_text`] 互为反向操作，二者的互斥关系在两边都
    /// 显式维护，因此调用顺序不会留下冲突状态。
    ///
    /// 实现细节：整标签旋转只取路径中点处的切线角，整块文字绕自身中心
    /// 旋转，字距仍按水平排版计算。它适合“短线上的单个词”，不适合长
    /// 曲线上的多词文本——后者应用逐字符模式。
    pub fn set_follow_path(&mut self, follow_path: bool) {
        if let Some(label) = self.common.label.as_mut() {
            label.follow_path = follow_path;
            if follow_path {
                label.path_text = false;
            }
        }
    }

    /// 设置整标签旋转角（度），围绕标签框中心。
    ///
    /// 与 `follow_path` 的区别：这里是绝对角度，调用方自己算方向；后者
    /// 由所附路径推导角度。两者同时设置时 `follow_path` 会覆盖这里的值，
    /// 因此需要固定角度时不要开 `follow_path`。
    pub fn set_rotation(&mut self, rotation_deg: f32) {
        if let Some(label) = self.common.label.as_mut() {
            label.rotation_deg = rotation_deg;
        }
    }

    /// 切换内联模式（无面板、无引线，直接在锚点画字）。
    ///
    /// 开启内联时同时关掉引线：没有面板框，引线就没有终点可连。
    ///
    /// 适用场景是密集标注的点位（机场名、山峰名）：内联文字在杂色底图上
    /// 依赖 `text_outline` 保持可读，而不是依赖底板。关闭内联不会自动
    /// 恢复引线，需要调用方显式设置，以免“开→关”两次操作产生意外差异。
    pub fn set_inline(&mut self, inline: bool) {
        if let Some(label) = self.common.label.as_mut() {
            label.inline = inline;
            if inline {
                label.leader = false;
            }
        }
    }

    /// 设置字形描边颜色与粗细（像素，至少 0.5 px 才能被光栅化）。
    ///
    /// 描边画在正文下方，作用是在杂乱的影像底图上保证可读性；它不是
    /// “外发光”，因此颜色应取与底图反差大、与正文同色系的暗色。
    /// 两个字段成对写入：只给颜色不给粗细不会产生任何视觉效果。
    pub fn set_text_outline(&mut self, color: [f32; 4], px: f32) {
        if let Some(label) = self.common.label.as_mut() {
            label.text_outline = Some(color);
            label.outline_px = Some(px.max(0.5));
        }
    }

    /// 指定字体族名称（例如“Microsoft YaHei”）。
    ///
    /// 名称交给 `text::TextEngine::family_for` 解析；解析不到的字体由
    /// cosmic-text 走回退链，因此拼错字体名只会退回默认字体，不会报错。
    /// 这里不做校验的原因是字体库在渲染线程内，而 setter 可能在任意线程
    /// 调用。
    pub fn set_font_family(&mut self, family: impl Into<String>) {
        if let Some(label) = self.common.label.as_mut() {
            label.font_family = Some(family.into());
        }
    }

    /// 设置防重叠排序优先级，数值越大越优先保留。
    ///
    /// 优先级只在同一次排版内比较，与图层 `order` 无关：即使标签在更上层
    /// 的图层，低优先级标签也可能先被丢弃——因为“看清重要目标的名字”
    /// 比“图层顺序一致”对操作员更有价值。默认值 0 让未设置的标签彼此
    /// 平等，按绘制顺序先到先得。
    pub fn set_priority(&mut self, priority: i32) {
        if let Some(label) = self.common.label.as_mut() {
            label.priority = priority;
        }
    }

    /// 设置屏幕空间偏移（像素），即“把标签从锚点拖开”的效果。
    ///
    /// 偏移是绝对量而不是增量（增量请用 [`Self::drag_by`]）；坐标系原点
    /// 在锚点的投影位置，x 向右、y 向下。偏移不参与包围盒计算，因此
    /// 框选按锚点而非标签框判断。
    pub fn set_offset_px(&mut self, x: f32, y: f32) {
        if let Some(label) = self.common.label.as_mut() {
            label.offset_px = [x, y];
        }
    }

    /// 锚点的经纬度包围盒，退化为一个点。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        Some([self.lon, self.lat, self.lon, self.lat])
    }

    /// 标签锚点即其地理锚点；屏幕偏移由排版阶段另外施加。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        Some([self.lon, self.lat])
    }

    /// 在屏幕空间拖拽标签，锚点保持不动。
    ///
    /// 返回 `false` 表示没有标签可拖（被动构造的空元素）。偏移是累加的，
    /// 因此连续拖动会累加到同一次位移上；没有边界限制，因为标签可以拖到
    /// 任何位置而不影响地理数据。
    ///
    /// 与 `set_offset_px` 的分工：本方法接收鼠标位移增量，适合在拖拽
    /// 事件里直接调用；`set_offset_px` 接收绝对偏移，适合撤销/恢复。
    pub fn drag_by(&mut self, dx: f32, dy: f32) -> bool {
        match self.common.label.as_mut() {
            Some(label) => {
                label.offset_px[0] += dx;
                label.offset_px[1] += dy;
                true
            }
            None => false,
        }
    }

    /// 按经纬度增量平移锚点，直接相加、不做环绕。
    ///
    /// 不归一化经度的原因：拖动预览时锚点可能短暂越过 ±180°，下一帧相机
    /// 会把它投影到屏幕外侧，此时归一化反而会让标签瞬间跳到另一端。
    /// 屏幕偏移 `offset_px` 不受平移影响，因此拖动整个标签时它保持相对
    /// 锚点的位移不变。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon += dlon;
        self.lat += dlat;
    }

    /// 元素的地理位置，取锚点。
    ///
    /// 注意这不包含 `offset_px`：`position()` 表达的是“标签指向哪里”，
    /// 屏幕上的实际位置还要由排版阶段加上偏移。需要屏幕位置时应向标签
    /// 通道查询，而不是在这里做投影。
    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }
}

impl Element for LabelElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值；标签在图层内属于最后一个阶段（相位 4）。
    fn kind(&self) -> ElementKind {
        ElementKind::Label
    }
}

#[cfg(test)]
mod tests {
    // 每个用例针对一个 setter 的“写入 + 互斥副作用”。之所以逐条覆盖而不是
    // 只测一条链路：这些 setter 大量使用 `if let Some(label)` 的静默分支，
    // 一旦某个字段名写错，编译能过但行为会静默失效，只有断言能发现。
    use super::*;

    /// 最大行数可以被设置，并在规格里生效。
    #[test]
    fn label_max_lines_can_be_set() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_max_lines(2);
        assert_eq!(label.label().unwrap().max_lines, Some(2));
    }

    /// 最大宽度可以被设置，并在规格里生效。
    #[test]
    fn label_max_width_can_be_set() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_max_width(80.0);
        assert_eq!(label.label().unwrap().max_width_px, Some(80.0));
    }

    /// 路径文字的两个布局参数（偏移、字间距）分别写入对应字段。
    #[test]
    fn path_text_layout_has_offset_and_spacing() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_path_layout(3.0, 2.0);
        let spec = label.label().unwrap();
        assert_eq!(spec.path_offset_px, 3.0);
        assert_eq!(spec.path_letter_spacing_px, 2.0);
    }

    /// 逐字符路径文字可以被开启。
    #[test]
    fn label_can_layout_text_along_a_path() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_path_text(true);
        assert!(label.label().unwrap().path_text);
    }

    /// 逐字符路径文字与整标签跟随互斥：后设置的生效，先设置的被清除。
    #[test]
    fn path_text_and_follow_path_are_mutually_exclusive() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_follow_path(true);
        label.set_path_text(true);
        assert!(label.label().unwrap().path_text);
        assert!(!label.label().unwrap().follow_path);
        label.set_follow_path(true);
        assert!(!label.label().unwrap().path_text);
    }

    /// 标签可以被裁剪到所附形状内部。
    #[test]
    fn label_can_clip_to_the_attached_shape() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_clip_to_shape(true);
        assert!(label.label().unwrap().clip_to_shape);
    }

    /// 标签可以沿所附路径旋转。
    #[test]
    fn label_can_follow_the_attached_path() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_follow_path(true);
        assert!(label.label().unwrap().follow_path);
    }

    /// 旋转角原样保存（不做归一化）。
    #[test]
    fn label_rotation_can_be_set() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_rotation(30.0);
        assert_eq!(label.label().unwrap().rotation_deg, 30.0);
    }

    /// 内联模式会同时关闭引线，避免出现没有终点的引线。
    #[test]
    fn label_inline_mode_removes_the_leader() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_inline(true);
        let spec = label.label().unwrap();
        assert!(spec.inline);
        assert!(!spec.leader);
    }

    /// 字形描边颜色与粗细被成对写入。
    #[test]
    fn label_text_outline_can_be_set() {
        let mut label = LabelElement::new(
            ElementId(1),
            LayerId(0),
            116.0,
            39.0,
            LabelSpec::simple("target"),
        );
        label.set_text_outline([0.0, 0.0, 0.0, 1.0], 2.0);
        let spec = label.label().unwrap();
        assert_eq!(spec.text_outline, Some([0.0, 0.0, 0.0, 1.0]));
        assert_eq!(spec.outline_px, Some(2.0));
    }
}
