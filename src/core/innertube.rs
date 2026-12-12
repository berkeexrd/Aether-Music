//! Native pure-Rust YouTube Music InnerTube client & audio stream resolver.
//!
//! Replaces Python `ytmusicapi` and `yt-dlp` completely with zero external
//! runtimes, pure `reqwest` + `rustls`, and concurrent async resolution.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use parking_lot::RwLock;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::{Mutex as AsyncMutex, Semaphore};

pub const STREAM_TTL_SECONDS: u64 = 90 * 60;
pub const DATA_TTL_SECONDS: u64 = 10 * 60;

const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const ANDROID_VR_UA: &str = "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";
const IOS_UA: &str = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtSong {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub album_id: Option<String>,
    pub artist_id: Option<String>,
    pub duration: f64,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtAlbumItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: Option<String>,
    pub artwork_url: Option<String>,
    pub year: Option<String>,
    pub track_count: usize,
    pub source: String,
    pub description: Option<String>,
    pub license: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtArtistItem {
    pub id: String,
    pub name: String,
    pub artwork_url: Option<String>,
    pub track_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtGenreItem {
    pub id: String,
    pub name: String,
    pub color: String,
    pub artwork_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeResponse {
    pub quick_picks: Vec<YtSong>,
    pub trending: Vec<YtAlbumItem>,
    pub new_releases: Vec<YtAlbumItem>,
    pub popular: Vec<YtAlbumItem>,
    pub recommended: Vec<YtAlbumItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchAllResponse {
    pub query: String,
    pub tracks: Vec<YtSong>,
    pub albums: Vec<YtAlbumItem>,
    pub artists: Vec<YtArtistItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetailResponse {
    pub album: YtAlbumItem,
    pub tracks: Vec<YtSong>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDetailResponse {
    pub artist: YtArtistItem,
    pub albums: Vec<YtAlbumItem>,
    pub tracks: Vec<YtSong>,
    pub bio: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenrePageResponse {
    pub genre: YtGenreItem,
    pub albums: Vec<YtAlbumItem>,
    pub tracks: Vec<YtSong>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverResponse {
    pub albums: Vec<YtAlbumItem>,
    pub page: usize,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RadioResponse {
    pub playlist_id: String,
    pub seed_video_id: String,
    pub tracks: Vec<YtSong>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendationsResponse {
    pub stations: Vec<YtAlbumItem>,
    pub tracks: Vec<YtSong>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasResponse {
    pub video_id: String,
    pub video_url: Option<String>,
    pub artwork_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    pub video_id: String,
    pub url: String,
    pub expires_in: u64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistImportResponse {
    pub title: String,
    pub description: Option<String>,
    pub source: String,
    pub source_url: String,
    pub total_found: usize,
    pub matched_count: usize,
    pub tracks: Vec<YtSong>,
}

#[derive(Debug, Clone)]
pub struct ResolvedStreamRecord {
    pub info: StreamInfo,
    pub user_agent: String,
    pub expires_at: Instant,
}

pub struct GenreMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub color: &'static str,
    pub color2: &'static str,
    pub query: &'static str,
}

pub const GENRE_CATALOG: &[GenreMeta] = &[
    GenreMeta {
        id: "turkish",
        name: "Türkçe Pop",
        subtitle: "Semicenk, Mabel Matiz, Tarkan",
        color: "#e11d48",
        color2: "#7c3aed",
        query: "Türkçe Pop Hit Şarkılar",
    },
    GenreMeta {
        id: "turkish-rap",
        name: "Türkçe Rap & Trap",
        subtitle: "Blok3, Lvbel C5, Motive, Sagopa",
        color: "#f97316",
        color2: "#dc2626",
        query: "Türkçe Rap Trap Hit",
    },
    GenreMeta {
        id: "arabesk",
        name: "Arabesk & Efkar",
        subtitle: "Müslüm Gürses, Bergen, Ahiyan",
        color: "#a855f7",
        color2: "#3b0764",
        query: "Arabesk Damar Türkçe Şarkılar",
    },
    GenreMeta {
        id: "turkish-rock",
        name: "Türkçe Rock & Indie",
        subtitle: "Duman, Teoman, Pinhani, Mavi Gri",
        color: "#10b981",
        color2: "#0f766e",
        query: "Türkçe Rock Alternatif Indie",
    },
    GenreMeta {
        id: "nostalji",
        name: "90'lar & 2000'ler",
        subtitle: "Sezen Aksu, Hande Yener, Sertab",
        color: "#eab308",
        color2: "#b45309",
        query: "90lar 2000ler Türkçe Pop Klasikleri",
    },
    GenreMeta {
        id: "chill",
        name: "Gece & Rahatlatıcı",
        subtitle: "Lo-Fi, akustik ve sakin tınılar",
        color: "#06b6d4",
        color2: "#1d4ed8",
        query: "Gece Sakin Akustik Lo-Fi Türkçe",
    },
    GenreMeta {
        id: "workout",
        name: "Antrenman & Enerji",
        subtitle: "Yüksek tempo, gym ve koşu",
        color: "#ec4899",
        color2: "#9f1239",
        query: "Workout Gym Phonk High Energy",
    },
    GenreMeta {
        id: "focus",
        name: "Odaklanma",
        subtitle: "Enstrümantal, piyano ve ambient",
        color: "#3b82f6",
        color2: "#1e3a8a",
        query: "Deep Focus Ambient Instrumental",
    },
    GenreMeta {
        id: "pop",
        name: "Global Pop",
        subtitle: "The Weeknd, Dua Lipa, Billie Eilish",
        color: "#8b5cf6",
        color2: "#4f46e5",
        query: "Global Pop Hits",
    },
    GenreMeta {
        id: "hip-hop",
        name: "Global Hip-Hop",
        subtitle: "Travis Scott, Drake, Kendrick Lamar",
        color: "#ef4444",
        color2: "#7f1d1d",
        query: "Hip Hop Rap Classics Hits",
    },
    GenreMeta {
        id: "electronic",
        name: "Elektronik & House",
        subtitle: "Deep House, Melodic Techno, Club",
        color: "#0ea5e9",
        color2: "#0369a1",
        query: "Melodic Techno Deep House Electronic",
    },
    GenreMeta {
        id: "rnb",
        name: "R&B & Soul",
        subtitle: "SZA, Frank Ocean, Giveon",
        color: "#c084fc",
        color2: "#6b21a8",
        query: "R&B Soul Late Night Vibes",
    },
];

pub fn is_valid_video_id(vid: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^[A-Za-z0-9_-]{6,20}$").unwrap());
    re.is_match(vid)
}

pub fn normalize_quality(q: &str) -> &'static str {
    match q.trim().to_ascii_lowercase().as_str() {
        "low" => "low",
        "normal" => "normal",
        "high" => "high",
        _ => "best",
    }
}

pub struct InnerTubeEngine {
    pub http: reqwest::Client,
    visitor_data: RwLock<Option<String>>,
    visitor_lock: AsyncMutex<()>,
    stream_cache: RwLock<HashMap<String, ResolvedStreamRecord>>,
    data_cache: RwLock<HashMap<String, (Instant, Value)>>,
}

impl InnerTubeEngine {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(25))
            .pool_max_idle_per_host(16)
            .tcp_keepalive(Duration::from_secs(30))
            .build()
            .expect("failed to build InnerTube reqwest client");
        Self {
            http,
            visitor_data: RwLock::new(None),
            visitor_lock: AsyncMutex::new(()),
            stream_cache: RwLock::new(HashMap::new()),
            data_cache: RwLock::new(HashMap::new()),
        }
    }

    pub fn cached_stream_count(&self) -> usize {
        let now = Instant::now();
        self.stream_cache
            .read()
            .values()
            .filter(|v| v.expires_at > now)
            .count()
    }

    pub fn get_cached_json<T: for<'de> Deserialize<'de>>(&self, key: &str) -> Option<T> {
        let now = Instant::now();
        let val = {
            let map = self.data_cache.read();
            match map.get(key) {
                Some((exp, v)) if *exp > now => Some(v.clone()),
                _ => None,
            }
        };
        val.and_then(|v| serde_json::from_value(v).ok())
    }

    pub fn put_cached_json<T: Serialize>(&self, key: String, value: &T, ttl_secs: u64) {
        if let Ok(v) = serde_json::to_value(value) {
            let mut map = self.data_cache.write();
            if map.len() > 250 {
                let now = Instant::now();
                map.retain(|_, (exp, _)| *exp > now);
            }
            map.insert(key, (Instant::now() + Duration::from_secs(ttl_secs), v));
        }
    }

    pub async fn ensure_visitor_data(&self) -> Option<String> {
        if let Some(v) = self.visitor_data.read().clone() {
            return Some(v);
        }
        self.refresh_visitor_data().await
    }

    /// Fetch a clean, lightweight `visitorData` token from YouTube Music's InnerTube
    /// `visitor_id` endpoint (48 bytes, free of the 450-byte HTML experiment/PoToken blob
    /// that causes `googlevideo.com` HTTP 403 on `VISIONOS` streams).
    pub async fn refresh_visitor_data(&self) -> Option<String> {
        let _guard = self.visitor_lock.lock().await;
        let payload = json!({
            "context": {
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": "1.20260707.12.00",
                    "hl": "tr",
                    "gl": "TR"
                }
            }
        });

        if let Ok(resp) = self
            .http
            .post("https://music.youtube.com/youtubei/v1/visitor_id?prettyPrint=false")
            .header("Content-Type", "application/json")
            .header("User-Agent", WEB_UA)
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20260707.12.00")
            .json(&payload)
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(v) = val
                        .pointer("/responseContext/visitorData")
                        .and_then(|s| s.as_str())
                        .filter(|s| !s.is_empty())
                    {
                        let tok = v.to_string();
                        *self.visitor_data.write() = Some(tok.clone());
                        return Some(tok);
                    }
                }
            }
        }

        // Fallback to HTML scraping only if visitor_id endpoint is unreachable
        static VISITOR_RE: OnceLock<Regex> = OnceLock::new();
        let re = VISITOR_RE.get_or_init(|| Regex::new(r#""VISITOR_DATA":"([^"]+)""#).unwrap());
        if let Ok(resp) = self
            .http
            .get("https://music.youtube.com/")
            .header("User-Agent", WEB_UA)
            .header("Accept-Language", "en-US,en;q=0.9")
            .send()
            .await
        {
            if let Ok(body) = resp.text().await {
                if let Some(cap) = re.captures(&body) {
                    if let Some(m) = cap.get(1) {
                        let v = m.as_str().to_string();
                        *self.visitor_data.write() = Some(v.clone());
                        return Some(v);
                    }
                }
            }
        }
        None
    }

    async fn post_music(&self, endpoint: &str, mut payload: Value) -> Result<Value, String> {
        let visitor = self.ensure_visitor_data().await;
        let mut client_obj = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20260707.12.00",
            "hl": "tr",
            "gl": "TR"
        });
        if let Some(ref v) = visitor {
            if !v.is_empty() {
                client_obj["visitorData"] = Value::String(v.clone());
            }
        }
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("context".to_string(), json!({ "client": client_obj }));
        }
        let url = format!("https://music.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false");

        let mut last_err = String::new();
        for attempt in 0..3 {
            let mut req = self
                .http
                .post(&url)
                .header("Content-Type", "application/json")
                .header("User-Agent", WEB_UA)
                .header("X-YouTube-Client-Name", "67")
                .header("X-YouTube-Client-Version", "1.20260707.12.00")
                .header("Origin", "https://music.youtube.com")
                .header("Referer", "https://music.youtube.com/");
            if let Some(ref v) = visitor {
                if !v.is_empty() {
                    req = req.header("X-Goog-Visitor-Id", v);
                }
            }

            match req.json(&payload).send().await {
                Ok(resp) => {
                    let status = resp.status();
                    match resp.text().await {
                        Ok(text) if status.is_success() => {
                            return serde_json::from_str::<Value>(&text)
                                .map_err(|e| format!("Invalid InnerTube JSON: {e}"));
                        }
                        Ok(_) => {
                            last_err = format!("InnerTube {endpoint} HTTP {}", status.as_u16());
                        }
                        Err(e) => {
                            last_err = format!("InnerTube read error: {e}");
                        }
                    }
                }
                Err(e) => {
                    last_err = format!("InnerTube network error: {e}");
                }
            }
            if attempt < 2 {
                tokio::time::sleep(Duration::from_millis(200 * (attempt + 1) as u64)).await;
            }
        }
        Err(last_err)
    }

    async fn post_music_browse_continuation(
        &self,
        continuation: &str,
        visitor_override: Option<&str>,
    ) -> Result<Value, String> {
        let visitor = match visitor_override.filter(|s| !s.is_empty()) {
            Some(v) => Some(v.to_string()),
            None => self.ensure_visitor_data().await,
        };
        let mut client_obj = json!({
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20260707.12.00",
            "hl": "tr",
            "gl": "TR"
        });
        if let Some(ref v) = visitor {
            if !v.is_empty() {
                client_obj["visitorData"] = Value::String(v.clone());
            }
        }
        let payload = json!({ "context": { "client": client_obj } });
        let enc = urlencoding::encode(continuation);
        let url = format!(
            "https://music.youtube.com/youtubei/v1/browse?ctoken={enc}&continuation={enc}&type=next&prettyPrint=false"
        );

        let mut req = self
            .http
            .post(&url)
            .header("Content-Type", "application/json")
            .header("User-Agent", WEB_UA)
            .header("X-YouTube-Client-Name", "67")
            .header("X-YouTube-Client-Version", "1.20260707.12.00")
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/");
        if let Some(ref v) = visitor {
            if !v.is_empty() {
                req = req.header("X-Goog-Visitor-Id", v);
            }
        }
        let resp = req
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("InnerTube continuation network error: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("InnerTube continuation HTTP {}", resp.status().as_u16()));
        }
        let text = resp
            .text()
            .await
            .map_err(|e| format!("InnerTube continuation read error: {e}"))?;
        serde_json::from_str::<Value>(&text)
            .map_err(|e| format!("Invalid InnerTube continuation JSON: {e}"))
    }

    pub fn invalidate_home_cache(&self) {
        let mut map = self.data_cache.write();
        map.remove("home");
    }

    // ------------------------------------------------------------- Catalog API

    pub async fn get_home(&self) -> Result<HomeResponse, String> {
        if let Some(cached) = self.get_cached_json::<HomeResponse>("home") {
            return Ok(cached);
        }

        // Authentic YouTube Music feeds (exact parity with official YTM / ytmusicapi):
        // FEmusic_home (+ continuations) + FEmusic_explore + FEmusic_charts.
        // Never use spammy keyword searches like "new music releases 2025 2026"!
        let (home_res, explore_res, charts_res) = tokio::join!(
            self.post_music("browse", json!({ "browseId": "FEmusic_home" })),
            self.post_music("browse", json!({ "browseId": "FEmusic_explore" })),
            self.post_music("browse", json!({ "browseId": "FEmusic_charts" })),
        );

        let mut quick_picks: Vec<YtSong> = Vec::new();
        let mut trending: Vec<YtAlbumItem> = Vec::new();
        let mut new_releases: Vec<YtAlbumItem> = Vec::new();
        let mut popular: Vec<YtAlbumItem> = Vec::new();
        let mut recommended: Vec<YtAlbumItem> = Vec::new();

        // 1. Parse FEmusic_explore: real "Yeni albümler ve single'lar" & "Trend" songs
        if let Ok(explore_json) = explore_res {
            for sec in extract_section_contents(&explore_json) {
                let Some(carousel) = sec.get("musicCarouselShelfRenderer") else {
                    continue;
                };
                let title = carousel
                    .get("header")
                    .and_then(|h| h.get("musicCarouselShelfBasicHeaderRenderer"))
                    .and_then(|h| read_runs_text(h.get("title")))
                    .unwrap_or_default()
                    .to_lowercase();

                // Skip video-only carousels and mood category buttons
                if title.contains("video") || title.contains("ruh hal") || title.contains("mood") {
                    continue;
                }

                let mut albums_here: Vec<YtAlbumItem> = Vec::new();
                if let Some(items) = carousel.get("contents").and_then(|c| c.as_array()) {
                    for entry in items {
                        if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                            match parse_two_row(two_row) {
                                Some(TwoRowParsed::Song(s)) => {
                                    if quick_picks.len() < 16 {
                                        quick_picks.push(s);
                                    }
                                }
                                Some(TwoRowParsed::Album(a)) => albums_here.push(a),
                                None => {}
                            }
                        } else if let Some(mrlir) = entry.get("musicResponsiveListItemRenderer") {
                            if let Some(s) = parse_responsive_track(mrlir, None, None, None) {
                                if quick_picks.len() < 16 {
                                    quick_picks.push(s);
                                }
                            }
                        }
                    }
                }

                if title.contains("yeni") || title.contains("new") || title.contains("single") || title.contains("albüm") {
                    new_releases.extend(albums_here);
                } else if !albums_here.is_empty() {
                    trending.extend(albums_here);
                }
            }
        }

        // 2. Parse FEmusic_charts: official YouTube Music Turkey chart playlists
        if let Ok(charts_json) = charts_res {
            for sec in extract_section_contents(&charts_json) {
                let Some(carousel) = sec.get("musicCarouselShelfRenderer") else {
                    continue;
                };
                if let Some(items) = carousel.get("contents").and_then(|c| c.as_array()) {
                    for entry in items {
                        if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                            if let Some(TwoRowParsed::Album(a)) = parse_two_row(two_row) {
                                trending.push(a);
                            }
                        }
                    }
                }
            }
        }

        // 3. Parse FEmusic_home + up to 2 continuation pages (exact ytmusicapi.get_home(6) parity)
        if let Ok(home_json) = home_res {
            let visitor = home_json
                .pointer("/responseContext/visitorData")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let mut all_home_shelves: Vec<(String, Vec<YtAlbumItem>)> = Vec::new();

            let mut collect_home_sections = |sections: Vec<&Value>| {
                for sec in sections {
                    let Some(carousel) = sec.get("musicCarouselShelfRenderer") else {
                        continue;
                    };
                    let title = carousel
                        .get("header")
                        .and_then(|h| h.get("musicCarouselShelfBasicHeaderRenderer"))
                        .and_then(|h| read_runs_text(h.get("title")))
                        .unwrap_or_default();
                    let lower = title.to_lowercase();
                    if lower.contains("video") {
                        continue;
                    }

                    let mut albums_here: Vec<YtAlbumItem> = Vec::new();
                    if let Some(items) = carousel.get("contents").and_then(|c| c.as_array()) {
                        for entry in items {
                            if let Some(two_row) = entry.get("musicTwoRowItemRenderer") {
                                match parse_two_row(two_row) {
                                    Some(TwoRowParsed::Song(s)) => {
                                        if quick_picks.len() < 18 {
                                            quick_picks.push(s);
                                        }
                                    }
                                    Some(TwoRowParsed::Album(a)) => albums_here.push(a),
                                    None => {}
                                }
                            } else if let Some(mrlir) = entry.get("musicResponsiveListItemRenderer") {
                                if let Some(s) = parse_responsive_track(mrlir, None, None, None) {
                                    if quick_picks.len() < 18 {
                                        quick_picks.push(s);
                                    }
                                }
                            }
                        }
                    }
                    if !albums_here.is_empty() {
                        all_home_shelves.push((lower, albums_here));
                    }
                }
            };

            collect_home_sections(extract_section_contents(&home_json));

            let mut next_cont = extract_continuation_token(&home_json);
            for _ in 0..2 {
                let Some(token) = next_cont.take() else {
                    break;
                };
                if let Ok(cont_json) = self
                    .post_music_browse_continuation(&token, visitor.as_deref())
                    .await
                {
                    collect_home_sections(extract_continuation_sections(&cont_json));
                    next_cont = extract_continuation_token(&cont_json);
                } else {
                    break;
                }
            }

            let mut general_shelf_idx = 0usize;
            for (lower, albums_here) in all_home_shelves {
                if lower.contains("yeni") || lower.contains("new") || lower.contains("release") {
                    new_releases.extend(albums_here);
                } else if lower.contains("trend")
                    || lower.contains("chart")
                    || lower.contains("hit")
                    || lower.contains("öne çıkan")
                    || lower.contains("liste")
                {
                    trending.extend(albums_here);
                } else {
                    if general_shelf_idx % 2 == 0 {
                        popular.extend(albums_here);
                    } else {
                        recommended.extend(albums_here);
                    }
                    general_shelf_idx += 1;
                }
            }
        }

        // Cross-shelf dedupe so Trending / Popular / Recommended each stay fresh & distinct
        dedup_songs(&mut quick_picks, 14);
        dedup_albums(&mut new_releases, 16);
        dedup_albums(&mut trending, 16);

        let mut seen_across: HashSet<String> = trending.iter().map(|a| a.id.clone()).collect();
        popular.retain(|a| seen_across.insert(a.id.clone()));
        dedup_albums(&mut popular, 16);

        recommended.retain(|a| seen_across.insert(a.id.clone()));
        dedup_albums(&mut recommended, 16);

        if popular.is_empty() {
            popular = trending.iter().skip(3).take(12).cloned().collect();
        }
        if recommended.is_empty() {
            recommended = new_releases.iter().skip(4).take(12).cloned().collect();
        }

        let resp = HomeResponse {
            quick_picks,
            trending,
            new_releases,
            popular,
            recommended,
        };
        if !resp.quick_picks.is_empty() || !resp.new_releases.is_empty() || !resp.trending.is_empty() {
            self.put_cached_json("home".to_string(), &resp, DATA_TTL_SECONDS);
        }
        Ok(resp)
    }

    pub async fn search_songs(&self, query: &str, limit: usize) -> Result<Vec<YtSong>, String> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let cache_key = format!("search_songs:{}:{limit}", q.to_ascii_lowercase());
        if let Some(hit) = self.get_cached_json::<Vec<YtSong>>(&cache_key) {
            return Ok(hit);
        }

        let json_res = self
            .post_music(
                "search",
                json!({
                    "query": q,
                    "params": "EgWKAQIIAWoKEAoQAxAEEAkQBQ%3D%3D"
                }),
            )
            .await?;

        let mut tracks: Vec<YtSong> = extract_search_items(&json_res)
            .into_iter()
            .filter_map(|item| parse_responsive_track(item, None, None, None))
            .collect();

        if tracks.is_empty() {
            // Unfiltered fallback so obscure or exact queries still return playable items.
            if let Ok(raw) = self.post_music("search", json!({ "query": q })).await {
                tracks = extract_search_items(&raw)
                    .into_iter()
                    .filter_map(|item| parse_responsive_track(item, None, None, None))
                    .collect();
            }
        }

        dedup_songs(&mut tracks, limit);
        self.put_cached_json(cache_key, &tracks, DATA_TTL_SECONDS);
        Ok(tracks)
    }

    pub async fn search_albums(&self, query: &str, limit: usize) -> Result<Vec<YtAlbumItem>, String> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let cache_key = format!("search_albums:{}:{limit}", q.to_ascii_lowercase());
        if let Some(hit) = self.get_cached_json::<Vec<YtAlbumItem>>(&cache_key) {
            return Ok(hit);
        }

        let json_res = self
            .post_music(
                "search",
                json!({
                    "query": q,
                    "params": "EgWKAQIYAWoKEAoQAxAEEAkQBQ%3D%3D"
                }),
            )
            .await?;

        let mut albums: Vec<YtAlbumItem> = extract_search_items(&json_res)
            .into_iter()
            .filter_map(parse_responsive_album)
            .collect();

        if albums.len() < 4 {
            if let Ok(pl_json) = self
                .post_music(
                    "search",
                    json!({
                        "query": q,
                        "params": "EgeKAQQoAEABagwQDhAKEAMQBRAJEAQ%3D"
                    }),
                )
                .await
            {
                albums.extend(
                    extract_search_items(&pl_json)
                        .into_iter()
                        .filter_map(parse_responsive_album),
                );
            }
        }

        dedup_albums(&mut albums, limit);
        self.put_cached_json(cache_key, &albums, DATA_TTL_SECONDS);
        Ok(albums)
    }

    pub async fn search_artists(&self, query: &str, limit: usize) -> Result<Vec<YtArtistItem>, String> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let cache_key = format!("search_artists:{}:{limit}", q.to_ascii_lowercase());
        if let Some(hit) = self.get_cached_json::<Vec<YtArtistItem>>(&cache_key) {
            return Ok(hit);
        }

        let json_res = self
            .post_music(
                "search",
                json!({
                    "query": q,
                    "params": "EgWKAQIgAWoKEAoQAxAEEAkQBQ%3D%3D"
                }),
            )
            .await?;

        let mut artists: Vec<YtArtistItem> = extract_search_items(&json_res)
            .into_iter()
            .filter_map(parse_responsive_artist)
            .collect();
        dedup_artists(&mut artists, limit);
        self.put_cached_json(cache_key, &artists, DATA_TTL_SECONDS);
        Ok(artists)
    }

    pub async fn search_all(&self, query: &str, limit: usize) -> Result<SearchAllResponse, String> {
        let q = query.trim().to_string();
        if q.is_empty() {
            return Ok(SearchAllResponse {
                query: q,
                tracks: vec![],
                albums: vec![],
                artists: vec![],
            });
        }
        let (songs, albums, artists) = tokio::join!(
            self.search_songs(&q, limit),
            self.search_albums(&q, 12),
            self.search_artists(&q, 8),
        );
        Ok(SearchAllResponse {
            query: q,
            tracks: songs.unwrap_or_default(),
            albums: albums.unwrap_or_default(),
            artists: artists.unwrap_or_default(),
        })
    }

    pub async fn get_album_detail(&self, raw_id: &str) -> Result<AlbumDetailResponse, String> {
        let id = raw_id.trim();
        if id.is_empty() {
            return Err("Invalid album id".to_string());
        }
        let cache_key = format!("album:{id}");
        if let Some(hit) = self.get_cached_json::<AlbumDetailResponse>(&cache_key) {
            return Ok(hit);
        }

        if let Some(seed) = id.strip_prefix("RDAMVM") {
            if !seed.is_empty() {
                let radio = self.get_radio_tracks(seed, 30).await?;
                let first = radio.tracks.first();
                let resp = AlbumDetailResponse {
                    album: YtAlbumItem {
                        id: id.to_string(),
                        title: first
                            .map(|f| format!("{} Radio", f.title))
                            .unwrap_or_else(|| "Song Radio".to_string()),
                        artist: first
                            .map(|f| f.artist.clone())
                            .unwrap_or_else(|| "Aether Radio".to_string()),
                        artist_id: first.and_then(|f| f.artist_id.clone()),
                        artwork_url: first.and_then(|f| f.thumbnail.clone()),
                        year: None,
                        track_count: radio.tracks.len(),
                        source: "youtube".to_string(),
                        description: Some("Continuous personalized mix".to_string()),
                        license: None,
                    },
                    tracks: radio.tracks,
                };
                self.put_cached_json(cache_key, &resp, DATA_TTL_SECONDS);
                return Ok(resp);
            }
        }

        let browse_id = if id.starts_with("PL")
            || id.starts_with("RDCLAK")
            || id.starts_with("OLAK")
            || id.starts_with("UU")
            || id.starts_with("LL")
            || id.starts_with("FL")
        {
            format!("VL{id}")
        } else {
            id.to_string()
        };

        let root = match self
            .post_music("browse", json!({ "browseId": browse_id }))
            .await
        {
            Ok(v) => v,
            Err(_) if browse_id != id => {
                self.post_music("browse", json!({ "browseId": id })).await?
            }
            Err(e) => return Err(e),
        };

        let (hdr_title, hdr_sub, hdr_thumb, hdr_desc) = extract_browse_header(&root);
        let title = hdr_title.unwrap_or_else(|| "Playlist".to_string());
        let artist = hdr_sub.unwrap_or_else(|| "YouTube Music".to_string());
        let mut tracks: Vec<YtSong> = Vec::new();

        for sec in extract_section_contents(&root) {
            let shelf = sec
                .get("musicShelfRenderer")
                .or_else(|| sec.get("musicPlaylistShelfRenderer"));
            if let Some(arr) = shelf.and_then(|s| s.get("contents")).and_then(|c| c.as_array()) {
                for entry in arr {
                    if let Some(mrlir) = entry.get("musicResponsiveListItemRenderer") {
                        if let Some(song) = parse_responsive_track(
                            mrlir,
                            Some(&title),
                            Some(id),
                            hdr_thumb.as_deref(),
                        ) {
                            tracks.push(song);
                        }
                    }
                }
            }
        }

        dedup_songs(&mut tracks, 200);
        let artwork = hdr_thumb.or_else(|| tracks.first().and_then(|t| t.thumbnail.clone()));

        let resp = AlbumDetailResponse {
            album: YtAlbumItem {
                id: id.to_string(),
                title,
                artist,
                artist_id: tracks.first().and_then(|t| t.artist_id.clone()),
                artwork_url: artwork,
                year: None,
                track_count: tracks.len(),
                source: "youtube".to_string(),
                description: hdr_desc,
                license: None,
            },
            tracks,
        };
        if !resp.tracks.is_empty() {
            self.put_cached_json(cache_key, &resp, DATA_TTL_SECONDS);
        }
        Ok(resp)
    }

    pub async fn get_artist_detail(&self, channel_id: &str) -> Result<ArtistDetailResponse, String> {
        let cid = channel_id.trim();
        if cid.is_empty() {
            return Err("Invalid artist id".to_string());
        }
        let cache_key = format!("artist:{cid}");
        if let Some(hit) = self.get_cached_json::<ArtistDetailResponse>(&cache_key) {
            return Ok(hit);
        }

        let root = self
            .post_music("browse", json!({ "browseId": cid }))
            .await?;

        let header = root
            .get("header")
            .and_then(|h| {
                h.get("musicImmersiveHeaderRenderer")
                    .or_else(|| h.get("musicVisualHeaderRenderer"))
                    .or_else(|| h.get("musicHeaderRenderer"))
            });

        let name = header
            .and_then(|h| read_runs_text(h.get("title")))
            .unwrap_or_else(|| "Artist".to_string());
        let bio = header.and_then(|h| read_runs_text(h.get("description")));
        let art = header
            .and_then(|h| {
                h.get("thumbnail")
                    .and_then(|t| t.get("musicThumbnailRenderer"))
                    .and_then(|t| t.get("thumbnail"))
            })
            .and_then(pick_best_thumbnail);

        let mut tracks: Vec<YtSong> = Vec::new();
        let mut albums: Vec<YtAlbumItem> = Vec::new();

        for sec in extract_section_contents(&root) {
            if let Some(arr) = sec
                .get("musicShelfRenderer")
                .and_then(|s| s.get("contents"))
                .and_then(|c| c.as_array())
            {
                for entry in arr {
                    if let Some(mrlir) = entry.get("musicResponsiveListItemRenderer") {
                        if let Some(s) = parse_responsive_track(mrlir, None, None, art.as_deref()) {
                            tracks.push(s);
                        }
                    }
                }
            }
            if let Some(arr) = sec
                .get("musicCarouselShelfRenderer")
                .and_then(|s| s.get("contents"))
                .and_then(|c| c.as_array())
            {
                for entry in arr {
                    if let Some(two) = entry.get("musicTwoRowItemRenderer") {
                        match parse_two_row(two) {
                            Some(TwoRowParsed::Album(a)) => albums.push(a),
                            Some(TwoRowParsed::Song(s)) => tracks.push(s),
                            None => {}
                        }
                    }
                }
            }
        }

        dedup_songs(&mut tracks, 30);
        dedup_albums(&mut albums, 24);

        let resp = ArtistDetailResponse {
            artist: YtArtistItem {
                id: cid.to_string(),
                name,
                artwork_url: art.or_else(|| tracks.first().and_then(|t| t.thumbnail.clone())),
                track_count: tracks.len(),
            },
            albums,
            tracks,
            bio,
        };
        self.put_cached_json(cache_key, &resp, DATA_TTL_SECONDS);
        Ok(resp)
    }

    pub async fn get_genre_page(&self, genre_id: &str) -> Result<GenrePageResponse, String> {
        let meta = GENRE_CATALOG
            .iter()
            .find(|g| g.id == genre_id)
            .ok_or_else(|| format!("Unknown genre: {genre_id}"))?;

        let cache_key = format!("genre:{}", meta.id);
        if let Some(hit) = self.get_cached_json::<GenrePageResponse>(&cache_key) {
            return Ok(hit);
        }

        let (albums_res, songs_res) = tokio::join!(
            self.search_albums(meta.query, 18),
            self.search_songs(meta.query, 24),
        );
        let albums = albums_res.unwrap_or_default();
        let tracks = songs_res.unwrap_or_default();
        let art = albums
            .first()
            .and_then(|a| a.artwork_url.clone())
            .or_else(|| tracks.first().and_then(|t| t.thumbnail.clone()));

        let resp = GenrePageResponse {
            genre: YtGenreItem {
                id: meta.id.to_string(),
                name: meta.name.to_string(),
                color: meta.color.to_string(),
                artwork_url: art,
            },
            albums,
            tracks,
        };
        self.put_cached_json(cache_key, &resp, DATA_TTL_SECONDS);
        Ok(resp)
    }

    pub async fn get_discover(
        &self,
        genre: Option<&str>,
        sort: Option<&str>,
        page: usize,
    ) -> Result<DiscoverResponse, String> {
        let page = page.max(1);
        let cache_key = format!("discover:{}:{}:{page}", genre.unwrap_or("all"), sort.unwrap_or("popular"));
        if let Some(hit) = self.get_cached_json::<DiscoverResponse>(&cache_key) {
            return Ok(hit);
        }

        let mut albums = if let Some(gid) = genre {
            let query = GENRE_CATALOG
                .iter()
                .find(|g| g.id == gid)
                .map(|g| g.query)
                .unwrap_or("turkish music");
            self.search_albums(query, 36).await.unwrap_or_default()
        } else {
            // Pull genuine YouTube Music Explore/Home albums & curated playlists instead of spammy searches
            let home = self.get_home().await.unwrap_or(HomeResponse {
                quick_picks: Vec::new(),
                trending: Vec::new(),
                new_releases: Vec::new(),
                popular: Vec::new(),
                recommended: Vec::new(),
            });
            let mut combined = Vec::new();
            if sort == Some("newest") {
                combined.extend(home.new_releases);
                combined.extend(home.trending);
                combined.extend(home.popular);
                combined.extend(home.recommended);
            } else {
                combined.extend(home.trending);
                combined.extend(home.popular);
                combined.extend(home.recommended);
                combined.extend(home.new_releases);
            }
            dedup_albums(&mut combined, 48);
            combined
        };
        if sort == Some("title") {
            albums.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        } else if sort == Some("newest") && genre.is_some() {
            albums.sort_by(|a, b| b.year.cmp(&a.year));
        }

        let per_page = 18;
        let start = (page - 1) * per_page;
        let has_more = albums.len() > start + per_page;
        let slice = if start < albums.len() {
            albums[start..(start + per_page).min(albums.len())].to_vec()
        } else {
            Vec::new()
        };

        let resp = DiscoverResponse {
            albums: slice,
            page,
            has_more,
        };
        self.put_cached_json(cache_key, &resp, DATA_TTL_SECONDS);
        Ok(resp)
    }

    pub async fn get_radio_tracks(&self, video_id: &str, limit: usize) -> Result<RadioResponse, String> {
        let vid = video_id.trim();
        if !is_valid_video_id(vid) {
            return Err("Invalid video id".to_string());
        }
        let cache_key = format!("radio:{vid}:{limit}");
        if let Some(hit) = self.get_cached_json::<RadioResponse>(&cache_key) {
            return Ok(hit);
        }

        let playlist_id = format!("RDAMVM{vid}");
        let root = self
            .post_music(
                "next",
                json!({
                    "videoId": vid,
                    "playlistId": playlist_id,
                    "isAudioOnly": true
                }),
            )
            .await?;

        let contents = root
            .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs/0/tabRenderer/content/musicQueueRenderer/content/playlistPanelRenderer/contents")
            .and_then(|c| c.as_array());

        let mut tracks: Vec<YtSong> = Vec::new();
        if let Some(arr) = contents {
            for entry in arr {
                let Some(item) = entry.get("playlistPanelVideoRenderer") else {
                    continue;
                };
                let Some(v) = item.get("videoId").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let title = read_runs_text(item.get("title")).unwrap_or_else(|| "Track".to_string());
                let first_run = item
                    .get("longBylineText")
                    .and_then(|b| b.get("runs"))
                    .and_then(|r| r.as_array())
                    .and_then(|a| a.first());
                let artist = first_run
                    .and_then(|r| r.get("text"))
                    .and_then(|t| t.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .or_else(|| read_runs_text(item.get("shortBylineText")))
                    .unwrap_or_else(|| "Artist".to_string());
                let artist_id = first_run
                    .and_then(|r| r.pointer("/navigationEndpoint/browseEndpoint/browseId"))
                    .and_then(|s| s.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string());
                let dur = read_runs_text(item.get("lengthText"))
                    .map(|s| parse_duration_sec(&s))
                    .unwrap_or(0.0);
                let thumb = item.get("thumbnail").and_then(pick_best_thumbnail);
                tracks.push(YtSong {
                    video_id: v.to_string(),
                    title,
                    artist,
                    album: None,
                    album_id: None,
                    artist_id,
                    duration: dur,
                    thumbnail: thumb,
                });
                if tracks.len() >= limit {
                    break;
                }
            }
        }

        dedup_songs(&mut tracks, limit);
        let resp = RadioResponse {
            playlist_id,
            seed_video_id: vid.to_string(),
            tracks,
        };
        if !resp.tracks.is_empty() {
            self.put_cached_json(cache_key, &resp, DATA_TTL_SECONDS);
        }
        Ok(resp)
    }

    pub async fn get_recommendations(&self, seeds: Vec<String>) -> Result<RecommendationsResponse, String> {
        let clean: Vec<String> = seeds
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| is_valid_video_id(s))
            .take(3)
            .collect();

        let cache_key = format!("recs:{}", clean.join(","));
        if let Some(hit) = self.get_cached_json::<RecommendationsResponse>(&cache_key) {
            return Ok(hit);
        }

        let mut stations: Vec<YtAlbumItem> = Vec::new();
        let mut tracks: Vec<YtSong> = Vec::new();

        for seed in &clean {
            if let Ok(radio) = self.get_radio_tracks(seed, 16).await {
                if let Some(first) = radio.tracks.first() {
                    stations.push(YtAlbumItem {
                        id: format!("RDAMVM{seed}"),
                        title: format!("{} Radio", first.title),
                        artist: first.artist.clone(),
                        artist_id: first.artist_id.clone(),
                        artwork_url: first.thumbnail.clone(),
                        year: None,
                        track_count: radio.tracks.len(),
                        source: "youtube".to_string(),
                        description: Some("Personalized radio station".to_string()),
                        license: None,
                    });
                }
                for t in radio.tracks {
                    if t.video_id != *seed {
                        tracks.push(t);
                    }
                }
            }
        }

        if tracks.is_empty() {
            if let Ok(hits) = self.search_songs("top hits popular songs", 16).await {
                tracks = hits;
            }
        }
        dedup_songs(&mut tracks, 24);
        dedup_albums(&mut stations, 10);

        let resp = RecommendationsResponse { stations, tracks };
        self.put_cached_json(cache_key, &resp, DATA_TTL_SECONDS);
        Ok(resp)
    }

    // --------------------------------------------------- Stream & Canvas API

    pub fn invalidate_stream(&self, video_id: &str, quality: &str) {
        let q = normalize_quality(quality);
        let key = if q == "best" {
            video_id.to_string()
        } else {
            format!("{video_id}:{q}")
        };
        self.stream_cache.write().remove(&key);
    }

    pub async fn resolve_stream(
        &self,
        video_id: &str,
        quality: &str,
        refresh: bool,
    ) -> Result<ResolvedStreamRecord, String> {
        let vid = video_id.trim();
        if !is_valid_video_id(vid) {
            return Err("Invalid video id".to_string());
        }
        let q = normalize_quality(quality);
        let cache_key = if q == "best" {
            vid.to_string()
        } else {
            format!("{vid}:{q}")
        };

        if !refresh {
            let now = Instant::now();
            if let Some(hit) = self.stream_cache.read().get(&cache_key).cloned() {
                if hit.expires_at > now {
                    return Ok(hit);
                }
            }
        }

        let visitor = self.ensure_visitor_data().await;
        let clients = [PlayerClientKind::VisionOs, PlayerClientKind::AndroidVr, PlayerClientKind::Ios];

        let mut errs: Vec<String> = Vec::new();
        for kind in clients {
            match self.resolve_player_client(vid, q, visitor.as_deref(), kind).await {
                Ok(record) => {
                    let mut map = self.stream_cache.write();
                    if map.len() > 500 {
                        let now = Instant::now();
                        map.retain(|_, v| v.expires_at > now);
                    }
                    map.insert(cache_key, record.clone());
                    return Ok(record);
                }
                Err(e) => {
                    errs.push(e);
                }
            }
        }

        Err(errs.join(" | "))
    }

    /// Resolve and download full decodable audio bytes with resilient multi-client +
    /// non-ranged fallback so a `googlevideo.com` chunk 403 on one InnerTube client
    /// seamlessly switches to direct GET or the next client (`AndroidVr` -> `Ios` -> `VisionOs`).
    pub async fn resolve_and_download_audio(
        &self,
        video_id: &str,
        quality: &str,
        force_refresh: bool,
    ) -> Result<(ResolvedStreamRecord, Vec<u8>, String), String> {
        let vid = video_id.trim();
        if !is_valid_video_id(vid) {
            return Err("Geçersiz şarkı kimliği".to_string());
        }
        let q = normalize_quality(quality);
        let cache_key = if q == "best" {
            vid.to_string()
        } else {
            format!("{vid}:{q}")
        };

        // 1. Try cached resolved stream first (unless forced refresh)
        if !force_refresh {
            let now = Instant::now();
            let cached = self
                .stream_cache
                .read()
                .get(&cache_key)
                .filter(|r| r.expires_at > now)
                .cloned();
            if let Some(record) = cached {
                if let Ok((bytes, ctype)) = self
                    .download_with_direct_fallback(&record.info.url, &record.user_agent)
                    .await
                {
                    if !bytes.is_empty() {
                        return Ok((record, bytes, ctype));
                    }
                }
                self.stream_cache.write().remove(&cache_key);
            }
        }

        // 2. Try every InnerTube player client in order; if VISIONOS returns 403 (e.g. stale visitorData),
        // mint a fresh 48-byte visitorData from music.youtube.com/youtubei/v1/visitor_id and retry once!
        let mut visitor = self.ensure_visitor_data().await;
        let clients = [
            PlayerClientKind::VisionOs,
            PlayerClientKind::AndroidVr,
            PlayerClientKind::Ios,
        ];
        let mut last_err = String::from("Ses akışı bulunamadı");

        for pass in 0..2 {
            let pass_clients: &[PlayerClientKind] = if pass == 0 {
                &clients
            } else {
                // On retry pass, refresh visitorData and try VisionOs fresh
                visitor = self.refresh_visitor_data().await;
                &[PlayerClientKind::VisionOs]
            };

            for &kind in pass_clients {
                let record = match self
                    .resolve_player_client(vid, q, visitor.as_deref(), kind)
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        last_err = e;
                        continue;
                    }
                };

                match self
                    .download_with_direct_fallback(&record.info.url, &record.user_agent)
                    .await
                {
                    Ok((bytes, ctype)) if !bytes.is_empty() => {
                        let mut map = self.stream_cache.write();
                        if map.len() > 500 {
                            let now = Instant::now();
                            map.retain(|_, v| v.expires_at > now);
                        }
                        map.insert(cache_key, record.clone());
                        return Ok((record, bytes, ctype));
                    }
                    Ok(_) => {
                        last_err = "Boş ses akışı döndü".to_string();
                    }
                    Err(e) => {
                        last_err = e;
                    }
                }
            }
        }

        Err(last_err)
    }

    async fn download_with_direct_fallback(
        &self,
        url: &str,
        user_agent: &str,
    ) -> Result<(Vec<u8>, String), String> {
        // First try Chromium-style single open-ended stream (`Range: bytes=0-` + `Accept-Encoding: identity`),
        // which avoids YouTube's chunk-1+ 403 anti-bot rejection on `googlevideo.com`.
        // Fall back to 1 MiB chunked range fetching if the single-stream connection fails or stalls.
        match self.download_audio_bytes_open_range(url, user_agent).await {
            Ok((bytes, ctype)) if !bytes.is_empty() => Ok((bytes, ctype)),
            Ok(_) | Err(_) => self.download_audio_bytes(url, user_agent).await,
        }
    }

    async fn download_audio_bytes_open_range(
        &self,
        url: &str,
        user_agent: &str,
    ) -> Result<(Vec<u8>, String), String> {
        let resp = self
            .http
            .get(url)
            .header(reqwest::header::USER_AGENT, user_agent)
            .header(reqwest::header::ACCEPT, "*/*")
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .header(reqwest::header::RANGE, "bytes=0-")
            .send()
            .await
            .map_err(|e| format!("Stream GET failed: {e}"))?;
        if !resp.status().is_success() && resp.status().as_u16() != 206 {
            return Err(format!("HTTP {}", resp.status().as_u16()));
        }
        let ctype = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("audio/mp4")
            .to_string();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Stream read failed: {e}"))?;
        Ok((bytes.to_vec(), ctype))
    }

    /// Download a `googlevideo.com` audio stream at full wire speed using 1 MiB
    /// `Range: bytes=...` chunks (avoids YouTube's un-ranged 1x throttle).
    pub async fn download_audio_bytes(&self, url: &str, user_agent: &str) -> Result<(Vec<u8>, String), String> {
        const CHUNK: u64 = 1024 * 1024; // 1 MiB
        let first = self
            .http
            .get(url)
            .header(reqwest::header::USER_AGENT, user_agent)
            .header(reqwest::header::ACCEPT, "*/*")
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .header(reqwest::header::RANGE, format!("bytes=0-{}", CHUNK - 1))
            .send()
            .await
            .map_err(|e| format!("Audio chunk 0 failed: {e}"))?;

        if !first.status().is_success() && first.status().as_u16() != 206 {
            return Err(format!("HTTP {}", first.status().as_u16()));
        }
        let ctype = first
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("audio/mp4")
            .to_string();

        let total_size = first
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.rsplit('/').next())
            .and_then(|n| n.parse::<u64>().ok());

        let first_bytes = first
            .bytes()
            .await
            .map_err(|e| format!("Audio chunk 0 read failed: {e}"))?;

        let Some(total) = total_size else {
            return Ok((first_bytes.to_vec(), ctype));
        };
        if first_bytes.len() as u64 >= total {
            return Ok((first_bytes.to_vec(), ctype));
        }

        let mut out = Vec::with_capacity(total as usize);
        out.extend_from_slice(&first_bytes);
        let mut offset = first_bytes.len() as u64;

        while offset < total {
            let end = (offset + CHUNK - 1).min(total - 1);
            let resp = self
                .http
                .get(url)
                .header(reqwest::header::USER_AGENT, user_agent)
                .header(reqwest::header::ACCEPT, "*/*")
                .header(reqwest::header::ACCEPT_ENCODING, "identity")
                .header(reqwest::header::RANGE, format!("bytes={offset}-{end}"))
                .send()
                .await
                .map_err(|e| format!("Audio chunk @{offset} failed: {e}"))?;
            if !resp.status().is_success() && resp.status().as_u16() != 206 {
                return Err(format!("Chunk HTTP {}", resp.status().as_u16()));
            }
            let chunk = resp
                .bytes()
                .await
                .map_err(|e| format!("Audio chunk @{offset} read failed: {e}"))?;
            if chunk.is_empty() {
                break;
            }
            out.extend_from_slice(&chunk);
            offset += chunk.len() as u64;
        }

        Ok((out, ctype))
    }

    pub async fn extract_canvas(&self, video_id: &str) -> CanvasResponse {
        let vid = video_id.trim();
        let fallback = CanvasResponse {
            video_id: vid.to_string(),
            video_url: None,
            artwork_url: Some(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg")),
        };
        if !is_valid_video_id(vid) {
            return fallback;
        }
        let cache_key = format!("canvas:{vid}");
        if let Some(hit) = self.get_cached_json::<CanvasResponse>(&cache_key) {
            return hit;
        }

        let visitor = self.ensure_visitor_data().await;
        let resp = match self
            .fetch_player_json(vid, visitor.as_deref(), PlayerClientKind::VisionOs)
            .await
        {
            Ok(root) => {
                let mut vurl: Option<String> = None;
                let mut best_height: u64 = 0;
                if let Some(sd) = root.get("streamingData") {
                    for arr_name in ["adaptiveFormats", "formats"] {
                        if let Some(arr) = sd.get(arr_name).and_then(|v| v.as_array()) {
                            for fmt in arr {
                                let mime = fmt.get("mimeType").and_then(|m| m.as_str()).unwrap_or("");
                                let url = fmt.get("url").and_then(|u| u.as_str()).unwrap_or("");
                                let h = fmt.get("height").and_then(|x| x.as_u64()).unwrap_or(0);
                                if mime.starts_with("video/mp4") && !url.is_empty() && h > 0 && h <= 720 && h >= best_height {
                                    best_height = h;
                                    vurl = Some(url.to_string());
                                }
                            }
                        }
                    }
                }
                let thumb = root
                    .pointer("/videoDetails/thumbnail")
                    .and_then(pick_best_thumbnail)
                    .or_else(|| fallback.artwork_url.clone());
                CanvasResponse {
                    video_id: vid.to_string(),
                    video_url: vurl,
                    artwork_url: thumb,
                }
            }
            Err(_) => fallback,
        };

        self.put_cached_json(cache_key, &resp, STREAM_TTL_SECONDS);
        resp
    }

    async fn fetch_player_json(
        &self,
        video_id: &str,
        visitor: Option<&str>,
        kind: PlayerClientKind,
    ) -> Result<Value, String> {
        let (ua, client_id, client_ver, mut client_obj) = match kind {
            PlayerClientKind::VisionOs => (
                VISIONOS_UA,
                "101",
                "1.02",
                json!({
                    "clientName": "VISIONOS",
                    "clientVersion": "1.02",
                    "deviceMake": "Apple",
                    "deviceModel": "RealityDevice17,1",
                    "osName": "visionOS",
                    "osVersion": "26.5.23O471",
                    "userAgent": VISIONOS_UA,
                    "hl": "en"
                }),
            ),
            PlayerClientKind::AndroidVr => (
                ANDROID_VR_UA,
                "28",
                "1.65.10",
                json!({
                    "clientName": "ANDROID_VR",
                    "clientVersion": "1.65.10",
                    "deviceMake": "Oculus",
                    "deviceModel": "Quest 3",
                    "androidSdkVersion": 32,
                    "osName": "Android",
                    "osVersion": "12L",
                    "userAgent": ANDROID_VR_UA,
                    "hl": "en"
                }),
            ),
            PlayerClientKind::Ios => (
                IOS_UA,
                "5",
                "20.10.4",
                json!({
                    "clientName": "IOS",
                    "clientVersion": "20.10.4",
                    "deviceMake": "Apple",
                    "deviceModel": "iPhone16,2",
                    "osName": "iPhone",
                    "osVersion": "18.3.2.22D82",
                    "userAgent": IOS_UA,
                    "hl": "en"
                }),
            ),
        };

        if let Some(v) = visitor {
            if !v.is_empty() {
                client_obj["visitorData"] = Value::String(v.to_string());
            }
        }

        let body = if matches!(kind, PlayerClientKind::Ios) {
            json!({
                "videoId": video_id,
                "context": { "client": client_obj },
                "contentCheckOk": true,
                "racyCheckOk": true
            })
        } else {
            json!({
                "videoId": video_id,
                "context": { "client": client_obj },
                "contentCheckOk": true,
                "racyCheckOk": true,
                "playbackContext": {
                    "contentPlaybackContext": {
                        "html5Preference": "HTML5_PREF_WANTS"
                    }
                }
            })
        };

        let mut req = self
            .http
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .timeout(Duration::from_secs(12))
            .header("User-Agent", ua)
            .header("Content-Type", "application/json")
            .header("X-YouTube-Client-Name", client_id)
            .header("X-YouTube-Client-Version", client_ver);
        if let Some(v) = visitor {
            if !v.is_empty() {
                req = req.header("X-Goog-Visitor-Id", v);
            }
        }

        let resp = req
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Player request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Player HTTP {}", resp.status().as_u16()));
        }
        resp.json::<Value>()
            .await
            .map_err(|e| format!("Invalid player JSON: {e}"))
    }

    async fn resolve_player_client(
        &self,
        video_id: &str,
        quality: &str,
        visitor: Option<&str>,
        kind: PlayerClientKind,
    ) -> Result<ResolvedStreamRecord, String> {
        let ua = match kind {
            PlayerClientKind::VisionOs => VISIONOS_UA,
            PlayerClientKind::AndroidVr => ANDROID_VR_UA,
            PlayerClientKind::Ios => IOS_UA,
        };
        let root = self.fetch_player_json(video_id, visitor, kind).await?;

        let status = root
            .pointer("/playabilityStatus/status")
            .and_then(|s| s.as_str())
            .unwrap_or("OK");
        if status != "OK" && status != "CONTENT_CHECK_REQUIRED" {
            let reason = root
                .pointer("/playabilityStatus/reason")
                .and_then(|s| s.as_str())
                .unwrap_or(status);
            return Err(format!("Track unavailable: {reason}"));
        }

        let sd = root
            .get("streamingData")
            .ok_or_else(|| "No streamingData returned".to_string())?;

        let mut formats: Vec<&Value> = Vec::new();
        for key in ["adaptiveFormats", "formats"] {
            if let Some(arr) = sd.get(key).and_then(|v| v.as_array()) {
                for item in arr {
                    formats.push(item);
                }
            }
        }

        // Strictly prefer AAC-LC (`mp4a.40.2`) so pure-Rust Symphonia decodes 100% natively.
        // Avoid `opus`, `webm`, `ec-3`, `ac-3`, and `mp4a.40.5` (HE-AAC) which Symphonia rejects.
        let mut audio_only: Vec<&Value> = formats
            .iter()
            .copied()
            .filter(|f| {
                let mime = f
                    .get("mimeType")
                    .and_then(|m| m.as_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let url = f.get("url").and_then(|u| u.as_str()).unwrap_or("");
                mime.starts_with("audio/mp4") && mime.contains("mp4a.40.2") && !url.is_empty()
            })
            .collect();

        if audio_only.is_empty() {
            audio_only = formats
                .iter()
                .copied()
                .filter(|f| {
                    let mime = f
                        .get("mimeType")
                        .and_then(|m| m.as_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let url = f.get("url").and_then(|u| u.as_str()).unwrap_or("");
                    mime.starts_with("audio/mp4")
                        && mime.contains("mp4a")
                        && !mime.contains("mp4a.40.5")
                        && !url.is_empty()
                })
                .collect();
        }

        if audio_only.is_empty() {
            audio_only = formats
                .iter()
                .copied()
                .filter(|f| {
                    let mime = f
                        .get("mimeType")
                        .and_then(|m| m.as_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let url = f.get("url").and_then(|u| u.as_str()).unwrap_or("");
                    (mime.starts_with("audio/mpeg")
                        || (mime.starts_with("audio/mp4")
                            && !mime.contains("opus")
                            && !mime.contains("ec-3")
                            && !mime.contains("ac-3")))
                        && !url.is_empty()
                })
                .collect();
        }

        if audio_only.is_empty() {
            return Err("No Symphonia-compatible AAC/MP4 audio format available".to_string());
        }

        audio_only.sort_by_key(|f| f.get("bitrate").and_then(|b| b.as_u64()).unwrap_or(0));

        let picked = match quality {
            "low" => audio_only
                .iter()
                .copied()
                .rev()
                .find(|f| f.get("bitrate").and_then(|b| b.as_u64()).unwrap_or(0) <= 96_000)
                .unwrap_or(audio_only[0]),
            "normal" => audio_only
                .iter()
                .copied()
                .rev()
                .find(|f| f.get("bitrate").and_then(|b| b.as_u64()).unwrap_or(0) <= 160_000)
                .unwrap_or(audio_only[0]),
            "high" => audio_only
                .iter()
                .copied()
                .rev()
                .find(|f| f.get("bitrate").and_then(|b| b.as_u64()).unwrap_or(0) <= 265_000)
                .unwrap_or(*audio_only.last().unwrap()),
            _ => *audio_only.last().unwrap(),
        };

        let url = picked
            .get("url")
            .and_then(|u| u.as_str())
            .ok_or_else(|| "Selected stream missing url".to_string())?
            .to_string();

        let approx_ms = picked
            .get("approxDurationMs")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.0);
        let detail_secs = root
            .pointer("/videoDetails/lengthSeconds")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.0);
        let duration = if approx_ms > 0.0 {
            Some((approx_ms / 1000.0).round())
        } else if detail_secs > 0.0 {
            Some(detail_secs)
        } else {
            None
        };

        let title = root
            .pointer("/videoDetails/title")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let artist = root
            .pointer("/videoDetails/author")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let thumbnail = root
            .pointer("/videoDetails/thumbnail")
            .and_then(pick_best_thumbnail);

        Ok(ResolvedStreamRecord {
            info: StreamInfo {
                video_id: video_id.to_string(),
                url,
                expires_in: STREAM_TTL_SECONDS,
                title,
                artist,
                duration,
                thumbnail,
            },
            user_agent: ua.to_string(),
            expires_at: Instant::now() + Duration::from_secs(STREAM_TTL_SECONDS),
        })
    }

    // --------------------------------------------------- Playlist Import API

    pub async fn import_playlist(
        self: &Arc<Self>,
        raw_url: &str,
    ) -> Result<PlaylistImportResponse, (u16, String)> {
        let trimmed = raw_url.trim();
        if trimmed.is_empty() {
            return Err((400, "Playlist URL is required".to_string()));
        }

        let mut resolved_url = trimmed.to_string();
        if trimmed.contains("spotify.link/") || trimmed.contains("spoti.fi/") {
            let resp = self
                .http
                .get(trimmed)
                .header("User-Agent", WEB_UA)
                .send()
                .await
                .map_err(|e| (502, format!("Could not resolve short URL: {e}")))?;
            resolved_url = resp.url().to_string();
        }

        static SPOTIFY_RE: OnceLock<Regex> = OnceLock::new();
        let sp_re = SPOTIFY_RE.get_or_init(|| {
            Regex::new(r"open\.spotify\.com/(?:intl-[a-z-]+/)?(playlist|album)/([A-Za-z0-9]+)|spotify:(playlist|album):([A-Za-z0-9]+)").unwrap()
        });

        if let Some(cap) = sp_re.captures(&resolved_url) {
            let kind = cap
                .get(1)
                .or_else(|| cap.get(3))
                .map(|m| m.as_str())
                .unwrap_or("playlist");
            let sp_id = cap
                .get(2)
                .or_else(|| cap.get(4))
                .map(|m| m.as_str())
                .unwrap_or("");
            let embed_url = format!("https://open.spotify.com/embed/{kind}/{sp_id}");
            let resp = self
                .http
                .get(&embed_url)
                .header("User-Agent", WEB_UA)
                .header("Accept-Language", "en-US,en;q=0.9,tr;q=0.8")
                .send()
                .await
                .map_err(|e| (502, format!("Spotify fetch failed: {e}")))?;
            if !resp.status().is_success() {
                return Err((502, format!("Spotify returned HTTP {}", resp.status().as_u16())));
            }
            let html = resp
                .text()
                .await
                .map_err(|e| (502, format!("Spotify body read failed: {e}")))?;

            static NEXT_DATA_RE: OnceLock<Regex> = OnceLock::new();
            let next_re = NEXT_DATA_RE.get_or_init(|| {
                Regex::new(r#"(?s)<script id="__NEXT_DATA__"[^>]*>(.*?)</script>"#).unwrap()
            });
            let json_text = next_re
                .captures(&html)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str())
                .ok_or_else(|| {
                    (
                        502,
                        "Could not read Spotify playlist metadata (ensure the playlist is public)"
                            .to_string(),
                    )
                })?;

            let root: Value = serde_json::from_str(json_text)
                .map_err(|e| (502, format!("Spotify metadata JSON error: {e}")))?;
            let entity = root
                .pointer("/props/pageProps/state/data/entity")
                .ok_or_else(|| (404, "Spotify playlist appears empty or private".to_string()))?;

            let title = entity
                .get("name")
                .or_else(|| entity.get("title"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Imported Playlist".to_string());
            let description = entity
                .get("subtitle")
                .and_then(|v| v.as_str())
                .map(|s| s.replace('\u{00a0}', " ").trim().to_string())
                .filter(|s| !s.is_empty());

            let raw_tracks = entity
                .get("trackList")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            if raw_tracks.is_empty() {
                return Err((404, "Spotify playlist appears empty or private".to_string()));
            }

            let limited: Vec<(String, String, f64)> = raw_tracks
                .into_iter()
                .take(100)
                .filter_map(|t| {
                    let t_title = t.get("title").and_then(|v| v.as_str())?.trim().to_string();
                    if t_title.is_empty() {
                        return None;
                    }
                    let t_sub = t
                        .get("subtitle")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .replace('\u{00a0}', " ")
                        .trim()
                        .to_string();
                    let dur_ms = t.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    Some((t_title, t_sub, dur_ms))
                })
                .collect();

            let total_found = limited.len();
            let sem = Arc::new(Semaphore::new(5));
            let mut handles = Vec::with_capacity(total_found);

            for (t_title, t_sub, dur_ms) in limited {
                let engine = Arc::clone(self);
                let permit_sem = Arc::clone(&sem);
                handles.push(tokio::spawn(async move {
                    let _permit = permit_sem.acquire().await.ok()?;
                    let q = if t_sub.is_empty() {
                        t_title
                    } else {
                        format!("{t_sub} - {t_title}")
                    };
                    let mut song = engine.search_songs(&q, 1).await.ok()?.into_iter().next()?;
                    if song.duration <= 0.0 && dur_ms > 0.0 {
                        song.duration = (dur_ms / 1000.0).round();
                    }
                    Some(song)
                }));
            }

            let mut tracks: Vec<YtSong> = Vec::new();
            let mut seen: HashSet<String> = HashSet::new();
            for h in handles {
                if let Ok(Some(song)) = h.await {
                    if seen.insert(song.video_id.clone()) {
                        tracks.push(song);
                    }
                }
            }

            if tracks.is_empty() {
                return Err((
                    404,
                    "No matching playable tracks found for this Spotify playlist".to_string(),
                ));
            }

            return Ok(PlaylistImportResponse {
                title,
                description,
                source: "spotify".to_string(),
                source_url: format!("https://open.spotify.com/{kind}/{sp_id}"),
                total_found,
                matched_count: tracks.len(),
                tracks,
            });
        }

        // YouTube / YouTube Music playlist URL or raw playlist ID
        static YT_LIST_RE: OnceLock<Regex> = OnceLock::new();
        let yt_re = YT_LIST_RE.get_or_init(|| Regex::new(r"[?&]list=([A-Za-z0-9_-]+)").unwrap());
        static YT_ID_RE: OnceLock<Regex> = OnceLock::new();
        let yt_id_re = YT_ID_RE.get_or_init(|| Regex::new(r"^[A-Za-z0-9_-]{10,80}$").unwrap());

        let yt_list_id = if let Some(cap) = yt_re.captures(&resolved_url) {
            cap.get(1).map(|m| m.as_str().to_string())
        } else if (resolved_url.starts_with("PL")
            || resolved_url.starts_with("VL")
            || resolved_url.starts_with("OLAK")
            || resolved_url.starts_with("RDCLAK")
            || resolved_url.starts_with("UU")
            || resolved_url.starts_with("LL")
            || resolved_url.starts_with("FL"))
            && yt_id_re.is_match(&resolved_url)
        {
            Some(resolved_url.clone())
        } else {
            None
        };

        if let Some(list_id) = yt_list_id {
            if let Ok(detail) = self.get_album_detail(&list_id).await {
                if !detail.tracks.is_empty() {
                    let count = detail.tracks.len();
                    return Ok(PlaylistImportResponse {
                        title: detail.album.title,
                        description: detail.album.description,
                        source: "youtube".to_string(),
                        source_url: resolved_url,
                        total_found: count,
                        matched_count: count,
                        tracks: detail.tracks,
                    });
                }
            }

            // Fallback: fetch public YouTube playlist page ytInitialData
            if let Ok((title, tracks)) = self.fetch_youtube_web_playlist(&list_id).await {
                if !tracks.is_empty() {
                    let count = tracks.len();
                    return Ok(PlaylistImportResponse {
                        title,
                        description: None,
                        source: "youtube".to_string(),
                        source_url: resolved_url,
                        total_found: count,
                        matched_count: count,
                        tracks,
                    });
                }
            }

            return Err((404, "No playable tracks found in YouTube playlist".to_string()));
        }

        Err((
            400,
            "Unsupported link. Paste a public Spotify or YouTube / YouTube Music playlist URL."
                .to_string(),
        ))
    }

    async fn fetch_youtube_web_playlist(&self, list_id: &str) -> Result<(String, Vec<YtSong>), String> {
        let clean = list_id.strip_prefix("VL").unwrap_or(list_id);
        let url = format!("https://www.youtube.com/playlist?list={clean}");
        let html = self
            .http
            .get(&url)
            .header("User-Agent", WEB_UA)
            .header("Accept-Language", "en-US,en;q=0.9")
            .send()
            .await
            .map_err(|e| format!("YouTube playlist fetch failed: {e}"))?
            .text()
            .await
            .map_err(|e| format!("YouTube playlist read failed: {e}"))?;

        let data = extract_yt_initial_data(&html)
            .ok_or_else(|| "Could not locate YouTube playlist data".to_string())?;

        let title = data
            .pointer("/metadata/playlistMetadataRenderer/title")
            .and_then(|v| v.as_str())
            .unwrap_or("Imported Playlist")
            .to_string();

        let mut tracks = Vec::new();
        collect_playlist_video_renderers(&data, &title, &mut tracks, 200);
        dedup_songs(&mut tracks, 200);
        Ok((title, tracks))
    }
}

#[derive(Debug, Clone, Copy)]
enum PlayerClientKind {
    VisionOs,
    AndroidVr,
    Ios,
}

// ----------------------------------------------------------------- JSON Helpers

enum TwoRowParsed {
    Song(YtSong),
    Album(YtAlbumItem),
}

fn extract_continuation_token(root: &Value) -> Option<String> {
    root.pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/continuations/0/nextContinuationData/continuation")
        .or_else(|| root.pointer("/continuationContents/sectionListContinuation/continuations/0/nextContinuationData/continuation"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

fn extract_continuation_sections(root: &Value) -> Vec<&Value> {
    root.pointer("/continuationContents/sectionListContinuation/contents")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().collect())
        .unwrap_or_default()
}

fn extract_section_contents(root: &Value) -> Vec<&Value> {
    let single_tabs = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(|v| v.as_array());
    let two_col_sec = root
        .pointer("/contents/twoColumnBrowseResultsRenderer/secondaryContents/sectionListRenderer/contents")
        .and_then(|v| v.as_array());
    let two_col_tabs = root
        .pointer("/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(|v| v.as_array());

    let mut out = Vec::new();
    for opt in [single_tabs, two_col_sec, two_col_tabs] {
        if let Some(arr) = opt {
            out.extend(arr.iter());
        }
    }
    out
}

fn extract_browse_header(root: &Value) -> (Option<String>, Option<String>, Option<String>, Option<String>) {
    let header = root
        .pointer("/header/musicDetailHeaderRenderer")
        .or_else(|| root.pointer("/header/musicResponsiveHeaderRenderer"))
        .or_else(|| root.pointer("/header/musicEditablePlaylistDetailHeaderRenderer/header/musicDetailHeaderRenderer"))
        .or_else(|| root.pointer("/header/musicEditablePlaylistDetailHeaderRenderer/header/musicResponsiveHeaderRenderer"))
        .or_else(|| {
            root.pointer("/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicResponsiveHeaderRenderer")
        });

    let Some(h) = header else {
        return (None, None, None, None);
    };
    let title = read_runs_text(h.get("title"));
    let sub = read_runs_text(h.get("straplineTextOne"))
        .or_else(|| read_runs_text(h.get("subtitle")));
    let desc = read_runs_text(h.get("description"));
    let thumb = h
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail")
        .or_else(|| h.pointer("/thumbnail/croppedSquareThumbnailRenderer/thumbnail"))
        .and_then(pick_best_thumbnail);
    (title, sub, thumb, desc)
}

fn extract_search_items(root: &Value) -> Vec<&Value> {
    let Some(secs) = root
        .pointer("/contents/tabbedSearchResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(|v| v.as_array())
    else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for sec in secs {
        if let Some(arr) = sec
            .pointer("/musicShelfRenderer/contents")
            .and_then(|c| c.as_array())
        {
            for item in arr {
                if let Some(mrlir) = item.get("musicResponsiveListItemRenderer") {
                    out.push(mrlir);
                }
            }
        }
    }
    out
}

fn parse_two_row(item: &Value) -> Option<TwoRowParsed> {
    let title = read_runs_text(item.get("title"))?;
    let sub = read_runs_text(item.get("subtitle")).unwrap_or_else(|| "YouTube Music".to_string());
    let thumb = item
        .pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail")
        .and_then(pick_best_thumbnail);
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty());
    let video_id = item
        .pointer("/navigationEndpoint/watchEndpoint/videoId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty());

    if let (Some(vid), None) = (video_id, browse_id) {
        let artist = sub
            .split('•')
            .next()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(&sub)
            .to_string();
        return Some(TwoRowParsed::Song(YtSong {
            video_id: vid.to_string(),
            title,
            artist,
            album: None,
            album_id: None,
            artist_id: None,
            duration: 0.0,
            thumbnail: thumb,
        }));
    }

    if let Some(bid) = browse_id {
        // Ignore non-playable artist channels (UC...) and mood/category browse buttons (FE...)
        if bid.starts_with("UC") || bid.starts_with("FE") {
            return None;
        }
        return Some(TwoRowParsed::Album(YtAlbumItem {
            id: bid.to_string(),
            title,
            artist: sub,
            artist_id: None,
            artwork_url: thumb,
            year: None,
            track_count: 0,
            source: "youtube".to_string(),
            description: None,
            license: None,
        }));
    }
    None
}

fn parse_responsive_track(
    item: &Value,
    fallback_album: Option<&str>,
    fallback_album_id: Option<&str>,
    fallback_thumb: Option<&str>,
) -> Option<YtSong> {
    let vid = item
        .pointer("/playlistItemData/videoId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            item.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
        })
        .or_else(|| {
            item.pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
        })?;

    let cols = item.get("flexColumns").and_then(|v| v.as_array());
    let col0 = cols
        .and_then(|a| a.first())
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"));
    let col1 = cols
        .and_then(|a| a.get(1))
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text"));

    let title = read_runs_text(col0).unwrap_or_else(|| "Untitled".to_string());
    let mut artist_parts: Vec<String> = Vec::new();
    let mut artist_id: Option<String> = None;
    let mut album: Option<String> = fallback_album.map(|s| s.to_string());
    let mut album_id: Option<String> = fallback_album_id.map(|s| s.to_string());
    let mut duration: f64 = 0.0;

    static DUR_RE: OnceLock<Regex> = OnceLock::new();
    let dur_re = DUR_RE.get_or_init(|| Regex::new(r"^\d+:\d+(?::\d+)?$").unwrap());

    if let Some(runs) = col1.and_then(|c| c.get("runs")).and_then(|r| r.as_array()) {
        for r in runs {
            let text = r.get("text").and_then(|t| t.as_str()).unwrap_or("").trim();
            if text.is_empty() || text == "•" || text == "&" || text == "," {
                continue;
            }
            let bid = r
                .pointer("/navigationEndpoint/browseEndpoint/browseId")
                .and_then(|v| v.as_str());
            if let Some(b) = bid {
                if b.starts_with("UC") {
                    if artist_id.is_none() {
                        artist_id = Some(b.to_string());
                    }
                    artist_parts.push(text.to_string());
                    continue;
                } else if b.starts_with("MPRE") {
                    album = Some(text.to_string());
                    album_id = Some(b.to_string());
                    continue;
                }
            }
            if dur_re.is_match(text) {
                duration = parse_duration_sec(text);
            } else if artist_parts.is_empty() && text != "Song" && text != "Video" {
                artist_parts.push(text.to_string());
            }
        }
    }

    if duration <= 0.0 {
        if let Some(fixed) = item.get("fixedColumns").and_then(|v| v.as_array()) {
            for fc in fixed {
                if let Some(t) = read_runs_text(fc.pointer("/musicResponsiveListItemFixedColumnRenderer/text")) {
                    if dur_re.is_match(&t) {
                        duration = parse_duration_sec(&t);
                        break;
                    }
                }
            }
        }
    }

    let artist = if artist_parts.is_empty() {
        "Unknown artist".to_string()
    } else {
        artist_parts.join(", ")
    };

    let thumb = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail")
        .and_then(pick_best_thumbnail)
        .or_else(|| fallback_thumb.map(|s| s.to_string()))
        .or_else(|| Some(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg")));

    Some(YtSong {
        video_id: vid.to_string(),
        title,
        artist,
        album,
        album_id,
        artist_id,
        duration,
        thumbnail: thumb,
    })
}

fn parse_responsive_album(item: &Value) -> Option<YtAlbumItem> {
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())?;
    let cols = item.get("flexColumns").and_then(|v| v.as_array())?;
    let title = read_runs_text(
        cols.first()
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
    )?;
    let sub = read_runs_text(
        cols.get(1)
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
    )
    .unwrap_or_else(|| "YouTube Music".to_string());
    let thumb = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail")
        .and_then(pick_best_thumbnail);

    let year = sub
        .split('•')
        .map(|s| s.trim())
        .find(|s| s.len() == 4 && s.chars().all(|c| c.is_ascii_digit()))
        .map(|s| s.to_string());

    Some(YtAlbumItem {
        id: browse_id.to_string(),
        title,
        artist: sub,
        artist_id: None,
        artwork_url: thumb,
        year,
        track_count: 0,
        source: "youtube".to_string(),
        description: None,
        license: None,
    })
}

fn parse_responsive_artist(item: &Value) -> Option<YtArtistItem> {
    let browse_id = item
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())?;
    let cols = item.get("flexColumns").and_then(|v| v.as_array())?;
    let name = read_runs_text(
        cols.first()
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
    )?;
    let thumb = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail")
        .and_then(pick_best_thumbnail);

    Some(YtArtistItem {
        id: browse_id.to_string(),
        name,
        artwork_url: thumb,
        track_count: 0,
    })
}

fn read_runs_text(obj: Option<&Value>) -> Option<String> {
    let obj = obj?;
    if let Some(simple) = obj.get("simpleText").and_then(|v| v.as_str()) {
        let s = simple.trim();
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    let runs = obj.get("runs").and_then(|v| v.as_array())?;
    let mut out = String::new();
    for r in runs {
        if let Some(t) = r.get("text").and_then(|v| v.as_str()) {
            out.push_str(t);
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn pick_best_thumbnail(container: &Value) -> Option<String> {
    let arr = container.get("thumbnails").and_then(|v| v.as_array())?;
    let mut best_url: Option<&str> = None;
    let mut best_area: i64 = -1;
    for t in arr {
        let Some(u) = t.get("url").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
            continue;
        };
        let w = t.get("width").and_then(|v| v.as_i64()).unwrap_or(0);
        let h = t.get("height").and_then(|v| v.as_i64()).unwrap_or(0);
        let area = w * h;
        if area >= best_area {
            best_area = area;
            best_url = Some(u);
        }
    }
    let url = best_url?;
    if url.contains("googleusercontent.com") || url.contains("ggpht.com") {
        static W_H_RE: OnceLock<Regex> = OnceLock::new();
        static S_RE: OnceLock<Regex> = OnceLock::new();
        let re1 = W_H_RE.get_or_init(|| Regex::new(r"=w\d+-h\d+[^?#]*").unwrap());
        let re2 = S_RE.get_or_init(|| Regex::new(r"=s\d+[^?#]*").unwrap());
        let step1 = re1.replace(url, "=w544-h544-l90-rj");
        let step2 = re2.replace(&step1, "=s544");
        Some(step2.into_owned())
    } else {
        Some(url.to_string())
    }
}

fn parse_duration_sec(raw: &str) -> f64 {
    let mut total = 0.0;
    for part in raw.trim().split(':') {
        let Ok(v) = part.trim().parse::<f64>() else {
            return 0.0;
        };
        total = total * 60.0 + v;
    }
    total
}

fn dedup_songs(list: &mut Vec<YtSong>, max: usize) {
    let mut seen = HashSet::new();
    list.retain(|s| seen.insert(s.video_id.clone()));
    list.truncate(max);
}

fn dedup_albums(list: &mut Vec<YtAlbumItem>, max: usize) {
    let mut seen = HashSet::new();
    list.retain(|a| seen.insert(a.id.clone()));
    list.truncate(max);
}

fn dedup_artists(list: &mut Vec<YtArtistItem>, max: usize) {
    let mut seen = HashSet::new();
    list.retain(|a| seen.insert(a.id.clone()));
    list.truncate(max);
}

fn extract_yt_initial_data(html: &str) -> Option<Value> {
    const MARKER: &str = "var ytInitialData = ";
    let start = html.find(MARKER)? + MARKER.len();
    let bytes = html.as_bytes();
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate().skip(start) {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return serde_json::from_str(&html[start..=i]).ok();
                }
            }
            _ => {}
        }
    }
    None
}

fn collect_playlist_video_renderers(
    node: &Value,
    album_title: &str,
    out: &mut Vec<YtSong>,
    limit: usize,
) {
    if out.len() >= limit {
        return;
    }
    match node {
        Value::Object(map) => {
            if let Some(pvr) = map.get("playlistVideoRenderer") {
                if let Some(vid) = pvr.get("videoId").and_then(|v| v.as_str()) {
                    if is_valid_video_id(vid) {
                        let title =
                            read_runs_text(pvr.get("title")).unwrap_or_else(|| "Untitled".to_string());
                        let artist = read_runs_text(pvr.get("shortBylineText"))
                            .unwrap_or_else(|| "YouTube".to_string());
                        let dur = pvr
                            .get("lengthSeconds")
                            .and_then(|v| v.as_str())
                            .and_then(|s| s.parse::<f64>().ok())
                            .unwrap_or(0.0);
                        let thumb = pvr.get("thumbnail").and_then(pick_best_thumbnail)
                            .or_else(|| Some(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg")));
                        out.push(YtSong {
                            video_id: vid.to_string(),
                            title,
                            artist,
                            album: Some(album_title.to_string()),
                            album_id: None,
                            artist_id: None,
                            duration: dur,
                            thumbnail: thumb,
                        });
                    }
                }
            }
            for v in map.values() {
                if out.len() >= limit {
                    return;
                }
                collect_playlist_video_renderers(v, album_title, out, limit);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                if out.len() >= limit {
                    return;
                }
                collect_playlist_video_renderers(v, album_title, out, limit);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn live_youtube_home_feed_real_tr() {
        let engine = InnerTubeEngine::new();
        let home = engine.get_home().await.expect("get_home must succeed");
        println!(
            "quick_picks={}, new_releases={}, trending={}, popular={}, recommended={}",
            home.quick_picks.len(),
            home.new_releases.len(),
            home.trending.len(),
            home.popular.len(),
            home.recommended.len()
        );
        for (label, list) in [
            ("NEW_RELEASES", &home.new_releases),
            ("TRENDING", &home.trending),
            ("POPULAR", &home.popular),
            ("RECOMMENDED", &home.recommended),
        ] {
            let names: Vec<String> = list
                .iter()
                .take(5)
                .map(|a| format!("{} [{}]", a.title, a.artist))
                .collect();
            println!("{label}: {}", names.join(" | "));
        }
        assert!(!home.new_releases.is_empty(), "new_releases empty");
        assert!(!home.trending.is_empty(), "trending empty");
        assert!(!home.popular.is_empty(), "popular empty");
        assert!(!home.recommended.is_empty(), "recommended empty");
    }

    #[tokio::test]
    #[ignore]
    async fn live_youtube_8_songs_zero_403() {
        let engine = InnerTubeEngine::new();
        let vd = engine.ensure_visitor_data().await.expect("visitorData");
        println!("visitorData len={} val={vd}", vd.len());
        assert!(vd.len() < 120, "expected clean short visitorData, got {} bytes", vd.len());

        let home = engine.get_home().await.expect("get_home");
        let songs: Vec<_> = home.quick_picks.iter().take(8).collect();
        assert!(songs.len() >= 5, "need at least 5 quick picks");

        let mut ok_count = 0usize;
        for s in songs {
            let t0 = Instant::now();
            match engine.resolve_and_download_audio(&s.video_id, "high", false).await {
                Ok((_rec, bytes, ctype)) => {
                    println!(
                        "OK: {} ({}) -> {} bytes ({ctype}) in {}ms",
                        s.title,
                        s.video_id,
                        bytes.len(),
                        t0.elapsed().as_millis()
                    );
                    assert!(bytes.len() > 100_000, "too small: {}", bytes.len());
                    ok_count += 1;
                }
                Err(e) => {
                    assert!(!e.contains("403"), "403 error on {} ({}): {e}", s.title, s.video_id);
                    println!("SKIP (non-403): {} ({}): {e}", s.title, s.video_id);
                }
            }
        }
        assert!(ok_count >= 5, "expected at least 5/8 downloads, got {ok_count}");
    }
}
