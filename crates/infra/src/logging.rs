//! The single place tracing is initialized (architecture.md §3).
//!
//! Logs go to stderr and, for crash triage, to `<config root>/logs/` as a
//! daily file (§2.3: panic/log files on disk).

use std::fs::OpenOptions;

use tracing_subscriber::EnvFilter;

/// The directory log files live in; the settings page opens it.
#[must_use]
pub fn log_dir(config_root: &std::path::Path) -> std::path::PathBuf {
    config_root.join("logs")
}

/// Fan-out writer: every record goes to stderr and the log file.
struct Tee {
    file: Option<std::sync::Arc<std::sync::Mutex<std::fs::File>>>,
}

impl std::io::Write for Tee {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Some(file) = &self.file {
            let _ = file.lock().expect("log file").write_all(buf);
        }
        std::io::stderr().write_all(buf)?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        if let Some(file) = &self.file {
            let _ = file.lock().expect("log file").flush();
        }
        std::io::stderr().flush()
    }
}

/// Initialize compact logging to stderr plus a daily file under
/// `<config root>/logs/app-<date>.log`. Level comes from `RUST_LOG`.
pub fn init_tracing(config_root: &std::path::Path) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let file = open_log_file(config_root);
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .compact()
        .with_ansi(false)
        .with_writer(move || Tee {
            file: file.as_ref().map(std::sync::Arc::clone),
        })
        .init();
}

/// Opens `logs/app-<date>.log` for appending; logging still works when the
/// directory cannot be created (stderr only).
fn open_log_file(
    config_root: &std::path::Path,
) -> Option<std::sync::Arc<std::sync::Mutex<std::fs::File>>> {
    let dir = log_dir(config_root);
    std::fs::create_dir_all(&dir).ok()?;
    let date = civil_date_today();
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(format!("app-{date}.log")))
        .ok()
        .map(|file| std::sync::Arc::new(std::sync::Mutex::new(file)))
}

/// Civil date from days since epoch (Howard Hinnant's algorithm).
fn civil_date_today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = secs / 86_400;
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let d = doy - (153 * mp + 2) / 5 + 1;
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[test]
fn log_file_is_created_under_config_root() {
    let dir = std::env::temp_dir().join(format!("ah-logs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let file = open_log_file(&dir);
    assert!(file.is_some(), "log file should open in a writable root");
    assert!(dir.join("logs").is_dir());
    let _ = std::fs::remove_dir_all(&dir);
}
