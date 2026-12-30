# Loredrop — Xbox Developer Mode Roadmap

> **Derived from:** [`ROADMAP.md`](../ROADMAP.md) and [`TODO.md`](../TODO.md)  
> **Branch:** `feature/xbox-devmode-port`  
> **Target Hardware:** Physical Xbox Series S (`192.168.1.16`, Developer Mode, SystemOS `26100.9691`, DirectX 12 `SraKmd_arden`)  
> **Last Updated:** 2026-12-30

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
| **X2 — Xbox UWP Host (`loredrop_xbox`)** | `x86_64-uwp-windows-msvc` executable using `windows` (`CoreApplication` / `CoreWindow`), `wgpu` DX12 surface via `WinRtWindowHandle` + `CreateSwapChainForCoreWindow`, UWP `LocalFolder` storage, bundled `game_assets/` | ✅ Verified (PC + Xbox) | Release UWP binary (10.59 MB, zero `user32.dll`/`setupapi.dll`); verified running live on Xbox Series S (`1920x1080`, DX12 `SraKmd_arden`) |
| **X3 — Native Xbox Controller & Console UX** | `Windows.Gaming.Input.Gamepad` polling, analog movement/look with deadzone, hotbar `LB`/`RB`, virtual cursor + D-pad menu navigation, TV 10-foot UI scale (1.5× @ 1080p, 3.0× @ 4K) | ✅ Verified (PC + Xbox) | 4/4 unit tests pass; live Xbox telemetry confirmed `pad=true` and clean `egui` tessellation (zero warnings) |
| **X4 — MSIX Packaging & Signing** | `xbox/AppxManifest.xml` (with `Microsoft.VCLibs.140.00`), visual tile assets (`xbox/Assets/*.png`), `makeappx.exe` packaging, `signtool.exe` SHA256 dev signing (`scripts/xbox/package-xbox.ps1`) | ✅ Verified (PC + Xbox) | Signed `target/xbox-dist/Loredrop_x64.msix` (4.55 MB, 211 payload files) installed cleanly on Xbox Series S |
| **X5 — Physical Xbox Series S Deployment** | Deploy `.msix` + `Microsoft.VCLibs.x64.14.00.appx` to `192.168.1.16:11443` via Windows Device Portal, launch and verify startup logs | ✅ Verified (PC + Xbox) | `deploy-xbox.ps1 -XboxIp 192.168.1.16 -Launch` returned HTTP 200; `loredrop_xbox.exe` (PID 5064) running continuously |
| **X6 — Physical Hardware Validation & Tuning** | Validate 60 FPS pacing, memory usage, controller detection, TV readability, and storage persistence on Xbox Series S | ✅ Verified (Initial Hardware Run) | **60–61 FPS** (avg **16.66–16.68 ms**, worst 17.43–18.33 ms), **20 TPS**, 289/361 columns meshed in **4.68 s** (RD 8), **705 MB** working set, `pad=true`, `LocalState\settings.toml` & `loredrop_xbox.log` persisted |

---

## 3. Resolved & Current Blockers

| ID | Blocker | Status | Resolution |
|---|---|---|---|
| **BLK-XBOX-001** | Console unreachable at `192.168.1.116`. | ✅ Resolved (2026-12-30) | Discovered Xbox Series S Device Portal live at `192.168.1.16:11443` (SystemOS `26100.9691`). |
| **BLK-XBOX-002** | Launch failed with `0x8027025B` / `0x80070002` due to missing `Microsoft.VCLibs.140.00` and `wgpu-hal` importing `user32.dll` / `setupapi.dll`. | ✅ Resolved (2026-12-30) | Added `Microsoft.VCLibs.140.00` dependency + multipart upload in `deploy-xbox.ps1`, and patched `patches/wgpu-hal` under `#[cfg(target_vendor = "uwp")]` to eliminate all `user32.dll` and `setupapi.dll` imports. |
| **BLK-XBOX-003** | `wgpu-hal` 30.0.2 rejected `RawWindowHandle::WinRt`. | ✅ Resolved (2026-12-30) | Added `SurfaceTarget::CoreWindow` + `IDXGIFactory2::CreateSwapChainForCoreWindow` (`DXGI_SCALING_ASPECT_RATIO_STRETCH`) in `patches/wgpu-hal`. |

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

- **2026-12-30 (Physical Xbox Series S — `192.168.1.16:11443`, SystemOS `26100.9691.amd64fre.xb_flt_2610ge.261201-2200`):**
  - **Deployment & Launch:** `Loredrop.XboxDevMode_0.1.0.0_x64__ztc26tvse67w6` + `Microsoft.VCLibs.140.00` installed via WDP (HTTP 202 → `Success: true`), launched via `/api/taskmanager/app` (HTTP 200), process `loredrop_xbox.exe` (PID `5064`, `IsRunning: True`).
  - **Graphics:** `Dx12` on `SraKmd_arden` (AMD RDNA 2, driver `10.0.26100.9691`), `1920x1080`, VSync ON.
  - **World Streaming:** 7 background worker threads; **289 columns meshed in 4.68 s** at render distance 8 (first run: 3.67 s).
  - **Frame Pacing & Simulation:** **60–61 FPS** (avg **16.66–16.68 ms**, worst **17.43–18.33 ms**), **20 TPS**, 289/361 columns ready, 10.0 MB world data.
  - **Memory:** `WorkingSetSize` = **739.7 MB** (~705 MiB), `PrivateWorkingSet` = **684.4 MB** (~653 MiB).
  - **Storage & Assets:** Packaged `game_assets/` loaded 77 block types, 188 textures, 144 items/icons, 63 recipes; `LocalState\settings.toml` (12,755 B) and `LocalState\loredrop_xbox.log` created cleanly with zero warnings/errors.
  - **Controller:** Live Xbox gamepad detected (`pad=true`).

- **2026-12-24 (Host PC — Windows x64, `rustc` 1.100 / `nightly`):**
  - `cargo test --workspace`: **169 passed, 0 failed, 2 ignored**; zero `clippy` warnings.
