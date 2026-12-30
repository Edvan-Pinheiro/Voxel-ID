//! Process / filesystem helpers shared by every xtask command.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use crate::ui;

/// Result type of xtask commands: the error is a human-readable message.
pub type Result<T = ()> = std::result::Result<T, String>;

/// Workspace root (parent of the `xtask` crate).
pub fn root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().unwrap_or(manifest_dir).to_path_buf()
}

/// Version of the workspace (shared through `version.workspace = true`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A `cargo` command using the same cargo binary that runs xtask, rooted at the workspace.
pub fn cargo() -> Command {
    let program = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut cmd = Command::new(program);
    cmd.current_dir(root());
    cmd
}

/// Pretty-prints and runs `cmd` with inherited stdio. Fails on a non-zero exit status.
pub fn run(cmd: &mut Command) -> Result {
    println!("    {} {}", ui::dim("$"), ui::dim(describe(cmd)));
    let status = cmd
        .status()
        .map_err(|e| format!("failed to start `{}`: {e}", describe(cmd)))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`{}` failed ({status})", describe(cmd)))
    }
}

/// Human-readable command line (program + args).
pub fn describe(cmd: &Command) -> String {
    let program = Path::new(cmd.get_program())
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let args: Vec<String> = cmd
        .get_args()
        .map(|a| {
            let a = a.to_string_lossy();
            if a.contains(' ') {
                format!("\"{a}\"")
            } else {
                a.into_owned()
            }
        })
        .collect();
    format!("{program} {}", args.join(" "))
        .trim_end()
        .to_owned()
}

/// Runs `program args…` silently and returns its trimmed stdout on success.
pub fn output<S: AsRef<OsStr>>(program: &str, args: &[S]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// First non-empty line printed by `program args…` (stdout, then stderr), if it runs at all.
pub fn version_line(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = if out.stdout.is_empty() {
        out.stderr
    } else {
        out.stdout
    };
    String::from_utf8_lossy(&text)
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_owned)
}

/// Looks `name` up on `PATH` (honouring `PATHEXT` on Windows).
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".to_owned())
            .split(';')
            .map(str::to_ascii_lowercase)
            .chain(std::iter::once(String::new()))
            .collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(&path).find_map(|dir| {
        exts.iter()
            .map(|ext| dir.join(format!("{name}{ext}")))
            .find(|p| p.is_file())
    })
}

/// `true` when `cargo <sub>` is available (a `cargo-<sub>` binary on `PATH`).
pub fn has_cargo_subcommand(sub: &str) -> bool {
    which(&format!("cargo-{sub}")).is_some()
}

/// Rust targets installed for the active toolchain (`rustup target list --installed`).
pub fn installed_targets() -> &'static [String] {
    static TARGETS: OnceLock<Vec<String>> = OnceLock::new();
    TARGETS.get_or_init(|| {
        output("rustup", &["target", "list", "--installed"])
            .map(|s| s.lines().map(|l| l.trim().to_owned()).collect())
            .unwrap_or_default()
    })
}

/// `true` when the Rust standard library for `triple` is installed.
pub fn has_target(triple: &str) -> bool {
    installed_targets().iter().any(|t| t == triple)
}

/// Host target triple reported by `rustc -vV`.
pub fn host_triple() -> String {
    output("rustc", &["-vV"])
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("host: ").map(str::to_owned))
        })
        .unwrap_or_else(|| "unknown".to_owned())
}

/// Cargo target directory (`CARGO_TARGET_DIR`, `cargo metadata`, or `<root>/target`).
pub fn target_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR") {
        let dir = PathBuf::from(dir);
        return if dir.is_absolute() {
            dir
        } else {
            root().join(dir)
        };
    }
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let metadata = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(root())
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let key = "\"target_directory\":\"";
    metadata
        .find(key)
        .and_then(|start| {
            let rest = &metadata[start + key.len()..];
            rest.find('"')
                .map(|end| PathBuf::from(rest[..end].replace("\\\\", "\\")))
        })
        .unwrap_or_else(|| root().join("target"))
}

/// Output directory of a cargo profile (`dev` → `debug`).
pub fn profile_dir(profile: &str) -> &str {
    match profile {
        "dev" | "test" => "debug",
        "bench" => "release",
        other => other,
    }
}

/// Executable file name for the given target triple.
pub fn exe_name(base: &str, triple: &str) -> String {
    if triple.contains("windows") {
        format!("{base}.exe")
    } else {
        base.to_owned()
    }
}

/// Creates `dir` (and parents).
pub fn ensure_dir(dir: &Path) -> Result {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))
}

/// Copies `from` to `to`, creating the destination directory.
pub fn copy(from: &Path, to: &Path) -> Result {
    if let Some(parent) = to.parent() {
        ensure_dir(parent)?;
    }
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("cannot copy {} → {}: {e}", from.display(), to.display()))
}

/// Writes a text file, creating the destination directory.
pub fn write(path: &Path, contents: &str) -> Result {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }
    std::fs::write(path, contents).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Recreates `dir` empty.
pub fn reset_dir(dir: &Path) -> Result {
    if dir.exists() {
        std::fs::remove_dir_all(dir)
            .map_err(|e| format!("cannot remove {}: {e}", dir.display()))?;
    }
    ensure_dir(dir)
}

/// Path relative to the workspace root for display.
pub fn rel(path: &Path) -> String {
    let root = root();
    path.strip_prefix(&root)
        .unwrap_or(path)
        .display()
        .to_string()
        .replace('\\', "/")
}
