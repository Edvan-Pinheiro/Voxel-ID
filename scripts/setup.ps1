#Requires -Version 5.1
<#
.SYNOPSIS
    Sets up the Voxel-ID development environment on Windows.
.DESCRIPTION
    - Ensures ~/.cargo/bin is on PATH.
    - Installs rustfmt and clippy components.
    - Installs Web (wasm32-unknown-unknown) and Android Rust targets.
    - On windows-gnu toolchains without dlltool, creates a dlltool.exe shim in
      ~/.cargo/bin from rustc's bundled llvm-ar.exe (llvm-ar acts as dlltool when
      invoked under that filename).
    - Installs trunk and cargo-apk (using cargo-binstall when available).
    - Runs `cargo xtask doctor` to report final platform readiness.
#>
param(
    [switch]$SkipTools,
    [switch]$SkipAndroid
)

$ErrorActionPreference = "Stop"
$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path $CargoBin) {
    $env:Path = "$CargoBin;$env:Path"
}

Write-Host "`n==> Checking Rust components..." -ForegroundColor Cyan
rustup component add rustfmt clippy

Write-Host "`n==> Adding WebAssembly target..." -ForegroundColor Cyan
rustup target add wasm32-unknown-unknown

if (-not $SkipAndroid) {
    Write-Host "`n==> Adding Android targets..." -ForegroundColor Cyan
    rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
}

# On x86_64-pc-windows-gnu, raw-dylib imports require dlltool.exe.
# LLVM's llvm-ar.exe bundled with rustc implements dlltool when named dlltool.exe.
$HostTriple = (rustc -vV | Select-String "^host:\s+(.+)$").Matches.Groups[1].Value
if ($HostTriple -like "*-windows-gnu" -and -not (Get-Command dlltool -ErrorAction SilentlyContinue)) {
    $Sysroot = (rustc --print sysroot).Trim()
    $LlvmAr = Join-Path $Sysroot "lib\rustlib\$HostTriple\bin\llvm-ar.exe"
    if (Test-Path $LlvmAr) {
        New-Item -ItemType Directory -Force -Path $CargoBin | Out-Null
        $DlltoolShim = Join-Path $CargoBin "dlltool.exe"
        Copy-Item -Force $LlvmAr $DlltoolShim
        Write-Host "Created dlltool.exe shim in $DlltoolShim (from llvm-ar.exe)" -ForegroundColor Green
    }
}

function Install-CargoTool([string]$BinName, [string]$CrateName) {
    if (Get-Command $BinName -ErrorAction SilentlyContinue) {
        Write-Host "  [ok] $BinName already installed" -ForegroundColor Green
        return
    }
    if (Get-Command cargo-binstall -ErrorAction SilentlyContinue) {
        cargo binstall --no-confirm $CrateName
    } else {
        cargo install $CrateName --locked
    }
}

if (-not $SkipTools) {
    Write-Host "`n==> Installing cargo tools (trunk, cargo-apk)..." -ForegroundColor Cyan
    Install-CargoTool "trunk" "trunk"
    if (-not $SkipAndroid) {
        Install-CargoTool "cargo-apk" "cargo-apk"
    }
}

Write-Host "`n==> Running Voxel-ID doctor..." -ForegroundColor Cyan
cargo run --package xtask -- doctor
