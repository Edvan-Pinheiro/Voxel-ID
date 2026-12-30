//! Crash reporting for native platforms.
//!
//! [`install_panic_hook`] chains a hook in front of the default one that writes a crash report
//! (version, platform, thread, message, location and a forced backtrace) to
//! [`crash_log_dir`]. The default hook still runs afterwards, so the panic is printed to stderr.

use std::io::Write as _;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Installs the crash-log panic hook (idempotent enough for a single call at start-up).
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = format_report(&payload_message(info.payload()), info.location());
        match write_report(&report) {
            Ok(path) => eprintln!(
                "Voxel-ID crashed. Crash report written to {}",
                path.display()
            ),
            Err(err) => eprintln!("Voxel-ID crashed (could not write crash report: {err})"),
        }
        log::error!("{report}");
        default_hook(info);
    }));
}

/// Directory where crash reports are stored for the current platform.
///
/// * Windows: `%LOCALAPPDATA%\Voxel-ID\logs`
/// * macOS / iOS: `~/Library/Logs/Voxel-ID`
/// * Linux / BSD: `$XDG_STATE_HOME/voxel-id/logs` (default `~/.local/state/voxel-id/logs`)
/// * otherwise (Android, unknown): `<temp>/voxel-id/logs`
pub fn crash_log_dir() -> PathBuf {
    let env_dir = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let dir = if cfg!(target_os = "windows") {
        env_dir("LOCALAPPDATA").map(|d| d.join("Voxel-ID").join("logs"))
    } else if cfg!(target_vendor = "apple") {
        env_dir("HOME").map(|d| d.join("Library").join("Logs").join("Voxel-ID"))
    } else if cfg!(target_os = "android") {
        None
    } else {
        env_dir("XDG_STATE_HOME")
            .or_else(|| env_dir("HOME").map(|h| h.join(".local").join("state")))
            .map(|d| d.join("voxel-id").join("logs"))
    };
    dir.unwrap_or_else(|| std::env::temp_dir().join("voxel-id").join("logs"))
}

/// Extracts the panic message from a panic payload.
fn payload_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "<non-string panic payload>".to_owned())
}

/// Builds the human-readable crash report.
fn format_report(message: &str, location: Option<&std::panic::Location<'_>>) -> String {
    let location = location
        .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
        .unwrap_or_else(|| "<unknown>".to_owned());
    let thread = std::thread::current();
    let backtrace = std::backtrace::Backtrace::force_capture();
    format!(
        "Voxel-ID crash report\n\
         =====================\n\
         version : {}\n\
         platform: {} {}\n\
         time    : {} (unix seconds)\n\
         thread  : {}\n\
         location: {location}\n\
         message : {message}\n\n\
         backtrace:\n{backtrace}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        unix_seconds(),
        thread.name().unwrap_or("<unnamed>"),
    )
}

/// Writes `report` to a new `crash-<unix-seconds>.log` file and returns its path.
fn write_report(report: &str) -> std::io::Result<PathBuf> {
    let dir = crash_log_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("crash-{}.log", unix_seconds()));
    let mut file = std::fs::File::create(&path)?;
    file.write_all(report.as_bytes())?;
    Ok(path)
}

fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}
