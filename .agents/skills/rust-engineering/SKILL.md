---
name: rust-engineering
description: >-
  Enforces Loredrop's Rust 2024 workspace architecture, crate dependency
  boundaries, error handling, memory/performance standards, and code quality
  checks. Use when adding crates, refactoring shared code, fixing compiler or
  clippy issues, or optimizing Rust subsystems.
---

# Rust Engineering (Loredrop)

Use this skill when writing or modifying any Rust code in the Loredrop workspace.

## Workspace Rules (from `Cargo.toml` & `ARCHITECTURE.md`)

- **Edition & Toolchain:** Rust 2024 edition, `rust-version = "1.90"`, workspace `resolver = "3"`.
- **Shared Versions:** Declare external dependencies once in root `Cargo.toml` under `[workspace.dependencies]` and inherit via `foo = { workspace = true }`.
- **Strict Crate Boundaries:**
  - `ld_core`, `ld_world`, `ld_mesh`, `ld_worldgen`, `ld_physics`, `ld_game`, `ld_input`, `ld_config` must remain **free of GPU and OS/windowing dependencies** so they compile identically for desktop and `x86_64-uwp-windows-msvc` and stay unit-testable headless.
  - Only `ld_render` talks to `wgpu`.
  - Only `loredrop` (desktop) talks to `winit` / `egui-winit`.
  - Only `loredrop_xbox` (UWP) talks to `windows` (`CoreWindow`, `Windows.Gaming.Input`, `Windows.Storage`).
- **Code Quality Standards:**
  - Zero `cargo clippy --workspace --all-targets` warnings.
  - Formatted with `cargo fmt --all` (`rustfmt.toml`).
  - No `unwrap()` on user data, I/O, or runtime-fallible platform APIs — return `Result` or recover gracefully with `log::warn!` / `log::error!`.
  - Every `unsafe` block (especially WinRT/FFI handle bridges on Xbox) requires an explicit `// SAFETY:` comment explaining every invariant.
  - Doc comments on all modules and public items.

## UWP Cross-Compilation Gotchas (`x86_64-uwp-windows-msvc`)

- `x86_64-uwp-windows-msvc` is a Tier 3 target; always compile with `+nightly` and `-Z build-std=std,panic_abort`.
- Keep `[profile.release]` (`lto = "thin"`, `codegen-units = 1`) for Xbox builds so voxel meshing and worldgen hit 60 FPS on Zen 2.
- Avoid `std::env::current_dir()` assumptions on UWP — installed package files are read-only; writable files must go to `LocalFolder`.

## Pre-Commit Verification

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets
cargo test --workspace
```
