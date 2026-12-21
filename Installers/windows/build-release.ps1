#Requires -Version 5.1
<#
.SYNOPSIS
    Builds the publishable Lumen Windows installer in place.

.DESCRIPTION
    Runs build-windows.ps1, copies the resulting NSIS installer and its
    Minisign `.sig` (when signed) into Installers/windows/ under their release
    names, removes stale installers of other versions there and writes
    SHA256SUMS.txt.

.PARAMETER SkipTests
    Skip the Rust unit tests (passed through to build-windows.ps1).

.EXAMPLE
    .\Installers\windows\build-release.ps1
#>
[CmdletBinding()]
param(
    [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Write-Step([string]$Message) {
    Write-Host ""
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Get-AppVersion([string]$CargoToml) {
    $line = Select-String -Path $CargoToml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $line) { throw "Could not read version from $CargoToml" }
    return $line.Matches[0].Groups[1].Value
}

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Push-Location $repoRoot
try {
    $version = Get-AppVersion (Join-Path $repoRoot 'crates\lumen-app\Cargo.toml')
    & (Join-Path $PSScriptRoot 'build-windows.ps1') -SkipTests:$SkipTests
    if ($LASTEXITCODE -ne 0) { throw "build-windows.ps1 failed with exit code $LASTEXITCODE" }

    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot 'crates\lumen-app\target' }
    $nsisDir = Join-Path $targetDir 'release\nsis'
    $outDir = Join-Path $repoRoot 'Installers\windows'
    $outExe = Join-Path $nsisDir "Lumen_${version}_x64-setup.exe"
    if (-not (Test-Path $outExe)) { throw "Installer not found: $outExe" }

    $built = @(Get-Item $outExe)
    $sig = "$outExe.sig"
    if (Test-Path $sig) { $built += Get-Item $sig }

    # Only the current version belongs in the release folder.
    $keep = $built.Name
    foreach ($file in Get-ChildItem $outDir -File -Filter 'Lumen_*_x64-setup.exe*' -ErrorAction SilentlyContinue) {
        if ($keep -notcontains $file.Name) {
            Write-Host ("    removing stale {0}" -f $file.Name) -ForegroundColor DarkYellow
            Remove-Item $file.FullName
        }
    }

    Write-Step 'Publishing installers'
    $sums = @()
    foreach ($file in ($built | Sort-Object Name)) {
        $dest = Join-Path $outDir $file.Name
        Copy-Item $file.FullName $dest -Force
        $hash = (Get-FileHash $dest -Algorithm SHA256).Hash.ToLower()
        $sums += ("{0}  {1}" -f $hash, $file.Name)
        Write-Host ("    {0}  ({1:N1} MB)" -f $dest, ($file.Length / 1MB)) -ForegroundColor Green
        Write-Host ("      sha256: {0}" -f $hash) -ForegroundColor DarkGray
    }

    Set-Content -Path (Join-Path $outDir 'SHA256SUMS.txt') -Value $sums -Encoding ascii

    if (-not (Test-Path $sig)) {
        Write-Warning 'No updater .sig file was produced. Auto-updates require signed artifacts.'
    }

    Write-Host ""
    Write-Host "Release files are in $outDir. Attach them to the v* release." -ForegroundColor Yellow
}
finally {
    Pop-Location
}
