//! `cargo xtask doctor` — diagnoses toolchains, Rust targets, SDKs and tools for every platform
//! and prints the exact command that fixes each missing piece.

use std::path::{Path, PathBuf};

use crate::ui;
use crate::util::{self, Result};

/// Rust targets used by Android builds (`[package.metadata.android] build_targets`).
pub const ANDROID_TARGETS: &[&str] = &[
    "aarch64-linux-android",
    "armv7-linux-androideabi",
    "x86_64-linux-android",
];

/// Readiness of a group of checks.
#[derive(Default)]
struct Group {
    missing_required: usize,
    missing_optional: usize,
}

impl Group {
    fn ready(&self) -> bool {
        self.missing_required == 0
    }
}

/// Requirement level of a check.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    Required,
    Optional,
}

/// Records a found item.
fn found(label: &str, detail: impl AsRef<str>) {
    ui::ok(format!("{label:<22} {}", ui::dim(detail.as_ref())));
}

/// Records a missing item with fix hints.
fn missing(group: &mut Group, need: Need, label: &str, why: &str, fixes: &[String]) {
    match need {
        Need::Required => {
            group.missing_required += 1;
            ui::error(format!(
                "{label:<22} {}",
                ui::red(format!("missing — {why}"))
            ));
        }
        Need::Optional => {
            group.missing_optional += 1;
            ui::warn(format!(
                "{label:<22} {}",
                ui::yellow(format!("optional — {why}"))
            ));
        }
    }
    for fix in fixes {
        ui::hint(fix);
    }
}

/// Checks a program by running `program args` and printing its first output line.
fn tool(
    group: &mut Group,
    need: Need,
    label: &str,
    program: &str,
    args: &[&str],
    why: &str,
    fixes: &[String],
) -> bool {
    match util::version_line(program, args) {
        Some(version) => {
            found(label, version);
            true
        }
        None => {
            missing(group, need, label, why, fixes);
            false
        }
    }
}

/// Checks that a rustup target is installed.
fn target(group: &mut Group, need: Need, triple: &str, why: &str) -> bool {
    if util::has_target(triple) {
        found(triple, "rust target installed");
        true
    } else {
        missing(
            group,
            need,
            triple,
            why,
            &[format!("rustup target add {triple}")],
        );
        false
    }
}

/// First set environment variable among `names` that points to an existing directory.
fn env_dir(names: &[&str]) -> Option<(String, PathBuf)> {
    names.iter().find_map(|name| {
        let value = std::env::var_os(name)?;
        let path = PathBuf::from(value);
        path.is_dir().then(|| ((*name).to_owned(), path))
    })
}

/// Latest NDK inside `<sdk>/ndk/<version>` (or the legacy `<sdk>/ndk-bundle`).
fn ndk_in_sdk(sdk: &Path) -> Option<PathBuf> {
    let mut versions: Vec<PathBuf> = std::fs::read_dir(sdk.join("ndk"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    versions
        .pop()
        .or_else(|| Some(sdk.join("ndk-bundle")).filter(|p| p.is_dir()))
}

/// Entry point of `cargo xtask doctor`.
pub fn doctor() -> Result {
    let host = util::host_triple();
    println!(
        "{} {} — environment diagnosis (host: {})",
        ui::paint("1;36", "Voxel-ID doctor"),
        util::VERSION,
        ui::bold(&host)
    );
    let setup = if cfg!(windows) {
        "powershell -ExecutionPolicy Bypass -File scripts/setup.ps1"
    } else {
        "./scripts/setup.sh"
    };

    // ------------------------------------------------------------------ core
    ui::header("Rust toolchain");
    let mut core = Group::default();
    tool(
        &mut core,
        Need::Required,
        "rustc",
        "rustc",
        &["--version"],
        "Rust compiler",
        &["install rustup from https://rustup.rs".to_owned()],
    );
    tool(
        &mut core,
        Need::Required,
        "cargo",
        "cargo",
        &["--version"],
        "Rust package manager",
        &["install rustup from https://rustup.rs".to_owned()],
    );
    if let Some(active) = util::output("rustup", &["show", "active-toolchain"]) {
        found("active toolchain", active);
    } else {
        missing(
            &mut core,
            Need::Optional,
            "rustup",
            "needed to add targets",
            &["install rustup from https://rustup.rs".to_owned()],
        );
    }
    tool(
        &mut core,
        Need::Required,
        "rustfmt",
        "rustfmt",
        &["--version"],
        "formatting (cargo xtask check)",
        &["rustup component add rustfmt".to_owned()],
    );
    tool(
        &mut core,
        Need::Required,
        "clippy",
        "cargo-clippy",
        &["--version"],
        "lints (cargo xtask check)",
        &["rustup component add clippy".to_owned()],
    );

    // ------------------------------------------------------------------ desktop host
    ui::header("Desktop (host platform)");
    let mut desktop = Group::default();
    if cfg!(windows) {
        if host.ends_with("-gnu") {
            tool(
                &mut desktop,
                Need::Required,
                "dlltool",
                "dlltool",
                &["--version"],
                "windows-gnu needs it for raw-dylib imports",
                &[format!(
                    "{setup}   (creates the dlltool shim from rust's llvm-ar)"
                )],
            );
            tool(
                &mut desktop,
                Need::Optional,
                "windres",
                "windres",
                &["--version"],
                "without it the .exe has no embedded icon/version info",
                &[
                    "MSYS2: pacman -S mingw-w64-x86_64-binutils  (then add mingw64\\bin to PATH)"
                        .to_owned(),
                ],
            );
        } else {
            let vswhere = PathBuf::from(std::env::var("ProgramFiles(x86)").unwrap_or_default())
                .join("Microsoft Visual Studio/Installer/vswhere.exe");
            let vs = util::output(
                &vswhere.to_string_lossy(),
                &[
                    "-latest",
                    "-products",
                    "*",
                    "-requires",
                    "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                    "-property",
                    "installationPath",
                ],
            )
            .filter(|s| !s.is_empty());
            match vs {
                Some(path) => found("MSVC build tools", path),
                None => missing(&mut desktop, Need::Required, "MSVC build tools",
                    "link.exe + Windows SDK for the msvc toolchain",
                    &["winget install Microsoft.VisualStudio.2022.BuildTools --override \"--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended\"".to_owned(),
                      "or switch to GNU: rustup default stable-x86_64-pc-windows-gnu".to_owned()]),
            }
        }
    } else if cfg!(target_os = "macos") {
        tool(
            &mut desktop,
            Need::Required,
            "Xcode CLT",
            "xcode-select",
            &["-p"],
            "clang / linker / SDK",
            &["xcode-select --install".to_owned()],
        );
    } else {
        tool(&mut desktop, Need::Required, "C toolchain", "cc", &["--version"], "linker",
            &["sudo apt install build-essential   (Fedora: sudo dnf groupinstall 'Development Tools')".to_owned()]);
        if tool(
            &mut desktop,
            Need::Required,
            "pkg-config",
            "pkg-config",
            &["--version"],
            "locates system libraries",
            &["sudo apt install pkg-config".to_owned()],
        ) {
            for lib in ["xkbcommon", "wayland-client", "x11"] {
                if util::output("pkg-config", &["--modversion", lib]).is_some() {
                    found(lib, "system library");
                } else {
                    missing(&mut desktop, Need::Required, lib, "windowing system library",
                        &["sudo apt install libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev".to_owned()]);
                }
            }
        }
    }

    // ------------------------------------------------------------------ web
    ui::header("Web (WASM)");
    let mut web = Group::default();
    target(
        &mut web,
        Need::Required,
        "wasm32-unknown-unknown",
        "web build target",
    );
    tool(
        &mut web,
        Need::Required,
        "trunk",
        "trunk",
        &["--version"],
        "web bundler / dev server",
        &["cargo binstall trunk   (or: cargo install trunk --locked)".to_owned()],
    );
    tool(
        &mut web,
        Need::Optional,
        "wasm-bindgen",
        "wasm-bindgen",
        &["--version"],
        "trunk downloads the matching version automatically",
        &[],
    );
    tool(
        &mut web,
        Need::Optional,
        "wasm-opt",
        "wasm-opt",
        &["--version"],
        "trunk downloads binaryen automatically for release builds",
        &[],
    );

    // ------------------------------------------------------------------ android
    ui::header("Android");
    let mut android = Group::default();
    for triple in ANDROID_TARGETS {
        target(&mut android, Need::Required, triple, "Android ABI");
    }
    if util::has_cargo_subcommand("apk") {
        found("cargo-apk", "installed");
    } else {
        missing(
            &mut android,
            Need::Required,
            "cargo-apk",
            "builds and signs the APK",
            &["cargo binstall cargo-apk   (or: cargo install cargo-apk --locked)".to_owned()],
        );
    }
    let sdk = env_dir(&["ANDROID_HOME", "ANDROID_SDK_ROOT"]);
    match &sdk {
        Some((var, path)) => found("Android SDK", format!("{var}={}", path.display())),
        None => missing(&mut android, Need::Required, "Android SDK", "set ANDROID_HOME",
            &["install Android Studio or the command-line tools, then:".to_owned(),
              "sdkmanager \"platform-tools\" \"platforms;android-34\" \"build-tools;34.0.0\" \"ndk;27.2.12479018\"".to_owned(),
              if cfg!(windows) { "setx ANDROID_HOME %LOCALAPPDATA%\\Android\\Sdk".to_owned() } else { "export ANDROID_HOME=$HOME/Android/Sdk".to_owned() }]),
    }
    let ndk = env_dir(&["ANDROID_NDK_ROOT", "ANDROID_NDK_HOME", "NDK_HOME"]).or_else(|| {
        sdk.as_ref()
            .and_then(|(_, p)| ndk_in_sdk(p))
            .map(|p| ("<sdk>/ndk".to_owned(), p))
    });
    match ndk {
        Some((var, path)) => found("Android NDK", format!("{var}={}", path.display())),
        None => missing(
            &mut android,
            Need::Required,
            "Android NDK",
            "set ANDROID_NDK_ROOT",
            &[
                "sdkmanager \"ndk;27.2.12479018\"".to_owned(),
                if cfg!(windows) {
                    "setx ANDROID_NDK_ROOT %ANDROID_HOME%\\ndk\\27.2.12479018".to_owned()
                } else {
                    "export ANDROID_NDK_ROOT=$ANDROID_HOME/ndk/27.2.12479018".to_owned()
                },
            ],
        ),
    }
    tool(
        &mut android,
        Need::Required,
        "JDK (keytool)",
        "keytool",
        &["-help"],
        "cargo-apk signs APKs with keytool/apksigner",
        &[if cfg!(windows) {
            "winget install EclipseAdoptium.Temurin.17.JDK"
        } else {
            "install a JDK 17 (e.g. sudo apt install openjdk-17-jdk)"
        }
        .to_owned()],
    );

    // ------------------------------------------------------------------ apple
    ui::header("macOS / iOS");
    let mut apple = Group::default();
    if cfg!(target_os = "macos") {
        tool(&mut apple, Need::Required, "Xcode", "xcodebuild", &["-version"], "iOS SDK + signing",
            &["install Xcode from the App Store, then: sudo xcode-select -s /Applications/Xcode.app".to_owned()]);
        for (triple, need) in [
            ("aarch64-apple-darwin", Need::Required),
            ("x86_64-apple-darwin", Need::Optional),
            ("aarch64-apple-ios", Need::Required),
            ("aarch64-apple-ios-sim", Need::Optional),
        ] {
            target(&mut apple, need, triple, "Apple target");
        }
        for (label, program) in [
            ("lipo", "lipo"),
            ("iconutil", "iconutil"),
            ("codesign", "codesign"),
        ] {
            if util::which(program).is_some() {
                found(label, "available");
            } else {
                missing(
                    &mut apple,
                    Need::Optional,
                    label,
                    "part of Xcode command line tools",
                    &["xcode-select --install".to_owned()],
                );
            }
        }
    } else {
        ui::info("macOS and iOS packages can only be built on macOS (Xcode); use the GitHub release workflow");
        apple.missing_required += 1;
    }

    // ------------------------------------------------------------------ extras
    ui::header("Developer extras");
    let mut extras = Group::default();
    if util::has_cargo_subcommand("binstall") {
        found("cargo-binstall", "installed (fast prebuilt tool installs)");
    } else {
        missing(
            &mut extras,
            Need::Optional,
            "cargo-binstall",
            "installs tools in seconds instead of compiling",
            &["https://github.com/cargo-bins/cargo-binstall#installation".to_owned()],
        );
    }
    tool(
        &mut extras,
        Need::Optional,
        "git",
        "git",
        &["--version"],
        "version control",
        &[],
    );

    // ------------------------------------------------------------------ summary
    ui::header("Platform readiness");
    let host_os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let rows = [
        ("windows", host_os == "windows" && desktop.ready()),
        ("linux", host_os == "linux" && desktop.ready()),
        (
            "macos",
            host_os == "macos" && desktop.ready() && apple.ready(),
        ),
        ("web", web.ready()),
        ("android", android.ready()),
        ("ios", host_os == "macos" && apple.ready()),
    ];
    for (platform, ready) in rows {
        let line = format!("{platform:<10} cargo xtask dist --target {platform}");
        if ready {
            ui::ok(line);
        } else {
            ui::warn(format!(
                "{line}  {}",
                ui::dim("(not available on this machine)")
            ));
        }
    }
    let optional = core.missing_optional
        + desktop.missing_optional
        + web.missing_optional
        + android.missing_optional
        + apple.missing_optional
        + extras.missing_optional;
    println!();
    if optional > 0 {
        ui::info(format!(
            "{optional} optional item(s) missing — see hints above"
        ));
    }
    ui::info(format!(
        "install everything that can be installed automatically: {}",
        ui::cyan(setup)
    ));
    ui::info("full guide: docs/BUILD.md");

    if core.ready() {
        Ok(())
    } else {
        Err("the core Rust toolchain is incomplete".to_owned())
    }
}
