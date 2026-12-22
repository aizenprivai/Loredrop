//! Block simulation: water/lava flow and falling sand/gravel.
//!
//! Block changes schedule delayed checks in a min-heap (matching Minecraft's
//! scheduled ticks):
//! * **Water** updates every 5 ticks, spreads up to 7 blocks horizontally,
//!   falls indefinitely, and forms an infinite source when two orthogonal
//!   water sources touch over solid ground or water.
//! * **Lava** updates every 30 ticks (Overworld speed) and spreads up to 3
//!   blocks horizontally.
//! * **Water + lava** creates **obsidian** (lava source), **cobblestone**
//!   (flowing lava meeting water sideways) or **stone** (water flowing onto
//!   flowing lava from above).
//! * **Gravity blocks** (`sand`, `gravel`) check 2 ticks after support changes,
//!   turn into [`FallingBlock`] entities with Minecraft gravity, place
//!   themselves upon landing, or break into a dropped item if landing inside a
//!   non-replaceable block such as a torch.

use crate::entities::{ItemEntities, cube, set_light};
use crate::world::World;
use ahash::AHashSet;
use glam::DVec3;
use ld_core::coords::BlockPos;
use ld_core::world_size::MIN_Y;
use ld_game::{ItemRegistry, ItemStack};
use ld_render::EntityVertex;
use ld_world::{BlockId, BlockRegistry, FluidKind};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Minecraft scheduled-tick delays (at 20 TPS).
const WATER_DELAY: u64 = 5;
const LAVA_DELAY: u64 = 30;
const GRAVITY_DELAY: u64 = 2;
/// Cap per tick so huge cave floods or desert collapses never stall a frame.
const MAX_UPDATES_PER_TICK: usize = 128;
/// Falling blocks despawn if they somehow fall for more than 30 seconds.
const MAX_FALL_AGE: u32 = 600;

const HORIZONTAL: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const NEIGHBORS: [(i32, i32, i32); 6] = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];

/// Cached block IDs for fluid levels and water/lava reactions.
struct FluidIds {
    /// Index 0 = source, 1..=7 = flowing, 8 = falling.
    water: [Option<BlockId>; 9],
    /// Index 0 = source, 1..=3 = flowing, 8 = falling.
    lava: [Option<BlockId>; 9],
    obsidian: Option<BlockId>,
    cobblestone: Option<BlockId>,
    stone: Option<BlockId>,
}

impl FluidIds {
    fn new(reg: &BlockRegistry) -> Self {
        let mut water = [None; 9];
        let mut lava = [None; 9];
        for (id, def) in reg.iter() {
            let lvl = def.fluid_level as usize;
            if lvl < 9 {
                match def.fluid {
                    FluidKind::Water => water[lvl] = Some(id),
                    FluidKind::Lava => lava[lvl] = Some(id),
                    FluidKind::None => {}
                }
            }
        }
        Self {
            water,
            lava,
            obsidian: reg.id("obsidian"),
            cobblestone: reg.id("cobblestone"),
            stone: reg.id("stone"),
        }
    }

    fn block_for(&self, kind: FluidKind, level: u8) -> Option<BlockId> {
        let idx = level as usize;
        if idx >= 9 {
            return None;
        }
        match kind {
            FluidKind::Water => self.water[idx],
            FluidKind::Lava => self.lava[idx],
            FluidKind::None => None,
        }
    }
}

/// A sand or gravel block currently falling through the air.
#[derive(Debug, Clone)]
pub struct FallingBlock {
    pub block: BlockId,
    /// Bottom-centre world position (feet of the 1×1×1 cube).
    pub pos: DVec3,
    pub prev_pos: DVec3,
    pub vel_y: f64,
    pub age: u32,
}

/// Scheduled fluid updates and active falling-block entities.
pub struct BlockSim {
    ids: FluidIds,
    queue: BinaryHeap<Reverse<(u64, i32, i32, i32)>>,
    pending: AHashSet<BlockPos>,
    pub falling: Vec<FallingBlock>,
}

impl BlockSim {
    pub fn new(reg: &BlockRegistry) -> Self {
        Self {
            ids: FluidIds::new(reg),
            queue: BinaryHeap::new(),
            pending: AHashSet::new(),
            falling: Vec::new(),
        }
    }

    /// Call whenever the block at `pos` changes so nearby fluids and gravity
    /// blocks react on their scheduled ticks.
    pub fn notify_block_changed(&mut self, pos: BlockPos, world: &World, tick: u64) {
        self.schedule_if_active(pos, world, tick);
        for (dx, dy, dz) in NEIGHBORS {
            self.schedule_if_active(BlockPos::new(pos.x + dx, pos.y + dy, pos.z + dz), world, tick);
        }
    }

    fn schedule_if_active(&mut self, pos: BlockPos, world: &World, tick: u64) {
        let Some(id) = world.map.block(pos) else { return };
        let def = world.registry.get(id);
        let delay = match def.fluid {
            FluidKind::Water => Some(WATER_DELAY),
            FluidKind::Lava => Some(LAVA_DELAY),
            FluidKind::None if def.gravity => Some(GRAVITY_DELAY),
            FluidKind::None => None,
        };
        if let Some(d) = delay
            && self.pending.insert(pos)
        {
            self.queue.push(Reverse((tick + d, pos.x, pos.y, pos.z)));
        }
    }

    /// Advances scheduled block updates and falling-block entities by one tick.
    pub fn tick(&mut self, world: &mut World, tick: u64, entities: &mut ItemEntities, items: &ItemRegistry) {
        // 1. Scheduled block ticks (water/lava flow, gravity checks).
        let mut processed = 0;
        while processed < MAX_UPDATES_PER_TICK {
            let Some(&Reverse((due, x, y, z))) = self.queue.peek() else { break };
            if due > tick {
                break;
            }
            self.queue.pop();
            let pos = BlockPos::new(x, y, z);
            self.pending.remove(&pos);
            processed += 1;
            self.update_block(pos, world, tick);
        }

        // 2. Falling sand/gravel entities.
        self.tick_falling(world, tick, entities, items);
    }

    fn update_block(&mut self, pos: BlockPos, world: &mut World, tick: u64) {
        let Some(id) = world.map.block(pos) else { return };
        let def = world.registry.get(id);
        if def.gravity {
            self.check_gravity(pos, id, world, tick);
            return;
        }
        let kind = def.fluid;
        if kind != FluidKind::None {
            let level = def.fluid_level;
            self.update_fluid(pos, kind, level, world, tick);
        }
    }

    /// Turns an unsupported sand/gravel block into a [`FallingBlock`] entity.
    fn check_gravity(&mut self, pos: BlockPos, id: BlockId, world: &mut World, tick: u64) {
        let below = BlockPos::new(pos.x, pos.y - 1, pos.z);
        let Some(below_id) = world.map.block(below) else { return };
        if world.registry.get(below_id).solid {
            return;
        }
        world.set_block(pos, BlockId::AIR);
        self.notify_block_changed(pos, world, tick);
        let p = DVec3::new(pos.x as f64 + 0.5, pos.y as f64, pos.z as f64 + 0.5);
        self.falling.push(FallingBlock { block: id, pos: p, prev_pos: p, vel_y: 0.0, age: 0 });
    }

    /// Minecraft-style water/lava flow, decay, infinite water, and water+lava reactions.
    fn update_fluid(&mut self, pos: BlockPos, kind: FluidKind, mut level: u8, world: &mut World, tick: u64) {
        let max_dist: u8 = if kind == FluidKind::Water { 7 } else { 3 };

        // --- Water + Lava reactions ---
        if kind == FluidKind::Lava && self.touches_water(pos, world) {
            let result = if level == 0 { self.ids.obsidian } else { self.ids.cobblestone };
            if let Some(solid) = result {
                world.set_block(pos, solid);
                self.notify_block_changed(pos, world, tick);
            }
            return;
        }

        // --- Level update / decay for non-source fluid blocks ---
        if level > 0 {
            let above = BlockPos::new(pos.x, pos.y + 1, pos.z);
            let above_same = world.map.block(above).is_some_and(|b| world.registry.get(b).fluid == kind);
            let mut source_count = 0u8;
            let mut min_neighbor: Option<u8> = None;
            for (dx, dz) in HORIZONTAL {
                let np = BlockPos::new(pos.x + dx, pos.y, pos.z + dz);
                if let Some(nb) = world.map.block(np) {
                    let nd = world.registry.get(nb);
                    if nd.fluid == kind {
                        if nd.fluid_level == 0 {
                            source_count += 1;
                        }
                        let eff = if nd.fluid_level == 8 { 0 } else { nd.fluid_level };
                        min_neighbor = Some(min_neighbor.map_or(eff, |m| m.min(eff)));
                    }
                }
            }

            // Infinite water source: 2+ adjacent water sources over solid ground or another water source.
            let below_pos = BlockPos::new(pos.x, pos.y - 1, pos.z);
            let support_below = world.map.block(below_pos).is_some_and(|b| {
                let d = world.registry.get(b);
                d.solid || (d.fluid == FluidKind::Water && d.fluid_level == 0)
            });
            let new_level: Option<u8> = if kind == FluidKind::Water && source_count >= 2 && support_below {
                Some(0)
            } else if above_same {
                Some(8)
            } else if let Some(min_n) = min_neighbor {
                let next = min_n + 1;
                (next <= max_dist).then_some(next)
            } else {
                None // no feeder: dries up
            };

            match new_level {
                None => {
                    world.set_block(pos, BlockId::AIR);
                    self.notify_block_changed(pos, world, tick);
                    return;
                }
                Some(nl) if nl != level => {
                    if let Some(nb) = self.ids.block_for(kind, nl) {
                        world.set_block(pos, nb);
                        self.notify_block_changed(pos, world, tick);
                        level = nl;
                    }
                }
                _ => {}
            }
        }

        // --- Flow downward first ---
        let below = BlockPos::new(pos.x, pos.y - 1, pos.z);
        let below_solid = match world.map.block(below) {
            None => true, // unloaded boundary: don't flow into void
            Some(bid) => {
                let bdef = world.registry.get(bid);
                if kind == FluidKind::Water && bdef.fluid == FluidKind::Lava {
                    // Water falling onto lava makes obsidian (source) or stone (flowing).
                    let result = if bdef.fluid_level == 0 { self.ids.obsidian } else { self.ids.stone };
                    if let Some(solid) = result {
                        world.set_block(below, solid);
                        self.notify_block_changed(below, world, tick);
                    }
                    true
                } else if can_flow_into(bid, bdef) {
                    if let Some(fall_id) = self.ids.block_for(kind, 8) {
                        world.set_block(below, fall_id);
                        self.notify_block_changed(below, world, tick);
                    }
                    false
                } else if bdef.fluid == kind {
                    // Refresh falling column below if it isn't already source or falling.
                    if bdef.fluid_level != 0
                        && bdef.fluid_level != 8
                        && let Some(fall_id) = self.ids.block_for(kind, 8)
                    {
                        world.set_block(below, fall_id);
                        self.notify_block_changed(below, world, tick);
                    }
                    false
                } else {
                    bdef.solid
                }
            }
        };

        // --- Spread horizontally (sources always spread; flowing/falling spread on solid ground) ---
        let eff_level = if level == 8 { 0 } else { level };
        if (level == 0 || below_solid) && eff_level < max_dist {
            let next_level = eff_level + 1;
            let Some(flow_id) = self.ids.block_for(kind, next_level) else { return };
            for (dx, dz) in HORIZONTAL {
                let np = BlockPos::new(pos.x + dx, pos.y, pos.z + dz);
                let Some(nid) = world.map.block(np) else { continue };
                let ndef = world.registry.get(nid);
                if kind == FluidKind::Water && ndef.fluid == FluidKind::Lava {
                    let result = if ndef.fluid_level == 0 { self.ids.obsidian } else { self.ids.cobblestone };
                    if let Some(solid) = result {
                        world.set_block(np, solid);
                        self.notify_block_changed(np, world, tick);
                    }
                    continue;
                }
                if kind == FluidKind::Lava && ndef.fluid == FluidKind::Water {
                    let result = if level == 0 { self.ids.obsidian } else { self.ids.cobblestone };
                    if let Some(solid) = result {
                        world.set_block(pos, solid);
                        self.notify_block_changed(pos, world, tick);
                    }
                    return;
                }
                let weaker_same =
                    ndef.fluid == kind && ndef.fluid_level != 8 && ndef.fluid_level > next_level;
                if can_flow_into(nid, ndef) || weaker_same {
                    world.set_block(np, flow_id);
                    self.notify_block_changed(np, world, tick);
                }
            }
        }
    }

    fn touches_water(&self, pos: BlockPos, world: &World) -> bool {
        let check = [
            BlockPos::new(pos.x + 1, pos.y, pos.z),
            BlockPos::new(pos.x - 1, pos.y, pos.z),
            BlockPos::new(pos.x, pos.y, pos.z + 1),
            BlockPos::new(pos.x, pos.y, pos.z - 1),
            BlockPos::new(pos.x, pos.y + 1, pos.z),
        ];
        check
            .into_iter()
            .any(|p| world.map.block(p).is_some_and(|b| world.registry.get(b).fluid == FluidKind::Water))
    }

    /// Moves active falling blocks under Minecraft gravity and lands them.
    fn tick_falling(
        &mut self,
        world: &mut World,
        tick: u64,
        entities: &mut ItemEntities,
        items: &ItemRegistry,
    ) {
        let mut i = 0;
        while i < self.falling.len() {
            let fb = &mut self.falling[i];
            fb.prev_pos = fb.pos;
            fb.age += 1;
            fb.vel_y = (fb.vel_y - 0.04) * 0.98;
            let next_y = fb.pos.y + fb.vel_y;
            let x = fb.pos.x.floor() as i32;
            let z = fb.pos.z.floor() as i32;

            // Stop if falling out of the world or timed out.
            if next_y < MIN_Y as f64 || fb.age >= MAX_FALL_AGE {
                let removed = self.falling.swap_remove(i);
                if let Some(item) = items.for_block(removed.block) {
                    entities.drop_from_block(x, removed.pos.y.floor() as i32, z, ItemStack::new(item, 1));
                }
                continue;
            }

            // Check every block passed through downward so fast falls never tunnel.
            let from_y = fb.pos.y.floor() as i32;
            let to_y = next_y.floor() as i32;
            let mut hit_y: Option<i32> = None;
            for cy in (to_y..=from_y).rev() {
                let p = BlockPos::new(x, cy, z);
                if world.map.block(p).is_none_or(|b| world.registry.get(b).solid) {
                    hit_y = Some(cy);
                    break;
                }
            }
            if let Some(solid_y) = hit_y {
                let removed = self.falling.swap_remove(i);
                let land = BlockPos::new(x, solid_y + 1, z);
                let can_place = world
                    .map
                    .block(land)
                    .is_some_and(|b| b == BlockId::AIR || world.registry.get(b).replaceable);
                if can_place {
                    world.set_block(land, removed.block);
                    self.notify_block_changed(land, world, tick);
                } else if let Some(item) = items.for_block(removed.block) {
                    // Landed on a torch or other non-replaceable non-solid block: drop as item.
                    entities.drop_from_block(land.x, land.y, land.z, ItemStack::new(item, 1));
                }
                continue;
            }
            fb.pos.y = next_y;
            i += 1;
        }
    }

    /// Emits smoothly interpolated full-block cubes for every active falling block.
    pub fn build_vertices(
        &self,
        camera: DVec3,
        alpha: f64,
        block_look: &dyn Fn(BlockId) -> Option<([u32; 6], [u32; 6])>,
        light_of: &dyn Fn(DVec3) -> u8,
        out: &mut Vec<EntityVertex>,
    ) {
        for fb in &self.falling {
            let Some((layers, tints)) = block_look(fb.block) else { continue };
            let p = fb.prev_pos.lerp(fb.pos, alpha);
            let center = (p + DVec3::new(0.0, 0.5, 0.0) - camera).as_vec3();
            let start = out.len();
            cube(out, center, 0.5, 0.0, layers, tints);
            set_light(&mut out[start..], light_of(p + DVec3::new(0.0, 0.5, 0.0)));
        }
    }
}

#[inline]
fn can_flow_into(id: BlockId, def: &ld_world::BlockDef) -> bool {
    id == BlockId::AIR || (def.replaceable && def.fluid == FluidKind::None)
}
