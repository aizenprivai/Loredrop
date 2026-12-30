//! Modular Client HUD & Optional Mod Loader modules (Armor HUD, FPS/TPS Pill,
//! Coordinates & Biome Pill, Clock & Season Pill, Target Block Info HUD,
//! Fullbright boost, and Zoom). Every module is individually toggleable.

use crate::game::Game;
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, TextureHandle, Vec2};
use ld_game::{ItemKind, ItemRegistry};

/// Toggleable client HUD / mod-loader modules.
#[derive(Debug, Clone)]
pub struct HudMods {
    /// Shows equipped Helmet/Chestplate/Leggings/Boots with durability bars.
    pub armor_hud: bool,
    /// Compact FPS / frame-time / TPS pill in the top-left corner.
    pub fps_pill: bool,
    /// Compact XYZ coordinates & biome pill.
    pub coords_pill: bool,
    /// Compact Day / Clock / Season pill.
    pub clock_pill: bool,
    /// WAILA / Jade-style target block info pill at top-center.
    pub target_block_hud: bool,
    /// Optional client-mod fullbright boost (raises minimum ambient brightness).
    pub fullbright: bool,
    /// Optional OptiFine-style FOV zoom toggle.
    pub zoom: bool,
}

impl Default for HudMods {
    fn default() -> Self {
        Self {
            armor_hud: true,
            fps_pill: true,
            coords_pill: true,
            clock_pill: true,
            target_block_hud: true,
            fullbright: false,
            zoom: false,
        }
    }
}

fn draw_pill(painter: &egui::Painter, anchor: Pos2, align: Align2, text: &str, accent: Color32) {
    let font = FontId::monospace(12.5);
    let galley = painter.layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let pad = Vec2::new(8.0, 4.0);
    let size = galley.size() + pad * 2.0;
    let rect = align.anchor_size(anchor, size);
    painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(16, 20, 28, 195));
    painter.rect_stroke(rect, 4.0, Stroke::new(1.0, accent), egui::StrokeKind::Inside);
    painter.galley(rect.min + pad, galley, Color32::WHITE);
}

/// Draws all enabled modular HUD widgets inside the TV safe area.
#[allow(clippy::too_many_arguments)]
pub fn draw_hud_mods(
    ctx: &egui::Context,
    mods: &HudMods,
    game: &Game,
    icons: &[TextureHandle],
    items: &ItemRegistry,
    fps: u32,
    avg_ms: f32,
    tps: u32,
    safe_margin_pts: f32,
    hide_for_debug: bool,
) {
    let painter =
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("hud_mods")));
    let screen = ctx.content_rect();
    let pad_x = safe_margin_pts.max(10.0);
    let pad_y = safe_margin_pts.max(10.0);

    // 1. Top-left compact pills (hidden while full F3 debug overlay is open)
    if !hide_for_debug {
        let mut y = screen.top() + pad_y;
        if mods.fps_pill {
            let text = format!("{fps} FPS  ·  {avg_ms:.1} ms  ·  {tps} TPS");
            draw_pill(
                &painter,
                Pos2::new(screen.left() + pad_x, y),
                Align2::LEFT_TOP,
                &text,
                Color32::from_rgb(95, 195, 130),
            );
            y += 26.0;
        }
        if mods.coords_pill {
            let p = game.player.pos;
            let text = format!("XYZ  {:.0} / {:.0} / {:.0}", p.x.floor(), p.y.floor(), p.z.floor());
            draw_pill(
                &painter,
                Pos2::new(screen.left() + pad_x, y),
                Align2::LEFT_TOP,
                &text,
                Color32::from_rgb(100, 155, 220),
            );
            y += 26.0;
        }
        if mods.clock_pill {
            let (h, m) = game.time.clock();
            let s = game.season();
            let text =
                format!("Day {}  ·  {h:02}:{m:02}  ·  {}", game.time.day() + 1, s.season.display_name());
            draw_pill(
                &painter,
                Pos2::new(screen.left() + pad_x, y),
                Align2::LEFT_TOP,
                &text,
                Color32::from_rgb(230, 190, 90),
            );
        }
    }

    // 2. Top-center WAILA / Jade Target Block Info HUD
    if mods.target_block_hud
        && let Some(hit) = game.target
        && let Some(id) = game.world.map.block(hit.pos)
    {
        let def = game.world.registry.get(id);
        let text = format!("{}  ({} {} {})", def.name.replace('_', " "), hit.pos.x, hit.pos.y, hit.pos.z);
        draw_pill(
            &painter,
            Pos2::new(screen.center().x, screen.top() + pad_y),
            Align2::CENTER_TOP,
            &text,
            Color32::from_rgb(160, 170, 190),
        );
    }

    // 3. Right-side Armor HUD (equipped Helmet, Chestplate, Leggings, Boots + durability)
    if mods.armor_hud {
        let slot_size = 34.0;
        let x = screen.right() - pad_x - slot_size;
        let mut y = screen.center().y - (slot_size * 2.0 + 6.0);
        let labels = ["H", "C", "L", "B"];
        for (idx, tag) in labels.iter().enumerate() {
            let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(slot_size));
            painter.rect_filled(rect, 3.0, Color32::from_rgba_unmultiplied(18, 22, 30, 190));
            painter.rect_stroke(
                rect,
                3.0,
                Stroke::new(1.5, Color32::from_rgb(88, 102, 126)),
                egui::StrokeKind::Inside,
            );
            if let Some(stack) = game.inventory.armor[idx] {
                if let Some(tex) = icons.get(stack.item.0 as usize) {
                    painter.image(
                        tex.id(),
                        rect.shrink(4.0),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                if let ItemKind::Armor(a) = &items.get(stack.item).kind
                    && a.durability > 0
                {
                    let left = (1.0f32 - stack.damage as f32 / a.durability as f32).clamp(0.0, 1.0);
                    let pct = (left * 100.0).round() as u32;
                    let bar = Rect::from_min_size(
                        Pos2::new(rect.left() + 3.0, rect.bottom() - 5.0),
                        Vec2::new(rect.width() - 6.0, 3.0),
                    );
                    painter.rect_filled(bar, 0.0, Color32::BLACK);
                    let col = if left > 0.5 {
                        Color32::from_rgb(80, 220, 110)
                    } else if left > 0.25 {
                        Color32::from_rgb(240, 200, 60)
                    } else {
                        Color32::from_rgb(235, 70, 70)
                    };
                    painter.rect_filled(
                        Rect::from_min_size(bar.min, Vec2::new(bar.width() * left, 3.0)),
                        0.0,
                        col,
                    );
                    painter.text(
                        Pos2::new(rect.left() - 4.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{pct}%"),
                        FontId::monospace(11.0),
                        col,
                    );
                }
            } else {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    *tag,
                    FontId::monospace(12.0),
                    Color32::from_gray(95),
                );
            }
            y += slot_size + 4.0;
        }
    }
}
