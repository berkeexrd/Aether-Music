//! Core application state, Tokio async task bridge, playback queue, and UI loop.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use parking_lot::Mutex;
use rusqlite::Connection;
use tokio::io::AsyncWriteExt;

use crate::core::audio_cache::{CacheConfigUpdate, CacheStats, DiskAudioCache};
use crate::core::audio_devices::{list_audio_outputs, set_default_audio_output, AudioOutputDevice};
use crate::core::audio_engine::{probe_file_decodable, EqSettings, NativeAudioEngine};
use crate::core::db;
use crate::core::discord::{DiscordActivityInput, DiscordRpc};
use crate::core::i18n::Language;
use crate::core::innertube::{
    AlbumDetailResponse, ArtistDetailResponse, DiscoverResponse, GenrePageResponse, HomeResponse,
    InnerTubeEngine, PlaylistImportResponse, RecommendationsResponse, SearchAllResponse, YtSong,
};
use crate::core::local_files::{pick_audio_files, pick_audio_folder, scan_local_file};
use crate::core::lyrics::{Lyrics, LyricsClient};
use crate::core::models::{
    FriendActivityItem, Playlist, PlaylistDetail, PublicUser, SavedPlaybackState, TopArtist, Track,
};
use crate::core::realtime::{
    desktop_device_id, generate_jam_code, spawn_connect_hub, spawn_jam_room, ConnectCmd,
    ConnectDevice, JamCmd, JamRoomState, JamTrack, RealtimeEvent,
};
use crate::core::supabase::{CloudProfileStats, CloudSession, CloudSyncBundle, SupabaseCloud};
use crate::ui::images::ImageCache;
use crate::ui::theme::{AccentPreset, Theme};

const AETHER_RADIO_AD_MP3: &[u8] = include_bytes!("../assets/aether_reklam.mp3");
const AETHER_RADIO_AD_SECS: f64 = 21.87;

#[derive(Debug, Clone)]
pub enum HomeShortcutKind {
    LikedSongs,
    Playlist { id: String },
    Artist { id: Option<String>, name: String },
    Station { id: String },
    Track(Track),
}

#[derive(Debug, Clone)]
pub struct HomeShortcut {
    pub key: String,
    pub title: String,
    pub artwork_url: Option<String>,
    pub kind: HomeShortcutKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Home,
    Search,
    Discover,
    Library,
    Liked,
    Recent,
    Local,
    Profile,
    Settings,
    Album(String),
    Artist(String),
    Genre(String),
    Playlist(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideDrawer {
    None,
    Lyrics,
    Queue,
    Equalizer,
    Outputs,
    Canvas,
    Friends,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Debug, Clone)]
pub enum SidebarMenuTarget {
    Playlist(Playlist),
    Library(&'static str),
}

#[derive(Debug, Clone)]
pub enum ModalState {
    None,
    Auth,
    CreatePlaylist { name: String },
    ImportPlaylist { url: String, busy: bool },
    JoinByCode { code: String, busy: bool },
    AddToPlaylist { track: Track },
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub is_error: bool,
    pub expires_at: Instant,
}

#[derive(Debug, Clone)]
pub struct SyncedLyricLine {
    pub time_secs: f64,
    pub text: String,
}

pub enum AsyncEvent {
    HomeLoaded(Result<HomeResponse, String>),
    RecsLoaded(Result<RecommendationsResponse, String>),
    MoodGenreLoaded(String, Result<GenrePageResponse, String>),
    SearchLoaded(String, Result<SearchAllResponse, String>),
    DiscoverLoaded(Result<DiscoverResponse, String>),
    AlbumLoaded(String, Result<AlbumDetailResponse, String>),
    ArtistLoaded(String, Result<ArtistDetailResponse, String>),
    GenreLoaded(String, Result<GenrePageResponse, String>),
    RadioLoaded {
        seed_video_id: String,
        tracks: Result<Vec<Track>, String>,
    },
    LyricsLoaded(String, Option<Lyrics>),
    AudioReady {
        load_id: u64,
        track: Track,
        path: PathBuf,
        duration_hint: f64,
    },
    AudioFailed {
        load_id: u64,
        error: String,
    },
    PlaylistImported(Result<PlaylistImportResponse, String>),
    CloudSignedIn(Result<CloudSession, String>),
    CloudSignedUp(Result<(Option<CloudSession>, String), String>),
    CloudSynced(CloudSyncBundle),
    ProfileUpdated(Result<CloudSession, String>),
    JoinedCode(Result<String, String>),
    CloudPlaylistCreated(Result<Playlist, String>),
    FriendsLoaded(Vec<FriendActivityItem>),
    UsersSearched(Vec<PublicUser>),
    FollowToggled(Result<(String, bool), String>),
    InviteRegenerated(String, Result<String, String>),
    CollaboratorInvited(Result<String, String>),
}

pub fn song_to_track(s: &YtSong) -> Track {
    Track {
        id: format!("youtube:{}", s.video_id),
        title: s.title.clone(),
        artist: s.artist.clone(),
        album: s.album.clone().unwrap_or_else(|| "YouTube Music".to_string()),
        album_id: s.album_id.clone(),
        artist_id: s.artist_id.clone(),
        duration: s.duration,
        stream_url: String::new(),
        artwork_url: s.thumbnail.clone(),
        source: "youtube".to_string(),
        license: None,
        source_url: Some(format!("https://www.youtube.com/watch?v={}", s.video_id)),
        track_number: None,
        year: None,
        format: Some("audio".to_string()),
    }
}

pub fn video_id_of(t: &Track) -> Option<&str> {
    t.id.strip_prefix("youtube:")
}

pub fn parse_lrc(raw: &str) -> Vec<SyncedLyricLine> {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some(end_bracket) = trimmed.find(']') else {
            continue;
        };
        let ts = &trimmed[1..end_bracket];
        let text = trimmed[end_bracket + 1..].trim();
        if text.is_empty() {
            continue;
        }
        let Some((m_str, s_str)) = ts.split_once(':') else {
            continue;
        };
        if let (Ok(m), Ok(s)) = (m_str.parse::<f64>(), s_str.parse::<f64>()) {
            lines.push(SyncedLyricLine {
                time_secs: m * 60.0 + s,
                text: text.to_string(),
            });
        }
    }
    lines
}

pub struct AetherApp {
    pub rt: tokio::runtime::Runtime,
    pub db: Arc<Mutex<Connection>>,
    pub innertube: Arc<InnerTubeEngine>,
    pub disk_cache: Arc<DiskAudioCache>,
    pub audio: NativeAudioEngine,
    pub lyrics_client: Arc<LyricsClient>,
    pub discord: DiscordRpc,
    pub supabase: Arc<SupabaseCloud>,
    pub images: ImageCache,

    pub ev_tx: Sender<AsyncEvent>,
    pub ev_rx: Receiver<AsyncEvent>,

    // Theme, Audio & Mixing preferences
    pub lang: Language,
    pub accent: AccentPreset,
    pub quality: String,
    pub crossfade_secs: f32,
    pub automix: bool,
    pub autoplay: bool,
    pub discord_enabled: bool,
    pub discord_show_timestamps: bool,
    pub discord_show_buttons: bool,
    pub eq: EqSettings,

    // Navigation
    pub route: Route,
    pub back_stack: Vec<Route>,
    pub forward_stack: Vec<Route>,
    pub drawer: SideDrawer,
    pub sidebar_collapsed: bool,
    pub modal: ModalState,
    pub toasts: Vec<Toast>,
    pub focus_search: bool,

    // Playback queue & Dual-Deck Crossfade
    pub queue: Vec<Track>,
    pub current_index: Option<usize>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub loading_audio: bool,
    pub active_load_id: u64,
    pub active_audio_seq: u64,
    pub last_handled_finish_seq: u64,
    pub auto_crossfaded_seq: u64,
    pub pending_crossfade_secs: f64,
    pub last_discord_sync: Instant,

    // Hourly Aether FM parody radio bumper + seamless DJ crossfade
    pub radio_ad_enabled: bool,
    pub radio_ad_playing: bool,
    pub radio_ad_seq: u64,
    pub radio_ad_next_ready: Option<(PathBuf, Track, f64)>,
    pub listening_since_ad_secs: f64,
    pub last_listen_tick: Instant,
    pub force_next_radio_ad: bool,

    // Persistent playback resume (local SQLite + Supabase cloud cross-device)
    pub has_loaded_audio_this_session: bool,
    pub restored_position_secs: f64,
    pub local_playback_updated_ms: u64,
    pub last_local_playback_save: Instant,
    pub last_cloud_pos_sync: Instant,
    pub last_connect_presence_push: Instant,

    // Home / Search / Discover / Details
    pub home: Option<HomeResponse>,
    pub home_recs: Option<RecommendationsResponse>,
    pub home_shortcuts: Vec<HomeShortcut>,
    pub active_shortcut_key: Option<String>,
    pub home_loading: bool,
    pub home_error: Option<String>,
    pub active_mood: Option<String>,
    pub mood_genre_data: Option<GenrePageResponse>,
    pub context_menu: Option<(egui::Pos2, Track)>,
    pub sidebar_menu: Option<(egui::Pos2, SidebarMenuTarget)>,
    pub renaming_playlist_id: Option<String>,
    pub rename_playlist_buf: String,
    pub playlist_editing: bool,
    pub playlist_rename_buf: String,
    pub playlist_share_open: bool,
    pub collab_invite_user: String,
    pub collab_invite_role: String,

    // Social / Friend Activity
    pub friend_activity: Vec<FriendActivityItem>,
    pub user_search_query: String,
    pub user_search_results: Vec<PublicUser>,
    pub friends_loading: bool,

    pub search_query: String,
    pub search_dirty_at: Option<Instant>,
    pub search_results: Option<SearchAllResponse>,
    pub search_loading: bool,
    pub search_history: Vec<String>,

    pub discover_genre: Option<String>,
    pub discover_sort: String,
    pub discover_data: Option<DiscoverResponse>,
    pub discover_loading: bool,

    pub album_detail: Option<AlbumDetailResponse>,
    pub album_loading: bool,
    pub artist_detail: Option<ArtistDetailResponse>,
    pub artist_loading: bool,
    pub genre_detail: Option<GenrePageResponse>,
    pub genre_loading: bool,
    pub playlist_detail: Option<PlaylistDetail>,

    // Lyrics
    pub current_lyrics: Option<Lyrics>,
    pub parsed_synced_lyrics: Vec<SyncedLyricLine>,
    pub lyrics_track_id: Option<String>,
    pub lyrics_loading: bool,
    pub last_lyrics_active_idx: Option<usize>,

    // Connect (Multi-Device PC <-> Android) & Jam (Listen Along)
    pub rt_ev_tx: Sender<RealtimeEvent>,
    pub rt_ev_rx: Receiver<RealtimeEvent>,
    pub device_id: String,
    pub connect_tx: Option<tokio::sync::mpsc::UnboundedSender<ConnectCmd>>,
    pub connect_devices: Vec<ConnectDevice>,
    pub jam_tx: Option<tokio::sync::mpsc::UnboundedSender<JamCmd>>,
    pub jam_room: Option<JamRoomState>,
    pub jam_code_input: String,
    pub route_changed_at: Instant,
    pub pending_seek_secs: f64,

    // Library (SQLite)
    pub liked_tracks: Vec<Track>,
    pub liked_ids: HashSet<String>,
    pub recent_tracks: Vec<Track>,
    pub local_tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,

    // Audio Outputs & Cache Stats
    pub audio_outputs: Vec<AudioOutputDevice>,
    pub cache_stats: CacheStats,

    // Cloud Account & Profile
    pub cloud_session: Option<CloudSession>,
    pub cloud_stats: CloudProfileStats,
    pub cloud_top_artists: Vec<TopArtist>,
    pub cloud_playlist_tracks: HashMap<String, Vec<Track>>,
    pub auth_is_signup: bool,
    pub auth_email: String,
    pub auth_username: String,
    pub auth_display_name: String,
    pub auth_password: String,
    pub auth_busy: bool,
    pub auth_message: Option<String>,
    pub profile_editing: bool,
    pub edit_display_name: String,
    pub edit_bio: String,
    pub edit_avatar_color: String,
    pub profile_busy: bool,
}

impl AetherApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        crate::ui::typography::install_fonts(&cc.egui_ctx);
        let theme = Theme::from_accent(AccentPreset::Violet);
        theme.apply_to_ctx(&cc.egui_ctx);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .expect("tokio runtime");

        let conn = db::open().expect("failed to open Aether SQLite database");
        let db = Arc::new(Mutex::new(conn));
        let innertube = Arc::new(InnerTubeEngine::new());
        let disk_cache = Arc::new(DiskAudioCache::new());
        let audio = NativeAudioEngine::new();
        let lyrics_client = Arc::new(LyricsClient::new());
        let discord = DiscordRpc::new();
        let supabase = Arc::new(SupabaseCloud::new());

        let (ev_tx, ev_rx) = mpsc::channel();
        let (rt_ev_tx, rt_ev_rx) = mpsc::channel();
        let device_id = desktop_device_id();
        let cache_stats = disk_cache.stats();
        let audio_outputs = list_audio_outputs().unwrap_or_default();
        let cloud_session = SupabaseCloud::load_persisted_session();

        let mut app = Self {
            rt,
            db,
            innertube,
            disk_cache,
            audio,
            lyrics_client,
            discord,
            supabase,
            images: ImageCache::new(),
            ev_tx,
            ev_rx,
            lang: Language::Tr,
            accent: AccentPreset::Violet,
            quality: "high".to_string(),
            crossfade_secs: 4.0,
            automix: true,
            autoplay: true,
            discord_enabled: true,
            discord_show_timestamps: true,
            discord_show_buttons: true,
            eq: EqSettings::default(),
            route: Route::Home,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            drawer: SideDrawer::None,
            sidebar_collapsed: false,
            modal: ModalState::None,
            toasts: Vec::new(),
            focus_search: false,
            queue: Vec::new(),
            current_index: None,
            shuffle: false,
            repeat: RepeatMode::Off,
            loading_audio: false,
            active_load_id: 0,
            active_audio_seq: 0,
            last_handled_finish_seq: 0,
            auto_crossfaded_seq: 0,
            pending_crossfade_secs: 0.0,
            last_discord_sync: Instant::now() - Duration::from_secs(10),
            radio_ad_enabled: true,
            radio_ad_playing: false,
            radio_ad_seq: 0,
            radio_ad_next_ready: None,
            listening_since_ad_secs: 0.0,
            last_listen_tick: Instant::now(),
            force_next_radio_ad: false,
            has_loaded_audio_this_session: false,
            restored_position_secs: 0.0,
            local_playback_updated_ms: 0,
            last_local_playback_save: Instant::now(),
            last_cloud_pos_sync: Instant::now(),
            last_connect_presence_push: Instant::now(),
            home: None,
            home_recs: None,
            home_shortcuts: Vec::new(),
            active_shortcut_key: None,
            home_loading: true,
            home_error: None,
            active_mood: None,
            mood_genre_data: None,
            context_menu: None,
            sidebar_menu: None,
            renaming_playlist_id: None,
            rename_playlist_buf: String::new(),
            playlist_editing: false,
            playlist_rename_buf: String::new(),
            playlist_share_open: false,
            collab_invite_user: String::new(),
            collab_invite_role: "editor".to_string(),
            friend_activity: Vec::new(),
            user_search_query: String::new(),
            user_search_results: Vec::new(),
            friends_loading: false,
            search_query: String::new(),
            search_dirty_at: None,
            search_results: None,
            search_loading: false,
            search_history: Vec::new(),
            discover_genre: None,
            discover_sort: "popular".to_string(),
            discover_data: None,
            discover_loading: false,
            album_detail: None,
            album_loading: false,
            artist_detail: None,
            artist_loading: false,
            genre_detail: None,
            genre_loading: false,
            playlist_detail: None,
            current_lyrics: None,
            parsed_synced_lyrics: Vec::new(),
            lyrics_track_id: None,
            lyrics_loading: false,
            last_lyrics_active_idx: None,
            rt_ev_tx,
            rt_ev_rx,
            device_id,
            connect_tx: None,
            connect_devices: Vec::new(),
            jam_tx: None,
            jam_room: None,
            jam_code_input: String::new(),
            route_changed_at: Instant::now(),
            pending_seek_secs: 0.0,
            liked_tracks: Vec::new(),
            liked_ids: HashSet::new(),
            recent_tracks: Vec::new(),
            local_tracks: Vec::new(),
            playlists: Vec::new(),
            audio_outputs,
            cache_stats,
            cloud_session,
            cloud_stats: CloudProfileStats::default(),
            cloud_top_artists: Vec::new(),
            cloud_playlist_tracks: HashMap::new(),
            auth_is_signup: false,
            auth_email: String::new(),
            auth_username: String::new(),
            auth_display_name: String::new(),
            auth_password: String::new(),
            auth_busy: false,
            auth_message: None,
            profile_editing: false,
            edit_display_name: String::new(),
            edit_bio: String::new(),
            edit_avatar_color: "#7c5cff".to_string(),
            profile_busy: false,
        };

        app.reload_local_db();
        app.restore_local_playback_state();
        app.fetch_home(&cc.egui_ctx);
        app.fetch_recommendations(&cc.egui_ctx);
        if app.cloud_session.is_some() {
            app.sync_cloud_library(&cc.egui_ctx);
            app.start_connect_hub(&cc.egui_ctx);
        }
        app
    }

    pub fn theme(&self) -> Theme {
        Theme::from_accent(self.accent)
    }

    pub fn toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toasts.push(Toast {
            message: msg.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn current_track(&self) -> Option<&Track> {
        let idx = self.current_index?;
        self.queue.get(idx)
    }

    fn now_epoch_ms() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    pub fn restore_local_playback_state(&mut self) {
        let raw = {
            let conn = self.db.lock();
            db::get_setting(&conn, "last_playback_state").ok().flatten()
        };
        let Some(text) = raw else {
            return;
        };
        let Ok(saved) = serde_json::from_str::<SavedPlaybackState>(&text) else {
            return;
        };
        if saved.queue.is_empty() {
            return;
        }
        let idx = saved.current_index.min(saved.queue.len() - 1);
        self.queue = saved.queue;
        self.current_index = Some(idx);
        self.shuffle = saved.shuffle;
        self.repeat = match saved.repeat.as_str() {
            "all" => RepeatMode::All,
            "one" => RepeatMode::One,
            _ => RepeatMode::Off,
        };
        self.audio.set_volume(saved.volume.clamp(0.0, 1.0));
        let max_dur = self.queue[idx].duration;
        self.restored_position_secs = if max_dur > 5.0 {
            saved.position_secs.clamp(0.0, (max_dur - 2.0).max(0.0))
        } else {
            saved.position_secs.max(0.0)
        };
        self.local_playback_updated_ms = saved.updated_at_ms;
        self.has_loaded_audio_this_session = false;
    }

    pub fn persist_playback_state(&mut self, push_cloud: bool) {
        let Some(cur_idx) = self.current_index else {
            return;
        };
        let Some(cur_track) = self.queue.get(cur_idx).cloned() else {
            return;
        };
        let pos = if self.has_loaded_audio_this_session && !self.radio_ad_playing {
            self.audio.snapshot().position_secs.max(0.0)
        } else {
            self.restored_position_secs.max(0.0)
        };
        self.restored_position_secs = pos;

        // Slice up to 40 tracks centered around current_index for fast SQLite save
        let start = cur_idx.saturating_sub(15);
        let end = (start + 40).min(self.queue.len());
        let saved_queue = self.queue[start..end].to_vec();
        let saved_idx = cur_idx - start;
        let now_ms = Self::now_epoch_ms();
        self.local_playback_updated_ms = now_ms;

        let state = SavedPlaybackState {
            queue: saved_queue,
            current_index: saved_idx,
            position_secs: pos,
            shuffle: self.shuffle,
            repeat: match self.repeat {
                RepeatMode::Off => "off".to_string(),
                RepeatMode::All => "all".to_string(),
                RepeatMode::One => "one".to_string(),
            },
            volume: self.audio.volume(),
            updated_at_ms: now_ms,
        };
        if let Ok(json) = serde_json::to_string(&state) {
            let conn = self.db.lock();
            let _ = db::set_setting(&conn, "last_playback_state", &json);
        }
        self.last_local_playback_save = Instant::now();

        if push_cloud && !self.radio_ad_playing {
            self.last_cloud_pos_sync = Instant::now();
            if let Some(sess) = self.cloud_session.clone() {
                let supa = Arc::clone(&self.supabase);
                self.rt.spawn(async move {
                    if let Some(fresh) = supa.ensure_fresh(&sess).await {
                        supa.save_playback_position(
                            &fresh.access_token,
                            &fresh.user_id,
                            &cur_track,
                            pos,
                        )
                        .await;
                    }
                });
            }
        }
    }

    fn persist_playback_state_on_exit(&mut self) {
        self.persist_playback_state(false);
        if self.radio_ad_playing {
            return;
        }
        let Some(cur_track) = self.current_track().cloned() else {
            return;
        };
        let Some(sess) = self.cloud_session.clone() else {
            return;
        };
        let pos = self.restored_position_secs.max(0.0);
        let supa = Arc::clone(&self.supabase);
        // Briefly flush final playback position to Supabase (max 1.5s so exit stays snappy!)
        let _ = self.rt.block_on(async move {
            let _ = tokio::time::timeout(Duration::from_millis(1500), async {
                if let Some(fresh) = supa.ensure_fresh(&sess).await {
                    supa.save_playback_position(
                        &fresh.access_token,
                        &fresh.user_id,
                        &cur_track,
                        pos,
                    )
                    .await;
                }
            })
            .await;
        });
    }

    pub fn reload_local_db(&mut self) {
        let conn = self.db.lock();
        let uid = "";
        self.liked_tracks = db::list_likes(&conn, uid).unwrap_or_default();
        self.liked_ids = self.liked_tracks.iter().map(|t| t.id.clone()).collect();
        self.recent_tracks = db::list_recent(&conn, uid, 40).unwrap_or_default();
        self.local_tracks = db::list_local_tracks(&conn).unwrap_or_default();
        self.playlists = db::list_playlists(&conn, uid).unwrap_or_default();
        self.search_history = db::list_search_history(&conn).unwrap_or_default();
        drop(conn);
        self.rebuild_home_shortcuts();
    }

    /// Spotify-style stable Home Shortcut Grid algorithm:
    /// Pinned collections (Liked Songs + user playlists) + Heavy-Rotation top artists
    /// + personalized radio stations, capped to 8 balanced tiles.
    /// Deliberately NOT recomputed on every single song skip so the Home grid never jumps!
    pub fn rebuild_home_shortcuts(&mut self) {
        let mut out: Vec<HomeShortcut> = Vec::with_capacity(8);
        let mut seen_keys: HashSet<String> = HashSet::new();
        let mut seen_titles: HashSet<String> = HashSet::new();

        let mut push_unique = |sc: HomeShortcut| {
            let t_norm = sc.title.trim().to_ascii_lowercase();
            if out.len() < 8
                && !t_norm.is_empty()
                && seen_keys.insert(sc.key.clone())
                && seen_titles.insert(t_norm)
            {
                out.push(sc);
            }
        };

        // 1. Pinned: Liked Songs (just like Spotify slot #1!)
        if !self.liked_tracks.is_empty() {
            push_unique(HomeShortcut {
                key: "liked".to_string(),
                title: crate::core::i18n::strings(self.lang).nav_liked.to_string(),
                artwork_url: None,
                kind: HomeShortcutKind::LikedSongs,
            });
        }

        // 2. User's active playlists (up to 3, prioritizing non-empty playlists)
        let mut sorted_pls = self.playlists.clone();
        sorted_pls.sort_by(|a, b| b.track_count.cmp(&a.track_count));
        for pl in sorted_pls.into_iter().take(3) {
            let art = pl.artwork_url.clone().or_else(|| {
                self.cloud_playlist_tracks
                    .get(&pl.id)
                    .and_then(|v| v.first())
                    .and_then(|t| t.artwork_url.clone())
            });
            push_unique(HomeShortcut {
                key: format!("pl:{}", pl.id),
                title: pl.name,
                artwork_url: art,
                kind: HomeShortcutKind::Playlist { id: pl.id },
            });
        }

        // 3. Heavy-Rotation Top Artists (stable cloud listening affinity, up to 3)
        for a in self.cloud_top_artists.iter().take(3) {
            push_unique(HomeShortcut {
                key: format!("artist:{}", a.name.to_ascii_lowercase()),
                title: a.name.clone(),
                artwork_url: a.artwork_url.clone(),
                kind: HomeShortcutKind::Artist {
                    id: a.artist_id.clone(),
                    name: a.name.clone(),
                },
            });
        }

        // 4. Personalized Radio Stations (from recommendations, up to 2)
        if let Some(ref recs) = self.home_recs {
            for st in recs.stations.iter().take(2) {
                push_unique(HomeShortcut {
                    key: format!("station:{}", st.id),
                    title: st.title.clone(),
                    artwork_url: st.artwork_url.clone(),
                    kind: HomeShortcutKind::Station { id: st.id.clone() },
                });
            }
        }

        // 5. Fill remaining slots up to 8 with unique-artist favorites (liked -> recent -> quick picks)
        let mut seen_artists: HashSet<String> = HashSet::new();
        for tr in self.liked_tracks.iter().chain(self.recent_tracks.iter()) {
            let a_low = tr.artist.trim().to_ascii_lowercase();
            if !a_low.is_empty() && !seen_artists.insert(a_low) {
                continue;
            }
            push_unique(HomeShortcut {
                key: format!("track:{}", tr.id),
                title: tr.title.clone(),
                artwork_url: tr.artwork_url.clone(),
                kind: HomeShortcutKind::Track(tr.clone()),
            });
        }

        if let Some(ref home) = self.home {
            for song in &home.quick_picks {
                let tr = song_to_track(song);
                push_unique(HomeShortcut {
                    key: format!("track:{}", tr.id),
                    title: tr.title.clone(),
                    artwork_url: tr.artwork_url.clone(),
                    kind: HomeShortcutKind::Track(tr),
                });
            }
        }

        self.home_shortcuts = out;
    }

    pub fn open_home_shortcut(&mut self, sc: &HomeShortcut, ctx: &egui::Context) {
        match &sc.kind {
            HomeShortcutKind::LikedSongs => self.navigate(Route::Liked, ctx),
            HomeShortcutKind::Playlist { id } => self.navigate(Route::Playlist(id.clone()), ctx),
            HomeShortcutKind::Artist { id, name } => {
                if let Some(aid) = id {
                    self.navigate(Route::Artist(aid.clone()), ctx);
                } else {
                    self.trigger_search(name.clone(), ctx);
                }
            }
            HomeShortcutKind::Station { id } => self.navigate(Route::Album(id.clone()), ctx),
            HomeShortcutKind::Track(tr) => {
                self.active_shortcut_key = Some(sc.key.clone());
                self.play_track(tr.clone(), None, ctx);
            }
        }
    }

    pub fn play_home_shortcut(&mut self, sc: &HomeShortcut, ctx: &egui::Context) {
        if self.active_shortcut_key.as_deref() == Some(sc.key.as_str())
            && self.current_track().is_some()
        {
            self.toggle_play_pause(ctx);
            return;
        }
        self.active_shortcut_key = None;
        match &sc.kind {
            HomeShortcutKind::LikedSongs => {
                if !self.liked_tracks.is_empty() {
                    let q = self.liked_tracks.clone();
                    self.play_queue(q, 0, ctx);
                    self.active_shortcut_key = Some(sc.key.clone());
                }
            }
            HomeShortcutKind::Playlist { id } => {
                let tracks = if let Some(cloud_tr) = self.cloud_playlist_tracks.get(id) {
                    cloud_tr.clone()
                } else {
                    let conn = self.db.lock();
                    db::get_playlist_detail(&conn, id)
                        .ok()
                        .flatten()
                        .map(|d| d.tracks)
                        .unwrap_or_default()
                };
                if !tracks.is_empty() {
                    self.play_queue(tracks, 0, ctx);
                    self.active_shortcut_key = Some(sc.key.clone());
                } else {
                    self.navigate(Route::Playlist(id.clone()), ctx);
                }
            }
            HomeShortcutKind::Artist { id, name } => {
                let low = name.to_ascii_lowercase();
                let mut matches: Vec<Track> = self
                    .liked_tracks
                    .iter()
                    .chain(self.recent_tracks.iter())
                    .filter(|t| t.artist.to_ascii_lowercase().contains(&low))
                    .cloned()
                    .collect();
                let mut dedup: HashSet<String> = HashSet::new();
                matches.retain(|t| dedup.insert(t.id.clone()));
                if !matches.is_empty() {
                    self.play_queue(matches, 0, ctx);
                    self.active_shortcut_key = Some(sc.key.clone());
                } else if let Some(aid) = id {
                    self.navigate(Route::Artist(aid.clone()), ctx);
                } else {
                    self.trigger_search(name.clone(), ctx);
                }
            }
            HomeShortcutKind::Station { id } => {
                if let Some(seed_vid) = id.strip_prefix("RDAMVM") {
                    let seed = song_to_track(&YtSong {
                        video_id: seed_vid.to_string(),
                        title: sc.title.clone(),
                        artist: String::new(),
                        album: None,
                        album_id: None,
                        artist_id: None,
                        duration: 0.0,
                        thumbnail: sc.artwork_url.clone(),
                    });
                    self.start_radio(&seed, ctx);
                    self.active_shortcut_key = Some(sc.key.clone());
                } else {
                    self.navigate(Route::Album(id.clone()), ctx);
                }
            }
            HomeShortcutKind::Track(tr) => {
                self.play_track(tr.clone(), None, ctx);
                self.active_shortcut_key = Some(sc.key.clone());
            }
        }
    }

    pub fn navigate(&mut self, next: Route, ctx: &egui::Context) {
        if self.route == next {
            return;
        }
        let prev = std::mem::replace(&mut self.route, next.clone());
        self.back_stack.push(prev);
        self.forward_stack.clear();
        self.route_changed_at = Instant::now();
        self.on_route_entered(&next, ctx);
    }

    pub fn go_back(&mut self, ctx: &egui::Context) {
        if let Some(prev) = self.back_stack.pop() {
            let cur = std::mem::replace(&mut self.route, prev.clone());
            self.forward_stack.push(cur);
            self.route_changed_at = Instant::now();
            self.on_route_entered(&prev, ctx);
        }
    }

    pub fn go_forward(&mut self, ctx: &egui::Context) {
        if let Some(next) = self.forward_stack.pop() {
            let cur = std::mem::replace(&mut self.route, next.clone());
            self.back_stack.push(cur);
            self.route_changed_at = Instant::now();
            self.on_route_entered(&next, ctx);
        }
    }

    fn on_route_entered(&mut self, route: &Route, ctx: &egui::Context) {
        match route {
            Route::Discover => {
                if self.discover_data.is_none() {
                    self.fetch_discover(ctx);
                }
            }
            Route::Album(id) => self.fetch_album(id.clone(), ctx),
            Route::Artist(id) => self.fetch_artist(id.clone(), ctx),
            Route::Genre(id) => self.fetch_genre(id.clone(), ctx),
            Route::Playlist(id) => {
                if let Some(tracks) = self.cloud_playlist_tracks.get(id) {
                    if let Some(pl) = self.playlists.iter().find(|p| p.id == *id) {
                        self.playlist_detail = Some(PlaylistDetail {
                            playlist: pl.clone(),
                            tracks: tracks.clone(),
                            collaborators: Vec::new(),
                        });
                    }
                } else {
                    let conn = self.db.lock();
                    self.playlist_detail = db::get_playlist_detail(&conn, id).ok().flatten();
                }
            }
            Route::Settings => {
                self.cache_stats = self.disk_cache.stats();
                self.audio_outputs = list_audio_outputs().unwrap_or_default();
            }
            _ => {}
        }
    }

    // --------------------------------------------------- Async Fetch Actions

    pub fn fetch_home(&mut self, ctx: &egui::Context) {
        self.home_loading = true;
        self.home_error = None;
        let engine = Arc::clone(&self.innertube);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = engine.get_home().await;
            let _ = tx.send(AsyncEvent::HomeLoaded(res));
            repaint.request_repaint();
        });
    }

    pub fn fetch_recommendations(&mut self, ctx: &egui::Context) {
        let seeds: Vec<String> = self
            .recent_tracks
            .iter()
            .filter_map(|t| video_id_of(t).map(|s| s.to_string()))
            .take(3)
            .collect();
        if seeds.is_empty() {
            return;
        }
        let engine = Arc::clone(&self.innertube);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = engine.get_recommendations(seeds).await;
            let _ = tx.send(AsyncEvent::RecsLoaded(res));
            repaint.request_repaint();
        });
    }

    pub fn select_mood(&mut self, mood: Option<(&str, &str)>, ctx: &egui::Context) {
        match mood {
            None => {
                self.active_mood = None;
                self.mood_genre_data = None;
            }
            Some((label, genre_id)) => {
                self.active_mood = Some(label.to_string());
                self.mood_genre_data = None;
                self.home_loading = true;
                let engine = Arc::clone(&self.innertube);
                let gid = genre_id.to_string();
                let lbl = label.to_string();
                let tx = self.ev_tx.clone();
                let repaint = ctx.clone();
                self.rt.spawn(async move {
                    let res = engine.get_genre_page(&gid).await;
                    let _ = tx.send(AsyncEvent::MoodGenreLoaded(lbl, res));
                    repaint.request_repaint();
                });
            }
        }
    }

    pub fn add_to_queue(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        let count = tracks.len();
        self.queue.extend(tracks);
        self.toast(format!("{count} şarkı sıraya eklendi"), false);
    }

    pub fn play_next(&mut self, track: Track) {
        let insert_at = self.current_index.map(|i| i + 1).unwrap_or(0).min(self.queue.len());
        self.queue.insert(insert_at, track.clone());
        self.toast(format!("\"{}\" sıradaki olarak eklendi", track.title), false);
    }

    pub fn fetch_friends(&mut self, ctx: &egui::Context) {
        let Some(sess) = self.cloud_session.clone() else {
            return;
        };
        self.friends_loading = true;
        let supa = Arc::clone(&self.supabase);
        let q = self.user_search_query.clone();
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            if let Some(fresh) = supa.ensure_fresh(&sess).await {
                let (act, users) = tokio::join!(
                    supa.fetch_friend_activity(&fresh.access_token, &fresh.user_id),
                    supa.search_users(&fresh.access_token, &fresh.user_id, &q),
                );
                let _ = tx.send(AsyncEvent::FriendsLoaded(act));
                let _ = tx.send(AsyncEvent::UsersSearched(users));
                repaint.request_repaint();
            }
        });
    }

    pub fn search_cloud_users(&mut self, ctx: &egui::Context) {
        let Some(sess) = self.cloud_session.clone() else {
            return;
        };
        let supa = Arc::clone(&self.supabase);
        let q = self.user_search_query.clone();
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            if let Some(fresh) = supa.ensure_fresh(&sess).await {
                let users = supa
                    .search_users(&fresh.access_token, &fresh.user_id, &q)
                    .await;
                let _ = tx.send(AsyncEvent::UsersSearched(users));
                repaint.request_repaint();
            }
        });
    }

    pub fn toggle_follow_user(&mut self, target_id: String, follow: bool, ctx: &egui::Context) {
        let Some(sess) = self.cloud_session.clone() else {
            return;
        };
        let supa = Arc::clone(&self.supabase);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = match supa.ensure_fresh(&sess).await {
                Some(fresh) => supa
                    .set_follow(&fresh.access_token, &fresh.user_id, &target_id, follow)
                    .await
                    .map(|()| (target_id, follow)),
                None => Err("Oturum yenilenemedi".to_string()),
            };
            let _ = tx.send(AsyncEvent::FollowToggled(res));
            repaint.request_repaint();
        });
    }

    pub fn trigger_search(&mut self, query: String, ctx: &egui::Context) {
        let q = query.trim().to_string();
        self.search_query = q.clone();
        if q.is_empty() {
            self.search_results = None;
            self.search_loading = false;
            return;
        }
        {
            let conn = self.db.lock();
            let _ = db::add_search_history(&conn, &q);
            self.search_history = db::list_search_history(&conn).unwrap_or_default();
        }
        self.search_loading = true;
        if self.route != Route::Search {
            self.navigate(Route::Search, ctx);
        }
        let engine = Arc::clone(&self.innertube);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = engine.search_all(&q, 24).await;
            let _ = tx.send(AsyncEvent::SearchLoaded(q, res));
            repaint.request_repaint();
        });
    }

    pub fn remove_search_history(&mut self, query: &str) {
        let conn = self.db.lock();
        let _ = db::delete_search_history_item(&conn, query);
        self.search_history = db::list_search_history(&conn).unwrap_or_default();
    }

    pub fn clear_search_history(&mut self) {
        let conn = self.db.lock();
        let _ = db::clear_search_history(&conn);
        self.search_history.clear();
    }

    pub fn fetch_discover(&mut self, ctx: &egui::Context) {
        self.discover_loading = true;
        let engine = Arc::clone(&self.innertube);
        let genre = self.discover_genre.clone();
        let sort = self.discover_sort.clone();
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = engine.get_discover(genre.as_deref(), Some(&sort), 1).await;
            let _ = tx.send(AsyncEvent::DiscoverLoaded(res));
            repaint.request_repaint();
        });
    }

    pub fn fetch_album(&mut self, id: String, ctx: &egui::Context) {
        self.album_loading = true;
        self.album_detail = None;
        let engine = Arc::clone(&self.innertube);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = engine.get_album_detail(&id).await;
            let _ = tx.send(AsyncEvent::AlbumLoaded(id, res));
            repaint.request_repaint();
        });
    }

    pub fn fetch_artist(&mut self, id: String, ctx: &egui::Context) {
        self.artist_loading = true;
        self.artist_detail = None;
        let engine = Arc::clone(&self.innertube);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = engine.get_artist_detail(&id).await;
            let _ = tx.send(AsyncEvent::ArtistLoaded(id, res));
            repaint.request_repaint();
        });
    }

    pub fn fetch_genre(&mut self, id: String, ctx: &egui::Context) {
        self.genre_loading = true;
        self.genre_detail = None;
        let engine = Arc::clone(&self.innertube);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = engine.get_genre_page(&id).await;
            let _ = tx.send(AsyncEvent::GenreLoaded(id, res));
            repaint.request_repaint();
        });
    }

    pub fn start_radio(&mut self, track: &Track, ctx: &egui::Context) {
        let Some(vid) = video_id_of(track) else {
            self.toast("Radyo sadece çevrimiçi şarkılarda desteklenir", true);
            return;
        };
        let vid = vid.to_string();
        let seed_vid = vid.clone();
        let engine = Arc::clone(&self.innertube);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.toast(format!("{} radyosu hazırlanıyor...", track.title), false);
        self.rt.spawn(async move {
            let res = engine
                .get_radio_tracks(&vid, 25)
                .await
                .map(|r| r.tracks.iter().map(song_to_track).collect());
            let _ = tx.send(AsyncEvent::RadioLoaded {
                seed_video_id: seed_vid,
                tracks: res,
            });
            repaint.request_repaint();
        });
    }

    pub fn fetch_lyrics_for(&mut self, track: &Track, ctx: &egui::Context) {
        if self.lyrics_track_id.as_deref() == Some(&track.id) {
            return;
        }
        self.lyrics_track_id = Some(track.id.clone());
        self.current_lyrics = None;
        self.parsed_synced_lyrics.clear();
        self.lyrics_loading = true;

        let client = Arc::clone(&self.lyrics_client);
        let tid = track.id.clone();
        let artist = track.artist.clone();
        let title = track.title.clone();
        let album = Some(track.album.clone());
        let dur = if track.duration > 0.0 { Some(track.duration) } else { None };
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let found = client
                .find(&artist, &title, album.as_deref(), dur)
                .await
                .ok()
                .flatten();
            let _ = tx.send(AsyncEvent::LyricsLoaded(tid, found));
            repaint.request_repaint();
        });
    }

    // --------------------------------------------------- Playback Controls

    pub fn play_queue(&mut self, tracks: Vec<Track>, start_idx: usize, ctx: &egui::Context) {
        if tracks.is_empty() {
            return;
        }
        let idx = start_idx.min(tracks.len() - 1);
        self.queue = tracks;
        self.current_index = Some(idx);
        self.load_current_track(ctx);
    }

    #[allow(dead_code)]
    pub fn play_track(&mut self, track: Track, context_queue: Option<Vec<Track>>, ctx: &egui::Context) {
        let base = context_queue.unwrap_or_else(|| self.queue.clone());
        if let Some(pos) = base.iter().position(|t| t.id == track.id) {
            self.play_queue(base, pos, ctx);
        } else {
            let mut next = base;
            next.push(track);
            let idx = next.len() - 1;
            self.play_queue(next, idx, ctx);
        }
    }

    fn ensure_radio_ad_file(&self) -> Option<PathBuf> {
        let path = self.disk_cache.dir().join("aether_fm_bumper_v1.mp3");
        let needs_write = match std::fs::metadata(&path) {
            Ok(md) => md.len() != AETHER_RADIO_AD_MP3.len() as u64,
            Err(_) => true,
        };
        if needs_write && std::fs::write(&path, AETHER_RADIO_AD_MP3).is_err() {
            return None;
        }
        Some(path)
    }

    pub fn trigger_radio_ad_preview(&mut self, ctx: &egui::Context) {
        self.radio_ad_playing = false;
        self.radio_ad_next_ready = None;
        self.force_next_radio_ad = true;
        if !self.queue.is_empty() {
            if let Some(cur) = self.current_index {
                let next_idx = if cur + 1 < self.queue.len() { cur + 1 } else { cur };
                self.current_index = Some(next_idx);
            } else {
                self.current_index = Some(0);
            }
            self.load_current_track(ctx);
        } else if let Some(first_recent) = self.recent_tracks.first().cloned() {
            self.play_queue(vec![first_recent], 0, ctx);
        } else if let Some(first_liked) = self.liked_tracks.first().cloned() {
            self.play_queue(vec![first_liked], 0, ctx);
        } else if let Some(ad_path) = self.ensure_radio_ad_file() {
            self.force_next_radio_ad = false;
            self.radio_ad_playing = true;
            self.radio_ad_seq =
                self.audio
                    .load_file_with_crossfade(ad_path, AETHER_RADIO_AD_SECS, 0.0, 0.4);
            self.active_audio_seq = self.radio_ad_seq;
        }
    }

    pub fn load_current_track(&mut self, ctx: &egui::Context) {
        let Some(track) = self.current_track().cloned() else {
            return;
        };
        self.active_load_id = self.active_load_id.wrapping_add(1);
        let load_id = self.active_load_id;
        self.loading_audio = true;
        self.has_loaded_audio_this_session = true;
        if self.pending_seek_secs <= 0.1 {
            self.restored_position_secs = 0.0;
        }
        self.persist_playback_state(false);

        // Check whether to insert the hourly Aether FM parody radio bumper + seamless DJ mix!
        let should_play_ad = (self.force_next_radio_ad
            || (self.radio_ad_enabled && self.listening_since_ad_secs >= 3600.0))
            && !self.radio_ad_playing;

        if should_play_ad {
            self.force_next_radio_ad = false;
            self.listening_since_ad_secs = 0.0;
            self.radio_ad_next_ready = None;
            if let Some(ad_path) = self.ensure_radio_ad_file() {
                let in_fade = if self.audio.snapshot().playing { 0.85 } else { 0.0 };
                self.pending_crossfade_secs = 0.0;
                self.radio_ad_playing = true;
                self.radio_ad_seq = self.audio.load_file_with_crossfade(
                    ad_path,
                    AETHER_RADIO_AD_SECS,
                    0.0,
                    in_fade,
                );
                self.active_audio_seq = self.radio_ad_seq;
            }
        } else {
            self.radio_ad_playing = false;
            self.radio_ad_next_ready = None;
            // Immediately stop previous song when switching tracks normally (unless crossfade mixing)
            if self.pending_crossfade_secs < 0.1 {
                self.audio.stop();
            }
        }

        // Record play locally & in Supabase cloud
        {
            let conn = self.db.lock();
            let _ = db::upsert_track(&conn, &track);
            let _ = db::record_play(&conn, "", &track);
            self.recent_tracks = db::list_recent(&conn, "", 40).unwrap_or_default();
        }
        if let Some(sess) = self.cloud_session.clone() {
            let supa = Arc::clone(&self.supabase);
            let tr_c = track.clone();
            self.rt.spawn(async move {
                if let Some(fresh) = supa.ensure_fresh(&sess).await {
                    supa.record_recent(&fresh.access_token, &tr_c).await;
                }
            });
        }

        if self.drawer == SideDrawer::Lyrics {
            self.fetch_lyrics_for(&track, ctx);
        }

        // Local file -> instant playback (or park for DJ crossfade out of radio bumper!)
        if track.source == "local" {
            let path = PathBuf::from(&track.stream_url);
            if path.is_file() {
                self.loading_audio = false;
                if self.radio_ad_playing {
                    self.radio_ad_next_ready = Some((path, track.clone(), track.duration));
                } else {
                    let fade = std::mem::take(&mut self.pending_crossfade_secs);
                    self.active_audio_seq = self
                        .audio
                        .load_file_with_crossfade(path, track.duration, 0.0, fade);
                    self.sync_discord(true);
                }
            } else {
                self.loading_audio = false;
                self.toast("Yerel ses dosyası bulunamadı", true);
            }
            return;
        }

        let Some(vid) = video_id_of(&track).map(|s| s.to_string()) else {
            self.loading_audio = false;
            self.toast("Geçersiz şarkı kimliği", true);
            return;
        };

        let engine = Arc::clone(&self.innertube);
        let cache = Arc::clone(&self.disk_cache);
        let quality = self.quality.clone();
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();

        self.rt.spawn(async move {
            let disk_key = format!("{vid}_{quality}");
            if let Some((cached_path, _)) = cache.get(&disk_key) {
                if probe_file_decodable(&cached_path).is_ok() {
                    let _ = tx.send(AsyncEvent::AudioReady {
                        load_id,
                        duration_hint: track.duration,
                        track,
                        path: cached_path,
                    });
                    repaint.request_repaint();
                    return;
                } else {
                    // Legacy WebM/Opus or corrupt cached file -> evict & re-download fresh AAC-LC!
                    cache.remove(&disk_key);
                }
            }

            let mut attempt_force = false;
            for attempt in 0..2 {
                let (resolved, audio_bytes, ctype) = match engine
                    .resolve_and_download_audio(&vid, &quality, attempt_force)
                    .await
                {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = tx.send(AsyncEvent::AudioFailed {
                            load_id,
                            error: format!("Ses indirilemedi: {e}"),
                        });
                        repaint.request_repaint();
                        return;
                    }
                };

                let tmp_path = cache
                    .dir()
                    .join(format!("{disk_key}.{}.part", uuid::Uuid::new_v4().simple()));

                let write_res: Result<(), String> = async {
                    let mut file = tokio::fs::File::create(&tmp_path)
                        .await
                        .map_err(|e| e.to_string())?;
                    file.write_all(&audio_bytes).await.map_err(|e| e.to_string())?;
                    file.flush().await.map_err(|e| e.to_string())?;
                    Ok(())
                }
                .await;

                if let Err(e) = write_res {
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    let _ = tx.send(AsyncEvent::AudioFailed {
                        load_id,
                        error: format!("Önbellek yazma hatası: {e}"),
                    });
                    repaint.request_repaint();
                    return;
                }

                // Validate Symphonia can actually decode this file before caching/playing
                if let Err(probe_err) = probe_file_decodable(&tmp_path) {
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    engine.invalidate_stream(&vid, &quality);
                    if attempt == 0 {
                        attempt_force = true;
                        continue;
                    }
                    let _ = tx.send(AsyncEvent::AudioFailed {
                        load_id,
                        error: format!("Ses çözümlenemedi: {probe_err}"),
                    });
                    repaint.request_repaint();
                    return;
                }

                let final_path = if cache.is_enabled() {
                    cache.put_file(&disk_key, &tmp_path, &ctype);
                    cache
                        .get(&disk_key)
                        .map(|(p, _)| p)
                        .unwrap_or(tmp_path)
                } else {
                    tmp_path
                };

                let dur_hint = resolved.info.duration.unwrap_or(track.duration);
                let _ = tx.send(AsyncEvent::AudioReady {
                    load_id,
                    track,
                    path: final_path,
                    duration_hint: dur_hint,
                });
                repaint.request_repaint();
                return;
            }
        });
    }

    pub fn toggle_play_pause(&mut self, ctx: &egui::Context) {
        if !self.has_loaded_audio_this_session && self.current_track().is_some() {
            // Seamlessly resume saved track from the exact restored timestamp!
            self.pending_seek_secs = self.restored_position_secs;
            self.load_current_track(ctx);
            return;
        }
        let snap = self.audio.snapshot();
        if snap.playing {
            self.audio.pause();
            self.persist_playback_state(true);
        } else if self.current_track().is_some() {
            self.audio.play();
        }
        self.sync_discord(true);
        self.push_connect_presence();
    }

    pub fn mix_to_next(&mut self, ctx: &egui::Context) {
        if self.queue.len() <= 1 {
            return;
        }
        let fade = if self.crossfade_secs >= 1.0 {
            self.crossfade_secs as f64
        } else {
            3.5
        };
        self.pending_crossfade_secs = fade;
        self.skip_next(false, ctx);
    }

    pub fn skip_next(&mut self, auto: bool, ctx: &egui::Context) {
        if self.queue.is_empty() {
            return;
        }
        let cur = self.current_index.unwrap_or(0);
        if auto && self.repeat == RepeatMode::One {
            self.audio.seek(0.0);
            self.audio.play();
            return;
        }
        let next = if self.shuffle && self.queue.len() > 1 {
            let seed = uuid::Uuid::new_v4().as_bytes()[0] as usize;
            let candidate = seed % self.queue.len();
            if candidate == cur {
                (cur + 1) % self.queue.len()
            } else {
                candidate
            }
        } else if cur + 1 < self.queue.len() {
            cur + 1
        } else if self.repeat == RepeatMode::All {
            0
        } else {
            if auto && self.autoplay {
                if let Some(last) = self.current_track().cloned() {
                    if video_id_of(&last).is_some() {
                        self.start_radio(&last, ctx);
                    }
                }
            }
            return;
        };
        self.current_index = Some(next);
        self.load_current_track(ctx);
    }

    pub fn skip_prev(&mut self, ctx: &egui::Context) {
        if self.queue.is_empty() {
            return;
        }
        if self.audio.snapshot().position_secs > 3.0 {
            self.audio.seek(0.0);
            return;
        }
        let cur = self.current_index.unwrap_or(0);
        let prev = if cur > 0 {
            cur - 1
        } else if self.repeat == RepeatMode::All {
            self.queue.len() - 1
        } else {
            0
        };
        self.current_index = Some(prev);
        self.load_current_track(ctx);
    }

    pub fn toggle_like(&mut self, track: &Track) {
        let now_liked = !self.liked_ids.contains(&track.id);
        if now_liked {
            self.liked_ids.insert(track.id.clone());
            self.liked_tracks.insert(0, track.clone());
        } else {
            self.liked_ids.remove(&track.id);
            self.liked_tracks.retain(|t| t.id != track.id);
        }
        {
            let conn = self.db.lock();
            let _ = db::upsert_track(&conn, track);
            let _ = db::toggle_like(&conn, "", track);
        }
        if let Some(sess) = self.cloud_session.clone() {
            let supa = Arc::clone(&self.supabase);
            let tr_c = track.clone();
            self.rt.spawn(async move {
                if let Some(fresh) = supa.ensure_fresh(&sess).await {
                    supa.sync_like(&fresh.access_token, &fresh.user_id, &tr_c, now_liked)
                        .await;
                }
            });
        }
    }

    // --------------------------------------------------- Library & Playlists

    pub fn create_playlist(&mut self, name: &str, ctx: &egui::Context) {
        let clean = name.trim().to_string();
        if clean.is_empty() {
            return;
        }
        if let Some(sess) = self.cloud_session.clone() {
            let supa = Arc::clone(&self.supabase);
            let tx = self.ev_tx.clone();
            let repaint = ctx.clone();
            self.rt.spawn(async move {
                let res = match supa.ensure_fresh(&sess).await {
                    Some(fresh) => {
                        supa.create_cloud_playlist(&fresh.access_token, &fresh.user_id, &clean, None)
                            .await
                    }
                    None => Err("Oturum yenilenemedi".to_string()),
                };
                let _ = tx.send(AsyncEvent::CloudPlaylistCreated(res));
                repaint.request_repaint();
            });
            return;
        }
        {
            let conn = self.db.lock();
            let _ = db::create_playlist(&conn, "", &clean, None);
            self.playlists = db::list_playlists(&conn, "").unwrap_or_default();
        }
        self.toast(format!("\"{clean}\" oluşturuldu"), false);
    }

    pub fn delete_local_playlist(&mut self, id: &str, ctx: &egui::Context) {
        if self.cloud_playlist_tracks.remove(id).is_some() {
            self.playlists.retain(|p| p.id != id);
            if let Some(sess) = self.cloud_session.clone() {
                let supa = Arc::clone(&self.supabase);
                let pid = id.to_string();
                self.rt.spawn(async move {
                    if let Some(fresh) = supa.ensure_fresh(&sess).await {
                        let _ = supa.delete_cloud_playlist(&fresh.access_token, &pid).await;
                    }
                });
            }
        } else {
            let conn = self.db.lock();
            let _ = db::delete_playlist(&conn, id);
            self.playlists = db::list_playlists(&conn, "").unwrap_or_default();
        }
        if self.route == Route::Playlist(id.to_string()) {
            self.navigate(Route::Library, ctx);
        }
        self.toast("Çalma listesi silindi", false);
    }

    pub fn add_track_to_playlist(&mut self, playlist_id: &str, track: &Track) {
        if let Some(list) = self.cloud_playlist_tracks.get_mut(playlist_id) {
            if !list.iter().any(|t| t.id == track.id) {
                let pos = list.len();
                list.push(track.clone());
                if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                    pl.track_count = list.len();
                    if pl.artwork_url.is_none() {
                        pl.artwork_url = track.artwork_url.clone();
                    }
                }
                if let Some(ref mut detail) = self.playlist_detail {
                    if detail.playlist.id == playlist_id {
                        detail.tracks = list.clone();
                        detail.playlist.track_count = list.len();
                    }
                }
                if let Some(sess) = self.cloud_session.clone() {
                    let supa = Arc::clone(&self.supabase);
                    let pid = playlist_id.to_string();
                    let tr_c = track.clone();
                    self.rt.spawn(async move {
                        if let Some(fresh) = supa.ensure_fresh(&sess).await {
                            let _ = supa
                                .add_tracks_to_cloud_playlist(&fresh.access_token, &pid, &[tr_c], pos)
                                .await;
                        }
                    });
                }
            }
            self.toast("Çalma listesine eklendi", false);
            return;
        }
        {
            let conn = self.db.lock();
            let _ = db::upsert_track(&conn, track);
            let _ = db::add_to_playlist(&conn, playlist_id, track);
            self.playlists = db::list_playlists(&conn, "").unwrap_or_default();
            if self.route == Route::Playlist(playlist_id.to_string()) {
                self.playlist_detail = db::get_playlist_detail(&conn, playlist_id).ok().flatten();
            }
        }
        self.toast("Çalma listesine eklendi", false);
    }

    pub fn import_external_playlist(&mut self, url: String, ctx: &egui::Context) {
        let engine = Arc::clone(&self.innertube);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = engine.import_playlist(&url).await.map_err(|(_, m)| m);
            let _ = tx.send(AsyncEvent::PlaylistImported(res));
            repaint.request_repaint();
        });
    }

    pub fn import_local_audio_files(&mut self, folder: bool) {
        let paths = if folder { pick_audio_folder() } else { pick_audio_files() };
        if paths.is_empty() {
            return;
        }
        let mut count = 0usize;
        {
            let conn = self.db.lock();
            for p in paths {
                if let Ok(track) = scan_local_file(&p) {
                    if db::upsert_track(&conn, &track).is_ok() {
                        count += 1;
                    }
                }
            }
            self.local_tracks = db::list_local_tracks(&conn).unwrap_or_default();
        }
        self.toast(format!("{count} yerel şarkı eklendi"), false);
    }

    pub fn switch_audio_output(&mut self, device_id: &str) {
        match set_default_audio_output(device_id) {
            Ok(()) => {
                self.audio.reopen_output();
                self.audio_outputs = list_audio_outputs().unwrap_or_default();
                self.toast("Ses çıkışı değiştirildi", false);
            }
            Err(e) => self.toast(e, true),
        }
    }

    pub fn rename_playlist(&mut self, id: &str, new_name: &str) {
        let clean = new_name.trim();
        if clean.is_empty() {
            return;
        }
        if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == id) {
            pl.name = clean.to_string();
        }
        if let Some(ref mut detail) = self.playlist_detail {
            if detail.playlist.id == id {
                detail.playlist.name = clean.to_string();
            }
        }
        if self.cloud_playlist_tracks.contains_key(id) {
            if let Some(sess) = self.cloud_session.clone() {
                let supa = Arc::clone(&self.supabase);
                let pid = id.to_string();
                let nm = clean.to_string();
                self.rt.spawn(async move {
                    if let Some(fresh) = supa.ensure_fresh(&sess).await {
                        let _ = supa.rename_cloud_playlist(&fresh.access_token, &pid, &nm).await;
                    }
                });
            }
        } else {
            let conn = self.db.lock();
            let _ = db::rename_playlist(&conn, id, clean, None);
        }
        self.toast(format!("\"{clean}\" olarak yeniden adlandırıldı"), false);
    }

    pub fn remove_track_from_playlist(&mut self, playlist_id: &str, track_id: &str) {
        if let Some(list) = self.cloud_playlist_tracks.get_mut(playlist_id) {
            list.retain(|t| t.id != track_id);
            let new_count = list.len();
            let new_art = list.first().and_then(|t| t.artwork_url.clone());
            if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
                pl.track_count = new_count;
                pl.artwork_url = new_art.clone();
            }
            if let Some(ref mut detail) = self.playlist_detail {
                if detail.playlist.id == playlist_id {
                    detail.tracks = list.clone();
                    detail.playlist.track_count = new_count;
                    detail.playlist.artwork_url = new_art;
                }
            }
            if let Some(sess) = self.cloud_session.clone() {
                let supa = Arc::clone(&self.supabase);
                let pid = playlist_id.to_string();
                let tid = track_id.to_string();
                self.rt.spawn(async move {
                    if let Some(fresh) = supa.ensure_fresh(&sess).await {
                        let _ = supa
                            .remove_track_from_cloud_playlist(&fresh.access_token, &pid, &tid)
                            .await;
                    }
                });
            }
        } else {
            let conn = self.db.lock();
            let _ = db::remove_from_playlist(&conn, playlist_id, track_id);
            self.playlists = db::list_playlists(&conn, "").unwrap_or_default();
            if self.route == Route::Playlist(playlist_id.to_string()) {
                self.playlist_detail = db::get_playlist_detail(&conn, playlist_id).ok().flatten();
            }
        }
        self.toast("Şarkı listeden kaldırıldı", false);
    }

    pub fn toggle_playlist_visibility(&mut self, playlist_id: &str) {
        let mut next_pub = true;
        if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == playlist_id) {
            pl.is_public = !pl.is_public;
            next_pub = pl.is_public;
        }
        if let Some(ref mut detail) = self.playlist_detail {
            if detail.playlist.id == playlist_id {
                detail.playlist.is_public = next_pub;
            }
        }
        if let Some(sess) = self.cloud_session.clone() {
            let supa = Arc::clone(&self.supabase);
            let pid = playlist_id.to_string();
            self.rt.spawn(async move {
                if let Some(fresh) = supa.ensure_fresh(&sess).await {
                    let _ = supa
                        .set_cloud_playlist_visibility(&fresh.access_token, &pid, next_pub)
                        .await;
                }
            });
        }
        self.toast(
            if next_pub { "Liste herkese açık yapıldı" } else { "Liste gizli yapıldı" },
            false,
        );
    }

    pub fn regenerate_playlist_invite(&mut self, playlist_id: &str, ctx: &egui::Context) {
        let Some(sess) = self.cloud_session.clone() else {
            return;
        };
        let supa = Arc::clone(&self.supabase);
        let pid = playlist_id.to_string();
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = match supa.ensure_fresh(&sess).await {
                Some(fresh) => supa.regenerate_cloud_invite(&fresh.access_token, &pid).await,
                None => Err("Oturum yenilenemedi".to_string()),
            };
            let _ = tx.send(AsyncEvent::InviteRegenerated(pid, res));
            repaint.request_repaint();
        });
    }

    pub fn invite_playlist_collaborator(
        &mut self,
        playlist_id: &str,
        username: &str,
        role: &str,
        ctx: &egui::Context,
    ) {
        let Some(sess) = self.cloud_session.clone() else {
            return;
        };
        let supa = Arc::clone(&self.supabase);
        let pid = playlist_id.to_string();
        let uname = username.trim().to_string();
        let r = role.to_string();
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = match supa.ensure_fresh(&sess).await {
                Some(fresh) => supa
                    .invite_collaborator(&fresh.access_token, &pid, &uname, &r)
                    .await
                    .map(|()| uname),
                None => Err("Oturum yenilenemedi".to_string()),
            };
            let _ = tx.send(AsyncEvent::CollaboratorInvited(res));
            repaint.request_repaint();
        });
    }

    pub fn set_cache_enabled(&mut self, enabled: bool) {
        self.cache_stats = self.disk_cache.configure(CacheConfigUpdate {
            enabled: Some(enabled),
            max_bytes: None,
        });
    }

    pub fn update_cache_max_gb(&mut self, gb: u64) {
        let bytes = gb.clamp(1, 7) * 1024 * 1024 * 1024;
        self.cache_stats = self.disk_cache.configure(CacheConfigUpdate {
            enabled: None,
            max_bytes: Some(bytes),
        });
    }

    pub fn clear_audio_cache(&mut self) {
        self.cache_stats = self.disk_cache.clear();
        self.toast("Ses önbelleği temizlendi", false);
    }

    // --------------------------------------------------------- Cloud Auth

    pub fn cloud_sign_in(&mut self, ctx: &egui::Context) {
        self.auth_busy = true;
        self.auth_message = None;
        let supa = Arc::clone(&self.supabase);
        let email = self.auth_email.clone();
        let pass = self.auth_password.clone();
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = supa.sign_in(&email, &pass).await;
            let _ = tx.send(AsyncEvent::CloudSignedIn(res));
            repaint.request_repaint();
        });
    }

    pub fn cloud_sign_up(&mut self, ctx: &egui::Context) {
        self.auth_busy = true;
        self.auth_message = None;
        let supa = Arc::clone(&self.supabase);
        let u = self.auth_username.clone();
        let e = self.auth_email.clone();
        let p = self.auth_password.clone();
        let d = self.auth_display_name.clone();
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = supa.sign_up(&u, &e, &p, &d).await;
            let _ = tx.send(AsyncEvent::CloudSignedUp(res));
            repaint.request_repaint();
        });
    }

    pub fn cloud_sign_out(&mut self) {
        self.cloud_session = None;
        self.cloud_stats = CloudProfileStats::default();
        self.cloud_top_artists.clear();
        self.cloud_playlist_tracks.clear();
        self.profile_editing = false;
        SupabaseCloud::persist_session(None);
        self.reload_local_db();
        self.toast("Oturum kapatıldı", false);
    }

    pub fn sync_cloud_library(&mut self, ctx: &egui::Context) {
        let Some(sess) = self.cloud_session.clone() else {
            return;
        };
        let supa = Arc::clone(&self.supabase);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            if let Some(bundle) = supa.sync_all(&sess).await {
                let _ = tx.send(AsyncEvent::CloudSynced(bundle));
                repaint.request_repaint();
            }
        });
    }

    pub fn save_profile_edits(&mut self, ctx: &egui::Context) {
        let Some(sess) = self.cloud_session.clone() else {
            return;
        };
        self.profile_busy = true;
        let supa = Arc::clone(&self.supabase);
        let dname = self.edit_display_name.clone();
        let bio = self.edit_bio.clone();
        let color = self.edit_avatar_color.clone();
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = supa
                .update_profile(&sess, &dname, Some(&bio), &color)
                .await;
            let _ = tx.send(AsyncEvent::ProfileUpdated(res));
            repaint.request_repaint();
        });
    }

    pub fn upload_profile_media(&mut self, kind: &'static str, ctx: &egui::Context) {
        let Some(sess) = self.cloud_session.clone() else {
            return;
        };
        let picked = rfd::FileDialog::new()
            .add_filter("Görseller", &["png", "jpg", "jpeg", "webp", "gif"])
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        self.profile_busy = true;
        let supa = Arc::clone(&self.supabase);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = supa.upload_profile_image(&sess, kind, &path).await;
            let _ = tx.send(AsyncEvent::ProfileUpdated(res));
            repaint.request_repaint();
        });
    }

    pub fn remove_profile_media(&mut self, kind: &'static str, ctx: &egui::Context) {
        let Some(sess) = self.cloud_session.clone() else {
            return;
        };
        self.profile_busy = true;
        let supa = Arc::clone(&self.supabase);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = supa.remove_profile_image(&sess, kind).await;
            let _ = tx.send(AsyncEvent::ProfileUpdated(res));
            repaint.request_repaint();
        });
    }

    pub fn join_cloud_playlist_code(&mut self, code: String, ctx: &egui::Context) {
        let Some(sess) = self.cloud_session.clone() else {
            self.toast("Kodla katılmak için bulut hesabına giriş yap", true);
            return;
        };
        let supa = Arc::clone(&self.supabase);
        let tx = self.ev_tx.clone();
        let repaint = ctx.clone();
        self.rt.spawn(async move {
            let res = match supa.ensure_fresh(&sess).await {
                Some(fresh) => supa.join_playlist_by_code(&fresh.access_token, &code).await,
                None => Err("Oturum yenilenemedi".to_string()),
            };
            let _ = tx.send(AsyncEvent::JoinedCode(res));
            repaint.request_repaint();
        });
    }

    // ------------------------------------ Multi-Device Connect & Jam Listen-Along

    pub fn start_connect_hub(&mut self, ctx: &egui::Context) {
        if let Some(old) = self.connect_tx.take() {
            let _ = old.send(ConnectCmd::Shutdown);
        }
        let Some(ref sess) = self.cloud_session else {
            self.connect_devices.clear();
            return;
        };
        let tx = spawn_connect_hub(
            self.rt.handle(),
            sess.user_id.clone(),
            self.device_id.clone(),
            self.rt_ev_tx.clone(),
            ctx.clone(),
        );
        self.connect_tx = Some(tx);
    }

    pub fn push_connect_presence(&mut self) {
        self.last_connect_presence_push = Instant::now();
        if let Some(ref tx) = self.connect_tx {
            let snap = self.audio.snapshot();
            let pos = if self.has_loaded_audio_this_session {
                snap.position_secs
            } else {
                self.restored_position_secs
            };
            let _ = tx.send(ConnectCmd::UpdatePresence {
                track: self.current_track().cloned(),
                position: pos,
                playing: snap.playing,
            });
        }
    }

    pub fn send_remote_control(&self, target_device_id: &str, action: &str, position: f64) {
        if let Some(ref tx) = self.connect_tx {
            let _ = tx.send(ConnectCmd::RemoteControl {
                target_device_id: target_device_id.to_string(),
                action: action.to_string(),
                position,
            });
        }
    }

    pub fn take_over_from_device(&mut self, dev: &ConnectDevice, ctx: &egui::Context) {
        let Some(ref tr) = dev.track else {
            return;
        };
        // Pause the remote device so both don't play simultaneously!
        self.send_remote_control(&dev.device_id, "pause", 0.0);
        self.pending_seek_secs = dev.position.max(0.0);
        self.play_track(tr.clone(), None, ctx);
        self.toast(format!("{} cihazından devralındı", dev.name), false);
    }

    pub fn transfer_to_device(&mut self, target_device_id: &str) {
        let Some(tr) = self.current_track().cloned() else {
            self.toast("Aktarılacak çalan şarkı yok", true);
            return;
        };
        if let Some(ref tx) = self.connect_tx {
            let pos = self.audio.snapshot().position_secs;
            let _ = tx.send(ConnectCmd::Transfer {
                target_device_id: target_device_id.to_string(),
                track: tr,
                position: pos,
            });
            self.audio.pause();
            self.push_connect_presence();
            self.toast("Çalma seçilen cihaza aktarıldı!", false);
        }
    }

    fn current_jam_track(&self) -> Option<JamTrack> {
        let tr = self.current_track()?;
        Some(JamTrack {
            video_id: video_id_of(tr).unwrap_or(&tr.id).to_string(),
            title: tr.title.clone(),
            artist: tr.artist.clone(),
            album: if tr.album == "YouTube Music" {
                None
            } else {
                Some(tr.album.clone())
            },
            duration: tr.duration,
            thumbnail: tr.artwork_url.clone(),
        })
    }

    pub fn create_jam_room(&mut self, ctx: &egui::Context) {
        let code = generate_jam_code();
        self.join_jam_room(code, ctx);
    }

    pub fn join_jam_room(&mut self, code: String, ctx: &egui::Context) {
        let clean = code.trim().to_uppercase();
        if clean.len() < 4 {
            self.toast("Geçerli bir oda kodu girin", true);
            return;
        }
        self.leave_jam_room();
        let (my_id, my_name, my_color) = if let Some(ref sess) = self.cloud_session {
            (
                sess.user_id.clone(),
                sess.display_name.clone(),
                sess.avatar_color.clone(),
            )
        } else {
            (
                self.device_id.clone(),
                "Misafir".to_string(),
                "#7c5cff".to_string(),
            )
        };
        let snap = self.audio.snapshot();
        let init_tr = self.current_jam_track();
        let tx = spawn_jam_room(
            self.rt.handle(),
            clean.clone(),
            my_id,
            my_name,
            my_color,
            init_tr.clone(),
            snap.playing,
            snap.position_secs,
            self.rt_ev_tx.clone(),
            ctx.clone(),
        );
        self.jam_tx = Some(tx);
        self.jam_room = Some(JamRoomState {
            code: clean.clone(),
            members: Vec::new(),
            track: init_tr,
            playing: snap.playing,
            position: snap.position_secs,
            is_host: true,
            connected: false,
        });
        self.jam_code_input.clear();
        self.toast(format!("Birlikte Dinle odası: {clean}"), false);
    }

    pub fn leave_jam_room(&mut self) {
        if let Some(old) = self.jam_tx.take() {
            let _ = old.send(JamCmd::Leave);
        }
        self.jam_room = None;
    }

    pub fn share_current_track_to_jam(&mut self) {
        if let (Some(ref tx), Some(jt)) = (&self.jam_tx, self.current_jam_track()) {
            let snap = self.audio.snapshot();
            let _ = tx.send(JamCmd::BroadcastState {
                track: Some(jt),
                position: snap.position_secs,
                playing: snap.playing,
            });
            self.toast("Şarkı odadaki arkadaşlarla paylaşıldı!", false);
        }
    }

    // --------------------------------------------------- Discord & Polling

    pub fn sync_discord(&mut self, force: bool) {
        if !force && self.last_discord_sync.elapsed() < Duration::from_secs(4) {
            return;
        }
        self.last_discord_sync = Instant::now();
        if !self.discord_enabled {
            self.discord.clear();
            return;
        }
        let snap = self.audio.snapshot();
        if let Some(tr) = self.current_track() {
            self.discord.set_activity(DiscordActivityInput {
                enabled: true,
                title: Some(tr.title.clone()),
                artist: Some(tr.artist.clone()),
                album: Some(tr.album.clone()),
                artwork_url: tr.artwork_url.clone(),
                video_id: video_id_of(tr).map(|s| s.to_string()),
                playing: snap.playing,
                progress_secs: snap.position_secs,
                duration_secs: if snap.duration_secs > 0.0 { snap.duration_secs } else { tr.duration },
                show_timestamps: self.discord_show_timestamps,
                listen_together: self.jam_room.is_some(),
                show_buttons: self.discord_show_buttons,
                jam_code: self.jam_room.as_ref().map(|r| r.code.clone()),
                jam_members: self.jam_room.as_ref().map(|r| r.members.len().max(1) as u32),
                jam_max_members: self.jam_room.as_ref().map(|_| 8),
                is_host: self.jam_room.as_ref().map(|r| r.is_host),
            });
        } else {
            self.discord.clear();
        }
    }

    pub fn poll_events(&mut self, ctx: &egui::Context) {
        self.images.poll_uploads(ctx);
        let now = Instant::now();
        self.toasts.retain(|t| t.expires_at > now);

        // Check if current audio track finished -> auto advance
        let snap = self.audio.snapshot();
        let listen_dt = self.last_listen_tick.elapsed().as_secs_f64().min(2.0);
        self.last_listen_tick = Instant::now();
        if snap.playing && !self.radio_ad_playing {
            self.listening_since_ad_secs += listen_dt;
        }

        // Seamless FM radio DJ crossfade out of the parody bumper into the waiting track!
        if self.radio_ad_playing {
            let ad_remaining = (snap.duration_secs - snap.position_secs).max(0.0);
            let ad_finished = snap.finished_seq != 0 && snap.finished_seq == self.radio_ad_seq;
            let ready_for_dj_mix = (snap.playing && snap.position_secs > 1.0 && ad_remaining <= 2.55) || ad_finished;
            if ready_for_dj_mix {
                if let Some((next_path, next_tr, dur_hint)) = self.radio_ad_next_ready.take() {
                    let fade = if ad_finished { 0.25 } else { 2.55 };
                    self.radio_ad_playing = false;
                    self.loading_audio = false;
                    self.active_audio_seq = self
                        .audio
                        .load_file_with_crossfade(next_path, dur_hint, 0.0, fade);
                    if let Some(idx) = self.current_index {
                        if let Some(slot) = self.queue.get_mut(idx) {
                            if slot.id == next_tr.id && slot.duration <= 0.0 && dur_hint > 0.0 {
                                slot.duration = dur_hint;
                            }
                        }
                    }
                    self.sync_discord(true);
                    self.push_connect_presence();
                } else if ad_finished {
                    // Bumper finished before slow network download completed -> let AudioReady play immediately
                    self.radio_ad_playing = false;
                    self.last_handled_finish_seq = snap.finished_seq;
                }
            }
        }

        if let Some(err) = snap.error {
            if self.loading_audio {
                self.loading_audio = false;
                self.toast(err, true);
            }
        }
        // Automatic smooth crossfade near the end of a track when crossfade_secs > 0
        if snap.playing
            && !self.radio_ad_playing
            && !self.loading_audio
            && self.crossfade_secs >= 1.0
            && self.repeat != RepeatMode::One
            && snap.duration_secs > (self.crossfade_secs as f64 + 4.0)
            && self.active_audio_seq != 0
            && self.auto_crossfaded_seq != self.active_audio_seq
        {
            let remaining = snap.duration_secs - snap.position_secs;
            if remaining <= self.crossfade_secs as f64 && remaining > 0.3 {
                let has_next = self.current_index.map(|i| i + 1 < self.queue.len()).unwrap_or(false)
                    || self.repeat == RepeatMode::All
                    || (self.shuffle && self.queue.len() > 1);
                if has_next {
                    self.auto_crossfaded_seq = self.active_audio_seq;
                    self.pending_crossfade_secs = self.crossfade_secs as f64;
                    self.skip_next(true, ctx);
                }
            }
        }

        if !self.radio_ad_playing
            && snap.finished_seq != 0
            && snap.finished_seq == self.active_audio_seq
            && snap.finished_seq != self.radio_ad_seq
            && snap.finished_seq != self.last_handled_finish_seq
        {
            self.last_handled_finish_seq = snap.finished_seq;
            self.skip_next(true, ctx);
        }

        if snap.playing {
            self.sync_discord(false);
            if !self.radio_ad_playing && self.has_loaded_audio_this_session {
                if self.last_connect_presence_push.elapsed() >= Duration::from_secs(3) {
                    self.push_connect_presence();
                }
                if self.last_local_playback_save.elapsed() >= Duration::from_secs(6) {
                    let push_cloud = self.last_cloud_pos_sync.elapsed() >= Duration::from_secs(20);
                    self.persist_playback_state(push_cloud);
                }
            }
        }

        // Drain Supabase Realtime events (Connect multi-device + Jam listen-along)
        while let Ok(rev) = self.rt_ev_rx.try_recv() {
            match rev {
                RealtimeEvent::ConnectDevices(devs) => {
                    self.connect_devices = devs;
                }
                RealtimeEvent::IncomingTransfer {
                    track,
                    position,
                    playing,
                } => {
                    self.pending_seek_secs = position;
                    self.play_track(track.clone(), None, ctx);
                    if !playing {
                        self.audio.pause();
                    }
                    self.toast(format!("Başka cihazdan aktarıldı: {}", track.title), false);
                }
                RealtimeEvent::IncomingRemoteCmd { action, position } => {
                    match action.as_str() {
                        "toggle_play" => self.toggle_play_pause(ctx),
                        "pause" => {
                            if self.audio.snapshot().playing {
                                self.audio.pause();
                                self.persist_playback_state(true);
                                self.push_connect_presence();
                            }
                        }
                        "next" => self.skip_next(false, ctx),
                        "prev" => self.skip_prev(ctx),
                        "seek" => {
                            if self.has_loaded_audio_this_session {
                                self.audio.seek(position.max(0.0));
                            } else {
                                self.restored_position_secs = position.max(0.0);
                            }
                            self.push_connect_presence();
                        }
                        _ => {}
                    }
                }
                RealtimeEvent::JamUpdated(state) => {
                    self.jam_room = Some(state);
                    self.sync_discord(true);
                }
                RealtimeEvent::JamRemotePlayback {
                    track,
                    position,
                    playing,
                } => {
                    let tr = Track {
                        id: format!("youtube:{}", track.video_id),
                        title: track.title.clone(),
                        artist: track.artist.clone(),
                        album: track.album.unwrap_or_else(|| "YouTube Music".to_string()),
                        album_id: None,
                        artist_id: None,
                        duration: track.duration,
                        stream_url: String::new(),
                        artwork_url: track.thumbnail,
                        source: "youtube".to_string(),
                        license: None,
                        source_url: Some(format!("https://www.youtube.com/watch?v={}", track.video_id)),
                        track_number: None,
                        year: None,
                        format: Some("audio".to_string()),
                    };
                    let same = self.current_track().map(|t| t.id == tr.id).unwrap_or(false);
                    if !same {
                        self.pending_seek_secs = position;
                        self.play_track(tr, None, ctx);
                    } else if (self.audio.snapshot().position_secs - position).abs() > 2.5 {
                        self.audio.seek(position);
                    }
                    if playing {
                        self.audio.play();
                    } else {
                        self.audio.pause();
                    }
                }
                RealtimeEvent::JamError(e) => {
                    self.toast(e, true);
                }
            }
        }

        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                AsyncEvent::HomeLoaded(res) => {
                    self.home_loading = false;
                    match res {
                        Ok(h) => {
                            self.home = Some(h);
                            self.home_error = None;
                            if self.home_shortcuts.len() < 8 {
                                self.rebuild_home_shortcuts();
                            }
                        }
                        Err(e) => self.home_error = Some(e),
                    }
                }
                AsyncEvent::RecsLoaded(res) => {
                    if let Ok(r) = res {
                        self.home_recs = Some(r);
                        let has_station = self
                            .home_shortcuts
                            .iter()
                            .any(|sc| matches!(sc.kind, HomeShortcutKind::Station { .. }));
                        if self.home_shortcuts.len() < 8 || !has_station {
                            self.rebuild_home_shortcuts();
                        }
                    }
                }
                AsyncEvent::MoodGenreLoaded(lbl, res) => {
                    self.home_loading = false;
                    if self.active_mood.as_deref() == Some(lbl.as_str()) {
                        if let Ok(gp) = res {
                            self.mood_genre_data = Some(gp);
                        }
                    }
                }
                AsyncEvent::SearchLoaded(q, res) => {
                    if q == self.search_query {
                        self.search_loading = false;
                        match res {
                            Ok(sr) => self.search_results = Some(sr),
                            Err(e) => self.toast(e, true),
                        }
                    }
                }
                AsyncEvent::DiscoverLoaded(res) => {
                    self.discover_loading = false;
                    match res {
                        Ok(d) => self.discover_data = Some(d),
                        Err(e) => self.toast(e, true),
                    }
                }
                AsyncEvent::AlbumLoaded(id, res) => {
                    if self.route == Route::Album(id) {
                        self.album_loading = false;
                        match res {
                            Ok(d) => self.album_detail = Some(d),
                            Err(e) => self.toast(e, true),
                        }
                    }
                }
                AsyncEvent::ArtistLoaded(id, res) => {
                    if self.route == Route::Artist(id) {
                        self.artist_loading = false;
                        match res {
                            Ok(d) => self.artist_detail = Some(d),
                            Err(e) => self.toast(e, true),
                        }
                    }
                }
                AsyncEvent::GenreLoaded(id, res) => {
                    if self.route == Route::Genre(id) {
                        self.genre_loading = false;
                        match res {
                            Ok(d) => self.genre_detail = Some(d),
                            Err(e) => self.toast(e, true),
                        }
                    }
                }
                AsyncEvent::RadioLoaded { seed_video_id, tracks: res } => match res {
                    Ok(tracks) if !tracks.is_empty() => {
                        // If starting radio for the currently loaded/playing song, DO NOT restart it!
                        // Keep it playing seamlessly from its current second and replace the upcoming queue.
                        let same_as_current = self
                            .current_track()
                            .and_then(|t| video_id_of(t))
                            .map(|cur_vid| cur_vid == seed_video_id)
                            .unwrap_or(false)
                            && (self.audio.snapshot().playing || self.has_loaded_audio_this_session);

                        if same_as_current {
                            if let Some(cur_idx) = self.current_index {
                                let upcoming: Vec<Track> = tracks
                                    .into_iter()
                                    .filter(|t| video_id_of(t) != Some(seed_video_id.as_str()))
                                    .collect();
                                let added = upcoming.len();
                                self.queue.truncate(cur_idx + 1);
                                self.queue.extend(upcoming);
                                self.persist_playback_state(false);
                                self.toast(
                                    format!("Radyo hazır ({added} şarkı sıraya eklendi) — mevcut şarkı bitince devam edecek"),
                                    false,
                                );
                            } else {
                                self.play_queue(tracks, 0, ctx);
                            }
                        } else {
                            self.play_queue(tracks, 0, ctx);
                        }
                    }
                    Ok(_) => self.toast("Radyo şarkısı bulunamadı", true),
                    Err(e) => self.toast(e, true),
                },
                AsyncEvent::LyricsLoaded(tid, found) => {
                    if self.lyrics_track_id.as_deref() == Some(&tid) {
                        self.lyrics_loading = false;
                        self.parsed_synced_lyrics = found
                            .as_ref()
                            .and_then(|l| l.synced.as_deref())
                            .map(parse_lrc)
                            .unwrap_or_default();
                        self.current_lyrics = found;
                    }
                }
                AsyncEvent::AudioReady {
                    load_id,
                    track,
                    path,
                    duration_hint,
                } => {
                    if load_id == self.active_load_id {
                        self.loading_audio = false;
                        self.cache_stats = self.disk_cache.stats();
                        if self.radio_ad_playing {
                            // Park the pre-loaded song so the FM bumper smoothly DJ-crossfades right into it!
                            self.radio_ad_next_ready = Some((path, track, duration_hint));
                        } else {
                            let fade = std::mem::take(&mut self.pending_crossfade_secs);
                            let start_pos = std::mem::take(&mut self.pending_seek_secs);
                            self.active_audio_seq = self
                                .audio
                                .load_file_with_crossfade(path, duration_hint, start_pos, fade);
                            if let Some(idx) = self.current_index {
                                if let Some(slot) = self.queue.get_mut(idx) {
                                    if slot.id == track.id && slot.duration <= 0.0 && duration_hint > 0.0 {
                                        slot.duration = duration_hint;
                                    }
                                }
                            }
                            self.sync_discord(true);
                            self.push_connect_presence();
                            if self.jam_room.as_ref().map(|r| r.is_host).unwrap_or(false) {
                                if let (Some(ref tx), Some(jt)) = (&self.jam_tx, self.current_jam_track()) {
                                    let _ = tx.send(JamCmd::BroadcastState {
                                        track: Some(jt),
                                        position: start_pos,
                                        playing: true,
                                    });
                                }
                            }
                        }
                    }
                }
                AsyncEvent::AudioFailed { load_id, error } => {
                    if load_id == self.active_load_id {
                        self.loading_audio = false;
                        self.pending_crossfade_secs = 0.0;
                        self.audio.stop();
                        self.toast(error, true);
                    }
                }
                AsyncEvent::PlaylistImported(res) => {
                    self.modal = ModalState::None;
                    match res {
                        Ok(imp) => {
                            let tracks: Vec<Track> = imp.tracks.iter().map(song_to_track).collect();
                            let created_id = {
                                let conn = self.db.lock();
                                match db::create_playlist(&conn, "", &imp.title, imp.description.as_deref()) {
                                    Ok(pl) => {
                                        for tr in &tracks {
                                            let _ = db::upsert_track(&conn, tr);
                                            let _ = db::add_to_playlist(&conn, &pl.id, tr);
                                        }
                                        self.playlists = db::list_playlists(&conn, "").unwrap_or_default();
                                        Some(pl.id)
                                    }
                                    Err(_) => None,
                                }
                            };
                            self.toast(
                                format!("\"{}\" içe aktarıldı ({} şarkı)", imp.title, imp.matched_count),
                                false,
                            );
                            if let Some(pid) = created_id {
                                self.navigate(Route::Playlist(pid), ctx);
                            }
                        }
                        Err(e) => self.toast(e, true),
                    }
                }
                AsyncEvent::CloudSignedIn(res) => {
                    self.auth_busy = false;
                    match res {
                        Ok(sess) => {
                            self.auth_password.clear();
                            self.auth_message = None;
                            if matches!(self.modal, ModalState::Auth) {
                                self.modal = ModalState::None;
                            }
                            self.toast(format!("Hoş geldin, {}", sess.display_name), false);
                            self.cloud_session = Some(sess);
                            self.sync_cloud_library(ctx);
                            self.start_connect_hub(ctx);
                        }
                        Err(e) => self.auth_message = Some(e),
                    }
                }
                AsyncEvent::CloudSignedUp(res) => {
                    self.auth_busy = false;
                    match res {
                        Ok((Some(sess), msg)) => {
                            self.auth_password.clear();
                            if matches!(self.modal, ModalState::Auth) {
                                self.modal = ModalState::None;
                            }
                            self.cloud_session = Some(sess);
                            self.toast(msg, false);
                            self.sync_cloud_library(ctx);
                        }
                        Ok((None, msg)) => {
                            self.auth_message = Some(msg);
                        }
                        Err(e) => self.auth_message = Some(e),
                    }
                }
                AsyncEvent::CloudSynced(bundle) => {
                    self.edit_display_name = bundle.session.display_name.clone();
                    self.edit_bio = bundle.session.bio.clone();
                    self.edit_avatar_color = bundle.session.avatar_color.clone();
                    self.cloud_session = Some(bundle.session);
                    self.cloud_stats = bundle.stats;
                    self.cloud_top_artists = bundle.top_artists;

                    // Sync likes from cloud directly (source of truth when signed in)
                    if !bundle.likes.is_empty() {
                        self.liked_tracks = bundle.likes;
                        self.liked_ids = self.liked_tracks.iter().map(|t| t.id.clone()).collect();
                    }
                    // Sync recents from cloud and refresh personalized Home stations!
                    if !bundle.recents.is_empty() {
                        self.recent_tracks = bundle.recents;
                        self.fetch_recommendations(ctx);
                    }
                    // When signed in to Aether Cloud, show the user's real cloud playlists directly
                    // (avoid mixing old guest SQLite "My Playlist #1" into cloud library!).
                    self.cloud_playlist_tracks.clear();
                    let mut cloud_playlists: Vec<Playlist> = Vec::new();
                    for (pl, tracks) in bundle.playlists {
                        self.cloud_playlist_tracks.insert(pl.id.clone(), tracks);
                        cloud_playlists.push(pl);
                    }
                    self.playlists = cloud_playlists;
                    self.rebuild_home_shortcuts();
                    // Cross-device Cloud Resume: if another device (e.g. Android) listened more recently
                    // and user hasn't started playing on PC yet, smoothly update the paused resume state!
                    if !self.has_loaded_audio_this_session && !self.loading_audio {
                        if let Some(cr) = bundle.resume {
                            let is_newer = self.current_track().is_none()
                                || cr.updated_at_ms > self.local_playback_updated_ms.saturating_add(3000);
                            if is_newer {
                                if let Some(pos_idx) = self.queue.iter().position(|t| t.id == cr.track.id) {
                                    self.current_index = Some(pos_idx);
                                } else {
                                    self.queue = vec![cr.track.clone()];
                                    self.current_index = Some(0);
                                }
                                let max_d = cr.track.duration;
                                self.restored_position_secs = if max_d > 5.0 {
                                    cr.position_secs.clamp(0.0, (max_d - 2.0).max(0.0))
                                } else {
                                    cr.position_secs.max(0.0)
                                };
                                self.local_playback_updated_ms = cr.updated_at_ms;
                            }
                        }
                    }
                    // Refresh open playlist detail if viewing one
                    if let Route::Playlist(ref pid) = self.route {
                        if let Some(tracks) = self.cloud_playlist_tracks.get(pid) {
                            if let Some(pl) = self.playlists.iter().find(|p| p.id == *pid) {
                                self.playlist_detail = Some(PlaylistDetail {
                                    playlist: pl.clone(),
                                    tracks: tracks.clone(),
                                    collaborators: Vec::new(),
                                });
                            }
                        }
                    }
                }
                AsyncEvent::ProfileUpdated(res) => {
                    self.profile_busy = false;
                    match res {
                        Ok(updated) => {
                            self.edit_display_name = updated.display_name.clone();
                            self.edit_bio = updated.bio.clone();
                            self.edit_avatar_color = updated.avatar_color.clone();
                            self.cloud_session = Some(updated);
                            self.profile_editing = false;
                            self.toast("Profil güncellendi", false);
                        }
                        Err(e) => self.toast(e, true),
                    }
                }
                AsyncEvent::CloudPlaylistCreated(res) => match res {
                    Ok(pl) => {
                        self.toast(format!("\"{}\" oluşturuldu", pl.name), false);
                        self.cloud_playlist_tracks.insert(pl.id.clone(), Vec::new());
                        self.playlists.insert(0, pl);
                    }
                    Err(e) => self.toast(e, true),
                },
                AsyncEvent::JoinedCode(res) => {
                    self.modal = ModalState::None;
                    match res {
                        Ok(_) => {
                            self.toast("Ortak çalma listesine katıldın! Senkronize ediliyor...", false);
                            self.sync_cloud_library(ctx);
                        }
                        Err(e) => self.toast(e, true),
                    }
                }
                AsyncEvent::FriendsLoaded(list) => {
                    self.friends_loading = false;
                    self.friend_activity = list;
                }
                AsyncEvent::UsersSearched(users) => {
                    self.user_search_results = users;
                }
                AsyncEvent::FollowToggled(res) => match res {
                    Ok((_, followed)) => {
                        self.toast(
                            if followed { "Takip edildi" } else { "Takipten çıkıldı" },
                            false,
                        );
                        self.fetch_friends(ctx);
                        self.sync_cloud_library(ctx);
                    }
                    Err(e) => self.toast(e, true),
                },
                AsyncEvent::InviteRegenerated(pid, res) => match res {
                    Ok(code) => {
                        if let Some(pl) = self.playlists.iter_mut().find(|p| p.id == pid) {
                            pl.invite_code = Some(code.clone());
                        }
                        if let Some(ref mut detail) = self.playlist_detail {
                            if detail.playlist.id == pid {
                                detail.playlist.invite_code = Some(code);
                            }
                        }
                        self.toast("Davet kodu yenilendi", false);
                    }
                    Err(e) => self.toast(e, true),
                },
                AsyncEvent::CollaboratorInvited(res) => match res {
                    Ok(uname) => {
                        self.collab_invite_user.clear();
                        self.toast(format!("@{uname} listeye davet edildi!"), false);
                    }
                    Err(e) => self.toast(e, true),
                },
            }
        }
    }
}

impl eframe::App for AetherApp {
    /// Restores Windows `AltGr` (`Ctrl+Alt`) characters such as `@`, `€`, `#`,
    /// `$`, `{`, `[`, `]`, `}`, `\`, `|`, `₺` that `egui-winit` drops when
    /// `modifiers.ctrl` is set alongside `modifiers.alt`.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let has_text = raw_input
            .events
            .iter()
            .any(|e| matches!(e, egui::Event::Text(_)));
        if has_text {
            return;
        }
        let mut extra_text: Vec<String> = Vec::new();
        for ev in &raw_input.events {
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = ev
            {
                if modifiers.ctrl && modifiers.alt && !modifiers.mac_cmd {
                    let mapped = match key {
                        egui::Key::Q => Some("@"),
                        egui::Key::E => Some("€"),
                        egui::Key::T => Some("₺"),
                        egui::Key::Num2 => Some("£"),
                        egui::Key::Num3 => Some("#"),
                        egui::Key::Num4 => Some("$"),
                        egui::Key::Num5 => Some("½"),
                        egui::Key::Num7 => Some("{"),
                        egui::Key::Num8 => Some("["),
                        egui::Key::Num9 => Some("]"),
                        egui::Key::Num0 => Some("}"),
                        egui::Key::Minus => Some("\\"),
                        egui::Key::Equals => Some("|"),
                        egui::Key::Backtick => Some("~"),
                        _ => None,
                    };
                    if let Some(ch) = mapped {
                        extra_text.push(ch.to_string());
                    }
                }
            }
        }
        for s in extra_text {
            raw_input.events.push(egui::Event::Text(s));
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events(ctx);

        // Debounced live search as you type (380ms after last keystroke)
        if let Some(dirty_at) = self.search_dirty_at {
            if dirty_at.elapsed() >= Duration::from_millis(380) {
                self.search_dirty_at = None;
                let q = self.search_query.clone();
                self.trigger_search(q, ctx);
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }

        // Escape closes open modal or right drawer cleanly
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if !matches!(self.modal, ModalState::None) {
                self.modal = ModalState::None;
            } else if self.drawer != SideDrawer::None {
                self.drawer = SideDrawer::None;
            }
        }

        // Global keyboard shortcuts ONLY when no text input is focused and no modal is open
        if !ctx.wants_keyboard_input() && matches!(self.modal, ModalState::None) {
            if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
                self.toggle_play_pause(ctx);
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F)) {
                self.focus_search = true;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                let pos = self.audio.snapshot().position_secs;
                self.audio.seek(pos + 5.0);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                let pos = self.audio.snapshot().position_secs;
                self.audio.seek((pos - 5.0).max(0.0));
            }
        }

        // Smooth 60 FPS animation while playing, loading, animating transitions, or showing toasts
        if self.audio.snapshot().playing
            || self.audio.snapshot().is_mixing
            || self.loading_audio
            || !self.toasts.is_empty()
            || self.route_changed_at.elapsed() < Duration::from_millis(220)
        {
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        crate::pages::render_app_shell(self, ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist_playback_state_on_exit();
        self.discord.shutdown();
        self.audio.shutdown();
    }
}
