struct Uniforms {
    scene: vec4<u32>,
    primary: vec4<f32>,
    secondary: vec4<f32>,
    background: vec4<f32>,
    resolution: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = positions[index];
    return VsOut(vec4<f32>(p, 0.0, 1.0), p * 0.5 + vec2<f32>(0.5, 0.5));
}

fn hash21(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn sd_box(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}

fn sd_sphere(p: vec3<f32>, radius: f32) -> f32 {
    return length(p) - radius;
}

fn sd_cylinder(p: vec3<f32>, radius: f32, height: f32) -> f32 {
    let d = abs(vec2<f32>(length(p.xz), p.y)) - vec2<f32>(radius, height);
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0)));
}

fn sd_torus(p: vec3<f32>, major: f32, minor: f32) -> f32 {
    let q = vec2<f32>(length(p.xz) - major, p.y);
    return length(q) - minor;
}

fn merge(current: vec2<f32>, distance: f32, material: f32) -> vec2<f32> {
    if (distance < current.x) {
        return vec2<f32>(distance, material);
    }
    return current;
}

fn scene_distance(p: vec3<f32>, id: u32) -> vec2<f32> {
    var result = vec2<f32>(1000.0, 0.0);

    if (id == 3u) {
        let planet = sd_sphere(p - vec3<f32>(0.0, -0.35, 0.0), 1.25);
        result = merge(result, planet, 2.0);
        let orbit = sd_torus(p - vec3<f32>(0.0, 0.25, 0.0), 1.85, 0.055);
        result = merge(result, orbit, 3.0);
        let satellite = sd_box(
            p - vec3<f32>(1.55, 0.75, 0.25),
            vec3<f32>(0.16, 0.12, 0.12),
        );
        result = merge(result, satellite, 3.0);
        return result;
    }

    result = merge(result, p.y, 1.0);

    if (id == 0u) {
        let cell = floor(p.xz / 2.2);
        let center = vec2<f32>(cell.x * 2.2 + 1.1, cell.y * 2.2 + 1.1);
        let height = 0.45 + hash21(cell) * 2.5;
        let block = sd_box(
            vec3<f32>(p.x - center.x, p.y - height * 0.5, p.z - center.y),
            vec3<f32>(0.62, height * 0.5, 0.62),
        );
        result = merge(result, block, 2.0);
        let beacon = sd_sphere(
            vec3<f32>(p.x - center.x, p.y - height - 0.18, p.z - center.y),
            0.12,
        );
        result = merge(result, beacon, 3.0);
    } else if (id == 1u) {
        let cell = floor(p.xz / 3.2);
        if (hash21(cell) > 0.28) {
            let center = vec2<f32>(cell.x * 3.2 + 1.6, cell.y * 3.2 + 1.6);
            let trunk = sd_cylinder(
                vec3<f32>(p.x - center.x, p.y - 0.55, p.z - center.y),
                0.16,
                0.55,
            );
            let crown = sd_sphere(
                vec3<f32>(p.x - center.x, p.y - 1.35, p.z - center.y),
                0.72,
            );
            result = merge(result, trunk, 2.0);
            result = merge(result, crown, 3.0);
        }
    } else if (id == 2u) {
        let cell = floor(p.xz / 4.2);
        let center = vec2<f32>(cell.x * 4.2 + 2.1, cell.y * 4.2 + 2.1);
        let pylon = sd_cylinder(
            vec3<f32>(p.x - center.x, p.y - 1.8, p.z - center.y),
            0.14,
            1.8,
        );
        result = merge(result, pylon, 2.0);
        let arm = sd_box(
            vec3<f32>(p.x - center.x, p.y - 2.85, p.z - center.y),
            vec3<f32>(0.7, 0.07, 0.07),
        );
        result = merge(result, arm, 3.0);
        let ring = sd_torus(p - vec3<f32>(0.0, 1.35, 0.0), 2.15, 0.045);
        result = merge(result, ring, 3.0);
    } else if (id == 4u) {
        let cell = floor(p.xz / 1.55);
        let center = vec2<f32>(cell.x * 1.55 + 0.77, cell.y * 1.55 + 0.77);
        let rack = sd_box(
            vec3<f32>(p.x - center.x, p.y - 1.05, p.z - center.y),
            vec3<f32>(0.54, 1.05, 0.28),
        );
        result = merge(result, rack, 2.0);
        let strip = sd_box(
            vec3<f32>(p.x - center.x, p.y - 1.85, p.z - center.y - 0.32),
            vec3<f32>(0.42, 0.035, 0.035),
        );
        result = merge(result, strip, 3.0);
    } else {
        let core = sd_sphere(p - vec3<f32>(0.0, 1.2, 0.0), 0.72);
        result = merge(result, core, 2.0);
        let halo = sd_torus(p - vec3<f32>(0.0, 1.2, 0.0), 1.55, 0.07);
        result = merge(result, halo, 3.0);
        for (var index = 0u; index < 4u; index = index + 1u) {
            let angle = f32(index) * 1.5707963;
            let node = vec3<f32>(cos(angle) * 2.25, 0.85, sin(angle) * 2.25);
            result = merge(result, sd_sphere(p - node, 0.2), 3.0);
        }
    }
    return result;
}

fn normal_at(p: vec3<f32>, id: u32) -> vec3<f32> {
    let e = vec2<f32>(0.012, 0.0);
    let d1 = scene_distance(p + e.xyy, id).x - scene_distance(p - e.xyy, id).x;
    let d2 = scene_distance(p + e.yxy, id).x - scene_distance(p - e.yxy, id).x;
    let d3 = scene_distance(p + e.yyx, id).x - scene_distance(p - e.yyx, id).x;
    return normalize(vec3<f32>(d1, d2, d3));
}

@fragment
fn fs_main(input: VsOut) -> @location(0) vec4<f32> {
    let id = u.scene.x;
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let centered = input.uv * 2.0 - vec2<f32>(1.0, 1.0);
    let p = vec2<f32>(centered.x * aspect, centered.y);

    let camera = vec3<f32>(0.0, 1.55, 5.6);
    let look_at = vec3<f32>(0.0, 0.65, 0.0);
    let forward = normalize(look_at - camera);
    let right = normalize(cross(forward, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(right, forward);
    let ray = normalize(forward + right * p.x * 0.72 + up * p.y * 0.72);

    var color = mix(
        u.background.rgb,
        u.primary.rgb * 0.18,
        clamp(input.uv.y * 0.75, 0.0, 1.0),
    );
    let star = step(
        0.997,
        hash21(floor(input.uv * u.resolution * 0.11)),
    );
    if (id == 3u || id == 5u) {
        color += vec3<f32>(star * 0.55);
    }

    var distance = 0.0;
    var hit = false;
    var material = 0.0;
    for (var step = 0; step < 96; step = step + 1) {
        let sample = scene_distance(camera + ray * distance, id);
        if (sample.x < 0.0025) {
            hit = true;
            material = sample.y;
            break;
        }
        distance += max(sample.x, 0.002);
        if (distance > 42.0) {
            break;
        }
    }

    if (hit) {
        let position = camera + ray * distance;
        let normal = normal_at(position, id);
        let light = normalize(vec3<f32>(-0.45, 0.9, 0.35));
        let diffuse = max(dot(normal, light), 0.0);
        let rim = pow(1.0 - max(dot(normal, -ray), 0.0), 2.2);
        var base = u.secondary.rgb;
        if (material > 2.5) {
            base = mix(u.primary.rgb, vec3<f32>(0.95, 0.99, 1.0), 0.22);
        } else if (material > 1.5) {
            base = u.primary.rgb;
        } else {
            base = u.secondary.rgb * 0.42;
        }
        if (material < 1.5) {
            let grid_x = step(0.94, abs(fract(position.x * 0.55) - 0.5) * 2.0);
            let grid_z = step(0.94, abs(fract(position.z * 0.55) - 0.5) * 2.0);
            base += u.secondary.rgb * max(grid_x, grid_z) * 0.25;
        }
        let lighting = 0.22 + diffuse * 0.82;
        let fresnel = rim * 0.45;
        color = base * lighting + mix(u.primary.rgb, u.secondary.rgb, 0.5) * fresnel;
        let fog = 1.0 - exp(-distance * 0.035);
        color = mix(color, u.background.rgb, clamp(fog, 0.0, 0.82));
    } else {
        color = mix(color, u.background.rgb, 0.65);
    }

    let vignette = 1.0 - dot(centered, centered) * 0.08;
    color *= clamp(vignette, 0.7, 1.0);
    return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
