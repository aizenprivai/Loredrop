<#
.SYNOPSIS
    Verifies network connectivity and Windows Device Portal (WDP) access on the physical Xbox Series S.
#>
param(
    [string]$XboxIp = "192.168.1.116",
    [int]$Port = 11443,
    [int]$TimeoutSec = 5
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "common.ps1")

Write-Host "=== Loredrop Xbox Connectivity Check ==="
Write-Host "Target: ${XboxIp}:${Port}"

# 1. ICMP ping
$pingOk = Test-Connection -ComputerName $XboxIp -Count 2 -Quiet -ErrorAction SilentlyContinue
Write-Host "ICMP Ping: $(if ($pingOk) { 'OK' } else { 'FAILED (timeout or unreachable)' })"

# 2. TCP port check
$tcpOk = $false
try {
    $client = New-Object System.Net.Sockets.TcpClient
    $async = $client.BeginConnect($XboxIp, $Port, $null, $null)
    $tcpOk = $async.AsyncWaitHandle.WaitOne($TimeoutSec * 1000, $false) -and $client.Connected
    $client.Close()
} catch {
    $tcpOk = $false
}
Write-Host "TCP Port ${Port}: $(if ($tcpOk) { 'OPEN' } else { 'CLOSED / UNREACHABLE' })"

if (-not $tcpOk) {
    Write-Host "RESULT: BLOCKED - Xbox Device Portal at https://${XboxIp}:${Port} is unreachable."
    Write-Host "Check that the Xbox Series S is powered on, in Developer Mode, connected to the same LAN, and Device Portal is enabled."
    exit 1
}

# 3. Query /api/os/info
$session = New-Object Microsoft.PowerShell.Commands.WebRequestSession
try {
    $resp = Invoke-WdpRequest -XboxIp $XboxIp -Port $Port -Path "/api/os/info" -TimeoutSec $TimeoutSec -Session $session
    Write-Host "WDP /api/os/info: HTTP $($resp.StatusCode)"
    Write-Host $resp.Content
} catch {
    $status = ""
    if ($_.Exception.Response) {
        $status = [int]$_.Exception.Response.StatusCode
    }
    if ($status -eq 401 -or $status -eq 403) {
        Write-Host "RESULT: AUTH_REQUIRED (HTTP $status) - Set XBOX_WDP_USER and XBOX_WDP_PASS environment variables."
        exit 2
    }
    Write-Host "RESULT: ERROR querying WDP - $($_.Exception.Message)"
    exit 1
}

# 4. List installed packages
try {
    $pkgs = Invoke-WdpRequest -XboxIp $XboxIp -Port $Port -Path "/api/app/packagemanager/packages" -TimeoutSec $TimeoutSec -Session $session
    $json = $pkgs.Content | ConvertFrom-Json
    $loredropPkgs = @($json.InstalledPackages | Where-Object { $_.Name -like "*Loredrop*" })
    Write-Host "Installed packages total: $($json.InstalledPackages.Count)"
    Write-Host "Loredrop packages installed: $($loredropPkgs.Count)"
    foreach ($p in $loredropPkgs) {
        Write-Host "  - $($p.PackageFullName) (Family: $($p.PackageFamilyName))"
    }
} catch {
    Write-Host "Warning: could not list installed packages: $($_.Exception.Message)"
}

Write-Host "RESULT: OK"
exit 0
