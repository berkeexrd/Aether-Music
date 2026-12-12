package com.aether.music.mobile.audio

import com.aether.music.mobile.BuildConfig
import com.aether.music.mobile.data.JamMember
import com.aether.music.mobile.data.JamRoom
import com.aether.music.mobile.data.JamStatus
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
 * Real-time "Listen Together (Jam)" manager compatible with Aether Desktop's
 * Supabase Realtime Presence + Broadcast protocol (`realtime:aether-jam-{CODE}`).
 */
class JamManager(
    private val http: OkHttpClient,
    private val player: PlayerController
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val refSeq = AtomicInteger(1)

    private var socket: WebSocket? = null
    private var heartbeatJob: Job? = null
    private var hostSyncJob: Job? = null
    private var memberId: String = "mob-${UUID.randomUUID().toString().take(8)}"
    private var topic: String? = null
    private var applyingRemote = false
    private var lastSignature = ""

    private val _room = MutableStateFlow<JamRoom?>(null)
    val room: StateFlow<JamRoom?> = _room.asStateFlow()

    private val _status = MutableStateFlow(JamStatus.IDLE)
    val status: StateFlow<JamStatus> = _status.asStateFlow()

    private val _error = MutableStateFlow<String?>(null)
    val error: StateFlow<String?> = _error.asStateFlow()

    val isHost: Boolean
        get() = _room.value?.let { it.hostId == memberId } ?: false

    fun createRoom(memberName: String) {
        val code = generateRoomCode()
        val st = player.state.value
        val prog = player.progress.value
        connect(
            code = code,
            memberName = memberName,
            initialTrack = st.currentTrack,
            initialPosSec = prog.progressMs / 1000.0,
            initialPlaying = st.isPlaying
        )
    }

    fun joinRoom(code: String, memberName: String) {
        val clean = code.trim().uppercase()
        if (clean.isEmpty()) {
            _error.value = "Oda kodu girin"
            return
        }
        connect(code = clean, memberName = memberName, initialTrack = null, initialPosSec = 0.0, initialPlaying = false)
    }

    fun leaveRoom() {
        heartbeatJob?.cancel()
        hostSyncJob?.cancel()
        heartbeatJob = null
        hostSyncJob = null
        topic = null
        lastSignature = ""
        runCatching { socket?.close(1000, "left") }
        socket = null
        _room.value = null
        _status.value = JamStatus.IDLE
        _error.value = null
    }

    private fun connect(
        code: String,
        memberName: String,
        initialTrack: Track?,
        initialPosSec: Double,
        initialPlaying: Boolean
    ) {
        leaveRoom()
        val baseUrl = BuildConfig.SUPABASE_URL.trim().trimEnd('/')
        val key = BuildConfig.SUPABASE_KEY.trim()
        if (baseUrl.isBlank() || key.isBlank()) {
            _status.value = JamStatus.ERROR
            _error.value = "Supabase yapılandırması bulunamadı"
            return
        }

        val wsBase = baseUrl.replaceFirst("https://", "wss://").replaceFirst("http://", "ws://")
        val wsUrl = "$wsBase/realtime/v1/websocket?apikey=$key&vsn=1.0.0"
        val chTopic = "realtime:aether-jam-$code"
        topic = chTopic
        _status.value = JamStatus.CONNECTING
        _error.value = null

        val seedHostId = if (initialTrack != null || initialPlaying) memberId else ""
        _room.value = JamRoom(
            code = code,
            hostId = seedHostId,
            track = initialTrack,
            positionSec = initialPosSec,
            playing = initialPlaying,
            members = listOf(JamMember(memberId, memberName, System.currentTimeMillis(), seedHostId == memberId))
        )

        val req = Request.Builder().url(wsUrl).build()
        socket = http.newWebSocket(req, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                val joinPayload = JSONObject()
                    .put(
                        "config",
                        JSONObject()
                            .put("broadcast", JSONObject().put("self", false))
                            .put("presence", JSONObject().put("key", memberId).put("enabled", true))
                    )
                sendFrame(webSocket, chTopic, "phx_join", joinPayload)

                val presenceMeta = JSONObject()
                    .put("type", "presence")
                    .put("event", "track")
                    .put(
                        "payload",
                        JSONObject()
                            .put("id", memberId)
                            .put("name", memberName)
                            .put("joinedAt", System.currentTimeMillis())
                            .put("host", seedHostId == memberId)
                    )
                sendFrame(webSocket, chTopic, "presence", presenceMeta)

                scope.launch {
                    _status.value = JamStatus.CONNECTED
                    if (initialTrack != null) {
                        broadcastState(initialTrack, initialPosSec, initialPlaying)
                    }
                    startHostLoop()
                }
                startHeartbeat(webSocket)
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                runCatching {
                    val msg = JSONObject(text)
                    val ev = msg.optString("event")
                    val payload = msg.optJSONObject("payload") ?: return
                    when (ev) {
                        "broadcast" -> {
                            val bEvent = payload.optString("event")
                            if (bEvent == "state") {
                                val stObj = payload.optJSONObject("payload") ?: return
                                val trObj = stObj.optJSONObject("track")
                                val track = parseJamTrack(trObj)
                                val pos = stObj.optDouble("position", 0.0)
                                val playing = stObj.optBoolean("playing", false)
                                scope.launch { applyRemoteState(track, pos, playing) }
                            }
                        }
                        "presence_state", "presence_diff" -> {
                            parsePresenceMembers(payload)?.let { list ->
                                scope.launch {
                                    val cur = _room.value ?: return@launch
                                    val host = list.firstOrNull { it.isHost }?.id
                                        ?: list.minByOrNull { it.joinedAtMs }?.id
                                        ?: cur.hostId
                                    _room.value = cur.copy(hostId = host, members = list)
                                }
                            }
                        }
                    }
                }
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                scope.launch {
                    _status.value = JamStatus.ERROR
                    _error.value = t.localizedMessage ?: "Jam bağlantısı kesildi"
                }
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

    private fun startHostLoop() {
        hostSyncJob?.cancel()
        hostSyncJob = scope.launch {
            while (_room.value != null) {
                val cur = _room.value
                if (cur != null && cur.hostId == memberId && !applyingRemote) {
                    val st = player.state.value
                    val tr = st.currentTrack
                    if (tr != null) {
                        val sig = "${tr.videoId}:${st.isPlaying}"
                        if (sig != lastSignature) {
                            lastSignature = sig
                            val posSec = player.progress.value.progressMs / 1000.0
                            broadcastState(tr, posSec, st.isPlaying)
                        }
                    }
                }
                delay(400L)
            }
        }
    }

    private fun broadcastState(track: Track?, posSec: Double, playing: Boolean) {
        val ws = socket ?: return
        val ch = topic ?: return
        val trJson = track?.let {
            JSONObject()
                .put("videoId", it.videoId)
                .put("title", it.title)
                .put("artist", it.artist)
                .put("album", it.album)
                .put("duration", it.durationSec)
                .put("thumbnail", it.artworkUrl)
        } ?: JSONObject.NULL

        val stateObj = JSONObject()
            .put("track", trJson)
            .put("position", posSec)
            .put("playing", playing)
            .put("updatedAt", System.currentTimeMillis())

        val wrap = JSONObject()
            .put("type", "broadcast")
            .put("event", "state")
            .put("payload", stateObj)

        sendFrame(ws, ch, "broadcast", wrap)
        _room.value = _room.value?.copy(track = track, positionSec = posSec, playing = playing)
    }

    private fun applyRemoteState(remoteTrack: Track?, posSec: Double, playing: Boolean) {
        val cur = _room.value ?: return
        _room.value = cur.copy(track = remoteTrack, positionSec = posSec, playing = playing)
        if (cur.hostId == memberId || remoteTrack == null) return

        val local = player.state.value.currentTrack
        if (local?.videoId != remoteTrack.videoId) {
            applyingRemote = true
            player.playTrack(remoteTrack, listOf(remoteTrack))
            scope.launch {
                delay(500L)
                if (posSec > 1.5) player.seekTo((posSec * 1000).toLong())
                if (!playing && player.state.value.isPlaying) player.togglePlayPause()
                applyingRemote = false
            }
            return
        }

        if (playing != player.state.value.isPlaying) {
            player.togglePlayPause()
        }
        val localSec = player.progress.value.progressMs / 1000.0
        if (kotlin.math.abs(localSec - posSec) > 2.5) {
            player.seekTo((posSec * 1000).toLong())
        }
    }

    private fun parseJamTrack(o: JSONObject?): Track? {
        if (o == null) return null
        val vid = o.optString("videoId").takeIf { it.isNotBlank() } ?: return null
        return Track(
            id = "youtube:$vid",
            videoId = vid,
            title = o.optString("title", "Track"),
            artist = o.optString("artist", "Artist"),
            album = o.optString("album").takeIf { it.isNotBlank() && it != "null" },
            durationSec = o.optDouble("duration", 0.0),
            artworkUrl = o.optString("thumbnail").takeIf { it.isNotBlank() && it != "null" }
        )
    }

    private fun parsePresenceMembers(payload: JSONObject): List<JamMember>? {
        val keys = payload.keys()
        val list = mutableListOf<JamMember>()
        while (keys.hasNext()) {
            val k = keys.next()
            val entry = payload.optJSONObject(k) ?: continue
            val metas = entry.optJSONArray("metas") ?: continue
            val meta = metas.optJSONObject(0) ?: continue
            list.add(
                JamMember(
                    id = meta.optString("id", k),
                    name = meta.optString("name", "Listener"),
                    joinedAtMs = meta.optLong("joinedAt", 0L),
                    isHost = meta.optBoolean("host", false)
                )
            )
        }
        return list.takeIf { it.isNotEmpty() }?.sortedBy { it.joinedAtMs }
    }

    private fun sendFrame(ws: WebSocket, topic: String, event: String, payload: JSONObject) {
        val frame = JSONObject()
            .put("topic", topic)
            .put("event", event)
            .put("payload", payload)
            .put("ref", refSeq.getAndIncrement().toString())
        ws.send(frame.toString())
    }

    private fun generateRoomCode(): String {
        val chars = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
        val sb = StringBuilder("JAM-")
        repeat(6) { sb.append(chars.random()) }
        return sb.toString()
    }
}
