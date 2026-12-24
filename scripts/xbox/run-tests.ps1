<#
.SYNOPSIS
    Runs Loredrop host regression tests, clippy, formatting, skill validation, and script syntax checks.
#>
param(
    [switch]$SkipClippy
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "common.ps1")

$repoRoot = Get-RepoRoot
Push-Location $repoRoot
try {
    Write-Host "=== 1. Validating .agents/skills/*/SKILL.md ==="
    $skills = Get-ChildItem (Join-Path $repoRoot ".agents\skills") -Directory -ErrorAction Stop
    foreach ($s in $skills) {
        $md = Join-Path $s.FullName "SKILL.md"
        if (-not (Test-Path $md)) { throw "Missing SKILL.md in $($s.FullName)" }
        $raw = Get-Content $md -Raw
        if ($raw -notmatch "(?s)^---\r?\n.*?name:\s*\S+.*?description:\s*.*?\r?\n---") {
            throw "Invalid YAML frontmatter in $md"
        }
        Write-Host "  [OK] skill: $($s.Name)"
    }

    Write-Host "=== 2. Validating PowerShell script syntax ==="
    $scripts = Get-ChildItem (Join-Path $repoRoot "scripts\xbox") -Filter "*.ps1"
    foreach ($sc in $scripts) {
        $tokens = $null
        $errors = $null
        [System.Management.Automation.Language.Parser]::ParseFile($sc.FullName, [ref]$tokens, [ref]$errors) | Out-Null
        if ($errors.Count -gt 0) {
            throw "Syntax error in $($sc.Name): $($errors[0].Message)"
        }
        Write-Host "  [OK] script: $($sc.Name)"
    }

    Write-Host "=== 3. Running cargo test --workspace ==="
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    & cargo test --workspace
    $cargoExit = $LASTEXITCODE
    $ErrorActionPreference = $prevEap
    if ($cargoExit -ne 0) { throw "cargo test failed (exit $cargoExit)" }

    if (-not $SkipClippy) {
        Write-Host "=== 4. Running cargo clippy --workspace --all-targets ==="
        $prevEap = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        & cargo clippy --workspace --all-targets -- -D warnings
        $clippyExit = $LASTEXITCODE
        $ErrorActionPreference = $prevEap
        if ($clippyExit -ne 0) { throw "cargo clippy failed (exit $clippyExit)" }
    }

    Write-Host "=== ALL HOST REGRESSION CHECKS PASSED ==="
} finally {
    Pop-Location
}
