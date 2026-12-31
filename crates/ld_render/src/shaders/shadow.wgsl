// Sun Shadow Map depth-only shader (2048x2048 shadowtex0 for Iris / BSL / Bliss shadows).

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
    iris_params: vec4<f32>,
    iris_params2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> cam: Camera;

@vertex
fn vs_shadow(@location(0) packed: vec3<u32>, @location(1) origin: vec4<f32>) -> @builtin(position) vec4<f32> {
    let a = packed.x;
    let local = vec3<f32>(f32(a & 31u), f32((a >> 5u) & 31u), f32((a >> 10u) & 31u));
    let rel = local + origin.xyz;
    return cam.light_view_proj * vec4<f32>(rel, 1.0);
}
