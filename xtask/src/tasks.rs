//! Day-to-day development commands: run, web, check, test, fmt, clean-dist.

use std::time::Instant;

use crate::ui;
use crate::util::{self, Result};

/// The application package.
pub const APP_PACKAGE: &str = "voxel-id";

/// `cargo xtask run [--release] [-- <app args>]`
pub fn run(args: &[String]) -> Result {
    let (opts, passthrough) = split_passthrough(args);
    ui::header("Running Voxel-ID (desktop)");
    let mut cmd = util::cargo();
    cmd.args(["run", "-p", APP_PACKAGE]);
    if opts.iter().any(|a| a == "--release" || a == "-r") {
        cmd.arg("--release");
    }
    if !passthrough.is_empty() {
        cmd.arg("--").args(passthrough);
    }
    util::run(&mut cmd)
}

/// `cargo xtask web [--release] [--open]` — `trunk serve` in `apps/voxel-id`.
pub fn web(args: &[String]) -> Result {
    ui::header("Serving Voxel-ID (web) with trunk");
    require_trunk()?;
    let mut cmd = std::process::Command::new("trunk");
    cmd.current_dir(util::root().join("apps").join(APP_PACKAGE))
        .arg("serve");
    for arg in args {
        match arg.as_str() {
            "--release" | "-r" => {
                cmd.arg("--release");
            }
            "--open" => {
                cmd.arg("--open");
            }
            other => return Err(format!("unknown option `{other}` for `web`")),
        }
    }
    ui::info("http://127.0.0.1:8080 — edits to Rust sources rebuild and reload the page");
    util::run(&mut cmd)
}

/// Fails with installation instructions when `trunk` or the wasm target is missing.
pub fn require_trunk() -> Result {
    if util::which("trunk").is_none() {
        return Err(
            "`trunk` is not installed.\n       Install: cargo binstall trunk   \
             (or: cargo install trunk --locked) — or run scripts/setup.(ps1|sh)"
                .to_owned(),
        );
    }
    if !util::has_target("wasm32-unknown-unknown") {
        return Err(
            "the wasm32 target is missing.\n       Install: rustup target add wasm32-unknown-unknown"
                .to_owned(),
        );
    }
    Ok(())
}

/// `cargo xtask check [--no-test]` — what CI runs, with a summary of every step.
pub fn check(args: &[String]) -> Result {
    let run_tests = !args.iter().any(|a| a == "--no-test" || a == "--fast");
    let mut steps: Vec<(&str, Vec<&str>)> = vec![
        ("rustfmt", vec!["fmt", "--all", "--", "--check"]),
        (
            "clippy",
            vec![
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
        ),
    ];
    if run_tests {
        steps.push(("tests", vec!["test", "--workspace"]));
    }
    if util::has_target("wasm32-unknown-unknown") {
        steps.push((
            "wasm check",
            vec![
                "check",
                "-p",
                APP_PACKAGE,
                "--lib",
                "--target",
                "wasm32-unknown-unknown",
            ],
        ));
    }

    let mut results = Vec::new();
    for (name, cargo_args) in &steps {
        ui::header(format!("check: {name}"));
        let started = Instant::now();
        let outcome = util::run(util::cargo().args(cargo_args));
        results.push((*name, outcome.is_ok(), started.elapsed()));
    }

    ui::header("Summary");
    for (name, ok, elapsed) in &results {
        let line = format!(
            "{name:<12} {}",
            ui::dim(format!("{:.1}s", elapsed.as_secs_f32()))
        );
        if *ok {
            ui::ok(line);
        } else {
            ui::error(line);
        }
    }
    if !util::has_target("wasm32-unknown-unknown") {
        ui::warn("wasm check skipped (rustup target add wasm32-unknown-unknown)");
    }
    let failed = results.iter().filter(|(_, ok, _)| !ok).count();
    if failed == 0 {
        Ok(())
    } else {
        Err(format!("{failed} check step(s) failed"))
    }
}

/// `cargo xtask test [-- <args>]`
pub fn test(args: &[String]) -> Result {
    let (_, passthrough) = split_passthrough(args);
    ui::header("Running workspace tests");
    let mut cmd = util::cargo();
    cmd.args(["test", "--workspace"]);
    if !passthrough.is_empty() {
        cmd.arg("--").args(passthrough);
    }
    util::run(&mut cmd)
}

/// `cargo xtask fmt`
pub fn fmt() -> Result {
    ui::header("Formatting workspace");
    util::run(util::cargo().args(["fmt", "--all"]))
}

/// `cargo xtask clean-dist`
pub fn clean_dist() -> Result {
    let dist = util::root().join("dist");
    if dist.exists() {
        std::fs::remove_dir_all(&dist).map_err(|e| format!("cannot remove dist/: {e}"))?;
        ui::ok("removed dist/");
    } else {
        ui::info("dist/ does not exist — nothing to do");
    }
    Ok(())
}

/// Splits `args` at the first `--` into (xtask options, pass-through arguments).
fn split_passthrough(args: &[String]) -> (&[String], &[String]) {
    match args.iter().position(|a| a == "--") {
        Some(i) => (&args[..i], &args[i + 1..]),
        None => (args, &[]),
    }
}
