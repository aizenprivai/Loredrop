<#
.SYNOPSIS
    Generates an evidence-based Markdown validation report for Loredrop PC + Xbox Series S.
#>
param(
    [string]$XboxIp = "192.168.1.116",
    [int]$Port = 11443
)

$ErrorActionPreference = "Continue"
. (Join-Path $PSScriptRoot "common.ps1")

$repoRoot = Get-RepoRoot
$reportDir = Join-Path $repoRoot "docs\xbox\validation"
New-Item -ItemType Directory -Path $reportDir -Force | Out-Null
$stamp = Get-Date -Format "yyyy-MM-dd_HHmmss"
$reportPath = Join-Path $reportDir "validation_$stamp.md"

$gitHash = (git -C $repoRoot rev-parse --short HEAD) 2>$null
$gitBranch = (git -C $repoRoot rev-parse --abbrev-ref HEAD) 2>$null

$testOut = (& (Join-Path $PSScriptRoot "run-tests.ps1") -SkipClippy 2>&1 | Out-String)
$testExit = $LASTEXITCODE

$xboxOut = (& (Join-Path $PSScriptRoot "check-xbox.ps1") -XboxIp $XboxIp -Port $Port 2>&1 | Out-String)
$xboxExit = $LASTEXITCODE

$xboxStatus = switch ($xboxExit) {
    0 { "REACHABLE (WDP OK)" }
    2 { "REACHABLE (Auth Required)" }
    default { "BLOCKED (Console Unreachable)" }
}

$content = @"
# Loredrop Xbox Validation Report ($stamp)

- **Branch:** ``$gitBranch``
- **Commit:** ``$gitHash``
- **Target Console:** ``${XboxIp}:${Port}``
- **Host Test Suite:** $(if ($testExit -eq 0) { "PASS" } else { "FAIL (exit $testExit)" })
- **Physical Xbox Connectivity:** $xboxStatus

## 1. Host Regression & Skill Validation Output

``````text
$($testOut.Trim())
``````

## 2. Physical Xbox Series S Connectivity Output

``````text
$($xboxOut.Trim())
``````
"@

Set-Content -Path $reportPath -Value $content -Encoding UTF8
Write-Host "Validation report written to: $reportPath"
