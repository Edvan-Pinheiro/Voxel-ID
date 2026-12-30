//! Terminal output helpers: ANSI colours (auto-detected, `NO_COLOR` aware) and status lines.

use std::fmt::Display;
use std::sync::OnceLock;

static COLOR: OnceLock<bool> = OnceLock::new();

/// Whether ANSI colours are written.
fn enabled() -> bool {
    *COLOR.get_or_init(detect)
}

fn detect() -> bool {
    use std::io::IsTerminal as _;
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    if std::env::var_os("CLICOLOR_FORCE").is_some() || std::env::var_os("GITHUB_ACTIONS").is_some()
    {
        return true;
    }
    std::io::stdout().is_terminal() && enable_virtual_terminal()
}

/// Enables ANSI escape processing on the Windows console (no-op elsewhere).
#[cfg(windows)]
fn enable_virtual_terminal() -> bool {
    type Handle = *mut core::ffi::c_void;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(std_handle: u32) -> Handle;
        fn GetConsoleMode(handle: Handle, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: Handle, mode: u32) -> i32;
    }
    // SAFETY: plain Win32 console calls on the process' own stdout handle; `mode` is a valid
    // out-pointer for the duration of the call.
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0u32;
        if handle.is_null() || GetConsoleMode(handle, &mut mode) == 0 {
            return false;
        }
        mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0
            || SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}

#[cfg(not(windows))]
fn enable_virtual_terminal() -> bool {
    true
}

/// Wraps `text` in the given SGR code when colours are enabled.
pub fn paint(code: &str, text: impl Display) -> String {
    if enabled() {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

/// Bold text.
pub fn bold(text: impl Display) -> String {
    paint("1", text)
}
/// Dimmed text.
pub fn dim(text: impl Display) -> String {
    paint("2", text)
}
/// Red text.
pub fn red(text: impl Display) -> String {
    paint("31", text)
}
/// Green text.
pub fn green(text: impl Display) -> String {
    paint("32", text)
}
/// Yellow text.
pub fn yellow(text: impl Display) -> String {
    paint("33", text)
}
/// Cyan (Voxel-ID accent) text.
pub fn cyan(text: impl Display) -> String {
    paint("36", text)
}

/// Section header: `▶ title`.
pub fn header(title: impl Display) {
    println!("\n{} {}", paint("1;36", "▶"), bold(title));
}
/// Success line.
pub fn ok(msg: impl Display) {
    println!("  {} {msg}", green("✔"));
}
/// Warning / skipped line.
pub fn warn(msg: impl Display) {
    println!("  {} {msg}", yellow("⚠"));
}
/// Error line.
pub fn error(msg: impl Display) {
    println!("  {} {msg}", red("✖"));
}
/// Informational line.
pub fn info(msg: impl Display) {
    println!("  {} {msg}", cyan("•"));
}
/// Indented hint, typically a command the user can run.
pub fn hint(msg: impl Display) {
    println!("      {}", dim(msg));
}
