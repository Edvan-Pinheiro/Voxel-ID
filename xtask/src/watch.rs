//! `cargo xtask watch [run|check|test]` — dependency-free polling file watcher.
//!
//! * `run` (default): rebuilds the desktop app on every change and restarts it.
//! * `check`: runs `cargo clippy --workspace --all-targets` on every change (fast feedback).
//! * `test`: runs `cargo test --workspace` on every change.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::process::Child;
use std::time::{Duration, Instant, SystemTime};

use crate::tasks::APP_PACKAGE;
use crate::ui;
use crate::util::{self, Result};

/// Polling interval.
const POLL: Duration = Duration::from_millis(500);
/// Quiet period after a change before rebuilding (editors write files in bursts).
const DEBOUNCE: Duration = Duration::from_millis(300);
/// File extensions that trigger a rebuild.
const WATCHED_EXTENSIONS: &[&str] = &["rs", "toml", "wgsl", "ftl", "json", "png", "ico", "html"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Run,
    Check,
    Test,
}

/// Entry point of `cargo xtask watch`.
pub fn watch(args: &[String]) -> Result {
    let mode = match args.first().map(String::as_str) {
        None | Some("run") => Mode::Run,
        Some("check" | "clippy") => Mode::Check,
        Some("test") => Mode::Test,
        Some(other) => return Err(format!("unknown watch mode `{other}` (run|check|test)")),
    };

    let mode_name = match mode {
        Mode::Run => "run",
        Mode::Check => "check",
        Mode::Test => "test",
    };
    ui::header(format!("Watching sources ({mode_name}) — Ctrl+C to stop"));

    let mut child: Option<Child> = None;
    let mut last = fingerprint();
    loop {
        // Kill the running app first: on Windows a running .exe cannot be overwritten.
        stop(&mut child);
        let started = Instant::now();
        let ok = match mode {
            Mode::Run => build_app(),
            Mode::Check => {
                util::run(util::cargo().args(["clippy", "--workspace", "--all-targets"]))
            }
            Mode::Test => util::run(util::cargo().args(["test", "--workspace"])),
        };
        let elapsed = format!("{:.1}s", started.elapsed().as_secs_f32());
        match ok {
            Ok(()) => {
                ui::ok(format!("{mode_name} succeeded {}", ui::dim(elapsed)));
                if mode == Mode::Run {
                    child = spawn_app();
                }
            }
            Err(err) => ui::error(format!("{err} {}", ui::dim(elapsed))),
        }
        ui::info(ui::dim("waiting for changes…"));

        // Wait for the next change, then for the burst of writes to settle.
        loop {
            std::thread::sleep(POLL);
            let current = fingerprint();
            if current != last {
                std::thread::sleep(DEBOUNCE);
                last = fingerprint();
                break;
            }
            if let Some(c) = child.as_mut() {
                if let Ok(Some(status)) = c.try_wait() {
                    ui::info(format!("app exited ({status})"));
                    child = None;
                }
            }
        }
        ui::header("Change detected — rebuilding");
    }
}

fn build_app() -> Result {
    util::run(util::cargo().args(["build", "-p", APP_PACKAGE]))
}

fn spawn_app() -> Option<Child> {
    let exe = util::target_dir()
        .join("debug")
        .join(util::exe_name(APP_PACKAGE, &util::host_triple()));
    match std::process::Command::new(&exe).spawn() {
        Ok(child) => {
            ui::info(format!("started {}", util::rel(&exe)));
            Some(child)
        }
        Err(err) => {
            ui::error(format!("cannot start {}: {err}", exe.display()));
            None
        }
    }
}

fn stop(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

/// Hash of (path, size, mtime) of every watched file.
fn fingerprint() -> u64 {
    let root = util::root();
    let mut hasher = DefaultHasher::new();
    for dir in ["crates", "apps", "assets"] {
        visit(&root.join(dir), &mut hasher);
    }
    visit_file(&root.join("Cargo.toml"), &mut hasher);
    hasher.finish()
}

fn visit(dir: &Path, hasher: &mut DefaultHasher) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if path.is_dir() {
            if !matches!(name, "target" | "dist" | "build" | "node_modules")
                && !name.starts_with('.')
            {
                visit(&path, hasher);
            }
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| WATCHED_EXTENSIONS.contains(&ext))
        {
            visit_file(&path, hasher);
        }
    }
}

fn visit_file(path: &Path, hasher: &mut DefaultHasher) {
    if let Ok(meta) = std::fs::metadata(path) {
        path.hash(hasher);
        meta.len().hash(hasher);
        meta.modified()
            .unwrap_or(SystemTime::UNIX_EPOCH)
            .hash(hasher);
    }
}
