---
name: performance-engineer
description: >-
  Profiles and optimizes CPU, GPU, memory, startup time, and frame pacing for
  Loredrop on PC and Xbox Series S (AMD Zen 2 / RDNA 2, UWP Game Mode). Use
  when benchmarking worldgen/meshing, diagnosing frame drops, tuning render
  distance or memory budgets, or analyzing Xbox Device Portal perf metrics.
---

# Performance Engineer (Loredrop)

Use this skill to measure, analyze, and optimize Loredrop's runtime performance on both host PC and physical Xbox Series S hardware.

## Performance Targets

- **Xbox Series S (Game Mode, 1080p):** Steady **60 FPS** (≤ 16.67 ms frame time, 1% low ≥ 55 FPS) at render distance 8–12 with VSync enabled.
- **Simulation:** Fixed 20 TPS (50 ms budget; tick time < 5 ms typical).
- **Memory Budget:** Comfortably under 1.5 GB working set at render distance 8 (safe even under constrained UWP memory caps; target < 3.5 GB at render distance 16 in Game Mode).
- **Startup Time:** Asset load + DX12 device init + first rendered frame < 5 seconds on Xbox NVMe SSD.

## Measurement Tools

1. **CPU / Meshing / Worldgen Micro-Benchmarks (Host):**
   ```powershell
   cargo bench -p ld_mesh
   cargo bench -p ld_world
   cargo bench -p ld_worldgen
   ```
2. **Headless World Streaming Benchmark:**
   ```powershell
   cargo run --release -- --bench-world 8 --seed 12345
   ```
3. **Physical Xbox Telemetry (via WDP):**
   - `/api/resourcemanager/systemperf`: CPU%, GPU%, Available/Total RAM, page faults.
   - `/api/resourcemanager/processes`: Loredrop `WorkingSetSize`, `PrivateWorkingSet`, `CPUUsage`.
   - Loredrop built-in `FrameStats` / F3 overlay + periodic performance log lines (`FPS`, `frame_ms`, `tick_ms`, `chunks_loaded`, `sections_drawn`).

## Known Hotspots & Xbox Tuning Levers

- **Worker Threads:** Xbox UWP Game Mode exposes 6 logical cores to the title; default `performance.worker_threads` to `cores.saturating_sub(1).clamp(1, 5)` so the main render/input thread never starves.
- **Chunk Uploads per Frame:** Cap `performance.chunk_uploads_per_frame` (e.g. 4–8) to prevent DX12 command-list stalls during fast movement.
- **Draw Calls (KB-006):** Currently 1–2 draw calls per visible section (~200 at RD 8); track draw-call count on Xbox DX12 and prioritize shared buffer arena / multi-draw-indirect in Phase 10.
- **Shader Compilation:** WGSL → DXIL via `wgpu`/`naga` runs at pipeline creation; measure startup pipeline creation time and log it on Xbox.

## Evidence Requirement

Record all measurements in `BENCHMARKS.md` (host) and `docs/XBOX_ROADMAP.md` (Xbox Series S section) with commit hash, render distance, resolution, and UWP mode (App vs Game).
