//! `cargo xtask dist` — builds release bundles for Windows, Linux, macOS, Web, Android, and iOS
//! into `dist/<platform>/`.

use std::path::Path;
use std::process::Command;

use crate::doctor::ANDROID_TARGETS;
use crate::tasks::{self, APP_PACKAGE};
use crate::ui;
use crate::util::{self, Result};

/// Supported distribution targets.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Windows,
    Linux,
    Macos,
    Web,
    Android,
    Ios,
    All,
}

impl Target {
    fn parse(s: &str) -> Result<Self> {
        match s {
            "windows" | "win" => Ok(Self::Windows),
            "linux" => Ok(Self::Linux),
            "macos" | "mac" | "osx" => Ok(Self::Macos),
            "web" | "wasm" => Ok(Self::Web),
            "android" | "apk" => Ok(Self::Android),
            "ios" => Ok(Self::Ios),
            "all" => Ok(Self::All),
            other => Err(format!(
                "unknown dist target `{other}` (expected: windows|linux|macos|web|android|ios|all)"
            )),
        }
    }

    fn host_default() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Macos
        } else {
            Self::Linux
        }
    }
}

/// Entry point of `cargo xtask dist --target <platform|all> [--profile <profile>]`.
pub fn dist(args: &[String]) -> Result {
    let mut target: Option<Target> = None;
    let mut profile = String::from("release");

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--target" | "-t" => {
                let val = args.get(i + 1).ok_or("missing value for `--target`")?;
                target = Some(Target::parse(val)?);
                i += 2;
            }
            "--profile" => {
                let val = args.get(i + 1).ok_or("missing value for `--profile`")?;
                profile.clone_from(val);
                i += 2;
            }
            arg if arg.starts_with("--target=") => {
                target = Some(Target::parse(&arg["--target=".len()..])?);
                i += 1;
            }
            arg if arg.starts_with("--profile=") => {
                profile = arg["--profile=".len()..].to_owned();
                i += 1;
            }
            arg if !arg.starts_with('-') && target.is_none() => {
                target = Some(Target::parse(arg)?);
                i += 1;
            }
            other => return Err(format!("unknown option `{other}` for `dist`")),
        }
    }

    let target = target.unwrap_or_else(Target::host_default);
    match target {
        Target::Windows => dist_windows(&profile),
        Target::Linux => dist_linux(&profile),
        Target::Macos => dist_macos(&profile),
        Target::Web => dist_web(&profile),
        Target::Android => dist_android(&profile),
        Target::Ios => dist_ios(&profile),
        Target::All => dist_all(&profile),
    }
}

fn dist_all(profile: &str) -> Result {
    let mut built = 0usize;
    if cfg!(windows) {
        dist_windows(profile)?;
        built += 1;
    } else if cfg!(target_os = "macos") {
        dist_macos(profile)?;
        built += 1;
        if util::has_target("aarch64-apple-ios") {
            dist_ios(profile)?;
            built += 1;
        } else {
            ui::warn("skipping ios (target `aarch64-apple-ios` not installed)");
        }
    } else {
        dist_linux(profile)?;
        built += 1;
    }

    if util::which("trunk").is_some() && util::has_target("wasm32-unknown-unknown") {
        dist_web(profile)?;
        built += 1;
    } else {
        ui::warn("skipping web (requires `trunk` and `wasm32-unknown-unknown`)");
    }

    if util::has_cargo_subcommand("apk") && ANDROID_TARGETS.iter().any(|t| util::has_target(t)) {
        dist_android(profile)?;
        built += 1;
    } else {
        ui::warn("skipping android (requires `cargo-apk`, Android SDK/NDK, and Android targets)");
    }

    ui::header("Distribution summary");
    ui::ok(format!("{built} platform package(s) written to dist/"));
    Ok(())
}

fn dist_windows(profile: &str) -> Result {
    ui::header(format!("Packaging Windows ({profile})"));
    let out = util::root().join("dist").join("windows");
    util::reset_dir(&out)?;

    util::run(util::cargo().args(["build", "-p", APP_PACKAGE, "--profile", profile]))?;

    let exe = util::exe_name(APP_PACKAGE, "x86_64-pc-windows-msvc");
    let built = util::target_dir()
        .join(util::profile_dir(profile))
        .join(&exe);
    let staged = out.join(&exe);
    util::copy(&built, &staged)?;
    copy_common_docs(&out)?;
    ui::ok(format!("staged {}", util::rel(&staged)));
    Ok(())
}

fn dist_linux(profile: &str) -> Result {
    ui::header(format!("Packaging Linux ({profile})"));
    let out = util::root().join("dist").join("linux");
    util::reset_dir(&out)?;

    util::run(util::cargo().args(["build", "-p", APP_PACKAGE, "--profile", profile]))?;

    let built = util::target_dir()
        .join(util::profile_dir(profile))
        .join(APP_PACKAGE);
    let staged = out.join(APP_PACKAGE);
    util::copy(&built, &staged)?;

    let icon_src = util::root().join("assets/icons/icon-voxel-id.png");
    if icon_src.is_file() {
        util::copy(&icon_src, &out.join("voxel-id.png"))?;
    }
    let desktop = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name=Voxel-ID\n\
         Comment=Voxel art & animation editor\n\
         Exec=voxel-id\n\
         Icon=voxel-id\n\
         Terminal=false\n\
         Categories=Graphics;3DGraphics;\n\
         X-Voxel-ID-Version={}\n",
        util::VERSION
    );
    util::write(&out.join("voxel-id.desktop"), &desktop)?;
    copy_common_docs(&out)?;
    ui::ok(format!("staged {}", util::rel(&staged)));
    Ok(())
}

fn dist_macos(profile: &str) -> Result {
    if !cfg!(target_os = "macos") {
        return Err("macOS bundles can only be built on a macOS host".to_owned());
    }
    ui::header(format!("Packaging macOS .app ({profile})"));
    let out = util::root().join("dist").join("macos");
    util::reset_dir(&out)?;

    let contents = out.join("Voxel-ID.app").join("Contents");
    let macos_dir = contents.join("MacOS");
    let res_dir = contents.join("Resources");
    util::ensure_dir(&macos_dir)?;
    util::ensure_dir(&res_dir)?;

    util::run(util::cargo().args(["build", "-p", APP_PACKAGE, "--profile", profile]))?;
    let built = util::target_dir()
        .join(util::profile_dir(profile))
        .join(APP_PACKAGE);
    util::copy(&built, &macos_dir.join(APP_PACKAGE))?;

    let icon_src = util::root().join("assets/icons/icon-voxel-id.png");
    if icon_src.is_file() {
        util::copy(&icon_src, &res_dir.join("icon-voxel-id.png"))?;
    }
    util::write(&contents.join("Info.plist"), &apple_info_plist(false))?;
    copy_common_docs(&out)?;
    ui::ok(format!("staged {}", util::rel(&out.join("Voxel-ID.app"))));
    Ok(())
}

fn dist_web(profile: &str) -> Result {
    ui::header(format!("Packaging Web / WASM ({profile})"));
    tasks::require_trunk()?;

    let out = util::root().join("dist").join("web");
    util::reset_dir(&out)?;

    let mut cmd = Command::new("trunk");
    cmd.current_dir(util::root().join("apps").join(APP_PACKAGE))
        .arg("build")
        .arg("--dist")
        .arg(&out);
    if profile == "dev" {
        // debug web build
    } else {
        cmd.arg("--release");
    }
    util::run(&mut cmd)?;
    ui::ok(format!("staged web bundle in {}", util::rel(&out)));
    Ok(())
}

fn dist_android(profile: &str) -> Result {
    ui::header(format!("Packaging Android APK ({profile})"));
    if !util::has_cargo_subcommand("apk") {
        return Err(
            "`cargo-apk` is not installed (`cargo binstall cargo-apk` or `cargo install cargo-apk --locked`)"
                .to_owned(),
        );
    }
    for triple in ANDROID_TARGETS {
        if !util::has_target(triple) {
            return Err(format!(
                "missing Rust target `{triple}` (`rustup target add {triple}`)"
            ));
        }
    }

    let out = util::root().join("dist").join("android");
    util::reset_dir(&out)?;

    let mut cmd = util::cargo();
    cmd.args(["apk", "build", "-p", APP_PACKAGE, "--features", "android"]);
    if profile != "dev" {
        cmd.arg("--release");
    }
    util::run(&mut cmd)?;

    let apk_dir = util::target_dir()
        .join(util::profile_dir(if profile == "dev" {
            "dev"
        } else {
            "release"
        }))
        .join("apk");
    let apk = apk_dir.join(format!("{APP_PACKAGE}.apk"));
    if apk.is_file() {
        let staged = out.join(format!("{APP_PACKAGE}.apk"));
        util::copy(&apk, &staged)?;
        ui::ok(format!("staged {}", util::rel(&staged)));
    } else {
        ui::info(format!("APK output directory: {}", util::rel(&apk_dir)));
    }
    Ok(())
}

fn dist_ios(profile: &str) -> Result {
    if !cfg!(target_os = "macos") {
        return Err("iOS bundles can only be built on a macOS host with Xcode".to_owned());
    }
    let triple = "aarch64-apple-ios";
    if !util::has_target(triple) {
        return Err(format!(
            "missing Rust target `{triple}` (`rustup target add {triple}`)"
        ));
    }

    ui::header(format!("Packaging iOS .app ({profile})"));
    let out = util::root().join("dist").join("ios");
    util::reset_dir(&out)?;

    let app_dir = out.join("Voxel-ID.app");
    util::ensure_dir(&app_dir)?;

    util::run(util::cargo().args([
        "build",
        "-p",
        APP_PACKAGE,
        "--target",
        triple,
        "--profile",
        profile,
    ]))?;

    let built = util::target_dir()
        .join(triple)
        .join(util::profile_dir(profile))
        .join(APP_PACKAGE);
    util::copy(&built, &app_dir.join(APP_PACKAGE))?;

    let icon_src = util::root().join("assets/icons/icon-voxel-id.png");
    if icon_src.is_file() {
        util::copy(&icon_src, &app_dir.join("AppIcon.png"))?;
    }
    util::write(&app_dir.join("Info.plist"), &apple_info_plist(true))?;
    ui::ok(format!("staged {}", util::rel(&app_dir)));
    Ok(())
}

fn copy_common_docs(out: &Path) -> Result {
    let root = util::root();
    for name in ["README.md", "LICENSE-MIT", "LICENSE-APACHE"] {
        let src = root.join(name);
        if src.is_file() {
            util::copy(&src, &out.join(name))?;
        }
    }
    Ok(())
}

fn apple_info_plist(ios: bool) -> String {
    let platform_keys = if ios {
        "  <key>LSRequiresIPhoneOS</key>\n  <true/>\n  <key>UIDeviceFamily</key>\n  <array><integer>1</integer><integer>2</integer></array>\n"
    } else {
        "  <key>LSMinimumSystemVersion</key>\n  <string>11.0</string>\n  <key>NSHighResolutionCapable</key>\n  <true/>\n"
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
           <key>CFBundleName</key>\n\
           <string>Voxel-ID</string>\n\
           <key>CFBundleDisplayName</key>\n\
           <string>Voxel-ID</string>\n\
           <key>CFBundleIdentifier</key>\n\
           <string>com.voxelid.app</string>\n\
           <key>CFBundleVersion</key>\n\
           <string>{version}</string>\n\
           <key>CFBundleShortVersionString</key>\n\
           <string>{version}</string>\n\
           <key>CFBundlePackageType</key>\n\
           <string>APPL</string>\n\
           <key>CFBundleExecutable</key>\n\
           <string>voxel-id</string>\n\
         {platform_keys}</dict>\n\
         </plist>\n",
        version = util::VERSION
    )
}
