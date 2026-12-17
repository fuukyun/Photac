<#
.SYNOPSIS
    Updates or repairs Photac in-place from the latest GitHub Release (fuukyun/Photac)
    without touching user configuration (%APPDATA%\Photac\config.json).

.PARAMETER InstallDir
    Directory containing photac.exe. Defaults to the folder next to photac.exe
    (parent of scripts\ if target\release\photac.exe exists, otherwise the script's directory).

.PARAMETER Force
    Force download and overwrite even if already on the latest version (Repair / Reinstall).

.PARAMETER NoLaunch
    Do not relaunch photac.exe after updating.

.EXAMPLE
    .\scripts\update.ps1
    .\scripts\update.ps1 -Force -InstallDir "C:\Tools\Photac"
#>
param(
    [string]$InstallDir = "",
    [switch]$Force,
    [switch]$NoLaunch
)

$ErrorActionPreference = "Stop"
$Repo = "fuukyun/Photac"
$ApiUrl = "https://api.github.com/repos/$Repo/releases/latest"

# Resolve target install directory
if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    $scriptRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
    $repoRoot = Split-Path -Parent $scriptRoot
    $candidates = @(
        (Join-Path $scriptRoot "photac.exe"),
        (Join-Path $repoRoot "photac.exe"),
        (Join-Path $repoRoot "target\release\photac.exe")
    )
    $found = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($found) {
        $InstallDir = Split-Path -Parent $found
    } else {
        $InstallDir = $scriptRoot
    }
}

if (-not (Test-Path $InstallDir)) {
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
}
$TargetExe = Join-Path $InstallDir "photac.exe"

# Read current installed version (if present)
$CurrentVersion = $null
if (Test-Path $TargetExe) {
    $verInfo = (Get-Item $TargetExe).VersionInfo.ProductVersion
    if ($verInfo) {
        $CurrentVersion = $verInfo.Trim()
    }
}

Write-Host "Checking latest release from $Repo..."
$headers = @{
    "User-Agent" = "Photac-Updater"
    "Accept"     = "application/vnd.github+json"
}
$release = Invoke-RestMethod -Uri $ApiUrl -Headers $headers
$latestTag = $release.tag_name
$latestVersion = $latestTag.TrimStart('v', 'V')

Write-Host "Latest release: $latestTag | Installed: $(if ($CurrentVersion) { "v$CurrentVersion" } else { 'none' })"

if (-not $Force -and $CurrentVersion -and ($CurrentVersion -eq $latestVersion)) {
    Write-Host "Photac is already up to date ($latestTag). Use -Force to repair/reinstall."
    exit 0
}

# Locate release asset (prefer standalone .exe, fall back to .zip) and SHA256SUMS.txt
$sumsAsset = $release.assets | Where-Object { $_.name -ieq "SHA256SUMS.txt" } | Select-Object -First 1
if (-not $sumsAsset) {
    throw "Release $latestTag is missing SHA256SUMS.txt"
}

$exeAsset = $release.assets | Where-Object {
    $_.name -imatch '(windows-x64|win64).*\.exe$' -or $_.name -ieq 'photac.exe'
} | Select-Object -First 1
$zipAsset = $release.assets | Where-Object {
    $_.name -imatch '(windows-x64|win64).*\.zip$'
} | Select-Object -First 1

if ($exeAsset) {
    $chosenAsset = $exeAsset
    $isZip = $false
} elseif ($zipAsset) {
    $chosenAsset = $zipAsset
    $isZip = $true
} else {
    throw "No Windows x64 release asset found in $latestTag"
}

$tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("photac_update_" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null

try {
    $sumsPath = Join-Path $tmpDir "SHA256SUMS.txt"
    $assetPath = Join-Path $tmpDir $chosenAsset.name

    Write-Host "Downloading SHA256SUMS.txt..."
    Invoke-WebRequest -Uri $sumsAsset.browser_download_url -OutFile $sumsPath -Headers $headers

    $expectedHash = $null
    foreach ($line in Get-Content $sumsPath) {
        if ($line.Trim() -match '^([0-9a-fA-F]{64})\s+\*?(.+)$') {
            if ($Matches[2].Trim() -ieq $chosenAsset.name) {
                $expectedHash = $Matches[1].ToLowerInvariant()
                break
            }
        }
    }
    if (-not $expectedHash) {
        throw "Checksum for '$($chosenAsset.name)' not found in SHA256SUMS.txt"
    }

    Write-Host "Downloading $($chosenAsset.name)..."
    Invoke-WebRequest -Uri $chosenAsset.browser_download_url -OutFile $assetPath -Headers $headers

    Write-Host "Verifying SHA-256 checksum..."
    $actualHash = (Get-FileHash -Algorithm SHA256 -Path $assetPath).Hash.ToLowerInvariant()
    if ($actualHash -ne $expectedHash) {
        throw "SHA-256 mismatch! Expected $expectedHash, got $actualHash"
    }
    Write-Host "Checksum verified ($actualHash)."

    # Stage new photac.exe next to TargetExe
    $stagedExe = "$TargetExe.new"
    $backupExe = "$TargetExe.old"

    if ($isZip) {
        $extractDir = Join-Path $tmpDir "extracted"
        Expand-Archive -LiteralPath $assetPath -DestinationPath $extractDir -Force
        $extractedExe = Join-Path $extractDir "photac.exe"
        if (-not (Test-Path $extractedExe)) {
            throw "photac.exe not found inside $($chosenAsset.name)"
        }
        Copy-Item -LiteralPath $extractedExe -Destination $stagedExe -Force
    } else {
        Copy-Item -LiteralPath $assetPath -Destination $stagedExe -Force
    }

    # Close any running Photac instances gracefully before swap
    $running = Get-Process -Name "photac" -ErrorAction SilentlyContinue
    if ($running) {
        Write-Host "Closing running Photac instance(s)..."
        $running | Stop-Process -Force
        Start-Sleep -Milliseconds 400
    }

    # Atomic swap with rollback on failure
    if (Test-Path $backupExe) {
        Remove-Item -LiteralPath $backupExe -Force -ErrorAction SilentlyContinue
    }

    $hadOriginal = Test-Path $TargetExe
    if ($hadOriginal) {
        Move-Item -LiteralPath $TargetExe -Destination $backupExe -Force
    }

    try {
        Move-Item -LiteralPath $stagedExe -Destination $TargetExe -Force
    } catch {
        if ($hadOriginal -and (Test-Path $backupExe)) {
            Move-Item -LiteralPath $backupExe -Destination $TargetExe -Force
        }
        throw "Failed to install new photac.exe (original restored): $_"
    }

    if (Test-Path $backupExe) {
        Remove-Item -LiteralPath $backupExe -Force -ErrorAction SilentlyContinue
    }

    Write-Host "Photac updated to $latestTag at $TargetExe (settings preserved)."

    if (-not $NoLaunch) {
        Start-Process -FilePath $TargetExe
    }
} finally {
    if (Test-Path $tmpDir) {
        Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
