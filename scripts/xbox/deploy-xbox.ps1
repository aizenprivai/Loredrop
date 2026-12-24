<#
.SYNOPSIS
    Deploys the packaged Loredrop MSIX to the physical Xbox Series S via Windows Device Portal (WDP).
#>
param(
    [string]$XboxIp = "192.168.1.116",
    [int]$Port = 11443,
    [string]$MsixPath = "",
    [switch]$Launch
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "common.ps1")

$repoRoot = Get-RepoRoot
if ([string]::IsNullOrEmpty($MsixPath)) {
    $MsixPath = Join-Path $repoRoot "target\xbox-dist\Loredrop_x64.msix"
}
if (-not (Test-Path $MsixPath)) {
    throw "MSIX package not found: $MsixPath. Run .\scripts\xbox\package-xbox.ps1 first."
}

# 1. Verify connectivity first
& (Join-Path $PSScriptRoot "check-xbox.ps1") -XboxIp $XboxIp -Port $Port
if ($LASTEXITCODE -ne 0) {
    throw "Xbox connectivity check failed (exit $LASTEXITCODE). Aborting deployment."
}

Enable-TrustSelfSignedCerts
$session = New-Object Microsoft.PowerShell.Commands.WebRequestSession
$info = Invoke-WdpRequest -XboxIp $XboxIp -Port $Port -Path "/api/os/info" -Session $session
$csrf = ""
foreach ($c in $session.Cookies.GetCookies("https://${XboxIp}:${Port}/")) {
    if ($c.Name -eq "CSRF-Token") { $csrf = $c.Value }
}

# 2. Upload package via multipart/form-data
$fileName = [System.IO.Path]::GetFileName($MsixPath)
$uploadUri = "https://${XboxIp}:${Port}/api/app/packagemanager/package?package=$([Uri]::EscapeDataString($fileName))"
Write-Host "=== Uploading $fileName to $uploadUri ==="

$boundary = "----LoredropBoundary$([Guid]::NewGuid().ToString('N'))"
$fileBytes = [System.IO.File]::ReadAllBytes($MsixPath)
$headerText = "--$boundary`r`nContent-Disposition: form-data; name=`"$fileName`"; filename=`"$fileName`"`r`nContent-Type: application/octet-stream`r`n`r`n"
$footerText = "`r`n--$boundary--`r`n"
$headerBytes = [System.Text.Encoding]::UTF8.GetBytes($headerText)
$footerBytes = [System.Text.Encoding]::UTF8.GetBytes($footerText)

$ms = New-Object System.IO.MemoryStream
$ms.Write($headerBytes, 0, $headerBytes.Length)
$ms.Write($fileBytes, 0, $fileBytes.Length)
$ms.Write($footerBytes, 0, $footerBytes.Length)
$bodyBytes = $ms.ToArray()
$ms.Dispose()

$headers = Get-WdpHeaders -CsrfToken $csrf
$uploadResp = Invoke-WebRequest `
    -Uri $uploadUri `
    -Method Post `
    -Headers $headers `
    -WebSession $session `
    -ContentType "multipart/form-data; boundary=$boundary" `
    -Body $bodyBytes `
    -TimeoutSec 180 `
    -UseBasicParsing
Write-Host "Upload HTTP status: $($uploadResp.StatusCode)"

# 3. Poll /api/app/packagemanager/state
Write-Host "=== Polling installation state ==="
$done = $false
for ($i = 0; $i -lt 90; $i++) {
    Start-Sleep -Seconds 2
    $stateResp = Invoke-WdpRequest -XboxIp $XboxIp -Port $Port -Path "/api/app/packagemanager/state" -Session $session -CsrfToken $csrf
    if ($stateResp.StatusCode -eq 204) {
        continue
    }
    $state = $stateResp.Content | ConvertFrom-Json
    Write-Host "  [$i] $($stateResp.Content)"
    if ($state.Success -eq $true) {
        $done = $true
        break
    }
    if ($state.Success -eq $false -and $state.Code -ne 0) {
        throw "Xbox package install failed: $($stateResp.Content)"
    }
}
if (-not $done) {
    throw "Timed out waiting for Xbox package installation."
}

# 4. Verify installed package
$pkgsResp = Invoke-WdpRequest -XboxIp $XboxIp -Port $Port -Path "/api/app/packagemanager/packages" -Session $session -CsrfToken $csrf
$pkgs = ($pkgsResp.Content | ConvertFrom-Json).InstalledPackages | Where-Object { $_.Name -like "*Loredrop*" }
if (-not $pkgs) {
    throw "Deployment finished, but Loredrop was not found in installed packages list."
}
$pkg = $pkgs | Select-Object -First 1
Write-Host "Verified installed: $($pkg.PackageFullName) (AUMID: $($pkg.PackageRelativeId))"

if ($Launch) {
    $aumidB64 = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($pkg.PackageRelativeId))
    $pkgB64 = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($pkg.PackageFullName))
    $launchPath = "/api/taskmanager/app?appid=$aumidB64&package=$pkgB64"
    Write-Host "=== Launching Loredrop on Xbox ==="
    $launchResp = Invoke-WdpRequest -XboxIp $XboxIp -Port $Port -Path $launchPath -Method "POST" -Session $session -CsrfToken $csrf
    Write-Host "Launch HTTP status: $($launchResp.StatusCode)"
}
