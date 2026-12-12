//! Pure-Rust Supabase Realtime WebSocket client for:
//! 1. **Aether Connect (`aether-connect-{uid}`)**: Live presence of your PC & Android
//!    devices + instant one-click playback transfer between devices.
//! 2. **Aether Jam (`aether-jam:{CODE}`)**: Synchronized listen-along rooms where you
//!    can create/join a 6-character code, see live members, and sync playback with friends.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::mpsc as tokio_mpsc;
use tokio_tungstenite::tungstenite::Message;

use crate::core::models::Track;

const DEFAULT_SUPABASE_WS_HOST: &str = "";
const DEFAULT_SUPABASE_KEY: &str = "";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectDevice {
    pub device_id: String,
    pub name: String,
    pub kind: String,
    pub track: Option<Track>,
    pub position: f64,
    pub playing: bool,
    pub last_seen: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JamTrack {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration: f64,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JamMember {
    pub id: String,
    pub name: String,
    pub color: String,
    pub is_host: bool,
    pub joined_at: u64,
}

#[derive(Debug, Clone)]
pub struct JamRoomState {
    pub code: String,
    pub members: Vec<JamMember>,
    pub track: Option<JamTrack>,
    pub playing: bool,
    pub position: f64,
    pub is_host: bool,
    pub connected: bool,
}

#[derive(Debug, Clone)]
pub enum RealtimeEvent {
    ConnectDevices(Vec<ConnectDevice>),
    IncomingTransfer {
        track: Track,
        position: f64,
        playing: bool,
    },
    IncomingRemoteCmd {
        action: String,
        position: f64,
    },
    JamUpdated(JamRoomState),
    JamRemotePlayback {
        track: JamTrack,
        position: f64,
        playing: bool,
    },
    JamError(String),
}

pub enum ConnectCmd {
    UpdatePresence {
        track: Option<Track>,
        position: f64,
        playing: bool,
    },
    Transfer {
        target_device_id: String,
        track: Track,
        position: f64,
    },
    RemoteControl {
        target_device_id: String,
        action: String,
        position: f64,
    },
    Shutdown,
}

pub enum JamCmd {
    BroadcastState {
        track: Option<JamTrack>,
        position: f64,
        playing: bool,
    },
    Leave,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn generate_jam_code() -> String {
    const ALPHA: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let bytes = uuid::Uuid::new_v4();
    let raw = bytes.as_bytes();
    (0..6)
        .map(|i| ALPHA[(raw[i] as usize) % ALPHA.len()] as char)
        .collect()
}

pub fn desktop_device_id() -> String {
    let path = dirs::data_local_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("AetherMusic")
        .join("device_id.txt");
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let t = existing.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    let id = format!(
        "desktop-{}",
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    );
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let _ = std::fs::write(&path, &id);
    id
}

fn realtime_ws_url() -> String {
    let key = option_env!("VITE_SUPABASE_PUBLISHABLE_KEY").unwrap_or(DEFAULT_SUPABASE_KEY);
    let host = option_env!("VITE_SUPABASE_URL")
        .map(|u| {
            u.trim_start_matches("https://")
                .trim_start_matches("http://")
                .trim_end_matches('/')
        })
        .unwrap_or(DEFAULT_SUPABASE_WS_HOST);
    format!("wss://{host}/realtime/v1/websocket?apikey={key}&vsn=1.0.0")
}

pub fn spawn_connect_hub(
    rt: &tokio::runtime::Handle,
    uid: String,
    device_id: String,
    ev_tx: Sender<RealtimeEvent>,
    repaint: egui::Context,
) -> tokio_mpsc::UnboundedSender<ConnectCmd> {
    let (cmd_tx, mut cmd_rx) = tokio_mpsc::unbounded_channel::<ConnectCmd>();

    rt.spawn(async move {
        let topic = format!("realtime:aether-connect-{uid}");
        let url = realtime_ws_url();

        loop {
            let Ok((ws, _)) = tokio_tungstenite::connect_async(&url).await else {
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            };

            let (mut write, mut read) = ws.split();
            let mut ref_n: u64 = 1;
            let mut presence_map: HashMap<String, ConnectDevice> = HashMap::new();
            let mut joined = false;
            let mut latest_track: Option<Track> = None;
            let mut latest_pos: f64 = 0.0;
            let mut latest_playing: bool = false;

            // Join channel with presence enabled + broadcast
            let join_ref = ref_n.to_string();
            let join_msg = json!({
                "topic": topic,
                "event": "phx_join",
                "payload": {
                    "config": {
                        "broadcast": { "self": false },
                        "presence": { "key": device_id, "enabled": true }
                    }
                },
                "ref": join_ref
            });
            ref_n += 1;
            if write.send(Message::Text(join_msg.to_string().into())).await.is_err() {
                tokio::time::sleep(Duration::from_secs(4)).await;
                continue;
            }

            let mut hb = tokio::time::interval(Duration::from_secs(25));
            let mut shutdown = false;

            loop {
                tokio::select! {
                    _ = hb.tick() => {
                        let ping = json!({
                            "topic": "phoenix",
                            "event": "heartbeat",
                            "payload": {},
                            "ref": ref_n.to_string()
                        });
                        ref_n += 1;
                        if write.send(Message::Text(ping.to_string().into())).await.is_err() {
                            break;
                        }
                    }
                    Some(cmd) = cmd_rx.recv() => {
                        match cmd {
                            ConnectCmd::Shutdown => {
                                shutdown = true;
                                break;
                            }
                            ConnectCmd::UpdatePresence { track, position, playing } => {
                                latest_track = track.clone();
                                latest_pos = position;
                                latest_playing = playing;
                                if joined {
                                    let msg = json!({
                                        "topic": topic,
                                        "event": "presence",
                                        "payload": {
                                            "type": "presence",
                                            "event": "track",
                                            "payload": {
                                                "deviceId": device_id,
                                                "name": "Aether Desktop",
                                                "kind": "desktop",
                                                "track": track,
                                                "position": position,
                                                "playing": playing,
                                                "lastSeen": now_ms()
                                            }
                                        },
                                        "ref": ref_n.to_string()
                                    });
                                    ref_n += 1;
                                    if write.send(Message::Text(msg.to_string().into())).await.is_err() {
                                        break;
                                    }
                                }
                            }
                            ConnectCmd::Transfer { target_device_id, track, position } => {
                                let msg = json!({
                                    "topic": topic,
                                    "event": "broadcast",
                                    "payload": {
                                        "type": "broadcast",
                                        "event": "transfer",
                                        "payload": {
                                            "targetDeviceId": target_device_id,
                                            "fromDeviceId": device_id,
                                            "track": track,
                                            "position": position,
                                            "playing": true
                                        }
                                    },
                                    "ref": ref_n.to_string()
                                });
                                ref_n += 1;
                                if write.send(Message::Text(msg.to_string().into())).await.is_err() {
                                    break;
                                }
                            }
                            ConnectCmd::RemoteControl { target_device_id, action, position } => {
                                let msg = json!({
                                    "topic": topic,
                                    "event": "broadcast",
                                    "payload": {
                                        "type": "broadcast",
                                        "event": "remote_cmd",
                                        "payload": {
                                            "targetDeviceId": target_device_id,
                                            "fromDeviceId": device_id,
                                            "action": action,
                                            "position": position
                                        }
                                    },
                                    "ref": ref_n.to_string()
                                });
                                ref_n += 1;
                                if write.send(Message::Text(msg.to_string().into())).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                    incoming = read.next() => {
                        let Some(Ok(msg)) = incoming else {
                            break;
                        };
                        let Message::Text(txt) = msg else { continue; };
                        let Ok(val) = serde_json::from_str::<Value>(&txt) else { continue; };
                        let ev = val.get("event").and_then(|v| v.as_str()).unwrap_or("");
                        let payload = val.get("payload").unwrap_or(&Value::Null);

                        if ev == "phx_reply" && val.get("ref").and_then(|v| v.as_str()) == Some(join_ref.as_str()) {
                            if payload.get("status").and_then(|v| v.as_str()) == Some("ok") && !joined {
                                joined = true;
                                let track_msg = json!({
                                    "topic": topic,
                                    "event": "presence",
                                    "payload": {
                                        "type": "presence",
                                        "event": "track",
                                        "payload": {
                                            "deviceId": device_id,
                                            "name": "Aether Desktop",
                                            "kind": "desktop",
                                            "track": latest_track,
                                            "position": latest_pos,
                                            "playing": latest_playing,
                                            "lastSeen": now_ms()
                                        }
                                    },
                                    "ref": ref_n.to_string()
                                });
                                ref_n += 1;
                                if write.send(Message::Text(track_msg.to_string().into())).await.is_err() {
                                    break;
                                }
                            }
                        } else if ev == "presence_state" {
                            presence_map.clear();
                            if let Some(obj) = payload.as_object() {
                                for (k, v) in obj {
                                    if let Some(dev) = extract_connect_device(k, v) {
                                        presence_map.insert(k.clone(), dev);
                                    }
                                }
                            }
                            let list: Vec<ConnectDevice> = presence_map.values().cloned().collect();
                            let _ = ev_tx.send(RealtimeEvent::ConnectDevices(list));
                            repaint.request_repaint();
                        } else if ev == "presence_diff" {
                            if let Some(leaves) = payload.get("leaves").and_then(|v| v.as_object()) {
                                for k in leaves.keys() {
                                    presence_map.remove(k);
                                }
                            }
                            if let Some(joins) = payload.get("joins").and_then(|v| v.as_object()) {
                                for (k, v) in joins {
                                    if let Some(dev) = extract_connect_device(k, v) {
                                        presence_map.insert(k.clone(), dev);
                                    }
                                }
                            }
                            let list: Vec<ConnectDevice> = presence_map.values().cloned().collect();
                            let _ = ev_tx.send(RealtimeEvent::ConnectDevices(list));
                            repaint.request_repaint();
                        } else if ev == "broadcast" {
                            let b_ev = payload.get("event").and_then(|v| v.as_str()).unwrap_or("");
                            if b_ev == "transfer" {
                                if let Some(inner) = payload.get("payload") {
                                    let target = inner.get("targetDeviceId").and_then(|v| v.as_str()).unwrap_or("");
                                    if target == device_id {
                                        if let Some(tr_val) = inner.get("track") {
                                            if let Some(tr) = normalize_track_json(tr_val) {
                                                let pos = inner.get("position").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                                let playing = inner.get("playing").and_then(|v| v.as_bool()).unwrap_or(true);
                                                let _ = ev_tx.send(RealtimeEvent::IncomingTransfer {
                                                    track: tr,
                                                    position: pos,
                                                    playing,
                                                });
                                                repaint.request_repaint();
                                            }
                                        }
                                    }
                                }
                            } else if b_ev == "remote_cmd" {
                                if let Some(inner) = payload.get("payload") {
                                    let target = inner.get("targetDeviceId").and_then(|v| v.as_str()).unwrap_or("");
                                    if target == device_id {
                                        let action = inner.get("action").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                        let pos = inner.get("position").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                        if !action.is_empty() {
                                            let _ = ev_tx.send(RealtimeEvent::IncomingRemoteCmd {
                                                action,
                                                position: pos,
                                            });
                                            repaint.request_repaint();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if shutdown {
                break;
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    });

    cmd_tx
}

pub fn spawn_jam_room(
    rt: &tokio::runtime::Handle,
    code: String,
    my_id: String,
    my_name: String,
    my_color: String,
    initial_track: Option<JamTrack>,
    initial_playing: bool,
    initial_pos: f64,
    ev_tx: Sender<RealtimeEvent>,
    repaint: egui::Context,
) -> tokio_mpsc::UnboundedSender<JamCmd> {
    let (cmd_tx, mut cmd_rx) = tokio_mpsc::unbounded_channel::<JamCmd>();

    rt.spawn(async move {
        let topic = format!("realtime:aether-jam-{code}");
        let url = realtime_ws_url();
        let joined_at = now_ms();

        let Ok((ws, _)) = tokio_tungstenite::connect_async(&url).await else {
            let _ = ev_tx.send(RealtimeEvent::JamError("Jam sunucusuna bağlanılamadı".to_string()));
            repaint.request_repaint();
            return;
        };

        let (mut write, mut read) = ws.split();
        let mut ref_n: u64 = 1;
        let mut members_map: HashMap<String, JamMember> = HashMap::new();
        let mut cur_track = initial_track;
        let mut cur_playing = initial_playing;
        let mut cur_pos = initial_pos;
        let mut jam_joined = false;

        let join_ref = ref_n.to_string();
        let join_msg = json!({
            "topic": topic,
            "event": "phx_join",
            "payload": {
                "config": {
                    "broadcast": { "self": false },
                    "presence": { "key": my_id, "enabled": true }
                }
            },
            "ref": join_ref
        });
        ref_n += 1;
        if write.send(Message::Text(join_msg.to_string().into())).await.is_err() {
            let _ = ev_tx.send(RealtimeEvent::JamError("Odaya katılınamadı".to_string()));
            repaint.request_repaint();
            return;
        }

        let mut hb = tokio::time::interval(Duration::from_secs(25));

        loop {
            tokio::select! {
                _ = hb.tick() => {
                    let ping = json!({
                        "topic": "phoenix",
                        "event": "heartbeat",
                        "payload": {},
                        "ref": ref_n.to_string()
                    });
                    ref_n += 1;
                    if write.send(Message::Text(ping.to_string().into())).await.is_err() {
                        break;
                    }
                }
                Some(cmd) = cmd_rx.recv() => {
                    match cmd {
                        JamCmd::Leave => break,
                        JamCmd::BroadcastState { track, position, playing } => {
                            cur_track = track.clone();
                            cur_pos = position;
                            cur_playing = playing;
                            let msg = json!({
                                "topic": topic,
                                "event": "broadcast",
                                "payload": {
                                    "type": "broadcast",
                                    "event": "state",
                                    "payload": {
                                        "track": track,
                                        "position": position,
                                        "playing": playing,
                                        "updatedAt": now_ms()
                                    }
                                },
                                "ref": ref_n.to_string()
                            });
                            ref_n += 1;
                            if write.send(Message::Text(msg.to_string().into())).await.is_err() {
                                break;
                            }
                            let state = build_jam_state(&code, &my_id, &members_map, &cur_track, cur_playing, cur_pos);
                            let _ = ev_tx.send(RealtimeEvent::JamUpdated(state));
                            repaint.request_repaint();
                        }
                    }
                }
                incoming = read.next() => {
                    let Some(Ok(msg)) = incoming else { break; };
                    let Message::Text(txt) = msg else { continue; };
                    let Ok(val) = serde_json::from_str::<Value>(&txt) else { continue; };
                    let ev = val.get("event").and_then(|v| v.as_str()).unwrap_or("");
                    let payload = val.get("payload").unwrap_or(&Value::Null);

                    if ev == "phx_reply" && val.get("ref").and_then(|v| v.as_str()) == Some(join_ref.as_str()) {
                        if payload.get("status").and_then(|v| v.as_str()) == Some("ok") && !jam_joined {
                            jam_joined = true;
                            let track_msg = json!({
                                "topic": topic,
                                "event": "presence",
                                "payload": {
                                    "type": "presence",
                                    "event": "track",
                                    "payload": {
                                        "id": my_id,
                                        "name": my_name,
                                        "color": my_color,
                                        "joinedAt": joined_at
                                    }
                                },
                                "ref": ref_n.to_string()
                            });
                            ref_n += 1;
                            let _ = write.send(Message::Text(track_msg.to_string().into())).await;

                            let sync_req = json!({
                                "topic": topic,
                                "event": "broadcast",
                                "payload": {
                                    "type": "broadcast",
                                    "event": "sync_request",
                                    "payload": { "from": my_id }
                                },
                                "ref": ref_n.to_string()
                            });
                            ref_n += 1;
                            let _ = write.send(Message::Text(sync_req.to_string().into())).await;
                        }
                    } else if ev == "presence_state" {
                        members_map.clear();
                        if let Some(obj) = payload.as_object() {
                            for (k, v) in obj {
                                if let Some(m) = extract_jam_member(k, v) {
                                    members_map.insert(k.clone(), m);
                                }
                            }
                        }
                        let state = build_jam_state(&code, &my_id, &members_map, &cur_track, cur_playing, cur_pos);
                        let _ = ev_tx.send(RealtimeEvent::JamUpdated(state));
                        repaint.request_repaint();
                    } else if ev == "presence_diff" {
                        if let Some(leaves) = payload.get("leaves").and_then(|v| v.as_object()) {
                            for k in leaves.keys() {
                                members_map.remove(k);
                            }
                        }
                        if let Some(joins) = payload.get("joins").and_then(|v| v.as_object()) {
                            for (k, v) in joins {
                                if let Some(m) = extract_jam_member(k, v) {
                                    members_map.insert(k.clone(), m);
                                }
                            }
                        }
                        let state = build_jam_state(&code, &my_id, &members_map, &cur_track, cur_playing, cur_pos);
                        let _ = ev_tx.send(RealtimeEvent::JamUpdated(state));
                        repaint.request_repaint();
                    } else if ev == "broadcast" {
                        let b_ev = payload.get("event").and_then(|v| v.as_str()).unwrap_or("");
                        if b_ev == "sync_request" {
                            let state = build_jam_state(&code, &my_id, &members_map, &cur_track, cur_playing, cur_pos);
                            if state.is_host && cur_track.is_some() {
                                let reply = json!({
                                    "topic": topic,
                                    "event": "broadcast",
                                    "payload": {
                                        "type": "broadcast",
                                        "event": "state",
                                        "payload": {
                                            "track": cur_track,
                                            "position": cur_pos,
                                            "playing": cur_playing,
                                            "updatedAt": now_ms()
                                        }
                                    },
                                    "ref": ref_n.to_string()
                                });
                                ref_n += 1;
                                let _ = write.send(Message::Text(reply.to_string().into())).await;
                            }
                        } else if b_ev == "state" {
                            if let Some(inner) = payload.get("payload") {
                                if let Some(jt) = inner.get("track").and_then(|v| serde_json::from_value::<JamTrack>(v.clone()).ok()) {
                                    let pos = inner.get("position").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    let playing = inner.get("playing").and_then(|v| v.as_bool()).unwrap_or(true);
                                    cur_track = Some(jt.clone());
                                    cur_pos = pos;
                                    cur_playing = playing;
                                    let state = build_jam_state(&code, &my_id, &members_map, &cur_track, cur_playing, cur_pos);
                                    let _ = ev_tx.send(RealtimeEvent::JamUpdated(state));
                                    let _ = ev_tx.send(RealtimeEvent::JamRemotePlayback {
                                        track: jt,
                                        position: pos,
                                        playing,
                                    });
                                    repaint.request_repaint();
                                }
                            }
                        }
                    }
                }
            }
        }
    });

    cmd_tx
}

fn build_jam_state(
    code: &str,
    my_id: &str,
    map: &HashMap<String, JamMember>,
    track: &Option<JamTrack>,
    playing: bool,
    position: f64,
) -> JamRoomState {
    let mut members: Vec<JamMember> = map.values().cloned().collect();
    members.sort_by_key(|m| m.joined_at);
    let host_id = members.first().map(|m| m.id.clone()).unwrap_or_else(|| my_id.to_string());
    for m in &mut members {
        m.is_host = m.id == host_id;
    }
    JamRoomState {
        code: code.to_string(),
        members,
        track: track.clone(),
        playing,
        position,
        is_host: host_id == my_id,
        connected: true,
    }
}

fn extract_connect_device(key: &str, v: &Value) -> Option<ConnectDevice> {
    let meta = v.get("metas")?.as_array()?.first()?;
    let device_id = meta
        .get("deviceId")
        .and_then(|x| x.as_str())
        .unwrap_or(key)
        .to_string();
    let name = meta
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or("Aether Device")
        .to_string();
    let kind = meta
        .get("kind")
        .and_then(|x| x.as_str())
        .unwrap_or("mobile")
        .to_string();
    let track = meta.get("track").and_then(normalize_track_json);
    let position = meta.get("position").and_then(|x| x.as_f64()).unwrap_or(0.0);
    let playing = meta.get("playing").and_then(|x| x.as_bool()).unwrap_or(false);
    let last_seen = meta.get("lastSeen").and_then(|x| x.as_u64()).unwrap_or(0);
    Some(ConnectDevice {
        device_id,
        name,
        kind,
        track,
        position,
        playing,
        last_seen,
    })
}

fn extract_jam_member(key: &str, v: &Value) -> Option<JamMember> {
    let meta = v.get("metas")?.as_array()?.first()?;
    let id = meta.get("id").and_then(|x| x.as_str()).unwrap_or(key).to_string();
    let name = meta.get("name").and_then(|x| x.as_str()).unwrap_or("Guest").to_string();
    let color = meta
        .get("color")
        .and_then(|x| x.as_str())
        .unwrap_or("#7c5cff")
        .to_string();
    let joined_at = meta.get("joinedAt").and_then(|x| x.as_u64()).unwrap_or(0);
    Some(JamMember {
        id,
        name,
        color,
        is_host: false,
        joined_at,
    })
}

fn normalize_track_json(val: &Value) -> Option<Track> {
    if val.is_null() {
        return None;
    }
    if let Ok(tr) = serde_json::from_value::<Track>(val.clone()) {
        if !tr.id.is_empty() {
            return Some(tr);
        }
    }
    let raw_id = val.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let vid = val
        .get("videoId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| raw_id.strip_prefix("youtube:"))
        .or_else(|| if !raw_id.is_empty() { Some(raw_id) } else { None })?;
    Some(Track {
        id: format!("youtube:{vid}"),
        title: val.get("title").and_then(|v| v.as_str()).unwrap_or("Track").to_string(),
        artist: val.get("artist").and_then(|v| v.as_str()).unwrap_or("Artist").to_string(),
        album: val
            .get("album")
            .and_then(|v| v.as_str())
            .filter(|s| !s.eq_ignore_ascii_case("YouTube Music"))
            .unwrap_or("")
            .to_string(),
        album_id: val.get("albumId").and_then(|v| v.as_str()).map(|s| s.to_string()),
        artist_id: val.get("artistId").and_then(|v| v.as_str()).map(|s| s.to_string()),
        duration: val.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0),
        stream_url: String::new(),
        artwork_url: val
            .get("artworkUrl")
            .or_else(|| val.get("thumbnail"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        source: "youtube".to_string(),
        license: None,
        source_url: Some(format!("https://www.youtube.com/watch?v={vid}")),
        track_number: None,
        year: None,
        format: Some("audio".to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn live_rust_connect_presence_discovery() {
        let url = realtime_ws_url();
        let topic = format!("realtime:aether-connect-rusttest-{}", &uuid::Uuid::new_v4().simple().to_string()[..6]);

        let (ws1, _) = tokio_tungstenite::connect_async(&url)
            .await
            .expect("ws1 connect failed");
        let (ws2, _) = tokio_tungstenite::connect_async(&url)
            .await
            .expect("ws2 connect failed");
        let (mut w1, mut r1) = ws1.split();
        let (mut w2, mut r2) = ws2.split();

        for (w, did) in [(&mut w1, "desktop-a"), (&mut w2, "mobile-b")] {
            let join = json!({
                "topic": topic,
                "event": "phx_join",
                "payload": {
                    "config": {
                        "broadcast": { "self": false },
                        "presence": { "key": did, "enabled": true }
                    }
                },
                "ref": "1"
            });
            w.send(Message::Text(join.to_string().into())).await.unwrap();
        }

        // Wait for phx_reply on both, then send presence track
        for (w, r, did, kind) in [
            (&mut w1, &mut r1, "desktop-a", "desktop"),
            (&mut w2, &mut r2, "mobile-b", "mobile"),
        ] {
            let reply = tokio::time::timeout(Duration::from_secs(5), r.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            let txt = reply.into_text().unwrap();
            assert!(txt.contains("\"status\":\"ok\""), "join failed: {txt}");
            let trk = json!({
                "topic": topic,
                "event": "presence",
                "payload": {
                    "type": "presence",
                    "event": "track",
                    "payload": {
                        "deviceId": did,
                        "name": kind,
                        "kind": kind,
                        "track": Value::Null,
                        "position": 0.0,
                        "playing": false,
                        "lastSeen": now_ms()
                    }
                },
                "ref": "2"
            });
            w.send(Message::Text(trk.to_string().into())).await.unwrap();
        }

        // Verify desktop-a sees mobile-b in presence_state or presence_diff!
        let mut saw_mobile = false;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while tokio::time::Instant::now() < deadline && !saw_mobile {
            if let Ok(Some(Ok(Message::Text(txt)))) = tokio::time::timeout(Duration::from_secs(2), r1.next()).await {
                if txt.contains("mobile-b") {
                    saw_mobile = true;
                    println!("RUST DESKTOP SAW MOBILE: {txt}");
                }
            }
        }
        assert!(saw_mobile, "Desktop Rust WebSocket did not see mobile-b!");
    }
}
