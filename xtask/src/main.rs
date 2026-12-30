//! # Voxel-ID xtask
//!
//! Pure-Rust build orchestrator (no dependencies). Invoke through the cargo alias defined in
//! `.cargo/config.toml`:
//!
//! ```text
//! cargo xtask run [--release] [-- <app args>]   run the desktop editor
//! cargo xtask web [--release] [--open]          serve the web build with hot reload (trunk)
//! cargo xtask watch [run|check|test]            rebuild on every file change
//! cargo xtask check [--no-test]                 fmt --check + clippy -D warnings + tests (+ wasm)
//! cargo xtask test [-- <args>]                  run every test of the workspace
//! cargo xtask fmt                               format the whole workspace
//! cargo xtask dist --target <platform|all>      release packages into dist/<platform>/
//! cargo xtask doctor                            diagnose toolchains / SDKs / tools
//! cargo xtask clean-dist                        delete dist/
//! ```

mod dist;
mod doctor;
mod tasks;
mod ui;
mod util;
mod watch;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        print_help();
        return ExitCode::SUCCESS;
    };

    let result = match command.as_str() {
        "run" => tasks::run(rest),
        "web" | "serve" => tasks::web(rest),
        "watch" => watch::watch(rest),
        "check" | "ci" => tasks::check(rest),
        "test" => tasks::test(rest),
        "fmt" => tasks::fmt(),
        "dist" => dist::dist(rest),
        "doctor" => doctor::doctor(),
        "clean-dist" => tasks::clean_dist(),
        "help" | "-h" | "--help" => {
            print_help();
            Ok(())
        }
        other => Err(format!(
            "unknown command `{other}` — run `cargo xtask help`"
        )),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("\n{} {err}", ui::red(ui::bold("error:")));
            ExitCode::FAILURE
        }
    }
}

fn print_help() {
    println!(
        "{} {} — build orchestrator\n",
        ui::paint("1;36", "Voxel-ID xtask"),
        util::VERSION
    );
    println!("{}", ui::bold("USAGE"));
    println!("    cargo xtask <command> [options]\n");
    println!("{}", ui::bold("COMMANDS"));
    let rows = [
        (
            "run [--release] [-- <args>]",
            "Build and run the desktop editor",
        ),
        (
            "web [--release] [--open]",
            "Serve the web build with live reload (trunk serve)",
        ),
        (
            "watch [run|check|test]",
            "Rebuild on file changes (default: run)",
        ),
        (
            "check [--no-test]",
            "fmt --check, clippy -D warnings, tests, wasm check",
        ),
        ("test [-- <args>]", "Run all workspace tests"),
        ("fmt", "Format the whole workspace"),
        (
            "dist --target <t> [--profile <p>]",
            "Package for windows|linux|macos|web|android|ios|all into dist/",
        ),
        (
            "doctor",
            "Check toolchains, targets, SDKs and tools; print install commands",
        ),
        ("clean-dist", "Remove the dist/ directory"),
    ];
    for (cmd, about) in rows {
        println!("    {:<36} {}", ui::cyan(cmd), about);
    }
    println!(
        "\n{}\n    cargo xtask dist --target all\n    cargo xtask dist --target web --profile release-small",
        ui::bold("EXAMPLES")
    );
}
