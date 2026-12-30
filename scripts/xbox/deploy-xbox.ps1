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
$setCookie = $info.Headers["Set-Cookie"]
if ($setCookie -and ($setCookie -match 'CSRF-Token=([^;,\s]+)')) {
    $csrf = $Matches[1]
}
if ([string]::IsNullOrEmpty($csrf)) {
    foreach ($c in $session.Cookies.GetCookies("https://${XboxIp}:${Port}/")) {
        if ($c.Name -eq "CSRF-Token") { $csrf = $c.Value }
    }
}
Write-Host "WDP CSRF token acquired: $(if ($csrf) { 'YES' } else { 'NO' })"

# 1b. Cleanly uninstall any existing Loredrop package before installing (prevents 0x80270300 over-the-top errors)
$existingResp = Invoke-WdpRequest -XboxIp $XboxIp -Port $Port -Path "/api/app/packagemanager/packages" -Session $session -CsrfToken $csrf
$existingPkgs = ($existingResp.Content | ConvertFrom-Json).InstalledPackages | Where-Object { $_.Name -like "*Loredrop*" }
foreach ($ep in $existingPkgs) {
    Write-Host "Uninstalling previous package: $($ep.PackageFullName)"
    $delPath = "/api/app/packagemanager/package?package=$([Uri]::EscapeDataString($ep.PackageFullName))"
    try {
        $delResp = Invoke-WdpRequest -XboxIp $XboxIp -Port $Port -Path $delPath -Method "DELETE" -Session $session -CsrfToken $csrf
        Write-Host "Uninstall HTTP status: $($delResp.StatusCode)"
        Start-Sleep -Seconds 2
    } catch {
        Write-Host "Warning: uninstall returned: $($_.Exception.Message)"
    }
}

# 2. Upload package (plus Microsoft.VCLibs.140.00 framework dependency if present) via multipart/form-data
$fileName = [System.IO.Path]::GetFileName($MsixPath)
$uploadUri = "https://${XboxIp}:${Port}/api/app/packagemanager/package?package=$([Uri]::EscapeDataString($fileName))"
Write-Host "=== Uploading $fileName to $uploadUri ==="

$vcLibsPath = "${env:ProgramFiles(x86)}\Microsoft SDKs\Windows Kits\10\ExtensionSDKs\Microsoft.VCLibs\14.0\Appx\Retail\x64\Microsoft.VCLibs.x64.14.00.appx"
$boundary = "----LoredropBoundary$([Guid]::NewGuid().ToString('N'))"
$ms = New-Object System.IO.MemoryStream

function Add-MultipartFile {
    param([System.IO.MemoryStream]$Stream, [string]$Boundary, [string]$FilePath)
    $name = [System.IO.Path]::GetFileName($FilePath)
    $hdr = "--$Boundary`r`nContent-Disposition: form-data; name=`"$name`"; filename=`"$name`"`r`nContent-Type: application/octet-stream`r`n`r`n"
    $hdrBytes = [System.Text.Encoding]::UTF8.GetBytes($hdr)
    $dataBytes = [System.IO.File]::ReadAllBytes($FilePath)
    $crlf = [System.Text.Encoding]::UTF8.GetBytes("`r`n")
    $Stream.Write($hdrBytes, 0, $hdrBytes.Length)
    $Stream.Write($dataBytes, 0, $dataBytes.Length)
    $Stream.Write($crlf, 0, $crlf.Length)
}

Add-MultipartFile -Stream $ms -Boundary $boundary -FilePath $MsixPath
if (Test-Path $vcLibsPath) {
    Write-Host "Including framework dependency: $vcLibsPath"
    Add-MultipartFile -Stream $ms -Boundary $boundary -FilePath $vcLibsPath
}
$footerBytes = [System.Text.Encoding]::UTF8.GetBytes("--$boundary--`r`n")
$ms.Write($footerBytes, 0, $footerBytes.Length)
$bodyBytes = $ms.ToArray()
$ms.Dispose()

$headers = Get-WdpHeaders -CsrfToken $csrf
$headers["Referer"] = "https://${XboxIp}:${Port}/"
$headers["Origin"] = "https://${XboxIp}:${Port}"
if (-not [string]::IsNullOrEmpty($csrf)) {
    $headers["Cookie"] = "CSRF-Token=$csrf"
}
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
