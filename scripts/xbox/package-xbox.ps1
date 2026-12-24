<#
.SYNOPSIS
    Stages, packages (.msix), and signs the Loredrop Xbox Developer Mode package.
#>
param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "release",
    [switch]$SkipSign
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "common.ps1")

$repoRoot = Get-RepoRoot
$sdkBin = Get-WinSdkBinDir
$makeappx = Join-Path $sdkBin "makeappx.exe"
$signtool = Join-Path $sdkBin "signtool.exe"

$target = "x86_64-uwp-windows-msvc"
$exePath = Join-Path $repoRoot "target\$target\$Profile\loredrop_xbox.exe"
if (-not (Test-Path $exePath)) {
    throw "Xbox binary not found at $exePath. Run .\scripts\xbox\build-xbox.ps1 -Profile $Profile first."
}

$stageDir = Join-Path $repoRoot "target\xbox-stage"
$distDir = Join-Path $repoRoot "target\xbox-dist"
$certDir = Join-Path $repoRoot "target\xbox-cert"
$msixPath = Join-Path $distDir "Loredrop_x64.msix"

Write-Host "=== Staging Loredrop Xbox MSIX ==="
if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force }
New-Item -ItemType Directory -Path $stageDir -Force | Out-Null
New-Item -ItemType Directory -Path $distDir -Force | Out-Null

# Copy executable
Copy-Item $exePath (Join-Path $stageDir "loredrop_xbox.exe") -Force

# Copy AppxManifest.xml and Xbox visual assets
$xboxDir = Join-Path $repoRoot "xbox"
Copy-Item (Join-Path $xboxDir "AppxManifest.xml") (Join-Path $stageDir "AppxManifest.xml") -Force
if (Test-Path (Join-Path $xboxDir "Assets")) {
    Copy-Item (Join-Path $xboxDir "Assets") (Join-Path $stageDir "Assets") -Recurse -Force
}

# Copy Loredrop game assets into packaged game_assets/ folder (avoids NTFS case collision with UWP Assets/)
Copy-Item (Join-Path $repoRoot "assets") (Join-Path $stageDir "game_assets") -Recurse -Force

Write-Host "=== Packing MSIX with makeappx.exe ==="
if (Test-Path $msixPath) { Remove-Item $msixPath -Force }
& $makeappx pack /d $stageDir /p $msixPath /o
if ($LASTEXITCODE -ne 0) {
    throw "makeappx failed with exit code $LASTEXITCODE"
}

if (-not $SkipSign) {
    Write-Host "=== Signing MSIX with local dev certificate ==="
    New-Item -ItemType Directory -Path $certDir -Force | Out-Null
    $pfxPath = Join-Path $certDir "LoredropDevCert.pfx"
    $cerPath = Join-Path $certDir "LoredropDevCert.cer"
    $certPass = ConvertTo-SecureString -String "LoredropDevLocalOnly" -Force -AsPlainText

    if (-not (Test-Path $pfxPath)) {
        $cert = New-SelfSignedCertificate `
            -Type Custom `
            -Subject "CN=LoredropDev" `
            -KeyUsage DigitalSignature `
            -FriendlyName "Loredrop Xbox Dev Cert" `
            -CertStoreLocation "Cert:\CurrentUser\My" `
            -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
        Export-PfxCertificate -Cert $cert -FilePath $pfxPath -Password $certPass | Out-Null
        Export-Certificate -Cert $cert -FilePath $cerPath | Out-Null
        Write-Host "Created dev certificate: $pfxPath (public cert: $cerPath)"
    }

    & $signtool sign /fd SHA256 /a /f $pfxPath /p "LoredropDevLocalOnly" $msixPath
    if ($LASTEXITCODE -ne 0) {
        throw "signtool failed with exit code $LASTEXITCODE"
    }
}

$msixSizeMb = [math]::Round((Get-Item $msixPath).Length / 1MB, 2)
Write-Host "Package ready: $msixPath ($msixSizeMb MB)"
