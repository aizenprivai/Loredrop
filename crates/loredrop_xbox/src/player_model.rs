//! Articulated 3D player character mesh builder (smooth Minecraft 3rd-person
//! F5 view) AND First-Person Viewmodel (right hand + held sword/block/tool +
//! left-hand off-hand/shield with smooth attack swing and walking bob).

use glam::{DVec3, Mat3, Vec3};
use ld_render::EntityVertex;
use loredrop::entities::ItemLook;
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

fn shade_color(light: u8, shade: f32, tint: u32) -> u32 {
    let r = (((tint >> 16) & 255) as f32 * shade) as u32;
    let g = (((tint >> 8) & 255) as f32 * shade) as u32;
    let b = ((tint & 255) as f32 * shade) as u32;
    ((light as u32) << 24) | (r.min(255) << 16) | (g.min(255) << 8) | b.min(255)
}

fn push_quad(
    out: &mut Vec<EntityVertex>,
    c: [Vec3; 4],
    uv0: [f32; 2],
    uv1: [f32; 2],
    layer: u32,
    color: u32,
) {
    let v = [
        EntityVertex { pos: c[0].to_array(), uv: [uv0[0], uv1[1]], layer, color },
        EntityVertex { pos: c[1].to_array(), uv: [uv1[0], uv1[1]], layer, color },
        EntityVertex { pos: c[2].to_array(), uv: [uv1[0], uv0[1]], layer, color },
        EntityVertex { pos: c[3].to_array(), uv: [uv0[0], uv0[1]], layer, color },
    ];
    out.extend_from_slice(&[v[0], v[1], v[2], v[0], v[2], v[3]]);
}

/// Emits an oriented textured 3D box with per-face UV rectangles
/// (order: East +X, West -X, Up +Y, Down -Y, South +Z front, North -Z back).
#[allow(clippy::too_many_arguments)]
fn emit_box_faces(
    out: &mut Vec<EntityVertex>,
    origin: Vec3,
    rot: Mat3,
    half: Vec3,
    face_uvs: [([f32; 2], [f32; 2]); 6],
    layers: [u32; 6],
    tints: [u32; 6],
    light: u8,
) {
    let xform = |p: Vec3| origin + rot * p;
    let (hx, hy, hz) = (half.x, half.y, half.z);
    let faces: [([Vec3; 4], f32, usize); 6] = [
        ([Vec3::new(hx, -hy, hz), Vec3::new(hx, -hy, -hz), Vec3::new(hx, hy, -hz), Vec3::new(hx, hy, hz)], 0.78, 0),
        ([Vec3::new(-hx, -hy, -hz), Vec3::new(-hx, -hy, hz), Vec3::new(-hx, hy, hz), Vec3::new(-hx, hy, -hz)], 0.78, 1),
        ([Vec3::new(-hx, hy, hz), Vec3::new(hx, hy, hz), Vec3::new(hx, hy, -hz), Vec3::new(-hx, hy, -hz)], 1.0, 2),
        ([Vec3::new(-hx, -hy, -hz), Vec3::new(hx, -hy, -hz), Vec3::new(hx, -hy, hz), Vec3::new(-hx, -hy, hz)], 0.55, 3),
        ([Vec3::new(-hx, -hy, hz), Vec3::new(hx, -hy, hz), Vec3::new(hx, hy, hz), Vec3::new(-hx, hy, hz)], 0.90, 4),
        ([Vec3::new(hx, -hy, -hz), Vec3::new(-hx, -hy, -hz), Vec3::new(-hx, hy, -hz), Vec3::new(hx, hy, -hz)], 0.85, 5),
    ];
    for (pts, shade, fi) in faces {
        let (uv0, uv1) = face_uvs[fi];
        push_quad(out, pts.map(xform), uv0, uv1, layers[fi], shade_color(light, shade, tints[fi]));
    }
}

/// Emits an oriented textured 3D box with uniform UVs on all 6 faces.
#[allow(clippy::too_many_arguments)]
fn emit_box(
    out: &mut Vec<EntityVertex>,
    origin: Vec3,
    rot: Mat3,
    half: Vec3,
    uv0: [f32; 2],
    uv1: [f32; 2],
    layers: [u32; 6],
    tints: [u32; 6],
    light: u8,
) {
    emit_box_faces(out, origin, rot, half, [(uv0, uv1); 6], layers, tints, light);
}

fn uv_rect(x: f32, y: f32, w: f32, h: f32) -> ([f32; 2], [f32; 2]) {
    ([x / 64.0, y / 64.0], [(x + w) / 64.0, (y + h) / 64.0])
}

/// Emits an articulated 3D player character with smooth Minecraft-style walking
/// animation, interpolated feet position, and true 6-face Minecraft 64×64 skin UVs
/// (so ThirdPersonBack shows the back of the head/hair and ThirdPersonFront shows the face!).
#[allow(clippy::too_many_arguments)]
pub fn emit_player_model(
    feet_pos: DVec3,
    cam_pos: DVec3,
    body_yaw_deg: f32,
    head_yaw_deg: f32,
    pitch_deg: f32,
    walk_phase: f32,
    walk_amp: f32,
    swing_progress: f32,
    skin_layer: u32,
    light: u8,
    out: &mut Vec<EntityVertex>,
) {
    let base = (feet_pos - cam_pos).as_vec3();
    let body_rot = Mat3::from_rotation_y(-body_yaw_deg.to_radians());
    let head_rel_yaw = (head_yaw_deg - body_yaw_deg).clamp(-55.0, 55.0).to_radians();

    let amp = walk_amp.clamp(0.0, 1.0);
    let swing = walk_phase.sin() * 0.62 * amp;
    let arm_attack = -(swing_progress * std::f32::consts::PI).sin() * 1.15;
    let subtle_bob = (walk_phase * 2.0).sin().abs() * 0.03 * amp;
    let base = base + Vec3::new(0.0, subtle_bob, 0.0);

    let mut emit_part_6 = |pivot: Vec3, offset: Vec3, size: Vec3, local_rot: Mat3, uvs: [([f32; 2], [f32; 2]); 6]| {
        let world_rot = body_rot * local_rot;
        let center = base + body_rot * (pivot + local_rot * offset);
        emit_box_faces(out, center, world_rot, size * 0.5, uvs, [skin_layer; 6], [0xFF_FFFF; 6], light);
    };

    // Head: +Z (index 4) is front FACE [8,8,8,8], -Z (index 5) is BACK HAIR [24,8,8,8]!
    let head_uvs = [
        uv_rect(16.0, 8.0, 8.0, 8.0),  // East (+X)
        uv_rect(0.0, 8.0, 8.0, 8.0),   // West (-X)
        uv_rect(8.0, 0.0, 8.0, 8.0),   // Up (+Y)
        uv_rect(16.0, 0.0, 8.0, 8.0),  // Down (-Y)
        uv_rect(8.0, 8.0, 8.0, 8.0),   // South (+Z) — Face!
        uv_rect(24.0, 8.0, 8.0, 8.0),  // North (-Z) — Back of head!
    ];
    let head_rot = Mat3::from_rotation_y(-head_rel_yaw) * Mat3::from_rotation_x(pitch_deg.clamp(-65.0, 65.0).to_radians());
    emit_part_6(Vec3::new(0.0, 1.40, 0.0), Vec3::new(0.0, 0.22, 0.0), Vec3::new(0.45, 0.45, 0.45), head_rot, head_uvs);

    // Torso: +Z is front tunic [20,20,8,12], -Z is back tunic [32,20,8,12]
    let torso_uvs = [
        uv_rect(28.0, 20.0, 4.0, 12.0),
        uv_rect(16.0, 20.0, 4.0, 12.0),
        uv_rect(20.0, 16.0, 8.0, 4.0),
        uv_rect(28.0, 16.0, 8.0, 4.0),
        uv_rect(20.0, 20.0, 8.0, 12.0), // Front
        uv_rect(32.0, 20.0, 8.0, 12.0), // Back
    ];
    emit_part_6(Vec3::new(0.0, 1.05, 0.0), Vec3::ZERO, Vec3::new(0.48, 0.68, 0.24), Mat3::IDENTITY, torso_uvs);

    // Arms & Legs
    let r_arm = [uv_rect(44.0, 20.0, 4.0, 12.0); 6];
    let l_arm = [uv_rect(36.0, 52.0, 4.0, 12.0); 6];
    let r_leg = [uv_rect(4.0, 20.0, 4.0, 12.0); 6];
    let l_leg = [uv_rect(20.0, 52.0, 4.0, 12.0); 6];
    emit_part_6(Vec3::new(-0.34, 1.32, 0.0), Vec3::new(0.0, -0.28, 0.0), Vec3::new(0.20, 0.66, 0.20), Mat3::from_rotation_x(-swing + arm_attack), r_arm);
    emit_part_6(Vec3::new(0.34, 1.32, 0.0), Vec3::new(0.0, -0.28, 0.0), Vec3::new(0.20, 0.66, 0.20), Mat3::from_rotation_x(swing), l_arm);
    emit_part_6(Vec3::new(-0.12, 0.70, 0.0), Vec3::new(0.0, -0.35, 0.0), Vec3::new(0.22, 0.70, 0.22), Mat3::from_rotation_x(swing), r_leg);
    emit_part_6(Vec3::new(0.12, 0.70, 0.0), Vec3::new(0.0, -0.35, 0.0), Vec3::new(0.22, 0.70, 0.22), Mat3::from_rotation_x(-swing), l_leg);
}

/// Emits the Minecraft-style First-Person Viewmodel:
/// - Right hand: player's 64×64 skin arm (when empty) OR held 3D block / sword / tool
/// - Left hand: equipped off-hand item (e.g. Shield, block, torch)
///
/// Drawn in camera-relative space right in front of the player with swing & walk bob!
#[allow(clippy::too_many_arguments)]
pub fn emit_first_person_viewmodel(
    yaw_deg: f32,
    pitch_deg: f32,
    walk_phase: f32,
    walk_amp: f32,
    swing_progress: f32,
    skin_layer: u32,
    main_hand: Option<&ItemLook>,
    off_hand: Option<&ItemLook>,
    light: u8,
    out: &mut Vec<EntityVertex>,
) {
    // Camera basis matching ld_render::Camera (exact right-handed screen X=right, Y=up, -Z=forward)
    let yr = yaw_deg.to_radians();
    let pr = pitch_deg.to_radians();
    let forward = Vec3::new(-yr.sin() * pr.cos(), -pr.sin(), yr.cos() * pr.cos()).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward).normalize();
    let cam_basis = Mat3::from_cols(right, up, -forward);

    let bob_x = walk_phase.sin() * 0.016 * walk_amp;
    let bob_y = -(walk_phase * 2.0).sin().abs() * 0.018 * walk_amp;
    let s = (swing_progress * std::f32::consts::PI).sin();

    // Helper: crisp double-sided textured quad (zero stretched thin side-edge artifacts!)
    let emit_flat_item = |out: &mut Vec<EntityVertex>, center: Vec3, rot: Mat3, hw: f32, hh: f32, layer: u32, tint: u32| {
        let pts = [
            center + rot * Vec3::new(-hw, -hh, 0.0),
            center + rot * Vec3::new(hw, -hh, 0.0),
            center + rot * Vec3::new(hw, hh, 0.0),
            center + rot * Vec3::new(-hw, hh, 0.0),
        ];
        push_quad(out, pts, [0.0, 0.0], [1.0, 1.0], layer, shade_color(light, 0.96, tint));
    };

    // --- RIGHT HAND (Main Hand — bottom-right, exact Minecraft framing!) ---
    let rh_local = Vec3::new(0.32 + bob_x - s * 0.14, -0.27 + bob_y + s * 0.09, -0.50 - s * 0.08);
    let rh_pos = cam_basis * rh_local;
    match main_hand {
        None => {
            let arm_rot = cam_basis
                * Mat3::from_rotation_y(-0.32 + s * 0.45)
                * Mat3::from_rotation_x(-0.52 - s * 0.85)
                * Mat3::from_rotation_z(0.16);
            emit_box(
                out,
                rh_pos + cam_basis * Vec3::new(0.05, -0.05, 0.06),
                arm_rot,
                Vec3::new(0.065, 0.065, 0.22),
                [44.0 / 64.0, 20.0 / 64.0],
                [48.0 / 64.0, 32.0 / 64.0],
                [skin_layer; 6],
                [0xFF_FFFF; 6],
                light,
            );
        }
        Some(ItemLook::Cube { layers, tints }) => {
            let blk_rot = cam_basis
                * Mat3::from_rotation_y(0.68 - s * 0.55)
                * Mat3::from_rotation_x(-0.18 - s * 0.70);
            emit_box(out, rh_pos, blk_rot, Vec3::splat(0.10), [0.0, 0.0], [1.0, 1.0], *layers, *tints, light);
        }
        Some(ItemLook::Flat { layer, tint }) => {
            let item_rot = cam_basis
                * Mat3::from_rotation_y(-0.42 + s * 0.50)
                * Mat3::from_rotation_x(-0.14 - s * 0.90)
                * Mat3::from_rotation_z(-0.18);
            emit_flat_item(out, rh_pos + cam_basis * Vec3::new(0.0, 0.04, 0.0), item_rot, 0.16, 0.16, *layer, *tint);
        }
    }

    // --- LEFT HAND (Off-Hand / Shield — bottom-left, exact Minecraft framing!) ---
    if let Some(off) = off_hand {
        let lh_local = Vec3::new(-0.34 - bob_x, -0.28 + bob_y, -0.48);
        let lh_pos = cam_basis * lh_local;
        match off {
            ItemLook::Cube { layers, tints } => {
                let blk_rot = cam_basis * Mat3::from_rotation_y(-0.65) * Mat3::from_rotation_x(-0.15);
                emit_box(out, lh_pos, blk_rot, Vec3::splat(0.095), [0.0, 0.0], [1.0, 1.0], *layers, *tints, light);
            }
            ItemLook::Flat { layer, tint } => {
                let shield_rot = cam_basis * Mat3::from_rotation_y(0.28) * Mat3::from_rotation_x(-0.08);
                emit_flat_item(out, lh_pos + cam_basis * Vec3::new(0.0, 0.02, 0.0), shield_rot, 0.14, 0.17, *layer, *tint);
            }
        }
    }
}
