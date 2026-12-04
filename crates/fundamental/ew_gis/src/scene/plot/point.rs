//! 点元素：位于某个地理坐标、尺寸以屏幕像素表示的标记。
//!
//! 点不参与地理三角化：它由点着色器在屏幕空间展开成一个固定直径的
//! 形状，因此放大缩小地图时标记大小保持不变（这正是态势标图想要的效果：
//! 单位符号不应随比例尺缩放）。

use crate::scene::plot::GeoPoint;
use crate::scene::plot::element::{Element, ElementCommon, ElementId, ElementKind};
use crate::scene::plot::layers::LayerId;

/// 点着色器绘制的标记轮廓。
///
/// 三个变体共用同一个直径，仅轮廓形状不同，所以切换形状不会改变元素的
/// 包围盒与拾取半径。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointShape {
    /// 实心圆加一圈更深的边（默认形状）。
    #[default]
    Disc,
    /// 与圆同直径的轴对齐正方形。
    Square,
    /// 与圆同直径的菱形（L1 球）。
    Diamond,
}

impl PointShape {
    /// 写入 `PlotPointInstance::params.x` 的编码值。
    ///
    /// 着色器按该值分支；编码必须与 `point.wgsl` 中的常量保持一致，
    /// 因此这里刻意使用裸数值而不是枚举判别值。
    pub fn code(self) -> f32 {
        match self {
            PointShape::Disc => 0.0,
            PointShape::Square => 1.0,
            PointShape::Diamond => 2.0,
        }
    }
}

/// 直径以像素为单位的标记，语义与旧版 [`GeoPoint`] 演示图形一致。
///
/// `size_px` 是直径而非半径；位置 `(lon, lat)` 使用 WGS84 经纬度，绘制时
/// 才投影到屏幕，因此平移相机不会改动元素本身的数据。
#[derive(Clone, Debug, PartialEq)]
pub struct PointElement {
    /// 所有元素共用的头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 经度，单位度，取值在 `[-180, 180]`。
    pub lon: f64,
    /// 纬度，单位度，取值在 `[-90, 90]`。
    pub lat: f64,
    /// 标记直径，单位屏幕像素。
    pub size_px: f32,
    /// 标记轮廓；除非文档另行要求，否则为 `Disc`。
    pub shape: PointShape,
}

impl PointElement {
    /// 以给定地理坐标与像素直径创建点元素。
    ///
    /// `size_px` 不做下限钳制：调用方可以传 0 来临时隐藏标记，而无需改动
    /// `visible` 标志；真正绘制时着色器会得到退化的四边形，不会产生
    /// 任何可见像素。
    pub fn new(id: ElementId, layer: LayerId, lon: f64, lat: f64, size_px: f32) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            lon,
            lat,
            size_px,
            shape: PointShape::Disc,
        }
    }

    /// 直接把点移动到新的经纬度。
    ///
    /// 与大多数几何元素的 `translate` 不同，这里不做经度归一化：参数被
    /// 视为绝对坐标，调用方应当自己保证其在合法范围内。
    pub fn set_position(&mut self, lon: f64, lat: f64) {
        self.lon = lon;
        self.lat = lat;
    }

    /// 设置标记直径（像素）。
    ///
    /// 下限取 0.1 px，避免下游按直径求半径时出现 0 而触发除零或空四边形。
    pub fn set_size_px(&mut self, size_px: f32) {
        self.size_px = size_px.max(0.1);
    }

    /// 经纬度包围盒，退化为一个点：`[lon, lat, lon, lat]`。
    ///
    /// 始终返回 `Some`，因为点元素没有“空几何”状态；点选与框选都按这个
    /// 零面积盒判断，屏幕上的实际命中范围会再加上像素半径。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        Some([self.lon, self.lat, self.lon, self.lat])
    }

    /// 标签锚点即标记中心。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        Some([self.lon, self.lat])
    }

    /// 切换标记轮廓形状。
    pub fn set_shape(&mut self, shape: PointShape) {
        self.shape = shape;
    }

    /// 生成供三角化器使用的旧版形状。
    ///
    /// 颜色取 `resolved_stroke()`，也就是说点的可见颜色来自描边色而不是
    /// 填充色；这是为了与旧版演示代码的输出保持逐像素一致。
    pub fn to_geo(&self) -> GeoPoint {
        GeoPoint {
            lon: self.lon,
            lat: self.lat,
            size_px: self.size_px,
            color: self.resolved_stroke(),
        }
    }

    /// 按经纬度增量平移。
    ///
    /// 这里直接相加、不做环绕：点元素的位置由调用方维护，批量平移通常
    /// 来自拖动预览，越界由下一帧的相机裁剪处理。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        self.lon += dlon;
        self.lat += dlat;
    }

    /// 元素的地理位置，供通用选中/居中逻辑使用。
    pub fn position(&self) -> [f64; 2] {
        [self.lon, self.lat]
    }
}

impl Element for PointElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变），供 `Element` 的默认 setter 使用。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值，决定图层内的绘制阶段与导出时的 `kind` 属性。
    fn kind(&self) -> ElementKind {
        ElementKind::Point
    }
}
