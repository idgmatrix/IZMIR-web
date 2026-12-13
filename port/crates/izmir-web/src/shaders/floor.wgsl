struct FloorUniforms {
    eye_x: f32,
    eye_y: f32,
    eye_z: f32,
    pers: f32,
    sin_th: f32,
    cos_th: f32,
    detail_step: f32,
    remaster: f32,
    fog_r: f32,
    fog_g: f32,
    fog_b: f32,
    fog_strength: f32,
    shake_x: f32,
    shake_y: f32,
    view_half_w: f32,
    light_count: f32,
    lights_pos: array<vec4<f32>, 6>,
    lights_col: array<vec4<f32>, 6>,
};

@group(0) @binding(0) var<uniform> u: FloorUniforms;
@group(0) @binding(1) var tile_map_tex: texture_2d<f32>;
@group(0) @binding(2) var tiles_tex: texture_2d_array<f32>;
@group(0) @binding(3) var palette_tex: texture_2d<f32>;
@group(0) @binding(4) var nearest_sampler: sampler;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) frag_px: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let ndc = pos[idx];
    var out: VertexOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.frag_px = vec2<f32>(160.0 + ndc.x * u.view_half_w, (1.0 - ndc.y) * 100.0);
    return out;
}

fn sample_floor_texel(ux: i32, uz: i32) -> vec4<f32> {
    let tx = ux & 63;
    let tz = uz & 63;
    let mapx = (ux >> 6) & 15;
    let mapz = (uz >> 6) & 127;

    let map_uv = vec2<f32>((f32(mapx) + 0.5) / 16.0, (f32(mapz) + 0.5) / 128.0);
    let tile_raw = textureSampleLevel(tile_map_tex, nearest_sampler, map_uv, 0.0).r;
    let tile_idx = i32(floor(tile_raw * 255.0 + 0.5));

    let tile_uv = vec2<f32>((f32(tx) + 0.5) / 64.0, (f32(tz) + 0.5) / 64.0);
    let c_raw = textureSampleLevel(tiles_tex, nearest_sampler, tile_uv, tile_idx, 0.0).r;
    let cidx = floor(c_raw * 255.0 + 0.5);

    return textureSampleLevel(palette_tex, nearest_sampler, vec2<f32>((cidx + 0.5) / 256.0, 0.5), 0.0);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    if (u.remaster < 0.5) {
        let py = floor(in.frag_px.y);
        let bp = py - 50.0;
        if (bp < 4.0 || bp > 99.0) {
            discard;
        }

        let zz = floor((-u.eye_y * u.pers) / bp);
        let ex2 = floor((5.0 * zz) / 4.0);
        let ex1 = -ex2;

        let px = floor(in.frag_px.x / u.detail_step) * u.detail_step;
        let t = px / 320.0;

        let x1 = ex1 * u.cos_th + zz * u.sin_th + u.eye_x;
        let z1 = zz * u.cos_th - ex1 * u.sin_th + u.eye_z;
        let x2 = ex2 * u.cos_th + zz * u.sin_th + u.eye_x;
        let z2 = zz * u.cos_th - ex2 * u.sin_th + u.eye_z;

        let wx = mix(x1, x2, t);
        let wz = mix(z1, z2, t);

        let ux = i32(floor(wx * 0.5));
        let uz = i32(floor((-wz) * 0.5));
        return sample_floor_texel(ux, uz);
    }

    let spx = in.frag_px - vec2<f32>(u.shake_x, u.shake_y);
    let bp = spx.y - 50.0;
    if (spx.y < 53.5 || spx.y > 150.5 || bp < 2.5) {
        discard;
    }

    let zz = (-u.eye_y * u.pers) / bp;
    let ex2 = (5.0 * zz) / 4.0;
    let ex1 = -ex2;

    let t = spx.x / 320.0;
    let ex = mix(ex1, ex2, t);

    let x1 = ex1 * u.cos_th + zz * u.sin_th + u.eye_x;
    let z1 = zz * u.cos_th - ex1 * u.sin_th + u.eye_z;
    let x2 = ex2 * u.cos_th + zz * u.sin_th + u.eye_x;
    let z2 = zz * u.cos_th - ex2 * u.sin_th + u.eye_z;

    let wx = mix(x1, x2, t);
    let wz = mix(z1, z2, t);

    let fx_full = wx * 0.5 - 0.5;
    let fz_full = (-wz) * 0.5 - 0.5;
    let ix = i32(floor(fx_full));
    let iz = i32(floor(fz_full));
    let fx = fract(fx_full);
    let fz = fract(fz_full);

    let c00 = sample_floor_texel(ix, iz);
    let c10 = sample_floor_texel(ix + 1, iz);
    let c01 = sample_floor_texel(ix, iz + 1);
    let c11 = sample_floor_texel(ix + 1, iz + 1);
    let col = mix(mix(c00, c10, fx), mix(c01, c11, fx), fz);

    var lit_rgb = col.rgb;
    if (u.light_count > 0.5) {
        var light_accum = vec3<f32>(0.0);
        for (var li: i32 = 0; li < 6; li = li + 1) {
            if (f32(li) >= u.light_count) {
                break;
            }
            let lp = u.lights_pos[li];
            let lc = u.lights_col[li];
            let dx = ex - lp.x;
            let dz = zz - lp.y;
            let atten = lp.w / (1.0 + (dx * dx + dz * dz) / (lp.z * lp.z));
            light_accum = light_accum + lc.rgb * atten;
        }
        let capped_light = light_accum / (vec3<f32>(1.0) + light_accum * 1.35);
        lit_rgb = col.rgb * (vec3<f32>(1.0) + capped_light * 0.65) + capped_light * 0.08;
    }

    let dist_t = clamp(1.0 - (bp - 4.0) / 34.0, 0.0, 1.0);
    let fog_t = clamp(pow(dist_t, 1.75) * u.fog_strength, 0.0, 0.94);
    let fog_col = vec4<f32>(u.fog_r, u.fog_g, u.fog_b, 1.0);
    return mix(vec4<f32>(lit_rgb, 1.0), fog_col, fog_t);
}
