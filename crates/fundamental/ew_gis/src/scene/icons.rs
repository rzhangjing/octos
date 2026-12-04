//! 1024 个实例化、带贴图的图标四边形。每个实例携带由四元数构造的完整
//! `T * R * S` 矩阵；演示程序让三个欧拉轴同时旋转，因此透视相机会看到
//! 有前后缩短与侧倾的图像，而不只是平面内旋转。
//!
//! 这一层是“压力演示”而非业务功能：它把实例缓冲、切线坐标系与环绕处理
//! 放在一起验证，`plot` 的图标元素复用的是同一套图集与实例布局。
//!
//! # 两种模式的差别
//!
//! * **2D 平面**：实例位置是相对相机中心的平面偏移，离面高度固定为
//!   [`demo_altitude`]；经度差按一个地球周长取模，避免跨接缝时跳变。
//! * **3D 地球**：实例位置是椭球表面点（抬升若干米），并左乘一个
//!   `(east, north, up)` 切空间旋转；背向相机的图标被缩成零尺寸以省掉
//!   片元着色。
//!
//! 两条路径共用同一个实例缓冲与调色板，因此切换场景模式时视觉风格连续。
//!
//! # 实例布局
//!
//! `IconInstance` 是 `repr(C)` 的 80 字节结构（模型矩阵 64 字节 + 颜色
//! 16 字节），`ICON_COUNT` 个实例共 80 KiB，每帧整体重写。之所以每帧
//! 重写而不是增量更新：旋转动画让每个实例每帧都变，增量更新反而更贵。
//!
//! # 演示参数
//!
//! | 常量 | 值 | 约束 |
//! |------|----|------|
//! | `ICON_COUNT` | 1024 | 32×32 网格，正好铺满默认视野 |
//! | `ICON_TEXTURE_SIZE` | 256 | 足以画出五角星与圆环的细节 |
//! | `ICON_ALTITUDE_MAX` | 150 km | 防止拉远后图标飞出瓦片层 |
//!
//! 调色板与相位常量写死在函数里而不是做成配置：它们只服务演示，真正的
//! 业务图标颜色由 `plot` 的 `CommonStyle` 决定。

use bytemuck::{Pod, Zeroable};
use glam::{EulerRot, Mat3, Mat4, Quat, Vec3};

use crate::gpu::GpuContext;
use crate::math::camera::{GlobeCamera, PlaneCamera};
use crate::math::geo::{EARTH_CIRCUMFERENCE, Ellipsoid, lonlat_to_plane};

/// 演示图标的实例数量。1024 足以填满一个中等视口，同时只占约 72 KiB
/// 实例缓冲。
pub const ICON_COUNT: usize = 1024;
/// 演示图标纹理边长，单位像素。
pub const ICON_TEXTURE_SIZE: u32 = 256;
/// 2D 图标叠层的最大离面高度，单位米。
///
/// 上限防止相机拉远后图标浮到瓦片上方几十公里、在透视下明显错位。
const ICON_ALTITUDE_MAX: f32 = 150_000.0;

/// 给定眼高时，2D 图标叠层相对瓦片平面的离面高度。
///
/// 取眼高的 1.5%，并夹在 `[500 m, 150 km]`：太近会与瓦片共面产生 z 冲突
/// （半透明填充会把图标“打洞”），太远则在斜视时明显错位。
///
/// 矢量绘图通道共用这个高度，并据此限制裁剪空间的深度偏移，保证先绘制
/// 的半透明填充永远无法把图标通道挤出去（图标最后绘制且不写深度）。
///
/// 线性项 0.015 的含义：相机在 9 km 高时图标离面约 135 m，恰好高于瓦片
/// 的 z 抖动幅度；低于 `500 m` 的下限保证贴地视角也有分离量。
pub fn demo_altitude(height_m: f32) -> f32 {
    (height_m * 0.015).clamp(500.0, ICON_ALTITUDE_MAX)
}

/// 单个图标的 GPU 实例数据。
///
/// `repr(C)` + `Pod` 使其可以直接按字节上传到顶点缓冲；布局必须与
/// `icons.wgsl` 中的 `Instance` 结构逐字段一致。
///
/// 模型矩阵是列主序（`Mat4::to_cols_array_2d` 的天然输出），因此着色器里
/// 用 `mat4x4<f32>` 直接乘即可，无需转置；颜色是乘到采样值上的 RGBA，
/// alpha 同时充当整体不透明度（背景与光晕都会随之淡出）。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct IconInstance {
    /// 模型矩阵，列主序，把单位四边形变换到世界空间。
    pub model: [[f32; 4]; 4],
    /// 乘到纹理采样上的颜色（RGBA）。
    pub color: [f32; 4],
}

/// 图标演示场景：一张程序生成的纹理 + 一个实例缓冲。
///
/// 纹理是程序生成的（[`generate_icon`]），因此不依赖任何外部资源文件，
/// 在无网络的验收环境里也能跑。实例缓冲与 `plot` 的图标实例布局相同，
/// 但这里演示的是“自由旋转的贴图四边形”，不是屏幕朝向的态势符号。
///
/// 三个并行向量 `positions`/`lonlats`/`sizes` 按实例下标对齐：2D 模式用
/// `positions`（平面坐标，避免每帧重复换算），3D 模式用 `lonlats`（地理
/// 锚点）与 `sizes`（世界尺寸）。两者不能互相推导——平面投影在 3D 模式
/// 下没有意义，反之亦然。
pub struct IconDemo {
    /// 拥有 GPU 纹理；绑定组使用的是 `view`。
    ///
    /// 字段本身只用于保持纹理存活，代码不会直接读取，因此豁免 `dead_code`。
    #[allow(dead_code)]
    pub texture: wgpu::Texture,
    /// 纹理视图，绑定组引用它。
    pub view: wgpu::TextureView,
    /// 线性过滤、边缘钳制的采样器。
    pub sampler: wgpu::Sampler,
    /// CPU 侧实例数组，每帧更新后整体上传。
    pub instances: Vec<IconInstance>,
    /// GPU 实例缓冲，容量为 [`ICON_COUNT`]。
    pub buffer: wgpu::Buffer,
    /// 每个图标在平面坐标系中的位置（2D 模式使用）。
    positions: Vec<[f64; 2]>,
    /// 每个图标的地理锚点，地球模式复用。
    lonlats: Vec<[f64; 2]>,
    /// 每个图标的世界尺寸，单位米。
    sizes: Vec<f32>,
}

impl IconDemo {
    /// 创建演示场景：生成纹理、采样器、实例缓冲，并铺开 32×32 的图标网格。
    ///
    /// 网格以默认的东亚视图为中心，间距 2.15° 经度 × 1.25° 纬度，正好
    /// 覆盖相机初始视野；每个图标的尺寸由哈希噪声在
    /// `[78 km, 122 km]` 间抖动，避免看起来像规则的棋盘。
    pub fn new(gpu: &GpuContext) -> Self {
        let pixels = generate_icon(ICON_TEXTURE_SIZE);
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ew_gis icon texture"),
            size: wgpu::Extent3d {
                width: ICON_TEXTURE_SIZE,
                height: ICON_TEXTURE_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ICON_TEXTURE_SIZE * 4),
                rows_per_image: Some(ICON_TEXTURE_SIZE),
            },
            wgpu::Extent3d {
                width: ICON_TEXTURE_SIZE,
                height: ICON_TEXTURE_SIZE,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ew_gis icon sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ew_gis icon instances"),
            size: (ICON_COUNT * std::mem::size_of::<IconInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // 以默认东亚视图为中心的 32×32 网格。位置锚定在世界坐标（而非
        // 屏幕坐标）上，因此平移地图时演示图标跟着地图移动。图标刻意
        // 保持较小，让下方的瓦片网格与海岸线仍然可读。
        let mut positions = Vec::with_capacity(ICON_COUNT);
        let mut lonlats = Vec::with_capacity(ICON_COUNT);
        let mut sizes = Vec::with_capacity(ICON_COUNT);
        let grid = 32.0f64;
        for index in 0..ICON_COUNT {
            let gx = (index % 32) as f64;
            let gy = (index / 32) as f64;
            // 把网格索引映射到以 (120°, 30°) 为中心的经纬度。
            let lon = 120.0 + (gx - (grid - 1.0) * 0.5) * 2.15;
            let lat = 30.0 + (gy - (grid - 1.0) * 0.5) * 1.25;
            positions.push(lonlat_to_plane(lon, lat));
            lonlats.push([lon, lat]);
            // 廉价的确定性“噪声”：sin 哈希只用于让尺寸看起来参差，
            // 不要求统计性质，也不参与任何几何计算。
            let wobble = ((index as f32 * 12.9898).sin() * 0.5 + 0.5).abs();
            sizes.push(78_000.0 + wobble * 44_000.0);
        }

        Self {
            texture,
            view,
            sampler,
            instances: vec![IconInstance::zeroed(); ICON_COUNT],
            buffer,
            positions,
            lonlats,
            sizes,
        }
    }

    /// 每帧更新 2D 模式下所有实例的模型矩阵与颜色，并上传到 GPU。
    ///
    /// 图标在世界空间的尺寸随相机高度线性缩放（`height / 9e6`），从而在
    /// 整个缩放范围内保持大致恒定的屏幕大小；离面高度由
    /// [`demo_altitude`] 给出。经度偏移按一个地球周长取模，避免相机跨过
    /// 日期变更线时图标整圈跳变。
    ///
    /// 复杂度 O(ICON_COUNT)，即固定 1024 次矩阵构造。
    pub fn update(&mut self, gpu: &GpuContext, camera: &PlaneCamera, time: f32) {
        let center = lonlat_to_plane(camera.center_lon, camera.center_lat);
        // 让演示图标在整个缩放范围内保持大致恒定的屏幕尺寸、并略微浮在
        // 平面之上。
        let size_scale = (camera.height / 9_000_000.0) as f32;
        let altitude = demo_altitude(camera.height as f32);
        /// 六色调色板：高亮度、低饱和，叠在瓦片上仍然可读。
        const PALETTE: [[f32; 3]; 6] = [
            [0.38, 0.92, 1.00],
            [1.00, 0.76, 0.30],
            [0.55, 1.00, 0.62],
            [1.00, 0.42, 0.58],
            [0.78, 0.67, 1.00],
            [1.00, 0.95, 0.82],
        ];

        for (index, instance) in self.instances.iter_mut().enumerate() {
            let position = self.positions[index];
            // 把一个世界的宽度取模，让图标留在相机正在看的那一份拷贝里，
            // 而不是在视线跨过日期变更线时整圈跳走。
            let mut east = position[0] - center[0];
            east -= (east / EARTH_CIRCUMFERENCE).round() * EARTH_CIRCUMFERENCE;
            let relative = Vec3::new(east as f32, (position[1] - center[1]) as f32, altitude);

            // 三个轴用不同的速度与相位旋转，避免所有图标同步旋转。
            let phase = index as f32;
            let rx = time * 0.58 + phase * 0.137 + (phase * 0.71).sin() * 0.85;
            let ry = time * 0.81 + phase * 0.093 + (phase * 0.37).cos() * 0.70;
            let rz = time * 0.43 + phase * 0.618;
            let rotation = Quat::from_euler(EulerRot::XYZ, rx, ry, rz);
            let scale = self.sizes[index] * size_scale;
            let model = Mat4::from_scale_rotation_translation(
                Vec3::new(scale, scale, 1.0),
                rotation,
                relative,
            );

            let color = PALETTE[index % PALETTE.len()];
            // 0.78~1.0 的缓慢脉动，让画面有生命感又不至于闪烁刺眼。
            let pulse = 0.78 + 0.22 * (time * 1.7 + phase * 0.31).sin().abs();
            instance.model = model.to_cols_array_2d();
            instance.color = [color[0], color[1], color[2], pulse];
        }

        gpu.queue
            .write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.instances));
    }

    /// 地球叠层：同样的 1024 个实例，锚定到 WGS84 表面并使用切空间坐标系
    /// （`east`、`north`、`up`），局部仍做三轴旋转。缩放由相机的
    /// 米/像素比推导，因此环绕/缩放时图标保持大致恒定的屏幕尺寸。
    ///
    /// 位于球体背面的图标会被缩成零尺寸并清零颜色（而不是写入 `NaN`
    /// 或负缩放），这样顶点着色器输出退化三角形、片元不会被执行。
    pub fn update_globe(
        &mut self,
        gpu: &GpuContext,
        camera: &GlobeCamera,
        ellipsoid: Ellipsoid,
        viewport_height: f64,
        time: f32,
    ) {
        /// 与 2D 模式相同的六色调色板，保持两种模式视觉一致。
        const PALETTE: [[f32; 3]; 6] = [
            [0.38, 0.92, 1.00],
            [1.00, 0.76, 0.30],
            [0.55, 1.00, 0.62],
            [1.00, 0.42, 0.58],
            [0.78, 0.67, 1.00],
            [1.00, 0.95, 0.82],
        ];

        // 表面到相机的距离（至少 10 km，避免相机贴地时 mpp 为 0）。
        let surface_gap = (camera.distance - ellipsoid.a).max(10_000.0);
        // 米/像素 = 2 * gap * tan(fov/2) / 视口高度。
        let mpp = 2.0 * surface_gap * (camera.fov_y_deg.to_radians() * 0.5).tan()
            / viewport_height.max(1.0);
        // 每个图标约 16 px。
        let base_scale = (16.0 * mpp) as f32;

        let eye = camera.eye_ecef(ellipsoid);
        for (index, instance) in self.instances.iter_mut().enumerate() {
            // 地理锚点在构造时就固定。曾尝试在这里由相机 yaw/pitch 推导，
            // 结果图标会跟着地球一起转，因此改为固定的经纬度。
            let [lon, lat] = self.lonlats[index];

            let scale =
                base_scale * (0.72 + 0.5 * ((index as f32 * 12.9898).sin() * 0.5 + 0.5).abs());
            // 离面高度随尺寸增长，并夹在 `[2 km, 80 km]`，避免大图标扎进
            // 地表或飘得过远。
            let altitude = (scale as f64 * 0.5).clamp(2_000.0, 80_000.0);
            let position = ellipsoid.point(lon, lat, altitude);

            let up64 = ellipsoid.normal(lon, lat);
            let up = Vec3::new(up64[0] as f32, up64[1] as f32, up64[2] as f32);
            // east = 世界 Z 轴 × up；north = up × east。用 Z 轴而不是固定
            // 经线，保证两极附近也尽可能得到有效基（退化时用 zero 兜底）。
            let east = Vec3::Z.cross(up).normalize_or_zero();
            let north = up.cross(east);
            let tangent = Quat::from_mat3(&Mat3::from_cols(east, north, up));

            // 把球体背面的图标藏起来，避免透过地球看到。
            let to_eye = [
                eye[0] - position[0],
                eye[1] - position[1],
                eye[2] - position[2],
            ];
            if up64[0] * to_eye[0] + up64[1] * to_eye[1] + up64[2] * to_eye[2] <= 0.0 {
                instance.model = Mat4::from_scale(Vec3::ZERO).to_cols_array_2d();
                instance.color = [0.0, 0.0, 0.0, 0.0];
                continue;
            }

            // 与 2D 路径相同的三轴旋转与相位，只是再左乘切空间旋转。
            let phase = index as f32;
            let rx = time * 0.58 + phase * 0.137 + (phase * 0.71).sin() * 0.85;
            let ry = time * 0.81 + phase * 0.093 + (phase * 0.37).cos() * 0.70;
            let rz = time * 0.43 + phase * 0.618;
            let local = Quat::from_euler(EulerRot::XYZ, rx, ry, rz);
            let rotation = tangent * local;

            let translation = Vec3::new(position[0] as f32, position[1] as f32, position[2] as f32);
            let model = Mat4::from_scale_rotation_translation(
                Vec3::new(scale, scale, 1.0),
                rotation,
                translation,
            );

            let color = PALETTE[index % PALETTE.len()];
            let pulse = 0.78 + 0.22 * (time * 1.7 + phase * 0.31).sin().abs();
            instance.model = model.to_cols_array_2d();
            instance.color = [color[0], color[1], color[2], pulse];
        }

        gpu.queue
            .write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.instances));
    }
}

/// 程序化的罗盘/星形图标：透明背景、一个圆环与柔和光晕。alpha 边缘在
/// 纹理空间里做抗锯齿。
///
/// 逐像素构造：`r` 是到中心的归一化半径，`theta` 是极角。五角星轮廓用
/// `cos(5θ)` 的绝对值调制半径，因此不需要存储多边形顶点；圆环与光晕
/// 分别是两条 `smoothstep` 带。整个函数是一次 O(size²) 的双重循环，
/// 只在启动时执行一次。
///
/// 输出的四个通道都是 `[0, 1]` 映射到 `u8`：RGB 是预乘过的“颜色 × alpha
/// 之外”的直通颜色（alpha 单独存第 4 通道），因此纹理格式必须是非预乘的
/// `Rgba8UnormSrgb`，否则半透明边缘会在采样时偏亮。
///
/// 复杂度：`size²` 次 `smoothstep` 与三角运算；256² 时约 6.5 万次迭代，
/// 启动耗时可忽略。
fn generate_icon(size: u32) -> Vec<u8> {
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    let half = size as f32 * 0.5;
    for y in 0..size {
        for x in 0..size {
            // 像素中心相对中心的归一化坐标，范围约 [-1, 1]。
            let px = (x as f32 + 0.5 - half) / half;
            let py = (y as f32 + 0.5 - half) / half;
            let r = (px * px + py * py).sqrt();
            let theta = py.atan2(px);

            // 五角星轮廓：半径在 0.30~0.59 之间随角度交替变化。
            let star_edge = 0.30 + 0.29 * (5.0 * theta).cos().abs().powf(0.70);
            // 一个像素对应的归一化宽度，用于抗锯齿过渡带。
            let aa = 2.0 / half;
            // 星形内部为 1；`smoothstep` 的边界故意反序，使 r 小于边缘时
            // 得到 1、大于边缘时得到 0。
            let star_alpha = smoothstep(star_edge + aa, star_edge - aa, r);
            // 半径约 0.79 处的一条细圆环。
            let ring_alpha = 1.0 - smoothstep(0.020, 0.034, (r - 0.79).abs());
            // 中心附近的柔光。
            let glow = (1.0 - smoothstep(0.30, 0.95, r)) * 0.22;
            let core_alpha = smoothstep(0.23, 0.15, r);
            let alpha = (star_alpha.max(ring_alpha) * 0.96 + glow).min(1.0);

            // 颜色：外圈偏青，中心偏暖白。
            let warm = (1.0 - smoothstep(0.0, 0.55, r)) * 0.85 + core_alpha * 0.15;
            let base = [0.30 + warm * 0.70, 0.88 + warm * 0.08, 1.00 - warm * 0.25];
            let core_mix = core_alpha * 0.75;
            let color = [
                base[0] * (1.0 - core_mix) + 1.0 * core_mix,
                base[1] * (1.0 - core_mix) + 0.98 * core_mix,
                base[2] * (1.0 - core_mix) + 0.82 * core_mix,
            ];

            let index = ((y * size + x) * 4) as usize;
            pixels[index] = (color[0].clamp(0.0, 1.0) * 255.0) as u8;
            pixels[index + 1] = (color[1].clamp(0.0, 1.0) * 255.0) as u8;
            pixels[index + 2] = (color[2].clamp(0.0, 1.0) * 255.0) as u8;
            pixels[index + 3] = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    pixels
}

/// 经典 Hermite 平滑阶跃：`x <= edge0` 返回 0，`x >= edge1` 返回 1，
/// 中间用三次多项式过渡。
///
/// `edge0 == edge1` 时退化为硬阶跃（否则会除零）。这里允许 `edge0 > edge1`
/// （即“反向”平滑），图标生成正依赖这一点来表达“半径越小越不透明”。
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < f32::EPSILON {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
