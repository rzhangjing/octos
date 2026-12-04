//! 线元素：以地理顶点编写的开放折线。
//!
//! 折线不做平滑：顶点就是用户画下的点，相邻顶点之间按测地线或屏幕直线
//! 连接（由渲染层决定）。箭头是可选的附加几何，长度以米表示，因此缩放
//! 时箭头与线宽保持同一比例尺，不会在放大后变成巨大的三角形。
//!
//! # 顶点数约束
//!
//! * 少于 2 个顶点：`bounds` 仍可给出退化盒，但渲染跳过（没有线段）。
//! * 删除时保留至少 2 个顶点（见 `remove_vertex`），避免把线编成点。
//!
//! # 与曲线的分工
//!
//! 曲线（`curve.rs`）会重采样出大量顶点；折线则原样保留用户输入。两者
//! 都实现 `Element`，因此选择、图层、标签逻辑完全共用。

use crate::scene::plot::GeoPolyline;
use crate::scene::plot::element::{DashStyle, Element, ElementCommon, ElementId, ElementKind};
use crate::scene::plot::layers::LayerId;

/// 折线两端是否绘制箭头。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineArrow {
    /// 不加箭头。
    #[default]
    None,
    /// 只在起点加箭头（指向第一个顶点的反方向）。
    Start,
    /// 只在终点加箭头（指向最后一个顶点）。
    End,
    /// 两端都加箭头。
    Both,
}

impl LineArrow {
    /// 起点是否需要箭头。
    ///
    /// 起点箭头的方向是“从第二个点指向第一个点”，因此它指向线的起点外侧，
    /// 与终点箭头相反；调用方不需要自己反转几何。
    pub fn start(self) -> bool {
        matches!(self, Self::Start | Self::Both)
    }

    /// 终点是否需要箭头（指向最后一个顶点）。
    pub fn end(self) -> bool {
        matches!(self, Self::End | Self::Both)
    }
}

/// 一条开放折线。
#[derive(Clone, Debug, PartialEq)]
pub struct LineElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 顶点序列，按绘制顺序排列；至少 2 个才会可见。
    pub points: Vec<[f64; 2]>,
    /// 描边图案；除非文档要求虚线或点线，否则为 `Solid`。
    pub dash: DashStyle,
    /// 两端箭头配置。
    pub arrows: LineArrow,
    /// 箭头长度，单位米。为 0 时不绘制箭头。
    pub arrow_size_m: f64,
    /// 箭头宽度，单位米；为 0 时由长度推导。
    pub arrow_head_width_m: f64,
}

impl LineElement {
    /// 用给定顶点创建折线；默认无箭头、实线。
    ///
    /// 不校验顶点数，允许先创建空折线再由交互流程逐点添加。
    pub fn new(id: ElementId, layer: LayerId, points: Vec<[f64; 2]>) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            points,
            dash: DashStyle::Solid,
            arrows: LineArrow::None,
            arrow_size_m: 0.0,
            arrow_head_width_m: 0.0,
        }
    }

    /// 设置箭头配置与长度（米）。
    ///
    /// 长度被钳制为非负：负长度在几何上等价于反向箭头，但会让后续的
    /// 三角形绕序判断依赖符号，因此统一归零表示“不绘制”。
    pub fn set_arrows(&mut self, arrows: LineArrow, size_m: f64) {
        self.arrows = arrows;
        self.arrow_size_m = size_m.max(0.0);
    }

    /// 设置箭头宽度（米），负值归零表示由长度自动推导。
    pub fn set_arrow_head_width_m(&mut self, width_m: f64) {
        self.arrow_head_width_m = width_m.max(0.0);
    }

    /// 在下标 `index` 处插入顶点；`index == len()` 表示追加。
    ///
    /// 越界返回 `false`。插入不会改变其余顶点的相对顺序，因此编辑手柄
    /// 的编号在插入后仍然有效（只是后移一位）。
    pub fn insert_vertex(&mut self, index: usize, point: [f64; 2]) -> bool {
        if index > self.points.len() {
            return false;
        }
        self.points.insert(index, point);
        true
    }

    /// 删除下标 `index` 处的顶点。
    ///
    /// 至少保留两个顶点：一个顶点的折线没有线段，无法绘制也无法拾取。
    pub fn remove_vertex(&mut self, index: usize) -> bool {
        if self.points.len() <= 2 || index >= self.points.len() {
            return false;
        }
        self.points.remove(index);
        true
    }

    /// 就地移动下标 `index` 的顶点；越界返回 `false`。
    pub fn move_vertex(&mut self, index: usize, point: [f64; 2]) -> bool {
        match self.points.get_mut(index) {
            Some(vertex) => {
                *vertex = point;
                true
            }
            None => false,
        }
    }

    /// 只读访问顶点序列。
    pub fn vertices(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// 整体替换顶点序列。
    pub fn set_points(&mut self, points: Vec<[f64; 2]>) {
        self.points = points;
    }

    /// 可变访问顶点序列，供批量编辑直接改写。
    ///
    /// 通过该引用修改后调用方需自行保证顶点数合法；带校验的编辑应使用
    /// `move_vertex` / `insert_vertex`。
    pub fn points_mut(&mut self) -> &mut Vec<[f64; 2]> {
        &mut self.points
    }

    /// 元素的地理位置，取标签锚点；空折线退化为原点。
    pub fn position(&self) -> [f64; 2] {
        self.label_anchor().unwrap_or([0.0, 0.0])
    }

    /// 设置描边虚线样式。
    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    /// 转换成旧版三角化器使用的 `GeoPolyline`。
    ///
    /// 颜色与线宽取高亮解析后的值，使选中态无需在三角化层重复处理。
    pub fn to_geo(&self) -> GeoPolyline {
        GeoPolyline {
            points: self.points.clone(),
            width_px: self.resolved_stroke_px(),
            color: self.resolved_stroke(),
        }
    }

    /// 按经纬度增量平移所有顶点。
    ///
    /// 直接相加、不做归一化：保持顶点之间的相对关系比保持单个坐标的
    /// 规范范围更重要，跨日期变更线的折线因此不会被拆开。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        for point in &mut self.points {
            point[0] += dlon;
            point[1] += dlat;
        }
    }

    /// 经纬度包围盒，供框选使用。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.points)
    }

    /// 标签锚点：路径的中间顶点，因此长线会把标签带在线的中段，而不是
    /// 挤在某一端（端点常被箭头或其它符号占据）。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        if self.points.is_empty() {
            return None;
        }
        Some(self.points[self.points.len() / 2])
    }
}

impl Element for LineElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值；线在图层内属于线阶段（相位 1）。
    fn kind(&self) -> ElementKind {
        ElementKind::Line
    }
}

/// 计算 `[lon_min, lat_min, lon_max, lat_max]`；空路径返回 `None`。
///
/// 单次遍历取极值，复杂度 O(n)，不分配内存；这个函数被点、线、面、弧、
/// 椭圆、矩形等所有元素共用以保证包围盒语义一致。注意它不做经度环绕
/// 处理：跨越 ±180° 的路径会得到接近全宽的盒，这是刻意的简单语义。
pub fn bounds_of(points: &[[f64; 2]]) -> Option<[f64; 4]> {
    let first = points.first()?;
    let mut bounds = [first[0], first[1], first[0], first[1]];
    for point in points {
        bounds[0] = bounds[0].min(point[0]);
        bounds[1] = bounds[1].min(point[1]);
        bounds[2] = bounds[2].max(point[0]);
        bounds[3] = bounds[3].max(point[1]);
    }
    Some(bounds)
}
