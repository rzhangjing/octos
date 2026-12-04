//! 面元素：带描边的填充多边形，以“环”（ring）的形式编写。
//!
//! 环是首尾隐式相连的顶点序列，不重复首点；三角化器按环绕方向补齐闭合边。
//! 环既可以从外部整体替换，也可以逐点编辑（插入、删除、移动），编辑操作
//! 都返回 `bool` 表示是否被接受，从而让调用方能够区分“越界请求”与
//! “正常成功”，避免静默失败。
//!
//! # 编辑操作的前置条件
//!
//! | 操作 | 拒绝条件 | 理由 |
//! |------|----------|------|
//! | `insert_vertex` | `index > len` | 只允许追加或插入，不允许跳位 |
//! | `remove_vertex` | `len <= 3` 或越界 | 少于三点无法三角化 |
//! | `move_vertex` | 越界 | 不改动顶点数，只换坐标 |
//!
//! `ring_mut` 是唯一不校验的入口，留给批量导入等已经自行验证过数据的
//! 调用方；使用它之后应自行保证顶点数 ≥ 3。
//!
//! # 填充与描边
//!
//! `fill_style` 由面阶段在片元里合成（实心/剖面线/渐变/位图），`dash`
//! 只影响描边。两者都只影响绘制，不改变几何，因此拾取与包围盒在切换
//! 样式后不变。

use crate::scene::plot::GeoPolygon;
use crate::scene::plot::element::{
    DashStyle, Element, ElementCommon, ElementId, ElementKind, FillStyle,
};
use crate::scene::plot::layers::LayerId;
use crate::scene::plot::line::bounds_of;

/// 一个填充多边形元素。
#[derive(Clone, Debug, PartialEq)]
pub struct AreaElement {
    /// 共享头部：id、图层、分组、样式、标签与可见性。
    pub common: ElementCommon,
    /// 外环顶点，经纬度对；顶点数至少为 3 才有面积。
    pub ring: Vec<[f64; 2]>,
    /// 描边图案（实线、虚线或点线）。
    pub dash: DashStyle,
    /// 内部图案（实心、剖面线、交叉线或点阵）。
    pub fill_style: FillStyle,
}

impl AreaElement {
    /// 用给定的环创建面元素。
    ///
    /// 这里不校验顶点数：允许先创建空环、随后用 `insert_vertex` 逐点
    /// 构建（交互式绘制工具的常见流程）。真正的有效性检查发生在三角化
    /// 与导出阶段，它们会跳过顶点数不足 3 的环。
    pub fn new(id: ElementId, layer: LayerId, ring: Vec<[f64; 2]>) -> Self {
        Self {
            common: ElementCommon::new(id, layer),
            ring,
            dash: DashStyle::Solid,
            fill_style: FillStyle::Solid,
        }
    }

    /// 在下标 `index` 处插入一个顶点。
    ///
    /// `index` 允许等于 `len()`（追加到末尾），但不允许更大；
    /// 越界时返回 `false` 且不修改环。返回 `bool` 而不是 panic，是因为
    /// 该方法的输入直接来自 UI 的插入位置，属于可恢复的非法参数。
    pub fn insert_vertex(&mut self, index: usize, point: [f64; 2]) -> bool {
        if index > self.ring.len() {
            return false;
        }
        self.ring.insert(index, point);
        true
    }

    /// 删除下标 `index` 处的顶点。
    ///
    /// 拒绝把顶点数降到 3 以下：少于三个顶点的“面”无法三角化，会让
    /// 元素变成不可见却仍占位的僵尸状态，因此提前拦截。
    pub fn remove_vertex(&mut self, index: usize) -> bool {
        if self.ring.len() <= 3 || index >= self.ring.len() {
            return false;
        }
        self.ring.remove(index);
        true
    }

    /// 就地移动下标 `index` 的顶点；越界返回 `false`。
    ///
    /// 拖动顶点时不会重排顺序，因此环的环绕方向与相邻边关系保持不变。
    pub fn move_vertex(&mut self, index: usize, point: [f64; 2]) -> bool {
        match self.ring.get_mut(index) {
            Some(vertex) => {
                *vertex = point;
                true
            }
            None => false,
        }
    }

    /// 只读访问环顶点，供命中测试与编辑手柄使用。
    pub fn vertices(&self) -> &[[f64; 2]] {
        &self.ring
    }

    /// 整体替换环（例如从 GeoJSON 导入）。
    pub fn set_ring(&mut self, ring: Vec<[f64; 2]>) {
        self.ring = ring;
    }

    /// 可变访问环，供批量几何编辑直接改写顶点。
    ///
    /// 通过该引用修改后，调用方需要自行保证顶点数合法；这是为了性能
    /// 而开放的“后门”，常规编辑应优先使用 `move_vertex` 等带校验的方法。
    pub fn ring_mut(&mut self) -> &mut Vec<[f64; 2]> {
        &mut self.ring
    }

    /// 元素的地理位置，取环的标签锚点；空环退化为原点。
    pub fn position(&self) -> [f64; 2] {
        self.label_anchor().unwrap_or([0.0, 0.0])
    }

    /// 设置描边虚线样式。
    pub fn set_dash(&mut self, dash: DashStyle) {
        self.dash = dash;
    }

    /// 设置内部填充图案。
    pub fn set_fill_style(&mut self, fill_style: FillStyle) {
        self.fill_style = fill_style;
    }

    /// 转换成旧版三角化器使用的 `GeoPolygon`。
    ///
    /// 填充色、描边色与线宽都经过高亮解析：调用方看到的是“当前应当绘制”
    /// 的颜色，而不是基础样式，因此选中态不需要在三角化层再处理一次。
    pub fn to_geo(&self) -> GeoPolygon {
        GeoPolygon {
            ring: self.ring.clone(),
            fill: self.resolved_fill(),
            stroke: self.resolved_stroke(),
            width_px: self.resolved_stroke_px(),
        }
    }

    /// 按经纬度增量平移整个环。
    ///
    /// 这里直接相加、不做经度归一化：批量平移通常与相机拖动同步，
    /// 归一化会在跨日期变更线时把顶点拆散到两端，反而破坏多边形的形状。
    pub fn translate(&mut self, dlon: f64, dlat: f64) {
        for point in &mut self.ring {
            point[0] += dlon;
            point[1] += dlat;
        }
    }

    /// 环的经纬度包围盒；空环返回 `None`。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        bounds_of(&self.ring)
    }

    /// 标签锚点：环顶点的算术平均，与三角化器用于填充的环中心一致。
    ///
    /// 使用顶点均值而不是面积重心，是因为它与渲染端的填充参考点保持
    /// 一致，标签不会在凹多边形上偏向某一条边。空环返回 `None`。
    pub fn label_anchor(&self) -> Option<[f64; 2]> {
        if self.ring.is_empty() {
            return None;
        }
        let count = self.ring.len() as f64;
        let lon = self.ring.iter().map(|point| point[0]).sum::<f64>() / count;
        let lat = self.ring.iter().map(|point| point[1]).sum::<f64>() / count;
        Some([lon, lat])
    }
}

impl Element for AreaElement {
    /// 返回共享头部（只读）。
    fn common(&self) -> &ElementCommon {
        &self.common
    }

    /// 返回共享头部（可变）。
    fn common_mut(&mut self) -> &mut ElementCommon {
        &mut self.common
    }

    /// 本类型的判别值；面在图层内属于第一个填充阶段（相位 0）。
    fn kind(&self) -> ElementKind {
        ElementKind::Area
    }
}
