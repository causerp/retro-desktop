//! In-memory log buffer shared between the logger, stderr reader, and UI.

use log::Level;
use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogSource {
    App,
    Core,
}

impl LogSource {
    pub fn label(&self) -> &'static str {
        match self {
            LogSource::App => "app",
            LogSource::Core => "core",
        }
    }
}

#[derive(Clone)]
pub struct LogEntry {
    pub elapsed: Duration,
    pub level: Level,
    pub source: LogSource,
    pub target: String,
    pub message: String,
}

impl LogEntry {
    pub fn formatted_line(&self) -> String {
        format!(
            "[{:>8.3}s] [{:>5?}] {}:{} {}",
            self.elapsed.as_secs_f64(),
            self.level,
            self.source.label(),
            self.target,
            self.message
        )
    }
}

#[derive(Clone)]
pub struct LogBuffer {
    inner: Arc<Mutex<Inner>>,
    version: Arc<AtomicU64>,
    start: Instant,
}

struct Inner {
    entries: VecDeque<LogEntry>,
    max_entries: usize,
    save_to_disk: AtomicBool,
    disk_path: PathBuf,
    disk_handle: Option<File>,
}

impl LogBuffer {
    pub fn new(max_entries: usize, disk_path: PathBuf) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                entries: VecDeque::with_capacity(max_entries.min(4096)),
                max_entries,
                save_to_disk: AtomicBool::new(false),
                disk_path,
                disk_handle: None,
            })),
            version: Arc::new(AtomicU64::new(0)),
            start: Instant::now(),
        }
    }

    pub fn push_with_source(&self, level: Level, source: LogSource, target: &str, message: &str) {
        let mut inner = self.inner.lock().unwrap();
        let entry = LogEntry {
            elapsed: self.start.elapsed(),
            level,
            source,
            target: target.to_string(),
            message: message.to_string(),
        };

        if inner.save_to_disk.load(Ordering::Relaxed) {
            if inner.disk_handle.is_none() {
                if let Some(parent) = inner.disk_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                inner.disk_handle = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&inner.disk_path)
                    .ok();
            }
            if let Some(f) = &mut inner.disk_handle {
                let _ = writeln!(f, "{}", entry.formatted_line());
            }
        }

        inner.entries.push_back(entry);
        while inner.entries.len() > inner.max_entries {
            inner.entries.pop_front();
        }
        self.version.fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_save_to_disk(&self, enabled: bool) {
        let mut inner = self.inner.lock().unwrap();
        if !enabled {
            inner.disk_handle = None;
        }
        inner.save_to_disk.store(enabled, Ordering::Relaxed);
    }

    pub fn save_to_disk(&self) -> bool {
        self.inner
            .lock()
            .unwrap()
            .save_to_disk
            .load(Ordering::Relaxed)
    }

    pub fn clear(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.entries.clear();
        self.version.fetch_add(1, Ordering::Relaxed);
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Relaxed)
    }

    pub fn snapshot(&self) -> Vec<LogEntry> {
        self.inner.lock().unwrap().entries.iter().cloned().collect()
    }
}

static GLOBAL_LOGS: OnceLock<LogBuffer> = OnceLock::new();

struct BufferLogger;

impl log::Log for BufferLogger {
    fn enabled(&self, _metadata: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if let Some(buf) = GLOBAL_LOGS.get() {
            buf.push_with_source(
                record.level(),
                LogSource::App,
                record.target(),
                &record.args().to_string(),
            );
        }
    }

    fn flush(&self) {}
}

static BUFFER_LOGGER: BufferLogger = BufferLogger;

pub fn install_logger(buffer: LogBuffer, level: log::LevelFilter) {
    if GLOBAL_LOGS.set(buffer).is_err() {
        return;
    }
    let _ = log::set_logger(&BUFFER_LOGGER);
    log::set_max_level(level);
}
