#Requires -Version 5.1
<#
.SYNOPSIS
    Builds the Lumen Windows installers (NSIS .exe and/or MSI).

.DESCRIPTION
    Verifies the toolchain, installs npm dependencies and runs the Tauri
    bundler. Produces (under the Cargo target dir, which honours
    $env:CARGO_TARGET_DIR):
        <target>\release\bundle\nsis\*.exe
        <target>\release\bundle\msi\*.msi

.PARAMETER Bundle
    Which bundles to build: nsis, msi, or all (default).

.PARAMETER SkipInstall
    Skip `npm ci` (useful for repeated builds).

.EXAMPLE
    .\Installers\windows\build-windows.ps1

.EXAMPLE
    .\Installers\windows\build-windows.ps1 -Bundle nsis
#>
[CmdletBinding()]
param(
    [ValidateSet('nsis', 'msi', 'all')]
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

# Resolve the repository root (two levels up from this script).
$repoRoot = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Push-Location $repoRoot
try {
    Write-Host "Lumen — Windows build" -ForegroundColor Magenta
    Write-Host "Repository: $repoRoot"

    Write-Step 'Checking toolchain'
    Assert-Command 'node'  'Install Node.js 20+ from https://nodejs.org'
    Assert-Command 'cargo' 'Install Rust from https://rustup.rs'
    Assert-Command 'rustc' 'Install Rust from https://rustup.rs'

    # Prefer npm.cmd: the npm.ps1 shim is blocked when the PowerShell execution
    # policy is Restricted (the default on many machines).
    $npm = (Get-Command 'npm.cmd' -ErrorAction SilentlyContinue).Source
    if (-not $npm) {
        $npmCmd = Get-Command 'npm' -ErrorAction SilentlyContinue
        if (-not $npmCmd) { throw "'npm' was not found in PATH. Install Node.js 20+ from https://nodejs.org" }
        $npm = $npmCmd.Source
    }
    Write-Host ("    {0,-8} {1}" -f 'npm', $npm) -ForegroundColor DarkGray

    $arch = (rustc -vV | Select-String '^host:').ToString()
    Write-Host "    $arch" -ForegroundColor DarkGray
    if ($arch -notmatch 'windows-msvc') {
        Write-Warning "Default Rust host is not windows-msvc. Tauri needs the MSVC toolchain."
        Write-Warning "Run: rustup default stable-x86_64-pc-windows-msvc"
    }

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

    $bundles = if ($Bundle -eq 'all') { 'nsis,msi' } else { $Bundle }
    Write-Step "Building bundles: $bundles"

    & $npm run tauri build -- --bundles $bundles
    if ($LASTEXITCODE -ne 0) { throw "tauri build failed with exit code $LASTEXITCODE" }

    Write-Step 'Build artifacts'
    # Respect CARGO_TARGET_DIR (useful when the system drive is low on space).
    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot 'src-tauri\target' }
    $bundleDir = Join-Path $targetDir 'release\bundle'
    $artifacts = @()
    if (Test-Path (Join-Path $bundleDir 'nsis')) {
        $artifacts += Get-ChildItem (Join-Path $bundleDir 'nsis') -Filter '*.exe'
    }
    if (Test-Path (Join-Path $bundleDir 'msi')) {
        $artifacts += Get-ChildItem (Join-Path $bundleDir 'msi') -Filter '*.msi'
    }

    if ($artifacts.Count -eq 0) {
        throw "No installers found under $bundleDir"
    }

    foreach ($file in $artifacts) {
        $hash = (Get-FileHash $file.FullName -Algorithm SHA256).Hash.ToLower()
        Write-Host ("    {0}  ({1:N1} MB)" -f $file.FullName, ($file.Length / 1MB)) -ForegroundColor Green
        Write-Host ("      sha256: {0}" -f $hash) -ForegroundColor DarkGray
    }

    Write-Host ""
    Write-Host "Copy the installers into Installers\windows\ to publish them." -ForegroundColor Yellow
}
finally {
    Pop-Location
}
