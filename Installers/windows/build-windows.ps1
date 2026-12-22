#Requires -Version 5.1
<#
.SYNOPSIS
    Builds the native Lumen Windows installer (NSIS .exe).

.DESCRIPTION
    Checks the Rust toolchain and makensis, runs the Rust tests, builds the
    native Slint application with Cargo and packages it with NSIS. No Node,
    Tauri or WebView is involved.

    Produces under the Cargo target dir (honours $env:CARGO_TARGET_DIR):
        <target>\release\lumen.exe
        <target>\release\nsis\Lumen_<version>_x64-setup.exe
        <target>\release\nsis\Lumen_<version>_x64-setup.exe.sig (when signed)

    With TAURI_SIGNING_PRIVATE_KEY (and TAURI_SIGNING_PRIVATE_KEY_PASSWORD)
    set, the installer is signed with the project's Minisign update key via
    crates/lumen-sign and `<installer>.sig` is created. Without the key the
    script builds unsigned and warns that auto-updates cannot use the build.

.PARAMETER SkipTests
    Skip the Rust unit tests (CI runs them in separate steps).

.EXAMPLE
    .\Installers\windows\build-windows.ps1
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

function Assert-Command([string]$Name, [string]$Hint) {
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if (-not $cmd) {
        throw "'$Name' was not found in PATH. $Hint"
    }
    Write-Host ("    {0,-8} {1}" -f $Name, $cmd.Source) -ForegroundColor DarkGray
}

function Get-AppVersion([string]$CargoToml) {
    $line = Select-String -Path $CargoToml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $line) { throw "Could not read version from $CargoToml" }
    return $line.Matches[0].Groups[1].Value
}

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Push-Location $repoRoot
try {
    Write-Host "Lumen - Windows build (native Slint app)" -ForegroundColor Magenta
    Write-Host "Repository: $repoRoot"

    Write-Step 'Checking toolchain'
    Assert-Command 'cargo' 'Install Rust from https://rustup.rs'
    Assert-Command 'rustc' 'Install Rust from https://rustup.rs'
    Assert-Command 'makensis' 'Install NSIS (for example: choco install nsis -y)'

    $arch = (rustc -vV | Select-String '^host:').ToString()
    Write-Host "    $arch" -ForegroundColor DarkGray
    if ($arch -notmatch 'windows-msvc') {
        Write-Warning "Default Rust host is not windows-msvc. Use stable-x86_64-pc-windows-msvc."
    }

    $version = Get-AppVersion (Join-Path $repoRoot 'crates\lumen-app\Cargo.toml')
    Write-Host "    version  $version" -ForegroundColor DarkGray

    if (-not $SkipTests) {
        Write-Step 'Running Rust unit tests'
        cargo test --lib --manifest-path (Join-Path $repoRoot 'crates\lumen-core\Cargo.toml')
        if ($LASTEXITCODE -ne 0) { throw "lumen-core cargo test failed with exit code $LASTEXITCODE" }
        cargo test --manifest-path (Join-Path $repoRoot 'crates\lumen-app\Cargo.toml')
        if ($LASTEXITCODE -ne 0) { throw "lumen-app cargo test failed with exit code $LASTEXITCODE" }
        cargo test --manifest-path (Join-Path $repoRoot 'crates\lumen-sign\Cargo.toml')
        if ($LASTEXITCODE -ne 0) { throw "lumen-sign cargo test failed with exit code $LASTEXITCODE" }
    }

    Write-Step 'Building Lumen (release)'
    cargo build --release --manifest-path (Join-Path $repoRoot 'crates\lumen-app\Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }

    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot 'crates\lumen-app\target' }
    $exe = Join-Path $targetDir 'release\lumen.exe'
    if (-not (Test-Path $exe)) { throw "Built executable not found: $exe" }

    $nsisDir = Join-Path $targetDir 'release\nsis'
    New-Item -ItemType Directory -Force -Path $nsisDir | Out-Null
    $outExe = Join-Path $nsisDir "Lumen_${version}_x64-setup.exe"
    $nsi = Join-Path $repoRoot 'Installers\windows\lumen.nsi'
    $icon = Join-Path $repoRoot 'Installers\windows\lumen.ico'

    Write-Step 'Packaging with NSIS'
    & makensis "/DVERSION=$version" "/DSOURCE_EXE=$exe" "/DOUTFILE=$outExe" "/DICON_FILE=$icon" "/DREPO_ROOT=$repoRoot" $nsi
    if ($LASTEXITCODE -ne 0) { throw "makensis failed with exit code $LASTEXITCODE" }
    if (-not (Test-Path $outExe)) { throw "Installer not found: $outExe" }

    $hasKey = -not [string]::IsNullOrWhiteSpace($env:TAURI_SIGNING_PRIVATE_KEY) -or
              -not [string]::IsNullOrWhiteSpace($env:LUMEN_SIGNING_PRIVATE_KEY)
    if ($hasKey) {
        Write-Step 'Signing installer with Minisign'
        cargo run --quiet --release --manifest-path (Join-Path $repoRoot 'crates\lumen-sign\Cargo.toml') -- $version $outExe
        if ($LASTEXITCODE -ne 0) { throw "lumen-sign failed with exit code $LASTEXITCODE" }
    }
    else {
        Write-Warning 'TAURI_SIGNING_PRIVATE_KEY is not set. Building unsigned; no updater .sig file will be produced.'
    }

    Write-Step 'Build artifacts'
    $artifacts = Get-ChildItem $nsisDir -File | Where-Object { $_.Name -match '\.exe(\.sig)?$' }
    foreach ($file in ($artifacts | Sort-Object Name)) {
        $hash = (Get-FileHash $file.FullName -Algorithm SHA256).Hash.ToLower()
        Write-Host ("    {0}  ({1:N1} MB)" -f $file.FullName, ($file.Length / 1MB)) -ForegroundColor Green
        Write-Host ("      sha256: {0}" -f $hash) -ForegroundColor DarkGray
    }

    $sigCount = @($artifacts | Where-Object { $_.Name -like '*.sig' }).Count
    if ($sigCount -eq 0) {
        Write-Warning 'No updater .sig files were produced. Auto-updates require signed artifacts.'
    }

    Write-Host ""
    Write-Host "Installer is in $nsisDir" -ForegroundColor Yellow
}
finally {
    Pop-Location
}
