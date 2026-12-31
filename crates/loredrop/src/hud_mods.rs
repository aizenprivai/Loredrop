//! Modular Client HUD & Optional Mod Loader modules (Phase 13 + Phase 15):
//! - Armor HUD with durability %, FPS/TPS Pill, Coordinates Pill, Clock/Season Pill,
//!   WAILA Target Block Info HUD, Fullbright, OptiFine Zoom
//! - Phase 13: Configurable HUD Layout Position (`TopLeft`, `TopRight`, `BottomLeft`)
//! - Phase 15: Live Interactive Minimap HUD (#5), Dynamic Held-Item Lighting (#2),
//!   Vein Miner / Tree Capitator (#1), Xbox Controller Rumble (#15)

use crate::game::Game;
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, TextureHandle, Vec2};
use ld_core::coords::BlockPos;
use ld_game::mobs::Category;
use ld_game::{ItemKind, ItemRegistry};
use ld_world::BlockId;

/// Phase 13: Configurable anchor corner for modular HUD pills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HudLayout {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
}

impl HudLayout {
    pub fn next(self) -> Self {
        match self {
            Self::TopLeft => Self::TopRight,
            Self::TopRight => Self::BottomLeft,
            Self::BottomLeft => Self::TopLeft,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Top-Left",
            Self::TopRight => "Top-Right",
            Self::BottomLeft => "Bottom-Left",
        }
    }
}

/// Toggleable client HUD / mod-loader modules.
#[derive(Debug, Clone)]
pub struct HudMods {
    /// Shows equipped Helmet/Chestplate/Leggings/Boots with durability bars.
    pub armor_hud: bool,
    /// Compact FPS / frame-time / TPS pill.
    pub fps_pill: bool,
    /// Compact XYZ coordinates pill.
    pub coords_pill: bool,
    /// Compact Day / Clock / Season pill.
    pub clock_pill: bool,
    /// WAILA / Jade-style target block info pill at top-center.
    pub target_block_hud: bool,
    /// Optional client-mod fullbright boost (raises minimum ambient brightness).
    pub fullbright: bool,
    /// Optional OptiFine-style FOV zoom toggle.
    pub zoom: bool,
    /// Phase 13: Configurable HUD pills layout anchor.
    pub layout: HudLayout,
    /// Phase 15 #5: Live top-down terrain & mob radar minimap.
    pub minimap: bool,
    /// Phase 15 #2: OptiFine/Iris-style Dynamic Held-Item Lighting (torches/lava).
    pub dynamic_lights: bool,
    /// Phase 15 #1: Sneak-mining Vein Miner / Tree Capitator.
    pub vein_miner: bool,
    /// Phase 15 #15: Xbox Controller Rumble & Haptics.
    pub rumble: bool,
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
            layout: HudLayout::TopLeft,
            minimap: true,
            dynamic_lights: true,
            vein_miner: true,
            rumble: true,
        }
    }
}

fn draw_pill(painter: &egui::Painter, anchor: Pos2, align: Align2, text: &str, accent: Color32) {
    let font = FontId::monospace(12.5);
    let galley = painter.layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let pad = Vec2::new(8.0, 4.0);
    let size = galley.size() + pad * 2.0;
    let rect = align.anchor_size(anchor, size);
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(16, 20, 28, 195));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, accent), egui::StrokeKind::Inside);
    painter.galley(rect.min + pad, galley, Color32::WHITE);
}

fn minimap_block_color(name: &str, height_shade: f32) -> Color32 {
    let (r, g, b): (f32, f32, f32) = if name.contains("water") {
        (46.0, 108.0, 196.0)
    } else if name.contains("lava") {
        (232.0, 92.0, 28.0)
    } else if name.contains("grass") {
        (92.0, 162.0, 68.0)
    } else if name.contains("leaves") {
        (56.0, 118.0, 46.0)
    } else if name.contains("snow") || name.contains("ice") {
        (225.0, 236.0, 245.0)
    } else if name.contains("sand") {
        (216.0, 202.0, 146.0)
    } else if name.contains("log") || name.contains("plank") || name.contains("dirt") {
        (134.0, 96.0, 66.0)
    } else if name.contains("stone") || name.contains("ore") || name.contains("cobble") {
        (132.0, 134.0, 140.0)
    } else {
        (158.0, 148.0, 138.0)
    };
    let s = height_shade.clamp(0.72, 1.18);
    Color32::from_rgb((r * s).min(255.0) as u8, (g * s).min(255.0) as u8, (b * s).min(255.0) as u8)
}

/// Phase 15 #5: Draws a crisp Minecraft-bordered live terrain & mob radar minimap.
fn draw_minimap(painter: &egui::Painter, rect: Rect, game: &Game) {
    // Classic stone-bevel frame
    painter.rect_filled(rect.expand(3.0), 0.0, Color32::BLACK);
    painter.rect_filled(rect.expand(2.0), 0.0, Color32::from_rgb(132, 132, 132));
    painter.rect_filled(rect, 0.0, Color32::from_rgb(20, 26, 36));

    const GRID: i32 = 25; // 25x25 cells, 2 blocks per cell => 50x50 block radar
    const STEP: i32 = 2;
    let half = GRID / 2;
    let cell_w = rect.width() / GRID as f32;
    let cell_h = rect.height() / GRID as f32;
    let px = game.player.pos.x.floor() as i32;
    let py = game.player.pos.y.floor() as i32;
    let pz = game.player.pos.z.floor() as i32;

    for gz in 0..GRID {
        for gx in 0..GRID {
            let wx = px + (gx - half) * STEP;
            let wz = pz + (gz - half) * STEP;
            // Scan down from player_y + 24 to find surface block quickly
            let mut found = None;
            let top_y = (py + 24).min(250);
            let bot_y = (py - 28).max(1);
            for wy in (bot_y..=top_y).rev() {
                if let Some(id) = game.world.map.block(BlockPos::new(wx, wy, wz))
                    && id != BlockId::AIR
                {
                    let def = game.world.registry.get(id);
                    if def.solid || def.fluid != ld_world::FluidKind::None {
                        found = Some((def.name.as_str(), wy));
                        break;
                    }
                }
            }
            if let Some((name, wy)) = found {
                let shade = 1.0 + ((wy - py) as f32 * 0.018).clamp(-0.26, 0.18);
                let col = minimap_block_color(name, shade);
                let cr = Rect::from_min_size(
                    Pos2::new(rect.left() + gx as f32 * cell_w, rect.top() + gz as f32 * cell_h),
                    Vec2::new(cell_w + 0.5, cell_h + 0.5),
                );
                painter.rect_filled(cr, 0.0, col);
            }
        }
    }

    // Nearby mobs radar dots (red = hostile, yellow = neutral, green = passive)
    let span = (half * STEP) as f32;
    for m in &game.mobs.list {
        if m.death_time > 0 {
            continue;
        }
        let dx = (m.pos.x - game.player.pos.x) as f32;
        let dz = (m.pos.z - game.player.pos.z) as f32;
        if dx.abs() <= span && dz.abs() <= span {
            let mx = rect.center().x + (dx / span) * (rect.width() * 0.48);
            let my = rect.center().y + (dz / span) * (rect.height() * 0.48);
            let dot_col = match game.mobs.defs.get(m.kind).category {
                Category::Hostile => Color32::from_rgb(235, 65, 65),
                Category::Neutral => Color32::from_rgb(245, 200, 70),
                Category::Passive => Color32::from_rgb(100, 235, 110),
            };
            painter.circle_filled(Pos2::new(mx, my), 2.2, dot_col);
        }
    }

    // Player directional pointer at center (Minecraft yaw: 0=+Z South, 180=-Z North)
    let rad = game.yaw.to_radians();
    let dir = Vec2::new(-rad.sin(), rad.cos());
    let right = Vec2::new(dir.y, -dir.x);
    let c = rect.center();
    let tip = c + dir * 5.5;
    let bl = c - dir * 3.5 - right * 3.5;
    let br = c - dir * 3.5 + right * 3.5;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, bl, br],
        Color32::WHITE,
        Stroke::new(1.0, Color32::BLACK),
    ));

    // Cardinal compass labels (N / S / E / W)
    let cf = FontId::monospace(10.0);
    painter.text(Pos2::new(rect.center().x, rect.top() + 6.0), Align2::CENTER_CENTER, "N", cf.clone(), Color32::from_rgb(255, 110, 110));
    painter.text(Pos2::new(rect.center().x, rect.bottom() - 6.0), Align2::CENTER_CENTER, "S", cf.clone(), Color32::WHITE);
    painter.text(Pos2::new(rect.left() + 6.0, rect.center().y), Align2::CENTER_CENTER, "W", cf.clone(), Color32::WHITE);
    painter.text(Pos2::new(rect.right() - 6.0, rect.center().y), Align2::CENTER_CENTER, "E", cf, Color32::WHITE);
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

    // 1. Compact HUD pills placed according to Phase 13 `mods.layout`
    if !hide_for_debug {
        let (x, align, mut y, step_y) = match mods.layout {
            HudLayout::TopLeft => (screen.left() + pad_x, Align2::LEFT_TOP, screen.top() + pad_y, 26.0),
            HudLayout::TopRight => (screen.right() - pad_x, Align2::RIGHT_TOP, screen.top() + pad_y, 26.0),
            HudLayout::BottomLeft => {
                (screen.left() + pad_x, Align2::LEFT_BOTTOM, screen.bottom() - pad_y - 26.0, -26.0)
            }
        };
        if mods.fps_pill {
            let text = format!("{fps} FPS  ·  {avg_ms:.1} ms  ·  {tps} TPS");
            draw_pill(&painter, Pos2::new(x, y), align, &text, Color32::from_rgb(95, 195, 130));
            y += step_y;
        }
        if mods.coords_pill {
            let p = game.player.pos;
            let text = format!("XYZ  {:.0} / {:.0} / {:.0}", p.x.floor(), p.y.floor(), p.z.floor());
            draw_pill(&painter, Pos2::new(x, y), align, &text, Color32::from_rgb(100, 155, 220));
            y += step_y;
        }
        if mods.clock_pill {
            let (h, m) = game.time.clock();
            let s = game.season();
            let text =
                format!("Day {}  ·  {h:02}:{m:02}  ·  {}", game.time.day() + 1, s.season.display_name());
            draw_pill(&painter, Pos2::new(x, y), align, &text, Color32::from_rgb(230, 190, 90));
        }

        // Phase 15 #5: Live Interactive Minimap in the opposite top corner!
        if mods.minimap {
            let map_size = 96.0;
            let mx = match mods.layout {
                HudLayout::TopRight => screen.left() + pad_x + 3.0,
                HudLayout::TopLeft | HudLayout::BottomLeft => screen.right() - pad_x - map_size - 3.0,
            };
            let map_rect = Rect::from_min_size(Pos2::new(mx, screen.top() + pad_y + 3.0), Vec2::splat(map_size));
            draw_minimap(&painter, map_rect, game);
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
        let mut y = (screen.center().y - (slot_size * 2.0 + 6.0)).max(screen.top() + pad_y + 116.0);
        let labels = ["H", "C", "L", "B"];
        for (idx, tag) in labels.iter().enumerate() {
            let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(slot_size));
            painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(18, 22, 30, 190));
            painter.rect_stroke(
                rect,
                0.0,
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
