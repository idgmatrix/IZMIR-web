struct ViewUniforms {
    half_w: f32,
    center_x: f32,
    _pad0: f32,
    _pad1: f32,
};

struct VertexInput {
    @location(0) corner: vec2<f32>,
};

struct InstanceInput {
    @location(1) dst_rect: vec4<f32>,
    @location(2) src_uv: vec4<f32>,
    @location(3) transparent_zero: u32,
};

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) transparent_zero: u32,
};

@group(0) @binding(0) var atlas_tex: texture_2d<f32>;
@group(0) @binding(1) var palette_tex: texture_2d<f32>;
@group(0) @binding(2) var nearest_sampler: sampler;
@group(0) @binding(3) var<uniform> view_u: ViewUniforms;

@vertex
fn vs_main(v: VertexInput, inst: InstanceInput) -> VertexOut {
    let px = inst.dst_rect.xy + v.corner * inst.dst_rect.zw;
    let ndc = vec2<f32>((px.x - view_u.center_x) / view_u.half_w, 1.0 - px.y / 100.0);
    let uv = mix(inst.src_uv.xy, inst.src_uv.zw, v.corner);

    var out: VertexOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = uv;
    out.transparent_zero = inst.transparent_zero;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let raw = textureSampleLevel(atlas_tex, nearest_sampler, in.uv, 0.0).r;
    let idx = u32(floor(raw * 255.0 + 0.5));
    if (in.transparent_zero != 0u && idx == 0u) {
        discard;
    }
    return textureSampleLevel(palette_tex, nearest_sampler, vec2<f32>((f32(idx) + 0.5) / 256.0, 0.5), 0.0);
}
