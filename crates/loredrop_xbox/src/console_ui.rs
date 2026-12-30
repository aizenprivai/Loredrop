//! Xbox console-native UI: Pause & Settings menu (live 120 FPS / VSync,
//! render distance, FOV, look sensitivity, TV safe area) and TV-safe button prompts.

use egui::{Align2, Color32, FontId, Pos2, Stroke, Vec2};
use ld_config::Settings;
use ld_game::season::Season;
use loredrop::game::GameMode;
use loredrop::hud_mods::HudMods;

/// Target frame-pacing mode selectable live from the Xbox Pause Menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerfMode {
    /// VSync enabled (60 Hz or 120 Hz depending on TV HDMI mode).
    Vsync,
    /// Uncapped swapchain (`AutoNoVsync`) paced to 120 FPS for smooth 120 Hz play.
    Fps120,
    /// Uncapped frame rate (no VSync, no FPS cap).
    Uncapped,
}

impl PerfMode {
    pub fn label(self) -> &'static str {
        match self {
            PerfMode::Vsync => "VSync (TV Refresh)",
            PerfMode::Fps120 => "120 FPS",
            PerfMode::Uncapped => "Uncapped",
        }
    }

    pub fn from_settings(vsync: bool, fps_limit: u32) -> Self {
        if vsync {
            PerfMode::Vsync
        } else if fps_limit == 120 {
            PerfMode::Fps120
        } else {
            PerfMode::Uncapped
        }
    }
}

/// Active tab inside the Xbox Console Pause Menu.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PauseTab {
    #[default]
    Settings,
    Mods,
}

/// Actions returned from the Xbox Pause & Settings menu.
#[allow(dead_code)]
#[derive(Debug, Default)]
pub struct PauseMenuResult {
    pub resume: bool,
    pub toggle_mode: bool,
    pub save_settings: bool,
    pub save_world: bool,
    pub perf_mode_changed: Option<PerfMode>,
}

/// Draws the centered Xbox Pause & Settings / Mod Loader menu.
#[allow(dead_code, clippy::too_many_arguments)]
pub fn draw_pause_menu(
    ctx: &egui::Context,
    tab: &mut PauseTab,
    settings: &mut Settings,
    hud_mods: &mut HudMods,
    mode: GameMode,
    perf_mode: PerfMode,
    season_override: &mut Option<Season>,
    safe_area_pct: &mut f32,
    show_debug: &mut bool,
    show_prompts: &mut bool,
    fps_now: u32,
    pack_count: usize,
) -> PauseMenuResult {
    let mut res = PauseMenuResult::default();
    let screen = ctx.content_rect();
    // Dim backdrop so the menu is crisp from the couch.
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("pause_dim"))).rect_filled(
        screen,
        0.0,
        Color32::from_black_alpha(150),
    );

    egui::Area::new(egui::Id::unique("xbox_pause_menu"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(24, 28, 38, 245))
                .stroke(Stroke::new(2.0, Color32::from_rgb(100, 120, 150)))
                .inner_margin(18.0)
                .corner_radius(8.0)
                .show(ui, |ui| {
                    ui.set_min_width(380.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("LOREDROP — XBOX SERIES S")
                                .size(20.0)
                                .strong()
                                .color(Color32::from_rgb(245, 220, 110)),
                        );
                        ui.label(
                            egui::RichText::new(format!("Live: {fps_now} FPS  ·  {}", perf_mode.label()))
                                .size(13.0)
                                .color(Color32::from_gray(190)),
                        );
                    });
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Primary Resume button + Tab Switcher
                    if ui
                        .add_sized(
                            [390.0, 34.0],
                            egui::Button::new(
                                egui::RichText::new("Resume Game  [B / Menu]").size(15.0).strong(),
                            ),
                        )
                        .clicked()
                    {
                        res.resume = true;
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.selectable_label(*tab == PauseTab::Settings, "Settings & World").clicked() {
                            *tab = PauseTab::Settings;
                        }
                        if ui.selectable_label(*tab == PauseTab::Mods, "Mod Loader & HUD Modules").clicked() {
                            *tab = PauseTab::Mods;
                        }
                    });
                    ui.separator();
                    ui.add_space(6.0);

                    if *tab == PauseTab::Mods {
                        ui.label(
                            egui::RichText::new("Modular Client HUD & Optional Mods (toggle live)")
                                .size(13.5)
                                .color(Color32::from_rgb(170, 210, 255)),
                        );
                        ui.add_space(4.0);
                        ui.checkbox(&mut hud_mods.armor_hud, "Armor HUD (equipped gear + durability %)");
                        ui.checkbox(&mut hud_mods.fps_pill, "FPS / Frame Time / TPS Pill");
                        ui.checkbox(&mut hud_mods.coords_pill, "Coordinates (XYZ) Pill");
                        ui.checkbox(&mut hud_mods.clock_pill, "Day / Clock / Season Pill");
                        ui.checkbox(&mut hud_mods.target_block_hud, "Target Block Info HUD (WAILA)");
                        ui.add_space(4.0);
                        ui.checkbox(&mut hud_mods.fullbright, "Fullbright (Night-Vision Gamma Boost)");
                        ui.checkbox(&mut hud_mods.zoom, "OptiFine-Style Zoom (30° FOV)");
                        ui.add_space(8.0);
                        ui.separator();
                        ui.label(
                            egui::RichText::new(format!(
                                "Minecraft Texture Packs loaded: {pack_count}  (drop packs in LocalState\\resourcepacks\\)"
                            ))
                            .size(12.0)
                            .color(Color32::from_gray(185)),
                        );
                    } else {

                    // Performance Mode selector (60 VSync / 120 FPS / Uncapped)
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Frame Rate:").size(14.0));
                        for candidate in [PerfMode::Fps120, PerfMode::Vsync, PerfMode::Uncapped] {
                            let selected = perf_mode == candidate;
                            if ui.selectable_label(selected, candidate.label()).clicked() && !selected {
                                res.perf_mode_changed = Some(candidate);
                            }
                        }
                    });

                    // Game Mode toggle
                    ui.horizontal(|ui| {
                        let mode_name = match mode {
                            GameMode::Survival => "Survival",
                            GameMode::Creative => "Creative",
                        };
                        ui.label(egui::RichText::new(format!("Game Mode: {mode_name}")).size(14.0));
                        if ui.button("Switch Creative / Survival").clicked() {
                            res.toggle_mode = true;
                        }
                    });

                    // Season selector (Phase 8 Part 6)
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Season:").size(14.0));
                        if ui.selectable_label(season_override.is_none(), "Auto").clicked() {
                            *season_override = None;
                        }
                        for s in Season::ALL {
                            if ui.selectable_label(*season_override == Some(s), s.display_name()).clicked() {
                                *season_override = Some(s);
                            }
                        }
                    });

                    ui.add_space(6.0);
                    // Live Sliders
                    let mut rd = settings.graphics.render_distance;
                    if ui.add(egui::Slider::new(&mut rd, 4..=16).text("Render Distance")).changed() {
                        settings.graphics.render_distance = rd;
                    }

                    let mut fov = settings.graphics.fov;
                    if ui.add(egui::Slider::new(&mut fov, 60.0..=110.0).text("FOV")).changed() {
                        settings.graphics.fov = fov;
                    }

                    let mut sens = settings.controls.mouse_sensitivity;
                    if ui
                        .add(egui::Slider::new(&mut sens, 25..=250).suffix("%").text("Look Sensitivity"))
                        .changed()
                    {
                        settings.controls.mouse_sensitivity = sens;
                    }

                    ui.add(egui::Slider::new(safe_area_pct, 0.0..=8.0).suffix("%").text("TV Safe Area"));

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.checkbox(show_debug, "Debug Overlay (F3)");
                        ui.checkbox(show_prompts, "Controller Prompts");
                    });

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.add_sized([190.0, 30.0], egui::Button::new("Save World Now")).clicked() {
                            res.save_world = true;
                        }
                        if ui.add_sized([190.0, 30.0], egui::Button::new("Save Settings")).clicked() {
                            res.save_settings = true;
                        }
                    });
                    }
                });
        });

    res
}

/// Draws a subtle TV-safe controller hint strip along the bottom edge.
pub fn draw_controller_prompts(ctx: &egui::Context, menu_open: bool, safe_inset_pts: f32) {
    let painter =
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("xbox_prompts")));
    let screen = ctx.content_rect();
    let y = screen.bottom() - safe_inset_pts - 4.0;
    let text = if menu_open {
        "[L-Stick/D-Pad] Move Cursor   [A] Click   [X] Right-Click   [R-Stick] Scroll   [B / Menu] Close"
    } else {
        "[A] Jump   [B] Sneak   [RT] Break   [LT] Place   [LB/RB] Hotbar   [Y] Inventory   [Menu] Pause"
    };
    let font = FontId::proportional(11.5);
    let pos = Pos2::new(screen.center().x, y);
    painter.text(
        pos + Vec2::new(1.0, 1.0),
        Align2::CENTER_BOTTOM,
        text,
        font.clone(),
        Color32::from_black_alpha(200),
    );
    painter.text(pos, Align2::CENTER_BOTTOM, text, font, Color32::from_rgba_unmultiplied(235, 235, 240, 210));
}
