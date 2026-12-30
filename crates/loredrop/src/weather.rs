//! World-side weather helpers: roof/surface queries, rain exposure, lightning
//! bolts and building rain/snow/lightning triangles for the renderer.

use crate::world::World;
use glam::{DVec3, Vec3};
use ld_core::coords::BlockPos;
use ld_core::world_size::{MAX_Y, MIN_Y, SECTIONS_PER_COLUMN};
use ld_game::weather::{Precipitation, Weather, precipitation_for_biome};
use ld_render::ParticleVertex;
use ld_world::FluidKind;

/// An active lightning bolt visible in the world for a fraction of a second.
#[derive(Debug, Clone, Copy)]
pub struct LightningBolt {
    pub x: f64,
    pub y_ground: f64,
    pub z: f64,
    /// Ticks remaining before the bolt vanishes.
    pub ttl: u32,
    /// Visual seed for the bolt's jagged path.
    pub seed: u32,
}

/// Highest Y coordinate in column `(x, z)` that blocks falling rain/snow
/// (solid blocks, leaves, water, lava — not air or short replaceable plants).
/// Returns `MIN_Y - 1` if the column is unloaded or completely empty.
pub fn surface_y(world: &World, x: i32, z: i32) -> i32 {
    let pos = BlockPos::new(x, 0, z);
    let Some(col) = world.map.get(pos.chunk()) else {
        return MIN_Y - 1;
    };
    let (lx, _, lz) = pos.local();
    let (lx, lz) = (lx as usize, lz as usize);
    for s in (0..SECTIONS_PER_COLUMN as usize).rev() {
        if col.section(s).is_empty() {
            continue;
        }
        let base_y = MIN_Y + (s as i32) * 16;
        for ly in (0..16).rev() {
            let y = base_y + ly;
            let id = col.get(lx, y, lz);
            if id == ld_world::BlockId::AIR {
                continue;
            }
            let def = world.registry.get(id);
            if def.solid || def.fluid != FluidKind::None || !def.replaceable {
                return y;
            }
        }
    }
    MIN_Y - 1
}

/// What kind of precipitation falls at `(x, y, z)` when it is raining.
pub fn precipitation_at(world: &World, x: i32, y: i32, z: i32) -> Precipitation {
    precipitation_at_with_season(world, x, y, z, None)
}

/// Same as [`precipitation_at`], shifting temperate rain to snow during Winter.
pub fn precipitation_at_with_season(
    world: &World,
    x: i32,
    y: i32,
    z: i32,
    season: Option<ld_game::season::SeasonState>,
) -> Precipitation {
    let pos = BlockPos::new(x, y, z);
    let Some(col) = world.map.get(pos.chunk()) else {
        return Precipitation::Rain;
    };
    let (lx, _, lz) = pos.local();
    let biome = world.biomes.get(col.biome(lx as usize, lz as usize));
    let base = precipitation_for_biome(&biome.name, biome.snowy, y);
    if base == Precipitation::Rain && season.is_some_and(|s| s.temp_offset <= -0.4) {
        Precipitation::Snow
    } else {
        base
    }
}

/// True if `pos` is currently being rained on (active rain, rainy biome, open sky).
pub fn is_exposed_to_rain(world: &World, weather: &Weather, pos: DVec3) -> bool {
    if !weather.is_raining() {
        return false;
    }
    let (x, y, z) = (pos.x.floor() as i32, pos.y.floor() as i32, pos.z.floor() as i32);
    if precipitation_at(world, x, y, z) != Precipitation::Rain {
        return false;
    }
    pos.y >= surface_y(world, x, z) as f64
}

/// Builds camera-relative translucent triangles for falling rain/snow and any
/// active lightning bolts.
#[allow(clippy::too_many_arguments)]
pub fn build_weather_particles(
    world: &World,
    weather: &Weather,
    bolts: &[LightningBolt],
    eye: DVec3,
    daylight: f32,
    time: f32,
    draw_precip: bool,
    out: &mut Vec<ParticleVertex>,
) {
    build_weather_particles_with_season(world, weather, bolts, eye, daylight, time, draw_precip, None, out);
}

/// Same as [`build_weather_particles`], factoring in seasonal winter snowfall.
#[allow(clippy::too_many_arguments)]
pub fn build_weather_particles_with_season(
    world: &World,
    weather: &Weather,
    bolts: &[LightningBolt],
    eye: DVec3,
    daylight: f32,
    time: f32,
    draw_precip: bool,
    season: Option<ld_game::season::SeasonState>,
    out: &mut Vec<ParticleVertex>,
) {
    // 1. Lightning bolts (always drawn during strikes).
    for bolt in bolts {
        emit_lightning(bolt, eye, out);
    }

    // 2. Falling rain streaks and snowflakes around the camera.
    if !draw_precip || weather.rain_level <= 0.01 {
        return;
    }
    let radius: i32 = 10;
    let r2_max = (radius * radius + 5) as f32;
    let cx = eye.x.floor() as i32;
    let cy = eye.y.floor() as i32;
    let cz = eye.z.floor() as i32;
    let lit = 0.32 + 0.68 * daylight.clamp(0.0, 1.0);

    for dz in -radius..=radius {
        for dx in -radius..=radius {
            let d2 = (dx * dx + dz * dz) as f32;
            if d2 > r2_max {
                continue;
            }
            let x = cx + dx;
            let z = cz + dz;
            let ground = surface_y(world, x, z) + 1;
            let y_min = (cy - 5).max(ground);
            let y_max = (cy + 11).min(MAX_Y);
            if y_min >= y_max {
                continue;
            }
            let precip = precipitation_at_with_season(world, x, y_min, z, season);
            if precip == Precipitation::None {
                continue;
            }
            // Fade out cleanly near the outer ring so precipitation doesn't pop in.
            let edge_fade = (1.0 - (d2 / r2_max).powi(2)).clamp(0.0, 1.0);
            let strength = weather.rain_level * edge_fade;
            if strength <= 0.02 {
                continue;
            }
            let span = (y_max - y_min) as f32;
            let base_x = x as f64 - eye.x;
            let base_z = z as f64 - eye.z;
            let base_y = y_min as f64 - eye.y;

            match precip {
                Precipitation::Rain => {
                    let color = [0.64 * lit, 0.78 * lit, 0.96 * lit, 0.42 * strength];
                    // Two staggered vertical streaks per column, falling briskly.
                    for k in 0..2u32 {
                        let h = hash2(x, z, k);
                        let ox = 0.15 + hash_f(h) * 0.70;
                        let oz = 0.15 + hash_f(h.wrapping_mul(2654435761)) * 0.70;
                        let speed = 17.5 + hash_f(h ^ 0x5A5A_1234) * 3.5;
                        let phase = hash_f(h.wrapping_mul(1597334677)) * span;
                        let rel_y = (span - (time * speed + phase).rem_euclid(span)).max(0.0);
                        let px = (base_x + ox as f64) as f32;
                        let py = base_y as f32 + rel_y;
                        let pz = (base_z + oz as f64) as f32;
                        let len = 0.85_f32.min(rel_y + 0.15);
                        emit_crossed_quad(out, Vec3::new(px, py, pz), 0.026, len, color);
                    }
                }
                Precipitation::Snow => {
                    let color = [0.95 * lit, 0.97 * lit, 1.0 * lit, 0.78 * strength];
                    // Two drifting flakes per column, falling slowly with gentle sway.
                    for k in 0..2u32 {
                        let h = hash2(x, z, k + 10);
                        let speed = 1.9 + hash_f(h) * 0.8;
                        let phase = hash_f(h.wrapping_mul(2246822519)) * span;
                        let rel_y = (span - (time * speed + phase).rem_euclid(span)).max(0.0);
                        let sway_phase = hash_f(h ^ 0xA3C5_9127) * std::f32::consts::TAU;
                        let ox = 0.5 + (time * 1.1 + sway_phase).sin() * 0.35;
                        let oz = 0.5 + (time * 0.9 + sway_phase * 1.7).cos() * 0.35;
                        let px = (base_x + ox as f64) as f32;
                        let py = base_y as f32 + rel_y;
                        let pz = (base_z + oz as f64) as f32;
                        emit_crossed_quad(out, Vec3::new(px, py, pz), 0.065, 0.11, color);
                    }
                }
                Precipitation::None => {}
            }
        }
    }
}

/// Emits two crossed vertical quads centred horizontally at `bottom`, rising by `height`.
fn emit_crossed_quad(out: &mut Vec<ParticleVertex>, bottom: Vec3, half_w: f32, height: f32, color: [f32; 4]) {
    let top = bottom + Vec3::new(0.0, height, 0.0);
    for (dx, dz) in [(half_w, half_w), (half_w, -half_w)] {
        let off = Vec3::new(dx, 0.0, dz);
        let a = (bottom - off).to_array();
        let b = (bottom + off).to_array();
        let c = (top + off).to_array();
        let d = (top - off).to_array();
        out.extend_from_slice(&[
            ParticleVertex { pos: a, color },
            ParticleVertex { pos: b, color },
            ParticleVertex { pos: c, color },
            ParticleVertex { pos: a, color },
            ParticleVertex { pos: c, color },
            ParticleVertex { pos: d, color },
        ]);
    }
}

/// Draws a jagged vertical lightning bolt (bright core + soft outer halo).
fn emit_lightning(bolt: &LightningBolt, eye: DVec3, out: &mut Vec<ParticleVertex>) {
    let alpha = (bolt.ttl as f32 / 8.0).clamp(0.0, 1.0);
    let core = [0.96, 0.98, 1.0, 0.95 * alpha];
    let halo = [0.68, 0.80, 1.0, 0.32 * alpha];
    let segments = 12usize;
    let total_h = 96.0_f32;
    let step_h = total_h / segments as f32;
    let base = Vec3::new((bolt.x - eye.x) as f32, (bolt.y_ground - eye.y) as f32, (bolt.z - eye.z) as f32);

    let mut prev = base;
    for i in 1..=segments {
        let h = hash2(bolt.seed as i32, i as i32, 99);
        // Keep ground impact pinned at (0, 0); zigzag smoothly higher up.
        let jitter_scale = if i == segments { 3.5 } else { 2.2 };
        let jx = (hash_f(h) - 0.5) * jitter_scale;
        let jz = (hash_f(h.wrapping_mul(2654435761)) - 0.5) * jitter_scale;
        let next = base + Vec3::new(jx, i as f32 * step_h, jz);
        for &(half_w, col) in &[(0.45_f32, halo), (0.16_f32, core)] {
            for (dx, dz) in [(half_w, 0.0), (0.0, half_w)] {
                let off = Vec3::new(dx, 0.0, dz);
                let a = (prev - off).to_array();
                let b = (prev + off).to_array();
                let c = (next + off).to_array();
                let d = (next - off).to_array();
                out.extend_from_slice(&[
                    ParticleVertex { pos: a, color: col },
                    ParticleVertex { pos: b, color: col },
                    ParticleVertex { pos: c, color: col },
                    ParticleVertex { pos: a, color: col },
                    ParticleVertex { pos: c, color: col },
                    ParticleVertex { pos: d, color: col },
                ]);
            }
        }
        prev = next;
    }
}

#[inline]
fn hash2(x: i32, z: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (z as u32).wrapping_mul(668_265_263)
        ^ salt.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

#[inline]
fn hash_f(h: u32) -> f32 {
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}
