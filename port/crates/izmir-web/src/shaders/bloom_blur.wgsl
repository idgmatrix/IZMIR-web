struct BloomUniforms {
    dir_x: f32,
    dir_y: f32,
    threshold: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> u: BloomUniforms;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var src_sampler: sampler;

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
    let d = vec2<f32>(u.dir_x, u.dir_y);
    let lo = vec2<f32>(0.0, 0.0);
    let hi = vec2<f32>(1.0, 1.0);
    var sum = textureSampleLevel(src_tex, src_sampler, in.uv, 0.0).rgb * 0.227027;
    sum = sum + textureSampleLevel(src_tex, src_sampler, clamp(in.uv + d * 1.0, lo, hi), 0.0).rgb * 0.1945946;
    sum = sum + textureSampleLevel(src_tex, src_sampler, clamp(in.uv - d * 1.0, lo, hi), 0.0).rgb * 0.1945946;
    sum = sum + textureSampleLevel(src_tex, src_sampler, clamp(in.uv + d * 2.0, lo, hi), 0.0).rgb * 0.1216216;
    sum = sum + textureSampleLevel(src_tex, src_sampler, clamp(in.uv - d * 2.0, lo, hi), 0.0).rgb * 0.1216216;
    sum = sum + textureSampleLevel(src_tex, src_sampler, clamp(in.uv + d * 3.0, lo, hi), 0.0).rgb * 0.054054;
    sum = sum + textureSampleLevel(src_tex, src_sampler, clamp(in.uv - d * 3.0, lo, hi), 0.0).rgb * 0.054054;
    sum = sum + textureSampleLevel(src_tex, src_sampler, clamp(in.uv + d * 4.0, lo, hi), 0.0).rgb * 0.016216;
    sum = sum + textureSampleLevel(src_tex, src_sampler, clamp(in.uv - d * 4.0, lo, hi), 0.0).rgb * 0.016216;
    return vec4<f32>(sum, 1.0);
}
