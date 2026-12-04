//! 图标元素：位于某个地理坐标的贴图四边形。
//!
//! 这里只保留“屏幕朝向的四边形”这一几何描述；图标图集与实例缓冲都放在
//! 标签渲染通道里，因此本类型只携带摆放参数、可选的 PNG/SVG 资源引用
//! 以及字形兜底。
//!
//! 之所以把图标并入标签通道，是因为二者都只需要一次绘制调用即可完成：
//! 图标四边形写入与字形相同的实例缓冲，纹理也来自同一张图集。

use crate::scene::plot::element::{Element, ElementCommon, ElementId, ElementKind};
use crate::scene::plot::layers::LayerId;

/// 一个位于固定经纬度、可按像素尺寸缩放与旋转的图标。
///
/// 尺寸与旋转都是屏幕空间的量：视角缩放不会改变图标的像素大小，符合
/// 态势图“符号恒定大小”的习惯。
#[derive(Clone, Debug, PartialEq)]
pub struct IconElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 图标锚点经度，单位度。
    pub lon: f64,
    /// 图标锚点纬度，单位度。
    pub lat: f64,
    /// 四边形边长，单位像素。
    pub size_px: f32,
    /// 顺时针旋转角度，单位度。
    pub rotation_deg: f32,
    /// 当 `asset` 为 `None` 时绘制的字形兜底索引。
    pub icon: u32,
    /// 已加载的 PNG/SVG 资源，作为查看器图标库中的下标。
    ///
    /// 保留 `icon` 中的字形作为兜底，这样即使文档引用的资源文件缺失，
    /// 图标仍然可以渲染成一个可见的占位符号，而不是彻底消失。
    pub asset: Option<u16>,
    /// 可选的颜色乘子；`None` 表示按资源原始配色绘制。
    pub tint: Option<[f32; 4]>,
}

impl IconElement {
    /// 创建图标元素。`size_px` 原样保存（不做钳制），`rotation_deg` 初始为 0，
    /// 不绑定任何贴图资源，因此先用字形 `icon` 显示。
    pub fn new(id: ElementId, layer: LayerId, lon: f64, lat: f64, size_px: f32, icon: u32) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            lon,
            lat,
            size_px,
            rotation_deg: 0.0,
            icon,
            asset: None,
            tint: None,
        }
    }

    /// 把图标移动到新的经纬度。
    ///
    /// 参数是绝对坐标而非增量；与 `translate` 不同，这里不做经度归一化。
    pub fn set_position(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    /// 设置四边形边长（像素）。
    ///
    /// 下限 0.1 px：过小的值在着色器里会退化成空三角形，但仍参与实例
    /// 构建，因此这里用一个保守下限避免下游出现 0 尺寸的除法。
    pub fn set_size_px(&mut self, size_px: f32) {
        self.size_px = size_px.max(0.1);
    }

    /// 设置顺时针旋转角度（度），围绕四边形中心旋转。
    ///
    /// 不自动归一化到 `[0, 360)`：着色器直接取正弦/余弦，任意角度都等价，
    /// 保留原值便于调用方做动画插值。
    pub fn set_rotation_deg(&mut self, rotation_deg: f32) {
        self.rotation_deg = rotation_deg;
    }

    /// 更换字形兜底索引。
    pub fn set_glyph(&mut self, icon: u32) {
        self.icon = icon;
    }

    /// 经纬度包围盒，退化为一个点。
    ///
    /// 图标的屏幕尺寸不参与地理包围盒计算：框选按锚点判断，点选时再由
    /// 拾取层加上像素半径，避免不同缩放下包围盒语义漂移。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        Some([self.lon, self.lat, self.lon, self.lat])
    }

    /// 标签锚点即图标中心。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        Some([self.lon, self.lat])
    }

    /// 绑定已加载的图标资源，代替字形兜底绘制。
    ///
    /// `asset` 是图标库下标，而不是路径：文档里不保存文件系统路径，
    /// 由查看器在启动后把资源名解析成图集矩形。
    pub fn set_asset(&mut self, asset: u16) {
        self.asset = Some(asset);
    }

    /// 用 `tint` 对资源颜色做乘法（用于“选中”“所属图层整体压暗”等状态）。
    ///
    /// 传 `None` 恢复原始配色；乘法在着色器里逐通道进行，因此 tint 的
    /// alpha 也会乘进去，可用于整体淡出。
    pub fn set_tint(&mut self, tint: Option<[f32; 4]>) {
        self.tint = tint;
    }

    /// 按经纬度增量平移，直接相加，不做环绕或钳制。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon += dlon;
        self.lat += dlat;
    }

    /// 元素的地理位置。
    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }
}

impl Element for IconElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值；图标在图层内属于最后一个填充阶段（相位 3）。
    fn kind(&self) -> ElementKind {
        ElementKind::Icon
    }
}
