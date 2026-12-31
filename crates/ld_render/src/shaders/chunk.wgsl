// Chunk shader (v1.0.9 — Data-driven Iris .zip Shader Runtime + 2048x2048 Dynamic Sun Shadows + Dynamic Held-Item Lighting)
// cam.tints[0].w > 0.5 => downloaded Iris .zip shaderpack active; 0.0 => Vanilla Classic.
// cam.tints[1].w => Dynamic Held-Item Torch/Lava light intensity (0.0..1.0).

struct Camera {
    view_proj: mat4x4<f32>,
    fog_color: vec4<f32>,
    fog: vec4<f32>,
    tints: array<vec4<f32>, 2>,
    inv_view_proj: mat4x4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    glow: vec4<f32>,
    sun: vec4<f32>,
    misc: vec4<f32>,
    light_view_proj: mat4x4<f32>,
    // x=exposure, y=saturation, z=water_reflection, w=warm_sun
    iris_params: vec4<f32>,
    // x=ao_strength, y=shadow_softness, z=fog_density, w=clouds_enabled
    iris_params2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> cam: Camera;

@group(1) @binding(0) var block_textures: texture_2d_array<f32>;
@group(1) @binding(1) var block_sampler: sampler;
@group(1) @binding(2) var shadow_map: texture_depth_2d;
@group(1) @binding(3) var shadow_sampler: sampler_comparison;

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) rel_pos: vec3<f32>,
    @location(2) light: f32,
    @location(3) @interpolate(flat) layer: u32,
    @location(4) color: vec3<f32>,
    @location(5) lit: vec3<f32>,
    @location(6) normal: vec3<f32>,
    @location(7) sky_factor: f32,
};

fn iris_enabled() -> bool {
    return cam.tints[0].w > 0.5;
}

fn light_curve(level: f32) -> f32 {
    let f = level / 15.0;
    let moody = f / (4.0 - 3.0 * f);
    let bright = 1.0 - (1.0 - f) * (1.0 - f);
    return mix(moody, bright, cam.misc.w * 0.6) * 0.96 + 0.04;
}

fn face_normal(face: u32) -> vec3<f32> {
    switch face {
        case 0u: { return vec3<f32>(1.0, 0.0, 0.0); }
        case 1u: { return vec3<f32>(-1.0, 0.0, 0.0); }
        case 2u: { return vec3<f32>(0.0, 1.0, 0.0); }
        case 3u: { return vec3<f32>(0.0, -1.0, 0.0); }
        case 4u: { return vec3<f32>(0.0, 0.0, 1.0); }
        case 5u: { return vec3<f32>(0.0, 0.0, -1.0); }
        default: { return vec3<f32>(0.0, 1.0, 0.0); }
    }
}

fn directional_light_color(sky_level: f32, block_level: f32, n: vec3<f32>, is_plant: bool) -> vec3<f32> {
    let sky_c = light_curve(sky_level);
    let daylight = cam.misc.y;
    let blk = light_curve(block_level) * select(0.0, 1.0, block_level > 0.0);

    // Pure Vanilla Classic when no Iris .zip pack is active
    if (!iris_enabled()) {
        let sky = sky_c * daylight;
        return max(vec3<f32>(sky), blk * vec3<f32>(1.0, 0.88, 0.72));
    }

    let sun_dir = normalize(cam.sun.xyz + vec3<f32>(0.0001, 0.0, 0.0));
    let ndotl = select(max(dot(n, sun_dir), 0.0), 0.74, is_plant);
    let clear = 1.0 - clamp(cam.sky_zenith.w, 0.0, 1.0) * 0.65;
    let hemi = mix(0.65, 1.0, clamp(n.y * 0.5 + 0.5, 0.0, 1.0));
    let warmth = clamp(cam.iris_params.w, 0.0, 1.0);

    let day_sun = mix(vec3<f32>(1.10, 1.06, 0.98), vec3<f32>(1.24, 1.04, 0.80), warmth);
    let sunset_sun = mix(vec3<f32>(1.26, 0.82, 0.54), vec3<f32>(1.42, 0.72, 0.34), warmth);
    let sun_tint = mix(day_sun, sunset_sun, clamp(cam.glow.w, 0.0, 1.0));
    let sky_amb = mix(vec3<f32>(0.42, 0.52, 0.74), vec3<f32>(0.34, 0.48, 0.68), warmth);
    let blk_tint = vec3<f32>(1.28, 0.84, 0.44);

    let day_light = sky_c * daylight * (sky_amb * hemi * 0.56 + sun_tint * (0.24 + 0.84 * ndotl) * clear);
    let night_factor = (1.0 - daylight) * sky_c;
    let night_light = vec3<f32>(0.13, 0.18, 0.32) * night_factor * (0.65 + 0.35 * hemi);
    return max(day_light + night_light, blk * blk_tint);
}

fn face_shade(face: u32) -> f32 {
    if (!iris_enabled()) {
        switch face {
            case 0u, 1u: { return 0.6; }
            case 2u: { return 1.0; }
            case 3u: { return 0.5; }
            case 6u, 7u: { return 0.9; }
            default: { return 0.8; }
        }
    }
    switch face {
        case 0u, 1u: { return 0.78; }
        case 2u: { return 1.0; }
        case 3u: { return 0.55; }
        case 6u, 7u: { return 0.94; }
        default: { return 0.88; }
    }
}

fn face_uv(face: u32, p: vec3<f32>) -> vec2<f32> {
    switch face {
        case 0u: { return vec2<f32>(-p.z, -p.y); }
        case 1u: { return vec2<f32>(p.z, -p.y); }
        case 2u: { return vec2<f32>(p.x, p.z); }
        case 3u: { return vec2<f32>(p.x, -p.z); }
        case 4u: { return vec2<f32>(p.x, -p.y); }
        case 5u: { return vec2<f32>(-p.x, -p.y); }
        default: { return vec2<f32>(p.x, -p.y); }
    }
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3<f32>(2.2));
}

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn apply_saturation(c: vec3<f32>, sat: f32) -> vec3<f32> {
    let luma = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    return max(mix(vec3<f32>(luma), c, sat), vec3<f32>(0.0));
}

// Phase 15 #2: OptiFine/Iris-style Dynamic Held-Item Lighting (torches/lava in hand or off-hand)
fn dynamic_held_light(rel_pos: vec3<f32>) -> vec3<f32> {
    let strength = cam.tints[1].w;
    if (strength <= 0.01) {
        return vec3<f32>(0.0);
    }
    let dist = length(rel_pos);
    let atten = clamp(1.0 - dist / 11.5, 0.0, 1.0);
    return vec3<f32>(1.18, 0.84, 0.46) * (atten * atten * strength);
}

@vertex
fn vs_main(@location(0) packed: vec3<u32>, @location(1) origin: vec4<f32>) -> VertexOut {
    let a = packed.x;
    let b = packed.y;
    let c = packed.z;
    let local = vec3<f32>(f32(a & 31u), f32((a >> 5u) & 31u), f32((a >> 10u) & 31u));
    let face = (a >> 15u) & 7u;
    let ao = (a >> 18u) & 3u;

    let n = face_normal(face);
    let is_plant = face >= 6u;

    var out: VertexOut;
    let rel = local + origin.xyz;
    out.clip = cam.view_proj * vec4<f32>(rel, 1.0);
    out.rel_pos = rel;
    out.uv = face_uv(face, local);
    let ao_levels = array<f32, 4>(0.34, 0.56, 0.80, 1.0);
    let ao_mul = mix(1.0, ao_levels[ao], clamp(cam.iris_params2.x, 0.2, 1.0));
    out.light = face_shade(face) * ao_mul;
    out.layer = b & 0xFFFFu;
    let sky_lv = f32((b >> 22u) & 15u);
    let blk_lv = f32((b >> 18u) & 15u);
    out.lit = directional_light_color(sky_lv, blk_lv, n, is_plant);
    out.normal = n;
    out.sky_factor = sky_lv / 15.0;
    let rgb = vec3<f32>(f32((c >> 16u) & 255u), f32((c >> 8u) & 255u), f32(c & 255u)) / 255.0;
    out.color = to_linear(rgb);
    return out;
}

fn finish_color(in: VertexOut, linear_rgb: vec3<f32>, alpha: f32) -> vec4<f32> {
    var c = linear_rgb;
    if (cam.fog.z > 0.5) {
        let d = length(in.rel_pos.xz);
        let fog_dens = select(1.0, clamp(cam.iris_params2.z, 0.4, 1.8), iris_enabled());
        let fog_start = cam.fog.x * clamp(0.70 / fog_dens, 0.35, 0.90);
        let fog_t = smoothstep(fog_start, cam.fog.y, d);
        if (iris_enabled()) {
            let view_dir = normalize(in.rel_pos + vec3<f32>(0.0001));
            let sun_align = pow(max(dot(view_dir, normalize(cam.sun.xyz + vec3<f32>(0.0001))), 0.0), 4.0);
            let haze_col = mix(cam.fog_color.rgb, cam.fog_color.rgb + vec3<f32>(0.55, 0.42, 0.25) * 0.55, sun_align * cam.misc.y);
            c = mix(c, haze_col, fog_t);
        } else {
            c = mix(c, cam.fog_color.rgb, fog_t);
        }
    }

    if (iris_enabled()) {
        c = aces_tonemap(apply_saturation(c * cam.iris_params.x, cam.iris_params.y));
    }

    if (cam.fog.w > 0.5) {
        c = pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    }
    return vec4<f32>(c, alpha);
}

// 3x3 hardware PCF soft shadow lookup from the 2048x2048 sun shadow map (shadowtex0).
fn sample_sun_shadow(rel_pos: vec3<f32>, n: vec3<f32>, sky_factor: f32) -> f32 {
    if (!iris_enabled() || sky_factor < 0.05) {
        return 1.0;
    }
    let sc = cam.light_view_proj * vec4<f32>(rel_pos + n * 0.06, 1.0);
    let ndc = sc.xyz / sc.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    let depth = ndc.z - 0.0018;
    let in_bounds = uv.x >= 0.01 && uv.x <= 0.99 && uv.y >= 0.01 && uv.y <= 0.99 && depth > 0.0 && depth < 1.0;
    let texel = 1.0 / 2048.0;
    let soft = clamp(cam.iris_params2.y, 0.8, 2.2);
    var acc = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let off = vec2<f32>(f32(dx), f32(dy)) * texel * soft;
            acc += textureSampleCompare(shadow_map, shadow_sampler, clamp(uv + off, vec2<f32>(0.0), vec2<f32>(1.0)), clamp(depth, 0.0, 1.0));
        }
    }
    let pcf = acc / 9.0;
    let edge = max(abs(ndc.x), abs(ndc.y));
    let fade = 1.0 - smoothstep(0.82, 0.98, edge);
    let shadow_lit = select(1.0, pcf, in_bounds);
    return mix(1.0, mix(0.36, 1.0, shadow_lit), fade * cam.misc.y);
}

@fragment
fn fs_opaque(in: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(block_textures, block_sampler, in.uv, in.layer);
    let sh = sample_sun_shadow(in.rel_pos, in.normal, in.sky_factor);
    let total_lit = max(in.lit * sh, dynamic_held_light(in.rel_pos));
    return finish_color(in, texel.rgb * in.color * in.light * total_lit, 1.0);
}

@fragment
fn fs_cutout(in: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(block_textures, block_sampler, in.uv, in.layer);
    if (texel.a < 0.5) {
        discard;
    }
    let sh = sample_sun_shadow(in.rel_pos, in.normal, in.sky_factor);
    let total_lit = max(in.lit * sh, dynamic_held_light(in.rel_pos));
    return finish_color(in, texel.rgb * in.color * in.light * total_lit, 1.0);
}

@fragment
fn fs_translucent(in: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(block_textures, block_sampler, in.uv, in.layer);
    let total_lit = max(in.lit, dynamic_held_light(in.rel_pos));
    if (!iris_enabled()) {
        return finish_color(in, texel.rgb * in.color * in.light * total_lit, min(texel.a, 0.55));
    }

    let view_dir = normalize(-in.rel_pos + vec3<f32>(0.0001));
    let w1 = sin(in.uv.x * 6.283 + in.uv.y * 3.141) * 0.04;
    let w2 = cos(in.uv.y * 7.5 - in.uv.x * 4.2) * 0.04;
    let n = normalize(in.normal + vec3<f32>(w1, 0.0, w2));

    let water_tint = vec3<f32>(0.78, 1.06, 1.14);
    let base = texel.rgb * in.color * water_tint * in.light * total_lit;
    let fresnel = pow(1.0 - max(dot(n, view_dir), 0.0), 3.6);
    let sky_refl = mix(cam.sky_horizon.rgb, cam.sky_zenith.rgb, 0.45) * (0.35 + 0.65 * cam.misc.y);
    let refl_strength = clamp(cam.iris_params.z, 0.25, 0.80);
    var c = mix(base, sky_refl, clamp(fresnel * refl_strength * in.sky_factor, 0.0, refl_strength));

    let sun_dir = normalize(cam.sun.xyz + vec3<f32>(0.0001));
    let half_v = normalize(sun_dir + view_dir);
    let spec = pow(max(dot(n, half_v), 0.0), 80.0) * cam.misc.y * in.sky_factor * (1.0 - cam.sky_zenith.w);
    c += vec3<f32>(1.0, 0.96, 0.84) * spec * 1.35;

    let base_alpha = min(texel.a, 0.44);
    let alpha = clamp(base_alpha + fresnel * 0.34, 0.32, 0.78);
    return finish_color(in, c, alpha);
}
