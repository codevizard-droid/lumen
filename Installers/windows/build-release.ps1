#Requires -Version 5.1
<#
.SYNOPSIS
    Builds the publishable Lumen release installers in place (same version).

.DESCRIPTION
    Unlike build-windows.ps1, which only prints checksums, this script:

      1. runs `npm ci` and `cargo test --lib`;
      2. rebuilds the bundles with the Tauri bundler, so stale artifacts for
         the current version are always replaced;
      3. copies the bundles (and their Minisign `.sig` files when signed) into
         Installers/windows/ (Windows) or Installers/linux/ (Linux) under
         their release names, deleting artifacts of any other version there;
      4. writes SHA256SUMS.txt from the copies.

    On Windows the NSIS `.exe` (and its `.sig`) is produced; MSI is no longer
    built. On Linux only the AppImage (and its `.sig`) is produced; the
    `.tar.gz` with the standalone binary is assembled separately (see
    Installers/windows/README.md).

    Set $env:TAURI_SIGNING_PRIVATE_KEY and
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD to sign updater artifacts. Without
    the key the script builds with `--no-sign` and warns that `.sig` files are
    missing.

.PARAMETER Bundle
    Which bundles to build: nsis, appimage, or all (default).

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
    $Bundle = if ($isWindowsHost) { 'nsis' } else { 'appimage' }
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
    Write-Step 'Running lumen-core unit tests'
    Push-Location (Join-Path $repoRoot 'crates/lumen-core')
    try {
        cargo test --lib
        if ($LASTEXITCODE -ne 0) { throw "lumen-core cargo test failed with exit code $LASTEXITCODE" }
    }
    finally {
        Pop-Location
    }

    Write-Step "Building bundles: $Bundle"
    $tauriArgs = @('run', 'tauri', 'build', '--', '--bundles', $Bundle)
    if ([string]::IsNullOrWhiteSpace($env:TAURI_SIGNING_PRIVATE_KEY)) {
        Write-Warning 'TAURI_SIGNING_PRIVATE_KEY is not set. Building with --no-sign; no updater .sig files will be produced.'
        $tauriArgs += '--no-sign'
    }
    elseif ([string]::IsNullOrEmpty($env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD)) {
        Write-Warning 'TAURI_SIGNING_PRIVATE_KEY_PASSWORD is not set. Tauri may prompt for the key password.'
    }

    & $npm @tauriArgs
    if ($LASTEXITCODE -ne 0) { throw "tauri build failed with exit code $LASTEXITCODE" }
}
finally {
    Pop-Location
}

$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot 'src-tauri\target' }
$bundleDir = Join-Path $targetDir 'release\bundle'
$outDir = if ($isWindowsHost) { Join-Path $repoRoot 'Installers\windows' } else { Join-Path $repoRoot 'Installers\linux' }

$patterns = @{
    nsis     = @('*.exe', '*.exe.sig')
    appimage = @('*.AppImage', '*.AppImage.sig')
}
$allPatterns = @('*.exe', '*.exe.sig', '*.AppImage', '*.AppImage.sig')
$built = @()
foreach ($kind in ($Bundle -split ',')) {
    $kind = $kind.Trim()
    if (-not $patterns.ContainsKey($kind)) { throw "Unknown bundle type: $kind" }
    $dir = Join-Path $bundleDir $kind
    if (Test-Path $dir) {
        foreach ($pattern in $patterns[$kind]) {
            $built += Get-ChildItem $dir -File -Filter $pattern -ErrorAction SilentlyContinue
        }
    }
}

if (-not $built) {
    throw "No installers found under $bundleDir"
}

# Only the current version belongs in the release folders.
$keep = $built.Name
foreach ($pattern in $allPatterns) {
    foreach ($file in Get-ChildItem $outDir -File -Filter $pattern -ErrorAction SilentlyContinue) {
        if ($keep -notcontains $file.Name) {
            Write-Host ("    removing stale {0}" -f $file.Name) -ForegroundColor DarkYellow
            Remove-Item $file.FullName
        }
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

$sigCount = @($built | Where-Object { $_.Name -like '*.sig' }).Count
if ($sigCount -eq 0) {
    Write-Warning 'No updater .sig files were produced. Auto-updates require signed artifacts.'
}

Write-Host ""
Write-Host "Release files are in $outDir. Attach them to the existing v* release." -ForegroundColor Yellow
