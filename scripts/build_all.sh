#!/usr/bin/env bash
# Compilacao multiplataforma do Voxel-ID (Web WASM, Linux x86_64, Windows x86_64 e Android Tablet)
# executada em prioridade ociosa (nice -n 19 ionice -c 3) para manter o sistema responsivo.
set -euo pipefail

export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${1:-$ROOT_DIR/dist}"

mkdir -p "$OUT_DIR/web" "$OUT_DIR/linux" "$OUT_DIR/windows" "$OUT_DIR/android"

echo "[1/4] Web (WASM + WebGPU/WebGL2)..."
(cd "$ROOT_DIR/apps/voxel-id" && nice -n 19 ionice -c 3 trunk build --release --dist "$OUT_DIR/web" --public-url ./)

echo "[2/4] Linux nativo (x86_64)..."
(cd "$ROOT_DIR" && nice -n 19 ionice -c 3 cargo build --release -p voxel-id --bin voxel-id)
cp -f "$ROOT_DIR/target/release/voxel-id" "$OUT_DIR/linux/voxel-id"

echo "[3/4] Windows nativo (x86_64-pc-windows-gnu)..."
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-x86_64-w64-mingw32-gcc}"
export WINDRES="${WINDRES:-x86_64-w64-mingw32-windres}"
(cd "$ROOT_DIR" && nice -n 19 ionice -c 3 cargo build --release --target x86_64-pc-windows-gnu -p voxel-id --bin voxel-id)
cp -f "$ROOT_DIR/target/x86_64-pc-windows-gnu/release/voxel-id.exe" "$OUT_DIR/windows/voxel-id.exe"

echo "[4/4] Android Tablet (APK offline)..."
rm -rf "$ROOT_DIR/apps/voxel-id-android/app/src/main/assets/web"/*
cp -r "$OUT_DIR/web/." "$ROOT_DIR/apps/voxel-id-android/app/src/main/assets/web/"
(cd "$ROOT_DIR/apps/voxel-id-android" && nice -n 19 ionice -c 3 ./gradlew assembleRelease --no-daemon --max-workers=2)
cp -f "$ROOT_DIR/apps/voxel-id-android/app/build/outputs/apk/release/app-release.apk" "$OUT_DIR/android/Voxel-ID-Tablet.apk"

echo "Concluido em $OUT_DIR"
