//! # ld_assets — game files
//!
//! Locates the `assets/` folder and loads what's in it:
//! * `data/blocks.toml` → [`ld_world::BlockRegistry`]
//! * `textures/block/<name>.png` → RGBA pixels for the renderer
//!
//! **Robustness rule:** a missing or broken texture never stops the game. It is
//! replaced by a magenta/black checkerboard (impossible to miss) and a warning
//! is logged. A missing blocks file *is* fatal, because nothing can work without it.
//!
//! Resource packs (Phase 5) will slot in here: a pack is just another folder
//! searched before `assets/`.

use ld_world::{BiomeRegistry, BlockRegistry};
use std::path::{Path, PathBuf};

/// Finds the assets folder. Search order:
/// 1. the `LOREDROP_ASSETS` environment variable,
/// 2. `./assets`,
/// 3. `assets/` next to the executable or in any of its parent folders
///    (so `cargo run` from anywhere in the project works).
pub fn find_assets_dir() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("LOREDROP_ASSETS") {
        let p = PathBuf::from(p);
        if p.is_dir() {
            return Some(p);
        }
        log::warn!("LOREDROP_ASSETS={} is not a folder; searching elsewhere", p.display());
    }
    let mut candidates = vec![PathBuf::from("assets")];
    if let Ok(exe) = std::env::current_exe() {
        candidates.extend(exe.ancestors().skip(1).map(|d| d.join("assets")));
    }
    candidates.into_iter().find(|p| p.join("data").join("blocks.toml").is_file())
}

/// Loads `data/blocks.toml`.
pub fn load_blocks(assets: &Path) -> Result<BlockRegistry, String> {
    let path = assets.join("data").join("blocks.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    BlockRegistry::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Loads `data/biomes.toml`.
pub fn load_biomes(assets: &Path) -> Result<BiomeRegistry, String> {
    let path = assets.join("data").join("biomes.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    BiomeRegistry::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads a text data file from `data/` (e.g. `ores.toml`).
pub fn read_data(assets: &Path, name: &str) -> Result<String, String> {
    let path = assets.join("data").join(name);
    std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Story fragments for lore tablets (`data/lore.toml`), with `{tag}`
/// placeholders already replaced by the names table.
#[derive(Debug, Clone)]
pub struct Lore {
    /// (era, text) in file order.
    pub fragments: Vec<(String, String)>,
}

impl Lore {
    /// Fragments belonging to one era (`golden`, `expansion`, `deep`).
    pub fn era(&self, era: &str) -> Vec<&str> {
        self.fragments.iter().filter(|(e, _)| e == era).map(|(_, t)| t.as_str()).collect()
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LoreFile {
    names: std::collections::HashMap<String, String>,
    fragment: Vec<LoreEntry>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LoreEntry {
    era: String,
    text: String,
}

/// Parses lore text: substitutes `{tags}` and rejects unknown tags or eras.
pub fn parse_lore(text: &str) -> Result<Lore, String> {
    let file: LoreFile = toml::from_str(text).map_err(|e| format!("lore file: {e}"))?;
    let mut fragments = Vec::new();
    for f in file.fragment {
        if !["golden", "expansion", "deep"].contains(&f.era.as_str()) {
            return Err(format!("lore: unknown era '{}'", f.era));
        }
        let mut t = f.text.clone();
        for (k, v) in &file.names {
            t = t.replace(&format!("{{{k}}}"), v);
        }
        if let Some(start) = t.find('{') {
            return Err(format!("lore: unknown name tag in \"{}\"", &t[start..t.len().min(start + 30)]));
        }
        fragments.push((f.era, t));
    }
    Ok(Lore { fragments })
}

/// Loads `data/lore.toml`.
pub fn load_lore(assets: &Path) -> Result<Lore, String> {
    parse_lore(&read_data(assets, "lore.toml")?)
}

/// Square RGBA textures, all the same size, ready for a texture array.
pub struct TextureSet {
    /// Width = height, in pixels.
    pub size: u32,
    /// Names in layer order (layer `i` is `names[i]`).
    pub names: Vec<String>,
    /// RGBA8 pixels per layer, `size * size * 4` bytes each.
    pub layers: Vec<Vec<u8>>,
}

impl TextureSet {
    /// Layer index of a texture name (0 = the "missing" texture if unknown).
    pub fn layer_of(&self, name: &str) -> u16 {
        self.names.iter().position(|n| n == name).unwrap_or(0) as u16
    }
}

/// Name of the built-in placeholder texture, always layer 0.
pub const MISSING: &str = "<missing>";

/// Metadata for an available Minecraft or Loredrop resource pack (folder or `.zip`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourcePackInfo {
    /// Display name (folder name or `.zip` stem).
    pub name: String,
    /// Description parsed from `pack.mcmeta` (if present).
    pub description: String,
    /// Raw PNG bytes of `pack.png` thumbnail (if present).
    pub icon_png: Option<Vec<u8>>,
    /// Full path on disk (directory or `.zip` archive).
    pub path: PathBuf,
    pub is_zip: bool,
}

fn parse_mcmeta_description(raw: &str) -> String {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return String::new();
    };
    let Some(desc) = val.get("pack").and_then(|p| p.get("description")) else {
        return String::new();
    };
    fn flatten_text(v: &serde_json::Value, out: &mut String) {
        match v {
            serde_json::Value::String(s) => out.push_str(s),
            serde_json::Value::Array(arr) => {
                for item in arr {
                    flatten_text(item, out);
                }
            }
            serde_json::Value::Object(map) => {
                if let Some(t) = map.get("text") {
                    flatten_text(t, out);
                }
                if let Some(ex) = map.get("extra") {
                    flatten_text(ex, out);
                }
            }
            _ => {}
        }
    }
    let mut raw_text = String::new();
    flatten_text(desc, &mut raw_text);
    // Strip Minecraft formatting codes (§a, §l, etc.)
    let mut clean = String::with_capacity(raw_text.len());
    let mut chars = raw_text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            let _ = chars.next();
        } else if c == '\n' || c == '\r' {
            clean.push(' ');
        } else {
            clean.push(c);
        }
    }
    clean.trim().to_string()
}

fn inspect_zip_meta(path: &Path) -> (String, Option<Vec<u8>>) {
    use std::io::Read;
    let Ok(f) = std::fs::File::open(path) else {
        return (String::new(), None);
    };
    let Ok(mut z) = zip::ZipArchive::new(f) else {
        return (String::new(), None);
    };
    let mut desc = String::new();
    let mut icon = None;
    let names: Vec<String> = (0..z.len()).filter_map(|i| z.by_index(i).ok().map(|e| e.name().to_string())).collect();
    for entry_name in &names {
        let lower = entry_name.replace('\\', "/").to_ascii_lowercase();
        if desc.is_empty()
            && (lower == "pack.mcmeta" || lower.ends_with("/pack.mcmeta"))
            && let Ok(mut e) = z.by_name(entry_name)
        {
            let mut s = String::new();
            if e.read_to_string(&mut s).is_ok() {
                desc = parse_mcmeta_description(&s);
            }
        } else if icon.is_none()
            && (lower == "pack.png" || lower.ends_with("/pack.png"))
            && let Ok(mut e) = z.by_name(entry_name)
        {
            let mut buf = Vec::new();
            if e.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                icon = Some(buf);
            }
        }
    }
    (desc, icon)
}

/// Discovers all Minecraft or Loredrop resource packs (both unpacked folders
/// and `.zip` archives) inside `packs_root`.
pub fn discover_all_packs(packs_root: &Path) -> Vec<ResourcePackInfo> {
    let Ok(dir) = std::fs::read_dir(packs_root) else {
        return Vec::new();
    };
    let mut packs = Vec::new();
    for entry in dir.flatten() {
        let p = entry.path();
        if p.is_dir()
            && (p.join("assets").join("minecraft").join("textures").is_dir()
                || p.join("textures").is_dir()
                || p.join("pack.mcmeta").is_file())
        {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("pack").to_string();
            let description = std::fs::read_to_string(p.join("pack.mcmeta"))
                .map(|s| parse_mcmeta_description(&s))
                .unwrap_or_default();
            let icon_png = std::fs::read(p.join("pack.png")).ok();
            packs.push(ResourcePackInfo { name, description, icon_png, path: p, is_zip: false });
        } else if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
            let name = p.file_stem().and_then(|n| n.to_str()).unwrap_or("pack").to_string();
            let (description, icon_png) = inspect_zip_meta(&p);
            packs.push(ResourcePackInfo { name, description, icon_png, path: p, is_zip: true });
        }
    }
    packs.sort_by(|a, b| a.name.cmp(&b.name));
    packs
}

/// Discovers resource pack paths inside `packs_root` (folders and `.zip` files).
pub fn discover_resource_packs(packs_root: &Path) -> Vec<PathBuf> {
    discover_all_packs(packs_root).into_iter().map(|p| p.path).collect()
}

/// Discovers built-in skins (`assets/textures/skins/*.png`) plus any custom
/// 64×64 Minecraft skin PNGs dropped into `user_skins_dir`.
pub fn discover_skins(assets: &Path, user_skins_dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for dir in [assets.join("textures").join("skins"), user_skins_dir.to_path_buf()] {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_file() && p.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("png")) {
                    let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("skin").to_string();
                    if !out.iter().any(|(n, _)| n == &name) {
                        out.push((name, p));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Loads every named texture into one set (block textures, plus item
/// sprites named `item/<name>`). Textures of different sizes are scaled
/// (nearest-neighbour, keeping the pixel-art look) to the largest size found.
/// Tall images (animation strips, e.g. 16×512 water) use their first frame
/// until texture animation is implemented.
pub fn load_block_textures(assets: &Path, names: &[String]) -> TextureSet {
    let packs_root = std::env::var("LOREDROP_RESOURCEPACKS")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("resourcepacks"));
    let packs = discover_resource_packs(&packs_root);
    if !packs.is_empty() {
        log::info!(
            "ld_assets: applying {} Minecraft/Loredrop resource pack(s) from {}",
            packs.len(),
            packs_root.display()
        );
    }
    load_block_textures_with_packs(assets, &packs, names)
}

/// Indexed `.zip` pack source: maps normalized lowercase texture suffix
/// (e.g. `block/stone.png`, `blocks/stone.png`, `entity/zombie/zombie.png`) to
/// the exact entry name inside the archive, regardless of any leading root folder.
struct IndexedZip {
    archive: zip::ZipArchive<std::fs::File>,
    index: std::collections::HashMap<String, String>,
}

impl IndexedZip {
    fn open(path: &Path) -> Option<Self> {
        let f = std::fs::File::open(path).ok()?;
        let mut archive = zip::ZipArchive::new(f).ok()?;
        let mut index = std::collections::HashMap::new();
        for i in 0..archive.len() {
            if let Ok(entry) = archive.by_index(i) {
                let raw = entry.name().to_string();
                let norm = raw.replace('\\', "/").to_ascii_lowercase();
                if !norm.ends_with(".png") {
                    continue;
                }
                // Match ".../assets/minecraft/textures/<rel>" or ".../textures/<rel>"
                if let Some(pos) = norm.find("assets/minecraft/textures/") {
                    let rel = &norm[pos + "assets/minecraft/textures/".len()..];
                    index.insert(rel.to_string(), raw.clone());
                } else if let Some(pos) = norm.find("textures/") {
                    let rel = &norm[pos + "textures/".len()..];
                    index.entry(rel.to_string()).or_insert(raw.clone());
                }
            }
        }
        Some(Self { archive, index })
    }

    fn read_rel(&mut self, rel: &str) -> Option<image::DynamicImage> {
        use std::io::Read;
        let key = rel.to_ascii_lowercase();
        let entry_name = self.index.get(&key)?.clone();
        let mut entry = self.archive.by_name(&entry_name).ok()?;
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf).ok()?;
        image::load_from_memory(&buf).ok()
    }
}

/// Alternate Minecraft 1.8–1.21+ filenames for Loredrop block/item textures.
fn texture_aliases(sub: &str, stem: &str) -> Vec<&'static str> {
    if sub == "item" {
        match stem {
            "beef" => vec!["beef_raw"],
            "cooked_beef" => vec!["beef_cooked"],
            "porkchop" => vec!["porkchop_raw"],
            "cooked_porkchop" => vec!["porkchop_cooked"],
            "chicken" => vec!["chicken_raw"],
            "cooked_chicken" => vec!["chicken_cooked"],
            "mutton" => vec!["mutton_raw"],
            "cooked_mutton" => vec!["mutton_cooked"],
            "lapis_lazuli" => vec!["dye_powder_blue"],
            "raw_iron" => vec!["iron_ingot"],
            "raw_gold" => vec!["gold_ingot"],
            "raw_copper" => vec!["copper_ingot"],
            "wooden_sword" => vec!["wood_sword"],
            "wooden_pickaxe" => vec!["wood_pickaxe"],
            "wooden_axe" => vec!["wood_axe"],
            "wooden_shovel" => vec!["wood_shovel"],
            "wooden_hoe" => vec!["wood_hoe"],
            "golden_sword" => vec!["gold_sword"],
            "golden_pickaxe" => vec!["gold_pickaxe"],
            "golden_axe" => vec!["gold_axe"],
            "golden_shovel" => vec!["gold_shovel"],
            "golden_hoe" => vec!["gold_hoe"],
            "golden_helmet" => vec!["gold_helmet"],
            "golden_chestplate" => vec!["gold_chestplate"],
            "golden_leggings" => vec!["gold_leggings"],
            "golden_boots" => vec!["gold_boots"],
            "lore_fragment" => vec!["paper", "book"],
            _ => Vec::new(),
        }
    } else {
        match stem {
            "short_grass" => vec!["grass", "tallgrass"],
            "grass_block_top" => vec!["grass_top"],
            "grass_block_side" => vec!["grass_side"],
            "grass_block_snow" => vec!["grass_side_snowed"],
            "oak_log" => vec!["log_oak"],
            "oak_log_top" => vec!["log_oak_top"],
            "oak_planks" => vec!["planks_oak"],
            "oak_leaves" => vec!["leaves_oak"],
            "birch_log" => vec!["log_birch"],
            "birch_log_top" => vec!["log_birch_top"],
            "birch_planks" => vec!["planks_birch"],
            "birch_leaves" => vec!["leaves_birch"],
            "spruce_log" => vec!["log_spruce"],
            "spruce_log_top" => vec!["log_spruce_top"],
            "spruce_planks" => vec!["planks_spruce"],
            "spruce_leaves" => vec!["leaves_spruce"],
            "stone_bricks" => vec!["stonebrick"],
            "mossy_stone_bricks" => vec!["stonebrick_mossy"],
            "cracked_stone_bricks" => vec!["stonebrick_cracked"],
            "chiseled_stone_bricks" => vec!["stonebrick_carved"],
            "deepslate" => vec!["polished_basalt_side", "cobblestone"],
            "deepslate_top" => vec!["deepslate", "polished_basalt_top"],
            "deepslate_bricks" => vec!["stone_bricks", "stonebrick"],
            "cracked_deepslate_bricks" => vec!["cracked_stone_bricks", "stonebrick_cracked"],
            "deepslate_coal_ore" => vec!["coal_ore"],
            "deepslate_iron_ore" => vec!["iron_ore"],
            "deepslate_copper_ore" => vec!["copper_ore", "iron_ore"],
            "deepslate_gold_ore" => vec!["gold_ore"],
            "deepslate_diamond_ore" => vec!["diamond_ore"],
            "deepslate_emerald_ore" => vec!["emerald_ore"],
            "deepslate_lapis_ore" => vec!["lapis_ore"],
            "snow" => vec!["snow_block"],
            "white_wool" => vec!["wool_colored_white"],
            "dandelion" => vec!["flower_dandelion"],
            "poppy" => vec!["flower_rose"],
            "cornflower" => vec!["flower_blue_orchid", "flower_houstonia"],
            "dead_bush" => vec!["deadbush"],
            "sandstone" => vec!["sandstone_normal"],
            "cut_sandstone" => vec!["sandstone_smooth"],
            "chiseled_sandstone" => vec!["sandstone_carved"],
            "granite" => vec!["stone_granite"],
            "diorite" => vec!["stone_diorite"],
            "andesite" => vec!["stone_andesite"],
            "furnace_front" => vec!["furnace_front_off"],
            "torch" => vec!["torch_on"],
            "lore_tablet_side" => vec!["chiseled_stone_bricks", "stonebrick_carved"],
            "lore_tablet_top" => vec!["polished_deepslate", "chiseled_stone_bricks"],
            _ => Vec::new(),
        }
    }
}

type EntityCropSpec = (&'static [&'static str], (f32, f32, f32, f32));

/// Maps Loredrop entity part names (`entity/zombie_face`, `entity/cow_body`, ...)
/// to Minecraft entity sheet paths and normalized `(u, v, w, h)` UV crop boxes.
fn minecraft_entity_crop(stem: &str) -> Option<EntityCropSpec> {
    match stem {
        "zombie_face" => Some((&["entity/zombie/zombie.png"], (8.0 / 64.0, 8.0 / 64.0, 8.0 / 64.0, 8.0 / 64.0))),
        "zombie_head" => Some((&["entity/zombie/zombie.png"], (0.0, 8.0 / 64.0, 8.0 / 64.0, 8.0 / 64.0))),
        "zombie_body" => Some((&["entity/zombie/zombie.png"], (20.0 / 64.0, 20.0 / 64.0, 8.0 / 64.0, 12.0 / 64.0))),
        "zombie_arm" => Some((&["entity/zombie/zombie.png"], (44.0 / 64.0, 20.0 / 64.0, 4.0 / 64.0, 12.0 / 64.0))),
        "zombie_leg" => Some((&["entity/zombie/zombie.png"], (4.0 / 64.0, 20.0 / 64.0, 4.0 / 64.0, 12.0 / 64.0))),
        "skeleton_face" => Some((&["entity/skeleton/skeleton.png"], (8.0 / 64.0, 8.0 / 32.0, 8.0 / 64.0, 8.0 / 32.0))),
        "skeleton_head" => Some((&["entity/skeleton/skeleton.png"], (0.0, 8.0 / 32.0, 8.0 / 64.0, 8.0 / 32.0))),
        "skeleton_body" => Some((&["entity/skeleton/skeleton.png"], (20.0 / 64.0, 20.0 / 32.0, 8.0 / 64.0, 12.0 / 32.0))),
        "skeleton_limb" => Some((&["entity/skeleton/skeleton.png"], (4.0 / 64.0, 20.0 / 32.0, 2.0 / 64.0, 12.0 / 32.0))),
        "cow_face" => Some((&["entity/cow/cow.png"], (6.0 / 64.0, 6.0 / 32.0, 8.0 / 64.0, 8.0 / 32.0))),
        "cow_head" => Some((&["entity/cow/cow.png"], (0.0, 6.0 / 32.0, 6.0 / 64.0, 8.0 / 32.0))),
        "cow_body" => Some((&["entity/cow/cow.png"], (28.0 / 64.0, 14.0 / 32.0, 12.0 / 64.0, 18.0 / 32.0))),
        "cow_leg" => Some((&["entity/cow/cow.png"], (4.0 / 64.0, 20.0 / 32.0, 4.0 / 64.0, 12.0 / 32.0))),
        "pig_face" => Some((&["entity/pig/pig.png"], (8.0 / 64.0, 8.0 / 32.0, 8.0 / 64.0, 8.0 / 32.0))),
        "pig_body" => Some((&["entity/pig/pig.png"], (36.0 / 64.0, 16.0 / 32.0, 10.0 / 64.0, 16.0 / 32.0))),
        "pig_leg" => Some((&["entity/pig/pig.png"], (4.0 / 64.0, 20.0 / 32.0, 4.0 / 64.0, 12.0 / 32.0))),
        "sheep_face" => Some((&["entity/sheep/sheep.png"], (8.0 / 64.0, 8.0 / 32.0, 8.0 / 64.0, 6.0 / 32.0))),
        "sheep_wool" => Some((&["entity/sheep/sheep_fur.png", "entity/sheep/sheep.png"], (36.0 / 64.0, 16.0 / 32.0, 8.0 / 64.0, 16.0 / 32.0))),
        "sheep_leg" => Some((&["entity/sheep/sheep.png"], (4.0 / 64.0, 20.0 / 32.0, 4.0 / 64.0, 12.0 / 32.0))),
        "chicken_face" => Some((&["entity/chicken.png"], (3.0 / 64.0, 3.0 / 32.0, 4.0 / 64.0, 6.0 / 32.0))),
        "chicken_body" => Some((&["entity/chicken.png"], (6.0 / 64.0, 15.0 / 32.0, 6.0 / 64.0, 8.0 / 32.0))),
        "chicken_leg" => Some((&["entity/chicken.png"], (29.0 / 64.0, 3.0 / 32.0, 3.0 / 64.0, 5.0 / 32.0))),
        "spider_face" => Some((&["entity/spider/spider.png"], (40.0 / 64.0, 12.0 / 32.0, 8.0 / 64.0, 8.0 / 32.0))),
        "spider_body" => Some((&["entity/spider/spider.png"], (12.0 / 64.0, 12.0 / 32.0, 10.0 / 64.0, 8.0 / 32.0))),
        "spider_leg" => Some((&["entity/spider/spider.png"], (20.0 / 64.0, 2.0 / 32.0, 16.0 / 64.0, 2.0 / 32.0))),
        "hollow_face" => Some((&["entity/enderman/enderman.png"], (8.0 / 64.0, 8.0 / 32.0, 8.0 / 64.0, 8.0 / 32.0))),
        "hollow_head" => Some((&["entity/enderman/enderman.png"], (0.0, 8.0 / 32.0, 8.0 / 64.0, 8.0 / 32.0))),
        "hollow_body" => Some((&["entity/enderman/enderman.png"], (40.0 / 64.0, 20.0 / 32.0, 8.0 / 64.0, 12.0 / 32.0))),
        "hollow_limb" => Some((&["entity/enderman/enderman.png"], (58.0 / 64.0, 2.0 / 32.0, 2.0 / 64.0, 30.0 / 32.0))),
        _ => None,
    }
}

/// Composites `grass_block_side_overlay.png` (tinted plains green) onto `grass_block_side.png`
/// so standard Minecraft resource packs render green grass edges on block sides.
fn composite_grass_overlay(base: image::DynamicImage, overlay: image::DynamicImage) -> image::DynamicImage {
    let mut b = base.to_rgba8();
    let (bw, bh) = (b.width(), b.height().min(b.width()));
    if b.height() > bw {
        b = image::imageops::crop_imm(&b, 0, 0, bw, bh).to_image();
    }
    let mut ov = overlay.to_rgba8();
    if ov.height() > ov.width() {
        let ow = ov.width();
        ov = image::imageops::crop_imm(&ov, 0, 0, ow, ow).to_image();
    }
    if ov.width() != bw || ov.height() != bh {
        ov = image::imageops::resize(&ov, bw, bh, image::imageops::FilterType::Nearest);
    }
    const TINT: [f32; 3] = [0.57, 0.74, 0.35];
    for (bp, op) in b.pixels_mut().zip(ov.pixels()) {
        let a = op[3] as f32 / 255.0;
        if a > 0.01 {
            for c in 0..3 {
                let ov_c = op[c] as f32 * TINT[c];
                bp[c] = (bp[c] as f32 * (1.0 - a) + ov_c * a).clamp(0.0, 255.0) as u8;
            }
        }
    }
    image::DynamicImage::ImageRgba8(b)
}

/// Same as [`load_block_textures`], explicitly specifying resource pack stack
/// (`packs[0]` is lowest priority, `packs.last()` is highest priority — matching
/// Minecraft's stack where the top selected pack overrides lower ones).
pub fn load_block_textures_with_packs(assets: &Path, packs: &[PathBuf], names: &[String]) -> TextureSet {
    enum PackSource {
        Dir(PathBuf),
        Zip(IndexedZip),
    }

    impl PackSource {
        fn read_rel(&mut self, rel: &str) -> Option<image::DynamicImage> {
            match self {
                PackSource::Dir(dir) => {
                    let mc = dir.join("assets").join("minecraft").join("textures").join(rel);
                    if mc.is_file() {
                        return image::open(&mc).ok();
                    }
                    let native = dir.join("textures").join(rel);
                    if native.is_file() {
                        return image::open(&native).ok();
                    }
                    None
                }
                PackSource::Zip(z) => z.read_rel(rel),
            }
        }

        fn find_in_sub(&mut self, sub: &str, stem: &str) -> Option<image::DynamicImage> {
            let sub_variants: &[&str] = match sub {
                "block" => &["block", "blocks"],
                "item" => &["item", "items"],
                other => return self.read_rel(&format!("{other}/{stem}.png")),
            };
            // Primary name first, then legacy/alternate Minecraft names.
            let mut candidates = vec![stem];
            candidates.extend(texture_aliases(sub, stem));
            for cand in candidates {
                for sv in sub_variants {
                    if let Some(img) = self.read_rel(&format!("{sv}/{cand}.png")) {
                        // Minecraft splits grass_block_side into dirt + tinted overlay!
                        if sub == "block"
                            && stem == "grass_block_side"
                            && let Some(ov) = self
                                .read_rel(&format!("{sv}/grass_block_side_overlay.png"))
                                .or_else(|| self.read_rel(&format!("{sv}/grass_side_overlay.png")))
                        {
                            return Some(composite_grass_overlay(img, ov));
                        }
                        return Some(img);
                    }
                }
            }
            None
        }
    }

    let mut opened: Vec<PackSource> = Vec::new();
    for p in packs {
        if p.is_dir() {
            opened.push(PackSource::Dir(p.clone()));
        } else if p.is_file()
            && let Some(z) = IndexedZip::open(p)
        {
            opened.push(PackSource::Zip(z));
        }
    }

    let mut loaded: Vec<(String, Option<image::RgbaImage>)> = Vec::new();
    let mut overridden_count = 0usize;
    for name in names {
        let (sub, stem) = if let Some(item) = name.strip_prefix("item/") {
            ("item", item)
        } else if let Some(ent) = name.strip_prefix("entity/") {
            ("entity", ent)
        } else if let Some(pskin) = name.strip_prefix("skin/") {
            ("skins", pskin)
        } else {
            ("block", name.as_str())
        };

        let mut found: Option<image::DynamicImage> = None;
        for src in opened.iter_mut().rev() {
            if let Some(img) = src.find_in_sub(sub, stem) {
                found = Some(img);
                break;
            }
            // For entity parts, also support cropping from standard Minecraft entity sheets!
            if sub == "entity"
                && let Some((paths, (u, v, cw, ch))) = minecraft_entity_crop(stem)
            {
                for ep in paths {
                    if let Some(sheet) = src.read_rel(ep) {
                        let rgba = sheet.to_rgba8();
                        let sw = rgba.width() as f32;
                        let sh = rgba.height() as f32;
                        let x = (u * sw).floor() as u32;
                        let y = (v * sh).floor() as u32;
                        let w = ((cw * sw).round() as u32).max(1).min(rgba.width().saturating_sub(x));
                        let h = ((ch * sh).round() as u32).max(1).min(rgba.height().saturating_sub(y));
                        let cropped = image::imageops::crop_imm(&rgba, x, y, w, h).to_image();
                        let side = w.max(h).max(16);
                        let sq = image::imageops::resize(&cropped, side, side, image::imageops::FilterType::Nearest);
                        found = Some(image::DynamicImage::ImageRgba8(sq));
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
        }
        if found.is_some() {
            overridden_count += 1;
        }

        let dyn_img = match found {
            Some(i) => Some(i),
            None => {
                let fallback = assets.join("textures").join(sub).join(format!("{stem}.png"));
                match image::open(&fallback) {
                    Ok(i) => Some(i),
                    Err(e) => {
                        log::warn!(
                            "texture '{name}' could not be loaded ({}: {e}); using the missing texture",
                            fallback.display()
                        );
                        None
                    }
                }
            }
        };

        let img = dyn_img.map(|i| {
            let mut rgba = i.to_rgba8();
            let w = rgba.width();
            if rgba.height() > w {
                rgba = image::imageops::crop_imm(&rgba, 0, 0, w, w).to_image();
            }
            rgba
        });
        loaded.push((name.clone(), img));
    }
    if !opened.is_empty() {
        log::info!(
            "ld_assets: resource pack stack overrode {overridden_count}/{} textures",
            names.len()
        );
    }
    let size = loaded.iter().filter_map(|(_, i)| i.as_ref().map(|i| i.width())).max().unwrap_or(16).max(1);

    let mut set = TextureSet { size, names: vec![MISSING.to_string()], layers: vec![missing_texture(size)] };
    for (name, img) in loaded {
        let pixels = match img {
            Some(i) if i.width() == size => i.into_raw(),
            Some(i) => {
                image::imageops::resize(&i, size, size, image::imageops::FilterType::Nearest).into_raw()
            }
            None => missing_texture(size),
        };
        set.names.push(name);
        set.layers.push(pixels);
    }
    set
}

/// Magenta/black checkerboard (2×2 squares).
fn missing_texture(size: u32) -> Vec<u8> {
    let half = (size / 2).max(1);
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let on = (x / half + y / half).is_multiple_of(2);
            px.extend_from_slice(if on { &[248, 0, 248, 255] } else { &[0, 0, 0, 255] });
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
    }

    #[test]
    fn real_blocks_file_loads_and_every_texture_exists() {
        let reg = load_blocks(&assets()).expect("blocks.toml must parse");
        let biomes = load_biomes(&assets()).expect("biomes.toml must parse");
        // Every block a biome names must exist.
        for (_, b) in biomes.iter() {
            for name in [&b.surface, &b.filler, &b.underwater]
                .into_iter()
                .chain(b.deep_filler.as_ref())
                .chain(b.plants.keys())
            {
                assert!(reg.id(name).is_some(), "biome '{}' uses unknown block '{name}'", b.name);
            }
        }
        assert!(reg.id("grass_block").is_some());
        for name in reg.texture_names() {
            let p = assets().join("textures/block").join(format!("{name}.png"));
            assert!(p.is_file(), "texture file missing: {}", p.display());
        }
        let set = load_block_textures(&assets(), &reg.texture_names());
        assert_eq!(set.size, 16);
        assert_eq!(set.layers.len(), reg.texture_names().len() + 1);
        assert!(set.layers.iter().all(|l| l.len() == 16 * 16 * 4));
    }

    #[test]
    fn lore_loads_with_names_substituted() {
        let lore = load_lore(&assets()).expect("lore.toml must parse");
        for era in ["golden", "expansion", "deep"] {
            assert!(lore.era(era).len() >= 3, "era {era} needs fragments");
        }
        assert!(lore.fragments.iter().all(|(_, t)| !t.contains('{')));
        assert!(parse_lore("[names]\n[[fragment]]\nera='golden'\ntext='{nobody}'\n").is_err());
        assert!(parse_lore("[names]\n[[fragment]]\nera='future'\ntext='x'\n").is_err());
    }

    #[test]
    fn missing_texture_falls_back() {
        let set = load_block_textures(&assets(), &["definitely_not_a_texture".into(), "stone".into()]);
        assert_eq!(set.layer_of("definitely_not_a_texture"), 1);
        assert_eq!(set.layers[1], missing_texture(16));
        assert_eq!(set.layer_of("unknown"), 0);
        assert_ne!(set.layers[2], missing_texture(16));
    }

    #[test]
    fn real_zip_resource_pack_overrides_blocks_items_entities_and_grass_overlay() {
        use std::io::Write;
        let tmp = std::env::temp_dir().join("loredrop_test_zip_pack_101");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let zip_path = tmp.join("TestPack.zip");

        let make_png = |rgba: [u8; 4], w: u32, h: u32| -> Vec<u8> {
            let img = image::RgbaImage::from_pixel(w, h, image::Rgba(rgba));
            let mut cursor = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(img).write_to(&mut cursor, image::ImageFormat::Png).unwrap();
            cursor.into_inner()
        };

        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(file);
            let opts = zip::write::SimpleFileOptions::default();

            // Root-folder wrapped pack with pack.mcmeta & pack.png
            zw.start_file("MyPackRoot/pack.mcmeta", opts).unwrap();
            zw.write_all(br#"{"pack":{"pack_format":34,"description":"\u00a7aCustom Crisp Pack"}}"#).unwrap();
            zw.start_file("MyPackRoot/pack.png", opts).unwrap();
            zw.write_all(&make_png([10, 20, 30, 255], 16, 16)).unwrap();

            // Modern block
            zw.start_file("MyPackRoot/assets/minecraft/textures/block/stone.png", opts).unwrap();
            zw.write_all(&make_png([12, 34, 56, 255], 16, 16)).unwrap();
            // Legacy 1.12 block name in plural folder
            zw.start_file("MyPackRoot/assets/minecraft/textures/blocks/planks_oak.png", opts).unwrap();
            zw.write_all(&make_png([99, 88, 77, 255], 16, 16)).unwrap();
            // Grass side + overlay compositing
            zw.start_file("MyPackRoot/assets/minecraft/textures/block/grass_block_side.png", opts).unwrap();
            zw.write_all(&make_png([100, 60, 30, 255], 16, 16)).unwrap();
            zw.start_file("MyPackRoot/assets/minecraft/textures/block/grass_block_side_overlay.png", opts)
                .unwrap();
            zw.write_all(&make_png([200, 200, 200, 255], 16, 16)).unwrap();
            // Legacy item name
            zw.start_file("MyPackRoot/assets/minecraft/textures/items/wood_sword.png", opts).unwrap();
            zw.write_all(&make_png([210, 150, 40, 255], 16, 16)).unwrap();
            // Standard 64x64 Minecraft zombie entity sheet
            zw.start_file("MyPackRoot/assets/minecraft/textures/entity/zombie/zombie.png", opts).unwrap();
            zw.write_all(&make_png([40, 180, 60, 255], 64, 64)).unwrap();
            zw.finish().unwrap();
        }

        let found = discover_all_packs(&tmp);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].description, "Custom Crisp Pack");
        assert!(found[0].icon_png.is_some());

        let names = vec![
            "stone".into(),
            "oak_planks".into(),
            "grass_block_side".into(),
            "item/wooden_sword".into(),
            "entity/zombie_face".into(),
        ];
        let set = load_block_textures_with_packs(&assets(), std::slice::from_ref(&zip_path), &names);
        assert_eq!(&set.layers[set.layer_of("stone") as usize][0..4], &[12, 34, 56, 255]);
        assert_eq!(&set.layers[set.layer_of("oak_planks") as usize][0..4], &[99, 88, 77, 255]);
        // Grass overlay tinted [0.57, 0.74, 0.35] * 200 ≈ [114, 148, 70]
        let gpx = &set.layers[set.layer_of("grass_block_side") as usize][0..4];
        assert!(gpx[1] > gpx[0] && gpx[1] > gpx[2], "grass_block_side overlay should be tinted green: {gpx:?}");
        assert_eq!(&set.layers[set.layer_of("item/wooden_sword") as usize][0..4], &[210, 150, 40, 255]);
        assert_eq!(&set.layers[set.layer_of("entity/zombie_face") as usize][0..4], &[40, 180, 60, 255]);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
