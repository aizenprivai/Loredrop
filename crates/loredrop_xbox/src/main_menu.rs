//! Minecraft-style Main Menu, World Selector/Creator, Dedicated Mods Screen,
//! Two-Column Resource Pack Stacker + Modrinth Browser, and Interactive Skin
//! Dressing Room (with live character preview).

use crate::console_ui::PerfMode;
use crate::modrinth::ModrinthPack;
use crate::player_model::CameraView;
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, TextureHandle, Vec2};
use ld_assets::ResourcePackInfo;
use ld_config::Settings;
use ld_game::season::Season;
use ld_save::WorldSummary;
use loredrop::game::GameMode;
use loredrop::hud_mods::HudMods;
use std::path::PathBuf;

/// Which top-level Main Menu / Sub-screen is currently displayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuPage {
    #[default]
    Title,
    Worlds,
    Mods,
    ResourcePacks,
    Skin,
    Options,
}

/// Active tab inside the Resource Packs screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PackTab {
    #[default]
    Installed,
    Modrinth,
}

/// Persistent UI state for the Main Menu, World Creator, Resource Pack Stacker,
/// Modrinth Browser, and Skin Dressing Room.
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
            modrinth_query: String::new(),
            modrinth_results: Vec::new(),
            modrinth_status: "Press Search or pick a popular pack to browse Modrinth!".into(),
            modrinth_busy: false,
            skins: Vec::new(),
            selected_skin: 0,
            skin_preview_yaw: 0.0,
        }
    }
}

/// Actions emitted by the Main Menu for `XboxApp` to execute.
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
    pub return_to_game: bool,
}

fn menu_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(18, 22, 30, 232))
        .stroke(Stroke::new(2.0, Color32::from_rgb(94, 114, 144)))
        .inner_margin(18.0)
        .corner_radius(8.0)
}

fn mc_button(ui: &mut egui::Ui, label: &str, width: f32) -> egui::Response {
    ui.add_sized(
        [width, 34.0],
        egui::Button::new(RichText::new(label).size(15.0).strong().color(Color32::WHITE))
            .fill(Color32::from_rgb(56, 64, 82))
            .stroke(Stroke::new(1.5, Color32::from_rgb(122, 134, 158))),
    )
}

/// Draws the full Minecraft-style Main Menu or any of its sub-pages.
#[allow(clippy::too_many_arguments)]
pub fn draw_main_menu(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    in_game_overlay: bool,
    settings: &mut Settings,
    hud_mods: &mut HudMods,
    perf_mode: PerfMode,
    season_override: &mut Option<Season>,
    camera_view: &mut CameraView,
    safe_area_pct: &mut f32,
    show_debug: &mut bool,
    show_prompts: &mut bool,
    skin_preview_tex: Option<&TextureHandle>,
    fps_now: u32,
) -> MainMenuAction {
    let mut act = MainMenuAction::default();
    let screen = ctx.content_rect();
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("mm_dim"))).rect_filled(
        screen,
        0.0,
        Color32::from_black_alpha(115),
    );

    match st.page {
        MenuPage::Title => draw_title(ctx, st, in_game_overlay, skin_preview_tex, fps_now, &mut act),
        MenuPage::Worlds => draw_worlds(ctx, st, &mut act),
        MenuPage::Mods => draw_mods(ctx, st, hud_mods),
        MenuPage::ResourcePacks => draw_resource_packs(ctx, st, &mut act),
        MenuPage::Skin => draw_skin(ctx, st, camera_view, skin_preview_tex, &mut act),
        MenuPage::Options => draw_options(
            ctx,
            st,
            settings,
            perf_mode,
            season_override,
            safe_area_pct,
            show_debug,
            show_prompts,
            fps_now,
            &mut act,
        ),
    }
    act
}

fn draw_title(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    in_game_overlay: bool,
    skin_preview_tex: Option<&TextureHandle>,
    fps_now: u32,
    act: &mut MainMenuAction,
) {
    egui::Area::new(egui::Id::unique("mm_title"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                // Left/Center column: Iconic Minecraft-style button stack
                menu_frame().show(ui, |ui| {
                    ui.set_min_width(340.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("LOREDROP")
                                .size(34.0)
                                .strong()
                                .color(Color32::from_rgb(248, 222, 108)),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Xbox Series S Edition  ·  {fps_now} FPS  ·  120 Hz Ready!"
                            ))
                            .size(12.5)
                            .color(Color32::from_rgb(160, 215, 255)),
                        );
                        ui.add_space(14.0);

                        if in_game_overlay {
                            if mc_button(ui, "Back to Game", 320.0).clicked() {
                                act.return_to_game = true;
                            }
                            ui.add_space(6.0);
                        }

                        if mc_button(ui, "Singleplayer  (Worlds)", 320.0).clicked() {
                            st.page = MenuPage::Worlds;
                        }
                        ui.add_space(6.0);

                        if mc_button(ui, "Mods", 320.0).clicked() {
                            st.page = MenuPage::Mods;
                        }
                        ui.add_space(6.0);

                        if mc_button(ui, "Resource Packs & Modrinth", 320.0).clicked() {
                            st.page = MenuPage::ResourcePacks;
                        }
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            if mc_button(ui, "Skin & Profile", 156.0).clicked() {
                                st.page = MenuPage::Skin;
                            }
                            ui.add_space(4.0);
                            if mc_button(ui, "Options...", 156.0).clicked() {
                                st.page = MenuPage::Options;
                            }
                        });
                    });
                });

                ui.add_space(14.0);

                // Right card: Minecraft Bedrock-style live character paperdoll on Title Screen!
                menu_frame().show(ui, |ui| {
                    ui.set_min_width(150.0);
                    ui.vertical_centered(|ui| {
                        let skin_name =
                            st.skins.get(st.selected_skin).map(|(n, _)| n.as_str()).unwrap_or("explorer");
                        ui.label(RichText::new(skin_name).size(14.0).strong().color(Color32::WHITE));
                        ui.add_space(4.0);
                        draw_character_paperdoll(ui, skin_preview_tex, false);
                        ui.add_space(6.0);
                        if ui.button("Dressing Room").clicked() {
                            st.page = MenuPage::Skin;
                        }
                    });
                });
            });
        });
}

fn draw_worlds(ctx: &egui::Context, st: &mut MainMenuState, act: &mut MainMenuAction) {
    egui::Area::new(egui::Id::unique("mm_worlds"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            menu_frame().show(ui, |ui| {
                ui.set_min_width(540.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Select World").size(20.0).strong().color(Color32::WHITE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Back  [B]").clicked() {
                            st.page = MenuPage::Title;
                        }
                    });
                });
                ui.separator();
                ui.add_space(6.0);

                // Existing worlds list
                egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                    if st.worlds.is_empty() {
                        ui.label(
                            RichText::new("No saved worlds yet — create a new world below!")
                                .color(Color32::from_gray(170)),
                        );
                    }
                    for (i, w) in st.worlds.iter().enumerate() {
                        let selected = st.selected_world == Some(i);
                        let days = w.time_ticks / 24_000 + 1;
                        let label = format!("{}   ·   Seed: {}   ·   Day {days}", w.id, w.seed as i64);
                        if ui.selectable_label(selected, RichText::new(label).size(14.0)).clicked() {
                            st.selected_world = Some(i);
                        }
                    }
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let has_sel = st.selected_world.and_then(|i| st.worlds.get(i)).is_some();
                    if ui.add_enabled(has_sel, egui::Button::new("Play Selected World")).clicked()
                        && let Some(w) = st.selected_world.and_then(|i| st.worlds.get(i))
                    {
                        act.play_world = Some(w.dir.clone());
                    }
                    if ui.add_enabled(has_sel, egui::Button::new("Delete World")).clicked()
                        && let Some(w) = st.selected_world.and_then(|i| st.worlds.get(i))
                    {
                        act.delete_world = Some(w.dir.clone());
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.label(
                    RichText::new("Create New World")
                        .size(15.0)
                        .strong()
                        .color(Color32::from_rgb(245, 220, 110)),
                );
                ui.horizontal(|ui| {
                    ui.label("Name:");
                    ui.text_edit_singleline(&mut st.new_world_name);
                    ui.label("Seed (optional):");
                    ui.text_edit_singleline(&mut st.new_world_seed);
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut st.new_world_creative, "Start in Creative Mode");
                    if mc_button(ui, "Create & Play World", 200.0).clicked() {
                        let seed = if st.new_world_seed.trim().is_empty() {
                            None
                        } else if let Ok(n) = st.new_world_seed.trim().parse::<i64>() {
                            Some(n as u64)
                        } else {
                            Some(st.new_world_seed.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                                (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
                            }))
                        };
                        act.create_world = Some((st.new_world_name.clone(), seed, st.new_world_creative));
                    }
                });
            });
        });
}

fn draw_mods(ctx: &egui::Context, st: &mut MainMenuState, hud_mods: &mut HudMods) {
    egui::Area::new(egui::Id::unique("mm_mods"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            menu_frame().show(ui, |ui| {
                ui.set_min_width(540.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Mods & Modular Client HUD").size(20.0).strong().color(Color32::WHITE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Done  [B]").clicked() {
                            st.page = MenuPage::Title;
                        }
                    });
                });
                ui.separator();
                ui.label(
                    RichText::new("Toggle any built-in client mod or HUD module live (zero restart needed):")
                        .size(12.5)
                        .color(Color32::from_gray(185)),
                );
                ui.add_space(6.0);

                let mod_row = |ui: &mut egui::Ui, enabled: &mut bool, name: &str, desc: &str| {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(30, 36, 48, 220))
                        .inner_margin(8.0)
                        .corner_radius(5.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.checkbox(enabled, RichText::new(name).size(14.5).strong());
                                ui.label(RichText::new(desc).size(12.0).color(Color32::from_gray(180)));
                            });
                        });
                    ui.add_space(4.0);
                };

                mod_row(ui, &mut hud_mods.armor_hud, "Armor HUD", "Equipped gear icons + durability % bars");
                mod_row(
                    ui,
                    &mut hud_mods.fps_pill,
                    "FPS / Performance Pill",
                    "Compact FPS, frame time & TPS counter",
                );
                mod_row(ui, &mut hud_mods.coords_pill, "Coordinates HUD", "Live XYZ block position pill");
                mod_row(
                    ui,
                    &mut hud_mods.clock_pill,
                    "Clock & Season HUD",
                    "Current day, clock time & active season",
                );
                mod_row(
                    ui,
                    &mut hud_mods.target_block_hud,
                    "WAILA Target Block Info",
                    "Shows looked-at block name & coords",
                );
                mod_row(ui, &mut hud_mods.fullbright, "Fullbright", "Boosts cave/night ambient brightness");
                mod_row(
                    ui,
                    &mut hud_mods.zoom,
                    "OptiFine-Style Zoom",
                    "Locks FOV to 30° for distant scouting",
                );
            });
        });
}

fn draw_resource_packs(ctx: &egui::Context, st: &mut MainMenuState, act: &mut MainMenuAction) {
    egui::Area::new(egui::Id::unique("mm_packs"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            menu_frame().show(ui, |ui| {
                ui.set_min_width(640.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Resource Packs & Modrinth").size(20.0).strong().color(Color32::WHITE));
                    ui.add_space(12.0);
                    if ui.selectable_label(st.pack_tab == PackTab::Installed, "Installed & Stack").clicked() {
                        st.pack_tab = PackTab::Installed;
                    }
                    if ui.selectable_label(st.pack_tab == PackTab::Modrinth, "Modrinth Browser").clicked() {
                        st.pack_tab = PackTab::Modrinth;
                        if st.modrinth_results.is_empty() && !st.modrinth_busy {
                            act.modrinth_search = Some(st.modrinth_query.clone());
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Back  [B]").clicked() {
                            st.page = MenuPage::Title;
                        }
                    });
                });
                ui.separator();
                ui.add_space(6.0);

                if st.pack_tab == PackTab::Installed {
                    ui.columns(2, |cols| {
                        // Left column: Available Packs
                        cols[0].label(RichText::new("Available Packs").size(14.5).strong().color(Color32::from_rgb(175, 210, 255)));
                        cols[0].separator();
                        egui::ScrollArea::vertical().id_salt("avail_packs").max_height(240.0).show(&mut cols[0], |ui| {
                            let unselected: Vec<ResourcePackInfo> = st
                                .available_packs
                                .iter()
                                .filter(|p| !st.selected_packs.contains(&p.path))
                                .cloned()
                                .collect();
                            if unselected.is_empty() {
                                ui.label(
                                    RichText::new("Download packs from the Modrinth tab or drop Minecraft .zip packs in LocalState\\resourcepacks\\")
                                        .size(12.0)
                                        .color(Color32::from_gray(170)),
                                );
                            }
                            for p in unselected {
                                ui.horizontal(|ui| {
                                    let kind = if p.is_zip { "[ZIP]" } else { "[DIR]" };
                                    ui.label(format!("{kind} {}", p.name));
                                    if ui.button("+ Add").clicked() {
                                        st.selected_packs.insert(0, p.path.clone());
                                    }
                                });
                            }
                        });

                        // Right column: Selected Stack (Top overrides Bottom!)
                        cols[1].label(RichText::new("Selected Stack (Top overrides Bottom)").size(14.5).strong().color(Color32::from_rgb(245, 220, 110)));
                        cols[1].separator();
                        egui::ScrollArea::vertical().id_salt("sel_packs").max_height(240.0).show(&mut cols[1], |ui| {
                            let mut move_up: Option<usize> = None;
                            let mut move_down: Option<usize> = None;
                            let mut remove_idx: Option<usize> = None;
                            let len = st.selected_packs.len();
                            for (i, path) in st.selected_packs.iter().enumerate() {
                                let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("pack");
                                ui.horizontal(|ui| {
                                    ui.label(format!("{}. {name}", i + 1));
                                    if i > 0 && ui.small_button("▲").clicked() {
                                        move_up = Some(i);
                                    }
                                    if i + 1 < len && ui.small_button("▼").clicked() {
                                        move_down = Some(i);
                                    }
                                    if ui.small_button("✕").clicked() {
                                        remove_idx = Some(i);
                                    }
                                });
                            }
                            if let Some(i) = move_up {
                                st.selected_packs.swap(i, i - 1);
                            }
                            if let Some(i) = move_down {
                                st.selected_packs.swap(i, i + 1);
                            }
                            if let Some(i) = remove_idx {
                                st.selected_packs.remove(i);
                            }
                            ui.add_space(4.0);
                            ui.label(RichText::new("Base: Loredrop Default 16x16 (built-in)").size(12.0).color(Color32::from_gray(160)));
                        });
                    });

                    ui.add_space(10.0);
                    if mc_button(ui, "Apply Selected Pack Stack (Hot-Reload Live!)", 620.0).clicked() {
                        act.apply_resource_packs = true;
                    }
                } else {
                    // Modrinth Browser Tab
                    ui.horizontal(|ui| {
                        ui.label("Search Modrinth:");
                        ui.text_edit_singleline(&mut st.modrinth_query);
                        if ui.add_enabled(!st.modrinth_busy, egui::Button::new("Search")).clicked() {
                            act.modrinth_search = Some(st.modrinth_query.clone());
                        }
                    });
                    // Quick Xbox controller filter chips (zero typing needed!)
                    ui.horizontal(|ui| {
                        for preset in ["", "Faithful", "Bare Bones", "Stay True", "16x", "32x"] {
                            let label = if preset.is_empty() { "Top Popular" } else { preset };
                            if ui.add_enabled(!st.modrinth_busy, egui::Button::new(label)).clicked() {
                                st.modrinth_query = preset.to_string();
                                act.modrinth_search = Some(preset.to_string());
                            }
                        }
                    });
                    ui.label(RichText::new(&st.modrinth_status).size(12.0).color(Color32::from_rgb(160, 220, 175)));
                    ui.separator();

                    egui::ScrollArea::vertical().id_salt("modrinth_list").max_height(240.0).show(ui, |ui| {
                        for p in &st.modrinth_results {
                            egui::Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(28, 34, 46, 220))
                                .inner_margin(8.0)
                                .corner_radius(5.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(format!("{}  by {}  ({} downloads)", p.title, p.author, p.downloads))
                                                    .size(13.5)
                                                    .strong(),
                                            );
                                            ui.label(RichText::new(&p.description).size(11.5).color(Color32::from_gray(180)));
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui.add_enabled(!st.modrinth_busy, egui::Button::new("Install .zip")).clicked() {
                                                act.modrinth_download = Some((p.project_id.clone(), p.slug.clone()));
                                            }
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    });
                }
            });
        });
}

fn draw_skin(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    camera_view: &mut CameraView,
    skin_preview_tex: Option<&TextureHandle>,
    act: &mut MainMenuAction,
) {
    egui::Area::new(egui::Id::unique("mm_skin"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            menu_frame().show(ui, |ui| {
                ui.set_min_width(540.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Skin & Dressing Room").size(20.0).strong().color(Color32::WHITE));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Done  [B]").clicked() {
                            st.page = MenuPage::Title;
                        }
                    });
                });
                ui.separator();
                ui.add_space(6.0);

                ui.columns(2, |cols| {
                    // Left: Skin list + 3rd-person camera toggle
                    cols[0].label(RichText::new("Available 64×64 Skins").size(14.0).strong());
                    egui::ScrollArea::vertical().max_height(190.0).show(&mut cols[0], |ui| {
                        for (i, (name, _)) in st.skins.iter().enumerate() {
                            if ui
                                .selectable_label(st.selected_skin == i, RichText::new(name).size(14.0))
                                .clicked()
                            {
                                st.selected_skin = i;
                                act.skin_changed = true;
                            }
                        }
                    });
                    cols[0].add_space(8.0);
                    cols[0].label(RichText::new("In-World Camera (View button / F5):").size(13.0));
                    cols[0].horizontal(|ui| {
                        for v in [
                            CameraView::FirstPerson,
                            CameraView::ThirdPersonBack,
                            CameraView::ThirdPersonFront,
                        ] {
                            if ui.selectable_label(*camera_view == v, v.label()).clicked() {
                                *camera_view = v;
                            }
                        }
                    });
                    cols[0].add_space(6.0);
                    cols[0].label(
                        RichText::new("Drop any standard 64×64 Minecraft skin .png into LocalState\\skins\\")
                            .size(11.5)
                            .color(Color32::from_gray(175)),
                    );

                    // Right: Interactive rotatable character paperdoll preview!
                    cols[1].vertical_centered(|ui| {
                        let show_back = ((st.skin_preview_yaw.rem_euclid(360.0)) > 90.0)
                            && ((st.skin_preview_yaw.rem_euclid(360.0)) < 270.0);
                        ui.label(
                            RichText::new(if show_back { "Preview (Back)" } else { "Preview (Front)" })
                                .size(13.5)
                                .color(Color32::from_rgb(245, 220, 110)),
                        );
                        draw_character_paperdoll(ui, skin_preview_tex, show_back);
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("⟲ Rotate Left").clicked() {
                                st.skin_preview_yaw = (st.skin_preview_yaw - 90.0).rem_euclid(360.0);
                            }
                            if ui.button("Flip Front/Back").clicked() {
                                st.skin_preview_yaw = (st.skin_preview_yaw + 180.0).rem_euclid(360.0);
                            }
                            if ui.button("Rotate Right ⟳").clicked() {
                                st.skin_preview_yaw = (st.skin_preview_yaw + 90.0).rem_euclid(360.0);
                            }
                        });
                    });
                });
            });
        });
}

/// Renders a crisp pixelated Minecraft-style character paperdoll from a 64×64 skin texture.
fn draw_character_paperdoll(ui: &mut egui::Ui, tex: Option<&TextureHandle>, back: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(128.0, 176.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, Color32::from_rgba_unmultiplied(12, 16, 24, 210));
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, Color32::from_rgb(70, 82, 104)), egui::StrokeKind::Inside);
    let Some(t) = tex else {
        p.text(rect.center(), Align2::CENTER_CENTER, "No Skin", FontId::proportional(14.0), Color32::GRAY);
        return;
    };
    let s = 4.5f32; // pixels per skin texel
    let cx = rect.center().x;
    let top = rect.top() + 14.0;
    let uv = |x: f32, y: f32, w: f32, h: f32| {
        Rect::from_min_max(Pos2::new(x / 64.0, y / 64.0), Pos2::new((x + w) / 64.0, (y + h) / 64.0))
    };
    let part = |x: f32, y: f32, w: f32, h: f32, u: Rect| {
        p.image(
            t.id(),
            Rect::from_min_size(Pos2::new(cx + x * s, top + y * s), Vec2::new(w * s, h * s)),
            u,
            Color32::WHITE,
        );
    };
    if back {
        part(-4.0, 0.0, 8.0, 8.0, uv(24.0, 8.0, 8.0, 8.0)); // Head back
        part(-4.0, 8.0, 8.0, 12.0, uv(32.0, 20.0, 8.0, 12.0)); // Torso back
        part(-8.0, 8.0, 4.0, 12.0, uv(52.0, 20.0, 4.0, 12.0)); // Arm
        part(4.0, 8.0, 4.0, 12.0, uv(44.0, 52.0, 4.0, 12.0)); // Arm
        part(-4.0, 20.0, 4.0, 12.0, uv(12.0, 20.0, 4.0, 12.0)); // Leg
        part(0.0, 20.0, 4.0, 12.0, uv(28.0, 52.0, 4.0, 12.0)); // Leg
    } else {
        part(-4.0, 0.0, 8.0, 8.0, uv(8.0, 8.0, 8.0, 8.0)); // Head front
        part(-4.0, 8.0, 8.0, 12.0, uv(20.0, 20.0, 8.0, 12.0)); // Torso front
        part(-8.0, 8.0, 4.0, 12.0, uv(44.0, 20.0, 4.0, 12.0)); // Right arm
        part(4.0, 8.0, 4.0, 12.0, uv(36.0, 52.0, 4.0, 12.0)); // Left arm
        part(-4.0, 20.0, 4.0, 12.0, uv(4.0, 20.0, 4.0, 12.0)); // Right leg
        part(0.0, 20.0, 4.0, 12.0, uv(20.0, 52.0, 4.0, 12.0)); // Left leg
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_options(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    settings: &mut Settings,
    perf_mode: PerfMode,
    season_override: &mut Option<Season>,
    safe_area_pct: &mut f32,
    show_debug: &mut bool,
    show_prompts: &mut bool,
    fps_now: u32,
    act: &mut MainMenuAction,
) {
    egui::Area::new(egui::Id::unique("mm_options"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            menu_frame().show(ui, |ui| {
                ui.set_min_width(480.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Options  ({fps_now} FPS)"))
                            .size(20.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Done  [B]").clicked() {
                            st.page = MenuPage::Title;
                        }
                    });
                });
                ui.separator();
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label("Frame Rate:");
                    for candidate in [PerfMode::Fps120, PerfMode::Vsync, PerfMode::Uncapped] {
                        if ui.selectable_label(perf_mode == candidate, candidate.label()).clicked()
                            && perf_mode != candidate
                        {
                            act.perf_mode_changed = Some(candidate);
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
                if ui
                    .add(egui::Slider::new(&mut sens, 25..=250).suffix("%").text("Look Sensitivity"))
                    .changed()
                {
                    settings.controls.mouse_sensitivity = sens;
                }
                ui.add(egui::Slider::new(safe_area_pct, 0.0..=8.0).suffix("%").text("TV Safe Area"));

                ui.horizontal(|ui| {
                    ui.checkbox(show_debug, "Debug Overlay (F3)");
                    ui.checkbox(show_prompts, "Controller Prompts");
                });
                ui.add_space(8.0);
                if mc_button(ui, "Save Settings", 460.0).clicked() {
                    act.save_settings = true;
                }
            });
        });
}

#[allow(dead_code)]
fn _mode_name(m: GameMode) -> &'static str {
    match m {
        GameMode::Creative => "Creative",
        GameMode::Survival => "Survival",
    }
}
