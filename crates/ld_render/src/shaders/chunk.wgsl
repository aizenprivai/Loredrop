// Chunk shader (v1.0.1 Enhanced Atmospheric & Water Shader):
// Draws packed section meshes (see ld_mesh::PackedVertex) with directional
// sun/sky-hemisphere lighting, water Fresnel reflections & sun specular,
// atmospheric aerial-perspective haze, and ACES filmic tone mapping at 120 FPS.

struct Camera {
    view_proj: mat4x4<f32>,
    fog_color: vec4<f32>,
    // x = fog start, y = fog end, z = 1 if fog on, w = 1 if the shader must gamma-encode.
    fog: vec4<f32>,
    // Unused since Phase 4 (biome colours are per vertex); kept for layout stability.
    tints: array<vec4<f32>, 2>,
    // Phase 8 sky data (see sky.wgsl). Used here: misc.y = daylight, misc.w = brightness setting.
    inv_view_proj: mat4x4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    glow: vec4<f32>,
    sun: vec4<f32>,
    misc: vec4<f32>,
};
@group(0) @binding(0) var<uniform> cam: Camera;

@group(1) @binding(0) var block_textures: texture_2d_array<f32>;
@group(1) @binding(1) var block_sampler: sampler;

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) rel_pos: vec3<f32>,
    @location(2) light: f32,
    @location(3) @interpolate(flat) layer: u32,
    @location(4) color: vec3<f32>,
    // Smooth-lit colour of the light hitting this vertex (sky and block light).
    @location(5) lit: vec3<f32>,
    @location(6) normal: vec3<f32>,
    @location(7) sky_factor: f32,
};

// Light level 0..15 → brightness 0..1.
fn light_curve(level: f32) -> f32 {
    let f = level / 15.0;
    let moody = f / (4.0 - 3.0 * f);
    let bright = 1.0 - (1.0 - f) * (1.0 - f);
    return mix(moody, bright, cam.misc.w * 0.6) * 0.96 + 0.04;
}

// World-space unit normal for each packed face index.
fn face_normal(face: u32) -> vec3<f32> {
    switch face {
        case 0u: { return vec3<f32>(1.0, 0.0, 0.0); }   // east  (+X)
        case 1u: { return vec3<f32>(-1.0, 0.0, 0.0); }  // west  (-X)
        case 2u: { return vec3<f32>(0.0, 1.0, 0.0); }   // up    (+Y)
        case 3u: { return vec3<f32>(0.0, -1.0, 0.0); }  // down  (-Y)
        case 4u: { return vec3<f32>(0.0, 0.0, 1.0); }   // south (+Z)
        case 5u: { return vec3<f32>(0.0, 0.0, -1.0); }  // north (-Z)
        default: { return vec3<f32>(0.0, 1.0, 0.0); }   // plant panes
    }
}

// Directional sunlit + cool sky-hemisphere shading, keeping crisp voxel readability.
fn directional_light_color(sky_level: f32, block_level: f32, n: vec3<f32>, is_plant: bool) -> vec3<f32> {
    let sky_c = light_curve(sky_level);
    let daylight = cam.misc.y;
    let sun_dir = normalize(cam.sun.xyz + vec3<f32>(0.0001, 0.0, 0.0));
    let ndotl = select(max(dot(n, sun_dir), 0.0), 0.72, is_plant);
    let clear = 1.0 - clamp(cam.sky_zenith.w, 0.0, 1.0) * 0.65;

    // Warm sun key light (warmer at sunrise/sunset via cam.glow.w)
    let sun_tint = mix(vec3<f32>(1.08, 1.02, 0.92), vec3<f32>(1.22, 0.78, 0.48), clamp(cam.glow.w, 0.0, 1.0));
    // Cool sky ambient fill so shadows have atmospheric colour instead of flat grey
    let sky_ambient = mix(vec3<f32>(0.42, 0.50, 0.68), cam.sky_zenith.rgb * 0.65 + vec3<f32>(0.38, 0.42, 0.50), 0.5);
    let hemi = mix(0.68, 1.0, clamp(n.y * 0.5 + 0.5, 0.0, 1.0));

    let day_light = sky_c * daylight * (sky_ambient * hemi * 0.62 + sun_tint * (0.28 + 0.72 * ndotl) * clear);
    // Moonlit night tint
    let night_factor = (1.0 - daylight) * sky_c;
    let night_light = vec3<f32>(0.14, 0.19, 0.30) * night_factor * (0.65 + 0.35 * hemi);

    // Warm golden torch / lava block light
    let blk = light_curve(block_level) * select(0.0, 1.0, block_level > 0.0);
    let blk_light = blk * vec3<f32>(1.15, 0.84, 0.54);

    return max(day_light + night_light, blk_light);
}

// Subtle baseline face contrast blended with directional sun shading.
fn face_shade(face: u32) -> f32 {
    switch face {
        case 0u, 1u: { return 0.78; }  // east / west
        case 2u: { return 1.0; }       // up
        case 3u: { return 0.58; }      // down
        case 6u, 7u: { return 0.94; }  // plant panes
        default: { return 0.88; }      // south / north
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

// Fast ACES filmic tone curve for vibrant, modern shader-like contrast.
fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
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
    // Richer corner AO for crisp voxel depth
    let ao_levels = array<f32, 4>(0.36, 0.58, 0.80, 1.0);
    out.light = face_shade(face) * ao_levels[ao];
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
        let fog_t = smoothstep(cam.fog.x * 0.72, cam.fog.y, d);
        // Subtle warm Mie sun scatter in distant haze when looking toward the sun
        let view_dir = normalize(in.rel_pos + vec3<f32>(0.0001));
        let sun_align = pow(max(dot(view_dir, normalize(cam.sun.xyz + vec3<f32>(0.0001))), 0.0), 5.0);
        let haze_col = mix(cam.fog_color.rgb, cam.fog_color.rgb + cam.glow.rgb * 0.35, sun_align * cam.misc.y);
        c = mix(c, haze_col, fog_t);
    }
    // Filmic tone-map with slight exposure lift so colours pop without washing out
    c = aces_tonemap(c * 1.18);
    if (cam.fog.w > 0.5) {
        c = pow(c, vec3<f32>(1.0 / 2.2));
    }
    return vec4<f32>(c, alpha);
}

@fragment
fn fs_opaque(in: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(block_textures, block_sampler, in.uv, in.layer);
    let c = texel.rgb * in.color * in.light * in.lit;
    return finish_color(in, c, 1.0);
}

@fragment
fn fs_cutout(in: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(block_textures, block_sampler, in.uv, in.layer);
    if (texel.a < 0.5) {
        discard;
    }
    let c = texel.rgb * in.color * in.light * in.lit;
    return finish_color(in, c, 1.0);
}

@fragment
fn fs_translucent(in: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(block_textures, block_sampler, in.uv, in.layer);
    let view_dir = normalize(-in.rel_pos + vec3<f32>(0.0001));
    // Procedural micro-wave ripple normal on water/ice surfaces
    let w1 = sin(in.uv.x * 6.283 + in.uv.y * 3.141) * 0.035;
    let w2 = cos(in.uv.y * 7.5 - in.uv.x * 4.2) * 0.035;
    let n = normalize(in.normal + vec3<f32>(w1, 0.0, w2));

    let base = texel.rgb * in.color * in.light * in.lit;
    // Gentle Fresnel sky reflection at grazing angles, crystal-clear when looking down!
    let fresnel = pow(1.0 - max(dot(n, view_dir), 0.0), 3.8);
    let sky_refl = mix(cam.sky_horizon.rgb, cam.sky_zenith.rgb, 0.45) * (0.35 + 0.65 * cam.misc.y);
    var c = mix(base, sky_refl, clamp(fresnel * 0.50 * in.sky_factor, 0.0, 0.50));

    // Crisp sun specular sparkle
    let sun_dir = normalize(cam.sun.xyz + vec3<f32>(0.0001));
    let half_v = normalize(sun_dir + view_dir);
    let spec = pow(max(dot(n, half_v), 0.0), 64.0) * cam.misc.y * in.sky_factor * (1.0 - cam.sky_zenith.w);
    c += vec3<f32>(1.0, 0.96, 0.85) * spec * 1.05;

    // Minecraft-style surface transparency: clear from above (~0.42), denser at grazing angles (~0.74)
    let base_alpha = min(texel.a, 0.46);
    let alpha = clamp(base_alpha + fresnel * 0.30, 0.34, 0.76);
    return finish_color(in, c, alpha);
}
