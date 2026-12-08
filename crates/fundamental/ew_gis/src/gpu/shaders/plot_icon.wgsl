// Instanced PNG icon quads. Geometry is a static unit quad in a VBO and a
// static index buffer; only the per-icon instance data changes.

struct Screen {
    size: vec4<f32>,
};

@group(0) @binding(0) var<uniform> screen: Screen;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;

struct IconInstance {
    // xy = center in screen pixels, zw = width/height.
    @location(2) center_size: vec4<f32>,
    @location(3) rotation: f32,
    @location(4) uv_rect: vec4<f32>,
    @location(5) color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(
    @location(0) position: vec2<f32>,
    @location(1) vertex_uv: vec2<f32>,
    instance: IconInstance,
) -> VsOut {
    let local = position * instance.center_size.zw;
    let angle = instance.rotation;
    let rotated = vec2<f32>(
        local.x * cos(angle) - local.y * sin(angle),
        local.x * sin(angle) + local.y * cos(angle),
    );
    let pixel = instance.center_size.xy + rotated;
    let ndc = vec2<f32>(
        pixel.x / screen.size.x * 2.0 - 1.0,
        1.0 - pixel.y / screen.size.y * 2.0,
    );
    var out: VsOut;
    out.clip_position = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = mix(instance.uv_rect.xy, instance.uv_rect.zw, vertex_uv);
    out.color = instance.color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let texel = textureSample(atlas, atlas_sampler, in.uv);
    let tint = in.color.rgb * in.color.a;
    let color = vec4<f32>(texel.rgb * tint, texel.a * in.color.a);
    if (color.a < 0.004) {
        discard;
    }
    return color;
}
