//! Articulated 3D player character mesh builder & Third-Person camera helper
//! (like Minecraft's F5 view) so players can see their selected skin in-world.

use glam::{DVec3, Vec3};
use ld_render::EntityVertex;
use loredrop::world::World;

/// Camera perspective mode (`View` button on Xbox / `F5` on PC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraView {
    #[default]
    FirstPerson,
    ThirdPersonBack,
    ThirdPersonFront,
}

impl CameraView {
    pub fn next(self) -> Self {
        match self {
            Self::FirstPerson => Self::ThirdPersonBack,
            Self::ThirdPersonBack => Self::ThirdPersonFront,
            Self::ThirdPersonFront => Self::FirstPerson,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::FirstPerson => "First Person",
            Self::ThirdPersonBack => "Third Person (Back)",
            Self::ThirdPersonFront => "Third Person (Front)",
        }
    }
}

/// Computes the camera position and `(yaw, pitch)` for the active [`CameraView`],
/// pulling the 3rd-person camera closer if a solid block is in the way.
pub fn resolve_camera(
    eye: DVec3,
    yaw_deg: f32,
    pitch_deg: f32,
    view: CameraView,
    world: &World,
) -> (DVec3, f32, f32) {
    if view == CameraView::FirstPerson {
        return (eye, yaw_deg, pitch_deg);
    }
    let yr = yaw_deg.to_radians();
    let pr = pitch_deg.to_radians();
    let forward = DVec3::new((-yr.sin() * pr.cos()) as f64, (-pr.sin()) as f64, (yr.cos() * pr.cos()) as f64);
    let dir = match view {
        CameraView::ThirdPersonBack => -forward,
        CameraView::ThirdPersonFront => forward,
        CameraView::FirstPerson => DVec3::ZERO,
    };
    let max_dist = 4.0f64;
    let mut dist = max_dist;
    let steps = 24;
    for i in 1..=steps {
        let d = max_dist * (i as f64 / steps as f64);
        let probe = eye + dir * d;
        let bp = ld_core::coords::BlockPos::new(
            probe.x.floor() as i32,
            probe.y.floor() as i32,
            probe.z.floor() as i32,
        );
        if world.map.block(bp).is_some_and(|b| world.registry.get(b).solid) {
            dist = (d - 0.25).max(0.5);
            break;
        }
    }
    let cam_pos = eye + dir * dist;
    match view {
        CameraView::ThirdPersonBack => (cam_pos, yaw_deg, pitch_deg),
        CameraView::ThirdPersonFront => (cam_pos, (yaw_deg + 180.0).rem_euclid(360.0), -pitch_deg),
        CameraView::FirstPerson => (eye, yaw_deg, pitch_deg),
    }
}

/// Emits an articulated 3D player character (head, torso, left/right arms,
/// left/right legs) textured with the player's selected skin layer.
#[allow(clippy::too_many_arguments)]
pub fn emit_player_model(
    feet_pos: DVec3,
    cam_pos: DVec3,
    yaw_deg: f32,
    pitch_deg: f32,
    walk_phase: f32,
    skin_layer: u32,
    light: u8,
    out: &mut Vec<EntityVertex>,
) {
    let base = (feet_pos - cam_pos).as_vec3();
    let yaw = -yaw_deg.to_radians();
    let (sy, cy) = yaw.sin_cos();
    let rot_y = |v: Vec3| Vec3::new(v.x * cy + v.z * sy, v.y, -v.x * sy + v.z * cy);

    let swing = walk_phase.sin() * 0.65;
    let color = ((light as u32) << 24) | 0x00FF_FFFF;

    // Helper: emit one box with local pivot, size, X-rotation (pitch/swing), and skin UV region
    let mut emit_part = |pivot: Vec3,
                         offset: Vec3,
                         size: Vec3,
                         rx: f32,
                         uv_min: [f32; 2],
                         uv_max: [f32; 2]| {
        let (sx, cx) = rx.sin_cos();
        let xform = |p: Vec3| {
            let lp = p + offset;
            let rp = Vec3::new(lp.x, lp.y * cx - lp.z * sx, lp.y * sx + lp.z * cx);
            base + rot_y(pivot + rp)
        };
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;
        let faces: [([Vec3; 4], f32); 6] = [
            // Front (+Z)
            (
                [
                    Vec3::new(-hx, -hy, hz),
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(hx, hy, hz),
                    Vec3::new(-hx, hy, hz),
                ],
                1.0,
            ),
            // Back (-Z)
            (
                [
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(-hx, hy, -hz),
                    Vec3::new(hx, hy, -hz),
                ],
                0.85,
            ),
            // Left (-X)
            (
                [
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(-hx, -hy, hz),
                    Vec3::new(-hx, hy, hz),
                    Vec3::new(-hx, hy, -hz),
                ],
                0.8,
            ),
            // Right (+X)
            (
                [
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(hx, hy, -hz),
                    Vec3::new(hx, hy, hz),
                ],
                0.8,
            ),
            // Top (+Y)
            (
                [
                    Vec3::new(-hx, hy, hz),
                    Vec3::new(hx, hy, hz),
                    Vec3::new(hx, hy, -hz),
                    Vec3::new(-hx, hy, -hz),
                ],
                1.0,
            ),
            // Bottom (-Y)
            (
                [
                    Vec3::new(-hx, -hy, -hz),
                    Vec3::new(hx, -hy, -hz),
                    Vec3::new(hx, -hy, hz),
                    Vec3::new(-hx, -hy, hz),
                ],
                0.65,
            ),
        ];
        let uvs =
            [[uv_min[0], uv_max[1]], [uv_max[0], uv_max[1]], [uv_max[0], uv_min[1]], [uv_min[0], uv_min[1]]];
        for (quad, shade) in faces {
            let s = (shade * 255.0) as u32;
            let shaded = (color & 0xFF00_0000) | (s << 16) | (s << 8) | s;
            let pts = quad.map(xform);
            for &idx in &[0usize, 1, 2, 0, 2, 3] {
                out.push(EntityVertex {
                    pos: pts[idx].to_array(),
                    uv: uvs[idx],
                    layer: skin_layer,
                    color: shaded,
                });
            }
        }
    };

    // Standard Minecraft 64x64 front-face UVs (normalized 0..1)
    // Head: 8x8 at (8,8)..(16,16)
    emit_part(
        Vec3::new(0.0, 1.44, 0.0),
        Vec3::new(0.0, 0.22, 0.0),
        Vec3::new(0.44, 0.44, 0.44),
        pitch_deg.to_radians() * 0.6,
        [8.0 / 64.0, 8.0 / 64.0],
        [16.0 / 64.0, 16.0 / 64.0],
    );
    // Torso: 8x12 at (20,20)..(28,32)
    emit_part(
        Vec3::new(0.0, 1.08, 0.0),
        Vec3::ZERO,
        Vec3::new(0.46, 0.68, 0.24),
        0.0,
        [20.0 / 64.0, 20.0 / 64.0],
        [28.0 / 64.0, 32.0 / 64.0],
    );
    // Right Arm & Left Arm
    emit_part(
        Vec3::new(0.34, 1.38, 0.0),
        Vec3::new(0.0, -0.28, 0.0),
        Vec3::new(0.22, 0.66, 0.22),
        swing,
        [44.0 / 64.0, 20.0 / 64.0],
        [48.0 / 64.0, 32.0 / 64.0],
    );
    emit_part(
        Vec3::new(-0.34, 1.38, 0.0),
        Vec3::new(0.0, -0.28, 0.0),
        Vec3::new(0.22, 0.66, 0.22),
        -swing,
        [36.0 / 64.0, 52.0 / 64.0],
        [40.0 / 64.0, 1.0],
    );
    // Right Leg & Left Leg
    emit_part(
        Vec3::new(0.12, 0.72, 0.0),
        Vec3::new(0.0, -0.36, 0.0),
        Vec3::new(0.22, 0.72, 0.22),
        -swing,
        [4.0 / 64.0, 20.0 / 64.0],
        [8.0 / 64.0, 32.0 / 64.0],
    );
    emit_part(
        Vec3::new(-0.12, 0.72, 0.0),
        Vec3::new(0.0, -0.36, 0.0),
        Vec3::new(0.22, 0.72, 0.22),
        swing,
        [20.0 / 64.0, 52.0 / 64.0],
        [24.0 / 64.0, 1.0],
    );
}
