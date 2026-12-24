---
name: roadmap-manager
description: >-
  Synchronizes the Xbox Developer Mode roadmap with Loredrop's original
  ROADMAP.md and TODO.md, tracks milestone completion, and maintains accurate
  engineering documentation. Use whenever planning milestones, updating
  progress, recording blockers, or updating docs after implementation or
  hardware tests.
---

# Roadmap Manager (Loredrop)

Use this skill to keep Loredrop's original roadmap (`ROADMAP.md`, `TODO.md`, `KNOWN_BUGS.md`) and the dedicated Xbox roadmap (`docs/XBOX_ROADMAP.md`) strictly synchronized with verified reality.

## Source of Truth

1. **Primary project roadmap:** `ROADMAP.md` and `TODO.md` (currently at Phase 8, Parts 1–5 complete; Parts 6–7 and Phases 9–11 upcoming).
2. **Xbox port roadmap:** `docs/XBOX_ROADMAP.md` — derived directly from `ROADMAP.md`, mapping every Loredrop phase (Phases 2–11 + Later) to its Xbox compatibility status, implementation state, and console-specific milestones.
3. **Skills & tooling inventory:** `docs/SKILLS_ECOSYSTEM.md`.

## Strict Status Rules

- **Never mark a milestone or checklist item `✅ Complete` without concrete evidence** (passing test command output, compiled artifact, or physical Xbox WDP telemetry/log).
- Use explicit status tags:
  - `✅ Verified (PC + Xbox)` — built, deployed, and exercised on physical Xbox Series S (`192.168.1.116`).
  - `🟡 Implemented (PC/Build Verified, Pending Xbox Hardware Test)` — compiles and passes host/UWP checks, awaiting physical console run.
  - `🔧 In Progress` — active implementation.
  - `⏳ Planned` — not started.
  - `⛔ Blocked` — blocked by an external constraint or hardware/UWP limitation (must document root cause and workaround).
- Record every new Xbox-specific bug or UWP limitation in `docs/XBOX_ROADMAP.md` (and `KNOWN_BUGS.md` with `KB-XBOX-xxx` IDs when relevant).

## Update Trigger

Update `docs/XBOX_ROADMAP.md` at the end of every milestone before committing to `feature/xbox-devmode-port`. Keep `ROADMAP.md` intact on `main` conventions while adding a clear reference to `docs/XBOX_ROADMAP.md` on the port branch.
