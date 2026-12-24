<#
.SYNOPSIS
    Collects diagnostic info, performance snapshots, and app logs from the physical Xbox Series S.
#>
param(
    [string]$XboxIp = "192.168.1.116",
    [int]$Port = 11443
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "common.ps1")

$repoRoot = Get-RepoRoot
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$outDir = Join-Path $repoRoot "target\xbox-reports\$stamp"
New-Item -ItemType Directory -Path $outDir -Force | Out-Null

$session = New-Object Microsoft.PowerShell.Commands.WebRequestSession

$endpoints = @{
    "os_info.json"    = "/api/os/info"
    "systemperf.json" = "/api/resourcemanager/systemperf"
    "processes.json"  = "/api/resourcemanager/processes"
    "packages.json"   = "/api/app/packagemanager/packages"
}

foreach ($entry in $endpoints.GetEnumerator()) {
    try {
        $resp = Invoke-WdpRequest -XboxIp $XboxIp -Port $Port -Path $entry.Value -Session $session -TimeoutSec 8
        Set-Content -Path (Join-Path $outDir $entry.Key) -Value $resp.Content -Encoding UTF8
        Write-Host "Saved $($entry.Key)"
    } catch {
        Write-Host "Failed $($entry.Value): $($_.Exception.Message)"
        Set-Content -Path (Join-Path $outDir "$($entry.Key).err") -Value $_.Exception.Message -Encoding UTF8
    }
}

Write-Host "Diagnostics saved to: $outDir"
