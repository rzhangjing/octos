//! 场景模式与可渲染场景的注册表。
//!
//! `Plane` 是第一阶段的正射等距 2D 地图；`Globe` 是第二阶段的 WGS84 椭球，
//! 其四叉树 LOD 网格（`globe` 模块）由 `globe_mesh` 构建，并由 `math::lod`
//! 负责选择。`plot` 是第三阶段的批处理矢量叠加层（点、折线、面填充、
//! 圆、扇区），在两种模式下都会绘制。
//!
//! 本模块只负责声明子模块并提供 [`SceneMode`]；具体的渲染状态分别放在
//! `plane`（2D 瓦片实例）、`globe`（3D 合并网格）、`plot`（矢量元素文档）
//! 与 `labels`（标签排版与去重叠）中，避免场景模式与渲染细节互相耦合。

// 3D 地球场景：持有合并后的顶点/索引缓冲，并按 LOD 选择结果重建网格。
pub mod globe;
// 地球网格的 CPU 侧构建：椭球表面网格、裙边与极冠。
pub mod globe_mesh;
// 2D 图标演示：在瓦片平面上实例化 1024 个带旋转的贴图四边形。
pub mod icons;
// 标签排版与遮挡剔除：把 `plot` 的 `LabelSpec` 展开成屏幕四边形。
pub mod labels;
// Mapbox Vector Tile 图层的解码与绘制。
pub mod mvt_layer;
// 拾取：把屏幕坐标反投影到地理空间并命中矢量元素。
pub mod pick;
// 2D 正交平面场景：可见瓦片选择与实例化。
pub mod plane;
// 矢量绘图文档：元素、图层、分组、样式与标签。
pub mod plot;

/// 当前活动的场景模式。
///
/// 该枚举只用于在两条渲染路径之间切换，不携带任何状态；相机、瓦片与
/// 矢量文档由调用方分别持有，因此切换模式不会丢失已绘制的内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneMode {
    /// 2D 正射等距平面（Web Mercator 瓦片拼接）。
    Plane,
    /// 3D WGS84 椭球，带四叉树 LOD 与极冠补片。
    Globe,
}

impl SceneMode {
    /// 供 UI 显示的模式名称。
    ///
    /// 返回值是固定的静态字符串，不参与本地化；调用方若需中文界面应自行
    /// 映射，而不是依赖这里。
    pub fn label(self) -> &'static str {
        match self {
            Self::Plane => "2D Plane",
            Self::Globe => "3D Globe",
        }
    }

    /// 在两种模式之间循环，用于单个快捷键/按钮切换。
    ///
    /// 只有两个变体，因此这是一个对合操作：连续调用两次会回到原模式。
    pub fn next(self) -> Self {
        match self {
            Self::Plane => Self::Globe,
            Self::Globe => Self::Plane,
        }
    }
}
