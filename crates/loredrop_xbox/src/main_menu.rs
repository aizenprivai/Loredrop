//! Authentic Minecraft Java Edition-style UI for Loredrop Xbox Edition (v1.0.1):
//! - Title Screen with 3D stone "LOREDROP — XBOX EDITION" logo & pulsing splash text
//! - In-Game "Game Menu" Pause Screen with "Save and Quit to Title"
//! - Singleplayer World Selector & Creator
//! - Dedicated Mods Screen
//! - Full-List Two-Column Resource Pack Stacker (with `pack.png` icons) + Modrinth Browser
//! - Skin Dressing Room (64x64 preview + F5 camera toggle)
//! - Lore Codex (Chronicle of the Hollow & Stele Resonance blessings)
//! - Options Screen

use crate::console_ui::PerfMode;
use crate::modrinth::ModrinthPack;
use crate::player_model::CameraView;
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Vec2};
use ld_assets::{Lore, ResourcePackInfo};
use ld_config::Settings;
use ld_game::season::Season;
use ld_save::WorldSummary;
use loredrop::game::{GameMode, SteleResonance};
use loredrop::hud_mods::HudMods;
use std::collections::HashMap;
use std::path::PathBuf;

/// Current display version string (bumped on every addition or fix).
pub const VERSION_STR: &str = env!("CARGO_PKG_VERSION");

const SPLASHES: &[&str] = &[
    "Now in 120 FPS!",
    "The Hollow Remembers!",
    "18 Ancient Steles!",
    "Modrinth Powered!",
    "Xbox Series S Native!",
    "Chronicle of the Sunken Loom!",
    "Follow the Old Roads!",
];

/// Which top-level Main Menu / Pause / Sub-screen is currently displayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuPage {
    #[default]
    Title,
    Pause,
    Worlds,
    Mods,
    ResourcePacks,
    Skin,
    Codex,
    Options,
}

/// Active tab inside the Resource Packs screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PackTab {
    #[default]
    Installed,
    Modrinth,
}

/// Persistent UI state for the Main Menu, Pause Menu, Resource Pack Stacker,
/// Modrinth Browser, Lore Codex, and Skin Dressing Room.
pub struct MainMenuState {
    pub page: MenuPage,
    pub pack_tab: PackTab,
    pub worlds: Vec<WorldSummary>,
    pub selected_world: Option<usize>,
    pub new_world_name: String,
    pub new_world_seed: String,
    pub new_world_creative: bool,
    /// All packs discovered in `LocalState\resourcepacks\`.
    pub available_packs: Vec<ResourcePackInfo>,
    /// Ordered stack of selected pack paths (index 0 = TOP / highest priority in UI).
    pub selected_packs: Vec<PathBuf>,
    /// Cached `pack.png` textures keyed by pack path.
    pub pack_icons: HashMap<PathBuf, TextureHandle>,
    /// Modrinth search query & results.
    pub modrinth_query: String,
    pub modrinth_results: Vec<ModrinthPack>,
    pub modrinth_status: String,
    pub modrinth_busy: bool,
    /// Discovered 64x64 player skins `(name, path)`.
    pub skins: Vec<(String, PathBuf)>,
    pub selected_skin: usize,
    /// Preview rotation angle (degrees, 0 = front, 180 = back).
    pub skin_preview_yaw: f32,
}

impl Default for MainMenuState {
    fn default() -> Self {
        Self {
            page: MenuPage::Title,
            pack_tab: PackTab::Installed,
            worlds: Vec::new(),
            selected_world: None,
            new_world_name: "New World".into(),
            new_world_seed: String::new(),
            new_world_creative: false,
            available_packs: Vec::new(),
            selected_packs: Vec::new(),
            pack_icons: HashMap::new(),
            modrinth_query: String::new(),
            modrinth_results: Vec::new(),
            modrinth_status: "Search Modrinth or pick a category below to browse packs!".into(),
            modrinth_busy: false,
            skins: Vec::new(),
            selected_skin: 0,
            skin_preview_yaw: 0.0,
        }
    }
}

/// Actions emitted by the menu UI for `XboxApp` to execute.
#[derive(Debug, Default)]
pub struct MainMenuAction {
    pub play_world: Option<PathBuf>,
    pub create_world: Option<(String, Option<u64>, bool)>,
    pub delete_world: Option<PathBuf>,
    pub apply_resource_packs: bool,
    pub modrinth_search: Option<String>,
    pub modrinth_download: Option<(String, String)>,
    pub skin_changed: bool,
    pub perf_mode_changed: Option<PerfMode>,
    pub save_settings: bool,
    pub save_world_now: bool,
    pub return_to_game: bool,
    pub quit_to_title: bool,
    pub toggle_game_mode: bool,
}

// ---------------------------------------------------------------------------
// Authentic Minecraft Java Edition Drawing Primitives
// ---------------------------------------------------------------------------

/// Draws white text with classic Minecraft 2px dark drop shadow.
fn draw_mc_text(painter: &egui::Painter, pos: Pos2, align: Align2, text: &str, size: f32, color: Color32) {
    let font = FontId::proportional(size);
    let shadow = Color32::from_rgb(38, 38, 38);
    painter.text(pos + Vec2::new(1.5, 1.5), align, text, font.clone(), shadow);
    painter.text(pos, align, text, font, color);
}

/// Draws a classic Minecraft Java Edition beveled stone-gray button.
fn mc_button(ui: &mut egui::Ui, label: &str, width: f32, height: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hovered = resp.hovered() || resp.has_focus();
        let active = resp.is_pointer_button_down_on();

        let (face, hi, lo, border, text_col) = if active {
            (
                Color32::from_rgb(92, 102, 145),
                Color32::from_rgb(64, 70, 100),
                Color32::from_rgb(142, 152, 198),
                Color32::WHITE,
                Color32::from_rgb(255, 255, 160),
            )
        } else if hovered {
            (
                Color32::from_rgb(122, 134, 186),
                Color32::from_rgb(174, 186, 236),
                Color32::from_rgb(76, 84, 122),
                Color32::WHITE,
                Color32::from_rgb(255, 255, 160),
            )
        } else {
            (
                Color32::from_rgb(112, 112, 112),
                Color32::from_rgb(168, 168, 168),
                Color32::from_rgb(64, 64, 64),
                Color32::BLACK,
                Color32::WHITE,
            )
        };

        // 1) Outer 2px border
        p.rect_filled(rect, 0.0, border);
        let inner = rect.shrink(1.5);
        // 2) Main stone face
        p.rect_filled(inner, 0.0, face);
        // 3) Subtle stone-grain horizontal shading bands
        let band_h = (inner.height() / 4.0).max(2.0);
        p.rect_filled(
            Rect::from_min_size(inner.min + Vec2::new(0.0, band_h), Vec2::new(inner.width(), band_h)),
            0.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, 10),
        );
        p.rect_filled(
            Rect::from_min_size(inner.min + Vec2::new(0.0, band_h * 3.0), Vec2::new(inner.width(), band_h)),
            0.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, 18),
        );
        // 4) Top & left highlight bevel
        p.line_segment([inner.left_top(), inner.right_top()], Stroke::new(2.0, hi));
        p.line_segment([inner.left_top(), inner.left_bottom()], Stroke::new(2.0, hi));
        // 5) Bottom & right dark shadow bevel
        p.line_segment([inner.left_bottom(), inner.right_bottom()], Stroke::new(2.0, lo));
        p.line_segment([inner.right_top(), inner.right_bottom()], Stroke::new(2.0, lo));

        // 6) Centered text with drop shadow
        draw_mc_text(p, rect.center(), Align2::CENTER_CENTER, label, 15.0, text_col);
    }
    resp
}

/// Draws a classic Minecraft dark-stone sub-screen backdrop (header/list/footer feel).
fn draw_dirt_backdrop(ctx: &egui::Context, screen: Rect, dark_alpha: u8) {
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("mc_bg")));
    p.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(16, 14, 14, dark_alpha));
}

fn subscreen_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(26, 24, 24, 238))
        .stroke(Stroke::new(2.0, Color32::from_rgb(88, 86, 84)))
        .inner_margin(16.0)
        .corner_radius(0.0)
}

/// Ensures `pack.png` textures are uploaded to egui for every discovered pack.
pub fn ensure_pack_icons(ctx: &egui::Context, st: &mut MainMenuState) {
    for pack in &st.available_packs {
        if !st.pack_icons.contains_key(&pack.path)
            && let Some(bytes) = &pack.icon_png
            && let Ok(img) = image::load_from_memory(bytes)
        {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let ci = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            let tex = ctx.load_texture(
                format!("pack_icon_{}", pack.name),
                ci,
                egui::TextureOptions::NEAREST,
            );
            st.pack_icons.insert(pack.path.clone(), tex);
        }
    }
}

/// Draws the full Minecraft-style Main Menu, Pause Screen, or any sub-page.
#[allow(clippy::too_many_arguments)]
pub fn draw_main_menu(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    in_game_overlay: bool,
    settings: &mut Settings,
    hud_mods: &mut HudMods,
    mode: GameMode,
    perf_mode: PerfMode,
    season_override: &mut Option<Season>,
    camera_view: &mut CameraView,
    safe_area_pct: &mut f32,
    show_debug: &mut bool,
    show_prompts: &mut bool,
    logo_tex: Option<&TextureHandle>,
    skin_preview_tex: Option<&TextureHandle>,
    lore: &Lore,
    journal: &[(String, usize)],
    resonance: SteleResonance,
    elapsed_secs: f32,
    fps_now: u32,
) -> MainMenuAction {
    ensure_pack_icons(ctx, st);
    let mut act = MainMenuAction::default();
    let screen = ctx.content_rect();

    match st.page {
        MenuPage::Title => draw_title(ctx, st, logo_tex, elapsed_secs, &mut act),
        MenuPage::Pause => {
            draw_dirt_backdrop(ctx, screen, 145);
            draw_pause(ctx, st, mode, resonance, fps_now, &mut act);
        }
        MenuPage::Worlds => {
            draw_dirt_backdrop(ctx, screen, 185);
            draw_worlds(ctx, st, in_game_overlay, &mut act);
        }
        MenuPage::Mods => {
            draw_dirt_backdrop(ctx, screen, 185);
            draw_mods(ctx, st, in_game_overlay, hud_mods);
        }
        MenuPage::ResourcePacks => {
            draw_dirt_backdrop(ctx, screen, 195);
            draw_resource_packs(ctx, st, in_game_overlay, &mut act);
        }
        MenuPage::Skin => {
            draw_dirt_backdrop(ctx, screen, 185);
            draw_skin(ctx, st, in_game_overlay, camera_view, skin_preview_tex, &mut act);
        }
        MenuPage::Codex => {
            draw_dirt_backdrop(ctx, screen, 200);
            draw_codex(ctx, st, in_game_overlay, lore, journal, resonance);
        }
        MenuPage::Options => {
            draw_dirt_backdrop(ctx, screen, 185);
            draw_options(
                ctx,
                st,
                in_game_overlay,
                settings,
                perf_mode,
                season_override,
                safe_area_pct,
                show_debug,
                show_prompts,
                fps_now,
                &mut act,
            );
        }
    }

    act
}

// ---------------------------------------------------------------------------
// 1. EXACT MINECRAFT JAVA EDITION TITLE SCREEN
// ---------------------------------------------------------------------------

fn draw_title(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    logo_tex: Option<&TextureHandle>,
    elapsed_secs: f32,
    act: &mut MainMenuAction,
) {
    let screen = ctx.content_rect();
    let bg_painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("title_scrim")));
    // Very subtle top/bottom vignette so the live 3D world shines right behind the buttons!
    bg_painter.rect_filled(screen, 0.0, Color32::from_black_alpha(38));

    // Bottom-left & bottom-right Minecraft-style footers
    let fg = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("title_footer")));
    draw_mc_text(
        &fg,
        Pos2::new(screen.left() + 14.0, screen.bottom() - 12.0),
        Align2::LEFT_BOTTOM,
        &format!("Loredrop {VERSION_STR} (Xbox Edition)"),
        13.5,
        Color32::WHITE,
    );
    draw_mc_text(
        &fg,
        Pos2::new(screen.right() - 14.0, screen.bottom() - 12.0),
        Align2::RIGHT_BOTTOM,
        "Chronicle of the Hollow · Xbox Series S",
        13.5,
        Color32::WHITE,
    );

    // Centered Title Logo + Exact Minecraft Button Stack (NO ugly box behind it!)
    egui::Area::new(egui::Id::unique("mc_title_stack"))
        .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, -8.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                // Logo (Nano Banana 3D stone "LOREDROP — XBOX EDITION")
                let logo_w = (screen.width() * 0.50).clamp(320.0, 480.0);
                let logo_rect = if let Some(tex) = logo_tex {
                    let sz = tex.size_vec2();
                    let h = logo_w * (sz.y / sz.x.max(1.0));
                    let (r, _) = ui.allocate_exact_size(Vec2::new(logo_w, h), Sense::hover());
                    ui.painter().image(
                        tex.id(),
                        r,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    r
                } else {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(logo_w, 86.0), Sense::hover());
                    draw_mc_text(ui.painter(), r.center() - Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, "LOREDROP", 46.0, Color32::from_gray(225));
                    draw_mc_text(ui.painter(), r.center() + Vec2::new(0.0, 24.0), Align2::CENTER_CENTER, "XBOX EDITION", 18.0, Color32::WHITE);
                    r
                };

                // Pulsing yellow Minecraft splash text tucked near the bottom-right of the logo!
                let splash_idx = ((elapsed_secs / 12.0) as usize) % SPLASHES.len();
                let pulse = 1.0 + (elapsed_secs * 5.0).sin().abs() * 0.10;
                draw_mc_text(
                    ui.painter(),
                    Pos2::new(logo_rect.right() - 18.0, logo_rect.bottom() - 8.0),
                    Align2::RIGHT_CENTER,
                    SPLASHES[splash_idx],
                    15.5 * pulse,
                    Color32::from_rgb(255, 255, 0),
                );

                ui.add_space(22.0);

                // Exact Minecraft Java Edition main button column:
                let bw = 310.0;
                let bh = 32.0;

                if mc_button(ui, "Singleplayer", bw, bh).clicked() {
                    st.page = MenuPage::Worlds;
                }
                ui.add_space(6.0);
                if mc_button(ui, "Mods", bw, bh).clicked() {
                    st.page = MenuPage::Mods;
                }
                ui.add_space(6.0);
                if mc_button(ui, "Resource Packs & Modrinth", bw, bh).clicked() {
                    st.pack_tab = PackTab::Installed;
                    st.page = MenuPage::ResourcePacks;
                }

                ui.add_space(10.0);

                // Row of 3 centered square icon buttons (matching the screenshot!)
                ui.allocate_ui(Vec2::new(136.0, 34.0), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if mc_button(ui, "Skin", 40.0, 32.0).on_hover_text("Skin Dressing Room").clicked() {
                            st.page = MenuPage::Skin;
                        }
                        if mc_button(ui, "Web", 40.0, 32.0).on_hover_text("Browse Modrinth").clicked() {
                            st.pack_tab = PackTab::Modrinth;
                            st.page = MenuPage::ResourcePacks;
                            if st.modrinth_results.is_empty() && !st.modrinth_busy {
                                act.modrinth_search = Some(String::new());
                            }
                        }
                        if mc_button(ui, "Lore", 40.0, 32.0).on_hover_text("Chronicle of the Hollow (Lore Codex)").clicked() {
                            st.page = MenuPage::Codex;
                        }
                    });
                });

                ui.add_space(10.0);

                // Bottom split row: [ Options... ] [ Quick Play ]
                ui.allocate_ui(Vec2::new(bw, bh), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let half = (bw - 8.0) * 0.5;
                        if mc_button(ui, "Options...", half, bh).clicked() {
                            st.page = MenuPage::Options;
                        }
                        if mc_button(ui, "Quick Play", half, bh).clicked() {
                            if let Some(w) = st.worlds.first() {
                                act.play_world = Some(w.dir.clone());
                            } else {
                                act.create_world = Some(("Loredrop World".into(), None, false));
                            }
                        }
                    });
                });
            });
        });
}

// ---------------------------------------------------------------------------
// 2. EXACT MINECRAFT JAVA EDITION PAUSE SCREEN ("Game Menu")
// ---------------------------------------------------------------------------

fn draw_pause(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    mode: GameMode,
    resonance: SteleResonance,
    fps_now: u32,
    act: &mut MainMenuAction,
) {
    let screen = ctx.content_rect();
    let fg = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("pause_footer")));
    draw_mc_text(
        &fg,
        Pos2::new(screen.left() + 14.0, screen.bottom() - 12.0),
        Align2::LEFT_BOTTOM,
        &format!("Loredrop {VERSION_STR} · {fps_now} FPS · {}", resonance.title),
        13.0,
        Color32::from_gray(220),
    );

    egui::Area::new(egui::Id::unique("mc_pause_stack"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                let (tr, _) = ui.allocate_exact_size(Vec2::new(320.0, 32.0), Sense::hover());
                draw_mc_text(ui.painter(), tr.center(), Align2::CENTER_CENTER, "Game Menu", 20.0, Color32::WHITE);
                ui.add_space(12.0);

                let bw = 320.0;
                let bh = 32.0;
                let half = (bw - 8.0) * 0.5;

                if mc_button(ui, "Back to Game", bw, bh).clicked() {
                    act.return_to_game = true;
                }
                ui.add_space(8.0);

                ui.allocate_ui(Vec2::new(bw, bh), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if mc_button(ui, &format!("Lore Codex ({}/{})", resonance.discovered, resonance.total), half, bh).clicked() {
                            st.page = MenuPage::Codex;
                        }
                        if mc_button(ui, "Mods", half, bh).clicked() {
                            st.page = MenuPage::Mods;
                        }
                    });
                });
                ui.add_space(6.0);

                ui.allocate_ui(Vec2::new(bw, bh), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if mc_button(ui, "Resource Packs...", half, bh).clicked() {
                            st.pack_tab = PackTab::Installed;
                            st.page = MenuPage::ResourcePacks;
                        }
                        if mc_button(ui, "Skin & Camera", half, bh).clicked() {
                            st.page = MenuPage::Skin;
                        }
                    });
                });
                ui.add_space(6.0);

                ui.allocate_ui(Vec2::new(bw, bh), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if mc_button(ui, "Options...", half, bh).clicked() {
                            st.page = MenuPage::Options;
                        }
                        let mode_lbl = match mode {
                            GameMode::Survival => "Mode: Survival",
                            GameMode::Creative => "Mode: Creative",
                        };
                        if mc_button(ui, mode_lbl, half, bh).clicked() {
                            act.toggle_game_mode = true;
                        }
                    });
                });
                ui.add_space(6.0);

                if mc_button(ui, "Save World", bw, bh).clicked() {
                    act.save_world_now = true;
                }
                ui.add_space(8.0);

                if mc_button(ui, "Save and Quit to Title", bw, bh).clicked() {
                    act.quit_to_title = true;
                }
            });
        });
}

// ---------------------------------------------------------------------------
// 3. SINGLEPLAYER WORLDS SCREEN
// ---------------------------------------------------------------------------

fn draw_worlds(ctx: &egui::Context, st: &mut MainMenuState, in_game: bool, act: &mut MainMenuAction) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    egui::Area::new(egui::Id::unique("mm_worlds"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            subscreen_frame().show(ui, |ui| {
                ui.set_min_width(600.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Select World").size(20.0).strong().color(Color32::WHITE));
                });
                ui.add_space(8.0);
                ui.separator();

                ui.columns(2, |cols| {
                    cols[0].label(RichText::new("Saved Worlds").strong().color(Color32::from_gray(220)));
                    egui::ScrollArea::vertical().id_salt("worlds_list").max_height(250.0).show(
                        &mut cols[0],
                        |ui| {
                            if st.worlds.is_empty() {
                                ui.label(
                                    RichText::new("No saved worlds yet.\nCreate one on the right!")
                                        .color(Color32::from_gray(170)),
                                );
                            }
                            for (idx, w) in st.worlds.iter().enumerate() {
                                let selected = st.selected_world == Some(idx);
                                let fill = if selected {
                                    Color32::from_rgb(54, 62, 86)
                                } else {
                                    Color32::from_rgb(36, 34, 34)
                                };
                                egui::Frame::new()
                                    .fill(fill)
                                    .stroke(Stroke::new(
                                        if selected { 2.0 } else { 1.0 },
                                        if selected { Color32::WHITE } else { Color32::from_gray(72) },
                                    ))
                                    .inner_margin(8.0)
                                    .show(ui, |ui| {
                                        ui.set_min_width(250.0);
                                        if ui
                                            .selectable_label(
                                                selected,
                                                RichText::new(&w.id).size(15.0).strong().color(Color32::WHITE),
                                            )
                                            .clicked()
                                        {
                                            st.selected_world = Some(idx);
                                        }
                                        let day = w.time_ticks / 24_000 + 1;
                                        ui.label(
                                            RichText::new(format!("Day {day} · Seed {}", w.seed as i64))
                                                .size(11.5)
                                                .color(Color32::from_gray(175)),
                                        );
                                    });
                                ui.add_space(4.0);
                            }
                        },
                    );
                    cols[0].add_space(6.0);
                    if let Some(idx) = st.selected_world
                        && let Some(w) = st.worlds.get(idx)
                    {
                        let dir = w.dir.clone();
                        cols[0].horizontal(|ui| {
                            if mc_button(ui, "Play Selected World", 170.0, 30.0).clicked() {
                                act.play_world = Some(dir.clone());
                            }
                            if mc_button(ui, "Delete", 84.0, 30.0).clicked() {
                                act.delete_world = Some(dir);
                            }
                        });
                    }

                    cols[1].label(RichText::new("Create New World").strong().color(Color32::from_rgb(255, 232, 130)));
                    cols[1].add_space(6.0);
                    cols[1].horizontal(|ui| {
                        ui.label("World Name:");
                        ui.text_edit_singleline(&mut st.new_world_name);
                    });
                    cols[1].horizontal(|ui| {
                        ui.label("Seed (opt): ");
                        ui.text_edit_singleline(&mut st.new_world_seed);
                    });
                    cols[1].checkbox(&mut st.new_world_creative, "Creative Mode (unlimited blocks & flight)");
                    cols[1].add_space(10.0);
                    if mc_button(&mut cols[1], "Create New World", 250.0, 32.0).clicked() {
                        let seed = st.new_world_seed.trim().parse::<i64>().ok().map(|s| s as u64);
                        act.create_world = Some((st.new_world_name.clone(), seed, st.new_world_creative));
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.vertical_centered(|ui| {
                    if mc_button(ui, "Cancel", 200.0, 30.0).clicked() {
                        st.page = back_page;
                    }
                });
            });
        });
}

// ---------------------------------------------------------------------------
// 4. DEDICATED MODS SCREEN
// ---------------------------------------------------------------------------

fn draw_mods(ctx: &egui::Context, st: &mut MainMenuState, in_game: bool, hud_mods: &mut HudMods) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    egui::Area::new(egui::Id::unique("mm_mods"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            subscreen_frame().show(ui, |ui| {
                ui.set_min_width(480.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Mods — Loredrop Client Modules").size(20.0).strong().color(Color32::WHITE));
                    ui.label(
                        RichText::new("Toggle modular HUD & client enhancements live")
                            .size(12.5)
                            .color(Color32::from_gray(180)),
                    );
                });
                ui.add_space(8.0);
                ui.separator();

                let entries: [(&str, &str, &mut bool); 7] = [
                    ("Armor HUD", "Equipped helmet/chest/legs/boots with durability %", &mut hud_mods.armor_hud),
                    ("FPS & TPS Counter", "Live 120 FPS frame rate, frame time, and 20 TPS pill", &mut hud_mods.fps_pill),
                    ("Coordinates Pill", "Clean XYZ player position display on HUD", &mut hud_mods.coords_pill),
                    ("Clock & Season Pill", "Day count, clock, and current world season", &mut hud_mods.clock_pill),
                    ("WAILA Target Block", "Shows the name of the block under your crosshair", &mut hud_mods.target_block_hud),
                    ("Fullbright", "Gamma boost for crystal-clear cave exploration", &mut hud_mods.fullbright),
                    ("OptiFine Zoom", "Tightens FOV to 30° for distant scouting", &mut hud_mods.zoom),
                ];

                for (name, desc, flag) in entries {
                    ui.horizontal(|ui| {
                        ui.checkbox(flag, RichText::new(name).size(14.5).strong().color(Color32::WHITE));
                        ui.label(RichText::new(format!("— {desc}")).size(12.0).color(Color32::from_gray(175)));
                    });
                    ui.add_space(3.0);
                }

                ui.add_space(10.0);
                ui.separator();
                ui.vertical_centered(|ui| {
                    if mc_button(ui, "Done", 200.0, 30.0).clicked() {
                        st.page = back_page;
                    }
                });
            });
        });
}

// ---------------------------------------------------------------------------
// 5. FULL-LIST MINECRAFT RESOURCE PACK STACKER + MODRINTH BROWSER
// ---------------------------------------------------------------------------

fn draw_resource_packs(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    in_game: bool,
    act: &mut MainMenuAction,
) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    egui::Area::new(egui::Id::unique("mm_packs"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            subscreen_frame().show(ui, |ui| {
                ui.set_min_width(680.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Select Resource Packs").size(20.0).strong().color(Color32::WHITE));
                    ui.label(
                        RichText::new("Supports .zip & folder Minecraft packs — blocks, items, icons, grass overlays & mobs")
                            .size(12.0)
                            .color(Color32::from_gray(185)),
                    );
                });
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    if mc_button(
                        ui,
                        if st.pack_tab == PackTab::Installed { "[ Installed & Stack ]" } else { "Installed & Stack" },
                        200.0,
                        28.0,
                    )
                    .clicked()
                    {
                        st.pack_tab = PackTab::Installed;
                    }
                    if mc_button(
                        ui,
                        if st.pack_tab == PackTab::Modrinth { "[ Browse Modrinth ]" } else { "Browse Modrinth" },
                        200.0,
                        28.0,
                    )
                    .clicked()
                    {
                        st.pack_tab = PackTab::Modrinth;
                        if st.modrinth_results.is_empty() && !st.modrinth_busy {
                            act.modrinth_search = Some(st.modrinth_query.clone());
                        }
                    }
                });
                ui.separator();

                if st.pack_tab == PackTab::Installed {
                    let mut add_path: Option<PathBuf> = None;
                    let mut remove_idx: Option<usize> = None;
                    let mut move_up: Option<usize> = None;
                    let mut move_down: Option<usize> = None;

                    ui.columns(2, |cols| {
                        cols[0].vertical_centered(|ui| {
                            ui.label(RichText::new("Available").size(15.0).strong().color(Color32::WHITE));
                        });
                        egui::ScrollArea::vertical().id_salt("avail_packs_list").max_height(260.0).show(
                            &mut cols[0],
                            |ui| {
                                let mut any = false;
                                for p in &st.available_packs {
                                    if st.selected_packs.contains(&p.path) {
                                        continue;
                                    }
                                    any = true;
                                    egui::Frame::new()
                                        .fill(Color32::from_rgb(38, 36, 36))
                                        .stroke(Stroke::new(1.0, Color32::from_gray(75)))
                                        .inner_margin(6.0)
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                if let Some(icon) = st.pack_icons.get(&p.path) {
                                                    ui.image((icon.id(), Vec2::splat(32.0)));
                                                }
                                                ui.vertical(|ui| {
                                                    ui.label(RichText::new(&p.name).strong().color(Color32::WHITE));
                                                    let desc = if p.description.is_empty() {
                                                        if p.is_zip { "Minecraft .zip Pack" } else { "Folder Resource Pack" }
                                                    } else {
                                                        p.description.as_str()
                                                    };
                                                    ui.label(RichText::new(desc).size(11.0).color(Color32::from_gray(175)));
                                                });
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if mc_button(ui, "▶", 28.0, 26.0).clicked() {
                                                        add_path = Some(p.path.clone());
                                                    }
                                                });
                                            });
                                        });
                                    ui.add_space(4.0);
                                }
                                if !any {
                                    ui.label(
                                        RichText::new("No unselected packs.\nSwitch to 'Browse Modrinth' to download packs!")
                                            .color(Color32::from_gray(165)),
                                    );
                                }
                            },
                        );

                        cols[1].vertical_centered(|ui| {
                            ui.label(
                                RichText::new("Selected (Top = Highest Priority)")
                                    .size(15.0)
                                    .strong()
                                    .color(Color32::from_rgb(255, 232, 130)),
                            );
                        });
                        egui::ScrollArea::vertical().id_salt("sel_packs_list").max_height(260.0).show(
                            &mut cols[1],
                            |ui| {
                                let len = st.selected_packs.len();
                                for (i, path) in st.selected_packs.iter().enumerate() {
                                    let info = st.available_packs.iter().find(|p| &p.path == path);
                                    let name = info
                                        .map(|p| p.name.as_str())
                                        .or_else(|| path.file_stem().and_then(|s| s.to_str()))
                                        .unwrap_or("Pack");
                                    let desc = info.map(|p| p.description.as_str()).unwrap_or("");
                                    egui::Frame::new()
                                        .fill(Color32::from_rgb(44, 48, 60))
                                        .stroke(Stroke::new(1.5, Color32::from_rgb(130, 144, 180)))
                                        .inner_margin(6.0)
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                if mc_button(ui, "◀", 26.0, 26.0).clicked() {
                                                    remove_idx = Some(i);
                                                }
                                                if let Some(icon) = st.pack_icons.get(path) {
                                                    ui.image((icon.id(), Vec2::splat(32.0)));
                                                }
                                                ui.vertical(|ui| {
                                                    ui.label(RichText::new(name).strong().color(Color32::WHITE));
                                                    if !desc.is_empty() {
                                                        ui.label(RichText::new(desc).size(11.0).color(Color32::from_gray(180)));
                                                    }
                                                });
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if i + 1 < len && mc_button(ui, "▼", 24.0, 24.0).clicked() {
                                                        move_down = Some(i);
                                                    }
                                                    if i > 0 && mc_button(ui, "▲", 24.0, 24.0).clicked() {
                                                        move_up = Some(i);
                                                    }
                                                });
                                            });
                                        });
                                    ui.add_space(4.0);
                                }
                                // Always show built-in Default pack at the bottom of the stack
                                egui::Frame::new()
                                    .fill(Color32::from_rgb(32, 30, 30))
                                    .stroke(Stroke::new(1.0, Color32::from_gray(65)))
                                    .inner_margin(6.0)
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Default (Loredrop 16×16)").strong().color(Color32::from_gray(215)));
                                        ui.label(RichText::new("Built-in crisp pixel-art base textures").size(11.0).color(Color32::from_gray(150)));
                                    });
                            },
                        );
                    });

                    if let Some(p) = add_path {
                        st.selected_packs.insert(0, p);
                    }
                    if let Some(i) = remove_idx {
                        st.selected_packs.remove(i);
                    }
                    if let Some(i) = move_up {
                        st.selected_packs.swap(i - 1, i);
                    }
                    if let Some(i) = move_down {
                        st.selected_packs.swap(i, i + 1);
                    }
                } else {
                    // MODRINTH FULL-LIST BROWSER
                    ui.horizontal(|ui| {
                        ui.label("Search:");
                        let enter = ui.text_edit_singleline(&mut st.modrinth_query).lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (mc_button(ui, "Search", 86.0, 26.0).clicked() || enter) && !st.modrinth_busy {
                            act.modrinth_search = Some(st.modrinth_query.clone());
                        }
                        for quick in ["Faithful", "32x", "Medieval", "Vanilla", "PvP"] {
                            if mc_button(ui, quick, 70.0, 26.0).clicked() && !st.modrinth_busy {
                                st.modrinth_query = quick.into();
                                act.modrinth_search = Some(quick.into());
                            }
                        }
                    });
                    ui.label(
                        RichText::new(&st.modrinth_status)
                            .size(12.0)
                            .color(if st.modrinth_busy { Color32::YELLOW } else { Color32::from_rgb(165, 225, 165) }),
                    );
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().id_salt("modrinth_full_list").max_height(245.0).show(ui, |ui| {
                        for hit in &st.modrinth_results {
                            egui::Frame::new()
                                .fill(Color32::from_rgb(38, 36, 36))
                                .stroke(Stroke::new(1.0, Color32::from_gray(75)))
                                .inner_margin(7.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{}  (by {} · {} DLs)",
                                                    hit.title, hit.author, hit.downloads
                                                ))
                                                .strong()
                                                .color(Color32::WHITE),
                                            );
                                            let short_desc: String = hit.description.chars().take(92).collect();
                                            ui.label(RichText::new(short_desc).size(11.5).color(Color32::from_gray(180)));
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if !st.modrinth_busy
                                                && mc_button(ui, "Download", 96.0, 28.0).clicked()
                                            {
                                                act.modrinth_download =
                                                    Some((hit.project_id.clone(), hit.slug.clone()));
                                            }
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
                }

                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if mc_button(ui, "Done (Apply Packs Live)", 230.0, 32.0).clicked() {
                        act.apply_resource_packs = true;
                        st.page = back_page;
                    }
                    if mc_button(ui, "Cancel", 140.0, 32.0).clicked() {
                        st.page = back_page;
                    }
                });
            });
        });
}

// ---------------------------------------------------------------------------
// 6. SKIN DRESSING ROOM
// ---------------------------------------------------------------------------

fn draw_skin(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    in_game: bool,
    camera_view: &mut CameraView,
    skin_preview_tex: Option<&TextureHandle>,
    act: &mut MainMenuAction,
) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    egui::Area::new(egui::Id::unique("mm_skin"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            subscreen_frame().show(ui, |ui| {
                ui.set_min_width(560.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Skin Dressing Room").size(20.0).strong().color(Color32::WHITE));
                });
                ui.add_space(6.0);
                ui.separator();

                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        let showing_back = (st.skin_preview_yaw.rem_euclid(360.0) - 180.0).abs() < 90.0;
                        ui.label(
                            RichText::new(if showing_back { "Character Preview (Back)" } else { "Character Preview (Front)" })
                                .strong()
                                .color(Color32::from_rgb(255, 232, 130)),
                        );
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(180.0, 210.0), Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(rect, 0.0, Color32::from_rgb(22, 24, 30));
                        p.rect_stroke(rect, 0.0, Stroke::new(1.5, Color32::from_gray(90)), egui::StrokeKind::Inside);

                        if let Some(tex) = skin_preview_tex {
                            let s = 4.6;
                            let cx = rect.center().x;
                            let top = rect.top() + 18.0;
                            let part = |dst: Rect, u0: f32, v0: f32, u1: f32, v1: f32| {
                                p.image(
                                    tex.id(),
                                    dst,
                                    Rect::from_min_max(Pos2::new(u0 / 64.0, v0 / 64.0), Pos2::new(u1 / 64.0, v1 / 64.0)),
                                    Color32::WHITE,
                                );
                            };
                            let (hu, bu, au, lu) = if showing_back {
                                (24.0, 32.0, 52.0, 12.0)
                            } else {
                                (8.0, 20.0, 44.0, 4.0)
                            };
                            part(Rect::from_min_size(Pos2::new(cx - 4.0 * s, top), Vec2::new(8.0 * s, 8.0 * s)), hu, 8.0, hu + 8.0, 16.0);
                            part(Rect::from_min_size(Pos2::new(cx - 4.0 * s, top + 8.0 * s), Vec2::new(8.0 * s, 12.0 * s)), bu, 20.0, bu + 8.0, 32.0);
                            part(Rect::from_min_size(Pos2::new(cx - 8.0 * s, top + 8.0 * s), Vec2::new(4.0 * s, 12.0 * s)), au, 20.0, au + 4.0, 32.0);
                            part(Rect::from_min_size(Pos2::new(cx + 4.0 * s, top + 8.0 * s), Vec2::new(4.0 * s, 12.0 * s)), au, 20.0, au + 4.0, 32.0);
                            part(Rect::from_min_size(Pos2::new(cx - 4.0 * s, top + 20.0 * s), Vec2::new(4.0 * s, 12.0 * s)), lu, 20.0, lu + 4.0, 32.0);
                            part(Rect::from_min_size(Pos2::new(cx, top + 20.0 * s), Vec2::new(4.0 * s, 12.0 * s)), lu, 20.0, lu + 4.0, 32.0);
                        }
                        ui.add_space(6.0);
                        if mc_button(ui, "Flip Front / Back", 150.0, 28.0).clicked() {
                            st.skin_preview_yaw = (st.skin_preview_yaw + 180.0).rem_euclid(360.0);
                        }
                    });

                    cols[1].label(RichText::new("Select Skin (64×64 Minecraft Format)").strong().color(Color32::WHITE));
                    cols[1].add_space(4.0);
                    egui::ScrollArea::vertical().id_salt("skins_list").max_height(145.0).show(&mut cols[1], |ui| {
                        for (i, (name, _)) in st.skins.iter().enumerate() {
                            let sel = st.selected_skin == i;
                            if ui
                                .selectable_label(sel, RichText::new(name).size(14.5).color(if sel { Color32::from_rgb(255, 255, 160) } else { Color32::WHITE }))
                                .clicked()
                                && !sel
                            {
                                st.selected_skin = i;
                                act.skin_changed = true;
                            }
                        }
                    });
                    cols[1].add_space(8.0);
                    cols[1].separator();
                    cols[1].label(RichText::new("Camera Perspective (View / F5)").strong().color(Color32::WHITE));
                    for v in [CameraView::FirstPerson, CameraView::ThirdPersonBack, CameraView::ThirdPersonFront] {
                        if cols[1].selectable_label(*camera_view == v, v.label()).clicked() {
                            *camera_view = v;
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.vertical_centered(|ui| {
                    if mc_button(ui, "Done", 200.0, 30.0).clicked() {
                        st.page = back_page;
                    }
                });
            });
        });
}

// ---------------------------------------------------------------------------
// 7. LORE CODEX (Chronicle of the Hollow & Stele Resonance)
// ---------------------------------------------------------------------------

fn draw_codex(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    in_game: bool,
    lore: &Lore,
    journal: &[(String, usize)],
    resonance: SteleResonance,
) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    egui::Area::new(egui::Id::unique("mm_codex"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            subscreen_frame().show(ui, |ui| {
                ui.set_min_width(640.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("CHRONICLE OF THE HOLLOW — LORE CODEX")
                            .size(19.0)
                            .strong()
                            .color(Color32::from_rgb(245, 210, 120)),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Resonance Rank: {} ({}/{} Steles)  ·  Active Blessing: {}",
                            resonance.title, resonance.discovered, resonance.total, resonance.summary
                        ))
                        .size(12.5)
                        .color(Color32::from_rgb(175, 225, 195)),
                    );
                });
                ui.add_space(6.0);
                ui.separator();

                egui::ScrollArea::vertical().id_salt("codex_scroll").max_height(310.0).show(ui, |ui| {
                    let eras = [
                        ("golden", "ERA I — The Age of the Singing Stone (Surface Ruins)", Color32::from_rgb(245, 215, 125)),
                        ("expansion", "ERA II — The Crucible of Ember & Tide (Desert Halls & Sunken Towers)", Color32::from_rgb(245, 155, 95)),
                        ("deep", "ERA III — The Unmaking & the Patient Dark (Deepslate Vaults)", Color32::from_rgb(170, 150, 235)),
                    ];
                    for (era_key, era_title, col) in eras {
                        ui.label(RichText::new(era_title).size(14.5).strong().color(col));
                        ui.add_space(3.0);
                        for (idx, text) in lore.era(era_key).iter().enumerate() {
                            let unlocked = journal.iter().any(|(e, i)| e == era_key && *i == idx);
                            egui::Frame::new()
                                .fill(if unlocked { Color32::from_rgb(38, 34, 30) } else { Color32::from_rgb(26, 26, 28) })
                                .stroke(Stroke::new(1.0, if unlocked { col } else { Color32::from_gray(58) }))
                                .inner_margin(7.0)
                                .show(ui, |ui| {
                                    ui.set_min_width(590.0);
                                    if unlocked {
                                        ui.label(RichText::new(*text).size(12.5).color(Color32::from_gray(235)));
                                    } else {
                                        ui.label(
                                            RichText::new(format!(
                                                "◈ Undiscovered Stele #{}. Explore ruins of this era to awaken its resonance.",
                                                idx + 1
                                            ))
                                            .size(12.0)
                                            .italics()
                                            .color(Color32::from_gray(135)),
                                        );
                                    }
                                });
                            ui.add_space(4.0);
                        }
                        ui.add_space(6.0);
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.vertical_centered(|ui| {
                    if mc_button(ui, "Done", 200.0, 30.0).clicked() {
                        st.page = back_page;
                    }
                });
            });
        });
}

// ---------------------------------------------------------------------------
// 8. OPTIONS SCREEN
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_options(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    in_game: bool,
    settings: &mut Settings,
    perf_mode: PerfMode,
    season_override: &mut Option<Season>,
    safe_area_pct: &mut f32,
    show_debug: &mut bool,
    show_prompts: &mut bool,
    fps_now: u32,
    act: &mut MainMenuAction,
) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    egui::Area::new(egui::Id::unique("mm_options"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            subscreen_frame().show(ui, |ui| {
                ui.set_min_width(480.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(format!("Options  ({fps_now} FPS)")).size(20.0).strong().color(Color32::WHITE));
                });
                ui.add_space(6.0);
                ui.separator();

                ui.horizontal(|ui| {
                    ui.label("Frame Rate:");
                    for c in [PerfMode::Fps120, PerfMode::Vsync, PerfMode::Uncapped] {
                        if ui.selectable_label(perf_mode == c, c.label()).clicked() && perf_mode != c {
                            act.perf_mode_changed = Some(c);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Season:");
                    if ui.selectable_label(season_override.is_none(), "Auto").clicked() {
                        *season_override = None;
                    }
                    for s in Season::ALL {
                        if ui.selectable_label(*season_override == Some(s), s.display_name()).clicked() {
                            *season_override = Some(s);
                        }
                    }
                });
                let mut rd = settings.graphics.render_distance;
                if ui.add(egui::Slider::new(&mut rd, 4..=16).text("Render Distance")).changed() {
                    settings.graphics.render_distance = rd;
                }
                let mut fov = settings.graphics.fov;
                if ui.add(egui::Slider::new(&mut fov, 60.0..=110.0).text("FOV")).changed() {
                    settings.graphics.fov = fov;
                }
                let mut sens = settings.controls.mouse_sensitivity;
                if ui.add(egui::Slider::new(&mut sens, 25..=250).suffix("%").text("Look Sensitivity")).changed() {
                    settings.controls.mouse_sensitivity = sens;
                }
                ui.add(egui::Slider::new(safe_area_pct, 0.0..=8.0).suffix("%").text("TV Safe Area"));
                ui.horizontal(|ui| {
                    ui.checkbox(show_debug, "Debug Overlay (F3)");
                    ui.checkbox(show_prompts, "Controller Prompts");
                });

                ui.add_space(10.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if mc_button(ui, "Save Settings", 210.0, 30.0).clicked() {
                        act.save_settings = true;
                    }
                    if mc_button(ui, "Done", 210.0, 30.0).clicked() {
                        st.page = back_page;
                    }
                });
            });
        });
}
