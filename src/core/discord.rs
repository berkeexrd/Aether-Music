//! Native Discord Desktop Rich Presence client over local IPC pipes.
//!
//! Connects directly to Discord Desktop (`\\.\pipe\discord-ipc-0..9` on Windows,
//! `$XDG_RUNTIME_DIR/discord-ipc-N` or `/tmp/discord-ipc-N` on Unix) without
//! external crate dependencies. Supports Listening activity (`type: 2`), live
//! timestamps, YouTube URL action buttons, and "Listen Together" (`party` +
//! `secrets.join` + `ACTIVITY_JOIN` event forwarding).

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const DISCORD_CLIENT_ID: &str = "1580968880132849956";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordActivityInput {
    pub enabled: bool,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub artwork_url: Option<String>,
    pub video_id: Option<String>,
    pub playing: bool,
    pub progress_secs: f64,
    pub duration_secs: f64,
    pub show_timestamps: bool,
    pub listen_together: bool,
    pub show_buttons: bool,
    pub jam_code: Option<String>,
    pub jam_members: Option<u32>,
    pub jam_max_members: Option<u32>,
    pub is_host: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiscordStatus {
    pub enabled: bool,
    pub connected: bool,
    pub discord_running: bool,
    pub client_id_configured: bool,
    pub username: Option<String>,
    pub detail: Option<String>,
}

enum WorkerMsg {
    SetActivity(DiscordActivityInput),
    Clear,
    Refresh,
    Shutdown,
}

pub struct DiscordRpc {
    tx: Sender<WorkerMsg>,
    status: Arc<Mutex<DiscordStatus>>,
    join_tx: Arc<Mutex<Option<Sender<String>>>>,
}

impl DiscordRpc {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let status = Arc::new(Mutex::new(DiscordStatus::default()));
        let join_tx = Arc::new(Mutex::new(None));

        let worker_status = Arc::clone(&status);
        let worker_join = Arc::clone(&join_tx);
        std::thread::spawn(move || worker_loop(rx, worker_status, worker_join));

        Self {
            tx,
            status,
            join_tx,
        }
    }

    pub fn set_join_sender(&self, tx: Sender<String>) {
        *self.join_tx.lock() = Some(tx);
    }

    pub fn set_activity(&self, input: DiscordActivityInput) {
        let _ = self.tx.send(WorkerMsg::SetActivity(input));
    }

    pub fn clear(&self) {
        let _ = self.tx.send(WorkerMsg::Clear);
    }

    pub fn status(&self) -> DiscordStatus {
        let _ = self.tx.send(WorkerMsg::Refresh);
        let mut snap = self.status.lock().clone();
        if !snap.connected {
            snap.discord_running = any_pipe_present();
        }
        snap
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(WorkerMsg::Shutdown);
    }
}

impl Drop for DiscordRpc {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct IpcConn {
    pipe: File,
    client_id: String,
}

impl IpcConn {
    fn connect(client_id: &str) -> Result<(Self, Option<String>), String> {
        let mut last_err = String::from("Discord Desktop is not running");
        for idx in 0..10 {
            let Some(mut pipe) = open_ipc_pipe(idx) else {
                continue;
            };

            let hs = json!({
                "v": 1,
                "client_id": client_id,
            });
            if let Err(e) = write_packet(&mut pipe, OP_HANDSHAKE, &hs) {
                last_err = format!("Discord handshake write failed: {e}");
                continue;
            }

            let (op, val) = match read_packet_blocking(&mut pipe) {
                Ok(pkt) => pkt,
                Err(e) => {
                    last_err = format!("Discord handshake read failed: {e}");
                    continue;
                }
            };

            if op == OP_CLOSE || val.get("evt").and_then(Value::as_str) == Some("ERROR") {
                let msg = val
                    .pointer("/data/message")
                    .and_then(Value::as_str)
                    .unwrap_or("Invalid Discord Client ID or handshake rejected");
                return Err(msg.to_string());
            }

            let username = val
                .pointer("/data/user/username")
                .and_then(Value::as_str)
                .map(|s| s.to_string());

            let sub = json!({
                "cmd": "SUBSCRIBE",
                "evt": "ACTIVITY_JOIN",
                "nonce": "aether-sub-join",
            });
            let _ = write_packet(&mut pipe, OP_FRAME, &sub);

            return Ok((
                Self {
                    pipe,
                    client_id: client_id.to_string(),
                },
                username,
            ));
        }

        Err(last_err)
    }

    fn send_frame(&mut self, payload: &Value) -> Result<(), String> {
        write_packet(&mut self.pipe, OP_FRAME, payload)
    }

    fn close(mut self) {
        let _ = write_packet(&mut self.pipe, OP_CLOSE, &json!({}));
    }
}

fn worker_loop(
    rx: Receiver<WorkerMsg>,
    status: Arc<Mutex<DiscordStatus>>,
    join_tx: Arc<Mutex<Option<Sender<String>>>>,
) {
    let mut conn: Option<IpcConn> = None;
    let mut desired: Option<DiscordActivityInput> = None;
    let mut last_retry = Instant::now() - Duration::from_secs(10);

    loop {
        match rx.recv_timeout(Duration::from_millis(350)) {
            Ok(WorkerMsg::Shutdown) => {
                if let Some(c) = conn.take() {
                    c.close();
                }
                break;
            }
            Ok(WorkerMsg::Clear) => {
                if let Some(mut c) = conn.take() {
                    let _ = c.send_frame(&build_clear_frame());
                    c.close();
                }
                desired = None;
                let mut st = status.lock();
                st.connected = false;
                st.detail = None;
            }
            Ok(WorkerMsg::Refresh) => {
                // Force an immediate reconnect check if currently disconnected.
                last_retry = Instant::now() - Duration::from_secs(10);
            }
            Ok(WorkerMsg::SetActivity(input)) => {
                desired = Some(input);
                sync_connection(&mut conn, desired.as_ref(), &status, &mut last_retry, true);
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some(ref input) = desired {
                    if input.enabled && conn.is_none() && last_retry.elapsed() >= Duration::from_secs(5)
                    {
                        sync_connection(&mut conn, desired.as_ref(), &status, &mut last_retry, false);
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }

        // Drain any pending IPC frames (errors or ACTIVITY_JOIN invites) without blocking.
        if let Some(ref mut c) = conn {
            let mut drop_conn = false;
            while let Some(pkt) = try_read_packet(&mut c.pipe) {
                match pkt {
                    Ok((OP_CLOSE, _)) => {
                        drop_conn = true;
                        break;
                    }
                    Ok((_, val)) => {
                        let evt = val.get("evt").and_then(Value::as_str).unwrap_or("");
                        if evt == "ERROR" {
                            let msg = val
                                .pointer("/data/message")
                                .and_then(Value::as_str)
                                .unwrap_or("Discord activity error");
                            status.lock().detail = Some(msg.to_string());
                        } else if evt == "ACTIVITY_JOIN" {
                            if let Some(secret) = val.pointer("/data/secret").and_then(Value::as_str)
                            {
                                if let Some(code) = secret.strip_prefix("aether:jam:") {
                                    if let Some(tx) = join_tx.lock().as_ref() {
                                        let _ = tx.send(code.to_string());
                                    }
                                }
                            }
                        }
                    }
                    Err(err_msg) => {
                        status.lock().detail = Some(err_msg);
                        drop_conn = true;
                        break;
                    }
                }
            }
            if drop_conn {
                conn = None;
                let mut st = status.lock();
                st.connected = false;
            }
        }
    }
}

fn sync_connection(
    conn: &mut Option<IpcConn>,
    desired: Option<&DiscordActivityInput>,
    status: &Arc<Mutex<DiscordStatus>>,
    last_retry: &mut Instant,
    force_now: bool,
) {
    let Some(input) = desired else {
        return;
    };

    let cid = DISCORD_CLIENT_ID;
    let configured = true;

    if !input.enabled {
        if let Some(mut c) = conn.take() {
            let _ = c.send_frame(&build_clear_frame());
            c.close();
        }
        let mut st = status.lock();
        st.enabled = false;
        st.connected = false;
        st.client_id_configured = configured;
        st.discord_running = any_pipe_present();
        st.detail = None;
        return;
    }

    if let Some(existing) = conn.as_ref() {
        if existing.client_id != cid {
            if let Some(old) = conn.take() {
                old.close();
            }
        }
    }

    if conn.is_none() && (force_now || last_retry.elapsed() >= Duration::from_secs(5)) {
        *last_retry = Instant::now();
        match IpcConn::connect(cid) {
            Ok((new_conn, username)) => {
                *conn = Some(new_conn);
                let mut st = status.lock();
                st.enabled = true;
                st.connected = true;
                st.client_id_configured = true;
                st.discord_running = true;
                st.username = username;
                st.detail = None;
            }
            Err(err_msg) => {
                let mut st = status.lock();
                st.enabled = true;
                st.connected = false;
                st.client_id_configured = true;
                st.discord_running = any_pipe_present();
                st.detail = Some(err_msg);
                return;
            }
        }
    }

    if let Some(c) = conn.as_mut() {
        let frame = build_activity_frame(input);
        if let Err(err_msg) = c.send_frame(&frame) {
            *conn = None;
            let mut st = status.lock();
            st.connected = false;
            st.detail = Some(err_msg);
        } else {
            let mut st = status.lock();
            st.enabled = true;
            st.connected = true;
            st.client_id_configured = true;
            st.discord_running = true;
        }
    }
}

fn fit_rpc_str(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return "Aether Music".to_string();
    }
    let mut out: String = trimmed.chars().take(max_chars).collect();
    if out.chars().count() < 2 {
        out.push(' ');
    }
    out
}

fn build_clear_frame() -> Value {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
        },
        "nonce": nonce_now(),
    })
}

fn build_activity_frame(input: &DiscordActivityInput) -> Value {
    let pid = std::process::id();
    let title = input
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let Some(track_title) = title else {
        // Idle inside Aether Music (optionally in a Jam room waiting for music).
        let jam_code = input
            .jam_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let mut activity = serde_json::Map::new();
        activity.insert("type".to_string(), json!(2));
        activity.insert("details".to_string(), json!("Aether Music"));
        if let (true, Some(code)) = (input.listen_together, jam_code) {
            let members = input.jam_members.unwrap_or(1).max(1);
            let max_m = input.jam_max_members.unwrap_or(10).max(members);
            activity.insert(
                "state".to_string(),
                json!(fit_rpc_str(&format!("Birlikte Dinle · Oda {code}"), 128)),
            );
            activity.insert(
                "party".to_string(),
                json!({
                    "id": format!("aether-jam-{code}"),
                    "size": [members, max_m],
                }),
            );
            activity.insert(
                "secrets".to_string(),
                json!({ "join": format!("aether:jam:{code}") }),
            );
        } else {
            activity.insert("state".to_string(), json!("Müzik seçiliyor"));
        }
        return json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": pid, "activity": Value::Object(activity) },
            "nonce": nonce_now(),
        });
    };

    let artist_text = input
        .artist
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("YouTube Music");

    let jam_code = input
        .jam_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let in_jam = input.listen_together && jam_code.is_some();

    let state_line = if in_jam {
        let code = jam_code.unwrap_or("");
        let role = if input.is_host.unwrap_or(false) {
            "Jam Host"
        } else {
            "Jam"
        };
        format!("{artist_text} · {role} ({code})")
    } else if !input.playing {
        format!("{artist_text} · Duraklatıldı")
    } else {
        artist_text.to_string()
    };

    let mut activity = serde_json::Map::new();
    activity.insert("type".to_string(), json!(2));
    activity.insert("details".to_string(), json!(fit_rpc_str(track_title, 128)));
    activity.insert("state".to_string(), json!(fit_rpc_str(&state_line, 128)));

    // Timestamps (only while actively playing with a valid duration).
    if input.playing && input.show_timestamps && input.duration_secs > 1.0 {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let prog_ms = (input.progress_secs.max(0.0) * 1000.0) as i64;
        let dur_ms = (input.duration_secs * 1000.0) as i64;
        let start = now_ms - prog_ms;
        let end = start + dur_ms;
        activity.insert("timestamps".to_string(), json!({ "start": start, "end": end }));
    }

    // Assets (Discord accepts arbitrary HTTPS image URLs directly for large_image).
    let mut assets = serde_json::Map::new();
    if let Some(url) = input.artwork_url.as_deref().map(str::trim) {
        if url.starts_with("https://") && url.len() <= 256 {
            assets.insert("large_image".to_string(), json!(url));
        }
    }
    if let Some(album) = input.album.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        assets.insert("large_text".to_string(), json!(fit_rpc_str(album, 128)));
    }
    if !assets.is_empty() {
        activity.insert("assets".to_string(), Value::Object(assets));
    }

    // Discord IPC allows EITHER `party` + `secrets` (Listen Together join invite)
    // OR clickable `buttons`, never both in the same frame.
    if let (true, Some(code)) = (input.listen_together, jam_code) {
        let members = input.jam_members.unwrap_or(1).max(1);
        let max_m = input.jam_max_members.unwrap_or(10).max(members);
        activity.insert(
            "party".to_string(),
            json!({
                "id": format!("aether-jam-{code}"),
                "size": [members, max_m],
            }),
        );
        activity.insert(
            "secrets".to_string(),
            json!({
                "join": format!("aether:jam:{code}"),
            }),
        );
    } else if input.show_buttons {
        if let Some(vid) = input.video_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let clean_vid = vid.strip_prefix("youtube:").unwrap_or(vid);
            if !clean_vid.is_empty() && clean_vid.len() <= 32 {
                activity.insert(
                    "buttons".to_string(),
                    json!([
                        {
                            "label": "YouTube Music'te Dinle",
                            "url": format!("https://music.youtube.com/watch?v={clean_vid}"),
                        }
                    ]),
                );
            }
        }
    }

    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": Value::Object(activity),
        },
        "nonce": nonce_now(),
    })
}

fn nonce_now() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("aether-{ms}")
}

fn write_packet(pipe: &mut File, op: u32, payload: &Value) -> Result<(), String> {
    let json_bytes = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let len = json_bytes.len() as u32;
    let mut buf = Vec::with_capacity(8 + json_bytes.len());
    buf.extend_from_slice(&op.to_le_bytes());
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&json_bytes);
    pipe.write_all(&buf).map_err(|e| e.to_string())?;
    pipe.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn read_packet_blocking(pipe: &mut File) -> Result<(u32, Value), String> {
    let mut header = [0u8; 8];
    pipe.read_exact(&mut header).map_err(|e| e.to_string())?;
    let op = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > 1024 * 1024 {
        return Err("Discord IPC frame too large".to_string());
    }
    let mut body = vec![0u8; len];
    if len > 0 {
        pipe.read_exact(&mut body).map_err(|e| e.to_string())?;
    }
    let val: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    Ok((op, val))
}

fn try_read_packet(pipe: &mut File) -> Option<Result<(u32, Value), String>> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32")]
        extern "system" {
            fn PeekNamedPipe(
                h_named_pipe: std::os::windows::io::RawHandle,
                lp_buffer: *mut std::ffi::c_void,
                n_buffer_size: u32,
                lp_bytes_read: *mut u32,
                lp_total_bytes_avail: *mut u32,
                lp_bytes_left_this_message: *mut u32,
            ) -> i32;
        }
        let mut avail: u32 = 0;
        let ok = unsafe {
            PeekNamedPipe(
                pipe.as_raw_handle(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut avail,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Some(Err("Discord pipe disconnected".to_string()));
        }
        if avail < 8 {
            return None;
        }
        Some(read_packet_blocking(pipe))
    }
    #[cfg(not(windows))]
    {
        let _ = pipe;
        None
    }
}

fn pipe_path(index: u8) -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(format!(r"\\.\pipe\discord-ipc-{index}"))
    }
    #[cfg(not(windows))]
    {
        let base = std::env::var("XDG_RUNTIME_DIR")
            .or_else(|_| std::env::var("TMPDIR"))
            .unwrap_or_else(|_| "/tmp".to_string());
        PathBuf::from(base).join(format!("discord-ipc-{index}"))
    }
}

fn open_ipc_pipe(index: u8) -> Option<File> {
    let path = pipe_path(index);
    OpenOptions::new().read(true).write(true).open(&path).ok()
}

fn any_pipe_present() -> bool {
    (0..10).any(|i| open_ipc_pipe(i).is_some())
}
