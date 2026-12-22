// Translucent particle shader: camera-relative flat-coloured quads used for
// rain streaks, snowflakes and lightning bolts. Drawn after terrain/water with
// alpha blending and depth test (no depth write).

struct Camera {
    view_proj: mat4x4<f32>,
    fog_color: vec4<f32>,
    // x = fog start, y = fog end, z = 1 if fog on, w = 1 if the shader must gamma-encode.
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
    @location(0) color: vec4<f32>,
    @location(1) rel_pos: vec3<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) color: vec4<f32>) -> VertexOut {
    var out: VertexOut;
    out.clip = cam.view_proj * vec4<f32>(pos, 1.0);
    // Input colour is sRGB; convert RGB to linear while keeping alpha linear.
    out.color = vec4<f32>(pow(max(color.rgb, vec3<f32>(0.0)), vec3<f32>(2.2)), color.a);
    out.rel_pos = pos;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    var c = in.color.rgb;
    if (cam.fog.z > 0.5) {
        c = mix(c, cam.fog_color.rgb, smoothstep(cam.fog.x, cam.fog.y, length(in.rel_pos.xz)));
    }
    if (cam.fog.w > 0.5) {
        c = pow(c, vec3<f32>(1.0 / 2.2));
    }
    return vec4<f32>(c, in.color.a);
}
