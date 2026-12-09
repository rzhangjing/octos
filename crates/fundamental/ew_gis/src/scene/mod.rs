//! 3D 场景模块：WGS84 地球、标绘、标签、拾取与 MVT。
//!
//! `globe` 持有四叉树 LOD 网格，`globe_mesh` 在 CPU 侧构建椭球表面，`plot`
//! 是批处理矢量叠加层，`labels` 负责屏幕空间标签，`icons` 是演示图标叠层。
//!
//! 本模块只声明子模块；场景状态由 [`crate::viewer::Viewer`] 持有。

// 3D 地球场景：持有合并后的顶点/索引缓冲，并按 LOD 选择结果重建网格。
pub mod globe;
// 地球网格的 CPU 侧构建：椭球表面网格、裙边与极冠。
pub mod globe_mesh;
// 演示图标：把 1024 个带旋转的贴图四边形锚定到 WGS84 切空间。
pub mod icons;
// 标签排版与遮挡剔除：把 `plot` 的 `LabelSpec` 展开成屏幕四边形。
pub mod labels;
// Mapbox Vector Tile 图层的解码与绘制。
pub mod mvt_layer;
// 拾取：把屏幕坐标反投影到地理空间并命中矢量元素。
pub mod pick;
// 矢量绘图文档：元素、图层、分组、样式与标签。
pub mod plot;
