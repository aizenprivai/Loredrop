# Loredrop Engineering Skills & Automation Ecosystem

This document inventories all evaluated external resources, installed workspace skills, specialized subagents, and deterministic automation scripts built for the Loredrop Xbox Developer Mode port.

---

## 1. External Ecosystem Evaluation

| Source | Resource Evaluated | Decision | Rationale |
|---|---|---|---|
| **Antigravity Marketplace** | `antigravity-plugins-official/plugin/github` | **Optional recommendation** | Useful if the user wants GitHub PR/Issue triage via `gh` CLI; standard `git` push/branch workflows already work natively. |
| **Antigravity Marketplace** | VirusTotal / Braintrust | **Not installed** | Unrelated to Xbox UWP / Rust game development. |
| **Microsoft Skills** | `microsoft/win-dev-skills` & `microsoft/skills` | **Patterns adapted, not blindly installed** | Inspected progressive-disclosure `SKILL.md` conventions and `windows-rs` / MSIX packaging patterns; tailored specifically for Loredrop's Rust 2024 + `wgpu` 30 + Xbox Dev Mode constraints instead of installing generic WinUI/Azure skills. |
| **Microsoft Docs** | Xbox UWP Device Portal REST API (`:11443`) & `x86_64-uwp-windows-msvc` | **Adopted** | Used directly as the specification for `scripts/xbox/*.ps1` and `crates/loredrop_xbox`. |

---

## 2. Project-Specific Workspace Skills (`.agents/skills/`)

All 7 skills follow Antigravity's workspace discovery convention (`.agents/skills/<name>/SKILL.md` with YAML `name` and `description` frontmatter):

| Skill | Path | Purpose |
|---|---|---|
| `xbox-uwp-engineer` | [`.agents/skills/xbox-uwp-engineer/SKILL.md`](../.agents/skills/xbox-uwp-engineer/SKILL.md) | Xbox Series S UWP constraints, `CoreWindow` + `wgpu` DX12, UWP storage, TV-safe console UX & gamepad mapping |
| `xbox-deployment` | [`.agents/skills/xbox-deployment/SKILL.md`](../.agents/skills/xbox-deployment/SKILL.md) | Connectivity verification, `makeappx`/`signtool` MSIX packaging, WDP REST deployment, launch, and diagnostics |
| `hardware-testing` | [`.agents/skills/hardware-testing/SKILL.md`](../.agents/skills/hardware-testing/SKILL.md) | Host regression suite, physical Xbox validation matrix, soak testing, and evidence-based reporting |
| `rust-engineering` | [`.agents/skills/rust-engineering/SKILL.md`](../.agents/skills/rust-engineering/SKILL.md) | Rust 2024 workspace boundaries, zero-warning clippy/fmt hygiene, `unsafe` invariants, UWP `-Z build-std` rules |
| `repository-auditor` | [`.agents/skills/repository-auditor/SKILL.md`](../.agents/skills/repository-auditor/SKILL.md) | Dependency graph audits, Win32/filesystem coupling detection, WGSL/DX12 checks, doc drift checks |
| `roadmap-manager` | [`.agents/skills/roadmap-manager/SKILL.md`](../.agents/skills/roadmap-manager/SKILL.md) | Synchronizing `ROADMAP.md` / `TODO.md` with `docs/XBOX_ROADMAP.md` under strict evidence-only status rules |
| `performance-engineer` | [`.agents/skills/performance-engineer/SKILL.md`](../.agents/skills/performance-engineer/SKILL.md) | CPU/GPU/memory profiling, Xbox Series S 60 FPS targets, worker thread & chunk-upload tuning |

---

## 3. Specialized Subagents

Defined for parallel, domain-focused execution in Antigravity:

1. **`xbox-platform-engineer`** — Xbox UWP host (`loredrop_xbox`), `CoreWindow`, DX12 surface, gamepad, `AppxManifest.xml`.
2. **`rust-engineer`** — Shared Rust crates, workspace refactoring, clippy/test quality.
3. **`qa-hardware-tester`** — Regression test execution, WDP deployment checks, physical hardware test reports.
4. **`performance-analyst`** — Criterion benchmarks, headless world benchmarks, Xbox Series S perf telemetry.
5. **`github-docs-maintainer`** — `docs/XBOX_ROADMAP.md`, `KNOWN_BUGS.md`, `docs/SKILLS_ECOSYSTEM.md`, Git hygiene.

---

## 4. Deterministic Automation Scripts (`scripts/xbox/`)

| Script | Purpose |
|---|---|
| `scripts/xbox/common.ps1` | Shared PowerShell 5.1 helpers (Windows SDK discovery, WDP HTTPS + self-signed cert + Basic Auth + CSRF) |
| `scripts/xbox/check-xbox.ps1` | Verifies ICMP ping, TCP port `11443`, `/api/os/info`, auth status, and installed Loredrop packages |
| `scripts/xbox/build-xbox.ps1` | Compiles `loredrop_xbox` for `x86_64-uwp-windows-msvc` via `cargo +nightly -Z build-std=std,panic_abort` |
| `scripts/xbox/package-xbox.ps1` | Stages binary + `assets/` + `AppxManifest.xml` + tiles, packs `.msix` with `makeappx.exe`, signs with `signtool.exe` |
| `scripts/xbox/deploy-xbox.ps1` | Uploads `.msix` to Xbox WDP, polls `/api/app/packagemanager/state`, verifies install, optionally launches |
| `scripts/xbox/collect-logs.ps1` | Pulls WDP OS info, `systemperf`, `processes`, and `packages` snapshots into `target/xbox-reports/` |
| `scripts/xbox/run-tests.ps1` | Validates all `.agents/skills/*/SKILL.md` files, PowerShell script syntax, `cargo test`, and `cargo clippy` |
| `scripts/xbox/generate-report.ps1` | Runs host tests + Xbox connectivity check and writes a timestamped Markdown validation report |
