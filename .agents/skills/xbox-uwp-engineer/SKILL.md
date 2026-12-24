---
name: xbox-uwp-engineer
description: >-
  Guides Xbox Series S Developer Mode UWP porting, CoreWindow lifecycle,
  wgpu DirectX 12 surface creation, UWP sandbox storage, and native Xbox
  controller navigation for Loredrop. Use when designing, implementing, or
  debugging Xbox UWP platform code or AppX manifests.
---

# Xbox UWP Engineer (Loredrop)

Use this skill when building or modifying the Xbox Developer Mode port of Loredrop (`crates/loredrop_xbox` and platform-abstraction hooks in `crates/ld_*`).

## Target Platform Constraints (Xbox Series S — Developer Mode)

- **Architecture:** AMD Zen 2 x86-64, RDNA 2 GPU (DirectX 12 native; no Vulkan on Xbox).
- **Rust target:** `x86_64-uwp-windows-msvc` built with `cargo +nightly -Z build-std=std,panic_abort` and linked against `WindowsApp.lib` (Windows SDK `10.0.26100.0`).
- **UWP Resource Limits (Dev Mode):**
  - Default UWP *App* mode: ~1 GB RAM, 2–4 CPU cores, limited GPU.
  - **Game mode** (must be toggled in Xbox Dev Home → Package Details → *Game*, or configured via `uap:VisualElements` / Dev Portal): up to ~5 GB RAM, 6 CPU cores, full GPU access. Always verify the package is set to **Game** mode on the console before benchmarking.
- **Forbidden Desktop Win32 APIs:** Do not link `user32.dll` (`HWND`, `ClipCursor`), `gdi32.dll`, or desktop `winit` into the UWP binary. Any crate that pulls desktop-only Win32 calls must be gated behind `#[cfg(not(target_env = "msvc"))] / #[cfg(not(feature = "xbox"))]` or excluded from `loredrop_xbox`.

## Loredrop Architecture Reuse Rules

1. **Reuse as-is (pure Rust, no OS/windowing deps):** `ld_core`, `ld_config`, `ld_input`, `ld_world`, `ld_worldgen`, `ld_mesh`, `ld_physics`, `ld_assets`, `ld_game`.
2. **Reuse with DX12 backend:** `ld_render` (`wgpu` 30). `Gpu::new` already accepts any `W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + Debug + Clone + 'static`. Wrap the WinRT `CoreWindow` pointer as `RawWindowHandle::WinRt(WinRtWindowHandle::new(...))` and force `Backend::Dx12`.
3. **Xbox-native host (`crates/loredrop_xbox`):**
   - Implements `IFrameworkViewSource` + `IFrameworkView` via `windows` (`windows-rs`) to own `CoreWindow` and `CoreApplicationView`.
   - Handles `Activated`, `SizeChanged`, `Suspending` (flush settings/state), `Resuming`, `Closed`.
   - Uses `Windows.Storage.ApplicationData::Current().LocalFolder()` for writable `settings.toml`, logs, and screenshots; reads bundled `assets/` from `Windows.ApplicationModel.Package::Current().InstalledLocation()`.
   - Reads controller input via `Windows.Gaming.Input.Gamepad` (or `XInput` UWP-allowed subset) and feeds `ld_input::InputState` + analog look/movement + D-pad/stick menu navigation.

## Console UX & Controller Standards

- **TV Safe Area:** Keep HUD, hotbar, and egui overlays inside the 90% TV title-safe area (≥ 48 px margin at 1080p) and scale UI (`egui` pixels_per_point ≥ 1.5 at 1080p / 3.0 at 4K) for 10-foot viewing.
- **Gamepad Mapping (Minecraft Bedrock / Console standard):**
  - Left Stick: Move (analog) · Right Stick: Look (with radial deadzone 0.15 + sensitivity curve)
  - `A`: Jump / Double-tap Fly / UI Confirm · `B`: Sneak / Fly Down / UI Back-Close
  - `RT`: Attack / Break Block · `LT`: Use Item / Place Block
  - `LB` / `RB`: Previous / Next Hotbar Slot
  - `Y`: Inventory · `X`: Craft / Drop (tap drop, or inventory action)
  - `D-Pad Left`: Lore Journal · `D-Pad Up`: Toggle Debug Overlay (F3) · `D-Pad Right`: Switch Creative/Survival · `D-Pad Down`: Pick Block
  - `L3` (Left Stick click): Sprint · `Menu` (Start): Pause/Close · `View` (Back): Toggle Debug Overlay
- **Focus Management:** Every open screen (`Inventory`, `Crafting`, `Furnace`, `Tablet`, `Journal`, `Death`) must be navigable with D-pad/Left Stick + `A` (primary click) + `X` (half-stack / shift-click) + `B` (close) with a visible highlight ring.

## Verification Checklist

1. `cargo +nightly check -p loredrop_xbox --target x86_64-uwp-windows-msvc -Z build-std=std,panic_abort` passes with zero errors.
2. `dumpbin /imports` (or PowerShell import inspection) confirms no forbidden desktop-only DLLs (`user32.dll`, `gdi32.dll`, `shell32.dll`).
3. `AppxManifest.xml` declares `Windows.Xbox` / `Windows.Universal` target device family, x64 architecture, and all required visual assets.
