package com.aether.music.mobile.data

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import okhttp3.OkHttpClient
import java.util.concurrent.TimeUnit

class MusicRepository(private val store: LocalLibraryStore) {

    val httpClient: OkHttpClient = OkHttpClient.Builder()
        .connectTimeout(14, TimeUnit.SECONDS)
        .readTimeout(30, TimeUnit.SECONDS)
        .retryOnConnectionFailure(true)
        .pingInterval(25, TimeUnit.SECONDS)
        .followRedirects(true)
        .build()

    private val innerTube = InnerTubeClient(httpClient)
    private val backend = BackendClient(httpClient)
    val supabase = SupabaseClient(httpClient)

    private val _activeEngineLabel = MutableStateFlow("Standalone")
    val activeEngineLabel: StateFlow<String> = _activeEngineLabel.asStateFlow()

    private suspend fun shouldUseBackend(): Boolean {
        val settings = store.settings.value
        return when (settings.backendMode) {
            BackendMode.STANDALONE -> false
            BackendMode.PC_BACKEND -> true
            BackendMode.HYBRID -> backend.isReachable(settings.backendUrl)
        }
    }

    suspend fun testBackendConnection(url: String): Boolean = backend.isReachable(url, forceProbe = true)

    suspend fun warmup() {
        innerTube.warmup()
    }

    suspend fun getHome(): HomeFeed {
        val seeds = store.recentTracks.value.map { it.videoId }.take(3)
        if (shouldUseBackend()) {
            val result = runCatching { backend.getHome(store.settings.value.backendUrl) }.getOrNull()
            if (result != null) {
                _activeEngineLabel.value = "PC Backend (Wi-Fi)"
                return result
            }
            if (store.settings.value.backendMode == BackendMode.PC_BACKEND) {
                throw IllegalStateException("PC Backend unreachable at ${store.settings.value.backendUrl}")
            }
        }
        _activeEngineLabel.value = "Direct Mobile"
        return innerTube.getHome(seeds)
    }

    suspend fun searchAll(query: String): SearchResults {
        val q = query.trim()
        if (q.isEmpty()) return SearchResults(query = "")
        store.addSearchHistory(q)
        if (shouldUseBackend()) {
            val res = runCatching { backend.searchAll(store.settings.value.backendUrl, q) }.getOrNull()
            if (res != null) return res
        }
        return innerTube.searchAll(q)
    }

    suspend fun getAlbumDetail(id: String): AlbumDetail {
        if (shouldUseBackend()) {
            val res = runCatching { backend.getAlbumDetail(store.settings.value.backendUrl, id) }.getOrNull()
            if (res != null) return res
        }
        return innerTube.getAlbumDetail(id)
    }

    suspend fun getArtistDetail(id: String): ArtistDetail {
        if (shouldUseBackend()) {
            val res = runCatching { backend.getArtistDetail(store.settings.value.backendUrl, id) }.getOrNull()
            if (res != null) return res
        }
        return innerTube.getArtistDetail(id)
    }

    suspend fun getRadioTracks(videoId: String): List<Track> {
        if (shouldUseBackend()) {
            val res = runCatching { backend.getRadioTracks(store.settings.value.backendUrl, videoId) }.getOrNull()
            if (res != null) return res
        }
        return innerTube.getRadioTracks(videoId)
    }

    suspend fun resolveStream(videoId: String): ResolvedStream {
        val s = store.settings.value
        if (shouldUseBackend()) {
            _activeEngineLabel.value = "PC Backend (Wi-Fi)"
            return backend.audioProxyUrl(s.backendUrl, videoId, s.audioQuality)
        }
        _activeEngineLabel.value = "Direct Mobile"
        return innerTube.resolveStreamUrl(videoId, s.audioQuality)
    }

    fun invalidateStream(videoId: String) {
        innerTube.invalidateStream(videoId, store.settings.value.audioQuality)
    }

    suspend fun getLyrics(track: Track): LyricsResult? =
        innerTube.getLyrics(track.artist, track.title, track.durationSec.takeIf { it > 0 })

    suspend fun getCanvas(track: Track): InnerTubeClient.CanvasMedia =
        innerTube.extractCanvas(track.videoId, track.title, track.artist)

    // ------------------------------------------------- Auth & Cloud Sync

    private suspend fun activeCloudSession(): AuthAccountSession? {
        val cur = store.authSession.value ?: return null
        if (!supabase.isEnabled) return cur
        return supabase.ensureFreshSession(cur) { refreshed -> store.setAuthSession(refreshed) }
    }

    suspend fun login(usernameOrEmail: String, password: String): AuthAccountSession {
        val session = if (supabase.isEnabled) {
            supabase.signIn(usernameOrEmail, password)
        } else {
            backend.login(store.settings.value.backendUrl, usernameOrEmail, password)
        }
        store.setAuthSession(session)
        syncCloudLibrary()
        return session
    }

    suspend fun register(
        username: String,
        password: String,
        displayName: String,
        email: String? = null
    ): SignUpOutcome {
        if (supabase.isEnabled) {
            val outcome = supabase.signUp(username, password, displayName, email)
            outcome.session?.let {
                store.setAuthSession(it)
                syncCloudLibrary()
            }
            return outcome
        }
        val session = backend.register(store.settings.value.backendUrl, username, password, displayName)
        store.setAuthSession(session)
        return SignUpOutcome(session = session, confirmationRequired = false)
    }

    suspend fun refreshSession(): AuthAccountSession? {
        val s = activeCloudSession() ?: return null
        return runCatching {
            val updated = if (supabase.isEnabled) {
                supabase.fetchMe(s)
            } else {
                backend.fetchMe(store.settings.value.backendUrl, s.token)
            }
            store.setAuthSession(updated)
            updated
        }.getOrNull()
    }

    suspend fun syncCloudLibrary() {
        val s = activeCloudSession() ?: return
        if (!supabase.isEnabled) return
        val likes = runCatching { supabase.fetchLikedTracks(s.token, s.userId) }
            .onFailure { android.util.Log.w("AetherSync", "fetchLikedTracks failed: ${it.message}") }
            .getOrNull()
        val recents = runCatching { supabase.fetchRecentTracks(s.token, s.userId) }
            .onFailure { android.util.Log.w("AetherSync", "fetchRecentTracks failed: ${it.message}") }
            .getOrNull()
        val playlists = runCatching { supabase.fetchPlaylists(s.token, s.userId) }
            .onFailure { android.util.Log.w("AetherSync", "fetchPlaylists failed: ${it.message}") }
            .getOrNull()
        store.replaceCloudLibrary(
            likes = likes?.takeIf { it.isNotEmpty() },
            recents = recents?.takeIf { it.isNotEmpty() },
            playlists = playlists
        )
    }

    suspend fun updateCloudProfile(displayName: String, bio: String, avatarBytes: ByteArray? = null) {
        val s = activeCloudSession() ?: return
        if (!supabase.isEnabled) return
        var avatarUrl = s.avatarUrl
        if (avatarBytes != null && avatarBytes.isNotEmpty()) {
            avatarUrl = supabase.uploadAvatar(s.token, s.userId, avatarBytes)
        }
        supabase.updateProfile(s.token, s.userId, displayName, bio, avatarUrl)
        store.setAuthSession(s.copy(displayName = displayName, bio = bio, avatarUrl = avatarUrl))
    }

    suspend fun toggleLikeSynced(track: Track): Boolean {
        val likedNow = store.toggleLike(track)
        val s = activeCloudSession()
        if (s != null && supabase.isEnabled) {
            runCatching { supabase.syncLike(s.token, s.userId, track, likedNow) }
        }
        return likedNow
    }

    suspend fun recordPlaySynced(track: Track) {
        val s = activeCloudSession() ?: return
        if (supabase.isEnabled) {
            runCatching { supabase.recordRecentPlay(s.token, s.userId, track) }
        }
    }

    suspend fun savePlaybackPositionSynced(track: Track, positionMs: Long) {
        val s = activeCloudSession() ?: return
        if (supabase.isEnabled) {
            runCatching { supabase.savePlaybackPosition(s.token, s.userId, track, positionMs / 1000.0) }
        }
    }

    suspend fun fetchCloudResumeState(): SupabaseClient.CloudResumeState? {
        val s = activeCloudSession() ?: return null
        if (!supabase.isEnabled) return null
        return runCatching { supabase.fetchLatestResumeState(s.token, s.userId) }.getOrNull()
    }

    suspend fun createPlaylistSynced(name: String, description: String? = null): PlaylistModel {
        val s = activeCloudSession()
        if (s != null && supabase.isEnabled) {
            val created = supabase.createPlaylist(s.token, s.userId, name, description)
            store.upsertPlaylist(created)
            return created
        }
        return store.createPlaylist(name, description)
    }

    suspend fun deletePlaylistSynced(playlistId: String) {
        val s = activeCloudSession()
        store.deletePlaylist(playlistId)
        if (s != null && supabase.isEnabled) {
            runCatching { supabase.deletePlaylist(s.token, playlistId) }
        }
    }

    suspend fun addTrackToPlaylistSynced(playlistId: String, track: Track) {
        store.addTrackToPlaylist(playlistId, track)
        val s = activeCloudSession()
        if (s != null && supabase.isEnabled) {
            runCatching { supabase.addTracksToPlaylist(s.token, playlistId, listOf(track)) }
        }
    }

    suspend fun removeTrackFromPlaylistSynced(playlistId: String, trackId: String) {
        store.removeTrackFromPlaylist(playlistId, trackId)
        val s = activeCloudSession()
        if (s != null && supabase.isEnabled) {
            runCatching { supabase.removeTrackFromPlaylist(s.token, playlistId, trackId) }
        }
    }

    suspend fun setPlaylistVisibility(playlistId: String, isPublic: Boolean) {
        store.updatePlaylistModel(playlistId) { it.copy(isPublic = isPublic) }
        val s = activeCloudSession()
        if (s != null && supabase.isEnabled) {
            supabase.setPlaylistVisibility(s.token, playlistId, isPublic)
        }
    }

    suspend fun regeneratePlaylistInvite(playlistId: String): String {
        val s = activeCloudSession() ?: throw IllegalStateException("Bulut hesabı gerekli")
        val code = supabase.regenerateInviteCode(s.token, playlistId)
        store.updatePlaylistModel(playlistId) { it.copy(inviteCode = code) }
        return code
    }

    suspend fun inviteCollaborator(playlistId: String, username: String, role: String): List<PlaylistCollaborator> {
        val s = activeCloudSession() ?: throw IllegalStateException("Bulut hesabı gerekli")
        val updated = supabase.inviteCollaborator(s.token, playlistId, username, role)
        store.updatePlaylistModel(playlistId) { it.copy(collaborators = updated) }
        return updated
    }

    suspend fun removeCollaborator(playlistId: String, targetUserId: String): List<PlaylistCollaborator> {
        val s = activeCloudSession() ?: throw IllegalStateException("Bulut hesabı gerekli")
        val updated = supabase.removeCollaborator(s.token, playlistId, targetUserId)
        store.updatePlaylistModel(playlistId) { it.copy(collaborators = updated) }
        return updated
    }

    suspend fun joinPlaylistByCode(code: String): PlaylistModel {
        val s = activeCloudSession() ?: throw IllegalStateException("Katılmak için giriş yapmalısın")
        val pid = supabase.joinPlaylistByCode(s.token, code)
        val all = supabase.fetchPlaylists(s.token, s.userId)
        store.replaceCloudLibrary(playlists = all)
        return all.find { it.id == pid } ?: all.first()
    }

    suspend fun importPlaylistUrl(url: String, customName: String? = null): ImportedPlaylistResult {
        val remote = if (shouldUseBackend()) {
            runCatching { backend.importPlaylist(store.settings.value.backendUrl, url) }.getOrNull()
                ?: innerTube.importPlaylistUrl(url)
        } else {
            innerTube.importPlaylistUrl(url)
        }
        val title = customName?.trim()?.takeIf { it.isNotBlank() } ?: remote.title
        val s = activeCloudSession()
        val pl = if (s != null && supabase.isEnabled) {
            val created = supabase.createPlaylist(s.token, s.userId, title, remote.description)
            supabase.addTracksToPlaylist(s.token, created.id, remote.tracks)
            created.copy(tracks = remote.tracks).also { store.upsertPlaylist(it) }
        } else {
            val created = store.createPlaylist(title, remote.description)
            remote.tracks.forEach { store.addTrackToPlaylist(created.id, it) }
            created.copy(tracks = remote.tracks)
        }
        return ImportedPlaylistResult(
            playlist = pl,
            source = remote.source,
            totalFound = remote.totalFound,
            matchedCount = remote.tracks.size
        )
    }

    suspend fun sendConnectHeartbeat(
        deviceId: String,
        name: String,
        track: Track?,
        positionSec: Double,
        playing: Boolean
    ): BackendClient.PendingTransfer? {
        val url = store.settings.value.backendUrl
        if (!backend.isReachable(url)) return null
        return runCatching {
            backend.sendConnectHeartbeat(url, deviceId, name, track, positionSec, playing)
        }.getOrNull()
    }

    suspend fun getConnectDevices(): List<ConnectDeviceInfo> {
        val url = store.settings.value.backendUrl
        if (!backend.isReachable(url, forceProbe = true)) return emptyList()
        return runCatching { backend.fetchConnectDevices(url) }.getOrDefault(emptyList())
    }

    suspend fun transferPlaybackTo(
        fromDeviceId: String,
        targetDeviceId: String,
        track: Track,
        positionSec: Double
    ) {
        backend.transferToDevice(store.settings.value.backendUrl, fromDeviceId, targetDeviceId, track, positionSec)
    }

    suspend fun getFriends(): List<FriendActivity> {
        val s = activeCloudSession() ?: return emptyList()
        return runCatching {
            if (supabase.isEnabled) supabase.fetchFriends(s.token, s.userId)
            else backend.fetchFriends(store.settings.value.backendUrl, s.token)
        }.getOrDefault(emptyList())
    }

    suspend fun searchUsers(query: String): List<FriendActivity> {
        val s = activeCloudSession() ?: return emptyList()
        return runCatching {
            if (supabase.isEnabled) supabase.searchUsers(s.token, s.userId, query)
            else backend.searchUsers(store.settings.value.backendUrl, s.token, query)
        }.getOrDefault(emptyList())
    }

    suspend fun setFollow(targetId: String, follow: Boolean) {
        val s = activeCloudSession() ?: return
        if (supabase.isEnabled) {
            supabase.setFollow(s.token, s.userId, targetId, follow)
        } else {
            backend.setFollow(store.settings.value.backendUrl, s.token, targetId, follow)
        }
    }
}
