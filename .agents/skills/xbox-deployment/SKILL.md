---
name: xbox-deployment
description: >-
  Automates Xbox Series S Developer Mode connectivity checks, MSIX/AppX
  packaging, code signing, Windows Device Portal (WDP) deployment, app
  launch, and diagnostic log collection for Loredrop. Use when packaging,
  deploying, launching, or collecting logs from the physical Xbox at
  192.168.1.116.
---

# Xbox Deployment (Loredrop)

Use this skill for deterministic build, packaging, signing, deployment, launch, and log retrieval against the physical Xbox Series S (`192.168.1.116`).

## Prerequisites & Toolchain Paths

- **Target Console:** `192.168.1.116` · Windows Device Portal HTTPS port `11443` (`https://192.168.1.116:11443`).
- **Windows SDK Tools:** `C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\` (`makeappx.exe`, `signtool.exe`, `WinAppDeployCmd.exe`).
- **Credentials:** Passed via environment variables `XBOX_WDP_USER` and `XBOX_WDP_PASS` (never commit secrets to Git). If Device Portal auth is disabled in Dev Home, scripts send unauthenticated requests.

## Standard Workflow (Deterministic Scripts)

All scripts live in `scripts/xbox/` and accept `-XboxIp` (default `192.168.1.116`):

1. **Verify Console Connectivity & Services:**
   ```powershell
   .\scripts\xbox\check-xbox.ps1 -XboxIp 192.168.1.116
   ```
   Verifies ICMP/TCP reachability on port `11443`, queries `/api/os/info`, checks authentication status, and lists installed dev packages. **Never proceed to deployment if connectivity fails** — report the exact network error and stop.
2. **Build Xbox UWP Binary:**
   ```powershell
   .\scripts\xbox\build-xbox.ps1 -Profile release
   ```
   Runs `cargo +nightly build -p loredrop_xbox --target x86_64-uwp-windows-msvc -Z build-std=std,panic_abort`.
3. **Package & Sign `.msix`:**
   ```powershell
   .\scripts\xbox\package-xbox.ps1 -Profile release
   ```
   Stages `loredrop_xbox.exe`, `assets/`, `AppxManifest.xml`, and UWP visual tiles into `target/xbox-stage/`, builds `target/xbox-dist/Loredrop_x64.msix` with `makeappx.exe`, and signs it with a local dev test certificate via `signtool.exe`.
4. **Deploy & Launch via Windows Device Portal:**
   ```powershell
   .\scripts\xbox\deploy-xbox.ps1 -XboxIp 192.168.1.116 -Launch
   ```
   Uploads the `.msix` to `/api/app/packagemanager/package`, polls `/api/app/packagemanager/state` until `Succeeded` or `Failed`, verifies package presence in `/api/app/packagemanager/packages`, optionally switches app type to Game mode, and launches via `/api/taskmanager/app`.
5. **Collect Diagnostics & Logs:**
   ```powershell
   .\scripts\xbox\collect-logs.ps1 -XboxIp 192.168.1.116
   ```
   Pulls WDP OS info, running process metrics (`/api/resourcemanager/processes`), system perf (`/api/resourcemanager/systemperf`), crash dumps list, and Loredrop's `LocalFolder` log files via `/api/filesystem/apps/files` into `target/xbox-reports/<timestamp>/`.

## Validation Rules

- Always inspect the HTTP status code and JSON body of `/api/app/packagemanager/state`.
- Never claim a deployment succeeded unless WDP returns a completed install status and the package appears in `/api/app/packagemanager/packages`.
- Never store or echo raw passwords in logs, commits, or reports.
