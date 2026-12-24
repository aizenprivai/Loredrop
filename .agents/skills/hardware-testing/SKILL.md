---
name: hardware-testing
description: >-
  Executes evidence-based validation, regression testing, soak testing, and
  automated test suites for Loredrop on both PC and the physical Xbox Series S
  (192.168.1.116). Use when running tests, validating Xbox hardware behavior,
  checking regressions, or generating validation reports.
---

# Hardware Testing & Validation (Loredrop)

Use this skill to run deterministic tests and produce verifiable, evidence-backed validation reports for Loredrop.

## Core Integrity Rule

**Never report a test as passed unless it was actually executed and its raw output was observed.** Separate **PC / Host Validation** from **Physical Xbox Series S Validation** in every report. If the Xbox is unreachable, mark physical Xbox checks as `BLOCKED (console unreachable)` — never `PASS`.

## Test Layers

1. **Rust Workspace Regression Suite (Host — no GPU needed):**
   ```powershell
   .\scripts\xbox\run-tests.ps1
   ```
   Runs `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, shader validation (`naga` tests in `ld_render`), and Xbox input/layout unit tests.
2. **Headless Worldgen & Meshing Regression:**
   ```powershell
   cargo run --release -- --bench-world 8 --seed 12345
   ```
   Verifies deterministic column count, mesh count, and memory footprint against `BENCHMARKS.md`.
3. **Physical Xbox Series S Validation Matrix:**
   After deploying via `xbox-deployment`:
   - **Startup & Shutdown:** Launch via WDP, confirm process stays alive > 15 s in `/api/resourcemanager/processes`, read startup log from `LocalFolder`, verify DX12 adapter (`Xbox Series S` / AMD RDNA2) and asset loading succeeded.
   - **Controller & Focus:** Verify gamepad polling logs/telemetry, camera look, movement, hotbar cycling (`LB`/`RB`), block break/place (`RT`/`LT`), and menu navigation (`Y`, `B`, D-pad).
   - **TV Scaling & Readability:** Capture screenshot or verify viewport dimensions (`1920x1080` or `3840x2160`) and UI scale factor in logs.
   - **Storage:** Verify `settings.toml` and `loredrop_xbox.log` are written inside UWP `LocalFolder` and survive app restart.
   - **Stability / Soak:** Poll `/api/resourcemanager/processes` and `/api/resourcemanager/systemperf` over extended runtime (≥ 5 minutes) to verify steady memory (no unbounded growth) and zero crashes.

## Generating Validation Reports

Run:
```powershell
.\scripts\xbox\generate-report.ps1 -XboxIp 192.168.1.116
```
Produces a timestamped Markdown report in `docs/xbox/validation/` with exact command outputs, git commit hash, PC test results, and physical Xbox telemetry (or explicit `BLOCKED` status with error details).
