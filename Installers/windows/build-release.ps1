#Requires -Version 5.1
<#
.SYNOPSIS
    Builds the publishable Lumen release installers in place (same version).

.DESCRIPTION
    Unlike build-windows.ps1, which only prints checksums, this script:

      1. runs `npm ci` and `cargo test --lib`;
      2. rebuilds the bundles with the Tauri bundler, so stale artifacts for
         the current version are always replaced;
      3. copies the bundles into Installers/windows/ under their release
         names, deleting artifacts of any other version in that folder;
      4. writes Installers/windows/SHA256SUMS.txt from the copies.

    On Windows both .exe (NSIS) and .msi are produced. On Linux only the
    .tar.gz (`.AppImage` + `.deb`) is produced, as that is the format the
    release page publishes for Linux.

.PARAMETER Bundle
    Which bundles to build: nsis, msi, appimage, deb, or all (default).

.PARAMETER SkipInstall
    Skip `npm ci`.

.EXAMPLE
    .\Installers\windows\build-release.ps1

.EXAMPLE
    .\Installers\windows\build-release.ps1 -Bundle nsis
#>
[CmdletBinding()]
param(
    [string]$Bundle = 'all',

    [switch]$SkipInstall
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Write-Step([string]$Message) {
    Write-Host ""
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Assert-Command([string]$Name, [string]$Hint) {
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if (-not $cmd) {
        throw "'$Name' was not found in PATH. $Hint"
    }
    Write-Host ("    {0,-8} {1}" -f $Name, $cmd.Source) -ForegroundColor DarkGray
}

$isWindowsHost = $PSVersionTable.PSVersion.Major -lt 6 -or $IsWindows

if ($Bundle -eq 'all') {
    $Bundle = if ($isWindowsHost) { 'nsis,msi' } else { 'appimage,deb' }
}

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Push-Location $repoRoot
try {
    Write-Host "Lumen - release build" -ForegroundColor Magenta
    Write-Host "Repository: $repoRoot"

    Write-Step 'Checking toolchain'
    Assert-Command 'node' 'Install Node.js 20+ from https://nodejs.org'
    Assert-Command 'cargo' 'Install Rust from https://rustup.rs'
    Assert-Command 'rustc' 'Install Rust from https://rustup.rs'

    $npm = (Get-Command 'npm.cmd' -ErrorAction SilentlyContinue).Source
    if (-not $npm) {
        $npmCmd = Get-Command 'npm' -ErrorAction SilentlyContinue
        if (-not $npmCmd) { throw "'npm' was not found in PATH. Install Node.js 20+ from https://nodejs.org" }
        $npm = $npmCmd.Source
    }
    Write-Host ("    {0,-8} {1}" -f 'npm', $npm) -ForegroundColor DarkGray

    if (-not $SkipInstall) {
        Write-Step 'Installing npm dependencies (npm ci)'
        & $npm ci
        if ($LASTEXITCODE -ne 0) { throw "npm ci failed with exit code $LASTEXITCODE" }
    }

    Write-Step 'Running Rust unit tests'
    Push-Location (Join-Path $repoRoot 'src-tauri')
    try {
        cargo test --lib
        if ($LASTEXITCODE -ne 0) { throw "cargo test failed with exit code $LASTEXITCODE" }
    }
    finally {
        Pop-Location
    }

    Write-Step "Building bundles: $Bundle"
    & $npm run tauri build -- --bundles $Bundle
    if ($LASTEXITCODE -ne 0) { throw "tauri build failed with exit code $LASTEXITCODE" }
}
finally {
    Pop-Location
}

$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot 'src-tauri\target' }
$bundleDir = Join-Path $targetDir 'release\bundle'
$outDir = Join-Path $repoRoot 'Installers\windows'

$patterns = @{ nsis = '*.exe'; msi = '*.msi'; appimage = '*.AppImage'; deb = '*.deb' }
$built = @()
foreach ($kind in ($Bundle -split ',')) {
    $kind = $kind.Trim()
    $dir = Join-Path $bundleDir $kind
    if (Test-Path $dir) {
        $built += Get-ChildItem $dir -File -Filter $patterns[$kind] -ErrorAction SilentlyContinue
    }
}

if (-not $built) {
    throw "No installers found under $bundleDir"
}

# Only the current version belongs in the release folders.
$keep = $built.Name
foreach ($pattern in $patterns.Values) {
    foreach ($file in Get-ChildItem $outDir -File -Filter $pattern -ErrorAction SilentlyContinue) {
        if ($keep -notcontains $file.Name) {
            Write-Host ("    removing stale {0}" -f $file.Name) -ForegroundColor DarkYellow
            Remove-Item $file.FullName
        }
    }
}

Write-Step 'Publishing installers'
$sums = @()
foreach ($file in $built) {
    $dest = Join-Path $outDir $file.Name
    Copy-Item $file.FullName $dest -Force
    $hash = (Get-FileHash $dest -Algorithm SHA256).Hash.ToLower()
    $sums += ("{0}  {1}" -f $hash, $file.Name)
    Write-Host ("    {0}  ({1:N1} MB)" -f $dest, ($file.Length / 1MB)) -ForegroundColor Green
    Write-Host ("      sha256: {0}" -f $hash) -ForegroundColor DarkGray
}

Set-Content -Path (Join-Path $outDir 'SHA256SUMS.txt') -Value $sums -Encoding ascii

Write-Host ""
Write-Host "Release files are in $outDir. Attach them to the existing v* release." -ForegroundColor Yellow
