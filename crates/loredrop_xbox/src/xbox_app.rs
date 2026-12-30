//! Loredrop Xbox Series S game loop, DX12 `Renderer` orchestration, and TV-scaled `egui` UI.

use crate::console_ui::{self, PauseTab, PerfMode};
use crate::gamepad::{GamepadDriver, poll_primary_gamepad};
use ld_config::{Backend, Settings};
use ld_input::{Action, InputState};
use ld_render::{Camera, FrameParams, Renderer, UiFrame};
use loredrop::bootstrap::{Loaded, UNDERWATER, load_game};
use loredrop::frame_stats::FrameStats;
use loredrop::game::{Game, GameMode, TICKS_PER_SECOND};
use loredrop::hud_mods::{self, HudMods};
use loredrop::overlay::{self, OverlayData};
use loredrop::{hud, icons, mobs, screens, settings_file, weather};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const TICK: f64 = 1.0 / TICKS_PER_SECOND;
const MAX_TICKS_PER_FRAME: u32 = 10;

/// Computes an appropriate TV 10-foot UI scale factor for the given physical
/// viewport height (e.g. 1.5 at 1080p, 3.0 at 4K).
pub fn tv_pixels_per_point(height_px: u32, user_scale: f32) -> f32 {
    let base = (height_px as f32 / 720.0).clamp(1.0, 4.0);
    (base * user_scale.clamp(0.75, 2.0)).clamp(1.0, 4.0)
}

/// Self-contained Xbox Series S Loredrop runtime driven by the UWP `CoreWindow` loop.
pub struct XboxApp {
    settings: Settings,
    settings_path: PathBuf,
    save_dir: PathBuf,
    pack_count: usize,
    input: InputState,
    gamepad: GamepadDriver,
    game: Game,
    stats: FrameStats,
    renderer: Renderer,
    egui_ctx: egui::Context,
    icon_textures: Vec<egui::TextureHandle>,
    stat_icons: hud::StatIcons,
    looks: Vec<loredrop::entities::ItemLook>,
    crack_layers: [u32; 10],
    layers: std::collections::HashMap<String, u32>,
    entity_vertices: Vec<ld_render::EntityVertex>,
    particle_vertices: Vec<ld_render::ParticleVertex>,
    size: (u32, u32),
    last_frame: Instant,
    started: Instant,
    last_perf_log: Instant,
    accumulator: f64,
    show_debug: bool,
    world_ready_logged: bool,
    fog_sky: f32,
    audio: ld_audio::AudioEngine,
    screen: screens::Screen,
    menu: screens::MenuState,
    pending_close: bool,
    pause_open: bool,
    pause_tab: PauseTab,
    hud_mods: HudMods,
    perf_mode: PerfMode,
    safe_area_pct: f32,
    show_prompts: bool,
}

impl XboxApp {
    /// Initializes Loredrop on an Xbox UWP `CoreWindow` handle using DirectX 12.
    pub fn new<W>(
        window: W,
        size: (u32, u32),
        local_folder: PathBuf,
    ) -> Result<Self, Box<dyn std::error::Error>>
    where
        W: ld_render::wgpu::WindowHandle
            + ld_render::wgpu::rwh::HasDisplayHandle
            + std::fmt::Debug
            + Clone
            + 'static,
    {
        let settings_path = local_folder.join("settings.toml");
        let save_dir = local_folder.join("saves").join("default");
        let packs_dir = local_folder.join("resourcepacks");
        let _ = std::fs::create_dir_all(&packs_dir);
        let pack_count = ld_assets::discover_resource_packs(&packs_dir).len();

        let mut settings = settings_file::load_or_create(&settings_path);
        // Xbox Series S only supports DirectX 12; default to 120 FPS (AutoNoVsync + 120 Hz pacer)
        // when the user hasn't explicitly configured another limit.
        settings.graphics.backend = Backend::Dx12;
        if settings.graphics.fps_limit == 0 && settings.graphics.vsync {
            settings.graphics.vsync = false;
            settings.graphics.fps_limit = 120;
        }
        let perf_mode = PerfMode::from_settings(settings.graphics.vsync, settings.graphics.fps_limit);

        // Phase 9: Check if a saved world exists in LocalFolder\saves\default\ and reuse its seed.
        let existing_save = match ld_save::load_world(&save_dir) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("Could not load saved world from {}: {e}", save_dir.display());
                None
            }
        };
        let saved_seed = existing_save.as_ref().map(|s| s.meta.seed);

        let Loaded {
            world,
            textures,
            items,
            recipes,
            drops,
            lore,
            mobs: mob_reg,
            icons: raw_icons,
            looks,
            crack_layers,
            layers,
        } = load_game(&settings, saved_seed)?;

        let mut renderer = Renderer::new(window, size, Backend::Dx12, settings.graphics.vsync)?;
        renderer.set_block_textures(textures.size, &textures.layers, settings.graphics.mipmap_levels);

        let egui_ctx = egui::Context::default();
        let icon_textures = raw_icons
            .iter()
            .enumerate()
            .map(|(i, px)| {
                let img = egui::ColorImage::from_rgba_unmultiplied([icons::SIZE, icons::SIZE], px);
                egui_ctx.load_texture(format!("icon{i}"), img, egui::TextureOptions::NEAREST)
            })
            .collect();
        let assets = ld_assets::find_assets_dir().unwrap_or_else(|| PathBuf::from("assets"));
        let stat_icons = hud::StatIcons::load(&egui_ctx, &assets);

        let mut game = Game::new(world, items, recipes, drops, false);
        game.lore = lore;
        game.mobs = mobs::Mobs::new(mob_reg);
        game.set_start_mode(match settings.gameplay.game_mode {
            ld_config::GameModeSetting::Survival => GameMode::Survival,
            ld_config::GameModeSetting::Creative => GameMode::Creative,
        });
        if let Some(save) = &existing_save {
            game.apply_save(save);
            log::info!("Restored saved Xbox world from {}", save_dir.display());
        }

        let now = Instant::now();
        log::info!(
            "XboxApp initialized: {}x{}, backend={}, adapter={}",
            size.0,
            size.1,
            renderer.info().backend,
            renderer.info().adapter
        );

        Ok(Self {
            show_debug: settings.interface.show_debug_overlay,
            settings,
            settings_path,
            save_dir,
            pack_count,
            input: InputState::new(),
            gamepad: GamepadDriver::new(),
            game,
            stats: FrameStats::new(),
            renderer,
            egui_ctx,
            icon_textures,
            stat_icons,
            looks,
            crack_layers,
            layers,
            entity_vertices: Vec::new(),
            particle_vertices: Vec::new(),
            size,
            last_frame: now,
            started: now,
            last_perf_log: now,
            accumulator: 0.0,
            world_ready_logged: false,
            fog_sky: 1.0,
            audio: ld_audio::AudioEngine::new(),
            screen: screens::Screen::None,
            menu: screens::MenuState::default(),
            pending_close: false,
            pause_open: false,
            pause_tab: PauseTab::Settings,
            hud_mods: HudMods::default(),
            perf_mode,
            safe_area_pct: 4.0,
            show_prompts: true,
        })
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w > 0 && h > 0 && (w, h) != self.size {
            self.size = (w, h);
            self.renderer.resize(w, h);
            log::info!("Xbox viewport resized to {w}x{h}");
        }
    }

    /// Persists settings AND the Phase 9 world save cleanly when UWP sends `Suspending`.
    pub fn on_suspend(&self) {
        log::info!("UWP Suspending: flushing settings & world save");
        settings_file::save(&self.settings_path, &self.settings);
        let save = self.game.to_save();
        if let Err(e) = ld_save::save_world(&self.save_dir, &save) {
            log::warn!("Could not save world to {}: {e}", self.save_dir.display());
        }
    }

    fn open_screen(&mut self, screen: screens::Screen) {
        self.screen = screen;
        self.game.input_blocked = true;
        self.input.release_all();
    }

    fn close_screen(&mut self) {
        let creative = self.game.mode == GameMode::Creative;
        screens::return_cursor(&mut self.menu, &mut self.game.inventory, &self.game.items, creative);
        screens::return_grid(&mut self.menu, &mut self.game.inventory, &self.game.items);
        self.screen = screens::Screen::None;
        self.pause_open = false;
        self.game.input_blocked = false;
        self.input.release_all();
    }

    fn apply_perf_mode(&mut self, mode: PerfMode) {
        self.perf_mode = mode;
        match mode {
            PerfMode::Vsync => {
                self.settings.graphics.vsync = true;
                self.settings.graphics.fps_limit = 0;
            }
            PerfMode::Fps120 => {
                self.settings.graphics.vsync = false;
                self.settings.graphics.fps_limit = 120;
            }
            PerfMode::Uncapped => {
                self.settings.graphics.vsync = false;
                self.settings.graphics.fps_limit = 0;
            }
        }
        self.renderer.set_vsync(self.settings.graphics.vsync);
        log::info!(
            "Xbox performance mode set to {} (vsync={}, fps_limit={})",
            mode.label(),
            self.settings.graphics.vsync,
            self.settings.graphics.fps_limit
        );
    }

    /// Runs one frame: polls Xbox controller, steps 20 TPS simulation, streams
    /// chunks, draws TV-scaled `egui` UI, and presents via DX12.
    pub fn frame(&mut self) -> Result<(), ld_render::RenderError> {
        // Software frame pacer for 120 FPS mode when VSync is off.
        if !self.settings.graphics.vsync && self.settings.graphics.fps_limit > 0 {
            let target = Duration::from_secs_f64(1.0 / self.settings.graphics.fps_limit as f64);
            let elapsed = self.last_frame.elapsed();
            if elapsed < target {
                let remaining = target - elapsed;
                if remaining > Duration::from_millis(2) {
                    std::thread::sleep(remaining - Duration::from_millis(1));
                }
                while self.last_frame.elapsed() < target {
                    std::hint::spin_loop();
                }
            }
        }

        let now = Instant::now();
        let dt = now - self.last_frame;
        self.last_frame = now;
        self.stats.record_frame(now, dt);

        let ppp = tv_pixels_per_point(self.size.1, self.settings.interface.gui_scale);
        let screen_pts = egui::Vec2::new(self.size.0 as f32 / ppp, self.size.1 as f32 / ppp);

        // --- Xbox Gamepad ---
        let menu_open = self.screen != screens::Screen::None || self.pause_open;
        let pad_snap = poll_primary_gamepad();
        let menu_pad =
            self.gamepad.update(pad_snap, dt.as_secs_f32().min(0.1), menu_open, screen_pts, &mut self.input);
        if menu_pad.pause_requested && self.screen == screens::Screen::None {
            self.pause_open = true;
            self.game.input_blocked = true;
            self.input.release_all();
        }
        if menu_pad.close_requested && !matches!(self.screen, screens::Screen::Death { .. }) {
            self.close_screen();
        }

        // --- Fixed 20 TPS simulation ---
        self.accumulator += dt.as_secs_f64().min(0.5);
        let mut ticks = 0;
        while self.accumulator >= TICK && ticks < MAX_TICKS_PER_FRAME {
            self.game.tick(&mut self.input, &self.settings);
            self.stats.record_tick(now);
            self.accumulator -= TICK;
            ticks += 1;
        }
        if ticks == MAX_TICKS_PER_FRAME {
            self.accumulator = 0.0;
        }
        let alpha = self.accumulator / TICK;

        // --- Audio (Phase 8 Part 7) ---
        self.audio.set_rain_level(self.game.weather.rain_level);
        for ev in self.game.sound_events.drain(..) {
            self.audio.play(ev);
        }
        self.audio.update(dt.as_secs_f32().min(0.1));

        // --- Per-frame look & toggles ---
        let (dx, dy) = self.input.take_mouse_delta();
        if self.screen == screens::Screen::None && !self.pause_open {
            self.game.look(dx, dy, &self.settings);
        }
        if self.input.take_press(Action::ToggleDebugOverlay) {
            self.show_debug = !self.show_debug;
        }
        let dead_screen = matches!(self.screen, screens::Screen::Death { .. });
        if self.input.take_press(Action::Inventory) && !dead_screen {
            if self.screen == screens::Screen::None {
                self.open_screen(screens::Screen::Inventory);
            } else {
                self.close_screen();
            }
        }
        if self.input.take_press(Action::Journal) && !dead_screen {
            if self.screen == screens::Screen::Journal {
                self.close_screen();
            } else if self.screen == screens::Screen::None {
                self.open_screen(screens::Screen::Journal);
            }
        }
        if self.input.take_press(Action::SwitchGameMode) {
            self.game.mode = match self.game.mode {
                GameMode::Creative => GameMode::Survival,
                GameMode::Survival => GameMode::Creative,
            };
            if self.game.mode == GameMode::Survival {
                self.game.player.flying = false;
            }
            log::info!("game mode: {:?}", self.game.mode);
        }

        if std::mem::take(&mut self.pending_close) {
            if matches!(self.screen, screens::Screen::Death { .. }) {
                self.game.respawn();
            }
            self.close_screen();
        }
        if self.game.stats.is_dead() && !matches!(self.screen, screens::Screen::Death { .. }) {
            let message = self.game.stats.death.map(|d| d.death_message()).unwrap_or("You died").to_string();
            self.menu = screens::MenuState::default();
            self.screen = screens::Screen::None;
            self.game.on_death();
            self.open_screen(screens::Screen::Death { message });
        }
        if let Some(screen) = self.game.open_request.take()
            && self.screen == screens::Screen::None
        {
            self.open_screen(screen);
        }

        // --- World streaming ---
        let center = self.game.player_chunk();
        self.game.world.update(
            center,
            self.settings.graphics.render_distance,
            self.settings.performance.chunk_uploads_per_frame,
            &mut self.renderer,
        );
        if !self.world_ready_logged && self.game.world.is_settled(center) {
            self.world_ready_logged = true;
            log::info!(
                "world ready on Xbox: {} columns meshed in {:.2} s (RD {})",
                self.game.world.stats(center).columns_ready,
                self.started.elapsed().as_secs_f64(),
                self.settings.graphics.render_distance
            );
        }

        // Periodic performance telemetry every 10 seconds for hardware validation logs.
        if now.duration_since(self.last_perf_log).as_secs() >= 10 {
            self.last_perf_log = now;
            let s = self.stats.summary();
            let ws = self.game.world.stats(center);
            log::info!(
                "perf: {} fps (avg {:.2} ms, worst {:.2} ms), {} tps, cols={}/{}, world={:.1} MB, pad={}",
                s.fps,
                s.avg_ms,
                s.worst_ms,
                s.tps,
                ws.columns_ready,
                ws.columns_loaded,
                ws.world_bytes as f64 / 1e6,
                pad_snap.connected
            );
        }

        // --- Synthesize egui RawInput for TV viewport + Xbox virtual cursor ---
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen_pts)),
            time: Some(self.started.elapsed().as_secs_f64()),
            ..Default::default()
        };
        if self.screen != screens::Screen::None || self.pause_open {
            raw.events.push(egui::Event::PointerMoved(menu_pad.cursor_pos));
            if menu_pad.primary_changed {
                raw.events.push(egui::Event::PointerButton {
                    pos: menu_pad.cursor_pos,
                    button: egui::PointerButton::Primary,
                    pressed: menu_pad.primary_down,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            if menu_pad.secondary_changed {
                raw.events.push(egui::Event::PointerButton {
                    pos: menu_pad.cursor_pos,
                    button: egui::PointerButton::Secondary,
                    pressed: menu_pad.secondary_down,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            if menu_pad.scroll_y.abs() > 0.1 {
                raw.events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::Vec2::new(0.0, menu_pad.scroll_y),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                });
            }
        }

        let mut inv = std::mem::take(&mut self.game.inventory);
        let furnace_pos = match &self.screen {
            screens::Screen::Furnace(p) => Some(*p),
            _ => None,
        };
        let mut furnace = furnace_pos.and_then(|p| self.game.furnaces.remove(&p));
        let overlay_data = OverlayData {
            stats: self.stats.summary(),
            game: &self.game,
            gpu: self.renderer.info(),
            render: self.renderer.stats(),
            resolution: self.size,
            vsync: self.settings.graphics.vsync,
            fps_limit: self.settings.graphics.fps_limit,
            mouse_captured: self.screen == screens::Screen::None && !self.pause_open,
            world: self.game.world.stats(center),
            render_distance: self.settings.graphics.render_distance,
            menu_open: self.screen != screens::Screen::None || self.pause_open,
        };
        let stats_summary = self.stats.summary();
        let fps_now = stats_summary.fps;
        let avg_ms_now = stats_summary.avg_ms;
        let tps_now = stats_summary.tps;
        let show_debug_flag = self.show_debug;
        let creative = self.game.mode == GameMode::Creative;
        let is_menu_open = self.screen != screens::Screen::None || self.pause_open;
        let pause_open = self.pause_open;
        let mut pause_tab = self.pause_tab;
        let mut hud_mods_edit = self.hud_mods.clone();
        let pack_count = self.pack_count;
        let perf_mode = self.perf_mode;
        let safe_inset_pts = screen_pts.y * (self.safe_area_pct / 100.0);
        let hud_bottom_inset = safe_inset_pts + if self.show_prompts { 18.0 } else { 0.0 };
        let strength = self.game.attack_strength();
        let stat_icons = &self.stat_icons;
        let bars = (!creative).then(|| hud::Bars {
            health: self.game.stats.health,
            food: self.game.stats.food,
            armor: self.game.armor_points(),
            air: (self.game.stats.air < ld_game::stats::MAX_AIR).then_some(self.game.stats.air),
            hurt_flash: self.game.stats.hurt_flash,
            eating: self.game.eating as f32 / 32.0,
        });
        let (inv_ref, items, icon_tex, recipes) =
            (&mut inv, &self.game.items, &self.icon_textures, &self.game.recipes);
        let (lore, journal) = (&self.game.lore, &self.game.journal);
        let (screen, menu) = (&self.screen, &mut self.menu);
        let cursor_pos = self.gamepad.cursor_pos();
        let mut settings_copy = self.settings.clone();
        let mut season_override_edit = self.game.season_override;
        let mut safe_area_pct = self.safe_area_pct;
        let mut show_debug_edit = self.show_debug;
        let mut show_prompts_edit = self.show_prompts;
        let game_mode = self.game.mode;

        let mut close_requested = false;
        let mut pause_res = console_ui::PauseMenuResult::default();
        self.egui_ctx.set_pixels_per_point(ppp);
        let out = self.egui_ctx.run_ui(raw, |ui| {
            overlay::draw(ui.ctx(), show_debug_flag, &overlay_data);
            hud_mods::draw_hud_mods(
                ui.ctx(),
                &hud_mods_edit,
                overlay_data.game,
                icon_tex,
                items,
                fps_now,
                avg_ms_now,
                tps_now,
                safe_inset_pts,
                show_debug_flag,
            );
            hud::draw_hotbar_with_inset(ui.ctx(), inv_ref, icon_tex, items, hud_bottom_inset);
            if let Some(b) = &bars {
                hud::draw_bars_with_inset(ui.ctx(), stat_icons, b, hud_bottom_inset);
            }
            if !is_menu_open {
                hud::draw_attack_indicator(ui.ctx(), strength);
            }
            if pause_open {
                pause_res = console_ui::draw_pause_menu(
                    ui.ctx(),
                    &mut pause_tab,
                    &mut settings_copy,
                    &mut hud_mods_edit,
                    game_mode,
                    perf_mode,
                    &mut season_override_edit,
                    &mut safe_area_pct,
                    &mut show_debug_edit,
                    &mut show_prompts_edit,
                    fps_now,
                    pack_count,
                );
            } else {
                let mut m = screens::MenuCtx {
                    inventory: inv_ref,
                    items,
                    icons: icon_tex,
                    creative,
                    state: menu,
                    recipes,
                    furnace: furnace.as_mut(),
                    lore,
                    journal,
                };
                close_requested = screens::draw(ui.ctx(), screen, &mut m);
            }
            if show_prompts_edit {
                console_ui::draw_controller_prompts(ui.ctx(), is_menu_open, safe_inset_pts);
            }
            if is_menu_open {
                // Render a high-contrast Xbox virtual cursor ring on top of open menus.
                let painter = ui
                    .ctx()
                    .layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("xbox_cursor")));
                painter.circle_stroke(
                    cursor_pos,
                    9.0,
                    egui::Stroke::new(2.5, egui::Color32::from_rgb(245, 220, 90)),
                );
                painter.circle_filled(cursor_pos, 2.5, egui::Color32::WHITE);
            }
        });
        let _ = overlay_data;
        if let (Some(p), Some(f)) = (furnace_pos, furnace) {
            self.game.furnaces.insert(p, f);
        }
        self.game.inventory = inv;
        self.settings = settings_copy;
        self.pause_tab = pause_tab;
        self.hud_mods = hud_mods_edit;
        self.game.season_override = season_override_edit;
        self.safe_area_pct = safe_area_pct;
        self.show_debug = show_debug_edit;
        self.show_prompts = show_prompts_edit;
        if let Some(new_perf) = pause_res.perf_mode_changed {
            self.apply_perf_mode(new_perf);
        }
        if pause_res.toggle_mode {
            self.game.mode = match self.game.mode {
                GameMode::Creative => GameMode::Survival,
                GameMode::Survival => GameMode::Creative,
            };
            if self.game.mode == GameMode::Survival {
                self.game.player.flying = false;
            }
        }
        if pause_res.save_settings || pause_res.save_world {
            self.on_suspend();
        }
        if pause_res.resume {
            self.close_screen();
        }
        self.pending_close |= close_requested;

        let ui_frame = UiFrame {
            primitives: self.egui_ctx.tessellate(out.shapes, out.pixels_per_point),
            textures_delta: out.textures_delta,
            pixels_per_point: out.pixels_per_point,
        };

        // --- 3D World Render ---
        let eye = self.game.eye_position(alpha);
        let underwater = self
            .game
            .world
            .map
            .block(ld_core::coords::BlockPos::new(
                eye.x.floor() as i32,
                eye.y.floor() as i32,
                eye.z.floor() as i32,
            ))
            .is_some_and(|b| self.game.world.registry.get(b).fluid == ld_world::FluidKind::Water);
        let season = self.game.season();
        let sky = season.apply_to_sky(self.game.weather.apply_to_sky(self.game.time.sky()));
        let eye_sky = self.game.world.light_at(ld_core::coords::BlockPos::new(
            eye.x.floor() as i32,
            eye.y.floor() as i32,
            eye.z.floor() as i32,
        ));
        let target = (eye_sky.0 as f32 / 15.0).powi(2);
        self.fog_sky += (target - self.fog_sky) * 0.05;
        let fog_color = sky.horizon.map(|c| c * self.fog_sky);
        let params = FrameParams {
            camera: Camera {
                position: eye,
                yaw_deg: self.game.yaw,
                pitch_deg: self.game.pitch,
                fov_deg: if self.hud_mods.zoom { 30.0 } else { self.settings.graphics.fov },
            },
            sky_color: if underwater { UNDERWATER } else { fog_color },
            fog: if underwater { Some((2.0, 28.0)) } else { None }.or(self.settings.graphics.fog.then(
                || {
                    let end = self.settings.graphics.render_distance as f32 * 16.0 - 4.0;
                    (end * 0.7, end)
                },
            )),
            grass_tint: season.grass_tint,
            foliage_tint: season.foliage_tint,
            sky: (!underwater).then_some(ld_render::SkyParams {
                zenith: sky.zenith,
                horizon: sky.horizon,
                glow: sky.glow,
                glow_strength: sky.glow_strength,
                sun_dir: sky.sun_dir,
                stars: sky.stars,
                moon_phase: sky.moon_phase,
                overcast: sky.overcast,
                lightning: sky.lightning,
            }),
            daylight: sky.daylight,
            brightness: if self.hud_mods.fullbright {
                2.0
            } else {
                self.settings.graphics.brightness as f32 / 100.0
            },
        };

        self.entity_vertices.clear();
        let time = self.started.elapsed().as_secs_f32();
        let world = &self.game.world;
        let light_of = |p: glam::DVec3| {
            let (s, b) = world.light_at(ld_core::coords::BlockPos::new(
                p.x.floor() as i32,
                p.y.floor() as i32,
                p.z.floor() as i32,
            ));
            ld_world::light::pack(s, b)
        };
        self.game.entities.build_vertices(eye, time, &self.looks, &light_of, &mut self.entity_vertices);
        let layers = &self.layers;
        let layer_of = |name: &str| layers.get(&format!("entity/{name}")).copied().unwrap_or(0);
        let arrow_layer = layers.get("item/arrow").copied().unwrap_or(0);
        let (items, looks) = (&self.game.items, &self.looks);
        let block_look = |b: ld_world::BlockId| match looks.get(items.for_block(b)?.0 as usize)? {
            loredrop::entities::ItemLook::Cube { layers, tints } => Some((*layers, *tints)),
            loredrop::entities::ItemLook::Flat { .. } => None,
        };
        self.game.mobs.build_vertices(
            eye,
            alpha,
            &layer_of,
            &block_look,
            arrow_layer,
            &light_of,
            &mut self.entity_vertices,
        );
        self.game.sim.build_vertices(eye, alpha, &block_look, &light_of, &mut self.entity_vertices);
        if let Some((pos, progress)) = self.game.breaking {
            let stage = ((progress * 10.0) as usize).min(9);
            let min = glam::DVec3::new(pos.x as f64, pos.y as f64, pos.z as f64);
            let start = self.entity_vertices.len();
            loredrop::entities::crack_vertices(&mut self.entity_vertices, min, eye, self.crack_layers[stage]);
            loredrop::entities::set_light(&mut self.entity_vertices[start..], light_of(eye));
        }
        self.renderer.set_entities(&self.entity_vertices);
        self.particle_vertices.clear();
        if !underwater {
            weather::build_weather_particles_with_season(
                &self.game.world,
                &self.game.weather,
                &self.game.lightning,
                eye,
                sky.daylight,
                time,
                self.settings.graphics.weather_particles,
                Some(season),
                &mut self.particle_vertices,
            );
        }
        self.renderer.set_particles(&self.particle_vertices);
        self.renderer.set_outline(self.game.target.map(|h| {
            let min = glam::DVec3::new(h.pos.x as f64, h.pos.y as f64, h.pos.z as f64);
            (min, min + glam::DVec3::ONE)
        }));

        let _ = self.renderer.render(&params, Some(ui_frame), false)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tv_scaling_fits_1080p_and_4k_comfortably() {
        assert!((tv_pixels_per_point(1080, 1.0) - 1.5).abs() < 1e-4);
        assert!((tv_pixels_per_point(2160, 1.0) - 3.0).abs() < 1e-4);
    }
}
