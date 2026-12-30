//! Build script for `vxid-render`.
//!
//! On `x86_64-pc-windows-gnu`, multiple upstream dependencies (`libloading`,
//! `parking_lot_core`, `windows-sys`) embed separate `raw-dylib` import
//! archives for `kernel32.dll`. When `rust-lld` sorts `.idata$4`/`.idata$5`
//! sections by `(archive_name, member_name)`, `kernel32_NULL_THUNK_DATA` from
//! the lexicographically first `.rlib` terminates the `kernel32.dll` import
//! table early if other `kernel32.dll` symbols are resolved from later `.rlib`
//! archives. Bundling `libkernel32.a` into `vxid-render` and marking the shared
//! imports as undefined ensures all `kernel32.dll` symbols resolve from a
//! single archive.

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
                let dst = out_dir.join("libvxid_kernel32.a");
                if src.is_file() {
                    let _ = fs::copy(&src, &dst);
                    println!("cargo:rustc-link-search=native={}", out_dir.display());
                    println!("cargo:rustc-link-lib=static=vxid_kernel32");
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
