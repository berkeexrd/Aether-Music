use std::path::PathBuf;

use rusqlite::{params, Connection, OptionalExtension};

use crate::core::models::{
    AppSettings, FriendActivityItem, Playlist, PlaylistCollaborator, PlaylistDetail,
    ProfileInsights, PublicProfileDetail, PublicUser, TopArtist, Track, User,
};

pub fn db_path() -> PathBuf {
    let dir = dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AetherMusic");
    std::fs::create_dir_all(&dir).ok();
    dir.join("aether.db")
}

pub fn open() -> rusqlite::Result<Connection> {
    let conn = Connection::open(db_path())?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS tracks (
            id           TEXT PRIMARY KEY,
            title        TEXT NOT NULL,
            artist       TEXT NOT NULL,
            album        TEXT NOT NULL,
            album_id     TEXT,
            artist_id    TEXT,
            duration     REAL NOT NULL DEFAULT 0,
            stream_url   TEXT NOT NULL,
            artwork_url  TEXT,
            source       TEXT NOT NULL,
            license      TEXT,
            source_url   TEXT,
            track_number INTEGER,
            year         TEXT,
            format       TEXT,
            created_at   INTEGER NOT NULL DEFAULT (unixepoch())
        );

        CREATE TABLE IF NOT EXISTS likes (
            track_id  TEXT PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
            liked_at  INTEGER NOT NULL DEFAULT (unixepoch())
        );

        CREATE TABLE IF NOT EXISTS recent (
            track_id  TEXT PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
            played_at INTEGER NOT NULL DEFAULT (unixepoch()),
            play_count INTEGER NOT NULL DEFAULT 1
        );

        CREATE TABLE IF NOT EXISTS playlists (
            id          TEXT PRIMARY KEY,
            name        TEXT NOT NULL,
            description TEXT,
            created_at  INTEGER NOT NULL DEFAULT (unixepoch()),
            updated_at  INTEGER NOT NULL DEFAULT (unixepoch())
        );

        CREATE TABLE IF NOT EXISTS playlist_tracks (
            playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
            track_id    TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
            position    INTEGER NOT NULL,
            added_at    INTEGER NOT NULL DEFAULT (unixepoch()),
            PRIMARY KEY (playlist_id, track_id)
        );

        CREATE TABLE IF NOT EXISTS settings (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS search_history (
            query      TEXT PRIMARY KEY,
            searched_at INTEGER NOT NULL DEFAULT (unixepoch())
        );

        CREATE TABLE IF NOT EXISTS album_cache (
            id         TEXT PRIMARY KEY,
            payload    TEXT NOT NULL,
            cached_at  INTEGER NOT NULL DEFAULT (unixepoch())
        );

        CREATE TABLE IF NOT EXISTS users (
            id            TEXT PRIMARY KEY,
            username      TEXT NOT NULL UNIQUE COLLATE NOCASE,
            display_name  TEXT NOT NULL,
            password_hash TEXT NOT NULL,
            avatar_color  TEXT NOT NULL DEFAULT '#7c5cff',
            bio           TEXT,
            created_at    INTEGER NOT NULL DEFAULT (unixepoch())
        );

        CREATE INDEX IF NOT EXISTS idx_recent_played ON recent(played_at DESC);
        CREATE INDEX IF NOT EXISTS idx_playlist_pos ON playlist_tracks(playlist_id, position);
        CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
        "#,
    )?;

    // v2: every like / playlist / history row belongs to a user. Guest data
    // (user_id = '') keeps working, so upgrading never loses anything.
    let version: i64 = get_setting(conn, "schema_version")
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);

    if version < 2 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS likes_v2 (
                user_id  TEXT NOT NULL DEFAULT '',
                track_id TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                liked_at INTEGER NOT NULL DEFAULT (unixepoch()),
                PRIMARY KEY (user_id, track_id)
            );
            INSERT OR IGNORE INTO likes_v2 (user_id, track_id, liked_at)
                SELECT '', track_id, liked_at FROM likes;
            DROP TABLE likes;
            ALTER TABLE likes_v2 RENAME TO likes;

            CREATE TABLE IF NOT EXISTS recent_v2 (
                user_id   TEXT NOT NULL DEFAULT '',
                track_id  TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                played_at INTEGER NOT NULL DEFAULT (unixepoch()),
                play_count INTEGER NOT NULL DEFAULT 1,
                PRIMARY KEY (user_id, track_id)
            );
            INSERT OR IGNORE INTO recent_v2 (user_id, track_id, played_at, play_count)
                SELECT '', track_id, played_at, play_count FROM recent;
            DROP TABLE recent;
            ALTER TABLE recent_v2 RENAME TO recent;

            CREATE INDEX IF NOT EXISTS idx_recent_played ON recent(played_at DESC);
            "#,
        )?;
        ensure_column(conn, "playlists", "user_id", "user_id TEXT NOT NULL DEFAULT ''")?;
        set_setting(conn, "schema_version", "2")?;
    }

    if version < 3 {
        // Remove legacy Internet Archive tracks so history, likes and playlists
        // only reference active YouTube Music and local library tracks.
        conn.execute("DELETE FROM tracks WHERE source = 'archive'", [])?;
        set_setting(conn, "schema_version", "3")?;
    }

    if version < 4 {
        ensure_column(conn, "users", "avatar_url", "avatar_url TEXT")?;
        ensure_column(conn, "users", "banner_url", "banner_url TEXT")?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS sessions (
                token_hash TEXT PRIMARY KEY,
                user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                created_at INTEGER NOT NULL DEFAULT (unixepoch()),
                expires_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS follows (
                follower_id  TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                following_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                created_at   INTEGER NOT NULL DEFAULT (unixepoch()),
                PRIMARY KEY (follower_id, following_id),
                CHECK (follower_id <> following_id)
            );

            CREATE INDEX IF NOT EXISTS idx_follows_follower ON follows(follower_id);
            CREATE INDEX IF NOT EXISTS idx_follows_following ON follows(following_id);
            "#,
        )?;
        set_setting(conn, "schema_version", "4")?;
    }

    if version < 5 {
        ensure_column(conn, "playlists", "is_public", "is_public INTEGER NOT NULL DEFAULT 1")?;
        ensure_column(conn, "playlists", "invite_code", "invite_code TEXT")?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS playlist_collaborators (
                playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                role        TEXT NOT NULL DEFAULT 'viewer',
                invited_by  TEXT NOT NULL DEFAULT '',
                created_at  INTEGER NOT NULL DEFAULT (unixepoch()),
                PRIMARY KEY (playlist_id, user_id)
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_playlist_invite
                ON playlists(invite_code) WHERE invite_code IS NOT NULL;
            "#,
        )?;
        set_setting(conn, "schema_version", "5")?;
    }

    Ok(())
}

/// Add a column to an existing table when it is missing (SQLite has no
/// `ADD COLUMN IF NOT EXISTS`).
fn ensure_column(
    conn: &Connection,
    table: &str,
    column: &str,
    ddl: &str,
) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let exists = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .filter_map(Result::ok)
        .any(|name| name == column);
    if !exists {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {ddl}"))?;
    }
    Ok(())
}

/// Insert or refresh a track row. Used by likes, playlists, history and imports.
pub fn upsert_track(conn: &Connection, t: &Track) -> rusqlite::Result<()> {
    conn.execute(
        r#"INSERT INTO tracks (id, title, artist, album, album_id, artist_id, duration,
                              stream_url, artwork_url, source, license, source_url,
                              track_number, year, format)
           VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)
           ON CONFLICT(id) DO UPDATE SET
             title=excluded.title, artist=excluded.artist, album=excluded.album,
             album_id=excluded.album_id, artist_id=excluded.artist_id,
             duration=excluded.duration, stream_url=excluded.stream_url,
             artwork_url=excluded.artwork_url, source=excluded.source,
             license=excluded.license, source_url=excluded.source_url,
             track_number=excluded.track_number, year=excluded.year,
             format=excluded.format"#,
        params![
            t.id,
            t.title,
            t.artist,
            t.album,
            t.album_id,
            t.artist_id,
            t.duration,
            t.stream_url,
            t.artwork_url,
            t.source,
            t.license,
            t.source_url,
            t.track_number,
            t.year,
            t.format,
        ],
    )?;
    Ok(())
}

pub fn row_to_track(row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
    Ok(Track {
        id: row.get("id")?,
        title: row.get("title")?,
        artist: row.get("artist")?,
        album: row.get("album")?,
        album_id: row.get("album_id")?,
        artist_id: row.get("artist_id")?,
        duration: row.get("duration")?,
        stream_url: row.get("stream_url")?,
        artwork_url: row.get("artwork_url")?,
        source: row.get("source")?,
        license: row.get("license")?,
        source_url: row.get("source_url")?,
        track_number: row.get("track_number")?,
        year: row.get("year")?,
        format: row.get("format")?,
    })
}

pub fn get_track(conn: &Connection, id: &str) -> rusqlite::Result<Option<Track>> {
    conn.query_row("SELECT * FROM tracks WHERE id = ?1", params![id], |r| {
        row_to_track(r)
    })
    .optional()
}

fn new_invite_code() -> String {
    let raw = uuid::Uuid::new_v4().simple().to_string();
    format!("PL-{}", &raw[..6].to_uppercase())
}

fn row_to_playlist(r: &rusqlite::Row<'_>, role: String) -> rusqlite::Result<Playlist> {
    let is_pub: i64 = r.get(7)?;
    let code: Option<String> = r.get(8)?;
    Ok(Playlist {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        created_at: r.get(3)?,
        updated_at: r.get(4)?,
        track_count: r.get::<_, i64>(5)? as usize,
        artwork_url: r.get(6)?,
        is_public: is_pub != 0,
        role,
        invite_code: code,
    })
}

pub fn list_playlists(conn: &Connection, user_id: &str) -> rusqlite::Result<Vec<Playlist>> {
    let mut stmt = conn.prepare(
        r#"SELECT p.id, p.name, p.description, p.created_at, p.updated_at,
                  (SELECT COUNT(*) FROM playlist_tracks pt WHERE pt.playlist_id = p.id) AS cnt,
                  (SELECT t.artwork_url FROM playlist_tracks pt
                     JOIN tracks t ON t.id = pt.track_id
                    WHERE pt.playlist_id = p.id AND t.artwork_url IS NOT NULL
                    ORDER BY pt.position LIMIT 1) AS art,
                  COALESCE(p.is_public, 1) AS is_pub,
                  p.invite_code,
                  CASE
                    WHEN p.user_id = ?1 THEN 'owner'
                    ELSE COALESCE(pc.role, 'viewer')
                  END AS my_role
             FROM playlists p
             LEFT JOIN playlist_collaborators pc
               ON pc.playlist_id = p.id AND pc.user_id = ?1
            WHERE p.user_id = ?1 OR ( ?1 <> '' AND pc.user_id IS NOT NULL )
            ORDER BY p.updated_at DESC"#,
    )?;
    let rows = stmt.query_map(params![user_id], |r| {
        let role: String = r.get(9)?;
        row_to_playlist(r, role)
    })?;
    rows.collect()
}

pub fn list_public_playlists(conn: &Connection, owner_id: &str) -> rusqlite::Result<Vec<Playlist>> {
    let mut stmt = conn.prepare(
        r#"SELECT p.id, p.name, p.description, p.created_at, p.updated_at,
                  (SELECT COUNT(*) FROM playlist_tracks pt WHERE pt.playlist_id = p.id) AS cnt,
                  (SELECT t.artwork_url FROM playlist_tracks pt
                     JOIN tracks t ON t.id = pt.track_id
                    WHERE pt.playlist_id = p.id AND t.artwork_url IS NOT NULL
                    ORDER BY pt.position LIMIT 1) AS art,
                  COALESCE(p.is_public, 1) AS is_pub,
                  NULL AS invite_code
             FROM playlists p
            WHERE p.user_id = ?1 AND COALESCE(p.is_public, 1) = 1
            ORDER BY p.updated_at DESC"#,
    )?;
    let rows = stmt.query_map(params![owner_id], |r| row_to_playlist(r, "viewer".to_string()))?;
    rows.collect()
}

pub fn get_setting(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        params![key],
        |r| r.get(0),
    )
    .optional()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

// ------------------------------------------------------------------ likes

pub fn is_liked(conn: &Connection, user_id: &str, track_id: &str) -> rusqlite::Result<bool> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM likes WHERE user_id = ?1 AND track_id = ?2",
            params![user_id, track_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

/// Toggle a like and return the new state.
pub fn toggle_like(conn: &Connection, user_id: &str, t: &Track) -> rusqlite::Result<bool> {
    upsert_track(conn, t)?;
    if is_liked(conn, user_id, &t.id)? {
        conn.execute(
            "DELETE FROM likes WHERE user_id = ?1 AND track_id = ?2",
            params![user_id, t.id],
        )?;
        Ok(false)
    } else {
        conn.execute(
            "INSERT INTO likes (user_id, track_id) VALUES (?1, ?2)
             ON CONFLICT(user_id, track_id) DO NOTHING",
            params![user_id, t.id],
        )?;
        Ok(true)
    }
}

pub fn list_likes(conn: &Connection, user_id: &str) -> rusqlite::Result<Vec<Track>> {
    let mut stmt = conn.prepare(
        r#"SELECT t.* FROM likes l JOIN tracks t ON t.id = l.track_id
            WHERE l.user_id = ?1
            ORDER BY l.liked_at DESC"#,
    )?;
    let rows = stmt.query_map(params![user_id], |r| row_to_track(r))?;
    rows.collect()
}

#[allow(dead_code)]
pub fn liked_artists(
    conn: &Connection,
    user_id: &str,
    limit: usize,
) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        r#"SELECT t.artist FROM likes l JOIN tracks t ON t.id = l.track_id
            WHERE l.user_id = ?1
            GROUP BY t.artist ORDER BY COUNT(*) DESC LIMIT ?2"#,
    )?;
    let rows = stmt.query_map(params![user_id, limit as i64], |r| r.get::<_, String>(0))?;
    rows.collect()
}

// ----------------------------------------------------------------- history

pub fn record_play(conn: &Connection, user_id: &str, t: &Track) -> rusqlite::Result<()> {
    upsert_track(conn, t)?;
    conn.execute(
        "INSERT INTO recent (user_id, track_id, played_at, play_count)
         VALUES (?1, ?2, unixepoch(), 1)
         ON CONFLICT(user_id, track_id) DO UPDATE SET
            played_at = unixepoch(),
            play_count = recent.play_count + 1",
        params![user_id, t.id],
    )?;
    Ok(())
}

pub fn list_recent(
    conn: &Connection,
    user_id: &str,
    limit: usize,
) -> rusqlite::Result<Vec<Track>> {
    let mut stmt = conn.prepare(
        r#"SELECT t.* FROM recent r JOIN tracks t ON t.id = r.track_id
            WHERE r.user_id = ?1
            ORDER BY r.played_at DESC LIMIT ?2"#,
    )?;
    let rows = stmt.query_map(params![user_id, limit as i64], |r| row_to_track(r))?;
    rows.collect()
}

pub fn clear_recent(conn: &Connection, user_id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM recent WHERE user_id = ?1", params![user_id])?;
    Ok(())
}

pub fn add_search_history(conn: &Connection, query: &str) -> rusqlite::Result<()> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO search_history (query, searched_at) VALUES (?1, unixepoch())
         ON CONFLICT(query) DO UPDATE SET searched_at = unixepoch()",
        params![q],
    )?;
    conn.execute(
        "DELETE FROM search_history WHERE query NOT IN
            (SELECT query FROM search_history ORDER BY searched_at DESC LIMIT 12)",
        [],
    )?;
    Ok(())
}

pub fn list_local_tracks(conn: &Connection) -> rusqlite::Result<Vec<Track>> {
    let mut stmt = conn.prepare(
        "SELECT id, title, artist, album, album_id, artist_id, duration, stream_url, artwork_url,
                source, license, source_url, track_number, year, format
         FROM tracks WHERE source = 'local' ORDER BY title COLLATE NOCASE ASC",
    )?;
    let rows = stmt.query_map([], row_to_track)?;
    rows.collect()
}

pub fn get_playlist_detail(conn: &Connection, id: &str) -> rusqlite::Result<Option<PlaylistDetail>> {
    let Some(playlist) = get_playlist_any(conn, id)? else {
        return Ok(None);
    };
    let tracks = playlist_tracks(conn, id)?;
    let collaborators = list_playlist_collaborators(conn, id, "").unwrap_or_default();
    Ok(Some(PlaylistDetail {
        playlist,
        tracks,
        collaborators,
    }))
}

pub fn list_search_history(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt =
        conn.prepare("SELECT query FROM search_history ORDER BY searched_at DESC LIMIT 12")?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    rows.collect()
}

pub fn delete_search_history_item(conn: &Connection, query: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM search_history WHERE query = ?1", params![query])?;
    Ok(())
}

pub fn clear_search_history(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM search_history", [])?;
    Ok(())
}

// --------------------------------------------------------------- playlists

pub fn get_playlist(conn: &Connection, user_id: &str, id: &str) -> rusqlite::Result<Option<Playlist>> {
    Ok(list_playlists(conn, user_id)?
        .into_iter()
        .find(|p| p.id == id))
}

pub fn get_playlist_any(conn: &Connection, id: &str) -> rusqlite::Result<Option<Playlist>> {
    conn.query_row(
        r#"SELECT p.id, p.name, p.description, p.created_at, p.updated_at,
                  (SELECT COUNT(*) FROM playlist_tracks pt WHERE pt.playlist_id = p.id) AS cnt,
                  (SELECT t.artwork_url FROM playlist_tracks pt
                     JOIN tracks t ON t.id = pt.track_id
                    WHERE pt.playlist_id = p.id AND t.artwork_url IS NOT NULL
                    ORDER BY pt.position LIMIT 1) AS art,
                  COALESCE(p.is_public, 1) AS is_pub,
                  NULL AS invite_code
             FROM playlists p
            WHERE p.id = ?1"#,
        params![id],
        |r| row_to_playlist(r, "viewer".to_string()),
    )
    .optional()
}

pub fn playlist_member_role(
    conn: &Connection,
    playlist_id: &str,
    user_id: &str,
) -> rusqlite::Result<Option<String>> {
    let owner: Option<String> = conn
        .query_row(
            "SELECT user_id FROM playlists WHERE id = ?1",
            params![playlist_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(owner_id) = owner else {
        return Ok(None);
    };
    if owner_id == user_id {
        return Ok(Some("owner".to_string()));
    }
    if user_id.is_empty() {
        return Ok(None);
    }
    let collab_role: Option<String> = conn
        .query_row(
            "SELECT role FROM playlist_collaborators WHERE playlist_id = ?1 AND user_id = ?2",
            params![playlist_id, user_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(collab_role)
}

pub fn create_playlist(
    conn: &Connection,
    user_id: &str,
    name: &str,
    description: Option<&str>,
) -> rusqlite::Result<Playlist> {
    let id = uuid::Uuid::new_v4().to_string();
    let code = new_invite_code();
    conn.execute(
        "INSERT INTO playlists (id, name, description, user_id, is_public, invite_code)
         VALUES (?1, ?2, ?3, ?4, 1, ?5)",
        params![id, name, description, user_id, code],
    )?;
    Ok(Playlist {
        id,
        name: name.to_string(),
        description: description.map(|s| s.to_string()),
        created_at: now(),
        updated_at: now(),
        track_count: 0,
        artwork_url: None,
        is_public: true,
        role: "owner".to_string(),
        invite_code: Some(code),
    })
}

pub fn set_playlist_visibility(
    conn: &Connection,
    id: &str,
    is_public: bool,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE playlists SET is_public = ?2, updated_at = unixepoch() WHERE id = ?1",
        params![id, if is_public { 1 } else { 0 }],
    )?;
    Ok(())
}

pub fn ensure_playlist_invite_code(
    conn: &Connection,
    playlist_id: &str,
    regenerate: bool,
) -> rusqlite::Result<String> {
    if !regenerate {
        if let Some(existing) = conn
            .query_row(
                "SELECT invite_code FROM playlists WHERE id = ?1",
                params![playlist_id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten()
        {
            if !existing.trim().is_empty() {
                return Ok(existing);
            }
        }
    }
    let code = new_invite_code();
    conn.execute(
        "UPDATE playlists SET invite_code = ?2 WHERE id = ?1",
        params![playlist_id, code],
    )?;
    Ok(code)
}

pub fn list_playlist_collaborators(
    conn: &Connection,
    playlist_id: &str,
    viewer_id: &str,
) -> rusqlite::Result<Vec<PlaylistCollaborator>> {
    let mut stmt = conn.prepare(
        r#"SELECT u.*, pc.role AS collab_role, pc.created_at AS collab_created_at
             FROM playlist_collaborators pc
             JOIN users u ON u.id = pc.user_id
            WHERE pc.playlist_id = ?1
            ORDER BY pc.created_at ASC"#,
    )?;
    let rows = stmt
        .query_map(params![playlist_id], |r| {
            let user = row_to_user(r)?;
            let role: String = r.get("collab_role")?;
            let created_at: i64 = r.get("collab_created_at")?;
            Ok((user, role, created_at))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    rows.into_iter()
        .map(|(user, role, created_at)| {
            Ok(PlaylistCollaborator {
                user: to_public_user(conn, viewer_id, user)?,
                role,
                created_at,
            })
        })
        .collect()
}

pub fn upsert_playlist_collaborator_by_username(
    conn: &Connection,
    playlist_id: &str,
    owner_id: &str,
    username_or_id: &str,
    role: &str,
) -> Result<(), String> {
    let clean = username_or_id.trim().trim_start_matches('@');
    if clean.is_empty() {
        return Err("Enter a username".into());
    }
    if role != "viewer" && role != "editor" {
        return Err("Role must be 'viewer' or 'editor'".into());
    }
    let target_id: Option<String> = conn
        .query_row(
            "SELECT id FROM users WHERE username = ?1 COLLATE NOCASE OR id = ?1 LIMIT 1",
            params![clean],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some(uid) = target_id else {
        return Err(format!("User @{clean} was not found"));
    };
    if uid == owner_id {
        return Err("You are already the owner of this playlist".into());
    }
    conn.execute(
        "INSERT INTO playlist_collaborators (playlist_id, user_id, role, invited_by)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(playlist_id, user_id) DO UPDATE SET role = excluded.role",
        params![playlist_id, uid, role, owner_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn remove_playlist_collaborator(
    conn: &Connection,
    playlist_id: &str,
    target_user_id: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM playlist_collaborators WHERE playlist_id = ?1 AND user_id = ?2",
        params![playlist_id, target_user_id],
    )?;
    Ok(())
}

pub fn join_playlist_by_code(
    conn: &Connection,
    user_id: &str,
    code: &str,
) -> Result<Playlist, String> {
    if user_id.is_empty() {
        return Err("Please sign in to join a playlist with an invite code".into());
    }
    let clean = code.trim().to_uppercase();
    if clean.is_empty() {
        return Err("Enter an invite code".into());
    }
    let found: Option<(String, String)> = conn
        .query_row(
            "SELECT id, user_id FROM playlists WHERE UPPER(invite_code) = ?1",
            params![clean],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some((pid, owner_id)) = found else {
        return Err("Invalid or expired playlist invite code".into());
    };
    if owner_id != user_id {
        conn.execute(
            "INSERT INTO playlist_collaborators (playlist_id, user_id, role, invited_by)
             VALUES (?1, ?2, 'viewer', ?3)
             ON CONFLICT(playlist_id, user_id) DO NOTHING",
            params![pid, user_id, owner_id],
        )
        .map_err(|e| e.to_string())?;
    }
    get_playlist(conn, user_id, &pid)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Playlist not found".into())
}

pub fn rename_playlist(
    conn: &Connection,
    id: &str,
    name: &str,
    description: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE playlists SET name = ?2, description = ?3, updated_at = unixepoch()
          WHERE id = ?1",
        params![id, name, description],
    )?;
    Ok(())
}

pub fn delete_playlist(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn playlist_tracks(conn: &Connection, id: &str) -> rusqlite::Result<Vec<Track>> {
    let mut stmt = conn.prepare(
        r#"SELECT t.* FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
            WHERE pt.playlist_id = ?1 ORDER BY pt.position ASC"#,
    )?;
    let rows = stmt.query_map(params![id], |r| row_to_track(r))?;
    rows.collect()
}

pub fn add_to_playlist(conn: &Connection, playlist_id: &str, t: &Track) -> rusqlite::Result<()> {
    upsert_track(conn, t)?;
    let next: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)
         ON CONFLICT(playlist_id, track_id) DO NOTHING",
        params![playlist_id, t.id, next],
    )?;
    conn.execute(
        "UPDATE playlists SET updated_at = unixepoch() WHERE id = ?1",
        params![playlist_id],
    )?;
    Ok(())
}

pub fn add_tracks_to_playlist(
    conn: &Connection,
    playlist_id: &str,
    tracks: &[Track],
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    let mut next: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    for t in tracks {
        upsert_track(&tx, t)?;
        let inserted = tx.execute(
            "INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)
             ON CONFLICT(playlist_id, track_id) DO NOTHING",
            params![playlist_id, t.id, next],
        )?;
        if inserted > 0 {
            next += 1;
        }
    }
    tx.execute(
        "UPDATE playlists SET updated_at = unixepoch() WHERE id = ?1",
        params![playlist_id],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn remove_from_playlist(
    conn: &Connection,
    playlist_id: &str,
    track_id: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
        params![playlist_id, track_id],
    )?;
    conn.execute(
        "UPDATE playlists SET updated_at = unixepoch() WHERE id = ?1",
        params![playlist_id],
    )?;
    Ok(())
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ------------------------------------------------------------------- users

fn row_to_user(row: &rusqlite::Row<'_>) -> rusqlite::Result<User> {
    Ok(User {
        id: row.get("id")?,
        username: row.get("username")?,
        display_name: row.get("display_name")?,
        avatar_color: row.get("avatar_color")?,
        avatar_url: row.get("avatar_url").unwrap_or(None),
        banner_url: row.get("banner_url").unwrap_or(None),
        bio: row.get("bio")?,
        created_at: row.get("created_at")?,
    })
}

pub fn find_user_by_username(
    conn: &Connection,
    username: &str,
) -> rusqlite::Result<Option<(User, String)>> {
    conn.query_row(
        "SELECT * FROM users WHERE username = ?1 COLLATE NOCASE",
        params![username],
        |r| Ok((row_to_user(r)?, r.get::<_, String>("password_hash")?)),
    )
    .optional()
}

pub fn get_user(conn: &Connection, id: &str) -> rusqlite::Result<Option<User>> {
    conn.query_row("SELECT * FROM users WHERE id = ?1", params![id], |r| {
        row_to_user(r)
    })
    .optional()
}

pub fn create_user(
    conn: &Connection,
    username: &str,
    display_name: &str,
    password_hash: &str,
    avatar_color: &str,
) -> rusqlite::Result<User> {
    let id = uuid::Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO users (id, username, display_name, password_hash, avatar_color)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, username, display_name, password_hash, avatar_color],
    )?;
    Ok(User {
        id,
        username: username.to_string(),
        display_name: display_name.to_string(),
        avatar_color: avatar_color.to_string(),
        avatar_url: None,
        banner_url: None,
        bio: None,
        created_at: now(),
    })
}

pub fn update_user_profile(
    conn: &Connection,
    id: &str,
    display_name: &str,
    bio: Option<&str>,
    avatar_color: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE users SET display_name = ?2, bio = ?3, avatar_color = ?4 WHERE id = ?1",
        params![id, display_name, bio, avatar_color],
    )?;
    Ok(())
}

pub fn update_user_media(
    conn: &Connection,
    id: &str,
    kind: &str,
    url: Option<&str>,
) -> rusqlite::Result<()> {
    let sql = match kind {
        "banner" => "UPDATE users SET banner_url = ?2 WHERE id = ?1",
        _ => "UPDATE users SET avatar_url = ?2 WHERE id = ?1",
    };
    conn.execute(sql, params![id, url])?;
    Ok(())
}

pub fn save_session(
    conn: &Connection,
    token_hash: &str,
    user_id: &str,
    ttl_seconds: i64,
) -> rusqlite::Result<()> {
    let expires_at = now() + ttl_seconds;
    conn.execute(
        "INSERT INTO sessions (token_hash, user_id, expires_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(token_hash) DO UPDATE SET user_id = excluded.user_id, expires_at = excluded.expires_at",
        params![token_hash, user_id, expires_at],
    )?;
    Ok(())
}

pub fn lookup_session(conn: &Connection, token_hash: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT user_id FROM sessions WHERE token_hash = ?1 AND expires_at > unixepoch()",
        params![token_hash],
        |r| r.get(0),
    )
    .optional()
}

pub fn delete_session(conn: &Connection, token_hash: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM sessions WHERE token_hash = ?1", params![token_hash])?;
    Ok(())
}

pub fn prune_expired_sessions(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM sessions WHERE expires_at <= unixepoch()", [])?;
    Ok(())
}

pub fn user_stats(
    conn: &Connection,
    user_id: &str,
) -> rusqlite::Result<(usize, usize, usize, usize, usize)> {
    let likes: i64 = conn.query_row(
        "SELECT COUNT(*) FROM likes WHERE user_id = ?1",
        params![user_id],
        |r| r.get(0),
    )?;
    let playlists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM playlists WHERE user_id = ?1",
        params![user_id],
        |r| r.get(0),
    )?;
    let plays: i64 = conn.query_row(
        "SELECT COALESCE(SUM(play_count), 0) FROM recent WHERE user_id = ?1",
        params![user_id],
        |r| r.get(0),
    )?;
    let followers: i64 = if user_id.is_empty() {
        0
    } else {
        conn.query_row(
            "SELECT COUNT(*) FROM follows WHERE following_id = ?1",
            params![user_id],
            |r| r.get(0),
        )?
    };
    let following: i64 = if user_id.is_empty() {
        0
    } else {
        conn.query_row(
            "SELECT COUNT(*) FROM follows WHERE follower_id = ?1",
            params![user_id],
            |r| r.get(0),
        )?
    };
    Ok((
        likes as usize,
        playlists as usize,
        plays as usize,
        followers as usize,
        following as usize,
    ))
}

pub fn top_tracks(conn: &Connection, user_id: &str, limit: usize) -> rusqlite::Result<Vec<Track>> {
    let mut stmt = conn.prepare(
        r#"SELECT t.* FROM recent r JOIN tracks t ON t.id = r.track_id
            WHERE r.user_id = ?1
            ORDER BY r.play_count DESC, r.played_at DESC
            LIMIT ?2"#,
    )?;
    let rows = stmt.query_map(params![user_id, limit as i64], |r| row_to_track(r))?;
    rows.collect()
}

pub fn top_artists(
    conn: &Connection,
    user_id: &str,
    limit: usize,
) -> rusqlite::Result<Vec<TopArtist>> {
    let mut stmt = conn.prepare(
        r#"SELECT t.artist,
                  MAX(t.artist_id) AS artist_id,
                  MAX(t.artwork_url) AS artwork_url,
                  SUM(r.play_count) AS total_plays
             FROM recent r
             JOIN tracks t ON t.id = r.track_id
            WHERE r.user_id = ?1
            GROUP BY lower(t.artist)
            ORDER BY total_plays DESC, MAX(r.played_at) DESC
            LIMIT ?2"#,
    )?;
    let rows = stmt.query_map(params![user_id, limit as i64], |r| {
        Ok(TopArtist {
            name: r.get(0)?,
            artist_id: r.get(1)?,
            artwork_url: r.get(2)?,
            play_count: r.get::<_, i64>(3)? as usize,
        })
    })?;
    rows.collect()
}

pub fn profile_insights(conn: &Connection, user_id: &str) -> rusqlite::Result<ProfileInsights> {
    Ok(ProfileInsights {
        top_tracks: top_tracks(conn, user_id, 10)?,
        top_artists: top_artists(conn, user_id, 8)?,
    })
}

fn to_public_user(
    conn: &Connection,
    viewer_id: &str,
    user: User,
) -> rusqlite::Result<PublicUser> {
    let followers_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM follows WHERE following_id = ?1",
        params![user.id],
        |r| r.get(0),
    )?;
    let following_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM follows WHERE follower_id = ?1",
        params![user.id],
        |r| r.get(0),
    )?;
    let is_following = if viewer_id.is_empty() || viewer_id == user.id {
        false
    } else {
        conn.query_row(
            "SELECT 1 FROM follows WHERE follower_id = ?1 AND following_id = ?2",
            params![viewer_id, user.id],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
        .is_some()
    };
    Ok(PublicUser {
        id: user.id,
        username: user.username,
        display_name: user.display_name,
        avatar_color: user.avatar_color,
        avatar_url: user.avatar_url,
        banner_url: user.banner_url,
        bio: user.bio,
        created_at: user.created_at,
        followers_count: followers_count as usize,
        following_count: following_count as usize,
        is_following,
    })
}

pub fn search_users(
    conn: &Connection,
    viewer_id: &str,
    query: &str,
) -> rusqlite::Result<Vec<PublicUser>> {
    let q = query.trim().to_lowercase();
    let mut stmt = if q.is_empty() {
        conn.prepare(
            "SELECT * FROM users WHERE id <> ?1 ORDER BY created_at DESC LIMIT 20",
        )?
    } else {
        conn.prepare(
            "SELECT * FROM users
              WHERE id <> ?1
                AND (lower(username) LIKE ?2 OR lower(display_name) LIKE ?2)
              ORDER BY display_name ASC LIMIT 20",
        )?
    };
    let users: Vec<User> = if q.is_empty() {
        stmt.query_map(params![viewer_id], |r| row_to_user(r))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    } else {
        let like = format!("%{q}%");
        stmt.query_map(params![viewer_id, like], |r| row_to_user(r))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    users
        .into_iter()
        .map(|u| to_public_user(conn, viewer_id, u))
        .collect()
}

pub fn follow_user(
    conn: &Connection,
    follower_id: &str,
    following_id: &str,
) -> rusqlite::Result<()> {
    if follower_id.is_empty() || follower_id == following_id {
        return Ok(());
    }
    conn.execute(
        "INSERT OR IGNORE INTO follows (follower_id, following_id) VALUES (?1, ?2)",
        params![follower_id, following_id],
    )?;
    Ok(())
}

pub fn unfollow_user(
    conn: &Connection,
    follower_id: &str,
    following_id: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM follows WHERE follower_id = ?1 AND following_id = ?2",
        params![follower_id, following_id],
    )?;
    Ok(())
}

pub fn list_following(conn: &Connection, user_id: &str) -> rusqlite::Result<Vec<PublicUser>> {
    let mut stmt = conn.prepare(
        r#"SELECT u.* FROM follows f
             JOIN users u ON u.id = f.following_id
            WHERE f.follower_id = ?1
            ORDER BY f.created_at DESC"#,
    )?;
    let users = stmt
        .query_map(params![user_id], |r| row_to_user(r))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    users
        .into_iter()
        .map(|u| to_public_user(conn, user_id, u))
        .collect()
}

pub fn list_followers(conn: &Connection, user_id: &str) -> rusqlite::Result<Vec<PublicUser>> {
    let mut stmt = conn.prepare(
        r#"SELECT u.* FROM follows f
             JOIN users u ON u.id = f.follower_id
            WHERE f.following_id = ?1
            ORDER BY f.created_at DESC"#,
    )?;
    let users = stmt
        .query_map(params![user_id], |r| row_to_user(r))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    users
        .into_iter()
        .map(|u| to_public_user(conn, user_id, u))
        .collect()
}

pub fn friend_activity(
    conn: &Connection,
    user_id: &str,
) -> rusqlite::Result<Vec<FriendActivityItem>> {
    let following = list_following(conn, user_id)?;
    let mut items = Vec::with_capacity(following.len());
    for friend in following {
        let last: Option<(Track, i64)> = conn
            .query_row(
                r#"SELECT t.*, r.played_at
                     FROM recent r
                     JOIN tracks t ON t.id = r.track_id
                    WHERE r.user_id = ?1
                    ORDER BY r.played_at DESC
                    LIMIT 1"#,
                params![friend.id],
                |r| Ok((row_to_track(r)?, r.get::<_, i64>("played_at")?)),
            )
            .optional()?;
        let (last_track, played_at) = match last {
            Some((t, ts)) => (Some(t), Some(ts)),
            None => (None, None),
        };
        items.push(FriendActivityItem {
            user: friend,
            last_track,
            played_at,
        });
    }
    items.sort_by(|a, b| b.played_at.unwrap_or(0).cmp(&a.played_at.unwrap_or(0)));
    Ok(items)
}

pub fn public_profile_detail(
    conn: &Connection,
    viewer_id: &str,
    target_id: &str,
) -> rusqlite::Result<Option<PublicProfileDetail>> {
    let Some(user) = get_user(conn, target_id)? else {
        return Ok(None);
    };
    let pub_user = to_public_user(conn, viewer_id, user)?;
    let playlists = list_public_playlists(conn, target_id)?;
    let top_tracks = top_tracks(conn, target_id, 10)?;
    let top_artists = top_artists(conn, target_id, 6)?;
    let (likes_count, _, plays_count, _, _) = user_stats(conn, target_id)?;
    Ok(Some(PublicProfileDetail {
        user: pub_user,
        playlists,
        top_tracks,
        top_artists,
        likes_count,
        plays_count,
    }))
}

pub fn load_settings(conn: &Connection) -> AppSettings {
    let num = |k: &str, d: f64| -> f64 {
        get_setting(conn, k)
            .ok()
            .flatten()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let flag = |k: &str, d: bool| -> bool {
        get_setting(conn, k)
            .ok()
            .flatten()
            .map(|v| v == "1" || v == "true")
            .unwrap_or(d)
    };
    AppSettings {
        volume: num("volume", 0.8),
        muted: flag("muted", false),
        shuffle: flag("shuffle", false),
        repeat: get_setting(conn, "repeat")
            .ok()
            .flatten()
            .unwrap_or_else(|| "off".into()),
        last_track_id: get_setting(conn, "last_track_id").ok().flatten(),
    }
}
