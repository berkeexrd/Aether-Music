package com.aether.music.mobile.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONArray
import org.json.JSONObject
import java.net.URLEncoder
import java.util.concurrent.TimeUnit

class BackendClient(private val baseHttp: OkHttpClient) {

    private val fastProbeClient: OkHttpClient = baseHttp.newBuilder()
        .connectTimeout(1100, TimeUnit.MILLISECONDS)
        .readTimeout(1500, TimeUnit.MILLISECONDS)
        .build()

    @Volatile
    private var lastHealthyAtMs: Long = 0L

    @Volatile
    private var lastHealthyUrl: String? = null

    @Volatile
    private var lastFailedAtMs: Long = 0L

    @Volatile
    private var lastFailedUrl: String? = null

    suspend fun isReachable(baseUrl: String, forceProbe: Boolean = false): Boolean {
        val clean = normalizeUrl(baseUrl)
        if (clean.isBlank()) return false
        val now = System.currentTimeMillis()
        if (!forceProbe) {
            if (clean == lastHealthyUrl && now - lastHealthyAtMs < 25_000L) return true
            if (clean == lastFailedUrl && now - lastFailedAtMs < 25_000L) return false
        }
        return withContext(Dispatchers.IO) {
            runCatching {
                val req = Request.Builder().url("$clean/health").build()
                fastProbeClient.newCall(req).execute().use { resp ->
                    val ok = resp.isSuccessful
                    val ts = System.currentTimeMillis()
                    if (ok) {
                        lastHealthyAtMs = ts
                        lastHealthyUrl = clean
                        lastFailedUrl = null
                    } else {
                        lastFailedAtMs = ts
                        lastFailedUrl = clean
                    }
                    ok
                }
            }.getOrElse {
                lastFailedAtMs = System.currentTimeMillis()
                lastFailedUrl = clean
                false
            }
        }
    }

    private suspend fun getJson(baseUrl: String, path: String): JSONObject = withContext(Dispatchers.IO) {
        val req = Request.Builder()
            .url("${normalizeUrl(baseUrl)}$path")
            .header("Accept", "application/json")
            .build()
        baseHttp.newCall(req).execute().use { resp ->
            val body = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) throw IllegalStateException("Backend $path HTTP ${resp.code}")
            JSONObject(body)
        }
    }

    suspend fun getHome(baseUrl: String): HomeFeed {
        val o = getJson(baseUrl, "/home")
        return HomeFeed(
            quickPicks = parseSongs(o.optJSONArray("quickPicks")),
            trending = parseAlbums(o.optJSONArray("trending")),
            newReleases = parseAlbums(o.optJSONArray("newReleases")),
            popular = parseAlbums(o.optJSONArray("popular")),
            recommended = parseAlbums(o.optJSONArray("recommended")),
            sourceLabel = "PC Backend"
        )
    }

    suspend fun searchAll(baseUrl: String, query: String): SearchResults {
        val enc = URLEncoder.encode(query, "UTF-8")
        val o = getJson(baseUrl, "/search/all?q=$enc&limit=24")
        return SearchResults(
            query = query,
            tracks = parseSongs(o.optJSONArray("tracks")),
            albums = parseAlbums(o.optJSONArray("albums")),
            artists = parseArtists(o.optJSONArray("artists"))
        )
    }

    suspend fun getAlbumDetail(baseUrl: String, browseId: String): AlbumDetail {
        val enc = URLEncoder.encode(browseId, "UTF-8")
        val o = getJson(baseUrl, "/album/$enc")
        return AlbumDetail(
            album = parseAlbum(o.optJSONObject("album")) ?: AlbumItem(browseId, "Album", "Artist"),
            tracks = parseSongs(o.optJSONArray("tracks"))
        )
    }

    suspend fun getArtistDetail(baseUrl: String, artistId: String): ArtistDetail {
        val enc = URLEncoder.encode(artistId, "UTF-8")
        val o = getJson(baseUrl, "/artist/$enc")
        val aObj = o.optJSONObject("artist")
        return ArtistDetail(
            artist = ArtistItem(
                id = aObj?.optString("id") ?: artistId,
                name = aObj?.optString("name") ?: "Artist",
                artworkUrl = aObj?.optString("artworkUrl")?.takeIf { it.isNotBlank() && it != "null" }
            ),
            tracks = parseSongs(o.optJSONArray("tracks")),
            albums = parseAlbums(o.optJSONArray("albums")),
            bio = o.optString("bio").takeIf { it.isNotBlank() && it != "null" }
        )
    }

    suspend fun getRadioTracks(baseUrl: String, videoId: String): List<Track> {
        val enc = URLEncoder.encode(videoId, "UTF-8")
        val o = getJson(baseUrl, "/radio/$enc?limit=25")
        return parseSongs(o.optJSONArray("tracks"))
    }

    fun audioProxyUrl(baseUrl: String, videoId: String, quality: AudioQuality): ResolvedStream {
        val clean = normalizeUrl(baseUrl)
        val url = "$clean/audio/${URLEncoder.encode(videoId, "UTF-8")}?quality=${quality.apiValue}"
        return ResolvedStream(
            url = url,
            userAgent = "AetherMusicMobile/1.0",
            mimeType = "audio/webm",
            bitrateBps = quality.maxBitrateKbps * 1000,
            fromBackend = true
        )
    }

    suspend fun login(baseUrl: String, username: String, password: String): AuthAccountSession =
        postAuth(baseUrl, "/auth/login", JSONObject().put("username", username).put("password", password))

    suspend fun register(baseUrl: String, username: String, password: String, displayName: String): AuthAccountSession =
        postAuth(
            baseUrl,
            "/auth/register",
            JSONObject().put("username", username).put("password", password).put("displayName", displayName)
        )

    private suspend fun postAuth(baseUrl: String, path: String, body: JSONObject): AuthAccountSession =
        withContext(Dispatchers.IO) {
            val req = Request.Builder()
                .url("${normalizeUrl(baseUrl)}$path")
                .post(body.toString().toRequestBody(JSON_MEDIA))
                .header("Accept", "application/json")
                .build()
            baseHttp.newCall(req).execute().use { resp ->
                val text = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    val detail = runCatching { JSONObject(text).optString("detail") }.getOrNull()
                    throw IllegalStateException(detail?.takeIf { it.isNotBlank() } ?: "Auth error ${resp.code}")
                }
                val root = JSONObject(text)
                val token = root.optString("token")
                val u = root.getJSONObject("user")
                parseAccountUser(u, token)
            }
        }

    suspend fun fetchMe(baseUrl: String, token: String): AuthAccountSession = withContext(Dispatchers.IO) {
        val req = Request.Builder()
            .url("${normalizeUrl(baseUrl)}/auth/me")
            .header("Authorization", "Bearer $token")
            .build()
        baseHttp.newCall(req).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) throw IllegalStateException("Session expired")
            parseAccountUser(JSONObject(text), token)
        }
    }

    suspend fun fetchFriends(baseUrl: String, token: String): List<FriendActivity> =
        fetchUsersList(baseUrl, "/users/friends", token)

    suspend fun searchUsers(baseUrl: String, token: String, query: String): List<FriendActivity> =
        fetchUsersList(baseUrl, "/users/search?q=${URLEncoder.encode(query, "UTF-8")}", token)

    suspend fun setFollow(baseUrl: String, token: String, targetId: String, follow: Boolean) =
        withContext(Dispatchers.IO) {
            val builder = Request.Builder()
                .url("${normalizeUrl(baseUrl)}/users/follow/${URLEncoder.encode(targetId, "UTF-8")}")
                .header("Authorization", "Bearer $token")
            val req = if (follow) builder.post("{}".toRequestBody(JSON_MEDIA)).build() else builder.delete().build()
            baseHttp.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) throw IllegalStateException("Follow failed HTTP ${resp.code}")
            }
        }

    suspend fun importPlaylist(baseUrl: String, url: String): InnerTubeClient.ImportedRemotePlaylist =
        withContext(Dispatchers.IO) {
            val req = Request.Builder()
                .url("${normalizeUrl(baseUrl)}/playlist/import")
                .post(JSONObject().put("url", url).toString().toRequestBody(JSON_MEDIA))
                .header("Accept", "application/json")
                .build()
            baseHttp.newCall(req).execute().use { resp ->
                val text = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) throw IllegalStateException("Import failed HTTP ${resp.code}")
                val o = JSONObject(text)
                InnerTubeClient.ImportedRemotePlaylist(
                    title = o.optString("title", "Imported Playlist"),
                    description = o.optString("description").takeIf { it.isNotBlank() && it != "null" },
                    source = o.optString("source", "spotify"),
                    totalFound = o.optInt("totalFound", 0),
                    tracks = parseSongs(o.optJSONArray("tracks"))
                )
            }
        }

    data class PendingTransfer(
        val track: Track,
        val positionSec: Double,
        val playing: Boolean
    )

    suspend fun sendConnectHeartbeat(
        baseUrl: String,
        deviceId: String,
        name: String,
        track: Track?,
        positionSec: Double,
        playing: Boolean
    ): PendingTransfer? = withContext(Dispatchers.IO) {
        val trackJson = track?.let {
            JSONObject()
                .put("id", it.id)
                .put("title", it.title)
                .put("artist", it.artist)
                .put("album", it.album ?: "YouTube Music")
                .put("duration", it.durationSec)
                .put("artworkUrl", it.artworkUrl)
                .put("source", "youtube")
                .put("artistId", it.artistId)
                .put("albumId", it.albumId)
        } ?: JSONObject.NULL

        val body = JSONObject()
            .put("deviceId", deviceId)
            .put("name", name)
            .put("kind", "mobile")
            .put("track", trackJson)
            .put("position", positionSec)
            .put("playing", playing)

        val req = Request.Builder()
            .url("${normalizeUrl(baseUrl)}/connect/heartbeat")
            .post(body.toString().toRequestBody(JSON_MEDIA))
            .build()
        fastProbeClient.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) return@withContext null
            val root = JSONObject(resp.body?.string().orEmpty())
            val p = root.optJSONObject("pendingTransfer") ?: return@withContext null
            val trObj = p.optJSONObject("track") ?: return@withContext null
            val rawId = trObj.optString("id")
            val vid = rawId.removePrefix("youtube:").takeIf { it.isNotBlank() } ?: return@withContext null
            val tr = Track(
                id = if (rawId.startsWith("youtube:")) rawId else "youtube:$vid",
                videoId = vid,
                title = trObj.optString("title", "Track"),
                artist = trObj.optString("artist", "Artist"),
                album = trObj.optString("album").takeIf { it.isNotBlank() && it != "null" },
                durationSec = trObj.optDouble("duration", 0.0),
                artworkUrl = trObj.optString("artworkUrl").takeIf { it.isNotBlank() && it != "null" }
            )
            PendingTransfer(
                track = tr,
                positionSec = p.optDouble("position", 0.0),
                playing = p.optBoolean("playing", true)
            )
        }
    }

    suspend fun fetchConnectDevices(baseUrl: String): List<ConnectDeviceInfo> = withContext(Dispatchers.IO) {
        val req = Request.Builder()
            .url("${normalizeUrl(baseUrl)}/connect/devices")
            .header("Accept", "application/json")
            .build()
        fastProbeClient.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) return@withContext emptyList()
            val arr = JSONArray(resp.body?.string().orEmpty())
            (0 until arr.length()).mapNotNull { i ->
                val o = arr.optJSONObject(i) ?: return@mapNotNull null
                ConnectDeviceInfo(
                    deviceId = o.optString("deviceId"),
                    name = o.optString("name", "Aether Device"),
                    kind = o.optString("kind", "desktop"),
                    positionSec = o.optDouble("position", 0.0),
                    playing = o.optBoolean("playing", false)
                )
            }
        }
    }

    suspend fun transferToDevice(
        baseUrl: String,
        fromDeviceId: String,
        targetDeviceId: String,
        track: Track,
        positionSec: Double
    ) = withContext(Dispatchers.IO) {
        val trJson = JSONObject()
            .put("id", track.id)
            .put("title", track.title)
            .put("artist", track.artist)
            .put("album", track.album ?: "YouTube Music")
            .put("duration", track.durationSec)
            .put("artworkUrl", track.artworkUrl)
            .put("source", "youtube")
            .put("artistId", track.artistId)
            .put("albumId", track.albumId)

        val body = JSONObject()
            .put("fromDeviceId", fromDeviceId)
            .put("targetDeviceId", targetDeviceId)
            .put("track", trJson)
            .put("position", positionSec)
            .put("playing", true)

        val req = Request.Builder()
            .url("${normalizeUrl(baseUrl)}/connect/transfer")
            .post(body.toString().toRequestBody(JSON_MEDIA))
            .build()
        baseHttp.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) throw IllegalStateException("Transfer HTTP ${resp.code}")
        }
    }

    private suspend fun fetchUsersList(baseUrl: String, path: String, token: String): List<FriendActivity> =
        withContext(Dispatchers.IO) {
            val req = Request.Builder()
                .url("${normalizeUrl(baseUrl)}$path")
                .header("Authorization", "Bearer $token")
                .build()
            baseHttp.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return@withContext emptyList()
                val arr = JSONArray(resp.body?.string().orEmpty())
                (0 until arr.length()).mapNotNull { i ->
                    val o = arr.optJSONObject(i) ?: return@mapNotNull null
                    FriendActivity(
                        id = o.optString("id"),
                        username = o.optString("username"),
                        displayName = o.optString("displayName"),
                        avatarColor = o.optString("avatarColor", "#7c5cff"),
                        lastTrackTitle = o.optString("lastTrackTitle").takeIf { it.isNotBlank() && it != "null" },
                        lastTrackArtist = o.optString("lastTrackArtist").takeIf { it.isNotBlank() && it != "null" },
                        lastVideoId = o.optString("lastVideoId").takeIf { it.isNotBlank() && it != "null" },
                        isFollowing = o.optBoolean("isFollowing", false)
                    )
                }
            }
        }

    private fun parseAccountUser(u: JSONObject, token: String): AuthAccountSession = AuthAccountSession(
        token = token,
        userId = u.optString("id"),
        username = u.optString("username"),
        displayName = u.optString("displayName"),
        bio = u.optString("bio").takeIf { it.isNotBlank() && it != "null" },
        avatarColor = u.optString("avatarColor", "#7c5cff"),
        likedCount = u.optInt("likedCount", 0),
        playlistsCount = u.optInt("playlistsCount", 0),
        followersCount = u.optInt("followersCount", 0),
        followingCount = u.optInt("followingCount", 0)
    )

    private fun parseSongs(arr: JSONArray?): List<Track> {
        if (arr == null) return emptyList()
        return (0 until arr.length()).mapNotNull { i ->
            val o = arr.optJSONObject(i) ?: return@mapNotNull null
            val vid = o.optString("videoId").takeIf { it.isNotBlank() } ?: return@mapNotNull null
            Track(
                id = "youtube:$vid",
                videoId = vid,
                title = o.optString("title", "Untitled"),
                artist = o.optString("artist", "Artist"),
                album = o.optString("album").takeIf { it.isNotBlank() && it != "null" },
                albumId = o.optString("albumId").takeIf { it.isNotBlank() && it != "null" },
                artistId = o.optString("artistId").takeIf { it.isNotBlank() && it != "null" },
                durationSec = o.optDouble("duration", 0.0),
                artworkUrl = o.optString("thumbnail").takeIf { it.isNotBlank() && it != "null" }
            )
        }
    }

    private fun parseAlbums(arr: JSONArray?): List<AlbumItem> {
        if (arr == null) return emptyList()
        return (0 until arr.length()).mapNotNull { parseAlbum(arr.optJSONObject(it)) }
    }

    private fun parseAlbum(o: JSONObject?): AlbumItem? {
        if (o == null) return null
        val id = o.optString("id").takeIf { it.isNotBlank() } ?: return null
        return AlbumItem(
            id = id,
            title = o.optString("title", "Untitled"),
            artist = o.optString("artist", "YouTube Music"),
            artistId = o.optString("artistId").takeIf { it.isNotBlank() && it != "null" },
            artworkUrl = o.optString("artworkUrl").takeIf { it.isNotBlank() && it != "null" },
            year = o.optString("year").takeIf { it.isNotBlank() && it != "null" },
            trackCount = o.optInt("trackCount", 0),
            description = o.optString("description").takeIf { it.isNotBlank() && it != "null" }
        )
    }

    private fun parseArtists(arr: JSONArray?): List<ArtistItem> {
        if (arr == null) return emptyList()
        return (0 until arr.length()).mapNotNull { i ->
            val o = arr.optJSONObject(i) ?: return@mapNotNull null
            val id = o.optString("id").takeIf { it.isNotBlank() } ?: return@mapNotNull null
            ArtistItem(
                id = id,
                name = o.optString("name", "Artist"),
                artworkUrl = o.optString("artworkUrl").takeIf { it.isNotBlank() && it != "null" }
            )
        }
    }

    private fun normalizeUrl(raw: String): String = raw.trim().trimEnd('/')

    companion object {
        private val JSON_MEDIA = "application/json; charset=utf-8".toMediaType()
    }
}
