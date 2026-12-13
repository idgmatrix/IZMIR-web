struct PresentUniforms {
    scale_x: f32,
    scale_y: f32,
    crt_mode: f32,
    bloom_strength: f32,
    out_w: f32,
    out_h: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> u: PresentUniforms;
@group(0) @binding(1) var frame_tex: texture_2d<f32>;
@group(0) @binding(2) var frame_sampler: sampler;
@group(0) @binding(3) var bloom_tex: texture_2d<f32>;
@group(0) @binding(4) var bloom_sampler: sampler;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var uv = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(2.0, 1.0),
        vec2<f32>(0.0, -1.0),
    );
    var out: VertexOut;
    out.pos = vec4<f32>(pos[idx], 0.0, 1.0);
    out.uv = uv[idx];
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let base_uv = (in.uv - vec2<f32>(0.5, 0.5)) / vec2<f32>(u.scale_x, u.scale_y) + vec2<f32>(0.5, 0.5);

    if (u.crt_mode >= 1.5) {
        let dc = base_uv * 2.0 - vec2<f32>(1.0, 1.0);
        let r2 = dot(dc, dc);
        let uv = dc * (1.0 + 0.065 * r2) * 0.5 + vec2<f32>(0.5, 0.5);
        if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }

        let r = textureSampleLevel(frame_tex, frame_sampler, vec2<f32>(min(uv.x + 0.00075, 1.0), uv.y), 0.0).r;
        let g = textureSampleLevel(frame_tex, frame_sampler, uv, 0.0).g;
        let b = textureSampleLevel(frame_tex, frame_sampler, vec2<f32>(max(uv.x - 0.00075, 0.0), uv.y), 0.0).b;
        var rgb = vec3<f32>(r, g, b);

        if (u.bloom_strength > 0.001) {
            let bloom = textureSampleLevel(bloom_tex, bloom_sampler, uv, 0.0).rgb;
            rgb = rgb + bloom * u.bloom_strength;
        }
        rgb = rgb / (vec3<f32>(1.0) + max(vec3<f32>(0.0), rgb - vec3<f32>(0.88)) * 0.45);

        let wave = 0.5 + 0.5 * sin(uv.y * 200.0 * 6.2831853);
        let scan_mask = 1.0 - 0.28 * (1.0 - wave);
        let grille = 1.0 - 0.08 * (0.5 + 0.5 * sin(in.pos.x * 3.14159265));
        let vignette = clamp(1.0 - 0.20 * r2, 0.55, 1.0);
        return vec4<f32>(rgb * scan_mask * grille * vignette, 1.0);
    }

    if (base_uv.x < 0.0 || base_uv.x > 1.0 || base_uv.y < 0.0 || base_uv.y > 1.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }

    var rgb = textureSampleLevel(frame_tex, frame_sampler, base_uv, 0.0).rgb;
    if (u.bloom_strength > 0.001) {
        let bloom = textureSampleLevel(bloom_tex, bloom_sampler, base_uv, 0.0).rgb;
        rgb = rgb + bloom * u.bloom_strength;
    }
    rgb = rgb / (vec3<f32>(1.0) + max(vec3<f32>(0.0), rgb - vec3<f32>(0.88)) * 0.45);

    if (u.crt_mode >= 0.5) {
        let wave = 0.5 + 0.5 * sin(base_uv.y * 200.0 * 6.2831853);
        let scan_mask = 1.0 - 0.24 * (1.0 - wave);
        rgb = rgb * scan_mask;
    }
    return vec4<f32>(rgb, 1.0);
}
