#!/usr/bin/env bash
# =============================================================================
#  Voxel-ID — developer launcher (Linux / macOS)
#
#  Usage:
#    ./scripts/dev.sh               # Watch sources & restart desktop editor
#    ./scripts/dev.sh run           # Build & run desktop editor once
#    ./scripts/dev.sh web           # Serve Web (WASM) build with hot reload
#    ./scripts/dev.sh check         # Run fmt, clippy, unit/integration tests, wasm check
#    ./scripts/dev.sh doctor        # Diagnose toolchains and SDKs
# =============================================================================
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

if [[ $# -eq 0 ]]; then
    exec cargo run --package xtask -- watch run
else
    exec cargo run --package xtask -- "$@"
fi
