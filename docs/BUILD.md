# Building & Packaging Voxel-ID

Voxel-ID uses a zero-dependency Rust build orchestrator (`xtask`) exposed via `.cargo/config.toml` as `cargo xtask`.

## Quick Start

1. **Diagnose your environment:**
   ```sh
   cargo xtask doctor
   ```
   `doctor` inspects your Rust toolchain, host linker/SDKs, WebAssembly tools, Android SDK/NDK, and Apple tools, and prints the exact command to install any missing piece.

2. **Install targets & tools automatically:**
   - **Windows (PowerShell):**
     ```powershell
     powershell -ExecutionPolicy Bypass -File scripts/setup.ps1
     ```
   - **Linux / macOS:**
     ```sh
     ./scripts/setup.sh
     ```

3. **Run the desktop editor:**
   ```sh
   cargo xtask run
   ```
   Or start the live-reloading file watcher:
   ```sh
   cargo xtask watch
   ```

---

## `cargo xtask` Command Reference

| Command | Description |
|---|---|
| `cargo xtask run [--release] [-- <args>]` | Build and launch the native desktop editor |
| `cargo xtask web [--release] [--open]` | Serve the Web (WASM) app at `http://127.0.0.1:8080` with live reload |
| `cargo xtask watch [run\|check\|test]` | Poll source changes and rebuild/restart automatically |
| `cargo xtask check [--no-test]` | Run `rustfmt --check`, `clippy -D warnings`, workspace tests, and `wasm32` check |
| `cargo xtask test [-- <args>]` | Run all unit and integration tests across the workspace |
| `cargo xtask fmt` | Format all crates in the workspace |
| `cargo xtask dist --target <t> [--profile <p>]` | Package release bundles into `dist/<platform>/` (`windows\|linux\|macos\|web\|android\|ios\|all`) |
| `cargo xtask doctor` | Diagnose toolchains, targets, SDKs, and tools |
| `cargo xtask clean-dist` | Remove the `dist/` directory |

---

## Platform Prerequisites & Packaging

### Windows
- **MSVC toolchain** (`x86_64-pc-windows-msvc`): Visual Studio 2022 Build Tools with the C++ workload.
- **GNU toolchain** (`x86_64-pc-windows-gnu`): `dlltool.exe` is required for `raw-dylib` imports (`scripts/setup.ps1` automatically creates a `dlltool.exe` shim in `~/.cargo/bin` from Rust's bundled `llvm-ar.exe`). If `windres` is on `PATH`, `apps/voxel-id/build.rs` embeds `assets/icons/icon-voxel-id.ico` and version metadata into `voxel-id.exe`; otherwise the build still succeeds without the embedded resource.
- **Package:**
  ```sh
  cargo xtask dist --target windows
  ```
  Output: `dist/windows/voxel-id.exe`.

### Linux
- Install X11, Wayland, and OpenGL/Vulkan headers:
  ```sh
  sudo apt install build-essential pkg-config \
    libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev
  ```
- **Package:**
  ```sh
  cargo xtask dist --target linux
  ```
  Output: `dist/linux/voxel-id`, `voxel-id.desktop`, and `voxel-id.png`.

### macOS
- Install Xcode Command Line Tools (`xcode-select --install`).
- **Package:**
  ```sh
  cargo xtask dist --target macos
  ```
  Output: `dist/macos/Voxel-ID.app`.

### Web (WASM — WebGPU / WebGL2)
- Requires target `wasm32-unknown-unknown` and [`trunk`](https://trunkrs.dev):
  ```sh
  rustup target add wasm32-unknown-unknown
  cargo install trunk --locked
  ```
- **Dev server (with live reload):**
  ```sh
  cargo xtask web --open
  ```
- **Release bundle:**
  ```sh
  cargo xtask dist --target web --profile release-small
  ```
  Output: static PWA bundle in `dist/web/` (`index.html`, `.wasm`, `.js`, `assets/manifest.json`, icons).

### Android
- Requires:
  1. Rust targets:
     ```sh
     rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
     ```
  2. `cargo-apk` (`cargo install cargo-apk --locked`)
  3. Android SDK (`ANDROID_HOME`) + NDK (`ANDROID_NDK_ROOT`):
     ```sh
     sdkmanager "platform-tools" "platforms;android-34" "build-tools;34.0.0" "ndk;27.2.12479018"
     ```
  4. JDK 17 (`keytool` on `PATH` for APK signing)
- **Package:**
  ```sh
  cargo xtask dist --target android
  ```
  Output: `dist/android/voxel-id.apk`.

### iOS
- Requires a macOS host with Xcode installed and the `aarch64-apple-ios` Rust target:
  ```sh
  rustup target add aarch64-apple-ios aarch64-apple-ios-sim
  ```
- **Package:**
  ```sh
  cargo xtask dist --target ios
  ```
  Output: `dist/ios/Voxel-ID.app`.

---

## Cargo Profiles

| Profile | Description |
|---|---|
| `dev` | `opt-level = 1` for workspace crates and `opt-level = 3` for dependencies (smooth 3D viewport in debug builds) |
| `release` | `opt-level = 3`, thin LTO, stripped symbols, `panic = "abort"` |
| `release-small` | Inherits `release` with `opt-level = "s"` and fat LTO for Web / mobile bundles |

---

## Logging & Crash Reports

- Set `RUST_LOG=debug` to enable verbose logging on desktop.
- Native builds install a panic hook (`apps/voxel-id/src/crash.rs`) that writes crash reports (`crash-<timestamp>.log`) to:
  - **Windows:** `%LOCALAPPDATA%\Voxel-ID\logs`
  - **macOS / iOS:** `~/Library/Logs/Voxel-ID`
  - **Linux:** `$XDG_STATE_HOME/voxel-id/logs` (default `~/.local/state/voxel-id/logs`)
