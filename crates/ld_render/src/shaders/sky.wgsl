// Sky shader (v1.0.7 Multi-Profile Shaders: Vanilla, Bliss, BSL, Makeup, Ebin)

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
};
@group(0) @binding(0) var<uniform> cam: Camera;

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

fn shader_id() -> u32 {
    return u32(round(cam.tints[0].w));
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VertexOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var out: VertexOut;
    out.clip = vec4<f32>(p, 0.0, 1.0);
    out.ndc = p;
    return out;
}

fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn hash2(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

fn billboard(dir: vec3<f32>, center: vec3<f32>) -> vec3<f32> {
    let right = vec3<f32>(0.0, 0.0, 1.0);
    let up = normalize(cross(right, center));
    let f = dot(dir, center);
    return vec3<f32>(dot(dir, right) / f, dot(dir, up) / f, f);
}

fn cloud_cell(cell: vec2<f32>) -> f32 {
    let n1 = hash2(floor(cell * 0.25));
    let n2 = hash2(floor(cell * 0.5) + vec2<f32>(17.0, 31.0));
    let n3 = hash2(cell + vec2<f32>(53.0, 11.0));
    let v = n1 * 0.55 + n2 * 0.30 + n3 * 0.15;
    return step(0.56, v);
}

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let sid = shader_id();
    let near = cam.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let dir = normalize(near.xyz / near.w);
    let sun_dir = normalize(cam.sun.xyz + vec3<f32>(0.0001));

    var zen = cam.sky_zenith.rgb;
    var hor = cam.sky_horizon.rgb;
    if (sid == 1u) {
        // Bliss: dreamy soft pastel sky
        zen = mix(zen, vec3<f32>(0.18, 0.36, 0.72), 0.35 * cam.misc.y);
        hor = mix(hor, vec3<f32>(0.78, 0.84, 0.94), 0.40 * cam.misc.y);
    } else if (sid == 2u) {
        // BSL: warm glowing horizon + crisp azure zenith
        zen = mix(zen, vec3<f32>(0.12, 0.38, 0.85), 0.35 * cam.misc.y);
        hor = mix(hor, vec3<f32>(0.92, 0.86, 0.74), 0.35 * cam.misc.y);
    } else if (sid == 3u) {
        // Makeup: vivid cobalt sky
        zen = mix(zen, vec3<f32>(0.08, 0.34, 0.92), 0.42 * cam.misc.y);
    } else if (sid == 4u) {
        // Ebin: dramatic deep sky + fiery golden horizon
        zen = mix(zen, vec3<f32>(0.08, 0.18, 0.48), 0.48 * cam.misc.y);
        hor = mix(hor, vec3<f32>(0.96, 0.68, 0.42), 0.38 * cam.misc.y);
    }

    let up = dir.y;
    var c = mix(hor, zen, smoothstep(0.0, 0.52, up));
    c = mix(c, hor * 0.42, smoothstep(0.0, -0.35, up));

    let toward_sun = max(
        dot(
            normalize(vec3<f32>(dir.x, 0.0, dir.z) + vec3<f32>(0.0001, 0.0, 0.0)),
            normalize(vec3<f32>(sun_dir.x, 0.0, sun_dir.z) + vec3<f32>(0.0001, 0.0, 0.0)),
        ),
        0.0,
    );
    let band = 1.0 - smoothstep(0.0, 0.48, abs(up - 0.04));
    let glow_boost = select(cam.glow.w, max(cam.glow.w, 0.38 * cam.misc.y), sid == 2u || sid == 4u);
    let glow = glow_boost * pow(toward_sun, 2.4) * band;
    c = mix(c, max(cam.glow.rgb, vec3<f32>(1.0, 0.72, 0.42)), clamp(glow, 0.0, 1.0) * 0.85);

    let stars = cam.sun.w;
    if (stars > 0.0 && up > -0.1) {
        let m = max(abs(dir.x), max(abs(dir.y), abs(dir.z)));
        let q = dir / m * 160.0;
        let cell = floor(q);
        if (hash3(cell) > 0.992) {
            let center = vec3<f32>(hash3(cell + 1.0), hash3(cell + 2.0), hash3(cell + 3.0)) * 0.6 + 0.2;
            let d = length(q - cell - center);
            let twinkle = 0.5 + 0.5 * hash3(cell + 7.0);
            let point = 1.0 - smoothstep(0.18, 0.32, d);
            c += vec3<f32>(stars * twinkle * point * smoothstep(-0.1, 0.1, up));
        }
    }

    let clear_sky = 1.0 - clamp(cam.sky_zenith.w, 0.0, 1.0);
    let s = billboard(dir, sun_dir);
    if (s.z > 0.0 && clear_sky > 0.01) {
        let d = max(abs(s.x), abs(s.y));
        let core = 1.0 - step(0.072, d);
        let halo_rad = select(0.38, 0.62, sid == 1u || sid == 2u || sid == 4u);
        let halo = (1.0 - smoothstep(0.072, halo_rad, d)) * select(0.38, 0.68, sid != 0u);
        c += (vec3<f32>(1.0, 0.88, 0.62) * halo + vec3<f32>(1.0, 0.97, 0.88) * core * 3.4) * clear_sky;
    }

    let mdir = -sun_dir;
    let mb = billboard(dir, mdir);
    if (mb.z > 0.0 && clear_sky > 0.01) {
        let half_size = 0.055;
        if (max(abs(mb.x), abs(mb.y)) < half_size) {
            let x = mb.x / half_size;
            let a = cam.misc.x / 8.0 * 6.2831853;
            var lit = true;
            if (a <= 3.1415927) {
                lit = x > -cos(a);
            } else {
                lit = x < cos(a);
            }
            let crater = hash3(floor(vec3<f32>(mb.xy / half_size * 4.0, 3.0))) > 0.7;
            var moon = vec3<f32>(0.86, 0.89, 0.97);
            if (crater) {
                moon *= 0.80;
            }
            if (lit) {
                c = mix(c, moon, clear_sky);
            } else {
                c = mix(c, c * 0.55, clear_sky);
            }
        }
    }

    // Blocky Minecraft clouds (warmer volumetric-style rim on Bliss/BSL/Ebin!)
    if (up > 0.035) {
        let plane = dir.xz / up * 6.5;
        let cell = floor(plane);
        let here = cloud_cell(cell);
        if (here > 0.5) {
            let sun_step = step(0.5, cloud_cell(cell + sign(sun_dir.xz + vec2<f32>(0.001))));
            let shade = mix(0.80, 1.0, sun_step);
            let day_col = mix(vec3<f32>(0.24, 0.28, 0.38), vec3<f32>(0.98, 0.98, 1.0), cam.misc.y);
            let warm_tint = select(cam.glow.rgb, vec3<f32>(1.0, 0.84, 0.62), sid == 2u || sid == 4u);
            let warm_col = mix(day_col, warm_tint * 1.15, clamp(glow_boost * 0.55, 0.0, 0.55));
            let overcast_tint = mix(warm_col, vec3<f32>(0.42, 0.45, 0.52), clamp(cam.sky_zenith.w * 0.7, 0.0, 0.7));
            let fade = smoothstep(0.035, 0.24, up) * 0.86;
            c = mix(c, overcast_tint * shade, fade);
        }
    }

    let flash = clamp(cam.sky_horizon.w, 0.0, 1.0);
    if (flash > 0.001 && up > -0.05) {
        c += vec3<f32>(0.35, 0.40, 0.55) * flash * smoothstep(-0.05, 0.55, up);
    }

    if (sid != 0u) {
        c = aces_tonemap(c * 1.12);
    }
    if (cam.fog.w > 0.5) {
        c = pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    }
    return vec4<f32>(c, 1.0);
}
