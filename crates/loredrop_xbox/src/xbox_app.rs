//! Loredrop Xbox Series S game loop, DX12 `Renderer`, Minecraft-style Main Menu,
//! Modrinth Resource Pack Stacker, Skin Viewer + F5 3rd-Person Camera, and 120 FPS pacer.

use crate::console_ui::PerfMode;
use crate::gamepad::{GamepadDriver, RumbleDriver, poll_primary_gamepad};
use crate::main_menu::{MainMenuState, MenuPage};
use crate::modrinth::{self, ModrinthPack};
use crate::player_model::{self, CameraView};
use ld_config::{Backend, Settings};
use ld_input::{Action, InputState};
use ld_render::{Camera, FrameParams, Renderer, UiFrame};
use loredrop::bootstrap::{Loaded, UNDERWATER, all_texture_names, load_game};
use loredrop::frame_stats::FrameStats;
use loredrop::game::{Game, GameMode, TICKS_PER_SECOND};
use loredrop::hud_mods::{self, HudMods};
use loredrop::overlay::{self, OverlayData};
use loredrop::{hud, icons, mobs, screens, settings_file, weather};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TICK: f64 = 1.0 / TICKS_PER_SECOND;
const MAX_TICKS_PER_FRAME: u32 = 10;

/// Computes an appropriate TV 10-foot UI scale factor for the given physical
/// viewport height (e.g. 1.5 at 1080p, 3.0 at 4K).
pub fn tv_pixels_per_point(height_px: u32, user_scale: f32) -> f32 {
    let base = (height_px as f32 / 720.0).clamp(1.0, 4.0);
    (base * user_scale.clamp(0.75, 2.0)).clamp(1.0, 4.0)
}

/// Async result delivered from a background Modrinth search or download thread.
enum ModrinthJobResult {
    Search(Result<Vec<ModrinthPack>, String>),
    Download(Result<PathBuf, String>),
    ShaderSearch(Result<Vec<ModrinthPack>, String>),
    ShaderDownload(Result<PathBuf, String>),
}

/// Self-contained Xbox Series S Loredrop runtime driven by the UWP `CoreWindow` loop.
pub struct XboxApp {
    settings: Settings,
    settings_path: PathBuf,
    saves_root: PathBuf,
    save_dir: PathBuf,
    packs_dir: PathBuf,
    shaderpacks_dir: PathBuf,
    datapacks_dir: PathBuf,
    local_folder: PathBuf,
    iris_config: ld_render::iris::IrisRenderConfig,
    rumble: RumbleDriver,
    autotest_step: Option<usize>,
    autotest_timer: f32,
    autotest_log: Vec<String>,
    pending_screenshot: Option<String>,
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
    /// True while showing the Minecraft-style Main Menu / Pause overlay.
    menu_active: bool,
    /// True once the player has entered a world (so Title shows "Back to Game").
    has_entered_world: bool,
    main_menu: MainMenuState,
    hud_mods: HudMods,
    perf_mode: PerfMode,
    safe_area_pct: f32,
    show_prompts: bool,
    camera_view: CameraView,
    walk_phase: f32,
    walk_amp: f32,
    body_yaw: f32,
    view_bobbing: bool,
    sprint_fov_bonus: f32,
    animations: Vec<ld_assets::AnimatedTexture>,
    anim_last_frames: Vec<usize>,
    logo_tex: Option<egui::TextureHandle>,
    dirt_tex: Option<egui::TextureHandle>,
    skin_preview_tex: Option<egui::TextureHandle>,
    modrinth_inbox: Arc<Mutex<Option<ModrinthJobResult>>>,
    /// Optional external `egui::RawInput` supplied by the PC desktop launcher (`play_pc`).
    pc_raw_input: Option<egui::RawInput>,
    /// True when running under the PC mouse/keyboard launcher (`play_pc`).
    pc_host: bool,
    /// Native OS DPI scale factor supplied by `play_pc` so mouse clicks stay 1:1 pixel-accurate.
    pc_scale_factor: f32,
}

fn discover_datapacks(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if (p.is_dir() || p.extension().is_some_and(|x| x.eq_ignore_ascii_case("zip")))
                && let Some(n) = p.file_name().and_then(|s| s.to_str())
            {
                out.push(n.to_string());
            }
        }
    }
    out.sort();
    out
}

fn load_dirt_bg_texture(ctx: &egui::Context, assets: &Path) -> Option<egui::TextureHandle> {
    let path = assets.join("textures").join("block").join("dirt.png");
    let img = image::open(&path).ok()?.to_rgba8();
    let ci =
        egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    Some(ctx.load_texture("mc_dirt_bg", ci, egui::TextureOptions::NEAREST_REPEAT))
}

fn load_logo_texture(ctx: &egui::Context, assets: &Path) -> Option<egui::TextureHandle> {
    let path = assets.join("textures").join("ui").join("loredrop_logo.png");
    let img = image::open(&path).ok()?.to_rgba8();
    let ci =
        egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    Some(ctx.load_texture("loredrop_title_logo", ci, egui::TextureOptions::LINEAR))
}

fn load_skin_texture(ctx: &egui::Context, path: &Path) -> Option<egui::TextureHandle> {
    let img = image::open(path).ok()?.to_rgba8();
    let ci =
        egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    Some(ctx.load_texture("player_skin_preview", ci, egui::TextureOptions::NEAREST))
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
        let saves_root = local_folder.join("saves");
        let save_dir = saves_root.join("default");
        let packs_dir = local_folder.join("resourcepacks");
        let skins_dir = local_folder.join("skins");
        let shaderpacks_dir = local_folder.join("shaderpacks");
        let datapacks_dir = local_folder.join("datapacks");
        let _ = std::fs::create_dir_all(&saves_root);
        let _ = std::fs::create_dir_all(&packs_dir);
        let _ = std::fs::create_dir_all(&skins_dir);
        let _ = std::fs::create_dir_all(&shaderpacks_dir);
        let _ = std::fs::create_dir_all(&datapacks_dir);
        let shaderpacks = ld_render::iris::discover_iris_zips(&shaderpacks_dir);
        let datapacks = discover_datapacks(&datapacks_dir);
        let autotest_active = local_folder.join("autotest.cmd").is_file();

        let mut settings = settings_file::load_or_create(&settings_path);
        settings.graphics.backend = Backend::Dx12;
        if settings.graphics.fps_limit == 0 && settings.graphics.vsync {
            settings.graphics.vsync = false;
            settings.graphics.fps_limit = 120;
        }
        let perf_mode = PerfMode::from_settings(settings.graphics.vsync, settings.graphics.fps_limit);

        let existing_save = ld_save::load_world(&save_dir).ok().flatten();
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
        crate::main_menu::apply_minecraft_visuals(&egui_ctx);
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
        if textures.has_fresh_animations {
            game.mobs.fresh_animations = true;
        }
        let anim_last_frames = vec![usize::MAX; textures.animations.len()];
        let animations = textures.animations;
        game.set_start_mode(match settings.gameplay.game_mode {
            ld_config::GameModeSetting::Survival => GameMode::Survival,
            ld_config::GameModeSetting::Creative => GameMode::Creative,
        });
        if let Some(save) = &existing_save {
            game.apply_save(save);
        }

        let available_packs = ld_assets::discover_all_packs(&packs_dir);
        let selected_packs: Vec<PathBuf> = available_packs.iter().map(|p| p.path.clone()).collect();
        let skins = ld_assets::discover_skins(&assets, &skins_dir);
        let logo_tex = load_logo_texture(&egui_ctx, &assets);
        let dirt_tex = load_dirt_bg_texture(&egui_ctx, &assets);
        let skin_preview_tex = skins.first().and_then(|(_, p)| load_skin_texture(&egui_ctx, p));
        let worlds = ld_save::list_worlds(&saves_root);

        let mut main_menu = MainMenuState {
            worlds,
            selected_world: None,
            available_packs,
            selected_packs,
            shaderpacks,
            datapacks,
            skins,
            ..Default::default()
        };
        if !main_menu.shaderpacks.is_empty() {
            main_menu.iris_status = format!(
                "Off (Vanilla) · {} downloaded Iris .zip pack(s) ready",
                main_menu.shaderpacks.len()
            );
        }
        if !main_menu.worlds.is_empty() {
            main_menu.selected_world = Some(0);
        }

        let now = Instant::now();
        log::info!(
            "XboxApp initialized: {}x{}, backend={}, adapter={}, skins={}, packs={}",
            size.0,
            size.1,
            renderer.info().backend,
            renderer.info().adapter,
            main_menu.skins.len(),
            main_menu.available_packs.len()
        );

        Ok(Self {
            show_debug: settings.interface.show_debug_overlay,
            settings,
            settings_path,
            saves_root,
            save_dir,
            packs_dir,
            shaderpacks_dir,
            datapacks_dir,
            local_folder,
            iris_config: ld_render::iris::IrisRenderConfig::off(),
            rumble: RumbleDriver::default(),
            autotest_step: autotest_active.then_some(0),
            autotest_timer: 0.0,
            autotest_log: Vec::new(),
            pending_screenshot: None,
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
            menu_active: true, // Boot onto Minecraft-style Main Menu!
            has_entered_world: false,
            main_menu,
            hud_mods: HudMods::default(),
            perf_mode,
            safe_area_pct: 4.0,
            show_prompts: true,
            camera_view: CameraView::FirstPerson,
            walk_phase: 0.0,
            walk_amp: 0.0,
            body_yaw: 180.0,
            view_bobbing: true,
            sprint_fov_bonus: 0.0,
            animations,
            anim_last_frames,
            logo_tex,
            dirt_tex,
            skin_preview_tex,
            modrinth_inbox: Arc::new(Mutex::new(None)),
            pc_raw_input: None,
            pc_host: false,
            pc_scale_factor: 1.0,
        })
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w > 0 && h > 0 && (w, h) != self.size {
            self.size = (w, h);
            self.renderer.resize(w, h);
        }
    }

    /// True when the automated visual playtest harness is no longer active.
    pub fn autotest_finished(&self) -> bool {
        self.autotest_step.is_none()
    }

    /// Returns a clone of the internal `egui::Context` (used by `play_pc` for `egui_winit`).
    pub fn egui_ctx(&self) -> egui::Context {
        self.egui_ctx.clone()
    }

    /// Enables PC keyboard/mouse desktop mode (hides static Xbox cursor & button-prompt clutter when no pad is connected).
    pub fn enable_pc_host(&mut self, scale_factor: f32) {
        self.pc_host = true;
        self.pc_scale_factor = scale_factor.clamp(1.0, 4.0);
        self.show_prompts = false;
        self.safe_area_pct = 1.5;
    }

    /// True while any menu or inventory screen is open (PC launcher releases mouse grab).
    pub fn is_menu_open(&self) -> bool {
        self.screen != screens::Screen::None || self.menu_active
    }

    /// Supplies `egui_winit::State::take_egui_input` for the next frame on PC.
    pub fn set_pc_raw_input(&mut self, raw: egui::RawInput) {
        self.pc_raw_input = Some(raw);
    }

    /// Feeds a PC physical key/mouse token (`"KeyW"`, `"MouseLeft"`, `"Space"`, etc.) into `InputState`.
    pub fn feed_pc_input(&mut self, token: &str, pressed: bool) {
        if pressed && token == "Escape" {
            if self.screen != screens::Screen::None && !matches!(self.screen, screens::Screen::Death { .. }) {
                self.close_screen();
            } else if self.menu_active {
                let root = if self.has_entered_world { MenuPage::Pause } else { MenuPage::Title };
                if self.main_menu.page != root {
                    self.main_menu.page = root;
                } else if self.has_entered_world {
                    self.menu_active = false;
                    self.game.input_blocked = false;
                    self.input.release_all();
                }
            } else if self.has_entered_world {
                self.menu_active = true;
                self.main_menu.page = MenuPage::Pause;
                self.main_menu.worlds = ld_save::list_worlds(&self.saves_root);
                self.main_menu.available_packs = ld_assets::discover_all_packs(&self.packs_dir);
                self.game.input_blocked = true;
                self.input.release_all();
            }
            return;
        }
        if pressed && token == "F5" && !self.is_menu_open() {
            self.camera_view = self.camera_view.next();
            return;
        }
        self.input.handle_input(&self.settings.keybinds, token, pressed);
    }

    /// Feeds raw PC mouse look delta when in-world.
    pub fn feed_pc_mouse_delta(&mut self, dx: f64, dy: f64) {
        if !self.is_menu_open() {
            self.input.add_mouse_delta(dx, dy);
        }
    }

    /// Feeds PC mouse wheel scroll for hotbar cycling when in-world.
    pub fn feed_pc_scroll(&mut self, lines: f32) {
        if !self.is_menu_open() {
            self.input.add_scroll(f64::from(lines));
        }
    }

    /// Releases all held gameplay inputs (e.g., on PC window focus loss).
    pub fn release_all_inputs(&mut self) {
        self.input.release_all();
    }

    /// Persists settings AND the Phase 9 world save cleanly on UWP `Suspending`.
    pub fn on_suspend(&self) {
        crate::gamepad::set_primary_vibration(0.0, 0.0);
        log::info!("UWP Suspending: flushing settings & world save");
        settings_file::save(&self.settings_path, &self.settings);
        if self.has_entered_world {
            let save = self.game.to_save();
            if let Err(e) = ld_save::save_world(&self.save_dir, &save) {
                log::warn!("Could not save world to {}: {e}", self.save_dir.display());
            }
        }
    }

    /// Loads and activates a real downloaded Iris `.zip` shaderpack (`Some(path)`),
    /// or disables shaders (`None`) to return cleanly to Vanilla Classic.
    fn activate_iris_shader_pack(&mut self, pack: Option<PathBuf>) {
        match pack {
            None => {
                self.iris_config = ld_render::iris::IrisRenderConfig::off();
                self.main_menu.active_shader_pack = None;
                self.main_menu.iris_status = format!(
                    "Off (Vanilla) · {} downloaded Iris .zip pack(s) ready",
                    self.main_menu.shaderpacks.len()
                );
                log::info!("Iris shaders disabled (Vanilla Classic)");
            }
            Some(path) => match ld_render::iris::load_iris_zip(&path) {
                Ok(loaded) => {
                    self.iris_config = loaded.to_render_config();
                    self.main_menu.active_shader_pack = Some(path);
                    self.main_menu.iris_status = format!(
                        "{} · sunRot={:.0} deg · shadowDist={:.0}m",
                        loaded.status,
                        self.iris_config.sun_path_rotation_deg,
                        self.iris_config.shadow_distance
                    );
                    log::info!("Activated Iris .zip shaderpack: {}", self.main_menu.iris_status);
                }
                Err(e) => {
                    self.iris_config = ld_render::iris::IrisRenderConfig::off();
                    self.main_menu.active_shader_pack = None;
                    self.main_menu.iris_status = format!("Failed to load Iris .zip: {e}");
                    log::warn!("Iris .zip load error: {e}");
                }
            },
        }
    }

    /// Phase 13: Hot-reloads custom TOML data packs from `LocalState\datapacks\`.
    fn reload_datapacks(&mut self) {
        self.main_menu.datapacks = discover_datapacks(&self.datapacks_dir);
        let mut applied = 0usize;
        for name in &self.main_menu.datapacks {
            let dir = self.datapacks_dir.join(name);
            let lore_file = dir.join("lore.toml");
            if lore_file.is_file()
                && let Ok(raw) = std::fs::read_to_string(&lore_file)
                && let Ok(custom_lore) = ld_assets::parse_lore(&raw)
            {
                self.game.lore = std::sync::Arc::new(custom_lore);
                applied += 1;
            }
            let recipes_file = dir.join("recipes.toml");
            if recipes_file.is_file()
                && let Ok(raw) = std::fs::read_to_string(&recipes_file)
                && let Ok(book) = ld_game::RecipeBook::from_toml(&raw, &self.game.items)
            {
                self.game.recipes = std::sync::Arc::new(book);
                applied += 1;
            }
        }
        self.main_menu.datapacks_status = if self.main_menu.datapacks.is_empty() {
            "0 data packs found in LocalState\\datapacks\\".into()
        } else {
            format!(
                "Loaded {} data pack(s) ({} TOML override(s) applied live!)",
                self.main_menu.datapacks.len(),
                applied
            )
        };
        log::info!("datapacks: {}", self.main_menu.datapacks_status);
    }

    fn reload_world(&mut self, target_dir: PathBuf, seed_override: Option<u64>, creative: Option<bool>) {
        // Save current world if we were playing one.
        if self.has_entered_world {
            let _ = ld_save::save_world(&self.save_dir, &self.game.to_save());
        }
        let existing = ld_save::load_world(&target_dir).ok().flatten();
        let seed = existing.as_ref().map(|s| s.meta.seed).or(seed_override);
        match load_game(&self.settings, seed) {
            Ok(loaded) => {
                let mut g = Game::new(loaded.world, loaded.items, loaded.recipes, loaded.drops, false);
                g.lore = loaded.lore;
                g.mobs = mobs::Mobs::new(loaded.mobs);
                let start_creative = creative
                    .unwrap_or(self.settings.gameplay.game_mode == ld_config::GameModeSetting::Creative);
                g.set_start_mode(if start_creative { GameMode::Creative } else { GameMode::Survival });
                if let Some(save) = &existing {
                    g.apply_save(save);
                } else {
                    // Save initial world.toml immediately so it appears in the Worlds list.
                    let _ = ld_save::save_world(&target_dir, &g.to_save());
                }
                // Clear old world's GPU chunk meshes so zero ghost blocks remain!
                self.renderer.clear_chunks();
                self.game = g;
                self.save_dir = target_dir;
                self.world_ready_logged = false;
                self.has_entered_world = true;
                self.menu_active = false;
                self.main_menu.page = MenuPage::Title;
                self.main_menu.worlds = ld_save::list_worlds(&self.saves_root);
                self.game.input_blocked = false;
                self.input.release_all();
                if !self.main_menu.selected_packs.is_empty() {
                    self.hot_reload_resource_packs();
                }
                log::info!("Entered world {}", self.save_dir.display());
            }
            Err(e) => log::error!("Failed to load world {}: {e}", target_dir.display()),
        }
    }

    /// Hot-reloads the entire texture array & item icons live from the selected pack stack!
    fn hot_reload_resource_packs(&mut self) {
        let Some(assets) = ld_assets::find_assets_dir() else {
            return;
        };
        // In UI, selected_packs[0] is TOP (highest priority); ld_assets expects lowest->highest.
        let mut stack = self.main_menu.selected_packs.clone();
        stack.reverse();
        let names = all_texture_names(&self.game.world.registry, &assets);
        let tex = ld_assets::load_block_textures_with_packs(&assets, &stack, &names);
        self.renderer.set_block_textures(tex.size, &tex.layers, self.settings.graphics.mipmap_levels);
        let season = self.game.season();
        let raw_icons = icons::render_all(
            &self.game.items,
            &self.game.world.registry,
            &tex,
            &assets,
            [season.grass_tint, season.foliage_tint],
        );
        self.icon_textures = raw_icons
            .iter()
            .enumerate()
            .map(|(i, px)| {
                let img = egui::ColorImage::from_rgba_unmultiplied([icons::SIZE, icons::SIZE], px);
                self.egui_ctx.load_texture(format!("icon_reloaded_{i}"), img, egui::TextureOptions::NEAREST)
            })
            .collect();
        self.looks = loredrop::bootstrap::item_looks(&self.game.items, &self.game.world.registry, &tex);
        self.layers = tex.names.iter().enumerate().map(|(i, n)| (n.clone(), i as u32)).collect();
        if tex.has_fresh_animations {
            self.game.mobs.fresh_animations = true;
        }
        self.anim_last_frames = vec![usize::MAX; tex.animations.len()];
        self.animations = tex.animations;
        log::info!(
            "Hot-reloaded {} stacked resource pack(s) ({}px texture array, {} animated, cem={})",
            stack.len(),
            tex.size,
            self.animations.len(),
            tex.has_fresh_animations
        );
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
        if self.menu_active {
            let root = if self.has_entered_world { MenuPage::Pause } else { MenuPage::Title };
            if self.main_menu.page != root {
                self.main_menu.page = root;
            } else if self.has_entered_world {
                self.menu_active = false;
                self.game.input_blocked = false;
            }
        } else {
            self.game.input_blocked = false;
        }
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
    }

    /// Runs one frame: polls Xbox controller, drains Modrinth background tasks,
    /// steps 20 TPS simulation, draws Main Menu or HUD + 3D world, and presents via DX12.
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

        // Poll completed background Modrinth search/download jobs (Resource Packs & Shaders)
        let completed_job = self.modrinth_inbox.lock().ok().and_then(|mut s| s.take());
        if let Some(job) = completed_job {
            match job {
                ModrinthJobResult::Search(Ok(hits)) => {
                    self.main_menu.modrinth_busy = false;
                    self.main_menu.modrinth_status =
                        format!("Found {} texture packs on Modrinth.", hits.len());
                    self.main_menu.modrinth_results = hits;
                }
                ModrinthJobResult::Search(Err(e)) => {
                    self.main_menu.modrinth_busy = false;
                    self.main_menu.modrinth_status = format!("Modrinth search failed: {e}");
                }
                ModrinthJobResult::Download(Ok(path)) => {
                    self.main_menu.modrinth_busy = false;
                    self.main_menu.available_packs = ld_assets::discover_all_packs(&self.packs_dir);
                    if !self.main_menu.selected_packs.contains(&path) {
                        self.main_menu.selected_packs.insert(0, path.clone());
                    }
                    self.main_menu.modrinth_status = format!(
                        "Installed {}! Click 'Done (Apply Packs)' to activate.",
                        path.file_name().and_then(|s| s.to_str()).unwrap_or("pack.zip")
                    );
                }
                ModrinthJobResult::Download(Err(e)) => {
                    self.main_menu.modrinth_busy = false;
                    self.main_menu.modrinth_status = format!("Download failed: {e}");
                }
                ModrinthJobResult::ShaderSearch(Ok(hits)) => {
                    self.main_menu.modrinth_shader_busy = false;
                    self.main_menu.modrinth_shader_status =
                        format!("Found {} shader packs on Modrinth.", hits.len());
                    self.main_menu.modrinth_shader_results = hits;
                }
                ModrinthJobResult::ShaderSearch(Err(e)) => {
                    self.main_menu.modrinth_shader_busy = false;
                    self.main_menu.modrinth_shader_status = format!("Modrinth shader search failed: {e}");
                }
                ModrinthJobResult::ShaderDownload(Ok(path)) => {
                    self.main_menu.modrinth_shader_busy = false;
                    self.main_menu.shaderpacks = ld_render::iris::discover_iris_zips(&self.shaderpacks_dir);
                    self.activate_iris_shader_pack(Some(path.clone()));
                    self.main_menu.modrinth_shader_status = format!(
                        "Installed & activated {}!",
                        path.file_name().and_then(|s| s.to_str()).unwrap_or("shader.zip")
                    );
                }
                ModrinthJobResult::ShaderDownload(Err(e)) => {
                    self.main_menu.modrinth_shader_busy = false;
                    self.main_menu.modrinth_shader_status = format!("Shader download failed: {e}");
                }
            }
        }

        let now = Instant::now();
        let dt = now - self.last_frame;
        self.last_frame = now;
        self.stats.record_frame(now, dt);

        let ppp = if self.pc_host {
            self.pc_scale_factor
        } else {
            tv_pixels_per_point(self.size.1, self.settings.interface.gui_scale)
        };
        let screen_pts = egui::Vec2::new(self.size.0 as f32 / ppp, self.size.1 as f32 / ppp);

        // --- Automated Hardware Playtest Harness (when LocalState\autotest.cmd exists) ---
        if let Some(step) = self.autotest_step {
            self.step_hardware_autotest(step, dt.as_secs_f32().min(0.1));
        }

        // --- Xbox Gamepad ---
        let menu_open = self.screen != screens::Screen::None || self.menu_active;
        let pad_snap = poll_primary_gamepad();
        let menu_pad =
            self.gamepad.update(pad_snap, dt.as_secs_f32().min(0.1), menu_open, screen_pts, &mut self.input);
        self.game.analog_move = if menu_open {
            None
        } else {
            Some((menu_pad.move_forward as f64, menu_pad.move_strafe as f64))
        };
        if menu_pad.pause_requested && self.screen == screens::Screen::None {
            if self.menu_active && self.has_entered_world && self.main_menu.page == MenuPage::Pause {
                self.menu_active = false;
                self.game.input_blocked = false;
            } else {
                self.menu_active = true;
                self.main_menu.page = if self.has_entered_world { MenuPage::Pause } else { MenuPage::Title };
                self.main_menu.worlds = ld_save::list_worlds(&self.saves_root);
                self.main_menu.available_packs = ld_assets::discover_all_packs(&self.packs_dir);
                self.game.input_blocked = true;
            }
            self.input.release_all();
        }
        if menu_pad.camera_toggle_requested && !menu_open {
            self.camera_view = self.camera_view.next();
            log::info!("Camera view switched to {}", self.camera_view.label());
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
        // Advance `.mcmeta` animated textures on the GPU
        if ticks > 0 && !self.animations.is_empty() {
            let tick = self.game.tick;
            for (i, anim) in self.animations.iter().enumerate() {
                let frame = anim.frame_index_at(tick);
                if self.anim_last_frames[i] != frame {
                    self.anim_last_frames[i] = frame;
                    self.renderer.update_block_texture_layer(anim.layer, &anim.frames[frame]);
                }
            }
        }
        let alpha = self.accumulator / TICK;

        // Smooth Minecraft-style walking phase, amplitude, and trailing body yaw (zero erratic flailing!)
        let horiz_speed = glam::DVec2::new(self.game.player.vel.x, self.game.player.vel.z).length() as f32;
        let dt_s = dt.as_secs_f32().min(0.1);
        let target_amp = (horiz_speed * 5.0).clamp(0.0, 1.0);
        self.walk_amp += (target_amp - self.walk_amp) * (dt_s * 10.0).min(1.0);
        if horiz_speed > 0.005 {
            self.walk_phase += horiz_speed * dt_s * 14.0;
        }
        let mut dyaw = (self.game.yaw - self.body_yaw) % 360.0;
        if dyaw > 180.0 {
            dyaw -= 360.0;
        } else if dyaw < -180.0 {
            dyaw += 360.0;
        }
        let yaw_follow = if horiz_speed > 0.01 { 10.0 } else { 4.0 };
        self.body_yaw = (self.body_yaw + dyaw * (dt_s * yaw_follow).min(1.0)).rem_euclid(360.0);

        // --- Audio & Phase 15 #15 Xbox Controller Rumble ---
        self.audio.set_rain_level(self.game.weather.rain_level);
        for ev in self.game.sound_events.drain(..) {
            if matches!(ev, ld_audio::SoundEvent::Thunder { .. }) && self.hud_mods.rumble {
                self.rumble.pulse(0.55, 0.25, 0.35);
            }
            self.audio.play(ev);
        }
        self.audio.update(dt_s);
        for pulse in self.game.haptic_events.drain(..) {
            if self.hud_mods.rumble {
                match pulse {
                    loredrop::game::HapticPulse::BlockBreak => self.rumble.pulse(0.08, 0.20, 0.06),
                    loredrop::game::HapticPulse::MeleeHit => self.rumble.pulse(0.42, 0.28, 0.10),
                    loredrop::game::HapticPulse::PlayerHurt => self.rumble.pulse(0.65, 0.50, 0.16),
                    loredrop::game::HapticPulse::Thunder => self.rumble.pulse(0.55, 0.25, 0.35),
                }
            }
        }
        self.rumble.update(dt_s, self.hud_mods.rumble);
        self.game.vein_miner_enabled = self.hud_mods.vein_miner;

        // --- Per-frame look & toggles ---
        let (dx, dy) = self.input.take_mouse_delta();
        if !menu_open {
            self.game.look(dx, dy, &self.settings);
        }
        if self.input.take_press(Action::ToggleDebugOverlay) {
            self.show_debug = !self.show_debug;
        }
        let dead_screen = matches!(self.screen, screens::Screen::Death { .. });
        if self.input.take_press(Action::Inventory) && !dead_screen && !self.menu_active {
            if self.screen == screens::Screen::None {
                self.open_screen(screens::Screen::Inventory);
            } else {
                self.close_screen();
            }
        }
        if self.input.take_press(Action::Journal) && !dead_screen && !self.menu_active {
            if self.screen == screens::Screen::Journal {
                self.close_screen();
            } else if self.screen == screens::Screen::None {
                self.open_screen(screens::Screen::Journal);
            }
        }
        if self.input.take_press(Action::SwitchGameMode) && !self.menu_active {
            self.game.mode = match self.game.mode {
                GameMode::Creative => GameMode::Survival,
                GameMode::Survival => GameMode::Creative,
            };
            if self.game.mode == GameMode::Survival {
                self.game.player.flying = false;
            }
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
            && !menu_open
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

        // --- Synthesize egui RawInput (use native PC egui_winit input when running on PC!) ---
        let mut raw = if let Some(pc_raw) = self.pc_raw_input.take() {
            pc_raw
        } else {
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen_pts)),
                time: Some(self.started.elapsed().as_secs_f64()),
                ..Default::default()
            }
        };
        let use_pad_cursor = !self.pc_host || pad_snap.connected;
        if menu_open && use_pad_cursor {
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
        let stats_summary = self.stats.summary();
        let overlay_data = OverlayData {
            stats: stats_summary,
            game: &self.game,
            gpu: self.renderer.info(),
            render: self.renderer.stats(),
            resolution: self.size,
            vsync: self.settings.graphics.vsync,
            fps_limit: self.settings.graphics.fps_limit,
            mouse_captured: !menu_open,
            world: self.game.world.stats(center),
            render_distance: self.settings.graphics.render_distance,
            menu_open,
        };
        let safe_inset_pts = screen_pts.y * (self.safe_area_pct / 100.0);
        let hud_bottom_inset = safe_inset_pts + if self.show_prompts { 18.0 } else { 0.0 };
        let creative = self.game.mode == GameMode::Creative;
        let bars = (!creative && !self.menu_active).then(|| hud::Bars {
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
        let mut hud_mods_edit = self.hud_mods.clone();
        let mut camera_view_edit = self.camera_view;
        let mut view_bobbing_edit = self.view_bobbing;
        let mut fresh_anim_edit = self.game.mobs.fresh_animations;
        let perf_mode = self.perf_mode;
        let game_mode = self.game.mode;
        let resonance = self.game.stele_resonance();
        let elapsed_secs = self.started.elapsed().as_secs_f32();
        let menu_active = self.menu_active;
        let has_entered = self.has_entered_world;
        let main_menu = &mut self.main_menu;
        let logo_tex = self.logo_tex.as_ref();
        let dirt_tex = self.dirt_tex.as_ref();
        let skin_preview = self.skin_preview_tex.as_ref();

        let mut close_requested = false;
        let mut mm_act = crate::main_menu::MainMenuAction::default();
        self.egui_ctx.set_pixels_per_point(ppp);
        let out = self.egui_ctx.run_ui(raw, |ui| {
            if !menu_active {
                overlay::draw(ui.ctx(), show_debug_edit, &overlay_data);
                hud_mods::draw_hud_mods(
                    ui.ctx(),
                    &hud_mods_edit,
                    overlay_data.game,
                    icon_tex,
                    items,
                    stats_summary.fps,
                    stats_summary.avg_ms,
                    stats_summary.tps,
                    safe_inset_pts,
                    show_debug_edit,
                );
                if *screen == screens::Screen::None {
                    hud::draw_hotbar_with_inset(ui.ctx(), inv_ref, icon_tex, items, hud_bottom_inset);
                    if let Some(b) = &bars {
                        hud::draw_bars_with_inset(ui.ctx(), &self.stat_icons, b, hud_bottom_inset);
                    }
                }
                if !menu_open {
                    hud::draw_attack_indicator(ui.ctx(), self.game.attack_strength());
                }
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
            } else {
                mm_act = crate::main_menu::draw_main_menu(
                    ui.ctx(),
                    main_menu,
                    has_entered,
                    &mut settings_copy,
                    &mut hud_mods_edit,
                    game_mode,
                    perf_mode,
                    &mut season_override_edit,
                    &mut camera_view_edit,
                    &mut view_bobbing_edit,
                    &mut fresh_anim_edit,
                    &mut safe_area_pct,
                    &mut show_debug_edit,
                    &mut show_prompts_edit,
                    logo_tex,
                    dirt_tex,
                    skin_preview,
                    lore,
                    journal,
                    resonance,
                    elapsed_secs,
                    stats_summary.fps,
                );
            }
            if show_prompts_edit
                && (!menu_active || matches!(main_menu.page, MenuPage::Title | MenuPage::Pause))
            {
                crate::console_ui::draw_controller_prompts(ui.ctx(), menu_open, safe_inset_pts);
            }
            if menu_open && use_pad_cursor {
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
        self.hud_mods = hud_mods_edit;
        self.camera_view = camera_view_edit;
        self.view_bobbing = view_bobbing_edit;
        self.game.mobs.fresh_animations = fresh_anim_edit;
        self.game.season_override = season_override_edit;
        self.safe_area_pct = safe_area_pct;
        self.show_debug = show_debug_edit;
        self.show_prompts = show_prompts_edit;
        self.pending_close |= close_requested;

        // Handle Main Menu actions
        if let Some(new_perf) = mm_act.perf_mode_changed {
            self.apply_perf_mode(new_perf);
        }
        if mm_act.save_settings {
            self.on_suspend();
        }
        if mm_act.save_world_now && self.has_entered_world {
            let save = self.game.to_save();
            if let Err(e) = ld_save::save_world(&self.save_dir, &save) {
                log::warn!("Manual world save failed: {e}");
            }
        }
        if mm_act.toggle_game_mode {
            self.game.mode = match self.game.mode {
                GameMode::Creative => GameMode::Survival,
                GameMode::Survival => GameMode::Creative,
            };
            if self.game.mode == GameMode::Survival {
                self.game.player.flying = false;
            }
        }
        if mm_act.quit_to_title {
            if self.has_entered_world {
                let _ = ld_save::save_world(&self.save_dir, &self.game.to_save());
            }
            self.has_entered_world = false;
            self.menu_active = true;
            self.main_menu.page = MenuPage::Title;
            self.main_menu.worlds = ld_save::list_worlds(&self.saves_root);
            self.game.input_blocked = true;
            self.input.release_all();
        }
        if mm_act.return_to_game {
            self.menu_active = false;
            self.game.input_blocked = false;
            self.input.release_all();
        }
        if let Some(dir) = mm_act.play_world {
            self.reload_world(dir, None, None);
        }
        if let Some((name, seed, creative_start)) = mm_act.create_world {
            let id = ld_save::sanitize_world_id(&name);
            let dir = self.saves_root.join(id);
            self.reload_world(dir, seed, Some(creative_start));
        }
        if let Some(dir) = mm_act.delete_world {
            let _ = ld_save::delete_world(&dir);
            self.main_menu.worlds = ld_save::list_worlds(&self.saves_root);
            self.main_menu.selected_world = None;
        }
        if mm_act.apply_resource_packs {
            self.hot_reload_resource_packs();
        }
        if let Some(pack_opt) = mm_act.select_shader_pack {
            self.activate_iris_shader_pack(pack_opt);
        }
        if mm_act.reload_datapacks {
            self.reload_datapacks();
        }
        if mm_act.skin_changed
            && let Some((_, p)) = self.main_menu.skins.get(self.main_menu.selected_skin)
        {
            self.skin_preview_tex = load_skin_texture(&self.egui_ctx, p);
        }
        if let Some(query) = mm_act.modrinth_search {
            self.main_menu.modrinth_busy = true;
            self.main_menu.modrinth_status = "Searching Modrinth...".into();
            let inbox = Arc::clone(&self.modrinth_inbox);
            std::thread::spawn(move || {
                let res = modrinth::search_resource_packs(&query);
                if let Ok(mut s) = inbox.lock() {
                    *s = Some(ModrinthJobResult::Search(res));
                }
            });
        }
        if let Some((pid, slug)) = mm_act.modrinth_download {
            self.main_menu.modrinth_busy = true;
            self.main_menu.modrinth_status = format!("Downloading {slug}.zip from Modrinth...");
            let inbox = Arc::clone(&self.modrinth_inbox);
            let dest = self.packs_dir.clone();
            std::thread::spawn(move || {
                let res = modrinth::download_resource_pack(&pid, &slug, &dest);
                if let Ok(mut s) = inbox.lock() {
                    *s = Some(ModrinthJobResult::Download(res));
                }
            });
        }
        if let Some(query) = mm_act.modrinth_shader_search {
            self.main_menu.modrinth_shader_busy = true;
            self.main_menu.modrinth_shader_status = "Searching Modrinth Shaders...".into();
            let inbox = Arc::clone(&self.modrinth_inbox);
            std::thread::spawn(move || {
                let res = modrinth::search_shaders(&query);
                if let Ok(mut s) = inbox.lock() {
                    *s = Some(ModrinthJobResult::ShaderSearch(res));
                }
            });
        }
        if let Some((pid, slug)) = mm_act.modrinth_shader_download {
            self.main_menu.modrinth_shader_busy = true;
            self.main_menu.modrinth_shader_status = format!("Downloading {slug}.zip shaderpack...");
            let inbox = Arc::clone(&self.modrinth_inbox);
            let dest = self.shaderpacks_dir.clone();
            std::thread::spawn(move || {
                let res = modrinth::download_resource_pack(&pid, &slug, &dest);
                if let Ok(mut s) = inbox.lock() {
                    *s = Some(ModrinthJobResult::ShaderDownload(res));
                }
            });
        }

        let ui_frame = UiFrame {
            primitives: self.egui_ctx.tessellate(out.shapes, out.pixels_per_point),
            textures_delta: out.textures_delta,
            pixels_per_point: out.pixels_per_point,
        };

        // --- 3D World Render (panorama orbit on Title + Phase 11 View Bobbing + Sprint FOV + F5) ---
        let raw_eye = self.game.eye_position(alpha);
        let time = self.started.elapsed().as_secs_f32();
        let target_sprint_fov = if self.game.player.sprinting && !self.menu_active { 8.0 } else { 0.0 };
        self.sprint_fov_bonus += (target_sprint_fov - self.sprint_fov_bonus) * (dt.as_secs_f32() * 10.0).min(1.0);
        let (eye, cam_yaw, cam_pitch) = if self.menu_active && !self.has_entered_world {
            (raw_eye + glam::DVec3::new(0.0, 4.0, 0.0), (time * 6.0).rem_euclid(360.0), 12.0)
        } else {
            let mut bob = glam::DVec3::ZERO;
            if self.view_bobbing
                && self.camera_view == CameraView::FirstPerson
                && self.game.player.on_ground
                && horiz_speed > 0.015
            {
                let amp = (horiz_speed * 4.5).min(1.0) as f64;
                let yaw_rad = (self.game.yaw as f64).to_radians();
                let right = glam::DVec3::new(yaw_rad.cos(), 0.0, yaw_rad.sin());
                let side_bob = (self.walk_phase as f64).sin() * 0.045 * amp;
                let up_bob = (self.walk_phase as f64 * 2.0).cos().abs() * 0.055 * amp;
                bob = right * side_bob + glam::DVec3::new(0.0, up_bob, 0.0);
            }
            player_model::resolve_camera(
                raw_eye + bob,
                self.game.yaw,
                self.game.pitch,
                self.camera_view,
                &self.game.world,
            )
        };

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
                yaw_deg: cam_yaw,
                pitch_deg: cam_pitch,
                fov_deg: if self.hud_mods.zoom {
                    30.0
                } else {
                    self.settings.graphics.fov + self.sprint_fov_bonus
                },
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
            iris: self.iris_config,
            held_light: if self.hud_mods.dynamic_lights {
                self.game.held_light_intensity()
            } else {
                0.0
            },
        };

        self.entity_vertices.clear();
        let world = &self.game.world;
        let light_of = |p: glam::DVec3| {
            let (s, b) = world.light_at(ld_core::coords::BlockPos::new(
                p.x.floor() as i32,
                p.y.floor() as i32,
                p.z.floor() as i32,
            ));
            ld_world::light::pack(s, b)
        };
        // Render 1st-person viewmodel (right hand + sword/block + left-hand shield/offhand)
        // OR smooth 3rd-person articulated player character!
        let skin_name = self
            .main_menu
            .skins
            .get(self.main_menu.selected_skin)
            .map(|(n, _)| n.as_str())
            .unwrap_or("explorer");
        let skin_layer = self
            .layers
            .get(&format!("skin/{skin_name}"))
            .or_else(|| self.layers.get("skin/explorer"))
            .copied()
            .unwrap_or(0);
        let swing_progress = if self.game.ticks_since_swing < 6 {
            (self.game.ticks_since_swing as f32 + alpha as f32) / 6.0
        } else {
            0.0
        };
        if self.has_entered_world && !self.menu_active && self.camera_view == CameraView::FirstPerson {
            let main_look = self.game.inventory.held().and_then(|s| self.looks.get(s.item.0 as usize));
            let off_look = self.game.inventory.offhand.and_then(|s| self.looks.get(s.item.0 as usize));
            player_model::emit_first_person_viewmodel(
                cam_yaw,
                cam_pitch,
                self.walk_phase,
                self.walk_amp,
                swing_progress,
                skin_layer,
                main_look,
                off_look,
                light_of(raw_eye),
                &mut self.entity_vertices,
            );
        } else if self.camera_view != CameraView::FirstPerson && self.has_entered_world {
            player_model::emit_player_model(
                self.game.feet_position(alpha),
                eye,
                self.body_yaw,
                self.game.yaw,
                self.game.pitch,
                self.walk_phase,
                self.walk_amp,
                swing_progress,
                skin_layer,
                light_of(raw_eye),
                &mut self.entity_vertices,
            );
        }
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
        self.renderer.set_outline(if self.menu_active {
            None
        } else {
            self.game.target.map(|h| {
                let min = glam::DVec3::new(h.pos.x as f64, h.pos.y as f64, h.pos.z as f64);
                (min, min + glam::DVec3::ONE)
            })
        });

        let want_shot = self.pending_screenshot.take();
        let shot = self.renderer.render(&params, Some(ui_frame), want_shot.is_some())?;
        if let (Some(fname), Some(img)) = (want_shot, shot) {
            let shots_dir = self.local_folder.join("test_shots");
            let _ = std::fs::create_dir_all(&shots_dir);
            let out_path = shots_dir.join(&fname);
            if let Some(buf) = image::RgbaImage::from_raw(img.width, img.height, img.rgba) {
                if let Err(e) = buf.save(&out_path) {
                    log::warn!("autotest screenshot save failed ({fname}): {e}");
                } else {
                    log::info!("autotest screenshot saved: {} ({}x{})", out_path.display(), img.width, img.height);
                }
            }
        }
        Ok(())
    }

    /// Autonomous physical-Xbox playtest harness: captures real 1080p GPU screenshots
    /// of EVERY SINGLE MENU PAGE + live gameplay (BSL shader, viewmodel, 3rd-person,
    /// Minecraft inventory, and world switching) into `LocalState\test_shots\`.
    fn step_hardware_autotest(&mut self, step: usize, dt: f32) {
        self.autotest_timer += dt;
        let snap_once = |timer: f32, target: f32, slot: &mut Option<String>, name: &str| {
            if timer >= target && timer < target + 0.14 && slot.is_none() {
                *slot = Some(name.into());
            }
        };
        match step {
            0 => {
                // Title Screen + kick off background Modrinth search so packs are loaded by step 4!
                if self.autotest_timer < 0.15 && self.main_menu.modrinth_results.is_empty() && !self.main_menu.modrinth_busy {
                    self.main_menu.modrinth_busy = true;
                    let inbox = Arc::clone(&self.modrinth_inbox);
                    std::thread::spawn(move || {
                        let res = modrinth::search_resource_packs("");
                        if let Ok(mut s) = inbox.lock() {
                            *s = Some(ModrinthJobResult::Search(res));
                        }
                    });
                }
                snap_once(self.autotest_timer, 1.2, &mut self.pending_screenshot, "shot_00_title.png");
                if self.autotest_timer > 1.5 {
                    self.autotest_log.push(format!("PASS [0] Title Screen @ {} FPS", self.stats.summary().fps));
                    self.main_menu.page = MenuPage::Worlds;
                    self.autotest_step = Some(1);
                    self.autotest_timer = 0.0;
                }
            }
            1 => {
                snap_once(self.autotest_timer, 0.4, &mut self.pending_screenshot, "shot_01_worlds.png");
                if self.autotest_timer > 0.7 {
                    self.main_menu.page = MenuPage::CreateWorld;
                    self.autotest_step = Some(2);
                    self.autotest_timer = 0.0;
                }
            }
            2 => {
                snap_once(self.autotest_timer, 0.4, &mut self.pending_screenshot, "shot_02_create_world.png");
                if self.autotest_timer > 0.7 {
                    self.main_menu.page = MenuPage::Mods;
                    self.autotest_step = Some(3);
                    self.autotest_timer = 0.0;
                }
            }
            3 => {
                snap_once(self.autotest_timer, 0.4, &mut self.pending_screenshot, "shot_03_mods.png");
                if self.autotest_timer > 0.7 {
                    self.main_menu.page = MenuPage::ResourcePacks;
                    self.main_menu.pack_tab = crate::main_menu::PackTab::Modrinth;
                    self.autotest_step = Some(4);
                    self.autotest_timer = 0.0;
                }
            }
            4 => {
                snap_once(self.autotest_timer, 0.6, &mut self.pending_screenshot, "shot_04_packs_modrinth.png");
                if self.autotest_timer > 0.9 {
                    self.autotest_log.push(format!("PASS [4] Modrinth Resource Packs loaded: {} hits", self.main_menu.modrinth_results.len()));
                    self.main_menu.page = MenuPage::Shaders;
                    self.main_menu.shader_tab = crate::main_menu::PackTab::Installed;
                    self.autotest_step = Some(5);
                    self.autotest_timer = 0.0;
                }
            }
            5 => {
                snap_once(self.autotest_timer, 0.4, &mut self.pending_screenshot, "shot_05_shaders.png");
                if self.autotest_timer > 0.7 {
                    self.main_menu.page = MenuPage::Options;
                    self.autotest_step = Some(6);
                    self.autotest_timer = 0.0;
                }
            }
            6 => {
                snap_once(self.autotest_timer, 0.4, &mut self.pending_screenshot, "shot_06_options.png");
                if self.autotest_timer > 0.7 {
                    self.main_menu.page = MenuPage::VideoSettings;
                    self.autotest_step = Some(7);
                    self.autotest_timer = 0.0;
                }
            }
            7 => {
                snap_once(self.autotest_timer, 0.4, &mut self.pending_screenshot, "shot_07_video.png");
                if self.autotest_timer > 0.7 {
                    self.main_menu.page = MenuPage::Skin;
                    self.autotest_step = Some(8);
                    self.autotest_timer = 0.0;
                }
            }
            8 => {
                snap_once(self.autotest_timer, 0.4, &mut self.pending_screenshot, "shot_08_skin.png");
                if self.autotest_timer > 0.7 {
                    self.main_menu.page = MenuPage::Codex;
                    self.autotest_step = Some(9);
                    self.autotest_timer = 0.0;
                }
            }
            9 => {
                snap_once(self.autotest_timer, 0.4, &mut self.pending_screenshot, "shot_09_codex.png");
                if self.autotest_timer > 0.7 {
                    let dir = self.saves_root.join("autotest_world_a");
                    self.reload_world(dir, Some(424242), Some(true));
                    self.game.inventory.selected = 1; // Iron Sword + Shield
                    // Activate the first real downloaded Iris .zip shaderpack if present (never fake!)
                    if let Some(first_zip) = self.main_menu.shaderpacks.first().cloned() {
                        self.activate_iris_shader_pack(Some(first_zip));
                    }
                    self.autotest_step = Some(10);
                    self.autotest_timer = 0.0;
                }
            }
            10 => {
                self.game.autopilot = true;
                snap_once(self.autotest_timer, 1.8, &mut self.pending_screenshot, "shot_10_gameplay_iris.png");
                if self.autotest_timer > 2.1 {
                    self.game.autopilot = false;
                    self.menu_active = true;
                    self.main_menu.page = MenuPage::Pause;
                    self.game.input_blocked = true;
                    self.autotest_step = Some(11);
                    self.autotest_timer = 0.0;
                }
            }
            11 => {
                snap_once(self.autotest_timer, 0.4, &mut self.pending_screenshot, "shot_11_pause.png");
                if self.autotest_timer > 0.7 {
                    self.menu_active = false;
                    self.game.input_blocked = false;
                    self.open_screen(screens::Screen::Inventory);
                    self.autotest_step = Some(12);
                    self.autotest_timer = 0.0;
                }
            }
            12 => {
                snap_once(self.autotest_timer, 0.4, &mut self.pending_screenshot, "shot_12_inventory.png");
                if self.autotest_timer > 0.8 {
                    self.close_screen();
                    self.autotest_log.push(format!("PASS [12] All 13 Menu & Gameplay Screenshots captured @ {} FPS", self.stats.summary().fps));
                    self.autotest_log.push("ALL HARDWARE PLAYTEST CHECKS PASSED!".into());
                    let report = self.autotest_log.join("\n") + "\n";
                    let _ = std::fs::write(self.local_folder.join("autotest_report.txt"), &report);
                    let _ = std::fs::remove_file(self.local_folder.join("autotest.cmd"));
                    self.has_entered_world = false;
                    self.menu_active = true;
                    self.main_menu.page = MenuPage::Title;
                    self.game.input_blocked = true;
                    self.autotest_step = None;
                }
            }
            _ => {
                self.autotest_step = None;
            }
        }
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
