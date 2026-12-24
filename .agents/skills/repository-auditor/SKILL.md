---
name: repository-auditor
description: >-
  Performs systematic audits of the Loredrop repository: crate dependency
  graphs, platform-specific API coupling, UWP compatibility risks, technical
  debt, and known bugs. Use before major architectural changes, when adding
  dependencies, or when checking desktop/Xbox parity.
---

# Repository Auditor (Loredrop)

Use this skill to inspect the Loredrop repository's architecture, dependencies, platform assumptions, and technical debt before making structural changes.

## Audit Checklist

1. **Workspace & Crate Graph:**
   - Run `cargo metadata --no-deps --format-version 1` or `cargo tree --workspace --duplicates` to inspect crate boundaries and duplicate versions.
   - Verify desktop-only crates (`winit`, `egui-winit`, `x11`, `wayland`) do not leak into shared crates or `loredrop_xbox`.
2. **Platform & Filesystem Assumptions:**
   - Search for `std::env::current_exe`, `std::env::current_dir`, relative paths (`"assets"`, `"settings.toml"`, `"screenshots"`), and `std::process::exit` (UWP apps should exit cleanly through CoreApplication or log errors instead of abrupt exit without flushing logs).
3. **Graphics & Shader Compatibility (DX12 / Xbox):**
   - Inspect `crates/ld_render/src/shaders/*.wgsl` and run `cargo test -p ld_render` (validates all WGSL shaders via `naga`).
   - Verify `wgpu` surface config in `crates/ld_render/src/gpu.rs` handles DX12 `Bgra8UnormSrgb` / `Bgra8Unorm` and `PresentMode::AutoVsync` cleanly.
4. **Input & UI Audit:**
   - Inspect `crates/ld_input/src/lib.rs`, `crates/loredrop/src/screens.rs`, and `crates/loredrop/src/hud.rs` for mouse-only interactions (hover, right-click, drag-and-drop) that require controller equivalents on Xbox.
5. **Documentation & Debt Cross-Check:**
   - Compare actual code against `ARCHITECTURE.md`, `ROADMAP.md`, `TODO.md`, `KNOWN_BUGS.md`, and `BENCHMARKS.md` to catch drift.

## Output Format

Report findings grouped by:
- **Reusable as-is**
- **Requires adaptation** (with exact file paths and line numbers)
- **Must be rewritten / Xbox-native**
- **Risks & technical debt**
