<#
.SYNOPSIS
    Registers Photac in HKCU (no admin required) so it appears in Windows "Open with"
    and Default Apps for PNG, JPG, JPEG, WebP, GIF, BMP, TIFF, and ICO files.
.EXAMPLE
    .\scripts\register-photac.ps1
    .\scripts\register-photac.ps1 -Uninstall
#>
param(
    [string]$ExePath = (Join-Path $PSScriptRoot "..\target\release\photac.exe"),
    [switch]$Uninstall
)

$ErrorActionPreference = "Stop"
$extensions = @(".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".tif", ".tiff", ".ico")
$progId = "Photac.Image"
$appKey = "HKCU:\Software\Classes\Applications\photac.exe"
$progIdKey = "HKCU:\Software\Classes\$progId"
$capKey = "HKCU:\Software\Photac\Capabilities"

if ($Uninstall) {
    foreach ($k in @($appKey, $progIdKey, "HKCU:\Software\Photac")) {
        if (Test-Path $k) { Remove-Item -Path $k -Recurse -Force }
    }
    $regApps = "HKCU:\Software\RegisteredApplications"
    if (Test-Path $regApps) {
        Remove-ItemProperty -Path $regApps -Name "Photac" -ErrorAction SilentlyContinue
    }
    Write-Host "Photac file associations removed."
    exit 0
}

$resolvedExe = (Resolve-Path $ExePath).Path
if (-not (Test-Path $resolvedExe)) {
    throw "photac.exe not found at $ExePath. Run 'cargo build --release' first."
}

# Register ProgID
New-Item -Path "$progIdKey\shell\open\command" -Force | Out-Null
Set-ItemProperty -Path $progIdKey -Name "(Default)" -Value "Photac Image"
Set-ItemProperty -Path "$progIdKey\shell\open\command" -Name "(Default)" -Value "`"$resolvedExe`" `"%1`""

# Register Applications\photac.exe for "Open with"
New-Item -Path "$appKey\shell\open\command" -Force | Out-Null
Set-ItemProperty -Path $appKey -Name "FriendlyAppName" -Value "Photac"
Set-ItemProperty -Path "$appKey\shell\open\command" -Name "(Default)" -Value "`"$resolvedExe`" `"%1`""
New-Item -Path "$appKey\SupportedTypes" -Force | Out-Null

# Register Capabilities for Windows Default Apps
New-Item -Path "$capKey\FileAssociations" -Force | Out-Null
Set-ItemProperty -Path $capKey -Name "ApplicationName" -Value "Photac"
Set-ItemProperty -Path $capKey -Name "ApplicationDescription" -Value "Lightweight cozy Windows Photo Viewer for cat lovers"

foreach ($ext in $extensions) {
    Set-ItemProperty -Path "$appKey\SupportedTypes" -Name $ext -Value ""
    Set-ItemProperty -Path "$capKey\FileAssociations" -Name $ext -Value $progId
}

New-Item -Path "HKCU:\Software\RegisteredApplications" -Force | Out-Null
Set-ItemProperty -Path "HKCU:\Software\RegisteredApplications" -Name "Photac" -Value "Software\Photac\Capabilities"

Write-Host "Registered Photac ($resolvedExe) for Windows 'Open with' and Default Apps."
Write-Host "Open Windows Settings -> Apps -> Default apps -> Photac to set it as default."
