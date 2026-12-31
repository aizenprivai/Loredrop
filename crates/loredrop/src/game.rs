//! The game simulation, advanced at a fixed 20 ticks per second.
//!
//! Rendering may run at any framerate; it draws the player *between* the last
//! two tick positions (interpolation) so motion stays smooth at 144 FPS even
//! though physics only updates 20 times a second — exactly like Minecraft.

use crate::world::World;
use glam::DVec3;
use ld_config::Settings;
use ld_input::{Action, InputState};
use ld_physics::player::{MoveInput, PlayerBody};

/// Simulation rate. Do not change: game balance (speeds, timings) assumes 20.
pub const TICKS_PER_SECOND: f64 = 20.0;
/// Two jump presses within this many ticks count as a double-tap (fly toggle).
const DOUBLE_TAP_TICKS: u64 = 7;

/// Game modes (GDD §2). Survival rules (mining time, drops) arrive later in
/// Phase 5; health and hunger in Phase 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Creative,
    Survival,
}

/// Block IDs the game logic needs often.
pub struct GameIds {
    pub crafting_table: Option<ld_world::BlockId>,
    pub furnace: Option<ld_world::BlockId>,
    pub lit_furnace: Option<ld_world::BlockId>,
    pub lore_tablet: Option<ld_world::BlockId>,
    pub chiseled_sandstone: Option<ld_world::BlockId>,
    pub deepslate_bricks: Option<ld_world::BlockId>,
    pub cactus: Option<ld_world::BlockId>,
}

/// Phase 15 #15: Tactile controller vibration pulses queued by gameplay events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HapticPulse {
    BlockBreak,
    MeleeHit,
    PlayerHurt,
    Thunder,
}

pub struct Game {
    pub world: World,
    /// The world clock (day/night cycle).
    pub time: ld_game::time::WorldTime,
    /// Fractional day ticks not yet added (for day lengths other than 20 min).
    time_accum: f64,
    /// Current weather (clear, rain, snow, thunderstorms).
    pub weather: ld_game::weather::Weather,
    /// Active lightning bolts currently flashing in the world.
    pub lightning: Vec<crate::weather::LightningBolt>,
    /// Fluid flow (water/lava) and falling blocks (sand/gravel).
    pub sim: crate::sim::BlockSim,
    spawn: DVec3,
    /// Set once the spawn column has loaded and the player was placed safely.
    placed: bool,
    pub player: PlayerBody,
    pub mode: GameMode,
    /// Look direction in degrees (Minecraft convention, see ld_render::Camera).
    pub yaw: f32,
    pub pitch: f32,
    /// Ticks simulated since start.
    pub tick: u64,
    /// Player position and eye height at the previous tick (for interpolation).
    prev_pos: DVec3,
    prev_eye: f64,
    pub(crate) eye: f64,
    last_jump_press: Option<u64>,
    sprint_toggled: bool,
    sneak_toggled: bool,
    /// Test mode: walk forward and jump on its own.
    pub autopilot: bool,
    pub items: std::sync::Arc<ld_game::ItemRegistry>,
    pub inventory: ld_game::Inventory,
    /// The block under the crosshair, if within reach.
    pub target: Option<ld_physics::RayHit>,
    pub(crate) attack_cooldown: u32,
    pub(crate) use_cooldown: u32,
    pub(crate) ids: GameIds,
    /// Set by the app while a menu is open: the world ignores game input.
    pub input_blocked: bool,
    pub recipes: std::sync::Arc<ld_game::RecipeBook>,
    /// A menu the game wants opened (set when using a block like a crafting table).
    pub open_request: Option<crate::screens::Screen>,
    pub drops: std::sync::Arc<ld_game::mining::DropTable>,
    /// Dropped items lying in the world.
    pub entities: crate::entities::ItemEntities,
    /// Survival mining: the block being broken and how far along (0..1).
    pub breaking: Option<(ld_core::coords::BlockPos, f32)>,
    /// Ticks to wait before starting to mine the next block (Minecraft: 5).
    pub(crate) break_delay: u32,
    pub(crate) rng: u64,
    /// Furnaces placed in the world, by position (created when first opened).
    pub furnaces: std::collections::HashMap<ld_core::coords::BlockPos, ld_game::furnace::Furnace>,
    /// Story fragments for lore tablets.
    pub lore: std::sync::Arc<ld_assets::Lore>,
    /// Fragments the player has read, in discovery order: (era, index within era).
    pub journal: Vec<(String, usize)>,
    /// Health, hunger and air (only used in Survival).
    pub stats: ld_game::stats::PlayerStats,
    pub difficulty: ld_game::stats::Difficulty,
    /// Ticks spent eating the held food (32 = done).
    pub eating: u32,
    /// Ticks since the last arm swing (drives the attack cooldown).
    pub ticks_since_swing: u32,
    /// Creatures and arrows.
    pub mobs: crate::mobs::Mobs,
    /// Creatures to place in front of the player once the ground has loaded (`--summon`).
    pub pending_summons: Vec<String>,
    /// Optional explicit season override (`--season` or Xbox Pause Menu); `None` follows world time.
    pub season_override: Option<ld_game::season::Season>,
    /// Sound events queued during ticks, drained each frame by the audio engine.
    pub sound_events: Vec<ld_audio::SoundEvent>,
    /// Modified blocks tracked by block name for Phase 9 persistence.
    pub block_edits: std::collections::HashMap<ld_core::coords::BlockPos, String>,
    /// Saved block edits waiting for their chunk column to finish generating.
    pending_saved_blocks: Vec<(ld_core::coords::BlockPos, ld_world::BlockId)>,
    /// Chunks already checked for lakes hovering above cave air (realistic waterfalls).
    waterfall_checked: std::collections::HashSet<ld_core::coords::ChunkPos>,
    /// Optional smooth 360° analog stick `(forward, strafe)` input from Xbox controller.
    pub analog_move: Option<(f64, f64)>,
    /// Phase 15 #1: Toggleable Vein Miner / Tree Capitator (when sneaking).
    pub vein_miner_enabled: bool,
    /// Phase 15 #15: Haptic rumble events drained each frame by Xbox controller driver.
    pub haptic_events: Vec<HapticPulse>,
}

/// Ancient progression blessings awakened by discovering lore steles.
#[derive(Debug, Clone, Copy)]
pub struct SteleResonance {
    pub discovered: usize,
    pub total: usize,
    pub title: &'static str,
    pub mining_mult: f32,
    pub melee_mult: f32,
    pub summary: &'static str,
}

impl Game {
    /// Computes the active Stele Resonance blessing from the player's journal.
    pub fn stele_resonance(&self) -> SteleResonance {
        let n = self.journal.len();
        let total = self.lore.fragments.len().max(1);
        let (title, mining_mult, melee_mult, summary) = match n {
            0 => ("Unawakened Wayfarer", 1.0, 1.0, "Find ancient steles in ruins to awaken the Loom."),
            1..=2 => ("Wayfarer's Spark", 1.10, 1.0, "+10% Mining Speed"),
            3..=5 => ("Mason's Grip", 1.20, 1.15, "+20% Mining Speed · +15% Melee Damage"),
            6..=9 => ("Ember Ward", 1.25, 1.20, "+25% Mining Speed · +20% Melee Damage"),
            10..=13 => ("Sight of the Loom", 1.35, 1.25, "+35% Mining Speed · +25% Melee Damage"),
            14..=17 => ("Hollow's Bane", 1.42, 1.35, "+42% Mining Speed · +35% Melee Damage"),
            _ => ("Master of the Chronicle", 1.50, 1.40, "+50% Mining Speed · +40% Melee Damage"),
        };
        SteleResonance { discovered: n, total, title, mining_mult, melee_mult, summary }
    }
}

impl Game {
    pub fn new(
        world: World,
        items: std::sync::Arc<ld_game::ItemRegistry>,
        recipes: std::sync::Arc<ld_game::RecipeBook>,
        drops: std::sync::Arc<ld_game::mining::DropTable>,
        autopilot: bool,
    ) -> Self {
        let ids = GameIds {
            crafting_table: world.registry.id("crafting_table"),
            furnace: world.registry.id("furnace"),
            lit_furnace: world.registry.id("lit_furnace"),
            lore_tablet: world.registry.id("lore_tablet"),
            chiseled_sandstone: world.registry.id("chiseled_sandstone"),
            deepslate_bricks: world.registry.id("deepslate_bricks"),
            cactus: world.registry.id("cactus"),
        };
        // A starter hotbar of tools & building blocks + Shield in off-hand!
        let mut inventory = ld_game::Inventory::default();
        for (i, name) in [
            "grass_block",
            "iron_sword",
            "iron_pickaxe",
            "stone",
            "oak_planks",
            "oak_log",
            "glass",
            "torch",
            "crafting_table",
        ]
        .iter()
        .enumerate()
        {
            if let Some(item) = items.id(name) {
                let count = if items.get(item).max_stack == 1 { 1 } else { 64 };
                inventory.slots[i] = Some(ld_game::ItemStack::new(item, count));
            }
        }
        if let Some(shield) = items.id("shield") {
            inventory.offhand = Some(ld_game::ItemStack::new(shield, 1));
        }
        // Spawn on dry land near the world origin (the generator decides).
        let (sx, sy, sz) = world.generator().find_spawn();
        let spawn = DVec3::new(sx as f64 + 0.5, sy as f64, sz as f64 + 0.5);
        let player = PlayerBody::new(spawn);
        let eye = player.eye_height();
        let weather = ld_game::weather::Weather::new(world.seed);
        let sim = crate::sim::BlockSim::new(&world.registry);
        Self {
            time: ld_game::time::WorldTime::default(),
            time_accum: 0.0,
            weather,
            lightning: Vec::new(),
            sim,
            prev_pos: player.pos,
            prev_eye: eye,
            eye,
            world,
            spawn,
            placed: false,
            player,
            mode: GameMode::Creative,
            yaw: 180.0, // face north (−Z)
            pitch: 10.0,
            tick: 0,
            last_jump_press: None,
            sprint_toggled: false,
            sneak_toggled: false,
            autopilot,
            items,
            inventory,
            target: None,
            attack_cooldown: 0,
            use_cooldown: 0,
            ids,
            input_blocked: false,
            recipes,
            open_request: None,
            drops,
            entities: Default::default(),
            breaking: None,
            break_delay: 0,
            rng: 0x2545_F491_4F6C_DD1D,
            furnaces: Default::default(),
            lore: std::sync::Arc::new(ld_assets::Lore { fragments: Vec::new() }),
            journal: Vec::new(),
            stats: Default::default(),
            difficulty: ld_game::stats::Difficulty::Normal,
            eating: 0,
            ticks_since_swing: 100,
            mobs: crate::mobs::Mobs::new(std::sync::Arc::new(
                ld_game::mobs::MobRegistry::from_toml(
                    "mob = []",
                    &ld_game::ItemRegistry::empty(),
                    &ld_world::BiomeRegistry::empty(),
                )
                .expect("empty mob list"),
            )),
            pending_summons: Vec::new(),
            season_override: None,
            sound_events: Vec::new(),
            block_edits: std::collections::HashMap::new(),
            pending_saved_blocks: Vec::new(),
            waterfall_checked: std::collections::HashSet::new(),
            analog_move: None,
            vein_miner_enabled: true,
            haptic_events: Vec::new(),
        }
    }

    /// Captures the full Phase 9 [`ld_save::WorldSave`] snapshot for disk persistence.
    pub fn to_save(&self) -> ld_save::WorldSave {
        let mut inventory = Vec::new();
        for (slot, stack) in self.inventory.slots.iter().enumerate() {
            if let Some(s) = stack {
                inventory.push(ld_save::SavedStack {
                    slot,
                    item: self.items.get(s.item).name.clone(),
                    count: s.count,
                    damage: s.damage,
                });
            }
        }
        for (i, stack) in self.inventory.armor.iter().enumerate() {
            if let Some(s) = stack {
                inventory.push(ld_save::SavedStack {
                    slot: ld_game::inventory::SLOTS + i,
                    item: self.items.get(s.item).name.clone(),
                    count: s.count,
                    damage: s.damage,
                });
            }
        }
        ld_save::WorldSave {
            meta: ld_save::WorldMeta {
                format_version: ld_save::FORMAT_VERSION,
                seed: self.world.seed,
                time_ticks: self.time.ticks,
                season_override: self.season_override.map(|s| s.display_name().to_string()),
                raining: self.weather.raining,
                thundering: self.weather.thundering,
            },
            player: ld_save::PlayerSave {
                pos: [self.player.pos.x, self.player.pos.y, self.player.pos.z],
                yaw: self.yaw,
                pitch: self.pitch,
                flying: self.player.flying,
                creative: self.mode == GameMode::Creative,
                health: self.stats.health,
                food: self.stats.food,
                saturation: self.stats.saturation,
                air: self.stats.air,
                selected_slot: self.inventory.selected,
                inventory,
                journal: self.journal.clone(),
            },
            block_edits: self.block_edits.clone(),
            hollow_placed: self.mobs.placed.iter().copied().collect(),
        }
    }

    /// Restores player state, world time, season, weather, inventory, journal,
    /// and modified blocks from a Phase 9 [`ld_save::WorldSave`].
    pub fn apply_save(&mut self, save: &ld_save::WorldSave) {
        self.time.ticks = save.meta.time_ticks;
        self.season_override = save.meta.season_override.as_deref().and_then(ld_game::season::Season::parse);
        self.weather.raining = save.meta.raining;
        self.weather.thundering = save.meta.thundering;

        self.player.pos = DVec3::new(save.player.pos[0], save.player.pos[1], save.player.pos[2]);
        self.prev_pos = self.player.pos;
        self.yaw = save.player.yaw;
        self.pitch = save.player.pitch;
        self.player.flying = save.player.flying;
        self.mode = if save.player.creative { GameMode::Creative } else { GameMode::Survival };
        self.placed = true;
        self.stats.health = save.player.health;
        self.stats.food = save.player.food;
        self.stats.saturation = save.player.saturation;
        self.stats.air = save.player.air;
        self.inventory.selected = save.player.selected_slot.min(8);
        self.inventory.slots.fill(None);
        self.inventory.armor.fill(None);
        for st in &save.player.inventory {
            if let Some(id) = self.items.id(&st.item) {
                let mut stack = ld_game::ItemStack::new(id, st.count);
                stack.damage = st.damage;
                if st.slot < self.inventory.slots.len() {
                    self.inventory.slots[st.slot] = Some(stack);
                } else if st.slot < ld_game::inventory::SLOTS + 4 {
                    self.inventory.armor[st.slot - ld_game::inventory::SLOTS] = Some(stack);
                }
            }
        }
        self.journal = save.player.journal.clone();
        self.block_edits = save.block_edits.clone();
        self.pending_saved_blocks.clear();
        for (&pos, name) in &save.block_edits {
            if let Some(id) = self.world.registry.id(name) {
                self.pending_saved_blocks.push((pos, id));
            }
        }
        for &pos in &save.hollow_placed {
            self.mobs.placed.insert(pos);
        }
    }

    /// Current seasonal state (respecting `season_override` if set).
    pub fn season(&self) -> ld_game::season::SeasonState {
        match self.season_override {
            Some(s) => ld_game::season::SeasonState::fixed(s),
            None => ld_game::season::SeasonState::from_ticks(
                self.time.ticks,
                ld_game::season::DEFAULT_DAYS_PER_SEASON,
            ),
        }
    }

    /// Advances the world by one tick.
    pub fn tick(&mut self, input: &mut InputState, settings: &Settings) {
        self.advance_time(settings);
        self.tick_weather(settings);
        self.prev_pos = self.player.pos;
        self.prev_eye = self.eye;
        self.tick += 1;
        self.ticks_since_swing = self.ticks_since_swing.saturating_add(1);

        // Don't simulate the player until the ground under them exists.
        if !self.world.is_loaded(self.player_chunk()) {
            return;
        }
        if !self.placed {
            self.place_safely();
        }
        if !self.pending_saved_blocks.is_empty() {
            let world = &mut self.world;
            self.pending_saved_blocks.retain(|&(pos, id)| {
                if world.is_loaded(pos.chunk()) {
                    world.set_block(pos, id);
                    false
                } else {
                    true
                }
            });
        }

        // Double-tap jump toggles flight in Creative (Minecraft behaviour).
        while input.take_press(Action::Jump) {
            if self.mode == GameMode::Creative {
                match self.last_jump_press {
                    Some(t) if self.tick - t <= DOUBLE_TAP_TICKS => {
                        self.player.flying = !self.player.flying;
                        log::debug!("flying toggled: {}", self.player.flying);
                        self.last_jump_press = None;
                    }
                    _ => self.last_jump_press = Some(self.tick),
                }
            }
        }

        let axis = |pos: Action, neg: Action| (input.is_held(pos) as i32 - input.is_held(neg) as i32) as f64;
        let (fwd, strafe) = if let Some((af, as_)) = self.analog_move {
            if af.abs() > 0.01 || as_.abs() > 0.01 {
                (af.clamp(-1.0, 1.0), as_.clamp(-1.0, 1.0))
            } else {
                (axis(Action::MoveForward, Action::MoveBackward), axis(Action::StrafeLeft, Action::StrafeRight))
            }
        } else {
            (axis(Action::MoveForward, Action::MoveBackward), axis(Action::StrafeLeft, Action::StrafeRight))
        };
        let mut mv = MoveInput {
            forward: fwd,
            strafe,
            jump: input.is_held(Action::Jump),
            sneak: input.is_held(Action::Sneak),
            sprint: input.is_held(Action::Sprint),
        };

        // Toggle modes: a press flips the state instead of holding.
        if settings.controls.toggle_sprint {
            if input.take_press(Action::Sprint) {
                self.sprint_toggled = !self.sprint_toggled;
            }
            if mv.forward <= 0.0 {
                self.sprint_toggled = false;
            }
            mv.sprint = self.sprint_toggled;
        } else {
            while input.take_press(Action::Sprint) {}
        }
        if settings.controls.toggle_sneak {
            if input.take_press(Action::Sneak) {
                self.sneak_toggled = !self.sneak_toggled;
            }
            mv.sneak = self.sneak_toggled;
        } else {
            while input.take_press(Action::Sneak) {}
        }

        if self.autopilot {
            // Walk a slow circle, sprinting, jumping every 2 seconds.
            mv = MoveInput { forward: 1.0, sprint: true, jump: self.tick.is_multiple_of(40), ..mv };
            self.yaw += 1.5;
        }

        if self.input_blocked || self.stats.is_dead() {
            mv = MoveInput::default(); // a menu is open (or dead): stand still
        }
        let survival = self.mode == GameMode::Survival;
        if survival && !self.stats.can_sprint() {
            mv.sprint = false; // too hungry to sprint
        }
        self.player.fluid = self.fluid_at_body();
        let (was_on_ground, pos_before) = (self.player.on_ground, self.player.pos);
        self.player.tick(mv, self.yaw as f64, &self.world);
        if survival {
            self.survival_tick(mv, was_on_ground, pos_before);
        }
        if !self.input_blocked {
            self.interact(input);
        }
        let player_box = self.player.aabb();
        self.entities.tick(&self.world, &player_box, &mut self.inventory, &self.items);
        self.sim.tick(&mut self.world, self.tick, &mut self.entities, &self.items);
        if self.tick.is_multiple_of(5) {
            self.activate_cave_waterfalls();
        }
        self.tick_furnaces();
        self.tick_mobs();

        // Smoothly lower/raise the camera when sneaking (Minecraft eases this too).
        self.eye += (self.player.eye_height() - self.eye) * 0.5;

        // Safety net: in Creative, falling out of the world brings you back.
        if self.mode == GameMode::Creative && self.player.pos.y < -128.0 {
            self.player = PlayerBody::new(self.spawn);
            self.prev_pos = self.player.pos;
            self.placed = false;
        }
    }

    /// Scans one newly loaded chunk near the player for water/lava hovering above
    /// cave air and triggers BlockSim so lakes realistically cascade into caves.
    fn activate_cave_waterfalls(&mut self) {
        let center = self.player_chunk();
        let mut target: Option<ld_core::coords::ChunkPos> = None;
        'outer: for dz in -3..=3 {
            for dx in -3..=3 {
                let cp = ld_core::coords::ChunkPos::new(center.x + dx, center.z + dz);
                if !self.waterfall_checked.contains(&cp)
                    && self.world.map.block(ld_core::coords::BlockPos::new(cp.x * 16, 64, cp.z * 16)).is_some()
                {
                    target = Some(cp);
                    break 'outer;
                }
            }
        }
        let Some(cp) = target else { return };
        self.waterfall_checked.insert(cp);
        let bx0 = cp.x * 16;
        let bz0 = cp.z * 16;
        let mut woken = 0usize;
        for lx in 0..16 {
            for lz in 0..16 {
                for y in 20..96 {
                    let p = ld_core::coords::BlockPos::new(bx0 + lx, y, bz0 + lz);
                    if let Some(id) = self.world.map.block(p)
                        && self.world.registry.get(id).fluid != ld_world::FluidKind::None
                    {
                        let below = ld_core::coords::BlockPos::new(p.x, p.y - 1, p.z);
                        if let Some(bid) = self.world.map.block(below) {
                            let bdef = self.world.registry.get(bid);
                            if bdef.replaceable && bdef.fluid == ld_world::FluidKind::None {
                                self.sim.notify_block_changed(p, &self.world, self.tick);
                                woken += 1;
                                if woken >= 24 {
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Interpolated feet position for smooth 120 FPS 3rd-person rendering (zero teleporting).
    pub fn feet_position(&self, alpha: f64) -> DVec3 {
        self.prev_pos.lerp(self.player.pos, alpha)
    }

    /// Sets a block in the world and schedules fluid/gravity neighbour updates.
    pub fn set_world_block(&mut self, pos: ld_core::coords::BlockPos, block: ld_world::BlockId) {
        let name = self.world.registry.get(block).name.clone();
        self.block_edits.insert(pos, name);
        self.world.set_block(pos, block);
        self.sim.notify_block_changed(pos, &self.world, self.tick);
    }

    /// Which liquid the player's body is in (lava wins over water).
    fn fluid_at_body(&self) -> ld_physics::player::Fluid {
        use ld_physics::player::Fluid;
        let p = self.player.pos;
        let mut fluid = Fluid::None;
        for dy in [0.1, 0.9] {
            let b = self.world.map.block(ld_core::coords::BlockPos::new(
                p.x.floor() as i32,
                (p.y + dy).floor() as i32,
                p.z.floor() as i32,
            ));
            if let Some(id) = b {
                match self.world.registry.get(id).fluid {
                    ld_world::FluidKind::Lava => return Fluid::Lava,
                    ld_world::FluidKind::Water => fluid = Fluid::Water,
                    ld_world::FluidKind::None => {}
                }
            }
        }
        fluid
    }

    /// The block at the player's eyes.
    fn block_at_eyes(&self) -> Option<ld_world::BlockId> {
        let p = self.player.pos + DVec3::new(0.0, self.eye, 0.0);
        self.world.map.block(ld_core::coords::BlockPos::new(
            p.x.floor() as i32,
            p.y.floor() as i32,
            p.z.floor() as i32,
        ))
    }

    /// Phase 15 #2: Returns normalized dynamic light intensity (`0.0..=1.0`)
    /// when holding a light-emitting block/item (torch, lava, lit furnace) in
    /// either main hand or off-hand.
    pub fn held_light_intensity(&self) -> f32 {
        let mut best = 0u8;
        for stack in [self.inventory.held(), self.inventory.offhand].into_iter().flatten() {
            let def = self.items.get(stack.item);
            if let ld_game::ItemKind::Block(b) = def.kind {
                best = best.max(self.world.registry.get(b).light);
            } else if def.name.contains("torch") || def.name.contains("lava") || def.name.contains("lantern") {
                best = best.max(14);
            }
        }
        (best as f32 / 15.0).clamp(0.0, 1.0)
    }

    /// Hurts the player (Survival only), reducing by armour where it applies.
    pub fn hurt(&mut self, amount: f32, source: ld_game::stats::DamageSource) {
        if self.mode != GameMode::Survival {
            return;
        }
        let reduced = if source.armor_applies() { self.armor_reduce(amount) } else { amount };
        self.stats.damage(reduced, source);
        self.sound_events.push(ld_audio::SoundEvent::Hurt);
        self.haptic_events.push(HapticPulse::PlayerHurt);
    }

    /// Worn armour pieces' stats.
    fn worn_armor(&self) -> impl Iterator<Item = ld_game::ArmorInfo> + '_ {
        self.inventory.armor.iter().flatten().filter_map(|s| match &self.items.get(s.item).kind {
            ld_game::ItemKind::Armor(a) => Some(a.clone()),
            _ => None,
        })
    }

    /// Reduces damage by worn armour (Minecraft's formula) and wears the
    /// armour down: each piece loses max(1, damage / 4) durability.
    pub fn armor_reduce(&mut self, amount: f32) -> f32 {
        let (defense, toughness) =
            self.worn_armor().fold((0.0, 0.0), |(d, t), a| (d + a.defense as f32, t + a.toughness));
        if defense <= 0.0 {
            return amount;
        }
        let wear = ((amount / 4.0) as u16).max(1);
        for i in 0..4 {
            if let Some(stack) = self.inventory.armor[i]
                && let ld_game::ItemKind::Armor(a) = &self.items.get(stack.item).kind
            {
                let damage = stack.damage + wear;
                self.inventory.armor[i] =
                    (damage < a.durability).then_some(ld_game::ItemStack { damage, ..stack });
            }
        }
        ld_game::stats::armor_reduction(amount, defense, toughness)
    }

    /// Total armour points worn (0–20).
    pub fn armor_points(&self) -> i32 {
        self.worn_armor().map(|a| a.defense).sum()
    }

    /// Hunger, environmental damage and breath, once per Survival tick.
    fn survival_tick(&mut self, mv: MoveInput, was_on_ground: bool, pos_before: DVec3) {
        use ld_game::stats::{DamageSource, fall_damage};
        use ld_physics::player::Fluid;
        let fluid = self.player.fluid;
        // Exhaustion from movement (Minecraft values).
        let moved =
            glam::DVec2::new(self.player.pos.x - pos_before.x, self.player.pos.z - pos_before.z).length();
        if fluid == Fluid::Water {
            self.stats.exhaust(0.01 * moved as f32);
        } else if self.player.sprinting {
            self.stats.exhaust(0.1 * moved as f32);
        }
        if was_on_ground && !self.player.on_ground && self.player.vel.y > 0.0 && fluid == Fluid::None {
            self.stats.exhaust(if self.player.sprinting { 0.2 } else { 0.05 });
        }
        let _ = mv;
        // Falling.
        if let Some(d) = self.player.landed_after_fall.take() {
            let dmg = fall_damage(d);
            if dmg > 0.0 {
                self.hurt(dmg, DamageSource::Fall);
            }
        }
        // Lava and fire.
        if fluid == Fluid::Lava {
            self.hurt(4.0, DamageSource::Lava);
            self.stats.fire_ticks = self.stats.fire_ticks.max(300);
        }
        // Stuck inside a solid block.
        if let Some(id) = self.block_at_eyes()
            && self.world.registry.get(id).is_opaque()
            && self.world.registry.get(id).solid
        {
            self.hurt(1.0, DamageSource::Suffocation);
        }
        // Touching a cactus.
        if self.touching(self.ids.cactus) {
            self.hurt(1.0, DamageSource::Cactus);
        }
        // Below the world.
        if self.player.pos.y < -128.0 {
            self.hurt(4.0, DamageSource::Void);
        }
        // Rain puts out fire when exposed to the open sky.
        if self.stats.fire_ticks > 0
            && crate::weather::is_exposed_to_rain(
                &self.world,
                &self.weather,
                self.player.pos + DVec3::new(0.0, 0.5, 0.0),
            )
        {
            self.stats.fire_ticks = 0;
        }
        let eyes_in_water = self
            .block_at_eyes()
            .is_some_and(|b| self.world.registry.get(b).fluid == ld_world::FluidKind::Water);
        self.stats.tick(self.difficulty, eyes_in_water, fluid == Fluid::Water);
    }

    /// Whether the player's hitbox (slightly enlarged) touches this block type.
    fn touching(&self, block: Option<ld_world::BlockId>) -> bool {
        let Some(block) = block else { return false };
        let a = self.player.aabb();
        let (min, max) = (
            (a.min - DVec3::splat(0.01)).floor().as_ivec3(),
            (a.max + DVec3::splat(0.01)).floor().as_ivec3(),
        );
        for x in min.x..=max.x {
            for y in min.y..=max.y {
                for z in min.z..=max.z {
                    if self.world.map.block(ld_core::coords::BlockPos::new(x, y, z)) == Some(block) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Advances weather transitions and triggers lightning strikes during storms.
    fn tick_weather(&mut self, settings: &Settings) {
        for b in &mut self.lightning {
            b.ttl = b.ttl.saturating_sub(1);
        }
        self.lightning.retain(|b| b.ttl > 0);
        if self.weather.tick(settings.gameplay.weather_cycle) && self.placed {
            self.spawn_lightning_near_player();
        }
    }

    /// Picks an open rainy column near the player, spawns a visible bolt, and
    /// deals Minecraft's 5 lightning damage + fire to entities within 3.5 blocks.
    fn spawn_lightning_near_player(&mut self) {
        let angle = self.next_random_pub() as f64 * std::f64::consts::TAU;
        let dist = 14.0 + self.next_random_pub() as f64 * 30.0;
        let x = (self.player.pos.x + angle.cos() * dist).floor() as i32;
        let z = (self.player.pos.z + angle.sin() * dist).floor() as i32;
        let y_top = crate::weather::surface_y(&self.world, x, z);
        if y_top < ld_core::world_size::MIN_Y {
            return;
        }
        if crate::weather::precipitation_at(&self.world, x, y_top + 1, z)
            != ld_game::weather::Precipitation::Rain
        {
            return;
        }
        let strike = DVec3::new(x as f64 + 0.5, (y_top + 1) as f64, z as f64 + 0.5);
        let seed = (self.next_random_pub() * u32::MAX as f32) as u32;
        self.lightning.push(crate::weather::LightningBolt {
            x: strike.x,
            y_ground: strike.y,
            z: strike.z,
            ttl: 8,
            seed,
        });
        self.sound_events.push(ld_audio::SoundEvent::Thunder { intensity: 0.9 });
        if self.player.pos.distance(strike) <= 3.5 {
            self.hurt(5.0, ld_game::stats::DamageSource::Fire);
            if self.mode == GameMode::Survival {
                self.stats.fire_ticks = self.stats.fire_ticks.max(160);
            }
        }
        for i in 0..self.mobs.list.len() {
            if self.mobs.list[i].pos.distance(strike) <= 3.5 {
                self.mobs.hurt(i, 5.0, strike, 0.3);
                self.mobs.list[i].burning = self.mobs.list[i].burning.max(160);
            }
        }
    }

    /// Moves the clock forward one game tick's worth of day: exactly one day
    /// tick with Minecraft's 20-minute day, proportionally more or less otherwise.
    fn advance_time(&mut self, settings: &Settings) {
        if !settings.gameplay.daylight_cycle {
            return;
        }
        let minutes = settings.gameplay.day_length_minutes.max(1) as f64;
        self.time_accum += ld_game::time::DAY_TICKS as f64 / (minutes * 60.0 * 20.0);
        let whole = self.time_accum.floor();
        self.time.ticks += whole as u64;
        self.time_accum -= whole;
    }

    /// Creatures: spawning, AI, their attacks on the player, deaths and loot.
    fn tick_mobs(&mut self) {
        if !self.pending_summons.is_empty() && self.placed {
            let names = std::mem::take(&mut self.pending_summons);
            let fwd = self.look_dir();
            let side = glam::DVec3::new(fwd.z, 0.0, -fwd.x).normalize_or_zero();
            let n = names.len() as f64;
            for (i, name) in names.iter().enumerate() {
                match self.mobs.defs.id(name) {
                    Some(kind) => {
                        let base =
                            self.player.pos + glam::DVec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero() * 5.0;
                        let p = base + side * ((i as f64 - (n - 1.0) / 2.0) * 2.2);
                        // Put it on the ground at that spot.
                        let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
                        let y = (self.player.pos.y as i32 - 8..self.player.pos.y as i32 + 8)
                            .rev()
                            .find(|&y| {
                                let solid = |yy| {
                                    self.world
                                        .map
                                        .block(ld_core::coords::BlockPos::new(x, yy, z))
                                        .is_some_and(|b| self.world.registry.get(b).solid)
                                };
                                solid(y - 1) && !solid(y) && !solid(y + 1)
                            })
                            .unwrap_or(self.player.pos.y as i32);
                        self.mobs.spawn(kind, glam::DVec3::new(p.x, y as f64, p.z));
                    }
                    None => log::warn!("--summon: unknown creature '{name}'"),
                }
            }
        }
        for chunk in std::mem::take(&mut self.world.newly_loaded) {
            self.mobs.spawn_animals_in(&self.world, chunk);
        }
        let darkening = (self.time.sky_darkening() + self.weather.sky_darkening()).min(11);
        self.mobs.spawn_hostiles(&self.world, self.player.pos, self.difficulty, darkening);
        let target = crate::mobs::Target {
            feet: self.player.pos,
            eyes: self.player.pos + DVec3::new(0.0, self.eye, 0.0),
            aabb: self.player.aabb(),
            attackable: self.mode == GameMode::Survival && !self.stats.is_dead(),
        };
        let (events, deaths) = self.mobs.tick(&self.world, target, self.difficulty, darkening, &self.weather);
        for e in events {
            let (damage, from) = match e {
                crate::mobs::MobEvent::HurtPlayer { damage, from } => (damage, from),
                crate::mobs::MobEvent::SetBlock { pos, block } => {
                    self.set_world_block(pos, block);
                    continue;
                }
            };
            let before = self.stats.health;
            self.hurt(damage, ld_game::stats::DamageSource::Attack);
            if self.stats.health < before {
                // Knockback away from the attacker (Minecraft strength 0.4).
                let away = glam::DVec2::new(self.player.pos.x - from.x, self.player.pos.z - from.z)
                    .normalize_or_zero();
                self.player.vel.x = self.player.vel.x / 2.0 + away.x * 0.4;
                self.player.vel.z = self.player.vel.z / 2.0 + away.y * 0.4;
                if self.player.on_ground {
                    self.player.vel.y = 0.4;
                }
            }
        }
        for crate::mobs::Death { pos, kind, carrying } in deaths {
            let drops = self.mobs.defs.get(kind).drops.clone();
            let mut stacks = ld_game::mining::roll_drops(&drops, || self.next_random_pub());
            // A Hollow drops the block it was carrying.
            if let Some(item) = carrying.and_then(|b| self.items.for_block(b)) {
                stacks.push(ld_game::ItemStack::new(item, 1));
            }
            for s in stacks {
                self.entities.drop_from_block(
                    pos.x.floor() as i32,
                    pos.y.floor() as i32,
                    pos.z.floor() as i32,
                    s,
                );
            }
        }
        self.mobs.despawn(&self.world, self.player.pos);
    }

    /// Smelts in every furnace and swaps the block between lit and unlit.
    fn tick_furnaces(&mut self) {
        let (Some(unlit), Some(lit)) = (self.ids.furnace, self.ids.lit_furnace) else { return };
        let mut changes = Vec::new();
        for (pos, f) in self.furnaces.iter_mut() {
            if f.tick(&self.recipes, &self.items) {
                changes.push((*pos, if f.is_lit() { lit } else { unlit }));
            }
        }
        for (pos, block) in changes {
            self.world.set_block(pos, block);
        }
    }

    /// Moves the player up until they aren't inside a block (e.g. spawning in a tree).
    fn place_safely(&mut self) {
        let mut boxes = Vec::new();
        for _ in 0..400 {
            boxes.clear();
            let a = self.player.aabb();
            let (min, max) =
                (a.min.floor().as_ivec3(), (a.max - glam::DVec3::splat(1e-7)).floor().as_ivec3());
            for x in min.x..=max.x {
                for y in min.y..=max.y {
                    for z in min.z..=max.z {
                        ld_physics::VoxelCollider::collision_boxes(
                            &self.world,
                            ld_core::coords::BlockPos::new(x, y, z),
                            &mut boxes,
                        );
                    }
                }
            }
            if !boxes.iter().any(|b| b.intersects(&a)) {
                break;
            }
            self.player.pos.y += 1.0;
        }
        self.prev_pos = self.player.pos;
        self.placed = true;
    }

    /// Applies mouse movement to the view. Called every *frame* (not tick) so
    /// looking around is as smooth as the framerate allows.
    pub fn look(&mut self, dx: f64, dy: f64, settings: &Settings) {
        // 0.15° per mouse count at 100 % sensitivity, as in Minecraft's default.
        let k = 0.15 * settings.controls.mouse_sensitivity as f64 / 100.0;
        let dy = if settings.controls.invert_mouse { -dy } else { dy };
        self.yaw = (self.yaw + (dx * k) as f32).rem_euclid(360.0);
        self.pitch = (self.pitch + (dy * k) as f32).clamp(-90.0, 90.0);
    }

    /// Current attack strength (0..1) with the held weapon.
    pub fn attack_strength(&self) -> f32 {
        let (_, speed) = ld_game::combat::weapon_stats(self.inventory.held(), &self.items);
        ld_game::combat::attack_strength(self.ticks_since_swing, speed)
    }

    /// Called when the player dies: everything carried spills on the ground
    /// (as in Minecraft) and the inventory empties.
    pub fn on_death(&mut self) {
        let p = self.player.pos;
        let (x, y, z) = (p.x.floor() as i32, (p.y + 0.5).floor() as i32, p.z.floor() as i32);
        let inv = std::mem::take(&mut self.inventory);
        for s in inv.slots.into_iter().chain(inv.armor).chain(std::iter::once(inv.offhand)).flatten() {
            self.entities.drop_from_block(x, y, z, s);
        }
        self.breaking = None;
        self.eating = 0;
    }

    /// Brings the player back at the world spawn with full health and hunger.
    pub fn respawn(&mut self) {
        self.stats = Default::default();
        self.player = PlayerBody::new(self.spawn);
        self.prev_pos = self.spawn;
        self.placed = false;
    }

    /// Sets the starting game mode. Survival starts with an empty inventory,
    /// like a fresh Minecraft world; Creative keeps the starter hotbar.
    pub fn set_start_mode(&mut self, mode: GameMode) {
        self.mode = mode;
        if mode == GameMode::Survival {
            self.inventory = ld_game::Inventory::default();
            self.player.flying = false;
        }
    }

    /// Developer start options (`--pos`, `--look`, `--fly`).
    pub fn apply_dev_start(&mut self, pos: Option<[f64; 3]>, look: Option<[f32; 2]>, fly: bool) {
        if let Some([x, y, z]) = pos {
            // Only the starting position: respawning still uses the world spawn.
            self.player.pos = DVec3::new(x, y, z);
            self.prev_pos = self.player.pos;
            self.placed = true; // trust the given position
        }
        if let Some([yaw, pitch]) = look {
            self.yaw = yaw;
            self.pitch = pitch.clamp(-90.0, 90.0);
        }
        self.player.flying = fly;
    }

    /// The chunk column the player is in.
    pub fn player_chunk(&self) -> ld_core::coords::ChunkPos {
        ld_core::coords::BlockPos::new(self.player.pos.x.floor() as i32, 0, self.player.pos.z.floor() as i32)
            .chunk()
    }

    /// Eye position interpolated between the last two ticks.
    /// `alpha` is how far (0..1) we are into the current tick.
    pub fn eye_position(&self, alpha: f64) -> DVec3 {
        let feet = self.prev_pos.lerp(self.player.pos, alpha);
        feet + DVec3::new(0.0, self.prev_eye + (self.eye - self.prev_eye) * alpha, 0.0)
    }
}

#[cfg(test)]
mod tests {
    //! Headless tests of the real game-loop logic against a real `World`,
    //! using a hand-built test generator (floor, wall, staircase, tunnel).
    use super::*;
    use ld_core::coords::{BlockPos, ChunkPos};
    use ld_input::Bindings;
    use ld_world::{BlockId, BlockRegistry, ChunkColumn};
    use ld_worldgen::TerrainGenerator;
    use std::sync::Arc;

    /// Floor top at y=0 (blocks at y<0), plus test structures near the origin.
    struct Course {
        stone: BlockId,
    }

    impl Course {
        fn solid(x: i32, y: i32, z: i32) -> bool {
            y < 0
                || ((-6..6).contains(&x) && z == 12 && (0..2).contains(&y)) // 2-high wall
                || ((4..10).contains(&x) && (6..9).contains(&z) && y <= x - 4 && y >= 0) // stairs
                || ((-15..-5).contains(&z) && ((x == 10 || x == 13) && (0..2).contains(&y) || (10..14).contains(&x) && y == 2)) // tunnel
        }
    }

    impl TerrainGenerator for Course {
        fn generate(&self, pos: ChunkPos) -> ChunkColumn {
            let mut c = ChunkColumn::new(pos);
            for lz in 0..16 {
                for lx in 0..16 {
                    for y in -8..8 {
                        if Self::solid(pos.x * 16 + lx as i32, y, pos.z * 16 + lz as i32) {
                            c.set(lx, y, lz, self.stone);
                        }
                    }
                }
            }
            c
        }
        fn surface_height(&self, _: i32, _: i32) -> i32 {
            -1
        }
        fn find_spawn(&self) -> (i32, i32, i32) {
            (0, 0, 0)
        }
    }

    fn game() -> Game {
        let text =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/blocks.toml"))
                .unwrap();
        let reg = Arc::new(BlockRegistry::from_toml(&text).unwrap());
        let course = Arc::new(Course { stone: reg.id("stone").unwrap() });
        let table = Arc::new(ld_mesh::MeshTable::new(&reg, None, |_| 0));
        let mut world = World::new(reg, crate::world::tests::test_biomes(), 1, course, table, 1);
        world.load_now(ChunkPos::new(0, 0), 2);
        let items_toml =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/items.toml"))
                .unwrap();
        let blocks = BlockRegistry::from_toml(&text).unwrap();
        let items = Arc::new(ld_game::ItemRegistry::new(&blocks, &items_toml).unwrap());
        let drops = Arc::new(ld_game::mining::DropTable::new(&blocks, &items).unwrap());
        Game::new(world, items, Arc::new(ld_game::RecipeBook::default()), drops, false)
    }

    fn run(game: &mut Game, input: &mut InputState, ticks: u32) {
        let settings = Settings::default();
        for _ in 0..ticks {
            game.tick(input, &settings);
        }
    }

    fn press(input: &mut InputState, key: &str, down: bool) {
        input.handle_input(&Bindings::defaults(), key, down);
    }

    #[test]
    fn spawns_on_the_ground() {
        let mut g = game();
        let mut input = InputState::new();
        run(&mut g, &mut input, 20);
        assert!(g.player.on_ground);
        assert_eq!(g.player.pos.y, 0.0);
    }

    #[test]
    fn walking_into_the_wall_stops_at_its_surface() {
        let mut g = game();
        g.yaw = 0.0; // face south (+Z), toward the wall at z = 12
        let mut input = InputState::new();
        press(&mut input, "KeyW", true);
        run(&mut g, &mut input, 100);
        let expected = 12.0 - ld_physics::player::WIDTH / 2.0;
        assert!((g.player.pos.z - expected).abs() < 1e-6, "z = {}", g.player.pos.z);
        assert_eq!(g.player.pos.y, 0.0, "a 2-high wall can't be climbed");
    }

    #[test]
    fn can_climb_the_staircase_by_jumping() {
        let mut g = game();
        run(&mut g, &mut InputState::new(), 1); // place the player
        g.player.pos = glam::DVec3::new(2.5, 0.0, 7.5);
        g.yaw = 270.0; // face +X
        let mut input = InputState::new();
        press(&mut input, "KeyW", true);
        press(&mut input, "Space", true); // holding jump auto-jumps on landing
        let mut highest_ground: f64 = 0.0;
        for _ in 0..120 {
            run(&mut g, &mut input, 1);
            if g.player.on_ground {
                highest_ground = highest_ground.max(g.player.pos.y);
            }
        }
        assert_eq!(highest_ground, 6.0, "stood on the top step");
    }

    #[test]
    fn double_tap_jump_toggles_flight_and_sneak_descends() {
        let mut g = game();
        let mut input = InputState::new();
        run(&mut g, &mut input, 5);
        for _ in 0..2 {
            press(&mut input, "Space", true);
            run(&mut g, &mut input, 1);
            press(&mut input, "Space", false);
            run(&mut g, &mut input, 1);
        }
        assert!(g.player.flying);
        press(&mut input, "Space", true);
        run(&mut g, &mut input, 20);
        press(&mut input, "Space", false);
        assert!(g.player.pos.y > 5.0, "rose to {}", g.player.pos.y);
        press(&mut input, "ShiftLeft", true);
        run(&mut g, &mut input, 80);
        assert!(!g.player.flying && g.player.on_ground, "landing ends flight");
    }

    #[test]
    fn tunnel_ceiling_stops_jumps() {
        let mut g = game();
        run(&mut g, &mut InputState::new(), 1);
        g.player.pos = glam::DVec3::new(11.5, 0.0, -10.0);
        let mut input = InputState::new();
        press(&mut input, "Space", true);
        let mut peak: f64 = 0.0;
        for _ in 0..30 {
            run(&mut g, &mut input, 1);
            peak = peak.max(g.player.pos.y);
        }
        // Ceiling at y = 2, player is 1.8 tall → head stops at 2.0, feet at 0.2.
        assert!((peak - 0.2).abs() < 1e-6, "peak {peak}");
    }

    #[test]
    fn unloaded_terrain_acts_as_a_wall() {
        let mut g = game();
        g.yaw = 180.0; // north, toward z < -40 where nothing is loaded (radius 2 = z ≥ -32)
        let mut input = InputState::new();
        press(&mut input, "KeyW", true);
        press(&mut input, "ControlLeft", true);
        run(&mut g, &mut input, 400);
        assert!(g.player.pos.z >= -32.0, "stopped at the loaded edge, z = {}", g.player.pos.z);
        assert_eq!(g.player.pos.y, 0.0);
    }

    #[test]
    fn survival_fall_damage_and_creative_immunity() {
        let mut g = game();
        g.set_start_mode(GameMode::Survival);
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        g.player.pos = glam::DVec3::new(0.5, 20.0, 0.5);
        for _ in 0..80 {
            run(&mut g, &mut input, 1);
            if g.player.on_ground {
                break;
            }
        }
        assert_eq!(g.stats.health, 3.0, "a 20-block fall deals 17 damage");
        let mut c = game();
        run(&mut c, &mut input, 1);
        c.player.pos = glam::DVec3::new(0.5, 40.0, 0.5);
        run(&mut c, &mut input, 120);
        assert_eq!(c.stats.health, 20.0, "Creative takes no damage");
    }

    #[test]
    fn armor_reduces_attack_damage_and_wears_down() {
        let mut g = game();
        g.set_start_mode(GameMode::Survival);
        for (i, piece) in ["iron_helmet", "iron_chestplate", "iron_leggings", "iron_boots"].iter().enumerate()
        {
            g.inventory.armor[i] = Some(ld_game::ItemStack::new(g.items.id(piece).unwrap(), 1));
        }
        assert_eq!(g.armor_points(), 15);
        g.hurt(6.0, ld_game::stats::DamageSource::Attack);
        assert!((g.stats.health - (20.0 - 3.12)).abs() < 1e-4);
        assert!(g.inventory.armor.iter().all(|a| a.unwrap().damage == 1));
    }

    #[test]
    fn eating_an_apple_takes_32_ticks() {
        let mut g = game();
        g.set_start_mode(GameMode::Survival);
        g.stats.food = 10;
        g.inventory.slots[0] = Some(ld_game::ItemStack::new(g.items.id("apple").unwrap(), 2));
        g.pitch = -90.0; // look at the sky so right-click doesn't hit a block
        let mut input = InputState::new();
        press(&mut input, "MouseRight", true);
        run(&mut g, &mut input, 31);
        assert_eq!(g.stats.food, 10, "not yet");
        run(&mut g, &mut input, 1);
        assert_eq!(g.stats.food, 14);
        assert_eq!(g.inventory.slots[0].unwrap().count, 1);
    }

    #[test]
    fn dying_drops_everything_and_respawning_restores_the_player() {
        let mut g = game();
        g.set_start_mode(GameMode::Survival);
        let dirt = g.items.id("dirt").unwrap();
        g.inventory.slots[3] = Some(ld_game::ItemStack::new(dirt, 20));
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        g.player.pos = glam::DVec3::new(0.5, 40.0, 0.5);
        for _ in 0..120 {
            run(&mut g, &mut input, 1);
            if g.stats.is_dead() {
                break;
            }
        }
        assert_eq!(g.stats.death, Some(ld_game::stats::DamageSource::Fall));
        g.on_death();
        assert_eq!(g.inventory.count_of(dirt), 0);
        assert_eq!(
            g.entities.list.iter().map(|e| e.stack.count as u32).sum::<u32>(),
            20,
            "items spilled on the ground"
        );
        g.respawn();
        run(&mut g, &mut input, 5);
        assert!(!g.stats.is_dead() && g.stats.health == 20.0 && g.stats.food == 20);
        assert!(g.player.pos.y < 2.0, "back at spawn");
    }

    #[test]
    fn attack_cooldown_resets_on_swing() {
        let mut g = game();
        let mut input = InputState::new();
        run(&mut g, &mut input, 30);
        assert_eq!(g.attack_strength(), 1.0);
        g.pitch = -90.0;
        press(&mut input, "MouseLeft", true);
        run(&mut g, &mut input, 1);
        press(&mut input, "MouseLeft", false);
        assert!(g.attack_strength() < 0.5, "a swing at the air resets the cooldown");
        run(&mut g, &mut input, 6);
        assert_eq!(g.attack_strength(), 1.0, "bare hand recharges in 5 ticks");
    }

    /// The test game with the real creature definitions loaded.
    fn game_with_mobs() -> Game {
        let mut g = game();
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/");
        let mobs = ld_game::mobs::MobRegistry::from_toml(
            &std::fs::read_to_string(format!("{dir}mobs.toml")).unwrap(),
            &g.items,
            &g.world.biomes,
        )
        .unwrap();
        g.mobs = crate::mobs::Mobs::new(Arc::new(mobs));
        g
    }

    #[test]
    fn zombie_chases_and_hurts_a_survival_player() {
        let mut g = game_with_mobs();
        g.set_start_mode(GameMode::Survival);
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        let zombie = g.mobs.defs.id("zombie").unwrap();
        g.mobs.spawn(zombie, glam::DVec3::new(0.5, 0.0, -6.5));
        run(&mut g, &mut input, 100);
        assert!(g.stats.health < 20.0, "the zombie reached and hit the player (health {})", g.stats.health);
        // Creative players are ignored.
        let mut c = game_with_mobs();
        run(&mut c, &mut input, 1);
        c.mobs.spawn(zombie, glam::DVec3::new(0.5, 0.0, -2.5));
        run(&mut c, &mut input, 100);
        assert_eq!(c.stats.health, 20.0);
    }

    #[test]
    fn killing_a_cow_drops_its_loot() {
        let mut g = game_with_mobs();
        g.set_start_mode(GameMode::Survival);
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        g.yaw = 180.0; // facing −Z
        g.pitch = 25.0;
        let cow = g.mobs.defs.id("cow").unwrap();
        g.mobs.spawn(cow, glam::DVec3::new(0.5, 0.0, -2.0));
        g.mobs.list[0].brain = crate::mobs::Brain::Idle(10_000); // stand still for the test
        // Fully charged punches (1 damage each): 10 hits for 10 health.
        for _ in 0..40 {
            if g.mobs.list.first().is_none_or(|m| m.death_time > 0) {
                break;
            }
            // Keep the cow in front of the player for the test.
            if let Some(m) = g.mobs.list.first_mut() {
                m.pos = glam::DVec3::new(0.5, 0.0, -2.0);
                m.vel = glam::DVec3::ZERO;
            }
            press(&mut input, "MouseLeft", true);
            run(&mut g, &mut input, 1);
            press(&mut input, "MouseLeft", false);
            run(&mut g, &mut input, 11); // wait out the invulnerability + cooldown
        }
        run(&mut g, &mut input, 30); // death animation, then loot
        assert!(g.mobs.list.is_empty(), "the cow died");
        let loot: Vec<_> = g.entities.list.iter().map(|e| g.items.get(e.stack.item).name.clone()).collect();
        assert!(loot.iter().any(|n| n == "beef"), "dropped beef: {loot:?}");
    }

    #[test]
    fn peaceful_removes_hostiles() {
        let mut g = game_with_mobs();
        g.difficulty = ld_game::stats::Difficulty::Peaceful;
        let zombie = g.mobs.defs.id("zombie").unwrap();
        g.mobs.spawn(zombie, glam::DVec3::new(0.5, 0.0, -6.5));
        run(&mut g, &mut InputState::new(), 2);
        assert!(g.mobs.list.is_empty());
    }

    /// A Survival test game with one Hollow `dz` blocks in front (−Z) of the player.
    fn game_with_hollow(dz: f64) -> (Game, InputState) {
        let mut g = game_with_mobs();
        g.set_start_mode(GameMode::Survival);
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        let hollow = g.mobs.defs.id("hollow").unwrap();
        g.mobs.spawn(hollow, glam::DVec3::new(0.5, 0.0, -dz));
        (g, input)
    }

    #[test]
    fn hollow_ignores_the_player_until_attacked() {
        let (mut g, mut input) = game_with_hollow(2.5);
        run(&mut g, &mut input, 200);
        assert_eq!(g.stats.health, 20.0, "a calm Hollow never attacks");
        assert_eq!(g.mobs.list[0].anger, 0);
        let from = g.player.pos;
        assert!(g.mobs.hurt(0, 1.0, from, 0.0));
        assert_eq!(g.mobs.list[0].anger, crate::mobs::ANGER_TICKS);
        assert_eq!(g.mobs.list[0].brain, crate::mobs::Brain::Chase);
        run(&mut g, &mut input, 60);
        assert!(g.stats.health < 20.0, "the angry Hollow hit back (health {})", g.stats.health);
        // 7 damage on Normal (no armour): one hit takes the player to 13 or below.
        assert!(g.stats.health <= 13.0);
    }

    #[test]
    fn hollow_calms_down_after_its_anger_runs_out() {
        let (mut g, mut input) = game_with_hollow(20.0);
        let from = g.player.pos;
        g.mobs.hurt(0, 1.0, from, 0.0);
        g.player.pos = glam::DVec3::new(0.5, 0.0, 30.0); // out of reach behind the wall
        g.mobs.list[0].anger = 5;
        run(&mut g, &mut input, 10);
        assert_eq!(g.mobs.list[0].anger, 0);
        assert_ne!(g.mobs.list[0].brain, crate::mobs::Brain::Chase);
    }

    #[test]
    fn hollow_picks_up_and_places_natural_blocks() {
        let (mut g, mut input) = game_with_hollow(6.5);
        g.set_start_mode(GameMode::Creative); // keep the test about blocks, not combat
        let stone = g.world.registry.id("stone").unwrap();
        let mut picked_up = false;
        for _ in 0..4000 {
            run(&mut g, &mut input, 1);
            picked_up |= g.mobs.list[0].carrying == Some(stone);
            if !g.mobs.placed.is_empty() {
                break;
            }
        }
        assert!(picked_up, "the Hollow picked up a stone block");
        let &pos = g.mobs.placed.iter().next().expect("the Hollow placed a block");
        assert_eq!(g.world.map.block(pos), Some(stone), "placed block is in the world");
        assert!(g.world.map.block(BlockPos::new(pos.x, pos.y - 1, pos.z)).is_some_and(|b| b != BlockId::AIR));
    }

    #[test]
    fn hollow_never_takes_the_block_under_the_player() {
        let (mut g, mut input) = game_with_hollow(1.5);
        g.set_start_mode(GameMode::Creative);
        let under = BlockPos::new(0, -1, 0);
        for _ in 0..3000 {
            run(&mut g, &mut input, 1);
            g.player.pos = glam::DVec3::new(0.5, 0.0, 0.5);
            g.player.vel = glam::DVec3::ZERO;
            assert_ne!(g.world.map.block(under), Some(BlockId::AIR), "the floor under the player was taken");
        }
    }

    #[test]
    fn hollow_carries_only_real_blocks() {
        let g = game_with_mobs();
        let hollow = g.mobs.defs.id("hollow").unwrap();
        for name in &g.mobs.defs.get(hollow).carries {
            assert!(g.world.registry.id(name).is_some(), "unknown block '{name}' in carries");
        }
    }

    #[test]
    fn breaking_a_hollow_block_angers_nearby_hollows_only() {
        let (mut g, _) = game_with_hollow(6.5);
        let hollow = g.mobs.defs.id("hollow").unwrap();
        g.mobs.spawn(hollow, glam::DVec3::new(3.5, 0.0, -5.5)); // near
        g.mobs.spawn(hollow, glam::DVec3::new(0.5, 0.0, -30.5)); // too far (beyond 16)
        let stone = g.world.registry.id("stone").unwrap();
        let pos = BlockPos::new(2, 0, -3);
        g.world.set_block(pos, stone);
        g.mobs.placed.insert(pos);
        // Breaking an ordinary block does nothing.
        g.remove_block(BlockPos::new(5, -1, 5), false);
        assert!(g.mobs.list.iter().all(|m| m.anger == 0));
        g.remove_block(pos, false);
        assert!(g.mobs.list[0].anger > 0 && g.mobs.list[1].anger > 0);
        assert_eq!(g.mobs.list[2].anger, 0, "the distant Hollow stays calm");
        assert!(!g.mobs.placed.contains(&pos));
    }

    #[test]
    fn dying_hollow_drops_its_carried_block() {
        let (mut g, mut input) = game_with_hollow(3.5);
        let stone = g.world.registry.id("stone").unwrap();
        g.mobs.list[0].carrying = Some(stone);
        let from = g.player.pos;
        g.mobs.hurt(0, 100.0, from, 0.0);
        run(&mut g, &mut input, 25);
        assert!(g.mobs.list.is_empty());
        assert!(
            g.entities.list.iter().any(|e| g.items.get(e.stack.item).name == "stone"),
            "the carried stone dropped"
        );
    }

    #[test]
    fn reading_a_lore_fragment_adds_an_unread_entry() {
        let mut g = game();
        g.set_start_mode(GameMode::Survival);
        g.lore = Arc::new(ld_assets::Lore {
            fragments: vec![("golden".into(), "a".into()), ("deep".into(), "b".into())],
        });
        g.journal.push(("golden".into(), 0));
        g.inventory.slots[0] = Some(ld_game::ItemStack::new(g.items.id("lore_fragment").unwrap(), 2));
        g.pitch = -90.0; // look at the sky
        let mut input = InputState::new();
        press(&mut input, "MouseRight", true);
        run(&mut g, &mut input, 1);
        press(&mut input, "MouseRight", false);
        assert_eq!(g.journal, vec![("golden".into(), 0), ("deep".into(), 0)], "the unread fragment");
        assert_eq!(g.inventory.slots[0].unwrap().count, 1, "one fragment used up");
        // Everything known now: the item shows an old fragment and is kept.
        run(&mut g, &mut input, 5);
        press(&mut input, "MouseRight", true);
        run(&mut g, &mut input, 1);
        assert_eq!(g.journal.len(), 2);
        assert_eq!(g.inventory.slots[0].unwrap().count, 1);
    }

    /// Rough cost of creature AI per tick (run with `--ignored --nocapture`):
    /// 50 zombies chasing a Survival player plus 20 calm Hollows moving blocks.
    #[test]
    #[ignore]
    fn creature_tick_cost() {
        let mut g = game_with_mobs();
        g.set_start_mode(GameMode::Survival);
        g.stats.health = 1.0e9; // keep the player alive
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        let (zombie, hollow) = (g.mobs.defs.id("zombie").unwrap(), g.mobs.defs.id("hollow").unwrap());
        for i in 0..50 {
            g.mobs.spawn(
                zombie,
                glam::DVec3::new(-12.5 + (i % 10) as f64 * 2.5, 0.0, -14.5 - (i / 10) as f64 * 2.0),
            );
        }
        for i in 0..20 {
            g.mobs.spawn(
                hollow,
                glam::DVec3::new(-20.5 + (i % 10) as f64 * 4.0, 0.0, 20.5 + (i / 10) as f64 * 4.0),
            );
        }
        let start = std::time::Instant::now();
        let ticks = 400;
        for _ in 0..ticks {
            g.tick_mobs();
            g.stats.health = 1.0e9;
        }
        let per_tick = start.elapsed().as_secs_f64() * 1000.0 / ticks as f64;
        println!("{} creatures: {per_tick:.3} ms per tick (budget 50 ms)", g.mobs.list.len());
    }

    #[test]
    fn time_follows_the_day_length_setting() {
        let mut g = game();
        let mut input = InputState::new();
        let mut s = Settings::default();
        for _ in 0..100 {
            g.tick(&mut input, &s);
        }
        assert_eq!(g.time.ticks, 100, "20-minute day: one day tick per game tick");
        s.gameplay.day_length_minutes = 40; // twice as long: half speed
        for _ in 0..100 {
            g.tick(&mut input, &s);
        }
        assert_eq!(g.time.ticks, 150);
        s.gameplay.daylight_cycle = false;
        for _ in 0..100 {
            g.tick(&mut input, &s);
        }
        assert_eq!(g.time.ticks, 150, "frozen");
    }

    #[test]
    fn zombies_burn_in_daylight_but_not_at_night() {
        for (time, burns) in [(6_000, true), (18_000, false)] {
            let mut g = game_with_mobs();
            g.set_start_mode(GameMode::Creative);
            g.time = ld_game::time::WorldTime::at(time);
            let mut input = InputState::new();
            run(&mut g, &mut input, 1);
            let zombie = g.mobs.defs.id("zombie").unwrap();
            g.mobs.spawn(zombie, glam::DVec3::new(10.5, 0.0, 10.5));
            g.mobs.list[0].brain = crate::mobs::Brain::Idle(10_000);
            run(&mut g, &mut input, 100);
            let z = &g.mobs.list[0];
            assert_eq!(z.burning > 0, burns, "time {time}");
            assert_eq!(z.health < 20.0, burns, "time {time}: health {}", z.health);
        }
    }

    #[test]
    fn spiders_leave_you_alone_in_daylight_unless_hit() {
        let mut g = game_with_mobs();
        g.set_start_mode(GameMode::Survival);
        g.time = ld_game::time::WorldTime::at(6_000);
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        let spider = g.mobs.defs.id("spider").unwrap();
        g.mobs.spawn(spider, glam::DVec3::new(0.5, 0.0, -3.5));
        run(&mut g, &mut input, 100);
        assert_eq!(g.stats.health, 20.0, "calm in bright light");
        let from = g.player.pos;
        g.mobs.hurt(0, 1.0, from, 0.0);
        run(&mut g, &mut input, 100);
        assert!(g.stats.health < 20.0, "fights back once hit");
    }

    #[test]
    fn hostiles_spawn_on_the_surface_at_night_only() {
        let count = |time: u64| {
            let mut g = game_with_mobs();
            g.set_start_mode(GameMode::Creative);
            g.time = ld_game::time::WorldTime::at(time);
            run(&mut g, &mut InputState::new(), 1);
            let mut spawned = 0;
            for _ in 0..3000 {
                let before = g.mobs.list.len();
                g.tick_mobs();
                spawned += g.mobs.list.len().saturating_sub(before);
            }
            spawned
        };
        assert!(count(18_000) > 0, "monsters appear at midnight on open ground");
        assert_eq!(count(6_000), 0, "none at noon");
    }

    #[test]
    fn mouse_look_uses_minecraft_sensitivity_and_clamps_pitch() {
        let mut g = game();
        let s = Settings::default();
        let yaw0 = g.yaw;
        g.look(600.0, 0.0, &s); // 600 counts × 0.15° = 90°
        assert!(((g.yaw - yaw0).rem_euclid(360.0) - 90.0).abs() < 1e-3);
        g.look(0.0, 100_000.0, &s);
        assert_eq!(g.pitch, 90.0);
    }

    #[test]
    fn rain_prevents_daylight_burning_and_extinguishes_player_fire() {
        let mut g = game_with_mobs();
        g.set_start_mode(GameMode::Survival);
        g.time = ld_game::time::WorldTime::at(6_000);
        g.weather.set(ld_game::weather::WeatherKind::Rain);
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        g.stats.fire_ticks = 100;
        let zombie = g.mobs.defs.id("zombie").unwrap();
        g.mobs.spawn(zombie, glam::DVec3::new(10.5, 0.0, 10.5));
        g.mobs.list[0].brain = crate::mobs::Brain::Idle(10_000);
        run(&mut g, &mut input, 40);
        assert_eq!(g.stats.fire_ticks, 0, "rain puts out player fire");
        assert_eq!(g.mobs.list[0].burning, 0, "zombies don't burn in the rain");
        assert_eq!(g.mobs.list[0].health, 20.0);
    }

    #[test]
    fn sand_and_gravel_fall_and_break_on_torches() {
        let mut g = game();
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        let sand = g.world.registry.id("sand").unwrap();
        let gravel = g.world.registry.id("gravel").unwrap();
        let torch = g.world.registry.id("torch").unwrap();
        // Stack sand + gravel in the air above flat ground at y = -1 (surface air at y = 0).
        g.set_world_block(BlockPos::new(5, 4, 5), sand);
        g.set_world_block(BlockPos::new(5, 5, 5), gravel);
        run(&mut g, &mut input, 60);
        assert_eq!(g.world.map.block(BlockPos::new(5, 0, 5)), Some(sand), "sand landed on floor");
        assert_eq!(g.world.map.block(BlockPos::new(5, 1, 5)), Some(gravel), "gravel stacked on sand");
        assert_eq!(g.world.map.block(BlockPos::new(5, 4, 5)), Some(BlockId::AIR));

        // Dropping sand onto a torch breaks it into a dropped sand item.
        g.set_world_block(BlockPos::new(-5, 0, -5), torch);
        g.set_world_block(BlockPos::new(-5, 4, -5), sand);
        let before = g.entities.list.len();
        run(&mut g, &mut input, 60);
        assert_eq!(g.world.map.block(BlockPos::new(-5, 0, -5)), Some(torch), "torch stays intact");
        assert!(g.entities.list.len() > before, "sand broke into a dropped item on the torch");
    }

    #[test]
    fn water_flows_seven_blocks_forms_infinite_source_and_dries_up() {
        let mut g = game();
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        let water = g.world.registry.id("water").unwrap();
        let stone = g.world.registry.id("stone").unwrap();

        // Build a 1-wide trench along +X (y = 0, walls at z = -1 and z = 1, floor at y = -1).
        for x in 10..=20 {
            g.set_world_block(BlockPos::new(x, 0, 9), stone);
            g.set_world_block(BlockPos::new(x, 0, 11), stone);
        }
        g.set_world_block(BlockPos::new(10, 0, 10), stone);
        g.set_world_block(BlockPos::new(11, 0, 10), water);
        run(&mut g, &mut input, 80);
        assert_eq!(g.world.map.block(BlockPos::new(18, 0, 10)), g.world.registry.id("water_flow_7"));
        assert_eq!(g.world.map.block(BlockPos::new(19, 0, 10)), Some(BlockId::AIR), "stops after 7 blocks");

        // Remove the source: flowing water dries up cleanly.
        g.set_world_block(BlockPos::new(11, 0, 10), BlockId::AIR);
        run(&mut g, &mut input, 100);
        for x in 11..=18 {
            assert_eq!(g.world.map.block(BlockPos::new(x, 0, 10)), Some(BlockId::AIR), "dried at x={x}");
        }

        // Infinite water source: two sources with 1-block gap form a source in the middle.
        g.set_world_block(BlockPos::new(12, 0, 10), water);
        g.set_world_block(BlockPos::new(14, 0, 10), water);
        run(&mut g, &mut input, 30);
        assert_eq!(g.world.map.block(BlockPos::new(13, 0, 10)), Some(water), "infinite water formed");
    }

    #[test]
    fn water_and_lava_make_obsidian_and_cobblestone() {
        let mut g = game();
        let mut input = InputState::new();
        run(&mut g, &mut input, 1);
        let water = g.world.registry.id("water").unwrap();
        let lava = g.world.registry.id("lava").unwrap();
        let obsidian = g.world.registry.id("obsidian").unwrap();
        let cobble = g.world.registry.id("cobblestone").unwrap();
        let lava1 = g.world.registry.id("lava_flow_1").unwrap();

        // Water next to lava source -> obsidian.
        g.set_world_block(BlockPos::new(-10, 0, -10), lava);
        g.set_world_block(BlockPos::new(-9, 0, -10), water);
        run(&mut g, &mut input, 40);
        assert_eq!(g.world.map.block(BlockPos::new(-10, 0, -10)), Some(obsidian));

        // Water next to flowing lava -> cobblestone.
        g.set_world_block(BlockPos::new(-14, 0, -10), lava1);
        g.set_world_block(BlockPos::new(-13, 0, -10), water);
        run(&mut g, &mut input, 40);
        assert_eq!(g.world.map.block(BlockPos::new(-14, 0, -10)), Some(cobble));
    }
}
