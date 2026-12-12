//! Native local audio file scanner using `lofty` + `rfd`.

use std::path::{Path, PathBuf};

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use sha2::{Digest, Sha256};

use crate::core::models::Track;

const AUDIO_EXTS: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"];

pub fn pick_audio_files() -> Vec<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Aether Music — Yerel Müzik Dosyaları Seç")
        .add_filter("Audio Files", AUDIO_EXTS)
        .pick_files()
        .unwrap_or_default()
}

pub fn pick_audio_folder() -> Vec<PathBuf> {
    let Some(folder) = rfd::FileDialog::new()
        .set_title("Aether Music — Müzik Klasörü Seç")
        .pick_folder()
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_audio_files(&folder, &mut out);
    out
}

fn collect_audio_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_audio_files(&path, out);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if AUDIO_EXTS.contains(&ext.to_ascii_lowercase().as_str()) {
                out.push(path);
            }
        }
    }
}

pub fn scan_local_file(path: &Path) -> Result<Track, String> {
    let canon = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let path_str = canon.to_string_lossy().to_string();
    let mut hasher = Sha256::new();
    hasher.update(path_str.as_bytes());
    let hash = hex::encode(hasher.finalize());
    let id = format!("local:{}", &hash[..16]);

    let file_stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .to_string();
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase());

    let mut title = file_stem;
    let mut artist = "Local Artist".to_string();
    let mut album = "Local Files".to_string();
    let mut duration = 0.0;
    let mut track_number = None;
    let mut year = None;

    if let Ok(tagged) = Probe::open(&canon).and_then(|p| p.read()) {
        duration = tagged.properties().duration().as_secs_f64();
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title().filter(|s| !s.trim().is_empty()) {
                title = t.to_string();
            }
            if let Some(a) = tag.artist().filter(|s| !s.trim().is_empty()) {
                artist = a.to_string();
            }
            if let Some(al) = tag.album().filter(|s| !s.trim().is_empty()) {
                album = al.to_string();
            }
            track_number = tag.track().map(|n| n as i64);
            year = tag.year().map(|y| y.to_string());
        }
    }

    Ok(Track {
        id,
        title,
        artist,
        album,
        album_id: None,
        artist_id: None,
        duration,
        stream_url: path_str,
        artwork_url: None,
        source: "local".to_string(),
        license: None,
        source_url: None,
        track_number,
        year,
        format: ext,
    })
}
