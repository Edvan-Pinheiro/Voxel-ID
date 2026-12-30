//! Build script for `vxid-ui`.
//!
//! Ensures `kernel32.dll` imports resolve from a single archive when linking
//! test binaries on `x86_64-pc-windows-gnu`.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        let rustc = env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        if let Ok(output) = Command::new(rustc).arg("--print").arg("sysroot").output() {
            if output.status.success() {
                let sysroot = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
                let sc_dir = sysroot
                    .join("lib")
                    .join("rustlib")
                    .join("x86_64-pc-windows-gnu")
                    .join("lib")
                    .join("self-contained");
                let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
                let src = sc_dir.join("libkernel32.a");
                let dst = out_dir.join("libvxid_ui_kernel32.a");
                if src.is_file() {
                    let _ = fs::copy(&src, &dst);
                    println!("cargo:rustc-link-search=native={}", out_dir.display());
                    println!("cargo:rustc-link-lib=static=vxid_ui_kernel32");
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
}
