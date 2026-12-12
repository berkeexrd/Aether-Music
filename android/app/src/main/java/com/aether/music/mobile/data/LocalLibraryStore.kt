package com.aether.music.mobile.data

import android.content.Context
import android.content.SharedPreferences
import android.net.Uri
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.UUID

class LocalLibraryStore(private val appContext: Context) {
    private val ioScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val prefs: SharedPreferences =
        appContext.getSharedPreferences("aether_mobile_store_v1", Context.MODE_PRIVATE)

    private val _likedTracks = MutableStateFlow<List<Track>>(loadTracks(KEY_LIKES))
    val likedTracks: StateFlow<List<Track>> = _likedTracks.asStateFlow()

    private val _recentTracks = MutableStateFlow<List<Track>>(loadTracks(KEY_RECENTS))
    val recentTracks: StateFlow<List<Track>> = _recentTracks.asStateFlow()

    private val _playlists = MutableStateFlow<List<PlaylistModel>>(loadPlaylists())
    val playlists: StateFlow<List<PlaylistModel>> = _playlists.asStateFlow()

    private val _searchHistory = MutableStateFlow<List<String>>(loadSearchHistory())
    val searchHistory: StateFlow<List<String>> = _searchHistory.asStateFlow()

    private val _settings = MutableStateFlow(loadSettings())
    val settings: StateFlow<PlayerAudioSettings> = _settings.asStateFlow()

    private val _profile = MutableStateFlow(loadProfile())
    val profile: StateFlow<UserProfile> = _profile.asStateFlow()

    private val _topArtists = MutableStateFlow<List<TopArtistStat>>(computeTopArtists(_recentTracks.value, _likedTracks.value))
    val topArtists: StateFlow<List<TopArtistStat>> = _topArtists.asStateFlow()

    private val _authSession = MutableStateFlow<AuthAccountSession?>(loadAuthSession())
    val authSession: StateFlow<AuthAccountSession?> = _authSession.asStateFlow()

    private val _onboardingDone = MutableStateFlow(prefs.getBoolean(KEY_ONBOARDING_DONE, false))
    val onboardingDone: StateFlow<Boolean> = _onboardingDone.asStateFlow()

    fun markOnboardingDone() {
        _onboardingDone.value = true
        prefs.edit().putBoolean(KEY_ONBOARDING_DONE, true).apply()
    }

    fun setAuthSession(session: AuthAccountSession?) {
        _authSession.value = session
        if (session == null) {
            prefs.edit().remove(KEY_AUTH_SESSION).apply()
            return
        }
        val cur = _profile.value
        val nextProf = cur.copy(
            displayName = session.displayName,
            handle = "@${session.username}",
            bio = session.bio ?: cur.bio,
            avatarUri = session.avatarUrl ?: cur.avatarUri
        )
        _profile.value = nextProf
        saveProfile(nextProf)
        val obj = JSONObject()
            .put("token", session.token)
            .put("refreshToken", session.refreshToken)
            .put("expiresAtMs", session.expiresAtMs)
            .put("userId", session.userId)
            .put("username", session.username)
            .put("displayName", session.displayName)
            .put("bio", session.bio)
            .put("avatarColor", session.avatarColor)
            .put("avatarUrl", session.avatarUrl)
            .put("likedCount", session.likedCount)
            .put("playlistsCount", session.playlistsCount)
            .put("followersCount", session.followersCount)
            .put("followingCount", session.followingCount)
        prefs.edit()
            .putString(KEY_AUTH_SESSION, obj.toString())
            .putBoolean(KEY_ONBOARDING_DONE, true)
            .apply()
        _onboardingDone.value = true
    }

    fun isLiked(trackId: String): Boolean = _likedTracks.value.any { it.id == trackId }

    fun toggleLike(track: Track): Boolean {
        val current = _likedTracks.value
        val exists = current.any { it.id == track.id }
        val updated = if (exists) {
            current.filterNot { it.id == track.id }
        } else {
            listOf(track) + current
        }
        _likedTracks.value = updated
        saveTracks(KEY_LIKES, updated)
        _topArtists.value = computeTopArtists(_recentTracks.value, updated)
        return !exists
    }

    fun recordPlay(track: Track) {
        val updated = (listOf(track) + _recentTracks.value.filterNot { it.id == track.id }).take(25)
        _recentTracks.value = updated

        val addMinutes = ((track.durationSec.takeIf { it > 0 } ?: 180.0) / 60.0).toInt().coerceAtLeast(1)
        val cur = _profile.value
        val nextProfile = cur.copy(
            totalPlays = cur.totalPlays + 1,
            totalMinutes = cur.totalMinutes + addMinutes
        )
        _profile.value = nextProfile

        // Persist JSON & recalculate top artists off the UI thread so button taps stay instant
        ioScope.launch {
            saveTracks(KEY_RECENTS, updated)
            saveProfile(nextProfile)
            val counts = loadArtistCounts().toMutableMap()
            val artistName = track.artist.split(",").firstOrNull()?.trim().orEmpty().ifEmpty { track.artist }
            counts[artistName] = (counts[artistName] ?: 0) + 1
            saveArtistCounts(counts)
            _topArtists.value = computeTopArtists(updated, _likedTracks.value)
        }
    }

    fun addSearchHistory(query: String) {
        val q = query.trim()
        if (q.isEmpty()) return
        val updated = (listOf(q) + _searchHistory.value.filterNot { it.equals(q, ignoreCase = true) }).take(5)
        _searchHistory.value = updated
        val arr = JSONArray()
        updated.forEach { arr.put(it) }
        prefs.edit().putString(KEY_SEARCH_HISTORY, arr.toString()).apply()
    }

    fun removeSearchHistoryItem(query: String) {
        val updated = _searchHistory.value.filterNot { it == query }
        _searchHistory.value = updated
        val arr = JSONArray()
        updated.forEach { arr.put(it) }
        prefs.edit().putString(KEY_SEARCH_HISTORY, arr.toString()).apply()
    }

    fun createPlaylist(name: String, description: String? = null): PlaylistModel {
        val clean = name.trim().ifEmpty { "My Playlist" }
        val created = PlaylistModel(
            id = "pl_${UUID.randomUUID().toString().take(8)}",
            name = clean,
            description = description?.trim()?.takeIf { it.isNotEmpty() },
            tracks = emptyList()
        )
        val updated = listOf(created) + _playlists.value
        _playlists.value = updated
        savePlaylists(updated)
        return created
    }

    fun deletePlaylist(playlistId: String) {
        val updated = _playlists.value.filterNot { it.id == playlistId }
        _playlists.value = updated
        savePlaylists(updated)
    }

    fun addTrackToPlaylist(playlistId: String, track: Track) {
        val updated = _playlists.value.map { pl ->
            if (pl.id != playlistId) pl
            else if (pl.tracks.any { it.id == track.id }) pl
            else pl.copy(tracks = pl.tracks + track, updatedAtMs = System.currentTimeMillis())
        }
        _playlists.value = updated
        savePlaylists(updated)
    }

    fun removeTrackFromPlaylist(playlistId: String, trackId: String) {
        val updated = _playlists.value.map { pl ->
            if (pl.id != playlistId) pl
            else pl.copy(
                tracks = pl.tracks.filterNot { it.id == trackId },
                updatedAtMs = System.currentTimeMillis()
            )
        }
        _playlists.value = updated
        savePlaylists(updated)
    }

    fun updatePlaylistModel(playlistId: String, transform: (PlaylistModel) -> PlaylistModel) {
        val updated = _playlists.value.map { pl ->
            if (pl.id == playlistId) transform(pl) else pl
        }
        _playlists.value = updated
        savePlaylists(updated)
    }

    fun upsertPlaylist(pl: PlaylistModel) {
        val current = _playlists.value
        val updated = if (current.any { it.id == pl.id }) {
            current.map { if (it.id == pl.id) pl else it }
        } else {
            listOf(pl) + current
        }
        _playlists.value = updated
        savePlaylists(updated)
    }

    fun replaceCloudLibrary(
        likes: List<Track>? = null,
        recents: List<Track>? = null,
        playlists: List<PlaylistModel>? = null
    ) {
        if (likes != null) {
            _likedTracks.value = likes
            saveTracks(KEY_LIKES, likes)
        }
        if (recents != null) {
            _recentTracks.value = recents
            saveTracks(KEY_RECENTS, recents)
        }
        if (playlists != null) {
            _playlists.value = playlists
            savePlaylists(playlists)
        }
        _topArtists.value = computeTopArtists(_recentTracks.value, _likedTracks.value)
    }

    fun readAvatarBytes(uri: Uri): ByteArray? = runCatching {
        appContext.contentResolver.openInputStream(uri)?.use { it.readBytes() }
    }.getOrNull()

    fun updateSettings(transform: (PlayerAudioSettings) -> PlayerAudioSettings) {
        val next = transform(_settings.value)
        _settings.value = next
        saveSettings(next)
    }

    fun updateProfile(displayName: String, bio: String, pickedAvatarUri: Uri? = null) {
        val current = _profile.value
        var savedAvatarPath = current.avatarUri
        if (pickedAvatarUri != null) {
            runCatching {
                val dest = File(appContext.filesDir, "profile_avatar.jpg")
                appContext.contentResolver.openInputStream(pickedAvatarUri)?.use { input ->
                    dest.outputStream().use { output -> input.copyTo(output) }
                }
                if (dest.exists() && dest.length() > 0) {
                    savedAvatarPath = Uri.fromFile(dest).toString()
                }
            }
        }
        val cleanName = displayName.trim().ifEmpty { current.displayName }
        val cleanHandle = "@" + cleanName.lowercase().replace(Regex("[^a-z0-9_]"), "").ifEmpty { "aether" }
        val next = current.copy(
            displayName = cleanName,
            handle = cleanHandle,
            bio = bio.trim(),
            avatarUri = savedAvatarPath
        )
        _profile.value = next
        saveProfile(next)
    }

    private fun saveProfile(next: UserProfile) {
        val obj = JSONObject()
            .put("displayName", next.displayName)
            .put("handle", next.handle)
            .put("bio", next.bio)
            .put("avatarUri", next.avatarUri)
            .put("totalPlays", next.totalPlays)
            .put("totalMinutes", next.totalMinutes)
        prefs.edit().putString(KEY_PROFILE, obj.toString()).apply()
    }

    private fun loadArtistCounts(): Map<String, Int> {
        val raw = prefs.getString(KEY_ARTIST_COUNTS, null) ?: return emptyMap()
        return runCatching {
            val o = JSONObject(raw)
            val map = mutableMapOf<String, Int>()
            o.keys().forEach { k -> map[k] = o.optInt(k, 0) }
            map
        }.getOrDefault(emptyMap())
    }

    private fun saveArtistCounts(counts: Map<String, Int>) {
        val o = JSONObject()
        counts.entries.sortedByDescending { it.value }.take(40).forEach { (k, v) -> o.put(k, v) }
        prefs.edit().putString(KEY_ARTIST_COUNTS, o.toString()).apply()
    }

    private fun computeTopArtists(recents: List<Track>, likes: List<Track>): List<TopArtistStat> {
        val counts = loadArtistCounts()
        val combined = recents + likes
        val grouped = linkedMapOf<String, TopArtistStat>()
        combined.forEach { t ->
            val primary = t.artist.split(",").firstOrNull()?.trim().orEmpty().ifEmpty { t.artist }
            val existing = grouped[primary]
            val plays = counts[primary] ?: 0
            if (existing == null) {
                grouped[primary] = TopArtistStat(
                    name = primary,
                    artistId = t.artistId,
                    artworkUrl = t.artworkUrl,
                    trackCount = if (plays > 0) plays else 1
                )
            } else {
                grouped[primary] = existing.copy(
                    artworkUrl = existing.artworkUrl ?: t.artworkUrl,
                    artistId = existing.artistId ?: t.artistId
                )
            }
        }
        return grouped.values.sortedByDescending { it.trackCount }.take(12)
    }

    private fun trackToJson(t: Track): JSONObject = JSONObject()
        .put("id", t.id)
        .put("videoId", t.videoId)
        .put("title", t.title)
        .put("artist", t.artist)
        .put("album", t.album)
        .put("albumId", t.albumId)
        .put("artistId", t.artistId)
        .put("durationSec", t.durationSec)
        .put("artworkUrl", t.artworkUrl)

    private fun jsonToTrack(obj: JSONObject): Track = Track(
        id = obj.optString("id"),
        videoId = obj.optString("videoId"),
        title = obj.optString("title", "Untitled"),
        artist = obj.optString("artist", "Unknown Artist"),
        album = obj.optString("album").takeIf { it.isNotBlank() && it != "null" },
        albumId = obj.optString("albumId").takeIf { it.isNotBlank() && it != "null" },
        artistId = obj.optString("artistId").takeIf { it.isNotBlank() && it != "null" },
        durationSec = obj.optDouble("durationSec", 0.0),
        artworkUrl = obj.optString("artworkUrl").takeIf { it.isNotBlank() && it != "null" }
    )

    private fun saveTracks(key: String, tracks: List<Track>) {
        val arr = JSONArray()
        tracks.forEach { arr.put(trackToJson(it)) }
        prefs.edit().putString(key, arr.toString()).apply()
    }

    private fun loadTracks(key: String): List<Track> {
        val raw = prefs.getString(key, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            (0 until arr.length()).mapNotNull { i ->
                arr.optJSONObject(i)?.let(::jsonToTrack)?.takeIf { it.videoId.isNotBlank() }
            }
        }.getOrDefault(emptyList())
    }

    private fun savePlaylists(list: List<PlaylistModel>) {
        val arr = JSONArray()
        list.forEach { pl ->
            val tracksArr = JSONArray()
            pl.tracks.forEach { tracksArr.put(trackToJson(it)) }
            val colArr = JSONArray()
            pl.collaborators.forEach { c ->
                colArr.put(
                    JSONObject()
                        .put("userId", c.userId)
                        .put("username", c.username)
                        .put("displayName", c.displayName)
                        .put("avatarColor", c.avatarColor)
                        .put("avatarUrl", c.avatarUrl)
                        .put("role", c.role)
                )
            }
            arr.put(
                JSONObject()
                    .put("id", pl.id)
                    .put("name", pl.name)
                    .put("description", pl.description)
                    .put("updatedAtMs", pl.updatedAtMs)
                    .put("ownerId", pl.ownerId)
                    .put("ownerName", pl.ownerName)
                    .put("isPublic", pl.isPublic)
                    .put("inviteCode", pl.inviteCode)
                    .put("role", pl.role)
                    .put("collaborators", colArr)
                    .put("tracks", tracksArr)
            )
        }
        prefs.edit().putString(KEY_PLAYLISTS, arr.toString()).apply()
    }

    private fun loadPlaylists(): List<PlaylistModel> {
        val raw = prefs.getString(KEY_PLAYLISTS, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            (0 until arr.length()).mapNotNull { i ->
                val obj = arr.optJSONObject(i) ?: return@mapNotNull null
                val tracksArr = obj.optJSONArray("tracks") ?: JSONArray()
                val tracks = (0 until tracksArr.length()).mapNotNull { j ->
                    tracksArr.optJSONObject(j)?.let(::jsonToTrack)
                }
                val colArr = obj.optJSONArray("collaborators") ?: JSONArray()
                val cols = (0 until colArr.length()).mapNotNull { j ->
                    val c = colArr.optJSONObject(j) ?: return@mapNotNull null
                    PlaylistCollaborator(
                        userId = c.optString("userId"),
                        username = c.optString("username"),
                        displayName = c.optString("displayName"),
                        avatarColor = c.optString("avatarColor", "#7c5cff"),
                        avatarUrl = c.optString("avatarUrl").takeIf { it.isNotBlank() && it != "null" },
                        role = c.optString("role", "viewer")
                    )
                }
                PlaylistModel(
                    id = obj.optString("id"),
                    name = obj.optString("name", "Playlist"),
                    description = obj.optString("description").takeIf { it.isNotBlank() && it != "null" },
                    tracks = tracks,
                    updatedAtMs = obj.optLong("updatedAtMs", System.currentTimeMillis()),
                    ownerId = obj.optString("ownerId").takeIf { it.isNotBlank() && it != "null" },
                    ownerName = obj.optString("ownerName").takeIf { it.isNotBlank() && it != "null" },
                    isPublic = obj.optBoolean("isPublic", true),
                    inviteCode = obj.optString("inviteCode").takeIf { it.isNotBlank() && it != "null" },
                    role = obj.optString("role", "owner"),
                    collaborators = cols
                )
            }
        }.getOrDefault(emptyList())
    }

    private fun loadSearchHistory(): List<String> {
        val raw = prefs.getString(KEY_SEARCH_HISTORY, null) ?: return emptyList()
        return runCatching {
            val arr = JSONArray(raw)
            (0 until arr.length()).mapNotNull { arr.optString(it).takeIf { s -> s.isNotBlank() } }
        }.getOrDefault(emptyList())
    }

    private fun saveSettings(s: PlayerAudioSettings) {
        val bandsArr = JSONArray()
        s.eqBands.forEach { bandsArr.put(it.toDouble()) }
        val obj = JSONObject()
            .put("audioQuality", s.audioQuality.name)
            .put("crossfadeSeconds", s.crossfadeSeconds)
            .put("automix", s.automix)
            .put("autoplay", s.autoplay)
            .put("normalizeVolume", s.normalizeVolume)
            .put("eqEnabled", s.eqEnabled)
            .put("eqPreset", s.eqPreset.name)
            .put("eqBands", bandsArr)
            .put("bassBoost", s.bassBoost)
            .put("cacheEnabled", s.cacheEnabled)
            .put("cacheMaxGb", s.cacheMaxGb)
            .put("backendMode", s.backendMode.name)
            .put("backendUrl", s.backendUrl)
            .put("language", s.language.name)
        prefs.edit().putString(KEY_SETTINGS, obj.toString()).apply()
    }

    private fun loadSettings(): PlayerAudioSettings {
        val raw = prefs.getString(KEY_SETTINGS, null) ?: return PlayerAudioSettings()
        return runCatching {
            val o = JSONObject(raw)
            val bandsArr = o.optJSONArray("eqBands")
            val bands = if (bandsArr != null && bandsArr.length() == 10) {
                (0 until 10).map { bandsArr.optDouble(it, 0.0).toFloat() }
            } else {
                EqPreset.FLAT.bandsDb
            }
            PlayerAudioSettings(
                audioQuality = runCatching { AudioQuality.valueOf(o.optString("audioQuality", "HIGH")) }.getOrDefault(AudioQuality.HIGH),
                crossfadeSeconds = o.optInt("crossfadeSeconds", 4).coerceIn(0, 12),
                automix = o.optBoolean("automix", true),
                autoplay = o.optBoolean("autoplay", true),
                normalizeVolume = o.optBoolean("normalizeVolume", true),
                eqEnabled = o.optBoolean("eqEnabled", false),
                eqPreset = runCatching { EqPreset.valueOf(o.optString("eqPreset", "FLAT")) }.getOrDefault(EqPreset.FLAT),
                eqBands = bands,
                bassBoost = o.optBoolean("bassBoost", false),
                cacheEnabled = o.optBoolean("cacheEnabled", true),
                cacheMaxGb = o.optInt("cacheMaxGb", 7).coerceIn(1, 7),
                backendMode = BackendMode.STANDALONE,
                backendUrl = o.optString("backendUrl", ""),
                language = runCatching { AppLanguage.valueOf(o.optString("language", "TR")) }.getOrDefault(AppLanguage.TR)
            )
        }.getOrDefault(PlayerAudioSettings())
    }

    private fun loadProfile(): UserProfile {
        val raw = prefs.getString(KEY_PROFILE, null) ?: return UserProfile()
        return runCatching {
            val o = JSONObject(raw)
            UserProfile(
                displayName = o.optString("displayName", "Aether"),
                handle = o.optString("handle", "@aether"),
                bio = o.optString("bio", ""),
                avatarUri = o.optString("avatarUri").takeIf { it.isNotBlank() && it != "null" },
                totalPlays = o.optInt("totalPlays", 0),
                totalMinutes = o.optInt("totalMinutes", 0)
            )
        }.getOrDefault(UserProfile())
    }

    private fun loadAuthSession(): AuthAccountSession? {
        val raw = prefs.getString(KEY_AUTH_SESSION, null) ?: return null
        return runCatching {
            val o = JSONObject(raw)
            val tok = o.optString("token").takeIf { it.isNotBlank() } ?: return@runCatching null
            AuthAccountSession(
                token = tok,
                refreshToken = o.optString("refreshToken", ""),
                expiresAtMs = o.optLong("expiresAtMs", 0L),
                userId = o.optString("userId"),
                username = o.optString("username"),
                displayName = o.optString("displayName"),
                bio = o.optString("bio").takeIf { it.isNotBlank() && it != "null" },
                avatarColor = o.optString("avatarColor", "#7c5cff"),
                avatarUrl = o.optString("avatarUrl").takeIf { it.isNotBlank() && it != "null" },
                likedCount = o.optInt("likedCount", 0),
                playlistsCount = o.optInt("playlistsCount", 0),
                followersCount = o.optInt("followersCount", 0),
                followingCount = o.optInt("followingCount", 0)
            )
        }.getOrNull()
    }

    data class SavedMobilePlayback(
        val queue: List<Track>,
        val currentIndex: Int,
        val positionMs: Long,
        val updatedAtMs: Long
    )

    fun savePlaybackState(queue: List<Track>, currentIndex: Int, positionMs: Long, updatedAtMs: Long = System.currentTimeMillis()) {
        if (queue.isEmpty() || currentIndex !in queue.indices) return
        val start = (currentIndex - 15).coerceAtLeast(0)
        val end = (start + 40).coerceAtMost(queue.size)
        val sliced = queue.subList(start, end)
        val adjIdx = currentIndex - start
        val arr = JSONArray()
        sliced.forEach { arr.put(trackToJson(it)) }
        val root = JSONObject()
            .put("queue", arr)
            .put("currentIndex", adjIdx)
            .put("positionMs", positionMs.coerceAtLeast(0L))
            .put("updatedAtMs", updatedAtMs)
        prefs.edit().putString(KEY_PLAYBACK_STATE, root.toString()).apply()
    }

    fun loadPlaybackState(): SavedMobilePlayback? {
        val raw = prefs.getString(KEY_PLAYBACK_STATE, null) ?: return null
        return runCatching {
            val o = JSONObject(raw)
            val arr = o.optJSONArray("queue") ?: return@runCatching null
            val q = mutableListOf<Track>()
            for (i in 0 until arr.length()) {
                arr.optJSONObject(i)?.let { jsonToTrack(it) }?.let { q.add(it) }
            }
            if (q.isEmpty()) return@runCatching null
            val idx = o.optInt("currentIndex", 0).coerceIn(0, q.lastIndex)
            SavedMobilePlayback(
                queue = q,
                currentIndex = idx,
                positionMs = o.optLong("positionMs", 0L).coerceAtLeast(0L),
                updatedAtMs = o.optLong("updatedAtMs", 0L)
            )
        }.getOrNull()
    }

    companion object {
        private const val KEY_LIKES = "likes"
        private const val KEY_RECENTS = "recents"
        private const val KEY_PLAYLISTS = "playlists"
        private const val KEY_SEARCH_HISTORY = "search_history"
        private const val KEY_SETTINGS = "audio_settings"
        private const val KEY_PROFILE = "user_profile"
        private const val KEY_ARTIST_COUNTS = "artist_counts"
        private const val KEY_AUTH_SESSION = "auth_session"
        private const val KEY_ONBOARDING_DONE = "onboarding_done"
        private const val KEY_PLAYBACK_STATE = "last_playback_state"
    }
}
