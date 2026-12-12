use serde::{Deserialize, Serialize};

/// A playable track. `id` is stable across restarts so likes, playlists and
/// history survive app updates.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_id: Option<String>,
    pub artist_id: Option<String>,
    pub duration: f64,
    pub stream_url: String,
    pub artwork_url: Option<String>,
    /// "youtube" | "local"
    pub source: String,
    pub license: Option<String>,
    pub source_url: Option<String>,
    pub track_number: Option<i64>,
    pub year: Option<String>,
    pub format: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub track_count: usize,
    pub artwork_url: Option<String>,
    pub is_public: bool,
    pub role: String,
    pub invite_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistCollaborator {
    pub user: PublicUser,
    pub role: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetail {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
    pub collaborators: Vec<PlaylistCollaborator>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeLocal {
    pub recently_played: Vec<Track>,
    pub playlists: Vec<Playlist>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub volume: f64,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: String,
    pub last_track_id: Option<String>,
}

/// A local account. Passwords are never stored in the clear — only a salted
/// SHA-256 digest produced by [`crate::auth`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub avatar_color: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub bio: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicUser {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub avatar_color: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub bio: Option<String>,
    pub created_at: i64,
    pub followers_count: usize,
    pub following_count: usize,
    pub is_following: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopArtist {
    pub name: String,
    pub artist_id: Option<String>,
    pub artwork_url: Option<String>,
    pub play_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInsights {
    pub top_tracks: Vec<Track>,
    pub top_artists: Vec<TopArtist>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendActivityItem {
    pub user: PublicUser,
    pub last_track: Option<Track>,
    pub played_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicProfileDetail {
    pub user: PublicUser,
    pub playlists: Vec<Playlist>,
    pub top_tracks: Vec<Track>,
    pub top_artists: Vec<TopArtist>,
    pub likes_count: usize,
    pub plays_count: usize,
}

/// What the frontend gets back after a successful sign-in / sign-up.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub user: User,
    /// Opaque token the frontend sends back with every user-scoped command.
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPlaybackState {
    pub queue: Vec<Track>,
    pub current_index: usize,
    pub position_secs: f64,
    pub shuffle: bool,
    pub repeat: String,
    pub volume: f32,
    pub updated_at_ms: u64,
}
