//! Core options cache at `<base>/library/cache/cores/<stem>.json`.
//! Freshness is size+mtime; the payload hash is
//! `crc32fast(serde_json::to_vec(&payload))` to catch manual edits
//! (`RETRO_SKIP_CACHE_HASH=1` bypasses it). Status is `"ok"` or
//! `"failed"`.

use retro_core::introspect::{IntrospectCategory, IntrospectOption, IntrospectOutput};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const INTROSPECT_TIMEOUT: Duration = Duration::from_secs(10);

pub const STATUS_OK: &str = "ok";
pub const STATUS_FAILED: &str = "failed";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheFile {
    pub payload: Payload,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payload {
    pub size: u64,
    pub mtime: u64,
    pub status: String,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub api_version: Option<u32>,
    #[serde(default)]
    pub library_name: Option<String>,
    #[serde(default)]
    pub library_version: Option<String>,
    #[serde(default)]
    pub supports_no_game: bool,
    #[serde(default)]
    pub categories: Vec<IntrospectCategory>,
    #[serde(default)]
    pub options: Vec<IntrospectOption>,
}

impl Payload {
    pub fn is_ok(&self) -> bool {
        self.status == STATUS_OK
    }
}

#[derive(Debug, Clone)]
pub enum ScanOutcome {
    Fresh(Payload),
    Updated(Payload),
    Failed(String),
}

pub fn cache_path(cache_dir: &Path, stem: &str) -> PathBuf {
    cache_dir.join(format!("{}.json", stem))
}

pub fn read_cache_file(path: &Path) -> Result<Payload, String> {
    let content = std::fs::read(path).map_err(|e| format!("read: {}", e))?;
    let envelope: CacheFile =
        serde_json::from_slice(&content).map_err(|e| format!("parse: {}", e))?;
    let skip_hash = std::env::var(app_config::env_vars::RETRO_SKIP_CACHE_HASH)
        .ok()
        .as_deref()
        == Some("1");
    if !skip_hash {
        let payload_bytes =
            serde_json::to_vec(&envelope.payload).map_err(|e| format!("re-serialize: {}", e))?;
        let computed = format!("{:08x}", crc32fast::hash(&payload_bytes));
        if computed != envelope.hash {
            return Err(format!(
                "hash mismatch: stored {}, computed {}",
                envelope.hash, computed
            ));
        }
    }
    Ok(envelope.payload)
}

pub fn write_cache_file(path: &Path, payload: &Payload) -> Result<(), String> {
    let payload_bytes =
        serde_json::to_vec(payload).map_err(|e| format!("serialize payload: {}", e))?;
    let hash = format!("{:08x}", crc32fast::hash(&payload_bytes));
    let envelope = CacheFile {
        payload: payload.clone(),
        hash,
    };
    atomic_write_json(path, &envelope).map_err(|e| format!("write: {}", e))
}

pub fn introspect_and_cache(stem: &str, core_path: &Path, cache_dir: &Path) -> ScanOutcome {
    let meta = match std::fs::metadata(core_path) {
        Ok(m) => m,
        Err(e) => return ScanOutcome::Failed(format!("stat core: {}", e)),
    };
    let size = meta.len();
    let mtime = mtime_secs(&meta);
    let cache_file = cache_path(cache_dir, stem);

    if let Ok(payload) = read_cache_file(&cache_file) {
        if payload.size == size && payload.mtime == mtime && payload.is_ok() {
            return ScanOutcome::Fresh(payload);
        }
    }

    match run_subprocess(core_path, "--introspect-core", INTROSPECT_TIMEOUT) {
        Ok(out) => {
            let payload = Payload {
                size,
                mtime,
                status: STATUS_OK.to_string(),
                error: None,
                api_version: Some(out.api_version),
                library_name: Some(out.library_name),
                library_version: Some(out.library_version),
                supports_no_game: out.supports_no_game,
                categories: out.categories,
                options: out.options,
            };
            if let Err(e) = write_cache_file(&cache_file, &payload) {
                return ScanOutcome::Failed(format!("write cache: {}", e));
            }
            ScanOutcome::Updated(payload)
        }
        Err(e) => {
            let payload = Payload {
                size,
                mtime,
                status: STATUS_FAILED.to_string(),
                error: Some(e.clone()),
                api_version: None,
                library_name: None,
                library_version: None,
                supports_no_game: false,
                categories: Vec::new(),
                options: Vec::new(),
            };
            let _ = write_cache_file(&cache_file, &payload);
            ScanOutcome::Failed(e)
        }
    }
}

fn run_subprocess(
    core_path: &Path,
    flag: &str,
    timeout: Duration,
) -> Result<IntrospectOutput, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {}", e))?;
    let mut child = Command::new(exe)
        .arg(flag)
        .arg(core_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn {}: {}", flag, e))?;

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("timeout after {:?}", timeout));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("wait: {}", e));
            }
        }
    };

    let (stdout, stderr) = read_child_output(&mut child);

    if !status.success() {
        let msg = String::from_utf8_lossy(&stderr).trim().to_string();
        return Err(if msg.is_empty() {
            format!("{} exited with {:?}", flag, status.code())
        } else {
            msg
        });
    }

    serde_json::from_slice::<IntrospectOutput>(&stdout)
        .map_err(|e| format!("parse {} output: {}", flag, e))
}

fn read_child_output(child: &mut Child) -> (Vec<u8>, Vec<u8>) {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    if let Some(ref mut s) = child.stdout {
        let _ = s.read_to_end(&mut stdout);
    }
    if let Some(ref mut s) = child.stderr {
        let _ = s.read_to_end(&mut stderr);
    }
    (stdout, stderr)
}

fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let mut tmp_os = path.as_os_str().to_owned();
    tmp_os.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp_os);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_vec_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn mtime_secs(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
