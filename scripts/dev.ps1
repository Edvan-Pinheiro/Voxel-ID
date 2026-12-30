#Requires -Version 5.1
<#
.SYNOPSIS
    Voxel-ID developer launcher (Windows PowerShell).
.DESCRIPTION
    Shortcuts for common development loops:
      .\scripts\dev.ps1               # Watch sources and restart desktop editor on changes
      .\scripts\dev.ps1 run           # Build & run desktop editor once
      .\scripts\dev.ps1 web           # Serve Web (WASM) build with live reload via trunk
      .\scripts\dev.ps1 check         # Run fmt, clippy (-D warnings), tests, and wasm check
      .\scripts\dev.ps1 doctor        # Diagnose toolchains and SDKs
#>

$ErrorActionPreference = "Stop"
$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path $CargoBin) {
    $env:Path = "$CargoBin;$env:Path"
}

$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot
try {
    if ($args.Count -eq 0) {
        cargo run --package xtask -- watch run
    } else {
        cargo run --package xtask -- @args
    }
} finally {
    Pop-Location
}
