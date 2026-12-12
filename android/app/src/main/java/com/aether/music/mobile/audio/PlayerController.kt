package com.aether.music.mobile.audio

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.net.Uri
import android.os.Build
import androidx.annotation.OptIn
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.aether.music.mobile.AetherApp
import com.aether.music.mobile.data.AndroidAudioOutput
import com.aether.music.mobile.data.LocalLibraryStore
import com.aether.music.mobile.data.MusicRepository
import com.aether.music.mobile.data.PlayerAudioSettings
import com.aether.music.mobile.data.RepeatMode
import com.aether.music.mobile.data.Track
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

data class PlayerProgress(
    val progressMs: Long = 0L,
    val durationMs: Long = 0L
)

data class PlayerUiState(
    val queue: List<Track> = emptyList(),
    val currentIndex: Int = -1,
    val isPlaying: Boolean = false,
    val isBuffering: Boolean = false,
    val isMixing: Boolean = false,
    val shuffle: Boolean = false,
    val repeat: RepeatMode = RepeatMode.OFF,
    val error: String? = null,
    val activeBitrateKbps: Int = 0,
    val fromBackend: Boolean = false,
    val selectedAudioOutputId: Int? = null
) {
    val currentTrack: Track?
        get() = if (currentIndex in queue.indices) queue[currentIndex] else null
}

@OptIn(UnstableApi::class)
class PlayerController(
    private val app: AetherApp,
    private val store: LocalLibraryStore,
    private val repo: MusicRepository,
    private val cacheManager: AudioCacheManager
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val eqEngine = AudioEqualizerEngine()

    private var decks: Pair<ExoPlayer, ExoPlayer>? = null
    private var activeIdx: Int = 0
    private var loadJob: Job? = null
    private var fadeJob: Job? = null
    private var progressJob: Job? = null
    private var crossfadeTriggeredForSeq: Long = -1L
    private var playSeq: Long = 0L
    private var autoplayBusy = false
    private var userPaused = false
    private var retryCountForSeq = 0
    private var shuffleOrder: List<Int> = emptyList()
    private var hasLoadedThisSession = false
    private var pendingResumeSeekMs = 0L
    private var localSavedUpdatedAtMs = 0L
    private var lastLocalSaveMs = 0L
    private var lastCloudPosSyncMs = 0L

    var onActiveDeckSwapped: ((ExoPlayer) -> Unit)? = null

    fun shouldKeepServiceAlive(): Boolean {
        val st = _state.value
        val deck = activeDeck()
        return !userPaused && (
            st.isPlaying ||
                st.isBuffering ||
                st.isMixing ||
                loadJob?.isActive == true ||
                fadeJob?.isActive == true ||
                autoplayBusy ||
                deck?.playWhenReady == true
            )
    }

    private fun syncWakeLock() {
        PlaybackService.setKeepAwake(app, shouldKeepServiceAlive())
    }

    private val _state = MutableStateFlow(PlayerUiState())
    val state: StateFlow<PlayerUiState> = _state.asStateFlow()

    private val _progress = MutableStateFlow(PlayerProgress())
    val progress: StateFlow<PlayerProgress> = _progress.asStateFlow()

    init {
        startServiceBinding()
        restoreLastPlaybackState()
        scope.launch {
            store.settings.collect { settings ->
                cacheManager.updateMaxGb(settings.cacheMaxGb)
                activeDeck()?.let { p ->
                    eqEngine.attach(p.audioSessionId, settings)
                }
            }
        }
    }

    private fun restoreLastPlaybackState() {
        val saved = store.loadPlaybackState()
        if (saved != null && saved.queue.isNotEmpty()) {
            val tr = saved.queue[saved.currentIndex]
            val durMs = (tr.durationSec * 1000.0).toLong().coerceAtLeast(0L)
            val safePos = if (durMs > 5000L) saved.positionMs.coerceIn(0L, durMs - 2000L) else saved.positionMs
            localSavedUpdatedAtMs = saved.updatedAtMs
            pendingResumeSeekMs = safePos
            _progress.value = PlayerProgress(progressMs = safePos, durationMs = durMs)
            _state.update {
                it.copy(
                    queue = saved.queue,
                    currentIndex = saved.currentIndex,
                    isPlaying = false,
                    isBuffering = false
                )
            }
        }
        // Check Supabase cloud for a newer track/position from PC or another device
        scope.launch(Dispatchers.IO) {
            val cloud = repo.fetchCloudResumeState() ?: return@launch
            withContext(Dispatchers.Main) {
                if (hasLoadedThisSession || _state.value.isPlaying || _state.value.isBuffering) return@withContext
                val isNewer = _state.value.currentTrack == null || cloud.updatedAtMs > localSavedUpdatedAtMs + 3000L
                if (!isNewer) return@withContext
                val curQ = _state.value.queue
                val existingIdx = curQ.indexOfFirst { it.id == cloud.track.id }
                val nextQ = if (existingIdx >= 0) curQ else listOf(cloud.track)
                val nextIdx = if (existingIdx >= 0) existingIdx else 0
                val durMs = (cloud.track.durationSec * 1000.0).toLong().coerceAtLeast(0L)
                val posMs = (cloud.positionSec * 1000.0).toLong().coerceAtLeast(0L)
                val safePos = if (durMs > 5000L) posMs.coerceIn(0L, durMs - 2000L) else posMs
                localSavedUpdatedAtMs = cloud.updatedAtMs
                pendingResumeSeekMs = safePos
                _progress.value = PlayerProgress(progressMs = safePos, durationMs = durMs)
                _state.update {
                    it.copy(
                        queue = nextQ,
                        currentIndex = nextIdx,
                        isPlaying = false,
                        isBuffering = false
                    )
                }
            }
        }
    }

    private fun persistPlaybackState(pushCloud: Boolean) {
        val st = _state.value
        val track = st.currentTrack ?: return
        val posMs = if (hasLoadedThisSession) {
            max(activeDeck()?.currentPosition ?: _progress.value.progressMs, 0L)
        } else {
            pendingResumeSeekMs
        }
        val now = System.currentTimeMillis()
        localSavedUpdatedAtMs = now
        lastLocalSaveMs = now
        store.savePlaybackState(st.queue, st.currentIndex, posMs, now)
        if (pushCloud) {
            lastCloudPosSyncMs = now
            scope.launch(Dispatchers.IO) {
                repo.savePlaybackPositionSynced(track, posMs)
            }
        }
    }

    private fun startServiceBinding() {
        runCatching { app.startService(Intent(app, PlaybackService::class.java)) }
        val token = SessionToken(app, ComponentName(app, PlaybackService::class.java))
        MediaController.Builder(app, token).buildAsync()
    }

    private fun ensureProgressTicker() {
        if (progressJob?.isActive != true) {
            startProgressTicker()
        }
    }

    fun attachServicePlayers(context: Context): ExoPlayer {
        ensureProgressTicker()
        decks?.let { return if (activeIdx == 0) it.first else it.second }
        val useCache = store.settings.value.cacheEnabled
        val p0 = PlaybackService.buildExoPlayer(app, useCache, handleAudioFocus = true)
        val p1 = PlaybackService.buildExoPlayer(app, useCache, handleAudioFocus = false)
        decks = p0 to p1
        bindPlayerListener(p0, 0)
        bindPlayerListener(p1, 1)
        return p0
    }

    private fun activeDeck(): ExoPlayer? = decks?.let { if (activeIdx == 0) it.first else it.second }
    private fun inactiveDeck(): ExoPlayer? = decks?.let { if (activeIdx == 0) it.second else it.first }

    private fun bindPlayerListener(player: ExoPlayer, idx: Int) {
        player.addListener(object : Player.Listener {
            override fun onPlaybackStateChanged(playbackState: Int) {
                if (idx != activeIdx) return
                when (playbackState) {
                    Player.STATE_BUFFERING -> {
                        _state.update { it.copy(isBuffering = true) }
                        syncWakeLock()
                    }
                    Player.STATE_READY -> {
                        eqEngine.attach(player.audioSessionId, store.settings.value)
                        val dur = if (player.duration > 0) player.duration else _progress.value.durationMs
                        _progress.value = PlayerProgress(
                            progressMs = max(player.currentPosition, 0L),
                            durationMs = max(dur, 0L)
                        )
                        _state.update { it.copy(isBuffering = false) }
                        syncWakeLock()
                        ensureProgressTicker()
                        prefetchNextTrack()
                    }
                    Player.STATE_ENDED -> handleTrackEnded()
                    else -> Unit
                }
            }

            override fun onIsPlayingChanged(isPlaying: Boolean) {
                if (idx != activeIdx) return
                _state.update { it.copy(isPlaying = isPlaying) }
                if (isPlaying) ensureProgressTicker()
                syncWakeLock()
            }

            override fun onAudioSessionIdChanged(audioSessionId: Int) {
                if (idx != activeIdx) return
                eqEngine.attach(audioSessionId, store.settings.value)
            }

            override fun onPlayerError(error: PlaybackException) {
                if (idx != activeIdx) return
                val track = _state.value.currentTrack
                val attempt = retryCountForSeq
                if (!userPaused && track != null && attempt < 2) {
                    retryCountForSeq = attempt + 1
                    val resumeMs = max(_progress.value.progressMs, max(player.currentPosition, 0L))
                    _state.update { it.copy(isBuffering = true, error = null) }
                    repo.invalidateStream(track.videoId)
                    syncWakeLock()
                    loadJob?.cancel()
                    val seq = playSeq
                    loadJob = scope.launch {
                        delay((attempt + 1) * 750L)
                        if (seq != playSeq || userPaused) return@launch
                        runCatching { withContext(Dispatchers.IO) { repo.resolveStream(track.videoId) } }
                            .onSuccess { stream ->
                                if (seq != playSeq || userPaused) return@onSuccess
                                val item = buildMediaItem(track, stream.url, store.settings.value.audioQuality.apiValue)
                                inactiveDeck()?.setAudioAttributes(PlaybackService.MUSIC_AUDIO_ATTRIBUTES, false)
                                player.setAudioAttributes(PlaybackService.MUSIC_AUDIO_ATTRIBUTES, true)
                                player.setMediaItem(item)
                                if (resumeMs > 1500L) {
                                    player.seekTo(resumeMs)
                                }
                                player.playWhenReady = true
                                player.prepare()
                                _state.update {
                                    it.copy(
                                        activeBitrateKbps = stream.bitrateBps / 1000,
                                        fromBackend = stream.fromBackend,
                                        error = null
                                    )
                                }
                            }
                            .onFailure { err ->
                                if (seq != playSeq) return@onFailure
                                _state.update {
                                    it.copy(
                                        isBuffering = false,
                                        isPlaying = false,
                                        error = err.localizedMessage ?: error.localizedMessage ?: "Audio stream failed"
                                    )
                                }
                                syncWakeLock()
                            }
                    }
                    return
                }
                _state.update {
                    it.copy(
                        isBuffering = false,
                        isPlaying = false,
                        error = error.localizedMessage ?: "Audio stream failed"
                    )
                }
                syncWakeLock()
            }
        })
    }

    private fun startProgressTicker() {
        progressJob?.cancel()
        progressJob = scope.launch {
            while (true) {
                val p = activeDeck()
                if (p != null) {
                    val pos = max(p.currentPosition, 0L)
                    val dur = if (p.duration > 0) p.duration else _progress.value.durationMs
                    val prev = _progress.value
                    if (pos != prev.progressMs || dur != prev.durationMs) {
                        _progress.value = PlayerProgress(progressMs = pos, durationMs = dur)
                    }
                    if (p.isPlaying && hasLoadedThisSession) {
                        val now = System.currentTimeMillis()
                        if (now - lastLocalSaveMs >= 6000L) {
                            val pushCloud = now - lastCloudPosSyncMs >= 20_000L
                            persistPlaybackState(pushCloud)
                        }
                    }
                    checkCrossfadeTrigger(pos, dur)
                }
                delay(250L)
            }
        }
    }

    private fun checkCrossfadeTrigger(posMs: Long, durMs: Long) {
        val st = _state.value
        val s = store.settings.value
        val fadeSec = when {
            s.crossfadeSeconds > 0 -> s.crossfadeSeconds
            s.automix -> 3
            else -> 0
        }
        if (fadeSec <= 0 || !st.isPlaying || durMs <= (fadeSec + 4) * 1000L) return
        if (posMs < durMs - fadeSec * 1000L) return
        if (crossfadeTriggeredForSeq == playSeq || st.repeat == RepeatMode.ONE) return

        val nextIdx = nextIndexFor(st, auto = true) ?: return
        crossfadeTriggeredForSeq = playSeq
        startCrossfadeTo(nextIdx, fadeSec)
    }

    fun playQueue(tracks: List<Track>, startIndex: Int = 0) {
        if (tracks.isEmpty()) return
        userPaused = false
        pendingResumeSeekMs = 0L
        val idx = startIndex.coerceIn(0, tracks.lastIndex)
        if (_state.value.shuffle) {
            shuffleOrder = buildShuffleOrder(tracks.size, idx)
        }
        val shouldBlend = _state.value.isPlaying &&
            activeDeck()?.isPlaying == true &&
            (store.settings.value.automix || store.settings.value.crossfadeSeconds > 0) &&
            _state.value.currentTrack?.id != tracks[idx].id

        _progress.value = PlayerProgress(0L, (tracks[idx].durationSec * 1000).toLong())
        _state.update {
            it.copy(
                queue = tracks,
                currentIndex = idx,
                error = null
            )
        }
        syncWakeLock()
        if (shouldBlend) {
            val fadeSec = store.settings.value.crossfadeSeconds.takeIf { it > 0 }?.coerceAtMost(3) ?: 2
            startCrossfadeTo(idx, fadeSec)
        } else {
            loadAndPlayCurrent()
        }
    }

    fun playTrack(track: Track, contextQueue: List<Track>? = null) {
        val baseQueue = contextQueue ?: _state.value.queue
        val existing = baseQueue.indexOfFirst { it.id == track.id }
        val nextQueue = if (existing >= 0) baseQueue else baseQueue + track
        val idx = if (existing >= 0) existing else nextQueue.lastIndex
        playQueue(nextQueue, idx)
    }

    fun togglePlayPause() {
        val p = activeDeck() ?: attachServicePlayers(app)
        if (!hasLoadedThisSession && _state.value.currentTrack != null) {
            userPaused = false
            syncWakeLock()
            loadAndPlayCurrent()
            return
        }
        if (p.isPlaying) {
            userPaused = true
            p.pause()
            persistPlaybackState(pushCloud = true)
            syncWakeLock()
        } else {
            userPaused = false
            syncWakeLock()
            if (p.playbackState == Player.STATE_IDLE && _state.value.currentTrack != null) {
                loadAndPlayCurrent()
            } else {
                p.setAudioAttributes(PlaybackService.MUSIC_AUDIO_ATTRIBUTES, true)
                p.play()
            }
        }
    }

    fun seekTo(ms: Long) {
        val target = ms.coerceAtLeast(0L)
        if (!hasLoadedThisSession) {
            pendingResumeSeekMs = target
            _progress.value = _progress.value.copy(progressMs = target)
            return
        }
        val p = activeDeck() ?: return
        p.seekTo(target)
        _progress.value = _progress.value.copy(progressMs = target)
    }

    fun skipNext(auto: Boolean = false) {
        val st = _state.value
        userPaused = false
        val nextIdx = nextIndexFor(st, auto = auto)
        if (nextIdx == null) {
            if (auto && st.currentTrack != null && store.settings.value.autoplay) {
                triggerAutoplayRadio(st.currentTrack!!)
            } else {
                activeDeck()?.pause()
                _state.update { it.copy(isPlaying = false) }
                syncWakeLock()
            }
            return
        }
        val shouldBlend = st.isPlaying &&
            activeDeck()?.isPlaying == true &&
            (store.settings.value.automix || store.settings.value.crossfadeSeconds > 0)
        if (shouldBlend) {
            val fadeSec = if (auto) {
                max(2, store.settings.value.crossfadeSeconds.takeIf { it > 0 } ?: 3)
            } else {
                store.settings.value.crossfadeSeconds.takeIf { it > 0 }?.coerceAtMost(3) ?: 2
            }
            startCrossfadeTo(nextIdx, fadeSec)
            return
        }
        _progress.value = PlayerProgress(0L, (st.queue[nextIdx].durationSec * 1000).toLong())
        _state.update {
            it.copy(
                currentIndex = nextIdx,
                error = null
            )
        }
        loadAndPlayCurrent()
    }

    fun skipPrev() {
        val st = _state.value
        if (st.queue.isEmpty()) return
        userPaused = false
        if (_progress.value.progressMs > 3000L) {
            seekTo(0L)
            return
        }
        val prevIdx = if (st.currentIndex > 0) st.currentIndex - 1
        else if (st.repeat == RepeatMode.ALL) st.queue.lastIndex else 0
        val shouldBlend = st.isPlaying &&
            activeDeck()?.isPlaying == true &&
            (store.settings.value.automix || store.settings.value.crossfadeSeconds > 0)
        if (shouldBlend && prevIdx != st.currentIndex) {
            val fadeSec = store.settings.value.crossfadeSeconds.takeIf { it > 0 }?.coerceAtMost(3) ?: 2
            startCrossfadeTo(prevIdx, fadeSec)
            return
        }
        _progress.value = PlayerProgress(0L, (st.queue[prevIdx].durationSec * 1000).toLong())
        _state.update {
            it.copy(
                currentIndex = prevIdx,
                error = null
            )
        }
        loadAndPlayCurrent()
    }

    fun mixNext() {
        val nextIdx = nextIndexFor(_state.value, auto = false) ?: return
        userPaused = false
        val fadeSec = max(2, store.settings.value.crossfadeSeconds.takeIf { it > 0 } ?: 3)
        startCrossfadeTo(nextIdx, fadeSec)
    }

    fun toggleShuffle() {
        _state.update { st ->
            val nextShuffle = !st.shuffle
            shuffleOrder = if (nextShuffle) buildShuffleOrder(st.queue.size, st.currentIndex) else emptyList()
            st.copy(shuffle = nextShuffle)
        }
    }

    fun cycleRepeat() {
        _state.update { st ->
            val next = when (st.repeat) {
                RepeatMode.OFF -> RepeatMode.ALL
                RepeatMode.ALL -> RepeatMode.ONE
                RepeatMode.ONE -> RepeatMode.OFF
            }
            st.copy(repeat = next)
        }
    }

    fun addToQueue(tracks: List<Track>) {
        _state.update { st ->
            val existingIds = st.queue.map { it.id }.toSet()
            val additions = tracks.filterNot { it.id in existingIds }
            if (additions.isEmpty()) st else st.copy(queue = st.queue + additions)
        }
    }

    fun removeFromQueue(index: Int) {
        _state.update { st ->
            if (index !in st.queue.indices) return@update st
            val nextQueue = st.queue.toMutableList().apply { removeAt(index) }
            val nextIdx = when {
                nextQueue.isEmpty() -> -1
                index < st.currentIndex -> st.currentIndex - 1
                else -> min(st.currentIndex, nextQueue.lastIndex)
            }
            st.copy(queue = nextQueue, currentIndex = nextIdx)
        }
    }

    fun clearError() {
        _state.update { it.copy(error = null) }
    }

    fun listAudioOutputs(): List<AndroidAudioOutput> {
        val am = app.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return emptyList()
        val selectedId = _state.value.selectedAudioOutputId
        val raw = am.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
        val filtered = raw.filter { d ->
            when (d.type) {
                AudioDeviceInfo.TYPE_BUILTIN_SPEAKER,
                AudioDeviceInfo.TYPE_WIRED_HEADSET,
                AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
                AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
                AudioDeviceInfo.TYPE_USB_DEVICE,
                AudioDeviceInfo.TYPE_USB_HEADSET,
                AudioDeviceInfo.TYPE_HDMI,
                AudioDeviceInfo.TYPE_HEARING_AID -> true
                else -> Build.VERSION.SDK_INT >= 31 && (
                    d.type == AudioDeviceInfo.TYPE_BLE_HEADSET ||
                        d.type == AudioDeviceInfo.TYPE_BLE_SPEAKER
                    )
            }
        }
        val activeFallbackId = filtered.firstOrNull {
            it.type == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP ||
                it.type == AudioDeviceInfo.TYPE_WIRED_HEADSET ||
                it.type == AudioDeviceInfo.TYPE_WIRED_HEADPHONES ||
                it.type == AudioDeviceInfo.TYPE_USB_HEADSET
        }?.id ?: filtered.firstOrNull()?.id

        return filtered.map { d ->
            val kind = when (d.type) {
                AudioDeviceInfo.TYPE_BUILTIN_SPEAKER -> "Hoparlör / Speaker"
                AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_WIRED_HEADPHONES -> "Kablolu Kulaklık / Wired"
                AudioDeviceInfo.TYPE_BLUETOOTH_A2DP -> "Bluetooth"
                AudioDeviceInfo.TYPE_USB_DEVICE, AudioDeviceInfo.TYPE_USB_HEADSET -> "USB Ses / DAC"
                AudioDeviceInfo.TYPE_HDMI -> "HDMI"
                else -> "Audio Output"
            }
            val label = d.productName?.toString()?.trim()?.takeIf { it.isNotBlank() } ?: kind
            val isBt = d.type == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP ||
                (Build.VERSION.SDK_INT >= 31 && (d.type == AudioDeviceInfo.TYPE_BLE_HEADSET || d.type == AudioDeviceInfo.TYPE_BLE_SPEAKER))
            val isWired = d.type == AudioDeviceInfo.TYPE_WIRED_HEADSET ||
                d.type == AudioDeviceInfo.TYPE_WIRED_HEADPHONES ||
                d.type == AudioDeviceInfo.TYPE_USB_HEADSET ||
                d.type == AudioDeviceInfo.TYPE_USB_DEVICE
            AndroidAudioOutput(
                id = d.id,
                name = if (label.equals(kind, ignoreCase = true)) label else "$label ($kind)",
                kindLabel = kind,
                isBluetooth = isBt,
                isWired = isWired,
                isActive = if (selectedId != null) d.id == selectedId else d.id == activeFallbackId
            )
        }
    }

    fun selectAudioOutput(deviceId: Int) {
        val am = app.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return
        val target = am.getDevices(AudioManager.GET_DEVICES_OUTPUTS).firstOrNull { it.id == deviceId }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P && target != null) {
            decks?.let { (p0, p1) ->
                runCatching { p0.setPreferredAudioDevice(target) }
                runCatching { p1.setPreferredAudioDevice(target) }
            }
        }
        _state.update { it.copy(selectedAudioOutputId = deviceId) }
    }

    private fun handleTrackEnded() {
        val st = _state.value
        if (st.repeat == RepeatMode.ONE) {
            seekTo(0L)
            activeDeck()?.play()
            return
        }
        skipNext(auto = true)
    }

    private fun triggerAutoplayRadio(seed: Track) {
        if (autoplayBusy) return
        autoplayBusy = true
        syncWakeLock()
        scope.launch {
            runCatching { repo.getRadioTracks(seed.videoId) }
                .onSuccess { radio ->
                    val existing = _state.value.queue.map { it.id }.toSet()
                    val fresh = radio.filterNot { it.id in existing }
                    autoplayBusy = false
                    if (fresh.isNotEmpty()) {
                        addToQueue(fresh)
                        skipNext(auto = false)
                    } else {
                        _state.update { it.copy(isPlaying = false) }
                        syncWakeLock()
                    }
                }
                .onFailure {
                    autoplayBusy = false
                    _state.update { it.copy(isPlaying = false) }
                    syncWakeLock()
                }
        }
    }

    private fun loadAndPlayCurrent() {
        val track = _state.value.currentTrack ?: return
        if (decks == null) {
            startServiceBinding()
        }
        val active = activeDeck() ?: attachServicePlayers(app)
        ensureProgressTicker()
        val inactive = inactiveDeck()
        fadeJob?.cancel()
        loadJob?.cancel()
        playSeq += 1
        retryCountForSeq = 0
        crossfadeTriggeredForSeq = -1L

        inactive?.run {
            setAudioAttributes(PlaybackService.MUSIC_AUDIO_ATTRIBUTES, false)
            pause()
            stop()
            clearMediaItems()
            volume = 0f
        }
        active.setAudioAttributes(PlaybackService.MUSIC_AUDIO_ATTRIBUTES, true)
        active.volume = 1f

        val seq = playSeq
        val resumeSeekMs = pendingResumeSeekMs
        pendingResumeSeekMs = 0L
        hasLoadedThisSession = true
        _state.update { it.copy(isBuffering = true, error = null) }
        syncWakeLock()
        persistPlaybackState(pushCloud = false)
        store.recordPlay(track)
        scope.launch(Dispatchers.IO) { repo.recordPlaySynced(track) }

        loadJob = scope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) { repo.resolveStream(track.videoId) }
            }.recoverCatching {
                delay(700L)
                repo.invalidateStream(track.videoId)
                withContext(Dispatchers.IO) { repo.resolveStream(track.videoId) }
            }
            result
                .onSuccess { stream ->
                    if (seq != playSeq || userPaused) return@onSuccess
                    val fallbackDur = (track.durationSec * 1000).toLong()
                    val bestDur = max(stream.durationMs, fallbackDur)
                    if (bestDur > 0L) {
                        _progress.value = PlayerProgress(resumeSeekMs, bestDur)
                    }
                    val item = buildMediaItem(track, stream.url, store.settings.value.audioQuality.apiValue)
                    if (resumeSeekMs > 0L) {
                        active.setMediaItem(item, resumeSeekMs)
                    } else {
                        active.setMediaItem(item)
                    }
                    active.playWhenReady = true
                    active.prepare()
                    _state.update {
                        it.copy(
                            activeBitrateKbps = stream.bitrateBps / 1000,
                            fromBackend = stream.fromBackend
                        )
                    }
                    syncWakeLock()
                }
                .onFailure { err ->
                    if (seq != playSeq) return@onFailure
                    _state.update {
                        it.copy(
                            isBuffering = false,
                            isPlaying = false,
                            error = err.localizedMessage ?: "Failed to load track"
                        )
                    }
                    syncWakeLock()
                }
        }
    }

    private fun prefetchNextTrack() {
        val nextIdx = nextIndexFor(_state.value, auto = true) ?: return
        val nextTrack = _state.value.queue.getOrNull(nextIdx) ?: return
        scope.launch(Dispatchers.IO) {
            runCatching { repo.resolveStream(nextTrack.videoId) }
        }
    }

    private fun startCrossfadeTo(targetIndex: Int, fadeSeconds: Int) {
        val queue = _state.value.queue
        val target = queue.getOrNull(targetIndex) ?: return
        val outDeck = activeDeck() ?: return
        val inDeck = inactiveDeck() ?: return
        ensureProgressTicker()
        val outIdx = activeIdx
        val inIdx = if (outIdx == 0) 1 else 0

        fadeJob?.cancel()
        loadJob?.cancel()
        val seq = ++playSeq
        retryCountForSeq = 0
        crossfadeTriggeredForSeq = seq

        // Immediate optimistic UI update so tapping next/track shows the new track right away
        _progress.value = PlayerProgress(0L, (target.durationSec * 1000).toLong())
        _state.update {
            it.copy(
                currentIndex = targetIndex,
                isMixing = true,
                isBuffering = true,
                error = null
            )
        }
        syncWakeLock()

        fadeJob = scope.launch {
            val resolved = runCatching {
                withContext(Dispatchers.IO) { repo.resolveStream(target.videoId) }
            }.recoverCatching {
                delay(600L)
                repo.invalidateStream(target.videoId)
                withContext(Dispatchers.IO) { repo.resolveStream(target.videoId) }
            }.getOrNull()

            if (seq != playSeq || userPaused) {
                _state.update { it.copy(isMixing = false, isBuffering = false) }
                syncWakeLock()
                return@launch
            }
            if (resolved == null) {
                _state.update { it.copy(isMixing = false) }
                loadAndPlayCurrent()
                return@launch
            }

            // Transfer AudioFocus cleanly BEFORE preparing incoming deck so both decks never fight over AudioFocus.
            outDeck.setAudioAttributes(PlaybackService.MUSIC_AUDIO_ATTRIBUTES, false)
            inDeck.setAudioAttributes(PlaybackService.MUSIC_AUDIO_ATTRIBUTES, true)

            // Prepare incoming track silently at volume 0 while outgoing track continues cleanly.
            val item = buildMediaItem(target, resolved.url, store.settings.value.audioQuality.apiValue)
            inDeck.volume = 0f
            inDeck.setMediaItem(item)
            inDeck.playWhenReady = true
            inDeck.prepare()

            // Gate crossfade start until incoming deck is actually decoded & ready (avoid silent dip).
            var waitedMs = 0L
            while (seq == playSeq && inDeck.playbackState == Player.STATE_BUFFERING && waitedMs < 4000L) {
                delay(40L)
                waitedMs += 40L
            }
            if (seq != playSeq || userPaused) return@launch
            if (inDeck.playbackState == Player.STATE_IDLE || inDeck.playbackState == Player.STATE_ENDED) {
                _state.update { it.copy(isMixing = false) }
                loadAndPlayCurrent()
                return@launch
            }

            activeIdx = inIdx
            onActiveDeckSwapped?.invoke(inDeck)
            store.recordPlay(target)
            scope.launch(Dispatchers.IO) { repo.recordPlaySynced(target) }
            val realDur = max(
                if (inDeck.duration > 0) inDeck.duration else 0L,
                max(resolved.durationMs, (target.durationSec * 1000).toLong())
            )
            _progress.value = PlayerProgress(max(inDeck.currentPosition, 0L), realDur)
            _state.update {
                it.copy(
                    currentIndex = targetIndex,
                    isPlaying = true,
                    isBuffering = false,
                    activeBitrateKbps = resolved.bitrateBps / 1000,
                    fromBackend = resolved.fromBackend
                )
            }
            syncWakeLock()

            // 60fps Equal-Power sine/cosine S-curve crossfade for constant perceived loudness
            val frameMs = 16L
            val totalMs = (fadeSeconds.coerceAtLeast(1) * 1000L)
            val startAt = System.currentTimeMillis()
            while (seq == playSeq && !userPaused) {
                val elapsed = System.currentTimeMillis() - startAt
                val t = (elapsed.toFloat() / totalMs.toFloat()).coerceIn(0f, 1f)
                val angle = t * (PI / 2.0)
                inDeck.volume = sin(angle).toFloat()
                outDeck.volume = cos(angle).toFloat().coerceAtLeast(0f)
                if (t >= 1f) break
                delay(frameMs)
            }

            outDeck.pause()
            outDeck.stop()
            outDeck.clearMediaItems()
            outDeck.volume = 0f
            inDeck.volume = 1f
            eqEngine.attach(inDeck.audioSessionId, store.settings.value)
            _state.update { it.copy(isMixing = false) }
            syncWakeLock()
            prefetchNextTrack()
        }
    }

    private fun buildMediaItem(track: Track, url: String, qualityTag: String): MediaItem {
        val meta = MediaMetadata.Builder()
            .setTitle(track.title)
            .setArtist(track.artist)
            .setAlbumTitle(track.album ?: "Aether Music")
            .apply {
                track.artworkUrl?.let { setArtworkUri(Uri.parse(it)) }
            }
            .build()
        return MediaItem.Builder()
            .setMediaId(track.id)
            .setUri(url)
            .setCustomCacheKey("${track.videoId}_$qualityTag")
            .setMediaMetadata(meta)
            .build()
    }

    private fun nextIndexFor(st: PlayerUiState, auto: Boolean): Int? {
        if (st.queue.isEmpty()) return null
        if (auto && st.repeat == RepeatMode.ONE) return st.currentIndex
        if (st.shuffle && shuffleOrder.isNotEmpty()) {
            val pos = shuffleOrder.indexOf(st.currentIndex)
            val nextPos = pos + 1
            return if (nextPos < shuffleOrder.size) shuffleOrder[nextPos]
            else if (st.repeat == RepeatMode.ALL) shuffleOrder.firstOrNull() else null
        }
        val candidate = st.currentIndex + 1
        return if (candidate < st.queue.size) candidate
        else if (st.repeat == RepeatMode.ALL) 0 else null
    }

    private fun buildShuffleOrder(size: Int, current: Int): List<Int> {
        val rest = (0 until size).filter { it != current }.shuffled()
        return if (current in 0 until size) listOf(current) + rest else rest
    }

    fun releasePlayers() {
        persistPlaybackState(pushCloud = true)
        userPaused = true
        loadJob?.cancel()
        fadeJob?.cancel()
        progressJob?.cancel()
        syncWakeLock()
        eqEngine.release()
        decks?.let { (a, b) ->
            runCatching { a.release() }
            runCatching { b.release() }
        }
        decks = null
    }

    fun stopAndShutdown() {
        persistPlaybackState(pushCloud = true)
        userPaused = true
        loadJob?.cancel()
        fadeJob?.cancel()
        decks?.let { (a, b) ->
            runCatching {
                a.playWhenReady = false
                a.pause()
                a.stop()
                a.clearMediaItems()
            }
            runCatching {
                b.playWhenReady = false
                b.pause()
                b.stop()
                b.clearMediaItems()
            }
        }
        _progress.value = PlayerProgress(0L, 0L)
        _state.update {
            it.copy(
                isPlaying = false,
                isBuffering = false,
                isMixing = false
            )
        }
        syncWakeLock()
    }
}
