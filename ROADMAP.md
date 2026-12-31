# Loredrop — Roadmap

Each phase ends with a report and requires director approval before the next begins.

| Phase | Name | Status |
|---|---|---|
| 0 | Game design & interview | ✅ Complete (GDD approved) |
| 1 | Technical research & architecture | ✅ Complete (architecture approved) |
| 2 | Core engine foundation | ✅ Complete (approved; Linux, Windows & Xbox Series S tested) |
| 3 | Voxel engine & chunk system | ✅ Complete (approved) |
| 4 | Procedural world generation | ✅ Complete (approved) |
| 5 | Core gameplay | ✅ Complete (approved) |
| 6 | Survival systems | ✅ Complete (approved) |
| 7 | Entities & AI | ✅ Complete (approved) |
| 8 | World simulation & atmosphere (incl. seasons & audio) | ✅ Complete (Parts 1–7 done; verified on PC & Xbox Series S @ 120 FPS) |
| 9 | Persistence & advanced systems (`ld_save` world/player/block-edit saves) | ✅ Complete (PC & Xbox UWP `LocalFolder\saves\`) |
| 10 | Optimisation & performance (shared GPU arena, multi-draw-indirect, occlusion culling, LOD) | ⏳ |
| 11 | Polish & release candidate (unified Minecraft Java UI, view bobbing, sprint FOV, 16×16 art pass, 18-stele deep lore) | ✅ Complete (v1.0.2; verified on PC & Xbox Series S @ 120 FPS) |
| 12 | **Minecraft Texture Packs, `.mcmeta` Animations, Fresh Animations (CEM) & Modrinth Browser** | ✅ Complete (v1.0.2; `.zip` stacker, 100% block/item/icon/grass/mob overrides, `.mcmeta` GPU animations, CEM/Fresh Animations, Modrinth 1-click browser) |
| 13 | **Optional Mod Loader & Modular Client HUD** (Armor HUD, WAILA, Fullbright, Zoom, HUD Layout Switcher, Hot-Reloadable Data Packs) | ✅ Complete (v1.0.9; verified on PC & Xbox Series S @ 120 FPS) |
| 14 | **Shader Loader & Iris / OptiFine `.zip` Shader Pack Support** (Downloaded `.zip` packs only, Modrinth Shader Browser, `naga` GLSL→WGSL transpiler, 2048×2048 dynamic sun shadow map + `shaders.properties`) | ✅ Complete (v1.0.9; verified on physical Xbox Series S with real downloaded Iris `.zip` packs) |
| 15 | **50 Crazy-Good Player & Developer Features** (see catalog below) | 🟡 In progress (v1.0.9: #1 Vein Miner/Tree Capitator, #2 Dynamic Held-Item Lighting, #5 Live Minimap HUD, #15 Xbox Controller Rumble live) |
| Later | Fire realm, final realm & boss, ruins/lore expansion, multiplayer, mobile | ⏳ |

---

## Phase 12 — Minecraft Texture Packs & Modrinth Integration
- [x] Direct Minecraft Java `assets/minecraft/textures/{block,item,entity}/*.png` folder overlay loader (`ld_assets::discover_resource_packs`)
- [x] `.zip` Minecraft resource pack reader & priority stacker (zero extraction needed on PC or Xbox)
- [x] **Modrinth Resource Pack Browser** (`https://api.modrinth.com/v2/search?facets=[["project_type:resourcepack"]]`) — search, 1-click download & hot-reload straight into `resourcepacks/` on Xbox Series S!
- [x] `.mcmeta` animated textures (live GPU frame cycling), `grass_block_side_overlay` green compositing, entity sheet cropping, and **Fresh Animations / OptiFine CEM (`.jem`/`.jpm`)** articulated mob animations.

## Phase 13 — Optional Mod Loader & Modular Client HUD
- [x] Live toggleable **Mod Loader / HUD Modules** menu (Armor HUD with durability %, FPS/TPS Pill, XYZ Coords Pill, Day/Clock/Season Pill, Target Block Info WAILA, Fullbright, Zoom)
- [x] Configurable HUD Layout Position switcher (`Top-Left` / `Top-Right` / `Bottom-Left`, automatic opposite-corner Minimap placement)
- [x] Hot-reloadable data packs (`LocalState\datapacks\` — live reload for `lore.toml` & `recipes.toml` overrides)

## Phase 14 — Shader Loader & Iris / OptiFine Shader Pack Compatibility
- [x] Real downloaded-only Iris `.zip` shaderpack loader (`LocalState\shaderpacks\`, zero preinstalled fake presets) + **Modrinth Shaders Browser**
- [x] Real **2048×2048 dynamic sun shadow map (`shadowtex0`)** with 3×3 hardware PCF driven by parsed `sunPathRotation` & `shadowDistance`
- [x] On-the-fly **GLSL → WGSL** transpilation using `naga::front::glsl` → `naga::back::wgsl` with recursive `#include` expansion
- [x] Real `shaders.properties` & `#define`/`const` parsing (`shadowMapResolution`, `shadowDistance`, `sunPathRotation`, `ambientOcclusionLevel`, `clouds`, exposure/saturation/fog/water reflection)

---

## Phase 15 — 50 Crazy-Good Features (Player & Developer Catalog)

### Gameplay & Quality of Life (1–15)
- [x] 1. **Vein Miner / Tree Capitator (toggleable mod)** — hold Sneak while chopping a tree or mining an ore vein to harvest up to 24 connected blocks cleanly.
- [x] 2. **Dynamic Held-Item Lighting (OptiFine/Iris style)** — holding a torch or lava in main hand or off-hand lights caves around you in real time in `chunk.wgsl`.
3. **Quick-Stack to Nearby Chests (Terraria-style)** — one button dumps matching inventory items into nearby storage chests.
4. **In-World 3D Waypoints & Death Beacon** — see your last death beam and custom home/ruin markers in 3D space.
- [x] 5. **Interactive Minimap & Fullscreen Explored World Map** — live top-down terrain/elevation/water minimap with directional player arrow, N/S/E/W compass, and nearby hostile/neutral/passive mob radar dots.
6. **Building Gadgets / Symmetry & Blueprint Ghost Overlay (Litematica-style)** — project translucent block blueprints and mirror builds effortlessly.
7. **Grappling Hook & Glider (Lore-Crafted Movement)** — craft ancient Builder relics for thrilling mountain traversal.
8. **True Climbing & Ledge Vaulting** — mantle up 1.5–2 block ledges smoothly with a crisp camera dip.
9. **Campfires & Comfort Rest Bonus (Valheim-style)** — warm fires cook multiple foods, emit rising smoke plumes, and boost regen.
10. **Backpacks & Quiver Slots** — craftable leather/iron backpacks to expand survival inventory without clutter.
11. **Auto-Tool Swapper (toggleable mod)** — automatically switches to your best pickaxe/axe/shovel when mining a block.
12. **Craft-from-Nearby-Chests** — crafting tables automatically pull ingredients from adjacent chests.
13. **Sit on Stairs/Slabs & Emote Wheel** — cozy couch/multiplayer interaction wheel on D-Pad.
14. **Photo Mode / Free Camera (`Freecam`)** — detach camera, adjust time-of-day, FOV, depth-of-field, and snap 4K screenshots.
- [x] 15. **Controller Haptic Feedback & Adaptive Rumble (Xbox)** — native WinRT `Gamepad::SetVibration` tactile rumble on block break, melee hits, thunder, and player damage.

### World, Atmosphere & Immersion (16–28)
16. **True Volumetric Clouds & God Rays** — 3D drifting cloud layers with shafts of sunlight piercing forest canopies and cave openings.
17. **Reflective Water with Ripples & Caustics** — screen-space reflections, shoreline foam, and dancing underwater light patterns.
18. **3D Falling Leaves, Fireflies & Ambient Particles** — autumn leaves drifting off trees, glowing fireflies in summer forests, snowdrifts in winter.
19. **Footprints in Snow & Sand** — temporary indented footprints and dust puffs while sprinting.
20. **Dynamic Wetness & Puddles During Rain** — blocks darken and reflect the sky when wet, drying smoothly after storms pass.
21. **Echoing Cave Reverb & Biome Soundscapes** — `ld_audio` applies spatial cave reverb underground and wind howling on mountain peaks.
22. **Aurora Borealis & Shooting Stars** — shimmering northern lights in snowy biomes and winter nights.
23. **Procedural Underground Villages & Ancient Builder Megastructures** — multi-room puzzle ruins with lore vaults and rare loot.
24. **Seasonal World Changes** — frozen lakes/rivers in winter, wildflowers blooming in spring, pumpkin patches in autumn.
25. **Realistic Tree Falling Physics (optional)** — chopped trees tip over with particle bursts before breaking into logs.
26. **Lanterns, Wall Torches & Colored Crystal Lights** — true coloured block lighting (amber torches, cyan crystal lamps, crimson magma).
27. **Campfire/Furnace Chimney Smoke & Torch Sparks** — lightweight particle emitters on lit blocks.
28. **Sub-Block Chisel & Micro-Blocks (Vintage Story style)** — carve slabs, stairs, pillars, and trim directly from blocks.

### Modular Client / Competitive HUD & Accessibility (29–38)
29. **Full Armor + Offhand + Active Potion HUD** — durability bars, colour warnings, and low-durability ping sound.
30. **Keystrokes / Live Xbox Controller Input Overlay** — displays live sticks, triggers, and button presses for streamers & testers.
31. **DPS / Reach / CPS & Combat Combo Counter** — optional combat telemetry widgets for PvE/PvP feel tuning.
32. **Entity Health Bars & Damage Numbers** — crisp floating HP bars above mobs and pop-up crit damage numbers.
33. **Chunk Border & Spawnable Light-Level Overlay (`F7` / `F9`)** — visualize chunk grids and red/yellow mob-spawn tiles.
34. **Colorblind Palettes & High-Contrast Ore Outlines** — accessibility shaders and ore rim highlights.
35. **Subtitles / Directional Sound Radar** — visual sound indicators ("Zombie groans →", "Thunder roars") for accessibility & muted TV play.
36. **Quick-Swap Loadout Profiles** — save and switch between Builder, Explorer, and Combat HUD + keybind presets.
37. **In-Game Recipe & Loot Lookup (JEI / REI style)** — press one button on any item to see every recipe, smelting output, and mob drop.
38. **Quick-Resume World Snapshots (Xbox Series S)** — instant state restore on console resume with rotating auto-backups.

### Developer & Modder Superpowers (39–50)
39. **Live In-Game Frame Profiler & Flamegraph Overlay** — breakdown of chunk meshing, lighting, AI, physics, and GPU pass ms per frame.
40. **Hot-Reloading WGSL/GLSL Shaders & TOML Data Files** — edit a shader or `blocks.toml` on PC and watch it reload live on PC or Xbox over LAN!
41. **Deterministic Replay Recorder & Playback** — record input streams for reproducible bug reports and automated 120 FPS benchmarks.
42. **In-Game Console & Command Palette (`/tp`, `/time`, `/season`, `/weather`, `/give`, `/summon`, `/perf`)** — autocomplete command bar usable with keyboard or Xbox on-screen keyboard.
43. **Live Network Telemetry & Remote Dev Console (PC → Xbox)** — stream live FPS, memory, logs, and console commands over LAN without leaving your editor.
44. **Automated Visual Regression Screenshot Diffing** — capture deterministic seeded camera shots on PC & Xbox and diff against golden images.
45. **Built-in Worldgen Noise & Biome Visualizer** — inspect continent/erosion/humidity/temperature heatmaps in real time while tuning `biomes.toml`.
46. **Entity AI & Pathfinding Debug Visualizer** — render live A* paths, aggro spheres, and Hollow-placed block highlights in 3D.
47. **GPU Memory & Draw-Call Budget Inspector** — track per-section VRAM, texture array layers, and indirect draw batches live.
48. **One-Click Structure Exporter** — select any in-world build and export it directly as a procedural ruin template for `ld_worldgen`.
49. **Crash Dump & Bug-Report Bundle Generator** — one button bundles seed, coordinates, `settings.toml`, recent logs, and a screenshot.
50. **Automated Soak & Stress-Test Bot (`--autopilot --soak`)** — flies across chunks, breaks/places blocks, spawns mobs, and asserts zero memory leaks or frame spikes.
