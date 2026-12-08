//! 场景录制器：窗口交换链与离屏截图目标共用同一套录制逻辑。
//!
//! 所有管线都面向相同的 sRGB 颜色格式与 `Depth32Float` 深度格式，因此同一个
//! 录制函数可以同时服务两种目标——这正是窗口显示与截图结果能逐像素一致的原因。
//!
//! 绘制顺序：`Plane` 模式为 瓦片 → 矢量填充 → 矢量线 → 矢量点 → 图标；
//! `Globe` 模式为 地球网格 → 矢量填充 → 矢量线 → 矢量点 → 图标。矢量叠加层
//! 位于底图之上、图标之下，三层矢量共享同一份相机 uniform。

/// 地球网格通道（单个索引绘制）。
pub mod globe_pass;
/// 图标覆盖层通道（实例化广告牌）。
pub mod icon_pass;
/// 矢量绘图通道（填充/线/点三层）。
pub mod plot_icon_pass;
pub mod plot_pass;
/// 屏幕空间标签通道（字形、标签底板、引线）。
pub mod text_pass;
/// 平面瓦片通道（实例化四边形）。
pub mod tile_pass;

use crate::gpu::GpuContext;
use crate::scene::SceneMode;
use crate::scene::globe::GlobeScene;
use crate::scene::icons::IconDemo;
use crate::scene::plot::{PlotCamera, PlotScene};
use crate::tiles::TileSystem;

pub use globe_pass::GlobePass;
pub use icon_pass::IconPass;
pub use plot_icon_pass::PlotIconPass;
pub use plot_pass::PlotPass;
pub use text_pass::TextPass;
pub use tile_pass::TilePass;

/// 五条通道的聚合体，按场景模式选择其中若干条进行录制。
///
/// 平面模式使用 `tile`，地球模式使用 `globe`；`plot`/`icon`/`text` 两种模式都会
/// 用到。`Renderer` 本身不持有场景数据，场景通过 `render` 的参数传入，因此同一
/// 个渲染器可以服务多个场景（例如切换 2D/3D 时无需重建）。
///
/// GPU 生命周期：所有通道在 `new` 中一次性创建，随后常驻显存；它们借用
/// `TileSystem` 的纹理数组视图与 `IconDemo` 的图标纹理，因此字段顺序保证
/// 通道先于（或同时于）被借用的资源释放——实际由 `Renderer` 的持有者统一管理，
/// 不会出现悬空引用。
pub struct Renderer {
    /// 平面瓦片通道。
    pub tile: TilePass,
    /// 图标覆盖层通道。
    pub icon: IconPass,
    /// 地球网格通道。
    pub globe: GlobePass,
    /// 矢量绘图通道。
    pub plot: PlotPass,
    /// 标签通道。始终最后绘制，保证标签不被地形或图标遮挡。
    pub text: TextPass,
    /// Dedicated PNG plot-icon pass, installed after the icon atlas exists.
    pub plot_icon: Option<PlotIconPass>,
}

impl Renderer {
    /// 创建全部五条通道。
    ///
    /// `tiles` 提供瓦片纹理数组（平面与地球共用），`icons` 提供图标纹理；
    /// 二者的 `view`/`sampler` 只是被借用，所有权仍在原处。
    pub fn new(gpu: &GpuContext, tiles: &TileSystem, icons: &IconDemo) -> Self {
        let tile = TilePass::new(gpu, gpu.format, &tiles.array.view, &tiles.array.sampler);
        let icon = IconPass::new(gpu, gpu.format, &icons.view, &icons.sampler);
        let globe = GlobePass::new(gpu, gpu.format, &tiles.array.view, &tiles.array.sampler);
        let plot = PlotPass::new(gpu, gpu.format);
        let text = TextPass::new(gpu, gpu.format);
        Self {
            tile,
            icon,
            globe,
            plot,
            text,
            plot_icon: None,
        }
    }

    /// 安装 PNG 标绘图标通道。
    pub fn set_plot_icon_pass(&mut self, pass: PlotIconPass) {
        self.plot_icon = Some(pass);
    }

    /// 写入平面模式的相机（瓦片通道与图标通道共享）。
    pub fn set_plane_camera(&self, gpu: &GpuContext, view_proj: glam::Mat4, eye: [f32; 3]) {
        self.tile.set_camera(gpu, view_proj, eye);
        self.icon.set_camera(gpu, view_proj, eye);
    }

    /// 写入地球模式的相机（地球通道与图标通道共享同一矩阵）。
    pub fn set_globe_camera(&self, gpu: &GpuContext, view_proj: glam::Mat4, eye: [f32; 3]) {
        self.globe.set_camera(gpu, view_proj, eye);
        // 同一相机同时驱动锚定在地球上的图标覆盖层。
        self.icon.set_camera(gpu, view_proj, eye);
    }

    /// 矢量绘图层的相机 uniform 每帧只写一次，供三层矢量绘图共用。
    pub fn set_plot_camera(&self, gpu: &GpuContext, camera: &PlotCamera) {
        self.plot.set_camera(gpu, camera);
    }

    /// 每个可见的世界副本写一份矢量相机（仅 2D）：每个副本都需要自己的
    /// uniform，没有相机的副本会被跳过。
    pub fn set_plot_cameras(&self, gpu: &GpuContext, cameras: &[PlotCamera]) {
        self.plot.set_cameras(gpu, cameras);
    }

    /// 把平面瓦片实例上传到瓦片通道。
    ///
    /// `plane` 提供实例字节与数量；数量超过通道上限时由 `TilePass::upload`
    /// 自行截断，这里不再重复判断。
    pub fn upload_tiles(&mut self, gpu: &GpuContext, plane: &crate::scene::plane::PlaneScene) {
        self.tile
            .upload(gpu, plane.instance_bytes(), plane.instances.len());
    }

    /// 上传文档当前的活动位图，供 `FillStyle::Image` 使用。
    ///
    /// `id` 用于标识图案（同时作为缓存键的一部分），`image` 携带像素与修订号。
    pub fn set_plot_image(
        &mut self,
        gpu: &GpuContext,
        id: crate::scene::plot::ImagePatternId,
        image: &crate::scene::plot::ImagePattern,
    ) {
        self.plot.set_image(gpu, id, image);
    }

    /// 设置本帧图标实例数量。
    pub fn set_icon_count(&mut self, count: usize) {
        self.icon.set_count(count);
    }

    /// 录制一整帧：开启一个渲染通道，清屏后按场景模式依次绘制。
    ///
    /// 参数：
    /// - `encoder`：外部创建的命令编码器，本函数只提交渲染通道，不 `finish`；
    /// - `color_view`：交换链当前帧视图或离屏颜色视图；
    /// - `depth_view`：与之同尺寸的深度视图；
    /// - `mode`：选择平面或地球的底图通道；
    /// - `plot`/`icons`/`globe`：三个场景的只读数据；
    /// - `plot_copies`：2D 下需要绘制的世界副本数（跨子午线时可为 2）。
    ///
    /// 深度附件用 `Discard` 存储：深度只在通道内部有效，不需要跨帧保留，
    /// 这也省掉了一次显式的全屏清除带宽。
    pub fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        mode: SceneMode,
        plot: &PlotScene,
        icons: &IconDemo,
        globe: &GlobeScene,
        plot_copies: usize,
    ) {
        let color_attachments = [Some(wgpu::RenderPassColorAttachment {
            view: color_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: 0.006,
                    g: 0.010,
                    b: 0.020,
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
        })];
        let depth_stencil_attachment = wgpu::RenderPassDepthStencilAttachment {
            view: depth_view,
            depth_ops: Some(wgpu::Operations {
                // 1.0 是标准 [0,1] 深度范围的远值：先清成最远，`Less` 比较
                // 才能让第一个片元通过。
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Discard,
            }),
            stencil_ops: None,
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ew_gis scene pass"),
            color_attachments: &color_attachments,
            depth_stencil_attachment: Some(depth_stencil_attachment),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        match mode {
            SceneMode::Plane => {
                self.tile.draw(&mut pass);
                self.plot.draw(&mut pass, plot, plot_copies);
                if let Some(plot_icon) = &self.plot_icon {
                    plot_icon.draw(&mut pass);
                }
                self.icon.draw(&mut pass, &icons.buffer);
                self.text.draw(&mut pass);
            }
            SceneMode::Globe => {
                self.globe.draw(&mut pass, globe);
                self.plot.draw(&mut pass, plot, plot_copies);
                if let Some(plot_icon) = &self.plot_icon {
                    plot_icon.draw(&mut pass);
                }
                self.icon.draw(&mut pass, &icons.buffer);
                self.text.draw(&mut pass);
            }
        }
    }

    /// 每帧的 draw call 数量统计。
    ///
    /// 底图（瓦片或地球）1 次 + 每个世界副本的矢量绘制范围 + 图标 1 次 +
    /// 标签 1 次，即固定开销 3 次。没有几何的层会跳过自己的绘制，所以
    /// `plot_draws` 来自场景的绘制分组（`PlotScene::groups`），而不是无条件
    /// 按 3 层计算；这里的返回值因此是上界估计而非精确计数。
    ///
    /// `_mode` 不参与计算：平面与地球的绘制次数相同。
    pub fn draw_calls(_mode: SceneMode, plot_copies: usize, plot_draws: u32) -> u32 {
        3 + plot_draws * plot_copies.max(1) as u32
    }
}
