//! Synced lyrics via LRCLIB (https://lrclib.net) — a free, key-less,
//! community-maintained lyrics database that serves LRC-timed lyrics.

use std::time::Duration;

use serde::{Deserialize, Serialize};

const GET_URL: &str = "https://lrclib.net/api/get";
const SEARCH_URL: &str = "https://lrclib.net/api/search";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    /// LRC-formatted timed lyrics (`[mm:ss.xx] line`), when available.
    pub synced: Option<String>,
    /// Untimed plain-text lyrics.
    pub plain: Option<String>,
    pub instrumental: bool,
    pub source: String,
}

#[derive(Debug, Deserialize)]
struct LrcLibTrack {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
    instrumental: Option<bool>,
}

pub struct LyricsClient {
    http: reqwest::Client,
}

impl LyricsClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED))
            .user_agent("AetherMusic/1.0 (desktop music player)")
            .timeout(Duration::from_secs(12))
            .connect_timeout(Duration::from_secs(6))
            .build()
            .expect("failed to build lyrics http client");
        Self { http }
    }

    /// Exact lookup first (artist + title + album + duration), then a fuzzy
    /// search fallback so we still find something for loosely tagged tracks.
    pub async fn find(
        &self,
        artist: &str,
        title: &str,
        album: Option<&str>,
        duration: Option<f64>,
    ) -> Result<Option<Lyrics>, String> {
        let mut url = format!(
            "{GET_URL}?artist_name={}&track_name={}",
            urlencoding::encode(artist),
            urlencoding::encode(title)
        );
        if let Some(album) = album.filter(|a| !a.trim().is_empty()) {
            url.push_str(&format!("&album_name={}", urlencoding::encode(album)));
        }
        if let Some(d) = duration.filter(|d| *d > 0.0) {
            url.push_str(&format!("&duration={}", d.round() as i64));
        }

        if let Ok(resp) = self.http.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(track) = resp.json::<LrcLibTrack>().await {
                    if let Some(lyrics) = to_lyrics(track) {
                        return Ok(Some(lyrics));
                    }
                }
            }
        }

        // Fuzzy fallback: search by free text and take the first usable hit.
        let search_url = format!(
            "{SEARCH_URL}?q={}",
            urlencoding::encode(&format!("{artist} {title}"))
        );
        if let Ok(resp) = self.http.get(&search_url).send().await {
            if resp.status().is_success() {
                if let Ok(list) = resp.json::<Vec<LrcLibTrack>>().await {
                    for track in list {
                        if let Some(lyrics) = to_lyrics(track) {
                            return Ok(Some(lyrics));
                        }
                    }
                }
            }
        }

        Ok(None)
    }
}

fn to_lyrics(track: LrcLibTrack) -> Option<Lyrics> {
    let instrumental = track.instrumental.unwrap_or(false);
    let synced = track.synced_lyrics.filter(|s| !s.trim().is_empty());
    let plain = track.plain_lyrics.filter(|s| !s.trim().is_empty());

    if synced.is_none() && plain.is_none() && !instrumental {
        return None;
    }

    Some(Lyrics {
        synced,
        plain,
        instrumental,
        source: "LRCLIB".into(),
    })
}
