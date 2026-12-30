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
    /// Full path on disk (directory or `.zip` archive).
    pub path: PathBuf,
    pub is_zip: bool,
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
            && (p.join("assets").join("minecraft").join("textures").is_dir() || p.join("textures").is_dir())
        {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("pack").to_string();
            packs.push(ResourcePackInfo { name, path: p, is_zip: false });
        } else if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
            let name = p.file_stem().and_then(|n| n.to_str()).unwrap_or("pack").to_string();
            packs.push(ResourcePackInfo { name, path: p, is_zip: true });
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

/// Opens a texture from a `.zip` Minecraft/Loredrop resource pack, if present.
fn read_from_zip(
    archive: &mut zip::ZipArchive<std::fs::File>,
    sub: &str,
    file: &str,
) -> Option<image::DynamicImage> {
    use std::io::Read;
    let candidates = [format!("assets/minecraft/textures/{sub}/{file}"), format!("textures/{sub}/{file}")];
    for c in &candidates {
        if let Ok(mut entry) = archive.by_name(c) {
            let mut buf = Vec::new();
            if entry.read_to_end(&mut buf).is_ok()
                && let Ok(img) = image::load_from_memory(&buf)
            {
                return Some(img);
            }
        }
    }
    None
}

/// Same as [`load_block_textures`], explicitly specifying resource pack stack
/// (`packs[0]` is lowest priority, `packs.last()` is highest priority — matching
/// Minecraft's stack where the top selected pack overrides lower ones).
pub fn load_block_textures_with_packs(assets: &Path, packs: &[PathBuf], names: &[String]) -> TextureSet {
    enum PackSource {
        Dir(PathBuf),
        Zip(zip::ZipArchive<std::fs::File>),
    }

    let mut opened: Vec<PackSource> = Vec::new();
    for p in packs {
        if p.is_dir() {
            opened.push(PackSource::Dir(p.clone()));
        } else if p.is_file()
            && let Ok(f) = std::fs::File::open(p)
            && let Ok(z) = zip::ZipArchive::new(f)
        {
            opened.push(PackSource::Zip(z));
        }
    }

    let mut loaded: Vec<(String, Option<image::RgbaImage>)> = Vec::new();
    for name in names {
        let (sub, file) = if let Some(item) = name.strip_prefix("item/") {
            ("item", format!("{item}.png"))
        } else if let Some(skin) = name.strip_prefix("entity/") {
            ("entity", format!("{skin}.png"))
        } else if let Some(pskin) = name.strip_prefix("skin/") {
            ("skins", format!("{pskin}.png"))
        } else {
            ("block", format!("{name}.png"))
        };

        let mut found: Option<image::DynamicImage> = None;
        for src in opened.iter_mut().rev() {
            match src {
                PackSource::Dir(dir) => {
                    let mc = dir.join("assets").join("minecraft").join("textures").join(sub).join(&file);
                    let native = dir.join("textures").join(sub).join(&file);
                    if mc.is_file() {
                        if let Ok(i) = image::open(&mc) {
                            found = Some(i);
                            break;
                        }
                    } else if native.is_file()
                        && let Ok(i) = image::open(&native)
                    {
                        found = Some(i);
                        break;
                    }
                }
                PackSource::Zip(archive) => {
                    if let Some(i) = read_from_zip(archive, sub, &file) {
                        found = Some(i);
                        break;
                    }
                }
            }
        }

        let dyn_img = match found {
            Some(i) => Some(i),
            None => {
                let fallback = assets.join("textures").join(sub).join(&file);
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
}
