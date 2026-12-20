use log::{LevelFilter, Log, Metadata, Record};
use serde::Serialize;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
const MAX_BYTES: u64 = 1_048_576;
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiError {
    pub at: String,
    pub message: String,
    pub detail: Option<String>,
    pub count: u32,
}
const UI_ERROR_LIMIT: usize = 40;
const UI_ERROR_DETAIL_MAX: usize = 500;
static UI_ERRORS: once_cell::sync::Lazy<Mutex<Vec<UiError>>> =
    once_cell::sync::Lazy::new(|| Mutex::new(Vec::new()));
pub fn record_ui_error(message: &str, detail: Option<&str>) -> u32 {
    let detail = detail
        .map(|d| d.chars().take(UI_ERROR_DETAIL_MAX).collect::<String>())
        .filter(|d| !d.trim().is_empty());
    let Ok(mut errors) = UI_ERRORS.lock() else {
        return 0;
    };
    if let Some(last) = errors.last_mut() {
        if last.message == message {
            last.at = stamp();
            last.detail = detail;
            last.count += 1;
            return last.count;
        }
    }
    if errors.len() >= UI_ERROR_LIMIT {
        errors.remove(0);
    }
    errors.push(UiError {
        at: stamp(),
        message: message.to_string(),
        detail,
        count: 1,
    });
    1
}
pub fn recent_ui_errors() -> Vec<UiError> {
    UI_ERRORS
        .lock()
        .map(|errors| errors.iter().rev().cloned().collect())
        .unwrap_or_default()
}
pub fn log_path() -> PathBuf {
    super::settings::config_dir().join("twitchless.log")
}
fn rotated_path() -> PathBuf {
    super::settings::config_dir().join("twitchless.log.1")
}
fn open_file() -> Option<File> {
    let dir = super::settings::config_dir();
    let _ = fs::create_dir_all(&dir);
    let path = log_path();
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_BYTES {
            let _ = fs::rename(&path, rotated_path());
        }
    }
    OpenOptions::new().create(true).append(true).open(&path).ok()
}
fn stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string()
}
struct FileLogger {
    level: LevelFilter,
    file: Mutex<Option<File>>,
}
impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= self.level
    }
    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!(
            "{} {:<5} {}: {}\n",
            stamp(),
            record.level(),
            record.target(),
            record.args()
        );
        let _ = std::io::stderr().write_all(line.as_bytes());
        let mut guard = match self.file.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if guard.is_none() {
            *guard = open_file();
        }
        let rotate = {
            let Some(file) = guard.as_mut() else { return };
            if file.write_all(line.as_bytes()).is_err() {
                *guard = None;
                return;
            }
            let _ = file.flush();
            file.metadata().map(|m| m.len() > MAX_BYTES).unwrap_or(false)
        };
        if rotate {
            *guard = None;
            let _ = fs::rename(log_path(), rotated_path());
            *guard = open_file();
        }
    }
    fn flush(&self) {}
}
fn level_from_env() -> LevelFilter {
    let raw = std::env::var("RUST_LOG").unwrap_or_default();
    for token in raw.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        let value = token.split('=').next_back().unwrap_or(token).trim();
        match value.to_ascii_lowercase().as_str() {
            "off" => return LevelFilter::Off,
            "error" => return LevelFilter::Error,
            "warn" => return LevelFilter::Warn,
            "info" => return LevelFilter::Info,
            "debug" => return LevelFilter::Debug,
            "trace" => return LevelFilter::Trace,
            _ => continue,
        }
    }
    LevelFilter::Info
}
pub fn init() {
    let level = level_from_env();
    let logger = FileLogger {
        level,
        file: Mutex::new(open_file()),
    };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(level);
    }
}
pub fn tail(path: &Path, lines: usize) -> String {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return String::new(),
    };
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    all[start..].join("\n")
}
pub fn tail_log(lines: usize) -> String {
    tail(&log_path(), lines)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collapses_repeats_and_keeps_the_newest() {
        let tag = "dedupe-check";
        assert_eq!(record_ui_error(tag, Some("network: 401")), 1);
        assert_eq!(record_ui_error(tag, Some("network: 401")), 2);
        assert_eq!(record_ui_error(tag, Some("network: 401")), 3);
        let errors = recent_ui_errors();
        let mine = errors.iter().find(|e| e.message == tag).expect("recorded");
        assert_eq!(mine.count, 3);
        assert_eq!(mine.detail.as_deref(), Some("network: 401"));
        assert_eq!(errors.iter().filter(|e| e.message == tag).count(), 1);
        let other = "dedupe-check-other";
        assert_eq!(record_ui_error(other, None), 1);
        let errors = recent_ui_errors();
        assert_eq!(errors[0].message, other, "newest first");
        assert_eq!(errors[0].count, 1);
    }
}
