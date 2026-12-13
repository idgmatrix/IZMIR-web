struct ViewUniforms {
    half_w: f32,
    center_x: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> view_u: ViewUniforms;

struct VertexInput {
    @location(0) corner: vec2<f32>,
};

struct OverlayInstanceInput {
    @location(1) dst_rect: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) shape: u32,
};

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) shape: u32,
};

@vertex
fn vs_main(v: VertexInput, inst: OverlayInstanceInput) -> VertexOut {
    let px = inst.dst_rect.xy + v.corner * inst.dst_rect.zw;
    let ndc = vec2<f32>((px.x - view_u.center_x) / view_u.half_w, 1.0 - px.y / 100.0);

    var out: VertexOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = v.corner;
    out.color = inst.color;
    out.shape = inst.shape;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    if (in.shape == 1u) {
        // Soft radial drop shadow / particle / bloom glow circle
        let d = length((in.uv - vec2<f32>(0.5, 0.5)) * 2.0);
        let a = smoothstep(1.0, 0.15, d);
        if (a <= 0.005) {
            discard;
        }
        return vec4<f32>(in.color.rgb, in.color.a * a);
    }

    if (in.shape == 2u) {
        // Dynamic reticle ring + cardinal crosshairs + center dot
        let p = (in.uv - vec2<f32>(0.5, 0.5)) * 2.0;
        let r = length(p);
        let on_ring = abs(r - 0.72) < 0.085;
        let on_ticks =
            (abs(p.x) < 0.075 && abs(p.y) > 0.36 && abs(p.y) < 0.98) ||
            (abs(p.y) < 0.075 && abs(p.x) > 0.36 && abs(p.x) < 0.98);
        let on_dot = r < 0.11;
        if (!on_ring && !on_ticks && !on_dot) {
            discard;
        }
        return in.color;
    }

    return in.color;
}
