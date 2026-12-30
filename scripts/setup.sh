#!/usr/bin/env bash
# =============================================================================
#  Voxel-ID — Unix (Linux / macOS) developer setup script
# =============================================================================
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"

echo "==> Installing Rust components (rustfmt, clippy)..."
rustup component add rustfmt clippy

echo "==> Adding WebAssembly target..."
rustup target add wasm32-unknown-unknown

echo "==> Adding Android targets..."
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

if [[ "$(uname -s)" == "Darwin" ]]; then
    echo "==> Adding Apple (macOS + iOS) targets..."
    rustup target add aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim
fi

install_tool() {
    local bin="$1"
    local crate="$2"
    if command -v "$bin" >/dev/null 2>&1; then
        echo "  [ok] $bin already installed"
    elif command -v cargo-binstall >/dev/null 2>&1; then
        cargo binstall --no-confirm "$crate"
    else
        cargo install "$crate" --locked
    fi
}

if [[ "${SKIP_TOOLS:-0}" != "1" ]]; then
    echo "==> Installing cargo tools (trunk, cargo-apk)..."
    install_tool trunk trunk
    install_tool cargo-apk cargo-apk
fi

echo "==> Running Voxel-ID doctor..."
cargo run --package xtask -- doctor
