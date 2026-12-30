//! Build script: embeds the application icon and version information into the Windows
//! executable.
//!
//! The resource step is best-effort. When the resource compiler is unavailable (`rc.exe` from
//! the Windows SDK for MSVC, `windres` for the GNU toolchain) the build still succeeds — the
//! executable simply has the default icon. Run `cargo xtask doctor` to see which tools are
//! missing. Non-Windows targets are never affected.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/icons/icon-voxel-id.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            gnu_kernel32_fix();
        }
        #[cfg(windows)]
        windows_resources::embed();
    }
}

fn gnu_kernel32_fix() {
    use std::path::PathBuf;
    use std::process::Command;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    if let Ok(output) = Command::new(rustc).arg("--print").arg("sysroot").output() {
        if output.status.success() {
            let sysroot = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
            let sc_dir = sysroot
                .join("lib")
                .join("rustlib")
                .join("x86_64-pc-windows-gnu")
                .join("lib")
                .join("self-contained");
            let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
            let src = sc_dir.join("libkernel32.a");
            let dst = out_dir.join("libvxid_app_kernel32.a");
            if src.is_file() {
                let _ = std::fs::copy(&src, &dst);
                println!("cargo:rustc-link-search=native={}", out_dir.display());
                println!("cargo:rustc-link-lib=static=vxid_app_kernel32");
                for sym in [
                    "GetLastError",
                    "SetLastError",
                    "SetThreadErrorMode",
                    "GetModuleHandleExW",
                    "FreeLibrary",
                    "LoadLibraryExW",
                    "GetModuleFileNameW",
                    "GetProcAddress",
                    "GetModuleHandleA",
                    "GetConsoleMode",
                    "SetConsoleMode",
                    "GetConsoleScreenBufferInfo",
                    "SetConsoleTextAttribute",
                    "GetStdHandle",
                    "GetComputerNameExW",
                    "GetFinalPathNameByHandleW",
                    "CloseHandle",
                    "CreateEventA",
                    "SetEvent",
                    "WaitForSingleObject",
                    "HeapFree",
                    "GlobalAlloc",
                    "GlobalFree",
                    "GlobalLock",
                    "GlobalSize",
                    "GlobalUnlock",
                    "Sleep",
                ] {
                    println!("cargo:rustc-link-arg=-Wl,--undefined=__imp_{sym}");
                }
            }
        }
    }
}

#[cfg(windows)]
mod windows_resources {
    use std::path::Path;
    use std::process::{Command, Stdio};

    /// Embeds `assets/icons/icon-voxel-id.ico` and version info, skipping silently when the
    /// resource compiler for the active toolchain cannot be found.
    pub fn embed() {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        let icon = Path::new(&manifest_dir).join("../../assets/icons/icon-voxel-id.ico");
        if !icon.exists() {
            return;
        }

        let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        let windres = std::env::var("WINDRES").unwrap_or_else(|_| "windres".to_owned());
        if target_env == "gnu" && !tool_exists(&windres) {
            // GNU toolchain without binutils (MSYS2/MinGW): nothing to embed with.
            return;
        }

        let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
        let result = std::panic::catch_unwind(move || {
            let mut res = winresource::WindowsResource::new();
            if target_env == "gnu" {
                res.set_windres_path(&windres);
            }
            res.set_icon(&icon.to_string_lossy())
                .set("ProductName", "Voxel-ID")
                .set("FileDescription", "Voxel-ID — voxel art and animation editor")
                .set("CompanyName", "Voxel-ID contributors")
                .set("LegalCopyright", "MIT OR Apache-2.0")
                .set("OriginalFilename", "voxel-id.exe")
                .set("ProductVersion", &version)
                .set("FileVersion", &version);
            res.compile()
        });

        match result {
            Ok(Ok(())) => {}
            // The SDK resource compiler is optional: missing `rc.exe` is not an error.
            Ok(Err(err)) if err.kind() == std::io::ErrorKind::NotFound => {}
            Ok(Err(err)) => {
                println!("cargo:warning=Windows resources were not embedded (icon/version): {err}");
            }
            Err(_) => {}
        }
    }

    /// Returns `true` when `tool --version` can be spawned.
    fn tool_exists(tool: &str) -> bool {
        Command::new(tool)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
    }
}
