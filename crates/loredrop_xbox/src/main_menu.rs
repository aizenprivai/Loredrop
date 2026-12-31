//! Unified Minecraft Java Edition UI for Loredrop Xbox Edition (v1.0.2):
//! - Global Minecraft Java visuals (zero rounded egui pills, square stone borders,
//!   classic black text fields, purple-bordered tooltips)
//! - Exact Minecraft Java beveled stone buttons with subtle pixel-stone texture
//! - Exact Minecraft Java stone slider bars (no default blue egui sliders!)
//! - Full-screen unified Minecraft header / sunken list / footer layout on EVERY sub-menu
//! - Real pixel-art icons on the 3 Title Screen icon buttons (Skin, Modrinth, Lore Codex)

use crate::console_ui::PerfMode;
use crate::modrinth::ModrinthPack;
use crate::player_model::CameraView;
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Vec2};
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
    "Fresh Animations Ready!",
    "Xbox Series S Native!",
    "Chronicle of the Sunken Loom!",
];

/// Applies a unified Minecraft Java Edition theme to `egui` so every menu,
/// text box, scrollbar, tooltip, and in-game screen matches seamlessly.
pub fn apply_minecraft_visuals(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.widgets.noninteractive.corner_radius = CornerRadius::ZERO;
    v.widgets.inactive.corner_radius = CornerRadius::ZERO;
    v.widgets.hovered.corner_radius = CornerRadius::ZERO;
    v.widgets.active.corner_radius = CornerRadius::ZERO;
    v.widgets.open.corner_radius = CornerRadius::ZERO;

    // Classic Minecraft black text-edit field with crisp gray border
    v.extreme_bg_color = Color32::BLACK;
    v.widgets.inactive.bg_fill = Color32::from_rgb(112, 112, 112);
    v.widgets.inactive.bg_stroke = Stroke::new(1.5, Color32::BLACK);
    v.widgets.hovered.bg_fill = Color32::from_rgb(126, 138, 190);
    v.widgets.hovered.bg_stroke = Stroke::new(1.5, Color32::WHITE);
    v.widgets.active.bg_fill = Color32::from_rgb(96, 106, 152);
    v.widgets.active.bg_stroke = Stroke::new(1.5, Color32::WHITE);

    // Classic Minecraft tooltip look (deep dark violet with bright purple border)
    v.popup_shadow = egui::Shadow::NONE;
    v.window_fill = Color32::from_rgba_unmultiplied(18, 4, 24, 242);
    v.window_stroke = Stroke::new(2.0, Color32::from_rgb(80, 0, 200));
    ctx.set_visuals(v);
}

/// Which top-level Main Menu / Pause / Sub-screen is currently displayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuPage {
    #[default]
    Title,
    Pause,
    Worlds,
    CreateWorld,
    Mods,
    ResourcePacks,
    Shaders,
    Skin,
    Codex,
    Options,
    VideoSettings,
}

/// Active tab inside the Resource Packs screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PackTab {
    #[default]
    Installed,
    Modrinth,
}

/// Persistent UI state for all unified Minecraft menus.
pub struct MainMenuState {
    pub page: MenuPage,
    pub last_page: MenuPage,
    pub page_enter_time: f32,
    pub pack_tab: PackTab,
    pub worlds: Vec<WorldSummary>,
    pub selected_world: Option<usize>,
    pub new_world_name: String,
    pub new_world_seed: String,
    pub new_world_creative: bool,
    pub create_world_tab: usize,
    pub available_packs: Vec<ResourcePackInfo>,
    pub selected_packs: Vec<PathBuf>,
    pub pack_icons: HashMap<PathBuf, TextureHandle>,
    pub modrinth_query: String,
    pub modrinth_results: Vec<ModrinthPack>,
    pub modrinth_status: String,
    pub modrinth_busy: bool,
    pub pack_gate_notice: bool,
    /// Phase 14: Discovered real Iris/OptiFine `.zip` shaderpacks in `LocalState\shaderpacks\`.
    pub shaderpacks: Vec<PathBuf>,
    /// Currently loaded Iris `.zip` shaderpack (`None` = Vanilla Classic / Off).
    pub active_shader_pack: Option<PathBuf>,
    pub shader_tab: PackTab,
    pub modrinth_shader_query: String,
    pub modrinth_shader_results: Vec<ModrinthPack>,
    pub modrinth_shader_status: String,
    pub modrinth_shader_busy: bool,
    /// Status string from `ld_render::iris::load_iris_zip` for the active Iris `.zip` pack.
    pub iris_status: String,
    /// Phase 13: Discovered hot-reloadable data packs in `LocalState\datapacks\`.
    pub datapacks: Vec<String>,
    pub datapacks_status: String,
    pub skins: Vec<(String, PathBuf)>,
    pub selected_skin: usize,
    pub skin_preview_yaw: f32,
}

impl Default for MainMenuState {
    fn default() -> Self {
        Self {
            page: MenuPage::Title,
            last_page: MenuPage::Title,
            page_enter_time: 0.0,
            pack_tab: PackTab::Installed,
            worlds: Vec::new(),
            selected_world: None,
            new_world_name: "New World".into(),
            new_world_seed: String::new(),
            new_world_creative: false,
            create_world_tab: 0,
            available_packs: Vec::new(),
            selected_packs: Vec::new(),
            pack_icons: HashMap::new(),
            modrinth_query: String::new(),
            modrinth_results: Vec::new(),
            modrinth_status: "Search Modrinth or pick a category below to browse packs!".into(),
            modrinth_busy: false,
            pack_gate_notice: false,
            shaderpacks: Vec::new(),
            active_shader_pack: None,
            shader_tab: PackTab::Installed,
            modrinth_shader_query: String::new(),
            modrinth_shader_results: Vec::new(),
            modrinth_shader_status: "Search Modrinth to download real Iris .zip shaderpacks!".into(),
            modrinth_shader_busy: false,
            iris_status: "Off (Vanilla) — Download an Iris .zip shaderpack from Modrinth".into(),
            datapacks: Vec::new(),
            datapacks_status: "Drop custom TOML data packs in LocalState\\datapacks\\".into(),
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
    pub modrinth_shader_search: Option<String>,
    pub modrinth_shader_download: Option<(String, String)>,
    /// `Some(None)` disables shaders (Vanilla); `Some(Some(path))` loads the real Iris `.zip`.
    pub select_shader_pack: Option<Option<PathBuf>>,
    pub reload_datapacks: bool,
    pub skin_changed: bool,
    pub perf_mode_changed: Option<PerfMode>,
    pub save_settings: bool,
    pub save_world_now: bool,
    pub return_to_game: bool,
    pub quit_to_title: bool,
    pub toggle_game_mode: bool,
}

// ---------------------------------------------------------------------------
// Exact Minecraft Java Edition Drawing Primitives
// ---------------------------------------------------------------------------

/// Draws crisp text with Minecraft's 1.5px dark drop shadow (`#3F3F3F`).
fn draw_mc_text(painter: &egui::Painter, pos: Pos2, align: Align2, text: &str, size: f32, color: Color32) {
    let font = FontId::proportional(size);
    let shadow = Color32::from_rgb(56, 56, 56);
    painter.text(pos + Vec2::new(1.5, 1.5), align, text, font.clone(), shadow);
    painter.text(pos, align, text, font, color);
}

/// Paints an authentic Minecraft Java Edition beveled stone button surface.
fn paint_mc_button_bg(p: &egui::Painter, rect: Rect, hovered: bool, active: bool) -> Color32 {
    let (face, hi, lo, border, text_col) = if active {
        (
            Color32::from_rgb(98, 108, 152),
            Color32::from_rgb(66, 72, 104),
            Color32::from_rgb(148, 158, 206),
            Color32::WHITE,
            Color32::from_rgb(255, 255, 160),
        )
    } else if hovered {
        (
            Color32::from_rgb(126, 138, 192),
            Color32::from_rgb(176, 188, 240),
            Color32::from_rgb(76, 84, 124),
            Color32::WHITE,
            Color32::from_rgb(255, 255, 160),
        )
    } else {
        (
            Color32::from_rgb(120, 120, 120),
            Color32::from_rgb(178, 178, 178),
            Color32::from_rgb(78, 78, 78),
            Color32::BLACK,
            Color32::WHITE,
        )
    };

    // 1px sharp outer border
    p.rect_filled(rect, 0.0, border);
    let inner = rect.shrink(1.0);
    p.rect_filled(inner, 0.0, face);

    // Subtle Minecraft stone-pixel mottling (deterministic 4px speckles, never flat!)
    let cols = (inner.width() / 6.0).ceil() as i32;
    let rows = (inner.height() / 5.0).ceil() as i32;
    for r in 0..rows {
        for c in 0..cols {
            let h = ((c.wrapping_mul(374_761_393) ^ r.wrapping_mul(668_265_263)) as u32).wrapping_mul(1_274_126_177);
            let tone = (h >> 28) & 3;
            let speck = match tone {
                0 => Color32::from_rgba_unmultiplied(0, 0, 0, 14),
                3 => Color32::from_rgba_unmultiplied(255, 255, 255, 12),
                _ => continue,
            };
            let x = inner.left() + c as f32 * 6.0;
            let y = inner.top() + r as f32 * 5.0;
            let sr = Rect::from_min_max(
                Pos2::new(x, y),
                Pos2::new((x + 6.0).min(inner.right()), (y + 5.0).min(inner.bottom())),
            );
            p.rect_filled(sr, 0.0, speck);
        }
    }

    // Crisp 1.5px top/left highlight & 2px bottom/right shadow bevel
    p.line_segment([inner.left_top() + Vec2::new(0.0, 0.5), inner.right_top() + Vec2::new(0.0, 0.5)], Stroke::new(1.5, hi));
    p.line_segment([inner.left_top() + Vec2::new(0.5, 0.0), inner.left_bottom() + Vec2::new(0.5, 0.0)], Stroke::new(1.5, hi));
    p.line_segment([inner.left_bottom() - Vec2::new(0.0, 1.0), inner.right_bottom() - Vec2::new(0.0, 1.0)], Stroke::new(2.0, lo));
    p.line_segment([inner.right_top() - Vec2::new(1.0, 0.0), inner.right_bottom() - Vec2::new(1.0, 0.0)], Stroke::new(2.0, lo));
    text_col
}

/// Exact Minecraft Java Edition beveled stone button.
fn mc_button(ui: &mut egui::Ui, label: &str, width: f32, height: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let text_col = paint_mc_button_bg(
            ui.painter(),
            rect,
            resp.hovered() || resp.has_focus(),
            resp.is_pointer_button_down_on(),
        );
        draw_mc_text(ui.painter(), rect.center(), Align2::CENTER_CENTER, label, 14.0, text_col);
    }
    resp
}

/// Exact Minecraft Java Edition square icon button with real pixel-art icon!
fn mc_icon_button(ui: &mut egui::Ui, icon_kind: u8, tooltip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let _ = paint_mc_button_bg(p, rect, resp.hovered() || resp.has_focus(), resp.is_pointer_button_down_on());
        let c = rect.center();
        match icon_kind {
            0 => {
                // Mini pixel-art Skin / Character figure (matches Minecraft's accessibility/player icon!)
                let w = Color32::WHITE;
                let s = Color32::from_rgb(40, 40, 40);
                // Shadow
                p.rect_filled(Rect::from_center_size(c + Vec2::new(1.0, -5.0), Vec2::new(6.0, 6.0)), 0.0, s);
                p.rect_filled(Rect::from_center_size(c + Vec2::new(1.0, 2.0), Vec2::new(10.0, 6.0)), 0.0, s);
                // Head, torso, arms, legs
                p.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, -6.0), Vec2::new(6.0, 6.0)), 0.0, w);
                p.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(12.0, 3.0)), 0.0, w);
                p.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, 3.0), Vec2::new(6.0, 5.0)), 0.0, w);
                p.rect_filled(Rect::from_center_size(c + Vec2::new(-2.0, 8.0), Vec2::new(2.5, 5.0)), 0.0, w);
                p.rect_filled(Rect::from_center_size(c + Vec2::new(2.0, 8.0), Vec2::new(2.5, 5.0)), 0.0, w);
            }
            1 => {
                // Mini pixel-art Globe (Modrinth / Web browser icon!)
                p.circle_filled(c, 8.0, Color32::from_rgb(45, 115, 200));
                p.rect_filled(Rect::from_center_size(c + Vec2::new(-2.0, -2.0), Vec2::new(5.0, 4.0)), 0.0, Color32::from_rgb(80, 195, 95));
                p.rect_filled(Rect::from_center_size(c + Vec2::new(3.0, 2.5), Vec2::new(4.0, 4.0)), 0.0, Color32::from_rgb(80, 195, 95));
                p.circle_stroke(c, 8.0, Stroke::new(1.5, Color32::WHITE));
            }
            _ => {
                // Mini pixel-art Ancient Lore Stele with glowing amber rune!
                p.rect_filled(Rect::from_center_size(c, Vec2::new(12.0, 16.0)), 0.0, Color32::from_rgb(65, 65, 70));
                p.rect_stroke(Rect::from_center_size(c, Vec2::new(12.0, 16.0)), 0.0, Stroke::new(1.5, Color32::BLACK), egui::StrokeKind::Inside);
                p.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, -3.0), Vec2::new(6.0, 2.0)), 0.0, Color32::from_rgb(255, 200, 70));
                p.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(4.0, 2.0)), 0.0, Color32::from_rgb(255, 200, 70));
                p.rect_filled(Rect::from_center_size(c + Vec2::new(0.0, 4.5), Vec2::new(6.0, 1.5)), 0.0, Color32::from_rgb(230, 165, 50));
            }
        }
    }
    resp.on_hover_text(tooltip)
}

/// Exact Minecraft Java Edition stone slider bar (dark track + movable stone thumb).
fn mc_slider_f32(ui: &mut egui::Ui, label: &str, value: &mut f32, min: f32, max: f32, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click_and_drag());
    let mut changed = false;
    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let t = ((pos.x - rect.left() - 4.0) / (rect.width() - 8.0).max(1.0)).clamp(0.0, 1.0);
        let new_val = min + t * (max - min);
        if (new_val - *value).abs() > 1e-4 {
            *value = new_val;
            changed = true;
        }
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hovered = resp.hovered() || resp.dragged();
        // Dark recessed slider track
        p.rect_filled(rect, 0.0, Color32::BLACK);
        let inner = rect.shrink(1.0);
        p.rect_filled(inner, 0.0, Color32::from_rgb(56, 56, 56));
        p.line_segment([inner.left_top(), inner.right_top()], Stroke::new(1.5, Color32::from_rgb(32, 32, 32)));
        // Movable Minecraft stone knob
        let t = ((*value - min) / (max - min).max(1e-4)).clamp(0.0, 1.0);
        let knob_w = 10.0;
        let kx = inner.left() + t * (inner.width() - knob_w);
        let knob = Rect::from_min_size(Pos2::new(kx, rect.top()), Vec2::new(knob_w, rect.height()));
        let text_col = paint_mc_button_bg(p, knob, hovered, resp.dragged());
        draw_mc_text(p, rect.center(), Align2::CENTER_CENTER, label, 13.5, text_col);
    }
    changed
}

/// Paints the authentic Minecraft Java Edition full-screen sub-menu backdrop:
/// real tiled `dirt.png` (`options_background.png` look!) darkened on header/footer,
/// deep sunken dark-dirt scroll region in the middle with top/bottom drop-shadow fades!
fn paint_mc_subscreen_chrome(
    ctx: &egui::Context,
    dirt_tex: Option<&TextureHandle>,
    title: &str,
    subtitle: Option<&str>,
) -> (Rect, Rect) {
    let screen = ctx.content_rect();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("mc_sub_chrome")));
    let header_h = if subtitle.is_some() { 54.0 } else { 42.0 };
    let footer_h = 48.0;

    let header = Rect::from_min_max(screen.min, Pos2::new(screen.right(), screen.top() + header_h));
    let body = Rect::from_min_max(
        Pos2::new(screen.left(), header.bottom()),
        Pos2::new(screen.right(), screen.bottom() - footer_h),
    );
    let footer = Rect::from_min_max(Pos2::new(screen.left(), body.bottom()), screen.max);

    let tile_dirt = |rect: Rect, tint: Color32| {
        if let Some(tex) = dirt_tex {
            let tile = 32.0;
            let u1 = rect.width() / tile;
            let v1 = rect.height() / tile;
            p.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(u1, v1)), tint);
        } else {
            p.rect_filled(rect, 0.0, tint);
        }
    };

    // Real Minecraft Java tiled dirt background: medium-dark header/footer, deep sunken center!
    tile_dirt(header, Color32::from_rgb(76, 76, 76));
    tile_dirt(body, Color32::from_rgb(38, 38, 38));
    tile_dirt(footer, Color32::from_rgb(76, 76, 76));

    // Classic Minecraft top & bottom recessed shadow bands inside the scroll area
    p.rect_filled(
        Rect::from_min_size(body.min, Vec2::new(body.width(), 6.0)),
        0.0,
        Color32::from_black_alpha(130),
    );
    p.rect_filled(
        Rect::from_min_size(Pos2::new(body.left(), body.bottom() - 6.0), Vec2::new(body.width(), 6.0)),
        0.0,
        Color32::from_black_alpha(130),
    );
    p.line_segment([header.left_bottom(), header.right_bottom()], Stroke::new(2.0, Color32::BLACK));
    p.line_segment([footer.left_top(), footer.right_top()], Stroke::new(2.0, Color32::BLACK));

    draw_mc_text(
        &p,
        Pos2::new(screen.center().x, header.top() + if subtitle.is_some() { 18.0 } else { 21.0 }),
        Align2::CENTER_CENTER,
        title,
        18.0,
        Color32::WHITE,
    );
    if let Some(sub) = subtitle {
        draw_mc_text(
            &p,
            Pos2::new(screen.center().x, header.top() + 38.0),
            Align2::CENTER_CENTER,
            sub,
            12.0,
            Color32::from_gray(205),
        );
    }
    (body, footer)
}

fn fmt_downloads(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M DLs", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K DLs", n as f64 / 1_000.0)
    } else {
        format!("{n} DLs")
    }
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
            let tex = ctx.load_texture(format!("pack_icon_{}", pack.name), ci, egui::TextureOptions::NEAREST);
            st.pack_icons.insert(pack.path.clone(), tex);
        }
    }
}

/// Draws the unified Minecraft Java Edition Main Menu, Pause Menu, or sub-page.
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
    view_bobbing: &mut bool,
    fresh_animations: &mut bool,
    safe_area_pct: &mut f32,
    show_debug: &mut bool,
    show_prompts: &mut bool,
    logo_tex: Option<&TextureHandle>,
    dirt_tex: Option<&TextureHandle>,
    skin_preview_tex: Option<&TextureHandle>,
    lore: &Lore,
    journal: &[(String, usize)],
    resonance: SteleResonance,
    elapsed_secs: f32,
    fps_now: u32,
) -> MainMenuAction {
    ensure_pack_icons(ctx, st);
    // Track Minecraft Dungeons-style smooth page-transition animation
    if st.page != st.last_page {
        st.last_page = st.page;
        st.page_enter_time = elapsed_secs;
    }
    let page_t = ((elapsed_secs - st.page_enter_time) / 0.24).clamp(0.0, 1.0);
    let ease_out = 1.0 - (1.0 - page_t).powi(3);
    let slide_y = (1.0 - ease_out) * 18.0;

    // Subtle Minecraft Dungeons floating amber embers on Title & Pause screens
    if matches!(st.page, MenuPage::Title | MenuPage::Pause) {
        let screen = ctx.content_rect();
        let mp = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("dungeons_motes")));
        for i in 0..18 {
            let fi = i as f32;
            let x_frac = (fi * 0.618_034 + (elapsed_secs * 0.015 * (1.0 + (i % 3) as f32))).fract();
            let y_frac = 1.0 - ((fi * 0.37 + elapsed_secs * (0.04 + (i % 4) as f32 * 0.015)).fract());
            let px = screen.left() + x_frac * screen.width();
            let py = screen.top() + y_frac * screen.height();
            let alpha = ((y_frac * (1.0 - y_frac) * 4.0) * 140.0).clamp(0.0, 140.0) as u8;
            let sz = 2.0 + (i % 3) as f32;
            mp.rect_filled(
                Rect::from_center_size(Pos2::new(px, py), Vec2::splat(sz)),
                0.0,
                Color32::from_rgba_unmultiplied(255, 210, 95, alpha),
            );
        }
    }

    let mut act = MainMenuAction::default();

    match st.page {
        MenuPage::Title => draw_title(ctx, st, logo_tex, elapsed_secs, slide_y, &mut act),
        MenuPage::Pause => draw_pause(ctx, st, mode, resonance, fps_now, slide_y, &mut act),
        MenuPage::Worlds => draw_worlds(ctx, st, dirt_tex, in_game_overlay, &mut act),
        MenuPage::CreateWorld => draw_create_world(ctx, st, dirt_tex, season_override, &mut act),
        MenuPage::Mods => draw_mods(ctx, st, dirt_tex, in_game_overlay, hud_mods, fresh_animations, &mut act),
        MenuPage::ResourcePacks => draw_resource_packs(ctx, st, dirt_tex, in_game_overlay, &mut act),
        MenuPage::Shaders => draw_shaders(ctx, st, dirt_tex, in_game_overlay, &mut act),
        MenuPage::Skin => draw_skin(ctx, st, dirt_tex, in_game_overlay, camera_view, skin_preview_tex, &mut act),
        MenuPage::Codex => draw_codex(ctx, st, dirt_tex, in_game_overlay, lore, journal, resonance),
        MenuPage::Options => draw_options(ctx, st, dirt_tex, in_game_overlay, settings, fps_now, &mut act),
        MenuPage::VideoSettings => draw_video_settings(
            ctx,
            st,
            dirt_tex,
            settings,
            perf_mode,
            season_override,
            view_bobbing,
            safe_area_pct,
            show_debug,
            show_prompts,
            fps_now,
            &mut act,
        ),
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
    slide_y: f32,
    act: &mut MainMenuAction,
) {
    let screen = ctx.content_rect();
    let fg = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("title_footer")));
    draw_mc_text(
        &fg,
        Pos2::new(screen.left() + 10.0, screen.bottom() - 8.0),
        Align2::LEFT_BOTTOM,
        &format!("Loredrop {VERSION_STR} (Xbox Edition)"),
        13.0,
        Color32::WHITE,
    );
    draw_mc_text(
        &fg,
        Pos2::new(screen.right() - 10.0, screen.bottom() - 8.0),
        Align2::RIGHT_BOTTOM,
        "Chronicle of the Hollow",
        13.0,
        Color32::WHITE,
    );

    egui::Area::new(egui::Id::unique("mc_title_stack"))
        .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, -6.0 + slide_y))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                let logo_w = (screen.width() * 0.48).clamp(300.0, 460.0);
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
                    let (r, _) = ui.allocate_exact_size(Vec2::new(logo_w, 80.0), Sense::hover());
                    draw_mc_text(ui.painter(), r.center() - Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, "LOREDROP", 44.0, Color32::from_gray(225));
                    draw_mc_text(ui.painter(), r.center() + Vec2::new(0.0, 22.0), Align2::CENTER_CENTER, "XBOX EDITION", 17.0, Color32::WHITE);
                    r
                };

                let splash_idx = ((elapsed_secs / 10.0) as usize) % SPLASHES.len();
                let pulse = 1.0 + (elapsed_secs * 5.2).sin().abs() * 0.08;
                draw_mc_text(
                    ui.painter(),
                    Pos2::new(logo_rect.right() + 6.0, logo_rect.bottom() + 4.0),
                    Align2::RIGHT_TOP,
                    SPLASHES[splash_idx],
                    14.0 * pulse,
                    Color32::from_rgb(255, 255, 0),
                );

                ui.add_space(26.0);

                // Exact Minecraft Java Edition proportions (320×28)
                let bw = 320.0;
                let bh = 28.0;
                let needs_pack = st.available_packs.is_empty();
                if needs_pack {
                    let (nr, _) = ui.allocate_exact_size(Vec2::new(bw, 20.0), Sense::hover());
                    draw_mc_text(
                        ui.painter(),
                        nr.center(),
                        Align2::CENTER_CENTER,
                        "Download a Texture Pack from Modrinth to play!",
                        13.0,
                        Color32::from_rgb(255, 235, 95),
                    );
                    ui.add_space(4.0);
                }

                if mc_button(ui, if needs_pack { "Singleplayer (Pack Required)" } else { "Singleplayer" }, bw, bh).clicked() {
                    if needs_pack {
                        st.pack_gate_notice = true;
                        st.pack_tab = PackTab::Modrinth;
                        st.page = MenuPage::ResourcePacks;
                        if st.modrinth_results.is_empty() && !st.modrinth_busy {
                            act.modrinth_search = Some(String::new());
                        }
                    } else {
                        st.page = MenuPage::Worlds;
                    }
                }
                ui.add_space(5.0);
                if mc_button(ui, "Mods", bw, bh).clicked() {
                    st.page = MenuPage::Mods;
                }
                ui.add_space(5.0);
                if mc_button(ui, "Resource Packs & Modrinth", bw, bh).clicked() {
                    st.pack_tab = if needs_pack { PackTab::Modrinth } else { PackTab::Installed };
                    st.page = MenuPage::ResourcePacks;
                    if needs_pack && st.modrinth_results.is_empty() && !st.modrinth_busy {
                        act.modrinth_search = Some(String::new());
                    }
                }

                ui.add_space(8.0);

                // 3 square pixel-art icon buttons (matching the screenshot!)
                ui.allocate_ui(Vec2::new(98.0, 28.0), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        if mc_icon_button(ui, 0, "Skin Dressing Room").clicked() {
                            st.page = MenuPage::Skin;
                        }
                        if mc_icon_button(ui, 1, "Browse Modrinth Resource Packs").clicked() {
                            st.pack_tab = PackTab::Modrinth;
                            st.page = MenuPage::ResourcePacks;
                            if st.modrinth_results.is_empty() && !st.modrinth_busy {
                                act.modrinth_search = Some(String::new());
                            }
                        }
                        if mc_icon_button(ui, 2, "Chronicle of the Hollow (Lore Codex)").clicked() {
                            st.page = MenuPage::Codex;
                        }
                    });
                });

                ui.add_space(8.0);

                // Bottom split row: [ Options... ] [ Quick Play ]
                ui.allocate_ui(Vec2::new(bw, bh), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let half = (bw - 8.0) * 0.5;
                        if mc_button(ui, "Options...", half, bh).clicked() {
                            st.page = MenuPage::Options;
                        }
                        if mc_button(ui, "Quick Play", half, bh).clicked() {
                            if needs_pack {
                                st.pack_gate_notice = true;
                                st.pack_tab = PackTab::Modrinth;
                                st.page = MenuPage::ResourcePacks;
                                if st.modrinth_results.is_empty() && !st.modrinth_busy {
                                    act.modrinth_search = Some(String::new());
                                }
                            } else if let Some(w) = st.worlds.first() {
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
    slide_y: f32,
    act: &mut MainMenuAction,
) {
    let screen = ctx.content_rect();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("mc_pause_bg")));
    p.rect_filled(screen, 0.0, Color32::from_black_alpha(150));

    let fg = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("pause_footer")));
    draw_mc_text(
        &fg,
        Pos2::new(screen.left() + 10.0, screen.bottom() - 8.0),
        Align2::LEFT_BOTTOM,
        &format!("Loredrop {VERSION_STR} · {fps_now} FPS · {}", resonance.title),
        13.0,
        Color32::WHITE,
    );

    egui::Area::new(egui::Id::unique("mc_pause_stack"))
        .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, slide_y))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                let (tr, _) = ui.allocate_exact_size(Vec2::new(320.0, 28.0), Sense::hover());
                draw_mc_text(ui.painter(), tr.center(), Align2::CENTER_CENTER, "Game Menu", 18.0, Color32::WHITE);
                ui.add_space(12.0);

                let bw = 320.0;
                let bh = 28.0;
                let half = (bw - 8.0) * 0.5;

                if mc_button(ui, "Back to Game", bw, bh).clicked() {
                    act.return_to_game = true;
                }
                ui.add_space(6.0);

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
                ui.add_space(5.0);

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
                ui.add_space(5.0);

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
                ui.add_space(5.0);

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
// 3. SINGLEPLAYER WORLDS SCREEN (Unified Minecraft Chrome)
// ---------------------------------------------------------------------------

fn draw_worlds(ctx: &egui::Context, st: &mut MainMenuState, dirt_tex: Option<&TextureHandle>, in_game: bool, act: &mut MainMenuAction) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    let (body, footer) = paint_mc_subscreen_chrome(ctx, dirt_tex, "Select World", None);

    egui::Area::new(egui::Id::unique("mc_worlds_body"))
        .fixed_pos(Pos2::new(body.center().x - 310.0, body.top() + 12.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(620.0);
            ui.columns(2, |cols| {
                cols[0].label(RichText::new("Saved Worlds").strong().color(Color32::WHITE));
                cols[0].add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("worlds_list")
                    .max_height((body.height() - 60.0).max(160.0))
                    .show(&mut cols[0], |ui| {
                        if st.worlds.is_empty() {
                            ui.label(RichText::new("No saved worlds yet.\nCreate one on the right!").color(Color32::from_gray(175)));
                        }
                        for (idx, w) in st.worlds.iter().enumerate() {
                            let selected = st.selected_world == Some(idx);
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(286.0, 44.0), Sense::click());
                            if resp.clicked() {
                                st.selected_world = Some(idx);
                            }
                            let p = ui.painter();
                            if selected {
                                p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 180));
                                p.rect_stroke(r, 0.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
                            } else if resp.hovered() {
                                p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(255, 255, 255, 18));
                            }
                            draw_mc_text(p, r.left_top() + Vec2::new(8.0, 13.0), Align2::LEFT_CENTER, &w.id, 14.5, Color32::WHITE);
                            let day = w.time_ticks / 24_000 + 1;
                            draw_mc_text(
                                p,
                                r.left_top() + Vec2::new(8.0, 31.0),
                                Align2::LEFT_CENTER,
                                &format!("Day {day} · Seed {}", w.seed as i64),
                                11.5,
                                Color32::from_gray(175),
                            );
                            ui.add_space(3.0);
                        }
                    });

                cols[1].label(RichText::new("Create New World").strong().color(Color32::from_rgb(255, 255, 160)));
                cols[1].add_space(8.0);
                cols[1].label(RichText::new("World Name").size(12.5).color(Color32::from_gray(200)));
                cols[1].add_sized([280.0, 26.0], egui::TextEdit::singleline(&mut st.new_world_name));
                cols[1].add_space(6.0);
                cols[1].label(RichText::new("Seed (optional)").size(12.5).color(Color32::from_gray(200)));
                cols[1].add_sized([280.0, 26.0], egui::TextEdit::singleline(&mut st.new_world_seed));
                cols[1].add_space(8.0);
                let mode_txt = if st.new_world_creative { "Game Mode: Creative" } else { "Game Mode: Survival" };
                if mc_button(&mut cols[1], mode_txt, 280.0, 28.0).clicked() {
                    st.new_world_creative = !st.new_world_creative;
                }
                cols[1].add_space(8.0);
                if mc_button(&mut cols[1], "Create New World", 280.0, 28.0).clicked() {
                    let seed = st.new_world_seed.trim().parse::<i64>().ok().map(|s| s as u64);
                    act.create_world = Some((st.new_world_name.clone(), seed, st.new_world_creative));
                }
            });
        });

    egui::Area::new(egui::Id::unique("mc_worlds_footer"))
        .fixed_pos(Pos2::new(footer.center().x - 244.0, footer.center().y - 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if let Some(idx) = st.selected_world
                    && let Some(w) = st.worlds.get(idx)
                {
                    let dir = w.dir.clone();
                    if mc_button(ui, "Play Selected World", 160.0, 28.0).clicked() {
                        act.play_world = Some(dir.clone());
                    }
                    if mc_button(ui, "Delete", 74.0, 28.0).clicked() {
                        act.delete_world = Some(dir);
                    }
                } else {
                    let _ = mc_button(ui, "Select a World", 242.0, 28.0);
                }
                if mc_button(ui, "Create New World", 148.0, 28.0).clicked() {
                    st.create_world_tab = 0;
                    st.page = MenuPage::CreateWorld;
                }
                if mc_button(ui, "Cancel", 90.0, 28.0).clicked() {
                    st.page = back_page;
                }
            });
        });
}

// ---------------------------------------------------------------------------
// 4. DEDICATED MODS SCREEN (All Stone Toggle Buttons!)
// ---------------------------------------------------------------------------

fn draw_mods(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    dirt_tex: Option<&TextureHandle>,
    in_game: bool,
    hud_mods: &mut HudMods,
    fresh_animations: &mut bool,
    act: &mut MainMenuAction,
) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    let (body, footer) = paint_mc_subscreen_chrome(
        ctx,
        dirt_tex,
        "Mods — Loredrop Client Modules",
        Some("Toggle modular HUD, Phase 15 gameplay mods & hot-reloadable data packs"),
    );

    egui::Area::new(egui::Id::unique("mc_mods_body"))
        .fixed_pos(Pos2::new(body.center().x - 244.0, body.top() + 12.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let bw = 240.0;
            let bh = 26.0;
            let pairs: [(&str, &mut bool, &str, &mut bool); 6] = [
                ("Armor HUD", &mut hud_mods.armor_hud, "FPS & TPS Pill", &mut hud_mods.fps_pill),
                ("Coords (XYZ)", &mut hud_mods.coords_pill, "Clock & Season", &mut hud_mods.clock_pill),
                ("WAILA Target", &mut hud_mods.target_block_hud, "Live Minimap", &mut hud_mods.minimap),
                ("Dynamic Torch Light", &mut hud_mods.dynamic_lights, "Vein Miner (Sneak)", &mut hud_mods.vein_miner),
                ("Controller Rumble", &mut hud_mods.rumble, "Fresh Animations", fresh_animations),
                ("Fullbright", &mut hud_mods.fullbright, "OptiFine Zoom", &mut hud_mods.zoom),
            ];
            for (l1, f1, l2, f2) in pairs {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let t1 = format!("{l1}: {}", if *f1 { "ON" } else { "OFF" });
                    if mc_button(ui, &t1, bw, bh).clicked() {
                        *f1 = !*f1;
                    }
                    let t2 = format!("{l2}: {}", if *f2 { "ON" } else { "OFF" });
                    if mc_button(ui, &t2, bw, bh).clicked() {
                        *f2 = !*f2;
                    }
                });
                ui.add_space(5.0);
            }
            // Phase 13: HUD Layout switcher + Hot-Reload Data Packs
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let layout_lbl = format!("HUD Layout: {}", hud_mods.layout.label());
                if mc_button(ui, &layout_lbl, bw, bh).clicked() {
                    hud_mods.layout = hud_mods.layout.next();
                }
                let dp_lbl = format!("Reload Data Packs ({})", st.datapacks.len());
                if mc_button(ui, &dp_lbl, bw, bh).clicked() {
                    act.reload_datapacks = true;
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new(&st.datapacks_status).size(11.5).color(Color32::from_gray(195)));
        });

    egui::Area::new(egui::Id::unique("mc_mods_footer"))
        .fixed_pos(Pos2::new(footer.center().x - 100.0, footer.center().y - 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if mc_button(ui, "Done", 200.0, 28.0).clicked() {
                st.page = back_page;
            }
        });
}

// ---------------------------------------------------------------------------
// 5. FULL-LIST RESOURCE PACKS + MODRINTH BROWSER (Unified Minecraft Chrome)
// ---------------------------------------------------------------------------

fn draw_resource_packs(ctx: &egui::Context, st: &mut MainMenuState, dirt_tex: Option<&TextureHandle>, in_game: bool, act: &mut MainMenuAction) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    let (body, footer) = paint_mc_subscreen_chrome(
        ctx,
        dirt_tex,
        "Select Resource Packs",
        Some("Supports .zip packs, .mcmeta animations, Fresh Animations (CEM), items & mobs"),
    );

    egui::Area::new(egui::Id::unique("mc_packs_body"))
        .fixed_pos(Pos2::new(body.center().x - 340.0, body.top() + 8.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(680.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if mc_button(
                    ui,
                    if st.pack_tab == PackTab::Installed { "> Installed & Stack <" } else { "Installed & Stack" },
                    200.0,
                    26.0,
                )
                .clicked()
                {
                    st.pack_tab = PackTab::Installed;
                }
                if mc_button(
                    ui,
                    if st.pack_tab == PackTab::Modrinth { "> Browse Modrinth <" } else { "Browse Modrinth" },
                    200.0,
                    26.0,
                )
                .clicked()
                {
                    st.pack_tab = PackTab::Modrinth;
                    if st.modrinth_results.is_empty() && !st.modrinth_busy {
                        act.modrinth_search = Some(st.modrinth_query.clone());
                    }
                }
            });
            ui.add_space(6.0);

            let list_h = (body.height() - 68.0).max(160.0);

            if st.pack_tab == PackTab::Installed {
                let mut add_path: Option<PathBuf> = None;
                let mut remove_idx: Option<usize> = None;
                let mut move_up: Option<usize> = None;
                let mut move_down: Option<usize> = None;

                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        ui.label(RichText::new("Available").strong().color(Color32::WHITE));
                    });
                    egui::ScrollArea::vertical().id_salt("avail_packs_list").max_height(list_h).show(
                        &mut cols[0],
                        |ui| {
                            let mut any = false;
                            for p in &st.available_packs {
                                if st.selected_packs.contains(&p.path) {
                                    continue;
                                }
                                any = true;
                                egui::Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 120))
                                    .stroke(Stroke::new(1.0, Color32::from_gray(72)))
                                    .inner_margin(5.0)
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            if let Some(icon) = st.pack_icons.get(&p.path) {
                                                ui.image((icon.id(), Vec2::splat(32.0)));
                                            }
                                            ui.vertical(|ui| {
                                                ui.label(RichText::new(&p.name).strong().color(Color32::WHITE));
                                                let desc = if p.description.is_empty() {
                                                    if p.is_zip { "Minecraft .zip Pack" } else { "Folder Pack" }
                                                } else {
                                                    p.description.as_str()
                                                };
                                                ui.label(RichText::new(desc).size(11.0).color(Color32::from_gray(175)));
                                            });
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if mc_button(ui, "▶", 26.0, 24.0).clicked() {
                                                    add_path = Some(p.path.clone());
                                                }
                                            });
                                        });
                                    });
                                ui.add_space(3.0);
                            }
                            if !any {
                                ui.label(RichText::new("No unselected packs.\nUse 'Browse Modrinth' to download!").color(Color32::from_gray(165)));
                            }
                        },
                    );

                    cols[1].vertical_centered(|ui| {
                        ui.label(RichText::new("Selected (Top = Highest Priority)").strong().color(Color32::from_rgb(255, 255, 160)));
                    });
                    egui::ScrollArea::vertical().id_salt("sel_packs_list").max_height(list_h).show(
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
                                    .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 150))
                                    .stroke(Stroke::new(1.5, Color32::from_gray(130)))
                                    .inner_margin(5.0)
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            if mc_button(ui, "◀", 24.0, 24.0).clicked() {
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
                                ui.add_space(3.0);
                            }
                            egui::Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 110))
                                .stroke(Stroke::new(1.0, Color32::from_gray(68)))
                                .inner_margin(5.0)
                                .show(ui, |ui| {
                                    ui.label(RichText::new("Default (Loredrop 16×16)").strong().color(Color32::from_gray(220)));
                                    ui.label(RichText::new("Built-in crisp pixel-art textures").size(11.0).color(Color32::from_gray(155)));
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
                ui.horizontal(|ui| {
                    ui.add_sized([180.0, 26.0], egui::TextEdit::singleline(&mut st.modrinth_query));
                    if mc_button(ui, "Search", 74.0, 26.0).clicked() && !st.modrinth_busy {
                        act.modrinth_search = Some(st.modrinth_query.clone());
                    }
                    for quick in ["Fresh Animations", "Faithful", "32x", "Medieval", "PvP"] {
                        let w = if quick.len() > 10 { 126.0 } else { 66.0 };
                        if mc_button(ui, quick, w, 26.0).clicked() && !st.modrinth_busy {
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
                egui::ScrollArea::vertical().id_salt("modrinth_full_list").max_height(list_h - 30.0).show(ui, |ui| {
                    for hit in &st.modrinth_results {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 130))
                            .stroke(Stroke::new(1.0, Color32::from_gray(75)))
                            .inner_margin(6.0)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(format!("{}  (by {} · {})", hit.title, hit.author, fmt_downloads(hit.downloads)))
                                                .strong()
                                                .color(Color32::WHITE),
                                        );
                                        let short_desc: String = hit.description.chars().take(90).collect();
                                        ui.label(RichText::new(short_desc).size(11.5).color(Color32::from_gray(180)));
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if !st.modrinth_busy && mc_button(ui, "Download", 92.0, 26.0).clicked() {
                                            act.modrinth_download = Some((hit.project_id.clone(), hit.slug.clone()));
                                        }
                                    });
                                });
                            });
                        ui.add_space(3.0);
                    }
                });
            }
        });

    egui::Area::new(egui::Id::unique("mc_packs_footer"))
        .fixed_pos(Pos2::new(footer.center().x - 194.0, footer.center().y - 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if mc_button(ui, "Done (Apply Packs)", 210.0, 28.0).clicked() {
                    act.apply_resource_packs = true;
                    st.page = back_page;
                }
                if mc_button(ui, "Cancel", 170.0, 28.0).clicked() {
                    st.page = back_page;
                }
            });
        });
}

// ---------------------------------------------------------------------------
// 5B. REAL IRIS SHADER PACKS SCREEN (Downloaded .zip Packs ONLY + Modrinth)
// ---------------------------------------------------------------------------

fn active_shader_label(st: &MainMenuState) -> String {
    match &st.active_shader_pack {
        None => "Off (Vanilla)".into(),
        Some(p) => p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("shader.zip")
            .to_string(),
    }
}

fn draw_shaders(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    dirt_tex: Option<&TextureHandle>,
    in_game: bool,
    act: &mut MainMenuAction,
) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Options };
    let active_name = active_shader_label(st);
    let (body, footer) = paint_mc_subscreen_chrome(
        ctx,
        dirt_tex,
        "Iris Shader Packs",
        Some(&format!("Active: {active_name}  ·  {}", st.iris_status.trim_start_matches("Off (Vanilla) · ").trim_start_matches("Off (Vanilla) — "))),
    );

    egui::Area::new(egui::Id::unique("mc_shaders_body"))
        .fixed_pos(Pos2::new(body.center().x - 340.0, body.top() + 8.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(680.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if mc_button(
                    ui,
                    if st.shader_tab == PackTab::Installed {
                        "> Downloaded (.zip) <"
                    } else {
                        "Downloaded (.zip)"
                    },
                    210.0,
                    26.0,
                )
                .clicked()
                {
                    st.shader_tab = PackTab::Installed;
                }
                if mc_button(
                    ui,
                    if st.shader_tab == PackTab::Modrinth {
                        "> Browse Modrinth Shaders <"
                    } else {
                        "Browse Modrinth Shaders"
                    },
                    240.0,
                    26.0,
                )
                .clicked()
                {
                    st.shader_tab = PackTab::Modrinth;
                    if st.modrinth_shader_results.is_empty() && !st.modrinth_shader_busy {
                        act.modrinth_shader_search = Some(st.modrinth_shader_query.clone());
                    }
                }
            });
            ui.add_space(6.0);
            let list_h = (body.height() - 68.0).max(160.0);

            if st.shader_tab == PackTab::Installed {
                egui::ScrollArea::vertical().id_salt("shaders_installed_list").max_height(list_h).show(ui, |ui| {
                    // Row 0: Off (Vanilla) — always available, zero fake preinstalled presets!
                    let is_off = st.active_shader_pack.is_none();
                    egui::Frame::new()
                        .fill(if is_off {
                            Color32::from_rgba_unmultiplied(28, 36, 56, 210)
                        } else {
                            Color32::from_rgba_unmultiplied(0, 0, 0, 145)
                        })
                        .stroke(Stroke::new(
                            if is_off { 2.0 } else { 1.0 },
                            if is_off { Color32::from_rgb(255, 255, 160) } else { Color32::from_gray(75) },
                        ))
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    let title = if is_off {
                                        "Shaders: OFF (Vanilla Classic)  [ACTIVE]"
                                    } else {
                                        "Shaders: OFF (Vanilla Classic)"
                                    };
                                    ui.label(
                                        RichText::new(title).size(14.5).strong().color(if is_off {
                                            Color32::from_rgb(255, 255, 160)
                                        } else {
                                            Color32::WHITE
                                        }),
                                    );
                                    ui.label(
                                        RichText::new("Disable Iris shaders and render pure Vanilla Minecraft lighting")
                                            .size(11.5)
                                            .color(Color32::from_gray(185)),
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if mc_button(ui, if is_off { "Enabled" } else { "Disable" }, 92.0, 26.0).clicked()
                                        && !is_off
                                    {
                                        act.select_shader_pack = Some(None);
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);

                    if st.shaderpacks.is_empty() {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 145))
                            .stroke(Stroke::new(1.0, Color32::from_gray(80)))
                            .inner_margin(12.0)
                            .show(ui, |ui| {
                                ui.set_min_width(640.0);
                                ui.label(
                                    RichText::new("No downloaded Iris .zip shaderpacks in LocalState\\shaderpacks\\ yet.")
                                        .size(13.5)
                                        .strong()
                                        .color(Color32::from_rgb(255, 235, 140)),
                                );
                                ui.add_space(6.0);
                                if mc_button(ui, "Open Modrinth Shaders Browser...", 260.0, 28.0).clicked() {
                                    st.shader_tab = PackTab::Modrinth;
                                    if st.modrinth_shader_results.is_empty() && !st.modrinth_shader_busy {
                                        act.modrinth_shader_search = Some(st.modrinth_shader_query.clone());
                                    }
                                }
                            });
                    } else {
                        ui.label(
                            RichText::new(format!(
                                "Downloaded Iris .zip Shaderpacks ({} in LocalState\\shaderpacks\\)",
                                st.shaderpacks.len()
                            ))
                            .strong()
                            .color(Color32::from_rgb(175, 225, 175)),
                        );
                        ui.add_space(4.0);
                        for path in &st.shaderpacks {
                            let active = st.active_shader_pack.as_ref() == Some(path);
                            let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("shader.zip");
                            let kb = std::fs::metadata(path).map(|m| (m.len() / 1024).max(1)).unwrap_or(1);
                            egui::Frame::new()
                                .fill(if active {
                                    Color32::from_rgba_unmultiplied(28, 36, 56, 210)
                                } else {
                                    Color32::from_rgba_unmultiplied(0, 0, 0, 145)
                                })
                                .stroke(Stroke::new(
                                    if active { 2.0 } else { 1.0 },
                                    if active { Color32::from_rgb(255, 255, 160) } else { Color32::from_gray(80) },
                                ))
                                .inner_margin(8.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            let title = if active {
                                                format!("{fname}  [ACTIVE]")
                                            } else {
                                                fname.to_string()
                                            };
                                            ui.label(
                                                RichText::new(title).size(14.5).strong().color(if active {
                                                    Color32::from_rgb(255, 255, 160)
                                                } else {
                                                    Color32::WHITE
                                                }),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "Iris .zip archive ({kb} KB) · Real shaders.properties + GLSL->WGSL + 2048px Shadows"
                                                ))
                                                .size(11.5)
                                                .color(Color32::from_gray(180)),
                                            );
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if mc_button(ui, if active { "Enabled" } else { "Apply" }, 92.0, 26.0)
                                                .clicked()
                                                && !active
                                            {
                                                act.select_shader_pack = Some(Some(path.clone()));
                                            }
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    ui.add_sized([160.0, 26.0], egui::TextEdit::singleline(&mut st.modrinth_shader_query));
                    if mc_button(ui, "Search", 70.0, 26.0).clicked() && !st.modrinth_shader_busy {
                        act.modrinth_shader_search = Some(st.modrinth_shader_query.clone());
                    }
                    for quick in ["Complementary", "Makeup", "BSL", "Bliss", "Solas"] {
                        let w = if quick.len() > 8 { 112.0 } else { 62.0 };
                        if mc_button(ui, quick, w, 26.0).clicked() && !st.modrinth_shader_busy {
                            st.modrinth_shader_query = quick.into();
                            act.modrinth_shader_search = Some(quick.into());
                        }
                    }
                });
                ui.label(
                    RichText::new(&st.modrinth_shader_status)
                        .size(12.0)
                        .color(if st.modrinth_shader_busy { Color32::YELLOW } else { Color32::from_rgb(165, 225, 165) }),
                );
                egui::ScrollArea::vertical().id_salt("modrinth_shaders_list").max_height(list_h - 32.0).show(ui, |ui| {
                    for hit in &st.modrinth_shader_results {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 145))
                            .stroke(Stroke::new(1.0, Color32::from_gray(75)))
                            .inner_margin(6.0)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(format!("{}  (by {} · {})", hit.title, hit.author, fmt_downloads(hit.downloads)))
                                                .strong()
                                                .color(Color32::WHITE),
                                        );
                                        let short_desc: String = hit.description.chars().take(90).collect();
                                        ui.label(RichText::new(short_desc).size(11.5).color(Color32::from_gray(180)));
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if !st.modrinth_shader_busy && mc_button(ui, "Download", 92.0, 26.0).clicked() {
                                            act.modrinth_shader_download = Some((hit.project_id.clone(), hit.slug.clone()));
                                        }
                                    });
                                });
                            });
                        ui.add_space(3.0);
                    }
                });
            }
        });

    egui::Area::new(egui::Id::unique("mc_shaders_footer"))
        .fixed_pos(Pos2::new(footer.center().x - 100.0, footer.center().y - 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if mc_button(ui, "Done", 200.0, 28.0).clicked() {
                st.page = back_page;
            }
        });
}

// ---------------------------------------------------------------------------
// 6. SKIN DRESSING ROOM (Unified Minecraft Chrome)
// ---------------------------------------------------------------------------

fn draw_skin(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    dirt_tex: Option<&TextureHandle>,
    in_game: bool,
    camera_view: &mut CameraView,
    skin_preview_tex: Option<&TextureHandle>,
    act: &mut MainMenuAction,
) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    let (body, footer) = paint_mc_subscreen_chrome(ctx, dirt_tex, "Skin Dressing Room", Some("64×64 Minecraft skins & F5 / View 3rd-person camera"));

    egui::Area::new(egui::Id::unique("mc_skin_body"))
        .fixed_pos(Pos2::new(body.center().x - 270.0, body.top() + 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(540.0);
            ui.columns(2, |cols| {
                cols[0].vertical_centered(|ui| {
                    let showing_back = (st.skin_preview_yaw.rem_euclid(360.0) - 180.0).abs() < 90.0;
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(180.0, 200.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 150));
                    p.rect_stroke(rect, 0.0, Stroke::new(1.5, Color32::from_gray(90)), egui::StrokeKind::Inside);

                    if let Some(tex) = skin_preview_tex {
                        let s = 4.4;
                        let cx = rect.center().x;
                        let top = rect.top() + 16.0;
                        let part = |dst: Rect, u0: f32, v0: f32, u1: f32, v1: f32| {
                            p.image(
                                tex.id(),
                                dst,
                                Rect::from_min_max(Pos2::new(u0 / 64.0, v0 / 64.0), Pos2::new(u1 / 64.0, v1 / 64.0)),
                                Color32::WHITE,
                            );
                        };
                        let (hu, bu, au, lu) = if showing_back { (24.0, 32.0, 52.0, 12.0) } else { (8.0, 20.0, 44.0, 4.0) };
                        part(Rect::from_min_size(Pos2::new(cx - 4.0 * s, top), Vec2::new(8.0 * s, 8.0 * s)), hu, 8.0, hu + 8.0, 16.0);
                        part(Rect::from_min_size(Pos2::new(cx - 4.0 * s, top + 8.0 * s), Vec2::new(8.0 * s, 12.0 * s)), bu, 20.0, bu + 8.0, 32.0);
                        part(Rect::from_min_size(Pos2::new(cx - 8.0 * s, top + 8.0 * s), Vec2::new(4.0 * s, 12.0 * s)), au, 20.0, au + 4.0, 32.0);
                        part(Rect::from_min_size(Pos2::new(cx + 4.0 * s, top + 8.0 * s), Vec2::new(4.0 * s, 12.0 * s)), au, 20.0, au + 4.0, 32.0);
                        part(Rect::from_min_size(Pos2::new(cx - 4.0 * s, top + 20.0 * s), Vec2::new(4.0 * s, 12.0 * s)), lu, 20.0, lu + 4.0, 32.0);
                        part(Rect::from_min_size(Pos2::new(cx, top + 20.0 * s), Vec2::new(4.0 * s, 12.0 * s)), lu, 20.0, lu + 4.0, 32.0);
                    }
                    ui.add_space(6.0);
                    if mc_button(ui, "Flip Front / Back", 160.0, 28.0).clicked() {
                        st.skin_preview_yaw = (st.skin_preview_yaw + 180.0).rem_euclid(360.0);
                    }
                });

                cols[1].label(RichText::new("Select Skin").strong().color(Color32::WHITE));
                cols[1].add_space(4.0);
                for (i, (name, _)) in st.skins.iter().enumerate() {
                    let sel = st.selected_skin == i;
                    let lbl = if sel { format!("> {name} <") } else { name.clone() };
                    if mc_button(&mut cols[1], &lbl, 240.0, 26.0).clicked() && !sel {
                        st.selected_skin = i;
                        act.skin_changed = true;
                    }
                    cols[1].add_space(3.0);
                }
                cols[1].add_space(6.0);
                let cam_lbl = format!("Camera: {}", camera_view.label());
                if mc_button(&mut cols[1], &cam_lbl, 240.0, 28.0).clicked() {
                    *camera_view = camera_view.next();
                }
            });
        });

    egui::Area::new(egui::Id::unique("mc_skin_footer"))
        .fixed_pos(Pos2::new(footer.center().x - 100.0, footer.center().y - 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if mc_button(ui, "Done", 200.0, 28.0).clicked() {
                st.page = back_page;
            }
        });
}

// ---------------------------------------------------------------------------
// 7. LORE CODEX (Unified Minecraft Chrome)
// ---------------------------------------------------------------------------

fn draw_codex(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    dirt_tex: Option<&TextureHandle>,
    in_game: bool,
    lore: &Lore,
    journal: &[(String, usize)],
    resonance: SteleResonance,
) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    let sub = format!(
        "{} ({}/{} Steles) · {}",
        resonance.title, resonance.discovered, resonance.total, resonance.summary
    );
    let (body, footer) = paint_mc_subscreen_chrome(ctx, dirt_tex, "Chronicle of the Hollow — Lore Codex", Some(&sub));

    egui::Area::new(egui::Id::unique("mc_codex_body"))
        .fixed_pos(Pos2::new(body.center().x - 320.0, body.top() + 8.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_width(640.0);
            egui::ScrollArea::vertical()
                .id_salt("codex_scroll")
                .max_height((body.height() - 16.0).max(160.0))
                .show(ui, |ui| {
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
                                .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 130))
                                .stroke(Stroke::new(1.0, if unlocked { col } else { Color32::from_gray(65) }))
                                .inner_margin(6.0)
                                .show(ui, |ui| {
                                    ui.set_min_width(610.0);
                                    if unlocked {
                                        ui.label(RichText::new(*text).size(12.5).color(Color32::from_gray(235)));
                                    } else {
                                        ui.label(
                                            RichText::new(format!("[*] Undiscovered Stele #{}. Explore ruins of this era to awaken its resonance.", idx + 1))
                                                .size(12.0)
                                                .italics()
                                                .color(Color32::from_gray(140)),
                                        );
                                    }
                                });
                            ui.add_space(3.0);
                        }
                        ui.add_space(6.0);
                    }
                });
        });

    egui::Area::new(egui::Id::unique("mc_codex_footer"))
        .fixed_pos(Pos2::new(footer.center().x - 100.0, footer.center().y - 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if mc_button(ui, "Done", 200.0, 28.0).clicked() {
                st.page = back_page;
            }
        });
}

// ---------------------------------------------------------------------------
// 3B. EXACT MINECRAFT JAVA EDITION "CREATE NEW WORLD" (Game | World | More)
// ---------------------------------------------------------------------------

fn draw_create_world(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    dirt_tex: Option<&TextureHandle>,
    season_override: &mut Option<Season>,
    act: &mut MainMenuAction,
) {
    let (body, footer) = paint_mc_subscreen_chrome(ctx, dirt_tex, "Create New World", None);

    egui::Area::new(egui::Id::unique("mc_create_world_body"))
        .fixed_pos(Pos2::new(body.center().x - 165.0, body.top() + 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            // Exact Minecraft Java 3-tab header: [ Game ] [ World ] [ More ]
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (idx, name) in ["Game", "World", "More"].iter().enumerate() {
                    let lbl = if st.create_world_tab == idx { format!("[ {name} ]") } else { (*name).to_string() };
                    if mc_button(ui, &lbl, 106.0, 26.0).clicked() {
                        st.create_world_tab = idx;
                    }
                }
            });
            ui.add_space(16.0);

            match st.create_world_tab {
                0 => {
                    // Tab 1: Game
                    ui.label(RichText::new("World Name").size(13.0).color(Color32::from_gray(215)));
                    ui.add_sized([330.0, 28.0], egui::TextEdit::singleline(&mut st.new_world_name));
                    ui.add_space(12.0);
                    let gm = if st.new_world_creative { "Game Mode: Creative" } else { "Game Mode: Survival" };
                    if mc_button(ui, gm, 330.0, 28.0).clicked() {
                        st.new_world_creative = !st.new_world_creative;
                    }
                    ui.add_space(8.0);
                    let _ = mc_button(ui, "Difficulty: Normal", 330.0, 28.0);
                }
                1 => {
                    // Tab 2: World
                    ui.label(RichText::new("Seed for the World Generator").size(13.0).color(Color32::from_gray(215)));
                    ui.add_sized([330.0, 28.0], egui::TextEdit::singleline(&mut st.new_world_seed));
                    ui.add_space(12.0);
                    let s_lbl = match season_override {
                        None => "Starting Season: Auto".to_string(),
                        Some(s) => format!("Starting Season: {}", s.display_name()),
                    };
                    if mc_button(ui, &s_lbl, 330.0, 28.0).clicked() {
                        *season_override = match season_override {
                            None => Some(Season::Spring),
                            Some(Season::Spring) => Some(Season::Summer),
                            Some(Season::Summer) => Some(Season::Autumn),
                            Some(Season::Autumn) => Some(Season::Winter),
                            Some(Season::Winter) => None,
                        };
                    }
                    ui.add_space(8.0);
                    let _ = mc_button(ui, "World Type: Default (Loredrop Overworld)", 330.0, 28.0);
                }
                _ => {
                    // Tab 3: More
                    if mc_button(ui, "Resource Packs & Modrinth...", 330.0, 28.0).clicked() {
                        st.page = MenuPage::ResourcePacks;
                    }
                    ui.add_space(8.0);
                    if mc_button(ui, "Client Mods & HUD...", 330.0, 28.0).clicked() {
                        st.page = MenuPage::Mods;
                    }
                }
            }
        });

    egui::Area::new(egui::Id::unique("mc_create_world_footer"))
        .fixed_pos(Pos2::new(footer.center().x - 170.0, footer.center().y - 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if mc_button(ui, "Create New World", 170.0, 28.0).clicked() {
                    let seed = st.new_world_seed.trim().parse::<i64>().ok().map(|s| s as u64);
                    act.create_world = Some((st.new_world_name.clone(), seed, st.new_world_creative));
                }
                if mc_button(ui, "Cancel", 162.0, 28.0).clicked() {
                    st.page = MenuPage::Worlds;
                }
            });
        });
}

// ---------------------------------------------------------------------------
// 8. EXACT MINECRAFT JAVA EDITION OPTIONS SCREEN (Top FOV + 2-Column Submenus)
// ---------------------------------------------------------------------------

fn draw_options(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    dirt_tex: Option<&TextureHandle>,
    in_game: bool,
    settings: &mut Settings,
    fps_now: u32,
    act: &mut MainMenuAction,
) {
    let back_page = if in_game { MenuPage::Pause } else { MenuPage::Title };
    let (body, footer) = paint_mc_subscreen_chrome(ctx, dirt_tex, "Options", Some(&format!("Live: {fps_now} FPS")));

    egui::Area::new(egui::Id::unique("mc_options_body"))
        .fixed_pos(Pos2::new(body.center().x - 244.0, body.top() + 18.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let bw = 240.0;
            let bh = 28.0;

            // Exact Minecraft Java Top Row: FOV Slider + Sensitivity Slider
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let fov_lbl = format!("FOV: {:.0}", settings.graphics.fov);
                mc_slider_f32(ui, &fov_lbl, &mut settings.graphics.fov, 60.0, 110.0, bw);
                let mut sens = settings.controls.mouse_sensitivity as f32;
                let s_lbl = format!("Sensitivity: {}%", settings.controls.mouse_sensitivity);
                if mc_slider_f32(ui, &s_lbl, &mut sens, 25.0, 250.0, bw) {
                    settings.controls.mouse_sensitivity = sens.round() as u32;
                }
            });
            ui.add_space(12.0);

            // Row 1: Skin Customization... | Video Settings...
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if mc_button(ui, "Skin Customization...", bw, bh).clicked() {
                    st.page = MenuPage::Skin;
                }
                if mc_button(ui, "Video Settings...", bw, bh).clicked() {
                    st.page = MenuPage::VideoSettings;
                }
            });
            ui.add_space(6.0);

            // Row 2: Resource Packs... | Mods...
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if mc_button(ui, "Resource Packs...", bw, bh).clicked() {
                    st.page = MenuPage::ResourcePacks;
                }
                if mc_button(ui, "Mods & HUD...", bw, bh).clicked() {
                    st.page = MenuPage::Mods;
                }
            });
            ui.add_space(6.0);

            // Row 3: Shader Packs... | Lore Codex...
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if mc_button(ui, "Shader Packs...", bw, bh).clicked() {
                    st.page = MenuPage::Shaders;
                }
                if mc_button(ui, "Lore Codex...", bw, bh).clicked() {
                    st.page = MenuPage::Codex;
                }
            });
        });

    egui::Area::new(egui::Id::unique("mc_options_footer"))
        .fixed_pos(Pos2::new(footer.center().x - 100.0, footer.center().y - 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if mc_button(ui, "Done", 200.0, 28.0).clicked() {
                act.save_settings = true;
                st.page = back_page;
            }
        });
}

// ---------------------------------------------------------------------------
// 9. EXACT MINECRAFT JAVA EDITION VIDEO SETTINGS SCREEN
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn draw_video_settings(
    ctx: &egui::Context,
    st: &mut MainMenuState,
    dirt_tex: Option<&TextureHandle>,
    settings: &mut Settings,
    perf_mode: PerfMode,
    season_override: &mut Option<Season>,
    view_bobbing: &mut bool,
    safe_area_pct: &mut f32,
    show_debug: &mut bool,
    show_prompts: &mut bool,
    fps_now: u32,
    act: &mut MainMenuAction,
) {
    let (body, footer) = paint_mc_subscreen_chrome(ctx, dirt_tex, "Video Settings", Some(&format!("Live: {fps_now} FPS · DirectX 12")));

    egui::Area::new(egui::Id::unique("mc_video_body"))
        .fixed_pos(Pos2::new(body.center().x - 244.0, body.top() + 16.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let bw = 240.0;
            let bh = 28.0;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let mut rd = settings.graphics.render_distance as f32;
                let rd_lbl = format!("Render Distance: {} chunks", settings.graphics.render_distance);
                if mc_slider_f32(ui, &rd_lbl, &mut rd, 4.0, 16.0, bw) {
                    settings.graphics.render_distance = rd.round() as u32;
                }
                if mc_button(ui, &format!("Max Framerate: {}", perf_mode.label()), bw, bh).clicked() {
                    let next = match perf_mode {
                        PerfMode::Fps120 => PerfMode::Vsync,
                        PerfMode::Vsync => PerfMode::Uncapped,
                        PerfMode::Uncapped => PerfMode::Fps120,
                    };
                    act.perf_mode_changed = Some(next);
                }
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if mc_button(ui, &format!("View Bobbing: {}", if *view_bobbing { "ON" } else { "OFF" }), bw, bh).clicked() {
                    *view_bobbing = !*view_bobbing;
                }
                if mc_button(ui, &format!("Atmospheric Fog: {}", if settings.graphics.fog { "ON" } else { "OFF" }), bw, bh).clicked() {
                    settings.graphics.fog = !settings.graphics.fog;
                }
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let safe_lbl = format!("TV Safe Area: {:.1}%", *safe_area_pct);
                mc_slider_f32(ui, &safe_lbl, safe_area_pct, 0.0, 8.0, bw);
                let s_lbl = match season_override {
                    None => "Season: Auto".to_string(),
                    Some(s) => format!("Season: {}", s.display_name()),
                };
                if mc_button(ui, &s_lbl, bw, bh).clicked() {
                    *season_override = match season_override {
                        None => Some(Season::Spring),
                        Some(Season::Spring) => Some(Season::Summer),
                        Some(Season::Summer) => Some(Season::Autumn),
                        Some(Season::Autumn) => Some(Season::Winter),
                        Some(Season::Winter) => None,
                    };
                }
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let short_shader: String = match &st.active_shader_pack {
                    None => "Off".into(),
                    Some(p) => p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Iris .zip")
                        .chars()
                        .take(15)
                        .collect(),
                };
                if mc_button(ui, &format!("Shaders: {short_shader}"), bw, bh).clicked() {
                    st.shader_tab = PackTab::Installed;
                    st.page = MenuPage::Shaders;
                }
                if mc_button(ui, &format!("Iris Packs ({}) — Browse...", st.shaderpacks.len()), bw, bh).clicked() {
                    st.shader_tab = PackTab::Modrinth;
                    st.page = MenuPage::Shaders;
                }
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if mc_button(ui, &format!("Debug Overlay (F3): {}", if *show_debug { "ON" } else { "OFF" }), bw, bh).clicked() {
                    *show_debug = !*show_debug;
                }
                if mc_button(ui, &format!("Button Prompts: {}", if *show_prompts { "ON" } else { "OFF" }), bw, bh).clicked() {
                    *show_prompts = !*show_prompts;
                }
            });
        });

    egui::Area::new(egui::Id::unique("mc_video_footer"))
        .fixed_pos(Pos2::new(footer.center().x - 100.0, footer.center().y - 14.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            if mc_button(ui, "Done", 200.0, 28.0).clicked() {
                st.page = MenuPage::Options;
            }
        });
}
