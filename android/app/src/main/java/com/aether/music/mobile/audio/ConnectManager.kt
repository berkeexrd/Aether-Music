package com.aether.music.mobile.audio

import android.os.Build
import com.aether.music.mobile.BuildConfig
import com.aether.music.mobile.data.ConnectDeviceInfo
import com.aether.music.mobile.data.Track
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONObject
import java.util.UUID
import java.util.concurrent.atomic.AtomicInteger

/**
 * Cloud Device Connect hub (`realtime:aether-connect-{userId}`) backed by Supabase Realtime.
 * Lets Phone and Desktop discover each other and transfer playback anywhere without LAN IP setup.
 */
class ConnectManager(
    private val http: OkHttpClient,
    private val player: PlayerController
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val refSeq = AtomicInteger(1)

    val deviceId: String = "mobile-${UUID.randomUUID().toString().take(8)}"
    val deviceName: String = Build.MODEL?.takeIf { it.isNotBlank() } ?: "Aether Mobile"

    private var socket: WebSocket? = null
    private var heartbeatJob: Job? = null
    private var reconnectJob: Job? = null
    private var activeUserId: String? = null
    private var topic: String? = null
    private var joinRef: String? = null
    private var isJoined: Boolean = false
    private val presenceDevices = linkedMapOf<String, ConnectDeviceInfo>()

    private val _devices = MutableStateFlow<List<ConnectDeviceInfo>>(emptyList())
    val devices: StateFlow<List<ConnectDeviceInfo>> = _devices.asStateFlow()

    var onReceivedTransfer: ((String) -> Unit)? = null

    fun syncUser(userId: String?) {
        val clean = userId?.trim()?.takeIf { it.isNotBlank() }
        if (clean == activeUserId && socket != null) return
        disconnect()
        activeUserId = clean
        if (clean != null) connect(clean)
    }

    fun updatePresence() {
        val uid = activeUserId ?: return
        val ws = socket
        val ch = topic
        if (ws == null || ch == null) {
            connect(uid)
            return
        }
        if (isJoined) {
            sendPresence(ws, ch)
        }
    }

    fun sendRemoteCommand(targetDeviceId: String, action: String, positionSec: Double = 0.0): Boolean {
        val ws = socket ?: return false
        val ch = topic ?: return false
        val payload = JSONObject()
            .put("targetDeviceId", targetDeviceId)
            .put("fromDeviceId", deviceId)
            .put("action", action)
            .put("position", positionSec)
        val wrap = JSONObject()
            .put("type", "broadcast")
            .put("event", "remote_cmd")
            .put("payload", payload)
        sendFrame(ws, ch, "broadcast", wrap)
        return true
    }

    fun takeOverFrom(dev: ConnectDeviceInfo) {
        val tr = dev.track ?: return
        sendRemoteCommand(dev.deviceId, "pause", 0.0)
        scope.launch {
            player.playTrack(tr, listOf(tr))
            if (dev.positionSec > 1.0) {
                delay(550)
                player.seekTo((dev.positionSec * 1000).toLong())
            }
            updatePresence()
        }
    }

    fun transferTo(targetDeviceId: String, track: Track, positionSec: Double): Boolean {
        val ws = socket ?: return false
        val ch = topic ?: return false
        val payload = JSONObject()
            .put("targetDeviceId", targetDeviceId)
            .put("fromDeviceId", deviceId)
            .put("track", trackToJson(track))
            .put("position", positionSec)
            .put("playing", true)

        val wrap = JSONObject()
            .put("type", "broadcast")
            .put("event", "transfer")
            .put("payload", payload)
        sendFrame(ws, ch, "broadcast", wrap)
        return true
    }

    fun disconnect() {
        reconnectJob?.cancel()
        reconnectJob = null
        heartbeatJob?.cancel()
        heartbeatJob = null
        topic = null
        joinRef = null
        isJoined = false
        presenceDevices.clear()
        runCatching { socket?.close(1000, "closed") }
        socket = null
        _devices.value = emptyList()
    }

    private fun scheduleReconnect(failedSocket: WebSocket) {
        if (socket !== failedSocket) return
        socket = null
        isJoined = false
        heartbeatJob?.cancel()
        val uid = activeUserId ?: return
        reconnectJob?.cancel()
        reconnectJob = scope.launch {
            delay(3_000L)
            if (activeUserId == uid && socket == null) {
                connect(uid)
            }
        }
    }

    private fun connect(userId: String) {
        val baseUrl = BuildConfig.SUPABASE_URL.trim().trimEnd('/')
        val key = BuildConfig.SUPABASE_KEY.trim()
        if (baseUrl.isBlank() || key.isBlank()) return

        val wsBase = baseUrl.replaceFirst("https://", "wss://").replaceFirst("http://", "ws://")
        val wsUrl = "$wsBase/realtime/v1/websocket?apikey=$key&vsn=1.0.0"
        val chTopic = "realtime:aether-connect-$userId"
        topic = chTopic
        isJoined = false

        val req = Request.Builder().url(wsUrl).build()
        socket = http.newWebSocket(req, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                val joinPayload = JSONObject().put(
                    "config",
                    JSONObject()
                        .put("broadcast", JSONObject().put("self", false))
                        .put("presence", JSONObject().put("key", deviceId).put("enabled", true))
                )
                joinRef = sendFrame(webSocket, chTopic, "phx_join", joinPayload)
                startHeartbeat(webSocket)
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                runCatching {
                    val msg = JSONObject(text)
                    val ev = msg.optString("event")
                    val payload = msg.optJSONObject("payload") ?: return
                    when (ev) {
                        "phx_reply" -> {
                            val r = msg.optString("ref")
                            if (r == joinRef && payload.optString("status") == "ok" && !isJoined) {
                                isJoined = true
                                sendPresence(webSocket, chTopic)
                            }
                        }
                        "presence_state" -> {
                            synchronized(presenceDevices) {
                                presenceDevices.clear()
                                readDevicesFromMap(payload).forEach { presenceDevices[it.deviceId] = it }
                                val snapshot = presenceDevices.values.toList()
                                scope.launch { _devices.value = snapshot }
                            }
                        }
                        "presence_diff" -> {
                            synchronized(presenceDevices) {
                                payload.optJSONObject("leaves")?.let { leaves ->
                                    val ks = leaves.keys()
                                    while (ks.hasNext()) presenceDevices.remove(ks.next())
                                }
                                payload.optJSONObject("joins")?.let { joins ->
                                    readDevicesFromMap(joins).forEach { presenceDevices[it.deviceId] = it }
                                }
                                val snapshot = presenceDevices.values.toList()
                                scope.launch { _devices.value = snapshot }
                            }
                        }
                        "broadcast" -> {
                            val bEv = payload.optString("event")
                            val data = payload.optJSONObject("payload") ?: return
                            if (bEv == "transfer" && data.optString("targetDeviceId") == deviceId) {
                                val trObj = data.optJSONObject("track") ?: return
                                val track = parseTrack(trObj) ?: return
                                val pos = data.optDouble("position", 0.0)
                                val playing = data.optBoolean("playing", true)
                                scope.launch {
                                    player.playTrack(track, listOf(track))
                                    if (pos > 1.0) {
                                        delay(550)
                                        player.seekTo((pos * 1000).toLong())
                                    }
                                    if (!playing && player.state.value.isPlaying) {
                                        player.togglePlayPause()
                                    }
                                    updatePresence()
                                    onReceivedTransfer?.invoke(track.title)
                                }
                            } else if (bEv == "remote_cmd" && data.optString("targetDeviceId") == deviceId) {
                                val action = data.optString("action")
                                val pos = data.optDouble("position", 0.0)
                                scope.launch {
                                    when (action) {
                                        "toggle_play" -> {
                                            player.togglePlayPause()
                                            delay(150)
                                            updatePresence()
                                        }
                                        "pause" -> {
                                            if (player.state.value.isPlaying) {
                                                player.togglePlayPause()
                                                delay(150)
                                                updatePresence()
                                            }
                                        }
                                        "next" -> player.skipNext(auto = false)
                                        "prev" -> player.skipPrev()
                                        "seek" -> {
                                            player.seekTo((pos * 1000).toLong())
                                            updatePresence()
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                scheduleReconnect(webSocket)
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                scheduleReconnect(webSocket)
            }
        })
    }

    private fun startHeartbeat(ws: WebSocket) {
        heartbeatJob?.cancel()
        heartbeatJob = scope.launch(Dispatchers.IO) {
            while (socket === ws) {
                delay(25_000L)
                sendFrame(ws, "phoenix", "heartbeat", JSONObject())
            }
        }
    }

    private fun sendPresence(ws: WebSocket, ch: String) {
        val st = player.state.value
        val posSec = player.progress.value.progressMs / 1000.0
        val meta = JSONObject()
            .put("deviceId", deviceId)
            .put("name", deviceName)
            .put("kind", "mobile")
            .put("track", st.currentTrack?.let(::trackToJson) ?: JSONObject.NULL)
            .put("position", posSec)
            .put("playing", st.isPlaying)
            .put("lastSeen", System.currentTimeMillis())

        sendFrame(
            ws,
            ch,
            "presence",
            JSONObject().put("type", "presence").put("event", "track").put("payload", meta)
        )
    }

    private fun readDevicesFromMap(payload: JSONObject): List<ConnectDeviceInfo> {
        val list = mutableListOf<ConnectDeviceInfo>()
        val keys = payload.keys()
        while (keys.hasNext()) {
            val key = keys.next()
            val entry = payload.optJSONObject(key) ?: continue
            val meta = entry.optJSONArray("metas")?.optJSONObject(0) ?: continue
            val did = meta.optString("deviceId", key)
            if (did == deviceId || did.isBlank()) continue
            val parsedTrack = meta.optJSONObject("track")?.let(::parseTrack)
            list.add(
                ConnectDeviceInfo(
                    deviceId = did,
                    name = meta.optString("name", "Aether Device"),
                    kind = meta.optString("kind", "desktop"),
                    track = parsedTrack,
                    positionSec = meta.optDouble("position", 0.0),
                    playing = meta.optBoolean("playing", false)
                )
            )
        }
        return list
    }

    private fun trackToJson(t: Track): JSONObject = JSONObject()
        .put("id", t.id)
        .put("videoId", t.videoId)
        .put("title", t.title)
        .put("artist", t.artist)
        .put("album", t.album ?: "YouTube Music")
        .put("duration", t.durationSec)
        .put("artworkUrl", t.artworkUrl)
        .put("source", "youtube")
        .put("artistId", t.artistId)
        .put("albumId", t.albumId)

    private fun parseTrack(o: JSONObject): Track? {
        val rawId = o.optString("id")
        val vid = o.optString("videoId").takeIf { it.isNotBlank() }
            ?: rawId.removePrefix("youtube:").takeIf { it.isNotBlank() }
            ?: return null
        return Track(
            id = "youtube:$vid",
            videoId = vid,
            title = o.optString("title", "Track"),
            artist = o.optString("artist", "Artist"),
            album = o.optString("album").takeIf { it.isNotBlank() && it != "null" },
            durationSec = o.optDouble("duration", 0.0),
            artworkUrl = o.optString("artworkUrl").takeIf { it.isNotBlank() && it != "null" }
        )
    }

    private fun sendFrame(ws: WebSocket, topic: String, event: String, payload: JSONObject): String {
        val ref = refSeq.getAndIncrement().toString()
        val frame = JSONObject()
            .put("topic", topic)
            .put("event", event)
            .put("payload", payload)
            .put("ref", ref)
        ws.send(frame.toString())
        return ref
    }
}
