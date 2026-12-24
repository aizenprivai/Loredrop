# Loredrop — Xbox Developer Mode Roadmap

> **Derived from:** [`ROADMAP.md`](../ROADMAP.md) and [`TODO.md`](../TODO.md)  
> **Branch:** `feature/xbox-devmode-port`  
> **Target Hardware:** Physical Xbox Series S (`192.168.1.116`, Developer Mode, UWP Game Mode)  
> **Last Updated:** 2026-12-24

This document maps every phase of Loredrop's official roadmap to the Xbox Developer Mode port, plus Xbox-specific engineering milestones, hardware validation results, known limitations, and blockers.

### Status Legend
- `✅ Verified (PC + Xbox)` — Implemented, packaged, deployed, and verified on physical Xbox Series S.
- `🟡 Implemented (Build Verified, Pending Xbox Hardware Test)` — Compiles cleanly for `x86_64-uwp-windows-msvc` and passes host tests; awaiting physical console validation.
- `🔧 In Progress` — Active implementation.
- `⏳ Planned` — Not started.
- `⛔ Blocked` — Blocked by external hardware/network/platform constraint (documented below).

---

## 1. Original Roadmap Compatibility Matrix

| Original Phase | Original Status (`ROADMAP.md`) | Xbox Compatibility | Xbox Port Status | Notes |
|---|---|---|---|---|
| **0 — Game design & interview** | ✅ Complete | Fully compatible | ✅ Complete | Preserves Loredrop's identity, rules, and mechanics |
| **1 — Technical research & architecture** | ✅ Complete | High reuse (9/11 crates pure Rust) | ✅ Complete | `ld_render` uses `wgpu` 30 DX12 backend; only `loredrop` desktop executable is `winit`-coupled |
| **2 — Core engine foundation** | ✅ Complete | Needs UWP host + DX12 surface + gamepad | 🔧 In Progress | Replace `winit` with WinRT `CoreWindow` (`loredrop_xbox`); add Xbox gamepad + TV-safe HUD scaling; UWP `LocalFolder` for `settings.toml` |
| **3 — Voxel engine & chunk system** | ✅ Complete | Pure Rust (`ld_world`, `ld_mesh`) | 🟡 Ready for reuse | Palette-compressed chunks, greedy meshing, AO, frustum culling work unchanged on `x86_64-uwp-windows-msvc` |
| **4 — Procedural world generation** | ✅ Complete | Pure Rust (`ld_worldgen`) | 🟡 Ready for reuse | 11 biomes, caves, ores, ruins, oceans, rivers compile unchanged |
| **5 — Core gameplay** | ✅ Complete | Logic reusable; UI needs controller nav | 🔧 In Progress | `ld_game` pure Rust; `screens.rs` (inventory, crafting, furnace, tablets) adapted for D-pad/stick + `A`/`X`/`B` |
| **6 — Survival systems** | ✅ Complete | Pure Rust (`ld_game::stats`, `combat`) | 🟡 Ready for reuse | Health, hunger, armour, swimming, death/respawn work unchanged |
| **7 — Entities & AI** | ✅ Complete | Pure Rust (`ld_game::mobs`, `mobs/`) | 🟡 Ready for reuse | Passive/hostile AI, A* pathfinding, and the Hollow work unchanged |
| **8 — World simulation & atmosphere** | 🟡 Parts 1–5 done; 6–7 pending | Parts 1–5 ready; Part 7 (`kira` audio) needs WASAPI/XAudio2 UWP verification | 🟡 Parts 1–5 ready | Day/night, lighting, weather, fluids, falling blocks work unchanged; audio (`kira`) will be validated on Xbox when Phase 8 Part 7 lands |
| **9 — Persistence & advanced systems** | ⏳ Planned | Must target UWP `LocalFolder` | ⏳ Planned | Save files will live under `ApplicationData::Current().LocalFolder()` on Xbox |
| **10 — Optimisation & performance (LOD)** | ⏳ Planned | High priority for Xbox Series S 60 FPS | ⏳ Planned | Shared GPU buffer arena + multi-draw-indirect (KB-006) + LOD for 12–16 chunk RD at 1080p/4K |
| **11 — Polish & release candidate** | ⏳ Planned | Console-native pause & settings UI | ⏳ Planned | Pause menu on `Menu` button, controller rebinding, TV safe-area slider |
| **Later (realms, mods, multiplayer)** | ⏳ Planned | WASM mods (`wasmtime`) JIT restricted on UWP | ⏳ Planned | Note: UWP forbids arbitrary RWX JIT pages without `codeGeneration` capability; WASM interpreter/AOT needed for Xbox mods |

---

## 2. Xbox-Specific Engineering Milestones

| Milestone | Description | Status | Evidence |
|---|---|---|---|
| **X0 — Skills & Automation Ecosystem** | 7 project skills in `.agents/skills/`, 5 specialized subagents, 8 deterministic PowerShell scripts in `scripts/xbox/` | ✅ Verified (Host) | All 7 skills discovered by Antigravity & validated via `scripts/xbox/run-tests.ps1` |
| **X1 — Shared Game Engine Extraction** | Expose `loredrop` simulation/world/mobs/screens/hud as a library (`crates/loredrop/src/lib.rs`) without breaking desktop `loredrop.exe` | ✅ Verified (Host + UWP) | `cargo test --workspace` (169 passed, 0 failed), zero `clippy` warnings |
| **X2 — Xbox UWP Host (`loredrop_xbox`)** | `x86_64-uwp-windows-msvc` executable using `windows` (`CoreApplication` / `CoreWindow`), `wgpu` DX12 surface via `WinRtWindowHandle`, UWP `LocalFolder` storage, bundled `game_assets/` | 🟡 Implemented (Build Verified, Pending Xbox Hardware Test) | Release UWP binary built: `target/x86_64-uwp-windows-msvc/release/loredrop_xbox.exe` (10.61 MB, `VCRUNTIME140_APP.dll`) |
| **X3 — Native Xbox Controller & Console UX** | `Windows.Gaming.Input.Gamepad` polling, analog movement/look with deadzone, hotbar `LB`/`RB`, virtual cursor + D-pad menu navigation, TV 10-foot UI scale (1.5× @ 1080p, 3.0× @ 4K) | 🟡 Implemented (Unit-Tested, Pending Xbox Hardware Test) | 4/4 `loredrop_xbox` unit tests pass (`gamepad`, `tv_pixels_per_point`) |
| **X4 — MSIX Packaging & Signing** | `xbox/AppxManifest.xml`, visual tile assets (`xbox/Assets/*.png`), `makeappx.exe` packaging, `signtool.exe` SHA256 dev signing (`scripts/xbox/package-xbox.ps1`) | ✅ Verified (Host) | Signed `target/xbox-dist/Loredrop_x64.msix` (4.56 MB, 211 payload files) |
| **X5 — Physical Xbox Series S Deployment** | Deploy `.msix` to `192.168.1.116:11443` via Windows Device Portal, set Game Mode, launch and verify startup logs | ⛔ Blocked | Console `192.168.1.116` unreachable on LAN (100% ping loss, TCP `11443` timeout as of 2026-12-24) |
| **X6 — Physical Hardware Validation & Tuning** | Validate 60 FPS pacing, memory usage, controller navigation, TV readability, storage persistence, and soak stability on Xbox Series S | ⏳ Pending X5 | Will record WDP `/api/resourcemanager/systemperf` and in-game `FrameStats` once console is online |

---

## 3. Current Blockers

| ID | Blocker | Impact | Required Action |
|---|---|---|---|
| **BLK-XBOX-001** | Physical Xbox Series S (`192.168.1.116`) is unreachable on the local network (`192.168.1.18/24` — ICMP timeout and TCP `11443` timeout). | Blocks physical deployment (X5) and hardware validation (X6). PC/UWP compilation, MSIX packaging, and host testing are unaffected and continue in parallel. | Power on the Xbox Series S in Developer Mode, confirm its current LAN IP and that Windows Device Portal (`11443`) is enabled, and provide WDP username/password if authentication is enabled. |

---

## 4. Known Xbox UWP Limitations & Architecture Notes

1. **No Vulkan on Xbox:** Xbox Series S only supports DirectX 12 (and D3D11/ANGLE). `loredrop_xbox` forces `ld_config::Backend::Dx12` on `wgpu` 30.
2. **UWP Sandbox Filesystem:** The package install directory (`InstalledLocation`) is read-only. All writable data (`settings.toml`, logs, screenshots, future saves) must be written to `ApplicationData::Current().LocalFolder()`.
3. **App Mode vs Game Mode:** Newly sideloaded UWP packages default to *App* mode (~1 GB RAM). Switching to *Game* mode in Xbox Dev Home unlocks ~5 GB RAM and 6 CPU cores.
4. **No Desktop `winit`:** `winit` 0.30 targets Win32 `HWND` (`user32.dll`), which is not allowed in Xbox UWP. `loredrop_xbox` implements a native WinRT `IFrameworkView` / `CoreWindow` host instead.
5. **WASM Mods (Future):** UWP restricts dynamic RWX memory allocation unless `codeGeneration` capability is granted; future Xbox mod support should evaluate AOT or interpreter execution.
6. **`wgpu-hal` DX12 Desktop DLL Imports (`dumpbin` Audit Finding):** `dumpbin /imports` on `loredrop_xbox.exe` confirmed `VCRUNTIME140_APP.dll`, `api-ms-win-core-winrt-l1-1-0.dll`, and `dxgi.dll`, but `wgpu-hal` 30.0.2's DX12 backend still imports 6 display-query functions from `user32.dll` (`GetMonitorInfoW`, `GetClientRect`, `QueryDisplayConfig`, `MonitorFromWindow`, `DisplayConfigGetDeviceInfo`, `GetDisplayConfigBufferSizes`) and 4 driver-version functions from `setupapi.dll` (`SetupDi*`). When deploying on the physical Xbox Series S (X5), if Xbox OS loader rejects `user32.dll` or `setupapi.dll`, a small `[patch.crates-io]` override of `wgpu-hal` gating those calls under `#[cfg(not(target_vendor = "uwp"))]` will eliminate them cleanly.

---

## 5. Hardware Validation Results

*No physical Xbox Series S runs have been executed yet because `192.168.1.116` is currently unreachable (see `BLK-XBOX-001`). Host baseline results:*

- **2026-12-24 (Host PC — Windows x64, `rustc` 1.100 / `nightly`):**
  - `cargo test --workspace`: **165 passed, 0 failed, 2 ignored**.
  - Windows SDK `10.0.26100.0`: `makeappx.exe`, `signtool.exe`, `WinAppDeployCmd.exe`, `WindowsApp.lib` verified present.
  - `rust-src` on `nightly` verified present for `x86_64-uwp-windows-msvc` `-Z build-std` builds.
