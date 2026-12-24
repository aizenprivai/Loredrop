# Shared helpers for Loredrop Xbox Developer Mode automation scripts (PowerShell 5.1 compatible).

Set-StrictMode -Version Latest

function Get-RepoRoot {
    return (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
}

function Get-WinSdkBinDir {
    $kitsRoot = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
    if (-not (Test-Path $kitsRoot)) {
        throw "Windows 10/11 SDK not found under $kitsRoot"
    }
    $versions = Get-ChildItem $kitsRoot -Directory |
        Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
        Sort-Object { [version]$_.Name } -Descending
    foreach ($v in $versions) {
        $x64 = Join-Path $v.FullName "x64"
        if ((Test-Path (Join-Path $x64 "makeappx.exe")) -and (Test-Path (Join-Path $x64 "signtool.exe"))) {
            return $x64
        }
    }
    throw "Could not find makeappx.exe and signtool.exe under $kitsRoot"
}

function Enable-TrustSelfSignedCerts {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    if (-not ("TrustAllCertsPolicy" -as [type])) {
        Add-Type @"
using System.Net;
using System.Security.Cryptography.X509Certificates;
public class TrustAllCertsPolicy : ICertificatePolicy {
    public bool CheckValidationResult(
        ServicePoint srvPoint, X509Certificate certificate,
        WebRequest request, int certificateProblem) {
        return true;
    }
}
"@
    }
    [System.Net.ServicePointManager]::CertificatePolicy = New-Object TrustAllCertsPolicy
}

function Get-WdpHeaders {
    param(
        [string]$User = $env:XBOX_WDP_USER,
        [string]$Pass = $env:XBOX_WDP_PASS,
        [string]$CsrfToken = ""
    )
    $headers = @{}
    if (-not [string]::IsNullOrEmpty($User)) {
        $pair = "${User}:${Pass}"
        $bytes = [System.Text.Encoding]::ASCII.GetBytes($pair)
        $headers["Authorization"] = "Basic " + [Convert]::ToBase64String($bytes)
    }
    if (-not [string]::IsNullOrEmpty($CsrfToken)) {
        $headers["X-CSRF-Token"] = $CsrfToken
    }
    return $headers
}

function Invoke-WdpRequest {
    param(
        [Parameter(Mandatory = $true)][string]$XboxIp,
        [Parameter(Mandatory = $true)][string]$Path,
        [string]$Method = "GET",
        [int]$Port = 11443,
        [int]$TimeoutSec = 10,
        [Microsoft.PowerShell.Commands.WebRequestSession]$Session = $null,
        [string]$CsrfToken = ""
    )
    Enable-TrustSelfSignedCerts
    $uri = "https://${XboxIp}:${Port}${Path}"
    $headers = Get-WdpHeaders -CsrfToken $CsrfToken
    $params = @{
        Uri             = $uri
        Method          = $Method
        Headers         = $headers
        TimeoutSec      = $TimeoutSec
        UseBasicParsing = $true
        ErrorAction     = "Stop"
    }
    if ($null -ne $Session) {
        $params["WebSession"] = $Session
    }
    return Invoke-WebRequest @params
}
