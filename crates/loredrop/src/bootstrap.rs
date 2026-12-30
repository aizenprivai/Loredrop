//! Platform-agnostic asset loading and world initialization shared between
//! desktop (`loredrop`) and Xbox UWP (`loredrop_xbox`).

use crate::entities::ItemLook;
use crate::icons;
use crate::world::World;
use ld_config::Settings;
use std::collections::HashMap;
use std::sync::Arc;

/// Default plains-like grass tint used for item icons and fallback tinting.
pub const GRASS_TINT: [f32; 3] = [0.57, 0.74, 0.35];
/// Default foliage tint used for item icons and fallback tinting.
pub const FOLIAGE_TINT: [f32; 3] = [0.47, 0.67, 0.18];
/// Murky blue used for the sky/fog when the camera is under water.
pub const UNDERWATER: [f32; 3] = [0.08, 0.22, 0.45];

/// Everything loaded from the `assets/` folder that the app needs at startup.
pub struct Loaded {
    pub world: World,
    pub textures: ld_assets::TextureSet,
    pub items: Arc<ld_game::ItemRegistry>,
    pub recipes: Arc<ld_game::RecipeBook>,
    pub drops: Arc<ld_game::mining::DropTable>,
    pub lore: Arc<ld_assets::Lore>,
    pub mobs: Arc<ld_game::mobs::MobRegistry>,
    pub icons: Vec<icons::Icon>,
    pub looks: Vec<ItemLook>,
    pub crack_layers: [u32; 10],
    /// Texture layer per name, for creature skins and other entity textures.
    pub layers: HashMap<String, u32>,
}

/// Loads all game data, textures, registries, icons, and initializes the world.
pub fn load_game(settings: &Settings, seed: Option<u64>) -> Result<Loaded, Box<dyn std::error::Error>> {
    let (world, textures) = load_world(settings, seed)?;
    let assets = ld_assets::find_assets_dir().ok_or("assets folder not found")?;
    let items =
        Arc::new(ld_game::ItemRegistry::new(&world.registry, &ld_assets::read_data(&assets, "items.toml")?)?);
    let icons = icons::render_all(&items, &world.registry, &textures, &assets, [GRASS_TINT, FOLIAGE_TINT]);
    let recipes =
        Arc::new(ld_game::RecipeBook::from_toml(&ld_assets::read_data(&assets, "recipes.toml")?, &items)?);
    let drops = Arc::new(ld_game::mining::DropTable::new(&world.registry, &items)?);
    let lore = Arc::new(ld_assets::load_lore(&assets)?);
    let mobs = Arc::new(ld_game::mobs::MobRegistry::from_toml(
        &ld_assets::read_data(&assets, "mobs.toml")?,
        &items,
        &world.biomes,
    )?);
    let layers = textures.names.iter().enumerate().map(|(i, n)| (n.clone(), i as u32)).collect();
    let looks = item_looks(&items, &world.registry, &textures);
    let crack_layers = std::array::from_fn(|i| textures.layer_of(&format!("destroy_stage_{i}")) as u32);
    log::info!(
        "{} items, {} icons, {} recipes",
        items.len(),
        icons.len(),
        recipes.shaped.len() + recipes.shapeless.len() + recipes.smelting.len()
    );
    Ok(Loaded { world, textures, items, recipes, drops, lore, mobs, icons, looks, crack_layers, layers })
}

/// How each item looks when dropped in the world.
pub fn item_looks(
    items: &ld_game::ItemRegistry,
    blocks: &ld_world::BlockRegistry,
    tex: &ld_assets::TextureSet,
) -> Vec<ItemLook> {
    let pack =
        |c: [f32; 3]| ((c[0] * 255.0) as u32) << 16 | ((c[1] * 255.0) as u32) << 8 | (c[2] * 255.0) as u32;
    let tint = |t: ld_world::Tint| match t {
        ld_world::Tint::Grass => pack(GRASS_TINT),
        ld_world::Tint::Foliage => pack(FOLIAGE_TINT),
        _ => 0xFF_FFFF,
    };
    items
        .iter()
        .map(|(_, d)| match d.kind {
            ld_game::ItemKind::Block(id) => {
                let b = blocks.get(id);
                if b.shape == ld_world::Shape::Cross {
                    ItemLook::Flat { layer: tex.layer_of(&b.textures[0]) as u32, tint: tint(b.tints[0]) }
                } else {
                    ItemLook::Cube {
                        layers: std::array::from_fn(|f| tex.layer_of(&b.textures[f]) as u32),
                        tints: std::array::from_fn(|f| tint(b.tints[f])),
                    }
                }
            }
            _ => {
                ItemLook::Flat { layer: tex.layer_of(&format!("item/{}", d.texture)) as u32, tint: 0xFF_FFFF }
            }
        })
        .collect()
}

/// Texture names for the shared texture array: every block texture, item
/// sprites (for dropped items) and the 10 block-breaking crack stages.
pub fn all_texture_names(blocks: &ld_world::BlockRegistry, assets: &std::path::Path) -> Vec<String> {
    let mut names = blocks.texture_names();
    names.extend((0..10).map(|i| format!("destroy_stage_{i}")));
    if let Ok(dir) = std::fs::read_dir(assets.join("textures").join("entity")) {
        let mut skins: Vec<String> = dir
            .flatten()
            .filter_map(|e| {
                e.file_name().to_str().and_then(|n| n.strip_suffix(".png")).map(|n| format!("entity/{n}"))
            })
            .collect();
        skins.sort();
        names.extend(skins);
    }
    if let Ok(dir) = std::fs::read_dir(assets.join("textures").join("item")) {
        let mut items: Vec<String> = dir
            .flatten()
            .filter_map(|e| {
                e.file_name().to_str().and_then(|n| n.strip_suffix(".png")).map(|n| format!("item/{n}"))
            })
            .collect();
        items.sort();
        names.extend(items);
    }
    if let Ok(dir) = std::fs::read_dir(assets.join("textures").join("skins")) {
        let mut skins: Vec<String> = dir
            .flatten()
            .filter_map(|e| {
                e.file_name().to_str().and_then(|n| n.strip_suffix(".png")).map(|n| format!("skin/{n}"))
            })
            .collect();
        skins.sort();
        names.extend(skins);
    }
    names
}

/// Loads block/biome registries, textures, and constructs the streaming `World`.
pub fn load_world(
    settings: &Settings,
    seed: Option<u64>,
) -> Result<(World, ld_assets::TextureSet), Box<dyn std::error::Error>> {
    let assets = ld_assets::find_assets_dir()
        .ok_or("could not find the 'assets' folder (set LOREDROP_ASSETS to its location)")?;
    log::info!("assets: {}", assets.display());
    let registry = Arc::new(ld_assets::load_blocks(&assets)?);
    let textures = ld_assets::load_block_textures(&assets, &all_texture_names(&registry, &assets));
    log::info!(
        "loaded {} block types, {} textures ({}px)",
        registry.len(),
        textures.layers.len(),
        textures.size
    );
    let biomes = Arc::new(ld_assets::load_biomes(&assets)?);
    let ores = ld_assets::read_data(&assets, "ores.toml")?;
    let seed = seed.unwrap_or_else(|| {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        (t.as_nanos() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    });
    log::info!("world seed: {}", seed as i64);
    let mesh_table = Arc::new(ld_mesh::MeshTable::new(&registry, Some(&biomes), |n| textures.layer_of(n)));
    let generator = Arc::new(ld_worldgen::Overworld::new(seed, &registry, biomes.clone(), &ores)?);
    let world =
        World::new(registry, biomes, seed, generator, mesh_table, settings.performance.worker_threads);
    Ok((world, textures))
}
