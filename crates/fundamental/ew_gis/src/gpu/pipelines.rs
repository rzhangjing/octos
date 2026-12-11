//! 渲染管线与 bind group 布局的集中定义地。六条管线，每帧最多五次绘制：
//! 瓦片/地球、三批矢量绘图（填充、线段、点）以及图标。
//!
//! 这一层的约定：
//! - **深度**：全部使用 `DEPTH_FORMAT`（`Depth32Float`）。底图与矢量填充会写深度
//!   （`Less`/`LessEqual`），线与点只测不写，标签完全不测——因为它们的四边形远大于
//!   实际绘制的形状，写深度会在画面上"打洞"。
//! - **混合**：全部开启 alpha 混合。WMS 图层的 nodata 像素是 `a=0`，不混合就会把
//!   零 alpha 拷进目标、挖出一个洞。
//! - **背面剔除**：全部关闭。裙边与旋转体的绕向不保证一致，关掉剔除换来的是
//!   "永远不会因为绕向漏画"，代价只是多提交一些片元。
//! - **顶点布局**：用 `vertex_attr_array!` 声明，`array_stride` 由 `size_of` 计算，
//!   所以结构体字段顺序一变，布局自动跟着变，不会悄悄错位。
//!
//! ## 每帧的绑定与切换成本
//!
//! | 通道 | 绑定组 | 顶点缓冲 | 绘制 |
//! | --- | --- | --- | --- |
//! | 瓦片 | 图集+相机 | 实例 | 6 顶点 × N 实例 |
//! | 地球 | 图集+相机 | 顶点+索引 | 索引绘制 |
//! | 填充 | 图案+相机 | 顶点 | 三角形列表 |
//! | 线段 | 图案+相机 | 实例 | 6 顶点 × N 实例 |
//! | 点 | 图案+相机 | 实例 | 6 顶点 × N 实例 |
//! | 标签 | 图集+屏幕 | 实例 | 6 顶点 × N 实例 |
//!
//! 三条矢量管线共用同一个绑定组，因此图层之间只切换管线；只有图案纹理变化时才
//! 需要重建绑定组（`PlotPass::set_image`）。

use bytemuck::{Pod, Zeroable};

use crate::gpu::frame::DEPTH_FORMAT;
use crate::scene::icons::IconInstance;
use crate::scene::plot::{BlendMode, PlotLineInstance, PlotPointInstance, PlotVertex};

/// 瓦片、地球与图标着色器共用的相机 uniform，恰好 80 字节。
///
/// `#[repr(C)]` + `Pod` 保证它与 WGSL 侧的 `struct Camera` 内存布局一致；80 字节
/// 也是 uniform 缓冲最小对齐要求（16 字节）的整数倍。
///
/// 注意：**不要**给它加字段。瓦片/地球/图标三条管线的着色器都按这个 80 字节布局
/// 编译，多出的字段会让矢量绘图需要的屏幕尺寸与深度偏移挤不进来——那正是
/// [`PlotUniform`] 单独存在的原因。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct CameraUniform {
    /// 列主序的 view-projection 矩阵（`proj * view`）。
    pub view_proj: [[f32; 4]; 4],
    /// 视点位置，`xyz` 有效；`w` 固定为 1.0 以保持 16 字节对齐。
    pub eye: [f32; 4],
}

impl CameraUniform {
    /// 由矩阵与视点构造 uniform；`eye` 的 `w` 分量补 1.0。
    ///
    /// `to_cols_array_2d` 输出的正是列主序二维数组，与 WGSL 的 `mat4x4<f32>`
    /// 内存布局逐字节一致，不需要转置。
    pub fn new(view_proj: glam::Mat4, eye: [f32; 3]) -> Self {
        Self {
            view_proj: view_proj.to_cols_array_2d(),
            eye: [eye[0], eye[1], eye[2], 1.0],
        }
    }
}

/// 三条矢量管线共用的 uniform：相机 + 视口 + 深度偏移 + 地平线（共 128 字节）。
///
/// 故意与 [`CameraUniform`] 分开：瓦片、地球与图标的着色器仍然保持它们精确的
/// 80 字节布局，因此"屏幕相对的点尺寸/线宽"这类新增量不会反过来破坏那三条管线。
///
/// 不变量：`screen` 的 `zw` 恒为 `xy` 的倒数（`xy` 至少 1.0），`depth_bias` 的
/// `w` 恒为 0.0。这两条由 [`Self::new`] 保证，着色器可以直接用而不必再判断。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct PlotUniform {
    /// 列主序的 view-projection 矩阵。
    pub view_proj: [[f32; 4]; 4],
    /// 视点位置，`xyz` 有效，`w = 1.0`。
    pub eye: [f32; 4],
    /// `xy` = 视口尺寸（物理像素），`zw` = 它的倒数。
    pub screen: [f32; 4],
    /// 填充 / 线段 / 点各自的裁剪空间深度偏移（`w` 的比例）。
    pub depth_bias: [f32; 4],
    /// `x = min_radius / |eye|`，`y = 垂直焦距（像素）`；用于标绘着色器
    /// 的地平线剔除与像素半径换算。
    pub horizon: [f32; 4],
}

impl PlotUniform {
    /// 由相机、视口尺寸与三个深度偏移构造 uniform。
    ///
    /// `screen` 的倒数在这里一次算好（`max(1.0)` 防除零）：着色器里每个实例都要
    /// 用它把像素尺寸换算成裁剪空间，放在 CPU 侧可以省掉逐顶点的除法。
    /// `depth_bias` 的第四个分量填 0.0，仅为对齐。
    pub fn new(
        view_proj: glam::Mat4,
        eye: [f32; 3],
        screen: [f32; 2],
        depth_bias: [f32; 3],
        horizon_cos: f32,
        focal_px: f32,
    ) -> Self {
        Self {
            view_proj: view_proj.to_cols_array_2d(),
            eye: [eye[0], eye[1], eye[2], 1.0],
            screen: [
                screen[0],
                screen[1],
                1.0 / screen[0].max(1.0),
                1.0 / screen[1].max(1.0),
            ],
            depth_bias: [depth_bias[0], depth_bias[1], depth_bias[2], 0.0],
            horizon: [horizon_cos, focal_px, 0.0, 0.0],
        }
    }
}

/// 图标实例的属性布局：中心+尺寸、朝向+动画相位、颜色、图集 UV、附加参数。
///
/// 全部用 `Float32x4`：图标的每个属性都希望与 vec4 对齐，这样在 WGSL 侧可以直接
/// 声明为 `@location(n) attr: vec4<f32>`，不必处理标量/vec3 的对齐规则。
const ICON_ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    // 0：中心 `(x, y)` 与尺寸 `(w, h)`，世界单位。
    0 => Float32x4,
    // 1：朝向与动画相位（公告板旋转、脉冲相位）。
    1 => Float32x4,
    // 2：颜色 `(r, g, b, a)`，与纹理相乘。
    2 => Float32x4,
    // 3：图标纹理的 UV 矩形。
    3 => Float32x4,
    // 4：附加参数（按图标类型的自定义含义，例如边框宽度）。
    4 => Float32x4,
];

/// 地球瓦片顶点：相对 ECEF 的位置、椭球法线、瓦片局部 UV，以及纹理数组层号。
///
/// 法线参与片元着色器的简单光照（让球面有立体感）；它来自椭球法线而不是面法线，
/// 因此相邻瓦片之间不会有硬边。
///
/// `pub` 是因为网格构建方（`scene::globe`）在单元测试里要按同一布局检查顶点
/// 大小；层号同样是 `Uint32`，理由与瓦片实例相同。
pub const GLOBE_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    // 0：ECEF 位置（米）。注意是 `f32`，但已经是"相对渲染原点"的坐标。
    0 => Float32x3,
    // 1：椭球法线（单位向量），用于光照与背面判断。
    1 => Float32x3,
    // 2：瓦片局部 UV，线性对应于 Mercator 行坐标（见 `tile_lat_at`）。
    2 => Float32x2,
    // 3：纹理数组层号。
    3 => Uint32,
];

/// 填充顶点：世界位置 + 颜色 +（第二组）颜色/描边参数 + 图案 UV。
///
/// 顶点而非实例：填充几何的每个三角形顶点都不同（多边形三角化结果），无法用少量
/// 实例属性描述。
///
/// 前两个 `Float32x4` 让"填充色"和"描边色/透明度"各占一个 vec4，避免在着色器里
/// 拆包；最后的 UV 用于 `FillStyle::Image`，纯色填充会把 UV 指向 1×1 白图。
const PLOT_FILL_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    // 0：世界位置（平面米或 ECEF 相对坐标，取决于场景模式）。
    0 => Float32x3,
    // 1：填充色 `(r, g, b, a)`。
    1 => Float32x4,
    // 2：描边色与描边宽度（`w` 为像素宽度，0 表示不描边）。
    2 => Float32x4,
    // 3：图案 UV；纯色填充指向 1×1 白图。
    3 => Float32x2,
];

/// 线段实例：`a`（xyz + 半线宽，像素）、`b`（xyz）、颜色、虚线参数。
///
/// 端点在世界空间，宽度在屏幕空间：这要求顶点着色器先把两个端点投影到屏幕，再
/// 在屏幕空间按像素宽度挤出四边形——这也是虚线能按屏幕长度计算的原因。
///
/// 半线宽用**像素**而不是世界单位：这样线宽在任意缩放下看起来一致，也避免了
/// 世界单位在高纬被拉扁的问题。虚线参数打包在第四个 vec4 里。
const PLOT_LINE_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    // 0：端点 A 的 `(x, y, z)` 与半线宽（像素）。
    0 => Float32x4,
    // 1：端点 B 的 `(x, y, z)`；`w` 未使用，仅为对齐。
    1 => Float32x4,
    // 2：颜色 `(r, g, b, a)`。
    2 => Float32x4,
    // 3：虚线参数（实线段长度、间隔长度、相位、端帽标志）。
    3 => Float32x4,
];

/// 点实例：中心（xyz + 直径，像素）、颜色、形状参数。
///
/// 直径是像素单位，因此标记在放大时不会跟着地面变大；这是态势标记的常见期望
/// （标记大小表达"类型"，而不是"地理范围"）。
///
/// 直径同样是像素单位；形状参数（圆/方/三角等）在片元着色器里作为 SDF 的选择
/// 依据，因此不需要为每种形状建一条管线。
const PLOT_POINT_ATTRIBUTES: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
    // 0：中心 `(x, y, z)` 与直径（像素）。
    0 => Float32x4,
    // 1：颜色 `(r, g, b, a)`。
    1 => Float32x4,
    // 2：形状参数（形状编号、旋转角、描边宽度）。
    2 => Float32x4,
];

pub fn icon_instance_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        // 每个图标一个实例；步长等于 `IconInstance` 的大小（5 个 vec4）。
        array_stride: std::mem::size_of::<IconInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &ICON_ATTRIBUTES,
    }
}

/// 地球顶点缓冲布局：`Vertex` 步进，步长等于 `GlobeVertex` 的大小。
///
/// 地球网格是索引绘制，顶点数据只来自这一个缓冲，因此索引 0 就是全部输入。
pub fn globe_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        // 地球网格是普通索引绘制，按顶点步进。
        array_stride: std::mem::size_of::<crate::scene::globe::GlobeVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &GLOBE_ATTRIBUTES,
    }
}

/// 矢量填充的顶点布局（`Vertex` 步进，对应 `PlotVertex`）。
pub fn plot_fill_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        // 填充是三角形列表，按顶点步进。
        array_stride: std::mem::size_of::<PlotVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &PLOT_FILL_ATTRIBUTES,
    }
}

/// 线段的实例布局（`Instance` 步进，对应 `PlotLineInstance`）。
pub fn plot_line_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        // 每条线段一个实例：6 个顶点复用同一份端点数据。
        array_stride: std::mem::size_of::<PlotLineInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &PLOT_LINE_ATTRIBUTES,
    }
}

/// 点的实例布局（`Instance` 步进，对应 `PlotPointInstance`）。
pub fn plot_point_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        // 每个标记一个实例，形状由 SDF 在片元阶段决定。
        array_stride: std::mem::size_of::<PlotPointInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &PLOT_POINT_ATTRIBUTES,
    }
}

/// 瓦片/地球共用的 bind group 布局，三个绑定：
///
/// - `binding 0`：相机 uniform（`CameraUniform`，80 字节），顶点与片元都可见；
/// - `binding 1`：`D2Array` 纹理（128 层瓦片图集），仅片元可见；
/// - `binding 2`：过滤采样器，仅片元可见。
///
/// `min_binding_size: None` 表示不校验最小尺寸——布局与缓冲都由同一份代码创建，
/// 尺寸不匹配属于编程错误，会在绑定时被 wgpu 的校验层直接报出来。
///
/// 之所以让地球复用同一份布局：地球着色器同样需要 UBO + 纹理数组 + 采样器，
/// 共用布局意味着同一块 128 层图集能同时服务平面与地球两条路径，省掉一次纹理
/// 拷贝。`D2Array` 视图维度必须与 `TileArray::view` 一致，否则绑定时报错。
pub fn tile_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        // 三个绑定：0 相机 UBO，1 `D2Array` 纹理（128 层图集），2 过滤采样器。
        // 地球管线复用这份布局，所以同一块图集能同时服务两种场景模式。
        label: Some("ew_gis tile bind group layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// 图标 bind group 布局：相机 uniform、`D2` 图标纹理、过滤采样器。
///
/// 采样器类型是 `Filtering`（支持线性插值），与纹理声明的
/// `TextureSampleType::Float { filterable: true }` 必须配对；两者不匹配是
/// wgpu 最常见的绑定错误之一。
///
/// 与瓦片布局的唯一差别是视图维度（`D2` 而非 `D2Array`）：图标图集是一张普通
/// 二维纹理，图标之间靠 UV 而非层号区分。
pub fn icon_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        // 与瓦片布局同构，但纹理是普通 `D2`（图标图集），不是数组。
        // 图标之间靠 UV 区分，因此不需要层号。
        label: Some("ew_gis icon bind group layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// 建一个只含单个 bind group 的管线布局。
///
/// `immediate_size: 0` 表示不使用 push constant（immediate data）：WebGPU 基线
/// 里没有这个能力，因此所有逐帧数据都走 uniform 缓冲。
fn pipeline_layout(
    device: &wgpu::Device,
    label: &str,
    bind_group_layout: &wgpu::BindGroupLayout,
) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(bind_group_layout)],
        immediate_size: 0,
    })
}

/// 矢量绘图的 bind group 布局：一个 `PlotUniform`、图案纹理、采样器。
///
/// 图案纹理的默认内容是 1×1 白图，因此纯色填充也走这条管线：采样白色再乘颜色
/// 等于不改变颜色，省掉了"有无图案"两条分支与两套管线的维护成本。
///
/// 三条矢量管线共享它，因此切换图层时不需要重绑 bind group——只有图案变化时才
/// 重建绑定组（见 `PlotPass::set_image`）。
pub fn plot_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        // 0 号绑定是 `PlotUniform`（比 `CameraUniform` 多出视口、深度偏移与地平线），
        // 因此矢量管线不能复用瓦片布局，必须单独一份。
        label: Some("ew_gis plot bind group layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ScreenUniform {
    /// `xy` = 宽高（像素），`zw` = 宽高的倒数。
    pub size: [f32; 4],
}

impl ScreenUniform {
    /// 构造视口 uniform，宽高各自 `max(1.0)` 后再取倒数，保证不会出现 `inf`。
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            size: [
                width.max(1.0),
                height.max(1.0),
                1.0 / width.max(1.0),
                1.0 / height.max(1.0),
            ],
        }
    }
}

/// 一个屏幕空间四边形：字形、标签底板与引线都用它。
///
/// 四元组全部是 `Float32x4`（共 64 字节），因此实例缓冲里相邻实例天然 4 字节对齐，
/// 也方便 WGSL 侧一律按 vec4 读取。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct TextInstance {
    /// `xy` = 中心点像素坐标（左上角为原点），`zw` = 像素尺寸。
    pub center_size: [f32; 4],
    /// `x` = 旋转弧度；其余分量为填充（保持 16 字节对齐，暂未使用）。
    pub rot_pad: [f32; 4],
    /// 图集 UV 矩形 `(u0, v0, u1, v1)`；指向白色纹素即可画出实心四边形
    /// （底板与引线就是这样实现的）。
    pub uv_rect: [f32; 4],
    /// 乘到纹理采样结果上的颜色（预乘 alpha 之前）。
    pub color: [f32; 4],
}

/// 标签管线的实例属性：中心+尺寸、旋转、UV、颜色。
///
/// 顺序必须与 [`TextInstance`] 的字段顺序一致，否则旋转会被当作 UV 读取——这类
/// 错误不会报编译错，只会让标签显示成噪声，因此两处修改必须同步。
const TEXT_ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    // 0：中心像素坐标与像素尺寸（左上角为原点）。
    0 => Float32x4,
    // 1：旋转弧度（其余分量为填充）。
    1 => Float32x4,
    // 2：图集 UV 矩形，指向白色纹素即为实心块。
    2 => Float32x4,
    // 3：颜色 `(r, g, b, a)`。
    3 => Float32x4,
];

/// 标签实例缓冲布局（`Instance` 步进，对应 `TextInstance`）。
pub fn text_instance_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        // 每个屏幕控件（字形/底板/引线）一个实例。
        array_stride: std::mem::size_of::<TextInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &TEXT_ATTRIBUTES,
    }
}

/// 标签 bind group 布局：屏幕 uniform + 字形图集（R8，以 RGBA8 承载）+ 采样器。
///
/// 图集只有一张，而且不随帧变化：字形由 `TextEngine` 在 CPU 侧光栅化到固定网格，
/// 因此每帧只需要更新实例列表（屏幕坐标与 UV 矩形）。
///
/// 图集同时服务字形、底板与引线：三者都从同一张图集取 UV，底板与引线用白色纹素，
/// 因此整帧标签只需要一次绘制、一次绑定。
pub fn text_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        // 0 号绑定只有 16 字节的 `ScreenUniform`：标签全部在屏幕空间，
        // 不需要相机矩阵，只需要视口尺寸。
        label: Some("ew_gis text bind group layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// 创建屏幕空间标签管线。
///
/// 与其它管线的最大差别是**深度**：不写深度、比较函数为 `Always`。标签必然覆盖
/// 在它所标注的内容之上，遮挡顺序由 CPU 侧的防重叠（declutter）决定，而不是由
/// 深度缓冲决定；若改回深度测试，贴近地表的标签会被地形吞掉。
///
/// 另一个差别是顶点数据全部在屏幕空间：实例里给的是像素坐标与像素尺寸，着色器
/// 只做一次 NDC 变换，不需要相机矩阵，因此绑定组里只有一个 16 字节的
/// `ScreenUniform`。
pub fn create_text_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        // 标签着色器把屏幕像素换算到裁剪空间，并按 UV 采样字形图集。
        label: Some("ew_gis text shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/text.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        // 一个实例 = 一个屏幕四边形；字形/底板/引线共用同一条管线。
        label: Some("ew_gis text pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(text_instance_layout())],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            // 标签永远压在被标注内容之上；它们的先后顺序由防重叠（declutter）
            // 阶段决定，而不是由深度缓冲决定，因此不写深度且比较函数取 `Always`。
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// 创建图标管线。
///
/// 深度策略是"测但不写 + `LessEqual`"：图标要能被地球/地形遮挡（测），但它自己
/// 是一个四边形广告牌，写深度会让后续图标被前一个四边形挡住边角——那些边角其实
/// 是透明的。`LessEqual` 允许图标贴在它所锚定的表面上而不被判定为更远。
///
/// 图标按绘制顺序叠加，因此同一位置的多个图标会依次混合；这也意味着图标的可见
/// 顺序完全由场景侧的实例排列决定，渲染器不做排序。
pub fn create_icon_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        // 图标着色器负责公告板展开：把实例中心与尺寸展开成朝向相机的四边形。
        label: Some("ew_gis icon shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/icon.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        // 一个实例 = 一个图标四边形；纹理采样后按 alpha 混合叠加。
        label: Some("ew_gis icon pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(icon_instance_layout())],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// 地球表面的背面剔除模式。
///
/// 当前产品只有不透明、相机在地表以上的模式，默认 [`Self::Back`]；
/// `None` 预留给未来的地下相机和 translucency。两者都是预建状态，
/// 运行时只选择管线，不产生逐帧分支或几何重建。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlobeCullMode {
    /// 剔除背面：不透明地表、相机在地表以上。
    #[default]
    Back,
    /// 不剔除：相机在地下或地球透明时需要看到内部/背面。
    None,
}

impl GlobeCullMode {
    /// 映射到 wgpu 的 `cull_mode`。
    pub fn face(self) -> Option<wgpu::Face> {
        match self {
            Self::Back => Some(wgpu::Face::Back),
            Self::None => None,
        }
    }
}

/// 创建地球网格管线。
///
/// 深度写入 + `Less`，且**不剔除背面**：地球是闭合曲面，深度测试本身就会去掉远侧
/// 半球；关掉剔除可以避免裙边或反向绕向的三角形在轮廓处消失（那会在边缘留下一圈
/// 缝隙）。
///
/// 顶点格式是 `GlobeVertex`（位置 + 法线 + UV + 层号），索引为 `Uint32`；网格由
/// `GlobeScene` 在所有可见瓦片之间合并，因此整条管线每帧只有一次绘制调用。
pub fn create_globe_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
    cull_mode: GlobeCullMode,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        // 地球着色器按瓦片局部 UV 采样图集，并把 ECEF 顶点直接变换到裁剪空间。
        label: Some("ew_gis globe shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/globe.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        // 一次索引绘制覆盖整个可见地球（所有瓦片已合并进同一对缓冲）。
        label: Some("ew_gis globe pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(globe_vertex_layout())],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            // 表面与极冠统一为球外 CCW；裙边按边写成朝外的单面索引。
            // `None` 只预留给地下/透明模式。
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: cull_mode.face(),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                // 与瓦片管线相同的 nodata 理由：透明纹素必须与背景混合，
                // 而不是把背景擦掉。
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// 大气光晕管线：与地球共用顶点布局、绑定组与索引缓冲，只改三件事——
/// 顶点沿半径外扩 1.2%（着色器内）、剔除正面、加法混合且不写深度。
///
/// 正面剔除之后只剩远半球。它在地球圆盘以内会被地球的深度测试挡住，只有
/// 超出圆盘的那一圈能通过，于是自然形成一条贴着轮廓的柔和光晕；片元里再按
/// `|dot(N, V)|` 让外缘归零，光晕外面不会出现新的硬边。
///
/// 成本：多一次 draw，且绝大多数片元在深度测试阶段就被丢弃（没有纹理采样），
/// 在 1440p 下通常远低于 0.1 ms。
pub fn create_globe_glow_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        // 与地球管线共用同一个着色器模块，只是入口不同。
        label: Some("ew_gis globe glow shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("shaders/globe.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ew_gis globe glow pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_glow"),
            compilation_options: Default::default(),
            buffers: &[Some(globe_vertex_layout())],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            // 只保留远半球：近半球在正面剔除里被丢掉，否则它会把地球本体盖住。
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Front),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            // 只测试、不写：光晕不能改变后续矢量/图标层的遮挡关系。
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_glow"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                // 片元输出已经乘过 alpha，加法混合即可：光晕只把背景抬亮，
                // 不会在轮廓外再压出一条暗边。
                blend: Some(wgpu::BlendState::ADDITIVE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// 公开的管线布局构造入口，转发到内部 [`pipeline_layout`]。
///
/// 之所以包一层：场景侧（`render::*_pass`）需要自建布局，但不想依赖私有的实现
/// 细节；保留私有函数则让"只支持单 bind group"这一约束留在内部。
pub fn make_pipeline_layout(
    device: &wgpu::Device,
    label: &str,
    bind_group_layout: &wgpu::BindGroupLayout,
) -> wgpu::PipelineLayout {
    pipeline_layout(device, label, bind_group_layout)
}

/// 某个图层合成模式对应的 wgpu 混合状态。
///
/// 四种模式（`Normal`/`Additive`/`Multiply`/`Screen`）覆盖了态势显示常见的叠加
/// 需求；颜色与 alpha 分量分开配置，因为 alpha 的正确合成方式与颜色不同（例如
/// `Multiply` 的颜色是 `dst × src`，但 alpha 仍应是标准 over）。
///
/// 所有模式的颜色运算都是 `Add`：wgpu 只支持"因子相乘再相加"这一种形式，其它
/// 算术（如 min/max）无法用混合状态表达。
///
/// 返回的状态被三条矢量管线共用：模式是管线状态的一部分，因此 `PlotPass` 为每种
/// 模式各建一条管线，绘制时按图层选择。
pub fn blend_state(mode: BlendMode) -> wgpu::BlendState {
    use wgpu::{BlendComponent, BlendFactor, BlendOperation};
    match mode {
        // 普通 over：标准的预乘 alpha 混合，绝大多数图层用它。
        BlendMode::Normal => wgpu::BlendState::ALPHA_BLENDING,
        // 加色：颜色按 `src·a + dst` 累加，alpha 也累加（用于光晕/热力图）。
        BlendMode::Additive => wgpu::BlendState {
            // 颜色：`src·a + dst`，多次叠加会自然饱和成白色。
            color: BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
            // alpha 也累加（而不是 over），这样叠加的透明度代表"累积强度"。
            alpha: BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        },
        // 正片叠底：颜色取 `dst·src`，alpha 仍按 over 处理，避免图案遮住底图。
        BlendMode::Multiply => wgpu::BlendState {
            // 颜色：`dst·src + 0`，即正片叠底。
            color: BlendComponent {
                src_factor: BlendFactor::Dst,
                dst_factor: BlendFactor::Zero,
                operation: BlendOperation::Add,
            },
            // alpha 保持标准 over，否则叠加层会把底图的 alpha 打成 0。
            alpha: BlendComponent::OVER,
        },
        // 滤色：`src + dst·(1−src)`，用于提亮而不溢出。
        BlendMode::Screen => wgpu::BlendState {
            // 颜色：`src + dst·(1−src)`，提亮且不会溢出到 >1。
            color: BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::OneMinusSrc,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent::OVER,
        },
    }
}

/// 三条矢量管线的公共构造函数。
///
/// 这里只负责"把同一套状态套到不同的 WGSL 与顶点布局上"；所有与图元相关的差异
/// （是否写深度、混合模式）都通过参数传入，避免三份几乎相同的 40 行描述符。
///
/// 参数说明：
/// - `label`：同时用作着色器模块与管线的调试标签；
/// - `source`：WGSL 源码（`include_str!` 的编译期常量）；
/// - `buffers`：顶点/实例缓冲布局，填充是顶点步进、线与点是实例步进；
/// - `depth_write`：是否写深度（只有填充写）；
/// - `blend`：图层的合成模式。
///
/// 深度比较固定为 `LessEqual`：顶点着色器会给矢量几何加上一个很小的深度偏移，
/// 加上 `LessEqual` 之后，与瓦片底面共面的矢量几何才能"压过"瓦片而不被判定为
/// 更远。之所以不在管线里配 `DepthBiasState`：偏移量依赖具体相机，只能逐帧算，
/// 因此放在 uniform 里由着色器施加。
fn plot_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
    label: &str,
    source: &'static str,
    buffers: &[Option<wgpu::VertexBufferLayout<'static>>],
    depth_write: bool,
    blend: BlendMode,
) -> wgpu::RenderPipeline {
    // 三条矢量管线共用这个构造流程，只有 WGSL 源码与顶点布局不同。
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            // 形状轮廓是旋转生成的环，绕向不保证一致；与其它管线一样关闭剔除。
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            // 只有填充写深度：线与点的四边形远大于实际图形，写深度会"打洞"。
            depth_write_enabled: Some(depth_write),
            // `LessEqual` 与着色器里的深度偏移配合，让共面的矢量几何压过瓦片底面。
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            // 不用管线级 bias：偏移量依赖相机，只能逐帧在 uniform 里给。
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(blend_state(blend)),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// 多边形/圆/扇区的三角形填充。
///
/// 写深度：填充是同一叠加层里线段的"底座"，线/点要靠 `LessEqual` 判断自己是否
/// 被填充遮住；不写深度的话，多层填充之间的前后关系就完全取决于绘制顺序。
pub fn create_plot_fill_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
    blend: BlendMode,
) -> wgpu::RenderPipeline {
    plot_pipeline(
        device,
        format,
        layout,
        "ew_gis plot fill pipeline",
        // 填充着色器按顶点做透视变换，并按 uniform 里的深度偏移裁剪空间 z。
        include_str!("shaders/plot_fill.wgsl"),
        &[Some(plot_fill_layout())],
        true,
        blend,
    )
}

/// 实例化的屏幕空间线段。
///
/// 不写深度：线条在拐点与交叉处会互相重叠（缎带式挤出的典型现象），按绘制顺序
/// 混合才是期望的观感；写深度会让后画的线段被前一条的"拐角四边形"裁掉。
pub fn create_plot_line_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
    blend: BlendMode,
) -> wgpu::RenderPipeline {
    plot_pipeline(
        device,
        format,
        layout,
        "ew_gis plot line pipeline",
        // 线段着色器把端点投影到屏幕，再按像素半宽挤出缎带四边形。
        include_str!("shaders/plot_line.wgsl"),
        &[Some(plot_line_layout())],
        false,
        blend,
    )
}

/// 实例化的 SDF 点标记。
///
/// 同样不写深度：四边形远大于实际画出的圆盘，写四边形的深度会在圆盘周围"打洞"，
/// 把后面的图标或标签遮掉。SDF 在片元着色器里用距离场裁剪形状，因此一个四边形
/// 可以表达圆/方/三角等多种标记，不必为每种形状建管线。
pub fn create_plot_point_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layout: &wgpu::PipelineLayout,
    blend: BlendMode,
) -> wgpu::RenderPipeline {
    plot_pipeline(
        device,
        format,
        layout,
        "ew_gis plot point pipeline",
        // 点着色器展开面向相机的四边形，形状由片元阶段的 SDF 决定。
        include_str!("shaders/plot_point.wgsl"),
        &[Some(plot_point_layout())],
        false,
        blend,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globe_cull_mode_maps_to_wgpu_state() {
        assert_eq!(GlobeCullMode::Back.face(), Some(wgpu::Face::Back));
        assert_eq!(GlobeCullMode::None.face(), None);
        assert_eq!(GlobeCullMode::default(), GlobeCullMode::Back);
    }
}
