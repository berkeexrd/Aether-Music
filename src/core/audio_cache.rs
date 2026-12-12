//! LRU disk audio cache (up to 7 GB) compatible with existing Aether cache files.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

pub const DEFAULT_MAX_CACHE_BYTES: u64 = 7 * 1024 * 1024 * 1024; // 7 GB
pub const MIN_CACHE_BYTES: u64 = 256 * 1024 * 1024; // 256 MB
pub const MAX_CACHE_BYTES_CAP: u64 = 7 * 1024 * 1024 * 1024; // 7 GB

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub enabled: bool,
    pub used_bytes: u64,
    pub max_bytes: u64,
    pub track_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheConfigUpdate {
    pub enabled: Option<bool>,
    pub max_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheConfigDisk {
    enabled: bool,
    max_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EntryMeta {
    content_type: String,
    size: u64,
    last_access: f64,
}

struct InnerState {
    enabled: bool,
    max_bytes: u64,
}

pub struct DiskAudioCache {
    dir: PathBuf,
    state: Mutex<InnerState>,
}

fn now_epoch_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn default_cache_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("AETHER_CACHE_DIR") {
        if !override_dir.trim().is_empty() {
            return PathBuf::from(override_dir);
        }
    }
    if let Some(local) = dirs::data_local_dir() {
        return local.join("AetherMusic").join("audio_cache");
    }
    if let Some(cache) = dirs::cache_dir() {
        return cache.join("AetherMusic").join("audio_cache");
    }
    std::env::temp_dir().join("AetherMusic").join("audio_cache")
}

impl DiskAudioCache {
    pub fn new() -> Self {
        let dir = default_cache_dir();
        let _ = fs::create_dir_all(&dir);
        let mut enabled = true;
        let mut max_bytes = DEFAULT_MAX_CACHE_BYTES;

        let cfg_path = dir.join("cache_config.json");
        if let Ok(raw) = fs::read_to_string(&cfg_path) {
            if let Ok(parsed) = serde_json::from_str::<CacheConfigDisk>(&raw) {
                enabled = parsed.enabled;
                max_bytes = parsed.max_bytes.clamp(MIN_CACHE_BYTES, MAX_CACHE_BYTES_CAP);
            }
        }

        Self {
            dir,
            state: Mutex::new(InnerState { enabled, max_bytes }),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn is_enabled(&self) -> bool {
        self.state.lock().enabled
    }

    fn save_config(&self, enabled: bool, max_bytes: u64) {
        let cfg = CacheConfigDisk { enabled, max_bytes };
        if let Ok(text) = serde_json::to_string(&cfg) {
            let _ = fs::write(self.dir.join("cache_config.json"), text);
        }
    }

    fn bin_path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.bin"))
    }

    fn meta_path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.meta.json"))
    }

    pub fn remove(&self, key: &str) {
        let _ = fs::remove_file(self.bin_path(key));
        let _ = fs::remove_file(self.meta_path(key));
    }

    pub fn get(&self, key: &str) -> Option<(PathBuf, String)> {
        if !self.is_enabled() {
            return None;
        }
        let bin = self.bin_path(key);
        let meta_file = self.meta_path(key);
        let size = fs::metadata(&bin).ok()?.len();
        if size == 0 {
            self.remove(key);
            return None;
        }
        let mut content_type = "audio/webm".to_string();
        if let Ok(raw) = fs::read_to_string(&meta_file) {
            if let Ok(mut meta) = serde_json::from_str::<EntryMeta>(&raw) {
                if !meta.content_type.is_empty() {
                    content_type = meta.content_type.clone();
                }
                let lower = content_type.to_ascii_lowercase();
                if lower.contains("webm") || lower.contains("opus") {
                    self.remove(key);
                    return None;
                }
                meta.last_access = now_epoch_secs();
                if let Ok(updated) = serde_json::to_string(&meta) {
                    let _ = fs::write(&meta_file, updated);
                }
            }
        } else {
            // No metadata -> likely legacy WebM cache from earlier version; verify caller or drop
            let lower = content_type.to_ascii_lowercase();
            if lower.contains("webm") {
                self.remove(key);
                return None;
            }
        }
        Some((bin, content_type))
    }

    pub fn put_file(&self, key: &str, tmp_path: &Path, content_type: &str) {
        if !self.is_enabled() {
            let _ = fs::remove_file(tmp_path);
            return;
        }
        let Ok(meta) = fs::metadata(tmp_path) else {
            return;
        };
        let size = meta.len();
        if size == 0 {
            let _ = fs::remove_file(tmp_path);
            return;
        }
        let dest = self.bin_path(key);
        let meta_file = self.meta_path(key);
        if fs::rename(tmp_path, &dest).is_err() {
            if fs::copy(tmp_path, &dest).is_ok() {
                let _ = fs::remove_file(tmp_path);
            } else {
                let _ = fs::remove_file(tmp_path);
                return;
            }
        }
        let entry_meta = EntryMeta {
            content_type: content_type.to_string(),
            size,
            last_access: now_epoch_secs(),
        };
        if let Ok(text) = serde_json::to_string(&entry_meta) {
            let _ = fs::write(&meta_file, text);
        }
        self.evict_if_needed();
    }

    pub fn configure(&self, update: CacheConfigUpdate) -> CacheStats {
        let (enabled, max_bytes) = {
            let mut st = self.state.lock();
            if let Some(en) = update.enabled {
                st.enabled = en;
            }
            if let Some(mb) = update.max_bytes {
                st.max_bytes = mb.clamp(MIN_CACHE_BYTES, MAX_CACHE_BYTES_CAP);
            }
            (st.enabled, st.max_bytes)
        };
        self.save_config(enabled, max_bytes);
        self.evict_if_needed();
        self.stats()
    }

    pub fn evict_if_needed(&self) {
        let max_bytes = self.state.lock().max_bytes;
        let Ok(read_dir) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut entries: Vec<(f64, u64, PathBuf, PathBuf)> = Vec::new();
        let mut total: u64 = 0;

        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("bin") {
                continue;
            }
            let Ok(md) = fs::metadata(&path) else {
                continue;
            };
            let size = md.len();
            let meta_path = path.with_extension("meta.json");
            let mut last_access = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            if let Ok(raw) = fs::read_to_string(&meta_path) {
                if let Ok(parsed) = serde_json::from_str::<EntryMeta>(&raw) {
                    last_access = parsed.last_access;
                }
            }
            total = total.saturating_add(size);
            entries.push((last_access, size, path, meta_path));
        }

        if total <= max_bytes {
            return;
        }
        entries.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, size, bin_path, meta_path) in entries {
            if total <= max_bytes {
                break;
            }
            let _ = fs::remove_file(&bin_path);
            let _ = fs::remove_file(&meta_path);
            total = total.saturating_sub(size);
        }
    }

    pub fn stats(&self) -> CacheStats {
        let (enabled, max_bytes) = {
            let st = self.state.lock();
            (st.enabled, st.max_bytes)
        };
        let mut total: u64 = 0;
        let mut count: usize = 0;
        if let Ok(read_dir) = fs::read_dir(&self.dir) {
            for entry in read_dir.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("bin") {
                    if let Ok(md) = fs::metadata(&path) {
                        total = total.saturating_add(md.len());
                        count += 1;
                    }
                }
            }
        }
        CacheStats {
            enabled,
            used_bytes: total,
            max_bytes,
            track_count: count,
        }
    }

    pub fn clear(&self) -> CacheStats {
        if let Ok(read_dir) = fs::read_dir(&self.dir) {
            for entry in read_dir.flatten() {
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.ends_with(".bin") || name.ends_with(".meta.json") || name.ends_with(".part")
                {
                    let _ = fs::remove_file(path);
                }
            }
        }
        self.stats()
    }
}

/// Parse an HTTP `Range: bytes=start-end` header against a known file size.
pub fn parse_byte_range(range_header: Option<&str>, size: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some(raw) = range_header else {
        return Ok(None);
    };
    let Some(rest) = raw.strip_prefix("bytes=") else {
        return Ok(None);
    };
    let spec = rest.split(',').next().unwrap_or("").trim();
    let Some((s_part, e_part)) = spec.split_once('-') else {
        return Ok(None);
    };
    if size == 0 {
        return Err(());
    }
    let (start, end) = if !s_part.is_empty() {
        let s = s_part.parse::<u64>().map_err(|_| ())?;
        let e = if e_part.is_empty() {
            size - 1
        } else {
            e_part.parse::<u64>().map_err(|_| ())?.min(size - 1)
        };
        (s, e)
    } else if !e_part.is_empty() {
        let suffix = e_part.parse::<u64>().map_err(|_| ())?;
        let s = size.saturating_sub(suffix);
        (s, size - 1)
    } else {
        return Ok(None);
    };

    if start >= size || start > end {
        return Err(());
    }
    Ok(Some((start, end)))
}
