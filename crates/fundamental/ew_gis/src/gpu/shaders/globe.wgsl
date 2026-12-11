// Quadtree LOD globe. One indexed draw over a merged mesh of WGS84 ellipsoid
// tiles; every vertex carries the texture-array layer it must sample, so a
// single `texture_2d_array` bind group serves exact tiles, ancestor fallbacks,
// and the equirectangular polar caps.
//
// 同一份网格还被大气光晕管线复用（`vs_glow`/`fs_glow`）：那条管线把顶点沿
// 半径外扩 1.2%、剔除正面、加法混合，只有超出地球轮廓的一圈能通过深度测试。

struct Camera {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var tiles: texture_2d_array<f32>;
@group(0) @binding(2) var tile_sampler: sampler;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) layer: u32,
};

struct VsOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) world_position: vec3<f32>,
    // Integer varyings must be flat: the whole triangle samples one layer.
    @location(3) @interpolate(flat) layer: u32,
};

// 光晕壳相对地球半径的外扩比例。1.2% 在 600 px 半径下约 7 px 的环宽，
// 足够盖住 1–3 px 的轮廓台阶，又不会让地球看起来"发胖"。
const GLOW_SCALE: f32 = 0.012;
// 低空时把外扩比例收掉：壳层在 1.012R 等于离地 76 km，视点降到几百公里以内
// 时它的"地平线"会比地球本身高出一大截，天空会被整片光晕糊住。用 smoothstep
// 在 1.02R–1.8R 之间淡出，轨道视角全开、贴地视角关闭。
const GLOW_FADE_IN: f32 = 1.02;
const GLOW_FADE_OUT: f32 = 1.8;
// WGS84 长半轴（米），只用来把 `camera.eye` 换算成归一化轨道半径。
const EARTH_SEMI_MAJOR: f32 = 6378137.0;
// 环内 |dot(N, V)| 的归一化上限：地球轮廓处约为 sqrt(2·Δ)≈0.155。
const GLOW_RAMP: f32 = 0.16;
const GLOW_STRENGTH: f32 = 0.55;

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip_position = camera.view_proj * vec4<f32>(in.position, 1.0);
    out.normal = in.normal;
    out.uv = in.uv;
    out.world_position = in.position;
    out.layer = in.layer;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // 纹理数组现在有完整 mip 链，用 `textureSample` 让硬件按屏幕导数选级；
    // 固定 L0（旧写法）在地球边缘的掠射角下必然走样。
    let albedo = textureSample(tiles, tile_sampler, in.uv, i32(in.layer)).rgb;
    let normal = normalize(in.normal);
    let view_dir = normalize(camera.eye.xyz - in.world_position);

    // Even lighting: a situation display has to read the same on every meridian,
    // so there is no sun direction, terminator or night side.
    //
    // 旧版把 rim 的峰值放在轮廓最外 1–2 px（pow(edge, 3)），等于给锯齿描了
    // 一条亮边；这里改成 edge²(1-edge)：峰值移到边缘内侧，轮廓处严格归零。
    // 注意不能再乘一个"边缘压暗"系数——那会在光晕内侧描出一条暗线，反而
    // 把台阶衬得更明显。
    let edge = 1.0 - clamp(dot(normal, view_dir), 0.0, 1.0);
    let rim = edge * edge * (1.0 - edge) * 4.0;
    let color = albedo + vec3<f32>(0.02, 0.05, 0.10) * rim;

    return vec4<f32>(color, 1.0);
}

@vertex
fn vs_glow(in: VsIn) -> VsOut {
    var out: VsOut;
    let orbit = length(camera.eye.xyz) / EARTH_SEMI_MAJOR;
    let scale = 1.0 + GLOW_SCALE * smoothstep(GLOW_FADE_IN, GLOW_FADE_OUT, orbit);
    let position = in.position * scale;
    out.clip_position = camera.view_proj * vec4<f32>(position, 1.0);
    out.normal = in.normal;
    out.uv = in.uv;
    out.world_position = position;
    out.layer = in.layer;
    return out;
}

@fragment
fn fs_glow(in: VsOut) -> @location(0) vec4<f32> {
    let normal = normalize(in.normal);
    let view_dir = normalize(camera.eye.xyz - in.world_position);

    // 正面被剔除，这里只剩远半球：在地球圆盘以内它被地球的深度挡住，
    // 只有圆盘外的一圈能走到这里。轮廓处 |dot|→0，地球边缘处最大。
    let graze = clamp(abs(dot(normal, view_dir)) / GLOW_RAMP, 0.0, 1.0);
    let alpha = graze * graze * GLOW_STRENGTH;

    // 预乘 alpha + 加法混合：光晕把轮廓外的背景抬亮，硬边两侧的亮度差因此变小。
    // 颜色刻意选了偏冷的深蓝，叠在深色星空背景上像大气层，而不是一条描边。
    return vec4<f32>(vec3<f32>(0.16, 0.38, 0.78) * alpha, alpha);
}

