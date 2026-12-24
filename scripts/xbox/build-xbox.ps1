<#
.SYNOPSIS
    Builds the Loredrop Xbox UWP binary for x86_64-uwp-windows-msvc using nightly + build-std.
#>
param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "release",
    [switch]$CheckOnly
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "common.ps1")

$repoRoot = Get-RepoRoot
Push-Location $repoRoot
try {
    $target = "x86_64-uwp-windows-msvc"
    $cmd = if ($CheckOnly) { "check" } else { "build" }
    $cargoArgs = @(
        "+nightly", $cmd,
        "-p", "loredrop_xbox",
        "--target", $target,
        "-Z", "build-std=std,panic_abort"
    )
    if ($Profile -eq "release") {
        $cargoArgs += "--release"
    }

    Write-Host "=== Building Loredrop Xbox UWP ($Profile, $target) ==="
    Write-Host "Command: cargo $($cargoArgs -join ' ')"
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) {
        throw "cargo $cmd failed with exit code $LASTEXITCODE"
    }

    if (-not $CheckOnly) {
        $exePath = Join-Path $repoRoot "target\$target\$Profile\loredrop_xbox.exe"
        if (-not (Test-Path $exePath)) {
            throw "Expected output binary not found: $exePath"
        }
        $sizeMb = [math]::Round((Get-Item $exePath).Length / 1MB, 2)
        Write-Host "Built: $exePath ($sizeMb MB)"
    }
} finally {
    Pop-Location
}
