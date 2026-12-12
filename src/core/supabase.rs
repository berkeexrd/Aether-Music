//! Pure-Rust Supabase Cloud Auth, Profile Media & Library Sync client.
//!
//! Matches the exact schema in `supabase/migrations/20261211000001_aether_cloud.sql`:
//! - `profiles` (`avatar_url`, `banner_url`, `avatar_color`, `bio`, `display_name`, `username`)
//! - Storage bucket `profile-media`
//! - `user_likes` (`track` jsonb, `liked_at`)
//! - `user_recent` (`track` jsonb, `play_count`, `played_at`) + RPC `record_cloud_play`
//! - `cloud_playlists`, `cloud_playlist_tracks` (`track` jsonb, `position`), `cloud_playlist_collaborators`
//! - `follows` (`follower_id`, `following_id`)
//! - RPC `resolve_login_email(p_identifier)`, `join_cloud_playlist_by_code(p_code)`

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::core::models::{FriendActivityItem, Playlist, PublicUser, TopArtist, Track};

const DEFAULT_SUPABASE_URL: &str = "";
const DEFAULT_SUPABASE_KEY: &str = "";
const PROFILE_MEDIA_BUCKET: &str = "profile-media";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudSession {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at_ms: u64,
    pub user_id: String,
    pub email: String,
    pub username: String,
    pub display_name: String,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default = "default_avatar_color")]
    pub avatar_color: String,
    #[serde(default)]
    pub created_at: String,
}

fn default_avatar_color() -> String {
    "#7c5cff".to_string()
}

#[derive(Debug, Clone, Default)]
pub struct CloudProfileStats {
    pub likes: usize,
    pub playlists: usize,
    pub plays: usize,
    pub followers: usize,
    pub following: usize,
}

#[derive(Debug, Clone)]
pub struct CloudResumeState {
    pub track: Track,
    pub position_secs: f64,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone)]
pub struct CloudSyncBundle {
    pub session: CloudSession,
    pub likes: Vec<Track>,
    pub recents: Vec<Track>,
    pub top_artists: Vec<TopArtist>,
    pub playlists: Vec<(Playlist, Vec<Track>)>,
    pub stats: CloudProfileStats,
    pub resume: Option<CloudResumeState>,
}

pub struct SupabaseCloud {
    http: reqwest::Client,
    url: String,
    key: String,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn iso_utc_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    // Howard Hinnant civil-from-days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

fn make_invite_code() -> String {
    let raw = uuid::Uuid::new_v4().simple().to_string().to_uppercase();
    format!("PL-{}", &raw[..8])
}

fn session_file_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AetherMusic")
        .join("cloud_session.json")
}

impl SupabaseCloud {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(25))
            .build()
            .expect("failed to build supabase http client");
        let url = option_env!("VITE_SUPABASE_URL")
            .unwrap_or(DEFAULT_SUPABASE_URL)
            .trim_end_matches('/')
            .to_string();
        let key = option_env!("VITE_SUPABASE_PUBLISHABLE_KEY")
            .unwrap_or(DEFAULT_SUPABASE_KEY)
            .to_string();
        Self { http, url, key }
    }

    pub fn load_persisted_session() -> Option<CloudSession> {
        let text = std::fs::read_to_string(session_file_path()).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn persist_session(session: Option<&CloudSession>) {
        let path = session_file_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match session {
            Some(s) => {
                if let Ok(text) = serde_json::to_string_pretty(s) {
                    let _ = std::fs::write(path, text);
                }
            }
            None => {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    /// Resolve a username (`username`, `@username`) or email to the Supabase `login_email` via RPC.
    async fn resolve_login_email(&self, identifier: &str) -> String {
        let trimmed = identifier.trim();
        if trimmed.contains('@') && !trimmed.starts_with('@') {
            return trimmed.to_string();
        }
        if let Ok(resp) = self
            .http
            .post(format!("{}/rest/v1/rpc/resolve_login_email", self.url))
            .header("apikey", &self.key)
            .header("Content-Type", "application/json")
            .json(&json!({ "p_identifier": trimmed }))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(email) = val.as_str().filter(|s| !s.is_empty()) {
                        return email.to_string();
                    }
                }
            }
        }
        let clean = trimmed.trim_start_matches('@').to_ascii_lowercase();
        format!("{clean}@users.aether.app")
    }

    pub async fn sign_in(
        &self,
        email_or_username: &str,
        password: &str,
    ) -> Result<CloudSession, String> {
        let email = self.resolve_login_email(email_or_username).await;

        let resp = self
            .http
            .post(format!("{}/auth/v1/token?grant_type=password", self.url))
            .header("apikey", &self.key)
            .header("Content-Type", "application/json")
            .json(&json!({ "email": email, "password": password }))
            .send()
            .await
            .map_err(|e| format!("Ağ hatası: {e}"))?;

        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| format!("Geçersiz yanıt: {e}"))?;
        if !status.is_success() {
            let msg = body
                .get("error_description")
                .or_else(|| body.get("msg"))
                .and_then(|v| v.as_str())
                .unwrap_or("Giriş başarısız — e-posta/kullanıcı adı veya şifre hatalı");
            return Err(msg.to_string());
        }

        let mut sess = parse_auth_session(&body)?;
        self.apply_profile_to_session(&mut sess).await;
        Self::persist_session(Some(&sess));
        Ok(sess)
    }

    pub async fn sign_up(
        &self,
        username: &str,
        email: &str,
        password: &str,
        display_name: &str,
    ) -> Result<(Option<CloudSession>, String), String> {
        let uname = username
            .trim()
            .trim_start_matches('@')
            .to_ascii_lowercase();
        let clean_email = if email.trim().contains('@') {
            email.trim().to_string()
        } else {
            format!("{uname}@users.aether.app")
        };
        let dname = if display_name.trim().is_empty() {
            username.trim()
        } else {
            display_name.trim()
        };

        let resp = self
            .http
            .post(format!("{}/auth/v1/signup", self.url))
            .header("apikey", &self.key)
            .header("Content-Type", "application/json")
            .json(&json!({
                "email": clean_email,
                "password": password,
                "data": {
                    "username": uname,
                    "display_name": dname,
                    "login_email": clean_email
                }
            }))
            .send()
            .await
            .map_err(|e| format!("Ağ hatası: {e}"))?;

        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| format!("Geçersiz yanıt: {e}"))?;
        if !status.is_success() {
            let msg = body
                .get("msg")
                .or_else(|| body.get("error_description"))
                .and_then(|v| v.as_str())
                .unwrap_or("Kayıt başarısız");
            return Err(msg.to_string());
        }

        if body.get("access_token").and_then(|v| v.as_str()).is_some() {
            let mut sess = parse_auth_session(&body)?;
            self.apply_profile_to_session(&mut sess).await;
            Self::persist_session(Some(&sess));
            Ok((Some(sess), "Hesap oluşturuldu!".to_string()))
        } else {
            Ok((
                None,
                "Doğrulama e-postası gönderildi! Gelen kutundaki linki onayladıktan sonra giriş yap."
                    .to_string(),
            ))
        }
    }

    pub async fn ensure_fresh(&self, current: &CloudSession) -> Option<CloudSession> {
        if current.expires_at_ms > now_ms() + 60_000 {
            return Some(current.clone());
        }
        if current.refresh_token.is_empty() {
            return Some(current.clone());
        }
        let resp = self
            .http
            .post(format!("{}/auth/v1/token?grant_type=refresh_token", self.url))
            .header("apikey", &self.key)
            .header("Content-Type", "application/json")
            .json(&json!({ "refresh_token": current.refresh_token }))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return Some(current.clone());
        }
        let body: Value = resp.json().await.ok()?;
        let mut refreshed = parse_auth_session(&body).ok()?;
        refreshed.username = current.username.clone();
        refreshed.display_name = current.display_name.clone();
        refreshed.bio = current.bio.clone();
        refreshed.avatar_url = current.avatar_url.clone();
        refreshed.banner_url = current.banner_url.clone();
        refreshed.avatar_color = current.avatar_color.clone();
        refreshed.created_at = current.created_at.clone();
        Self::persist_session(Some(&refreshed));
        Some(refreshed)
    }

    async fn fetch_profile(&self, token: &str, uid: &str) -> Result<Value, String> {
        let resp = self
            .http
            .get(format!("{}/rest/v1/profiles?id=eq.{uid}&select=*", self.url))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let arr: Vec<Value> = resp.json().await.map_err(|e| e.to_string())?;
        arr.into_iter()
            .next()
            .ok_or_else(|| "Profile not found".into())
    }

    async fn apply_profile_to_session(&self, sess: &mut CloudSession) {
        if let Ok(prof) = self.fetch_profile(&sess.access_token, &sess.user_id).await {
            if let Some(u) = prof
                .get("username")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
            {
                sess.username = u.to_string();
            }
            if let Some(d) = prof
                .get("display_name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
            {
                sess.display_name = d.to_string();
            }
            if let Some(b) = prof.get("bio").and_then(|v| v.as_str()) {
                sess.bio = b.to_string();
            }
            if let Some(c) = prof
                .get("avatar_color")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
            {
                sess.avatar_color = c.to_string();
            }
            if let Some(ca) = prof
                .get("created_at")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
            {
                sess.created_at = ca.to_string();
            }
            sess.avatar_url = prof
                .get("avatar_url")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            sess.banner_url = prof
                .get("banner_url")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
        }
    }

    pub async fn update_profile(
        &self,
        session: &CloudSession,
        display_name: &str,
        bio: Option<&str>,
        avatar_color: &str,
    ) -> Result<CloudSession, String> {
        let fresh = self
            .ensure_fresh(session)
            .await
            .ok_or_else(|| "Oturum yenilenemedi".to_string())?;
        let clean_name = display_name.trim();
        let clean_bio = bio.map(|b| b.trim()).filter(|b| !b.is_empty());

        let resp = self
            .http
            .patch(format!(
                "{}/rest/v1/profiles?id=eq.{}",
                self.url, fresh.user_id
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {}", fresh.access_token))
            .header("Content-Type", "application/json")
            .json(&json!({
                "display_name": if clean_name.is_empty() { &fresh.username } else { clean_name },
                "bio": clean_bio,
                "avatar_color": avatar_color,
            }))
            .send()
            .await
            .map_err(|e| format!("Ağ hatası: {e}"))?;

        if !resp.status().is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err(format!("Profil güncellenemedi: {txt}"));
        }

        let mut updated = fresh;
        self.apply_profile_to_session(&mut updated).await;
        Self::persist_session(Some(&updated));
        Ok(updated)
    }

    pub async fn upload_profile_image(
        &self,
        session: &CloudSession,
        kind: &str,
        file_path: &Path,
    ) -> Result<CloudSession, String> {
        let fresh = self
            .ensure_fresh(session)
            .await
            .ok_or_else(|| "Oturum yenilenemedi".to_string())?;

        let bytes = tokio::fs::read(file_path)
            .await
            .map_err(|e| format!("Görsel okunamadı: {e}"))?;
        if bytes.len() > 8 * 1024 * 1024 {
            return Err("Görsel 8 MB sınırını aşıyor".to_string());
        }

        let ext = file_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_ascii_lowercase();
        let mime = match ext.as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            _ => "image/png",
        };
        let storage_path = format!("{}/{}-{}.{}", fresh.user_id, kind, now_ms(), ext);

        let upload_resp = self
            .http
            .post(format!(
                "{}/storage/v1/object/{}/{}",
                self.url, PROFILE_MEDIA_BUCKET, storage_path
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {}", fresh.access_token))
            .header("Content-Type", mime)
            .header("x-upsert", "true")
            .body(bytes)
            .send()
            .await
            .map_err(|e| format!("Görsel yüklenemedi: {e}"))?;

        if !upload_resp.status().is_success() {
            let txt = upload_resp.text().await.unwrap_or_default();
            return Err(format!("Görsel yükleme hatası: {txt}"));
        }

        let public_url = format!(
            "{}/storage/v1/object/public/{}/{}",
            self.url, PROFILE_MEDIA_BUCKET, storage_path
        );
        let col = if kind == "banner" { "banner_url" } else { "avatar_url" };

        let patch_resp = self
            .http
            .patch(format!(
                "{}/rest/v1/profiles?id=eq.{}",
                self.url, fresh.user_id
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {}", fresh.access_token))
            .header("Content-Type", "application/json")
            .json(&json!({ col: public_url }))
            .send()
            .await
            .map_err(|e| format!("Profil görseli kaydedilemedi: {e}"))?;

        if !patch_resp.status().is_success() {
            let txt = patch_resp.text().await.unwrap_or_default();
            return Err(format!("Profil güncelleme hatası: {txt}"));
        }

        let mut updated = fresh;
        self.apply_profile_to_session(&mut updated).await;
        Self::persist_session(Some(&updated));
        Ok(updated)
    }

    pub async fn remove_profile_image(
        &self,
        session: &CloudSession,
        kind: &str,
    ) -> Result<CloudSession, String> {
        let fresh = self
            .ensure_fresh(session)
            .await
            .ok_or_else(|| "Oturum yenilenemedi".to_string())?;
        let col = if kind == "banner" { "banner_url" } else { "avatar_url" };

        let resp = self
            .http
            .patch(format!(
                "{}/rest/v1/profiles?id=eq.{}",
                self.url, fresh.user_id
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {}", fresh.access_token))
            .header("Content-Type", "application/json")
            .json(&json!({ col: Value::Null }))
            .send()
            .await
            .map_err(|e| format!("Ağ hatası: {e}"))?;

        if !resp.status().is_success() {
            return Err("Görsel kaldırılamadı".to_string());
        }

        let mut updated = fresh;
        self.apply_profile_to_session(&mut updated).await;
        Self::persist_session(Some(&updated));
        Ok(updated)
    }

    /// Full cloud sync: refreshes profile (`avatar_url`, `banner_url`, `bio`, `avatar_color`),
    /// likes (`user_likes.track`), recents + top artists (`user_recent.track`), playlists
    /// (`cloud_playlists` + `cloud_playlist_tracks.track`), and profile stats!
    pub async fn sync_all(&self, session: &CloudSession) -> Option<CloudSyncBundle> {
        let mut fresh = self.ensure_fresh(session).await?;
        self.apply_profile_to_session(&mut fresh).await;
        Self::persist_session(Some(&fresh));

        let token = fresh.access_token.clone();
        let uid = fresh.user_id.clone();

        let (likes, (recents, top_artists, total_plays, resume), playlists, (followers, following)) = tokio::join!(
            self.fetch_cloud_likes(&token, &uid),
            self.fetch_cloud_recent_and_insights(&token, &uid),
            self.fetch_cloud_playlists(&token, &uid),
            self.fetch_follow_counts(&token, &uid),
        );

        let stats = CloudProfileStats {
            likes: likes.len(),
            playlists: playlists.len(),
            plays: total_plays,
            followers,
            following,
        };

        Some(CloudSyncBundle {
            session: fresh,
            likes,
            recents,
            top_artists,
            playlists,
            stats,
            resume,
        })
    }

    async fn fetch_follow_counts(&self, token: &str, uid: &str) -> (usize, usize) {
        let followers_fut = self
            .http
            .get(format!(
                "{}/rest/v1/follows?following_id=eq.{uid}&select=follower_id",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send();
        let following_fut = self
            .http
            .get(format!(
                "{}/rest/v1/follows?follower_id=eq.{uid}&select=following_id",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send();

        let (fr, fg) = tokio::join!(followers_fut, following_fut);
        let followers = match fr {
            Ok(r) => r.json::<Vec<Value>>().await.map(|v| v.len()).unwrap_or(0),
            Err(_) => 0,
        };
        let following = match fg {
            Ok(r) => r.json::<Vec<Value>>().await.map(|v| v.len()).unwrap_or(0),
            Err(_) => 0,
        };
        (followers, following)
    }

    pub async fn sync_like(&self, token: &str, uid: &str, track: &Track, liked: bool) {
        if liked {
            let _ = self
                .http
                .post(format!("{}/rest/v1/user_likes", self.url))
                .header("apikey", &self.key)
                .header("Authorization", format!("Bearer {token}"))
                .header("Prefer", "resolution=merge-duplicates")
                .json(&json!({
                    "user_id": uid,
                    "track_id": track.id,
                    "track": track,
                }))
                .send()
                .await;
        } else {
            let _ = self
                .http
                .delete(format!(
                    "{}/rest/v1/user_likes?user_id=eq.{uid}&track_id=eq.{}",
                    self.url,
                    urlencoding::encode(&track.id)
                ))
                .header("apikey", &self.key)
                .header("Authorization", format!("Bearer {token}"))
                .send()
                .await;
        }
    }

    pub async fn record_recent(&self, token: &str, track: &Track) {
        let _ = self
            .http
            .post(format!("{}/rest/v1/rpc/record_cloud_play", self.url))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .json(&json!({ "p_track": track }))
            .send()
            .await;
    }

    /// Saves the exact current track & playback timestamp (`lastPosition`, `lastUpdatedMs`)
    /// into Supabase `user_recent.track` JSONB so PC and Android seamlessly resume from the exact second!
    pub async fn save_playback_position(
        &self,
        token: &str,
        uid: &str,
        track: &Track,
        position_secs: f64,
    ) {
        if track.source == "local" || track.id.is_empty() {
            return;
        }
        let Ok(mut tr_val) = serde_json::to_value(track) else {
            return;
        };
        if let Some(obj) = tr_val.as_object_mut() {
            obj.insert("lastPosition".to_string(), json!(position_secs.max(0.0)));
            obj.insert("lastUpdatedMs".to_string(), json!(now_ms()));
        }
        let _ = self
            .http
            .post(format!(
                "{}/rest/v1/user_recent?on_conflict=user_id,track_id",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .header("Prefer", "resolution=merge-duplicates")
            .json(&json!({
                "user_id": uid,
                "track_id": track.id,
                "track": tr_val,
                "played_at": iso_utc_now(),
            }))
            .send()
            .await;
    }

    pub async fn fetch_cloud_likes(&self, token: &str, uid: &str) -> Vec<Track> {
        let Ok(resp) = self
            .http
            .get(format!(
                "{}/rest/v1/user_likes?user_id=eq.{uid}&order=liked_at.desc&select=track",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send()
            .await
        else {
            return Vec::new();
        };
        let Ok(rows) = resp.json::<Vec<Value>>().await else {
            return Vec::new();
        };
        rows.into_iter()
            .filter_map(|r| r.get("track").cloned())
            .filter_map(|v| serde_json::from_value::<Track>(v).ok())
            .collect()
    }

    pub async fn fetch_cloud_recent_and_insights(
        &self,
        token: &str,
        uid: &str,
    ) -> (Vec<Track>, Vec<TopArtist>, usize, Option<CloudResumeState>) {
        let Ok(resp) = self
            .http
            .get(format!(
                "{}/rest/v1/user_recent?user_id=eq.{uid}&order=played_at.desc&limit=60&select=track,play_count",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send()
            .await
        else {
            return (Vec::new(), Vec::new(), 0, None);
        };
        let Ok(rows) = resp.json::<Vec<Value>>().await else {
            return (Vec::new(), Vec::new(), 0, None);
        };

        let mut recents = Vec::new();
        let mut total_plays = 0usize;
        let mut artist_map: HashMap<String, TopArtist> = HashMap::new();
        let mut resume: Option<CloudResumeState> = None;

        for (idx, row) in rows.into_iter().enumerate() {
            let count = row
                .get("play_count")
                .and_then(|v| v.as_u64())
                .unwrap_or(1) as usize;
            total_plays += count;
            if let Some(raw_tr) = row.get("track").cloned() {
                let last_pos = raw_tr
                    .get("lastPosition")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                let last_upd = raw_tr
                    .get("lastUpdatedMs")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                if let Ok(tr) = serde_json::from_value::<Track>(raw_tr) {
                    if idx == 0 && resume.is_none() {
                        resume = Some(CloudResumeState {
                            track: tr.clone(),
                            position_secs: last_pos.max(0.0),
                            updated_at_ms: last_upd,
                        });
                    }
                    let key = tr.artist.trim().to_ascii_lowercase();
                    if !key.is_empty() && key != "unknown artist" {
                        let entry = artist_map.entry(key).or_insert_with(|| TopArtist {
                            name: tr.artist.clone(),
                            artist_id: tr.artist_id.clone(),
                            artwork_url: tr.artwork_url.clone(),
                            play_count: 0,
                        });
                        entry.play_count += count;
                        if entry.artwork_url.is_none() && tr.artwork_url.is_some() {
                            entry.artwork_url = tr.artwork_url.clone();
                        }
                        if entry.artist_id.is_none() && tr.artist_id.is_some() {
                            entry.artist_id = tr.artist_id.clone();
                        }
                    }
                    recents.push(tr);
                }
            }
        }

        let mut top_artists: Vec<TopArtist> = artist_map.into_values().collect();
        top_artists.sort_by(|a, b| b.play_count.cmp(&a.play_count));
        top_artists.truncate(8);

        (recents, top_artists, total_plays, resume)
    }

    pub async fn fetch_cloud_playlists(
        &self,
        token: &str,
        uid: &str,
    ) -> Vec<(Playlist, Vec<Track>)> {
        let owned_fut = self
            .http
            .get(format!(
                "{}/rest/v1/cloud_playlists?owner_id=eq.{uid}&select=id,owner_id,name,description,is_public,invite_code,created_at,updated_at&order=updated_at.desc",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send();

        let collab_fut = self
            .http
            .get(format!(
                "{}/rest/v1/cloud_playlist_collaborators?user_id=eq.{uid}&select=playlist_id,role",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send();

        let (owned_res, collab_res) = tokio::join!(owned_fut, collab_fut);

        let mut rows: Vec<Value> = match owned_res {
            Ok(r) => r.json::<Vec<Value>>().await.unwrap_or_default(),
            Err(_) => Vec::new(),
        };

        let mut collab_roles: HashMap<String, String> = HashMap::new();
        if let Ok(r) = collab_res {
            if let Ok(arr) = r.json::<Vec<Value>>().await {
                for item in arr {
                    if let Some(pid) = item.get("playlist_id").and_then(|v| v.as_str()) {
                        let role = item
                            .get("role")
                            .and_then(|v| v.as_str())
                            .unwrap_or("viewer")
                            .to_string();
                        collab_roles.insert(pid.to_string(), role);
                    }
                }
            }
        }

        // Fetch any shared playlists the user collaborates on
        let owned_ids: std::collections::HashSet<String> = rows
            .iter()
            .filter_map(|r| r.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .collect();
        let extra_ids: Vec<String> = collab_roles
            .keys()
            .filter(|id| !owned_ids.contains(*id))
            .cloned()
            .collect();

        if !extra_ids.is_empty() {
            let in_clause = extra_ids.join(",");
            if let Ok(resp) = self
                .http
                .get(format!(
                    "{}/rest/v1/cloud_playlists?id=in.({in_clause})&select=id,owner_id,name,description,is_public,invite_code,created_at,updated_at",
                    self.url
                ))
                .header("apikey", &self.key)
                .header("Authorization", format!("Bearer {token}"))
                .send()
                .await
            {
                if let Ok(mut shared) = resp.json::<Vec<Value>>().await {
                    rows.append(&mut shared);
                }
            }
        }

        if rows.is_empty() {
            return Vec::new();
        }

        // Batch fetch all tracks for these playlists
        let all_ids: Vec<String> = rows
            .iter()
            .filter_map(|r| r.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .collect();
        let mut tracks_by_pl: HashMap<String, Vec<(i64, Track)>> = HashMap::new();
        if !all_ids.is_empty() {
            let in_clause = all_ids.join(",");
            if let Ok(resp) = self
                .http
                .get(format!(
                    "{}/rest/v1/cloud_playlist_tracks?playlist_id=in.({in_clause})&select=playlist_id,track,position&order=position.asc",
                    self.url
                ))
                .header("apikey", &self.key)
                .header("Authorization", format!("Bearer {token}"))
                .send()
                .await
            {
                if let Ok(trows) = resp.json::<Vec<Value>>().await {
                    for tr in trows {
                        let Some(pid) = tr.get("playlist_id").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        let pos = tr.get("position").and_then(|v| v.as_i64()).unwrap_or(0);
                        if let Some(track) = tr
                            .get("track")
                            .cloned()
                            .and_then(|v| serde_json::from_value::<Track>(v).ok())
                        {
                            tracks_by_pl
                                .entry(pid.to_string())
                                .or_default()
                                .push((pos, track));
                        }
                    }
                }
            }
        }

        let mut out = Vec::new();
        for row in rows {
            let Some(id) = row.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            let name = row
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Playlist")
                .to_string();
            let desc = row
                .get("description")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let is_public = row
                .get("is_public")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let invite_code = row
                .get("invite_code")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let owner_id = row.get("owner_id").and_then(|v| v.as_str()).unwrap_or("");
            let role = if owner_id == uid {
                "owner".to_string()
            } else {
                collab_roles
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| "viewer".to_string())
            };

            let mut pairs = tracks_by_pl.remove(id).unwrap_or_default();
            pairs.sort_by_key(|(pos, _)| *pos);
            let mut tracks: Vec<Track> = pairs.into_iter().map(|(_, t)| t).collect();
            tracks.dedup_by(|a, b| a.id == b.id);

            let art = tracks.first().and_then(|t| t.artwork_url.clone());
            let pl = Playlist {
                id: id.to_string(),
                name,
                description: desc,
                created_at: 0,
                updated_at: 0,
                track_count: tracks.len(),
                artwork_url: art,
                is_public,
                role,
                invite_code,
            };
            out.push((pl, tracks));
        }
        out
    }

    pub async fn create_cloud_playlist(
        &self,
        token: &str,
        uid: &str,
        name: &str,
        description: Option<&str>,
    ) -> Result<Playlist, String> {
        let resp = self
            .http
            .post(format!("{}/rest/v1/cloud_playlists", self.url))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .header("Prefer", "return=representation")
            .json(&json!({
                "owner_id": uid,
                "name": name.trim(),
                "description": description,
                "is_public": true,
                "invite_code": make_invite_code(),
            }))
            .send()
            .await
            .map_err(|e| format!("Ağ hatası: {e}"))?;

        if !resp.status().is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err(format!("Liste oluşturulamadı: {txt}"));
        }
        let arr: Vec<Value> = resp.json().await.map_err(|e| e.to_string())?;
        let row = arr.into_iter().next().ok_or("Boş yanıt")?;
        Ok(Playlist {
            id: row
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            name: row
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(name)
                .to_string(),
            description: row
                .get("description")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            created_at: 0,
            updated_at: 0,
            track_count: 0,
            artwork_url: None,
            is_public: true,
            role: "owner".to_string(),
            invite_code: row
                .get("invite_code")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
        })
    }

    pub async fn delete_cloud_playlist(&self, token: &str, playlist_id: &str) -> Result<(), String> {
        let resp = self
            .http
            .delete(format!(
                "{}/rest/v1/cloud_playlists?id=eq.{}",
                self.url,
                urlencoding::encode(playlist_id)
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err("Bulut çalma listesi silinemedi".to_string());
        }
        Ok(())
    }

    pub async fn rename_cloud_playlist(
        &self,
        token: &str,
        playlist_id: &str,
        name: &str,
    ) -> Result<(), String> {
        let resp = self
            .http
            .patch(format!(
                "{}/rest/v1/cloud_playlists?id=eq.{}",
                self.url,
                urlencoding::encode(playlist_id)
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .json(&json!({ "name": name.trim() }))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err("Çalma listesi yeniden adlandırılamadı".to_string());
        }
        Ok(())
    }

    pub async fn set_cloud_playlist_visibility(
        &self,
        token: &str,
        playlist_id: &str,
        is_public: bool,
    ) -> Result<(), String> {
        let resp = self
            .http
            .patch(format!(
                "{}/rest/v1/cloud_playlists?id=eq.{}",
                self.url,
                urlencoding::encode(playlist_id)
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .json(&json!({ "is_public": is_public }))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err("Görünürlük değiştirilemedi".to_string());
        }
        Ok(())
    }

    pub async fn regenerate_cloud_invite(
        &self,
        token: &str,
        playlist_id: &str,
    ) -> Result<String, String> {
        let code = make_invite_code();
        let resp = self
            .http
            .patch(format!(
                "{}/rest/v1/cloud_playlists?id=eq.{}",
                self.url,
                urlencoding::encode(playlist_id)
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Type", "application/json")
            .json(&json!({ "invite_code": code }))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err("Davet kodu yenilenemedi".to_string());
        }
        Ok(code)
    }

    pub async fn remove_track_from_cloud_playlist(
        &self,
        token: &str,
        playlist_id: &str,
        track_id: &str,
    ) -> Result<(), String> {
        let resp = self
            .http
            .delete(format!(
                "{}/rest/v1/cloud_playlist_tracks?playlist_id=eq.{}&track_id=eq.{}",
                self.url,
                urlencoding::encode(playlist_id),
                urlencoding::encode(track_id)
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err("Şarkı listeden kaldırılamadı".to_string());
        }
        Ok(())
    }

    pub async fn invite_collaborator(
        &self,
        token: &str,
        playlist_id: &str,
        username: &str,
        role: &str,
    ) -> Result<(), String> {
        let clean = username.trim().trim_start_matches('@');
        let lookup = self
            .http
            .get(format!(
                "{}/rest/v1/profiles?username=ilike.{}&select=id",
                self.url,
                urlencoding::encode(clean)
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send()
            .await
            .map_err(|e| format!("Ağ hatası: {e}"))?;
        let rows: Vec<Value> = lookup.json().await.unwrap_or_default();
        let target_id = rows
            .first()
            .and_then(|r| r.get("id"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("@{clean} kullanıcısı bulunamadı"))?;

        let resp = self
            .http
            .post(format!("{}/rest/v1/cloud_playlist_collaborators", self.url))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .header("Prefer", "resolution=merge-duplicates")
            .json(&json!({
                "playlist_id": playlist_id,
                "user_id": target_id,
                "role": role,
            }))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err("Davet gönderilemedi".to_string());
        }
        Ok(())
    }

    pub async fn add_tracks_to_cloud_playlist(
        &self,
        token: &str,
        playlist_id: &str,
        tracks: &[Track],
        start_pos: usize,
    ) -> Result<(), String> {
        if tracks.is_empty() {
            return Ok(());
        }
        let payload: Vec<Value> = tracks
            .iter()
            .enumerate()
            .map(|(i, tr)| {
                json!({
                    "playlist_id": playlist_id,
                    "track_id": tr.id,
                    "track": tr,
                    "position": (start_pos + i) as i64,
                })
            })
            .collect();
        let resp = self
            .http
            .post(format!("{}/rest/v1/cloud_playlist_tracks", self.url))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .header("Prefer", "resolution=ignore-duplicates")
            .json(&payload)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err(format!("Şarkı listeye eklenemedi: {txt}"));
        }
        Ok(())
    }

    pub async fn join_playlist_by_code(&self, token: &str, code: &str) -> Result<String, String> {
        let resp = self
            .http
            .post(format!(
                "{}/rest/v1/rpc/join_cloud_playlist_by_code",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .json(&json!({ "p_code": code.trim().to_uppercase() }))
            .send()
            .await
            .map_err(|e| format!("Ağ hatası: {e}"))?;
        if !resp.status().is_success() {
            return Err("Geçersiz veya süresi dolmuş davet kodu".to_string());
        }
        let val: Value = resp.json().await.map_err(|e| e.to_string())?;
        val.as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| "Liste bulunamadı".to_string())
    }

    pub async fn search_users(&self, token: &str, uid: &str, query: &str) -> Vec<PublicUser> {
        let clean = query.trim().trim_start_matches('@');
        let endpoint = if clean.is_empty() {
            format!(
                "{}/rest/v1/profiles?id=neq.{uid}&select=*&order=created_at.desc&limit=20",
                self.url
            )
        } else {
            let enc = urlencoding::encode(clean);
            format!(
                "{}/rest/v1/profiles?id=neq.{uid}&or=(username.ilike.*{enc}*,display_name.ilike.*{enc}*)&select=*&limit=20",
                self.url
            )
        };
        let Ok(resp) = self
            .http
            .get(&endpoint)
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send()
            .await
        else {
            return Vec::new();
        };
        let Ok(rows) = resp.json::<Vec<Value>>().await else {
            return Vec::new();
        };
        let my_following = self.fetch_following_ids(token, uid).await;
        rows.into_iter()
            .filter_map(|r| parse_public_user(&r, &my_following))
            .collect()
    }

    async fn fetch_following_ids(
        &self,
        token: &str,
        uid: &str,
    ) -> std::collections::HashSet<String> {
        let Ok(resp) = self
            .http
            .get(format!(
                "{}/rest/v1/follows?follower_id=eq.{uid}&select=following_id",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send()
            .await
        else {
            return std::collections::HashSet::new();
        };
        let Ok(rows) = resp.json::<Vec<Value>>().await else {
            return std::collections::HashSet::new();
        };
        rows.into_iter()
            .filter_map(|r| {
                r.get("following_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            })
            .collect()
    }

    pub async fn fetch_friend_activity(
        &self,
        token: &str,
        uid: &str,
    ) -> Vec<FriendActivityItem> {
        let following_set = self.fetch_following_ids(token, uid).await;
        if following_set.is_empty() {
            return Vec::new();
        }
        let ids: Vec<String> = following_set.iter().cloned().collect();
        let in_clause = ids.join(",");

        let prof_fut = self
            .http
            .get(format!(
                "{}/rest/v1/profiles?id=in.({in_clause})&select=*",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send();

        let rec_fut = self
            .http
            .get(format!(
                "{}/rest/v1/user_recent?user_id=in.({in_clause})&select=user_id,track,played_at&order=played_at.desc&limit=60",
                self.url
            ))
            .header("apikey", &self.key)
            .header("Authorization", format!("Bearer {token}"))
            .send();

        let (prof_res, rec_res) = tokio::join!(prof_fut, rec_fut);
        let prof_rows: Vec<Value> = match prof_res {
            Ok(r) => r.json().await.unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        let rec_rows: Vec<Value> = match rec_res {
            Ok(r) => r.json().await.unwrap_or_default(),
            Err(_) => Vec::new(),
        };

        let mut latest_by_user: HashMap<String, Track> = HashMap::new();
        for row in rec_rows {
            let Some(fuid) = row.get("user_id").and_then(|v| v.as_str()) else {
                continue;
            };
            if latest_by_user.contains_key(fuid) {
                continue;
            }
            if let Some(tr) = row
                .get("track")
                .cloned()
                .and_then(|v| serde_json::from_value::<Track>(v).ok())
            {
                latest_by_user.insert(fuid.to_string(), tr);
            }
        }

        prof_rows
            .into_iter()
            .filter_map(|r| parse_public_user(&r, &following_set))
            .map(|u| {
                let last_track = latest_by_user.remove(&u.id);
                FriendActivityItem {
                    user: u,
                    last_track,
                    played_at: None,
                }
            })
            .collect()
    }

    pub async fn set_follow(
        &self,
        token: &str,
        uid: &str,
        target_id: &str,
        follow: bool,
    ) -> Result<(), String> {
        let resp = if follow {
            self.http
                .post(format!("{}/rest/v1/follows", self.url))
                .header("apikey", &self.key)
                .header("Authorization", format!("Bearer {token}"))
                .header("Prefer", "resolution=merge-duplicates")
                .json(&json!({ "follower_id": uid, "following_id": target_id }))
                .send()
                .await
        } else {
            self.http
                .delete(format!(
                    "{}/rest/v1/follows?follower_id=eq.{uid}&following_id=eq.{}",
                    self.url,
                    urlencoding::encode(target_id)
                ))
                .header("apikey", &self.key)
                .header("Authorization", format!("Bearer {token}"))
                .send()
                .await
        }
        .map_err(|e| format!("Ağ hatası: {e}"))?;

        if !resp.status().is_success() {
            return Err("Takip işlemi başarısız".to_string());
        }
        Ok(())
    }
}

fn parse_public_user(
    row: &Value,
    my_following: &std::collections::HashSet<String>,
) -> Option<PublicUser> {
    let id = row.get("id").and_then(|v| v.as_str())?.to_string();
    let username = row
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("user")
        .to_string();
    let display_name = row
        .get("display_name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&username)
        .to_string();
    let avatar_color = row
        .get("avatar_color")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("#7c5cff")
        .to_string();
    let avatar_url = row
        .get("avatar_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let banner_url = row
        .get("banner_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let bio = row
        .get("bio")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let is_following = my_following.contains(&id);
    Some(PublicUser {
        id,
        username,
        display_name,
        avatar_color,
        avatar_url,
        banner_url,
        bio,
        created_at: 0,
        followers_count: 0,
        following_count: 0,
        is_following,
    })
}

fn parse_auth_session(body: &Value) -> Result<CloudSession, String> {
    let access_token = body
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing access_token".to_string())?
        .to_string();
    let refresh_token = body
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let expires_in = body
        .get("expires_in")
        .and_then(|v| v.as_u64())
        .unwrap_or(3600);
    let user = body
        .get("user")
        .ok_or_else(|| "Missing user object".to_string())?;
    let user_id = user
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let email = user
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let created_at = user
        .get("created_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let meta = user.get("user_metadata");
    let username = meta
        .and_then(|m| m.get("username"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| email.split('@').next().unwrap_or("user").to_string());
    let display_name = meta
        .and_then(|m| m.get("display_name"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| username.clone());

    Ok(CloudSession {
        access_token,
        refresh_token,
        expires_at_ms: now_ms() + expires_in * 1000,
        user_id,
        email,
        username,
        display_name,
        bio: String::new(),
        avatar_url: None,
        banner_url: None,
        avatar_color: default_avatar_color(),
        created_at,
    })
}
