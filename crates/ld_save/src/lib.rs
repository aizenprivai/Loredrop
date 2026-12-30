//! # ld_save — Phase 9 world & player persistence
//!
//! Saves and loads Loredrop worlds safely using atomic write-then-rename
//! (`*.tmp` → target file) so a crash or Xbox UWP suspend never corrupts a
//! save. Block edits and inventory items are stored by **name** rather than
//! numeric ID so worlds remain loadable as new blocks/items are added.

use ld_core::coords::BlockPos;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// Current on-disk save format version.
pub const FORMAT_VERSION: u32 = 1;

/// World-level metadata (`world.toml`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorldMeta {
    pub format_version: u32,
    pub seed: u64,
    pub time_ticks: u64,
    pub season_override: Option<String>,
    pub raining: bool,
    pub thundering: bool,
}

/// One serialized inventory stack (by item name, so IDs can change safely).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedStack {
    pub slot: usize,
    pub item: String,
    pub count: u16,
    pub damage: u16,
}

/// Player state (`player.toml`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerSave {
    pub pos: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
    pub creative: bool,
    pub health: f32,
    pub food: i32,
    pub saturation: f32,
    pub air: i32,
    pub selected_slot: usize,
    pub inventory: Vec<SavedStack>,
    pub journal: Vec<(String, usize)>,
}

/// One modified block stored by world position and block name.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedBlockEdit {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub block: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct BlockEditsFile {
    edits: Vec<SavedBlockEdit>,
    hollow_placed: Vec<[i32; 3]>,
}

/// Complete snapshot of a Loredrop world ready to write to or read from disk.
#[derive(Debug, Clone)]
pub struct WorldSave {
    pub meta: WorldMeta,
    pub player: PlayerSave,
    pub block_edits: HashMap<BlockPos, String>,
    pub hollow_placed: Vec<BlockPos>,
}

/// Writes `content` atomically to `path` via a sibling `.tmp` file + rename.
fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create dir {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, content).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("rename {} -> {}: {e}", tmp.display(), path.display()))
}

/// Saves a complete [`WorldSave`] into `dir` (`world.toml`, `player.toml`, `blocks.toml`).
pub fn save_world(dir: &Path, save: &WorldSave) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create save dir {}: {e}", dir.display()))?;

    let meta_toml = toml::to_string_pretty(&save.meta).map_err(|e| format!("serialize world.toml: {e}"))?;
    write_atomic(&dir.join("world.toml"), &meta_toml)?;

    let player_toml =
        toml::to_string_pretty(&save.player).map_err(|e| format!("serialize player.toml: {e}"))?;
    write_atomic(&dir.join("player.toml"), &player_toml)?;

    let mut edits: Vec<SavedBlockEdit> = save
        .block_edits
        .iter()
        .map(|(p, name)| SavedBlockEdit { x: p.x, y: p.y, z: p.z, block: name.clone() })
        .collect();
    edits.sort_by_key(|e| (e.x, e.y, e.z));
    let hollow_placed = save.hollow_placed.iter().map(|p| [p.x, p.y, p.z]).collect();
    let blocks_file = BlockEditsFile { edits, hollow_placed };
    let blocks_toml =
        toml::to_string_pretty(&blocks_file).map_err(|e| format!("serialize blocks.toml: {e}"))?;
    write_atomic(&dir.join("blocks.toml"), &blocks_toml)?;

    log::info!(
        "ld_save: saved world (seed={}, {} block edits, {} inventory stacks) to {}",
        save.meta.seed as i64,
        save.block_edits.len(),
        save.player.inventory.len(),
        dir.display()
    );
    Ok(())
}

/// Summary of one saved world shown in the Main Menu world selector.
#[derive(Debug, Clone)]
pub struct WorldSummary {
    pub id: String,
    pub dir: std::path::PathBuf,
    pub seed: u64,
    pub time_ticks: u64,
}

/// Sanitizes a human world name into a safe folder name.
pub fn sanitize_world_id(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let trimmed = clean.trim_matches('_');
    if trimmed.is_empty() { "world".to_string() } else { trimmed.to_string() }
}

/// Lists all saved worlds inside `saves_root` (e.g. `LocalState\saves\`).
pub fn list_worlds(saves_root: &Path) -> Vec<WorldSummary> {
    let Ok(rd) = std::fs::read_dir(saves_root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        let dir = entry.path();
        if dir.is_dir()
            && let Some(meta) = load_meta(&dir)
        {
            let id = dir.file_name().and_then(|n| n.to_str()).unwrap_or("world").to_string();
            out.push(WorldSummary { id, dir, seed: meta.seed, time_ticks: meta.time_ticks });
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// Deletes a saved world directory cleanly.
pub fn delete_world(dir: &Path) -> Result<(), String> {
    if dir.is_dir() {
        std::fs::remove_dir_all(dir).map_err(|e| format!("delete {}: {e}", dir.display()))?;
    }
    Ok(())
}

/// Reads only `world.toml` (if present) so the engine can initialize with the
/// saved seed before loading chunks.
pub fn load_meta(dir: &Path) -> Option<WorldMeta> {
    let text = std::fs::read_to_string(dir.join("world.toml")).ok()?;
    match toml::from_str::<WorldMeta>(&text) {
        Ok(meta) => Some(meta),
        Err(e) => {
            log::warn!("ld_save: could not parse {}/world.toml: {e}", dir.display());
            None
        }
    }
}

/// Loads a saved world from `dir`. Returns `Ok(None)` if no save exists yet.
pub fn load_world(dir: &Path) -> Result<Option<WorldSave>, String> {
    let meta_path = dir.join("world.toml");
    if !meta_path.is_file() {
        return Ok(None);
    }
    let meta_text = std::fs::read_to_string(&meta_path).map_err(|e| format!("read world.toml: {e}"))?;
    let meta: WorldMeta = toml::from_str(&meta_text).map_err(|e| format!("parse world.toml: {e}"))?;

    let player_text =
        std::fs::read_to_string(dir.join("player.toml")).map_err(|e| format!("read player.toml: {e}"))?;
    let player: PlayerSave = toml::from_str(&player_text).map_err(|e| format!("parse player.toml: {e}"))?;

    let mut block_edits = HashMap::new();
    let mut hollow_placed = Vec::new();
    let blocks_path = dir.join("blocks.toml");
    if blocks_path.is_file() {
        let blocks_text =
            std::fs::read_to_string(&blocks_path).map_err(|e| format!("read blocks.toml: {e}"))?;
        let bf: BlockEditsFile =
            toml::from_str(&blocks_text).map_err(|e| format!("parse blocks.toml: {e}"))?;
        for e in bf.edits {
            block_edits.insert(BlockPos::new(e.x, e.y, e.z), e.block);
        }
        hollow_placed = bf.hollow_placed.into_iter().map(|p| BlockPos::new(p[0], p[1], p[2])).collect();
    }

    log::info!(
        "ld_save: loaded world (seed={}, {} block edits, {} inventory stacks) from {}",
        meta.seed as i64,
        block_edits.len(),
        player.inventory.len(),
        dir.display()
    );
    Ok(Some(WorldSave { meta, player, block_edits, hollow_placed }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_save_round_trips_atomically() {
        let dir = std::env::temp_dir().join(format!("loredrop_save_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let mut edits = HashMap::new();
        edits.insert(BlockPos::new(10, 65, -4), "oak_planks".into());
        edits.insert(BlockPos::new(10, 66, -4), "torch".into());

        let save = WorldSave {
            meta: WorldMeta {
                format_version: FORMAT_VERSION,
                seed: 42,
                time_ticks: 18_500,
                season_override: Some("Winter".into()),
                raining: true,
                thundering: false,
            },
            player: PlayerSave {
                pos: [12.5, 65.0, -3.25],
                yaw: 90.0,
                pitch: -12.0,
                flying: true,
                creative: false,
                health: 18.0,
                food: 16,
                saturation: 4.5,
                air: 300,
                selected_slot: 2,
                inventory: vec![SavedStack { slot: 0, item: "stone_pickaxe".into(), count: 1, damage: 12 }],
                journal: vec![("golden".into(), 0)],
            },
            block_edits: edits,
            hollow_placed: vec![BlockPos::new(1, 64, 1)],
        };

        save_world(&dir, &save).expect("save_world should succeed");
        let loaded = load_world(&dir).expect("load_world should succeed").expect("save should exist");
        assert_eq!(loaded.meta, save.meta);
        assert_eq!(loaded.player, save.player);
        assert_eq!(loaded.block_edits, save.block_edits);
        assert_eq!(loaded.hollow_placed, save.hollow_placed);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
