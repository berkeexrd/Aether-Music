package com.aether.music.mobile.data

import com.aether.music.mobile.BuildConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONArray
import org.json.JSONObject
import java.net.URLEncoder
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

class SupabaseClient(private val http: OkHttpClient) {

    private val baseUrl: String = BuildConfig.SUPABASE_URL.trim().trimEnd('/')
    private val apiKey: String = BuildConfig.SUPABASE_KEY.trim()
    private val refreshLock = Mutex()

    val isEnabled: Boolean
        get() = baseUrl.isNotBlank() && apiKey.isNotBlank()

    suspend fun ensureFreshSession(
        session: AuthAccountSession,
        onRefreshed: (AuthAccountSession) -> Unit
    ): AuthAccountSession = refreshLock.withLock {
        val now = System.currentTimeMillis()
        if (session.expiresAtMs == 0L || now < session.expiresAtMs - 60_000L || session.refreshToken.isBlank()) {
            return@withLock session
        }
        val refreshed = runCatching { refreshSession(session.refreshToken, session) }.getOrNull()
        if (refreshed != null) {
            onRefreshed(refreshed)
            refreshed
        } else {
            session
        }
    }

    suspend fun signIn(usernameOrEmail: String, password: String): AuthAccountSession = withContext(Dispatchers.IO) {
        val raw = usernameOrEmail.trim()
        val email = if (raw.contains("@") && !raw.startsWith("@")) {
            raw.lowercase()
        } else {
            val clean = raw.removePrefix("@").lowercase()
            val rpcEmail = runCatching {
                postRpc("resolve_login_email", JSONObject().put("p_identifier", raw), token = null)
                    .trim()
                    .trim('"')
                    .takeIf { it.isNotBlank() && it != "null" && it.contains("@") }
            }.getOrNull()
            rpcEmail ?: runCatching {
                val rows = restGetArray(
                    "/rest/v1/profiles?username=eq.${enc(clean)}&select=login_email&limit=1",
                    token = null
                )
                rows.optJSONObject(0)?.optString("login_email")?.takeIf { it.isNotBlank() && it != "null" }
            }.getOrNull() ?: "$clean@users.aether.app"
        }

        val authObj = postAuth(
            "/auth/v1/token?grant_type=password",
            JSONObject().put("email", email).put("password", password)
        )
        buildSessionFromAuth(authObj)
    }

    suspend fun signUp(
        username: String,
        password: String,
        displayName: String,
        email: String?
    ): SignUpOutcome = withContext(Dispatchers.IO) {
        val cleanUser = username.trim().removePrefix("@").lowercase()
        require(cleanUser.length >= 2) { "Kullanıcı adı en az 2 karakter olmalı" }

        val avail = postRpc(
            "is_username_available",
            JSONObject().put("p_username", cleanUser),
            token = null
        )
        if (avail == "false") {
            throw IllegalStateException("@$cleanUser kullanıcı adı zaten alınmış")
        }

        val cleanEmail = email?.trim()?.lowercase()?.takeIf { it.isNotBlank() } ?: "$cleanUser@users.aether.app"
        val cleanDisplay = displayName.trim().ifEmpty { cleanUser }
        val payload = JSONObject()
            .put("email", cleanEmail)
            .put("password", password)
            .put(
                "data",
                JSONObject()
                    .put("username", cleanUser)
                    .put("display_name", cleanDisplay)
                    .put("avatar_color", "#7c5cff")
            )
        val resp = postAuth("/auth/v1/signup", payload)
        val accessToken = resp.optString("access_token")
        if (accessToken.isBlank()) {
            return@withContext SignUpOutcome(
                session = null,
                confirmationRequired = true,
                infoMessage = cleanEmail
            )
        }
        val session = buildSessionFromAuth(resp)
        SignUpOutcome(session = session, confirmationRequired = false)
    }

    private suspend fun refreshSession(refreshToken: String, prev: AuthAccountSession): AuthAccountSession =
        withContext(Dispatchers.IO) {
            val resp = postAuth(
                "/auth/v1/token?grant_type=refresh_token",
                JSONObject().put("refresh_token", refreshToken)
            )
            buildSessionFromAuth(resp, prev)
        }

    private fun buildSessionFromAuth(authObj: JSONObject, fallback: AuthAccountSession? = null): AuthAccountSession {
        val token = authObj.optString("access_token")
        val refresh = authObj.optString("refresh_token").ifBlank { fallback?.refreshToken.orEmpty() }
        val expiresIn = authObj.optLong("expires_in", 3600L)
        val expiresAt = System.currentTimeMillis() + expiresIn * 1000L
        val userObj = authObj.optJSONObject("user")
        val uid = userObj?.optString("id")?.takeIf { it.isNotBlank() } ?: fallback?.userId.orEmpty()
        val meta = userObj?.optJSONObject("user_metadata")

        val prof = runCatching {
            restGetArray("/rest/v1/profiles?id=eq.${enc(uid)}&select=*&limit=1", token).optJSONObject(0)
        }.getOrNull()

        val username = prof?.optString("username")?.takeIf { it.isNotBlank() }
            ?: meta?.optString("username")?.takeIf { it.isNotBlank() }
            ?: fallback?.username.orEmpty()
        val displayName = prof?.optString("display_name")?.takeIf { it.isNotBlank() }
            ?: meta?.optString("display_name")?.takeIf { it.isNotBlank() }
            ?: fallback?.displayName.orEmpty().ifBlank { username }
        val bio = prof?.optString("bio")?.takeIf { it.isNotBlank() && it != "null" } ?: fallback?.bio
        val avatarColor = prof?.optString("avatar_color")?.takeIf { it.isNotBlank() } ?: "#7c5cff"
        val avatarUrl = prof?.optString("avatar_url")?.takeIf { it.isNotBlank() && it != "null" } ?: fallback?.avatarUrl

        val counts = fetchSocialCounts(token, uid)
        return AuthAccountSession(
            token = token,
            refreshToken = refresh,
            expiresAtMs = expiresAt,
            userId = uid,
            username = username,
            displayName = displayName,
            bio = bio,
            avatarColor = avatarColor,
            avatarUrl = avatarUrl,
            likedCount = counts.liked,
            playlistsCount = counts.playlists,
            followersCount = counts.followers,
            followingCount = counts.following
        )
    }

    suspend fun fetchMe(session: AuthAccountSession): AuthAccountSession = withContext(Dispatchers.IO) {
        val rows = restGetArray("/rest/v1/profiles?id=eq.${enc(session.userId)}&select=*&limit=1", session.token)
        val prof = rows.optJSONObject(0) ?: return@withContext session
        val counts = fetchSocialCounts(session.token, session.userId)
        session.copy(
            username = prof.optString("username").ifBlank { session.username },
            displayName = prof.optString("display_name").ifBlank { session.displayName },
            bio = prof.optString("bio").takeIf { it.isNotBlank() && it != "null" },
            avatarColor = prof.optString("avatar_color").ifBlank { session.avatarColor },
            avatarUrl = prof.optString("avatar_url").takeIf { it.isNotBlank() && it != "null" },
            likedCount = counts.liked,
            playlistsCount = counts.playlists,
            followersCount = counts.followers,
            followingCount = counts.following
        )
    }

    private data class SocialCounts(val liked: Int, val playlists: Int, val followers: Int, val following: Int)

    private fun fetchSocialCounts(token: String, uid: String): SocialCounts {
        if (uid.isBlank() || token.isBlank()) return SocialCounts(0, 0, 0, 0)
        val likes = runCatching { restGetArray("/rest/v1/user_likes?user_id=eq.${enc(uid)}&select=track_id", token).length() }.getOrDefault(0)
        val pls = runCatching { restGetArray("/rest/v1/cloud_playlists?owner_id=eq.${enc(uid)}&select=id", token).length() }.getOrDefault(0)
        val followers = runCatching { restGetArray("/rest/v1/follows?following_id=eq.${enc(uid)}&select=follower_id", token).length() }.getOrDefault(0)
        val following = runCatching { restGetArray("/rest/v1/follows?follower_id=eq.${enc(uid)}&select=following_id", token).length() }.getOrDefault(0)
        return SocialCounts(likes, pls, followers, following)
    }

    suspend fun updateProfile(
        token: String,
        uid: String,
        displayName: String,
        bio: String,
        avatarUrl: String? = null
    ) = withContext(Dispatchers.IO) {
        val body = JSONObject()
            .put("display_name", displayName.trim())
            .put("bio", bio.trim())
        if (avatarUrl != null) body.put("avatar_url", avatarUrl)
        restPatch("/rest/v1/profiles?id=eq.${enc(uid)}", body, token)
    }

    suspend fun uploadAvatar(
        token: String,
        uid: String,
        bytes: ByteArray,
        mimeType: String = "image/jpeg"
    ): String = withContext(Dispatchers.IO) {
        val path = "$uid/avatar.jpg"
        val req = Request.Builder()
            .url("$baseUrl/storage/v1/object/profile-media/$path")
            .post(bytes.toRequestBody(mimeType.toMediaType()))
            .header("apikey", apiKey)
            .header("Authorization", "Bearer $token")
            .header("x-upsert", "true")
            .build()
        http.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw IllegalStateException("Avatar upload HTTP ${resp.code}: ${resp.body?.string().orEmpty()}")
            }
        }
        val publicUrl = "$baseUrl/storage/v1/object/public/profile-media/$path?v=${System.currentTimeMillis()}"
        restPatch(
            "/rest/v1/profiles?id=eq.${enc(uid)}",
            JSONObject().put("avatar_url", publicUrl),
            token
        )
        publicUrl
    }

    // ------------------------------------------------------------------ Social

    suspend fun fetchFriends(token: String, uid: String): List<FriendActivity> = withContext(Dispatchers.IO) {
        val follows = restGetArray("/rest/v1/follows?follower_id=eq.${enc(uid)}&select=following_id", token)
        val ids = (0 until follows.length()).mapNotNull { follows.optJSONObject(it)?.optString("following_id")?.takeIf(String::isNotBlank) }
        if (ids.isEmpty()) return@withContext emptyList()
        val inClause = ids.joinToString(",")
        val profiles = restGetArray("/rest/v1/profiles?id=in.($inClause)&select=*", token)
        val recents = restGetArray("/rest/v1/user_recent?user_id=in.($inClause)&order=played_at.desc&select=user_id,track", token)
        val latestTrack = mutableMapOf<String, JSONObject>()
        for (i in 0 until recents.length()) {
            val row = recents.optJSONObject(i) ?: continue
            val u = row.optString("user_id")
            if (!latestTrack.containsKey(u)) {
                row.optJSONObject("track")?.let { latestTrack[u] = it }
            }
        }
        (0 until profiles.length()).mapNotNull { i ->
            val p = profiles.optJSONObject(i) ?: return@mapNotNull null
            val id = p.optString("id")
            val tr = latestTrack[id]
            FriendActivity(
                id = id,
                username = p.optString("username"),
                displayName = p.optString("display_name"),
                avatarColor = p.optString("avatar_color", "#7c5cff"),
                avatarUrl = p.optString("avatar_url").takeIf { it.isNotBlank() && it != "null" },
                lastTrackTitle = tr?.optString("title")?.takeIf { it.isNotBlank() },
                lastTrackArtist = tr?.optString("artist")?.takeIf { it.isNotBlank() },
                lastVideoId = tr?.optString("videoId")?.takeIf { it.isNotBlank() },
                isFollowing = true
            )
        }
    }

    suspend fun searchUsers(token: String, uid: String, query: String): List<FriendActivity> = withContext(Dispatchers.IO) {
        val q = query.trim().removePrefix("@")
        if (q.isEmpty()) return@withContext emptyList()
        val pattern = enc("*$q*")
        val profiles = restGetArray(
            "/rest/v1/profiles?or=(username.ilike.$pattern,display_name.ilike.$pattern)&id=neq.${enc(uid)}&limit=20&select=*",
            token
        )
        val follows = restGetArray("/rest/v1/follows?follower_id=eq.${enc(uid)}&select=following_id", token)
        val followingSet = (0 until follows.length()).mapNotNull { follows.optJSONObject(it)?.optString("following_id") }.toSet()
        (0 until profiles.length()).mapNotNull { i ->
            val p = profiles.optJSONObject(i) ?: return@mapNotNull null
            val id = p.optString("id")
            FriendActivity(
                id = id,
                username = p.optString("username"),
                displayName = p.optString("display_name"),
                avatarColor = p.optString("avatar_color", "#7c5cff"),
                avatarUrl = p.optString("avatar_url").takeIf { it.isNotBlank() && it != "null" },
                isFollowing = id in followingSet
            )
        }
    }

    suspend fun setFollow(token: String, uid: String, targetId: String, follow: Boolean) = withContext(Dispatchers.IO) {
        if (follow) {
            restPost(
                "/rest/v1/follows",
                JSONObject().put("follower_id", uid).put("following_id", targetId),
                token,
                prefer = "resolution=ignore-duplicates"
            )
        } else {
            restDelete("/rest/v1/follows?follower_id=eq.${enc(uid)}&following_id=eq.${enc(targetId)}", token)
        }
    }

    // --------------------------------------------------------- Likes & Recents

    suspend fun fetchLikedTracks(token: String, uid: String): List<Track> = withContext(Dispatchers.IO) {
        val arr = restGetArray("/rest/v1/user_likes?user_id=eq.${enc(uid)}&order=liked_at.desc&select=track", token)
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.optJSONObject("track")?.let(::jsonToTrack) }
    }

    suspend fun syncLike(token: String, uid: String, track: Track, liked: Boolean) = withContext(Dispatchers.IO) {
        if (liked) {
            restPost(
                "/rest/v1/user_likes?on_conflict=user_id,track_id",
                JSONObject()
                    .put("user_id", uid)
                    .put("track_id", track.id)
                    .put("track", trackToJson(track)),
                token,
                prefer = "resolution=merge-duplicates"
            )
        } else {
            restDelete("/rest/v1/user_likes?user_id=eq.${enc(uid)}&track_id=eq.${enc(track.id)}", token)
        }
    }

    data class CloudResumeState(
        val track: Track,
        val positionSec: Double,
        val updatedAtMs: Long
    )

    suspend fun fetchRecentTracks(token: String, uid: String): List<Track> = withContext(Dispatchers.IO) {
        val arr = restGetArray("/rest/v1/user_recent?user_id=eq.${enc(uid)}&order=played_at.desc&limit=25&select=track", token)
        (0 until arr.length()).mapNotNull { arr.optJSONObject(it)?.optJSONObject("track")?.let(::jsonToTrack) }
    }

    suspend fun fetchLatestResumeState(token: String, uid: String): CloudResumeState? = withContext(Dispatchers.IO) {
        val arr = restGetArray("/rest/v1/user_recent?user_id=eq.${enc(uid)}&order=played_at.desc&limit=1&select=track", token)
        val raw = arr.optJSONObject(0)?.optJSONObject("track") ?: return@withContext null
        val track = jsonToTrack(raw) ?: return@withContext null
        val pos = raw.optDouble("lastPosition", 0.0).takeIf { it.isFinite() && it >= 0.0 } ?: 0.0
        val upd = raw.optLong("lastUpdatedMs", 0L)
        CloudResumeState(track = track, positionSec = pos, updatedAtMs = upd)
    }

    suspend fun savePlaybackPosition(token: String, uid: String, track: Track, positionSec: Double) = withContext(Dispatchers.IO) {
        val obj = trackToJson(track)
            .put("lastPosition", positionSec.coerceAtLeast(0.0))
            .put("lastUpdatedMs", System.currentTimeMillis())
        restPost(
            "/rest/v1/user_recent?on_conflict=user_id,track_id",
            JSONObject()
                .put("user_id", uid)
                .put("track_id", track.id)
                .put("track", obj)
                .put("played_at", isoNow()),
            token,
            prefer = "resolution=merge-duplicates"
        )
    }

    suspend fun recordRecentPlay(token: String, uid: String, track: Track) = withContext(Dispatchers.IO) {
        restPost(
            "/rest/v1/user_recent?on_conflict=user_id,track_id",
            JSONObject()
                .put("user_id", uid)
                .put("track_id", track.id)
                .put("track", trackToJson(track))
                .put("played_at", isoNow()),
            token,
            prefer = "resolution=merge-duplicates"
        )
    }

    // -------------------------------------------------------------- Playlists

    suspend fun fetchPlaylists(token: String, uid: String): List<PlaylistModel> = withContext(Dispatchers.IO) {
        val ownedRows = runCatching {
            restGetArray(
                "/rest/v1/cloud_playlists?owner_id=eq.${enc(uid)}&select=id,owner_id,name,description,is_public,invite_code,created_at,updated_at&order=updated_at.desc",
                token
            )
        }.getOrNull() ?: JSONArray()

        val collabRoles = mutableMapOf<String, String>()
        runCatching {
            val cArr = restGetArray(
                "/rest/v1/cloud_playlist_collaborators?user_id=eq.${enc(uid)}&select=playlist_id,role",
                token
            )
            for (i in 0 until cArr.length()) {
                val item = cArr.optJSONObject(i) ?: continue
                val pid = item.optString("playlist_id")
                if (pid.isNotBlank()) {
                    collabRoles[pid] = item.optString("role", "viewer").ifBlank { "viewer" }
                }
            }
        }

        val allRows = mutableListOf<JSONObject>()
        val seenIds = mutableSetOf<String>()
        for (i in 0 until ownedRows.length()) {
            val row = ownedRows.optJSONObject(i) ?: continue
            val pid = row.optString("id")
            if (pid.isNotBlank() && seenIds.add(pid)) {
                allRows.add(row)
            }
        }

        val extraIds = collabRoles.keys.filterNot { it in seenIds }
        if (extraIds.isNotEmpty()) {
            runCatching {
                val sharedRows = restGetArray(
                    "/rest/v1/cloud_playlists?id=in.(${extraIds.joinToString(",")})&select=id,owner_id,name,description,is_public,invite_code,created_at,updated_at&order=updated_at.desc",
                    token
                )
                for (i in 0 until sharedRows.length()) {
                    val row = sharedRows.optJSONObject(i) ?: continue
                    val pid = row.optString("id")
                    if (pid.isNotBlank() && seenIds.add(pid)) {
                        allRows.add(row)
                    }
                }
            }
        }

        val out = mutableListOf<PlaylistModel>()
        for (row in allRows) {
            val pid = row.optString("id")
            val ownerId = row.optString("owner_id")
            val isMine = ownerId == uid
            val collabs = runCatching { fetchCollaborators(token, pid) }.getOrDefault(emptyList())
            val role = if (isMine) "owner" else (collabRoles[pid] ?: collabs.find { it.userId == uid }?.role ?: "viewer")

            val tracks = runCatching {
                val trArr = restGetArray(
                    "/rest/v1/cloud_playlist_tracks?playlist_id=eq.${enc(pid)}&order=position.asc&select=track",
                    token
                )
                (0 until trArr.length()).mapNotNull { j ->
                    trArr.optJSONObject(j)?.optJSONObject("track")?.let(::jsonToTrack)
                }.distinctBy { it.id }
            }.getOrDefault(emptyList())

            val ownerName = runCatching {
                restGetArray("/rest/v1/profiles?id=eq.${enc(ownerId)}&select=display_name&limit=1", token)
                    .optJSONObject(0)?.optString("display_name")?.takeIf { it.isNotBlank() && it != "null" }
            }.getOrNull()

            out.add(
                PlaylistModel(
                    id = pid,
                    name = row.optString("name", "Playlist").ifBlank { "Playlist" },
                    description = row.optString("description").takeIf { it.isNotBlank() && it != "null" },
                    tracks = tracks,
                    ownerId = ownerId,
                    ownerName = ownerName,
                    isPublic = row.optBoolean("is_public", true),
                    inviteCode = row.optString("invite_code").takeIf { it.isNotBlank() && it != "null" },
                    role = role,
                    collaborators = collabs
                )
            )
        }
        out
    }

    suspend fun createPlaylist(token: String, uid: String, name: String, description: String? = null): PlaylistModel =
        withContext(Dispatchers.IO) {
            val code = makeInviteCode()
            val arr = restPostArray(
                "/rest/v1/cloud_playlists",
                JSONObject()
                    .put("owner_id", uid)
                    .put("name", name.trim())
                    .put("description", description ?: JSONObject.NULL)
                    .put("is_public", true)
                    .put("invite_code", code),
                token
            )
            val row = arr.optJSONObject(0) ?: throw IllegalStateException("Playlist creation failed")
            PlaylistModel(
                id = row.optString("id"),
                name = row.optString("name"),
                description = row.optString("description").takeIf { it.isNotBlank() && it != "null" },
                tracks = emptyList(),
                ownerId = uid,
                isPublic = row.optBoolean("is_public", true),
                inviteCode = row.optString("invite_code").ifBlank { code },
                role = "owner"
            )
        }

    suspend fun deletePlaylist(token: String, id: String) = withContext(Dispatchers.IO) {
        restDelete("/rest/v1/cloud_playlists?id=eq.${enc(id)}", token)
    }

    suspend fun addTracksToPlaylist(token: String, playlistId: String, tracks: List<Track>) =
        withContext(Dispatchers.IO) {
            if (tracks.isEmpty()) return@withContext
            val existing = restGetArray(
                "/rest/v1/cloud_playlist_tracks?playlist_id=eq.${enc(playlistId)}&order=position.desc&limit=1&select=position",
                token
            )
            var nextPos = (existing.optJSONObject(0)?.optInt("position", -1) ?: -1) + 1
            val payload = JSONArray()
            tracks.forEach { t ->
                payload.put(
                    JSONObject()
                        .put("playlist_id", playlistId)
                        .put("track_id", t.id)
                        .put("track", trackToJson(t))
                        .put("position", nextPos++)
                )
            }
            restPost(
                "/rest/v1/cloud_playlist_tracks?on_conflict=playlist_id,track_id",
                payload,
                token,
                prefer = "resolution=ignore-duplicates"
            )
            restPatch(
                "/rest/v1/cloud_playlists?id=eq.${enc(playlistId)}",
                JSONObject().put("updated_at", isoNow()),
                token
            )
        }

    suspend fun removeTrackFromPlaylist(token: String, playlistId: String, trackId: String) =
        withContext(Dispatchers.IO) {
            restDelete(
                "/rest/v1/cloud_playlist_tracks?playlist_id=eq.${enc(playlistId)}&track_id=eq.${enc(trackId)}",
                token
            )
        }

    suspend fun setPlaylistVisibility(token: String, playlistId: String, isPublic: Boolean) =
        withContext(Dispatchers.IO) {
            restPatch(
                "/rest/v1/cloud_playlists?id=eq.${enc(playlistId)}",
                JSONObject().put("is_public", isPublic).put("updated_at", isoNow()),
                token
            )
        }

    suspend fun regenerateInviteCode(token: String, playlistId: String): String = withContext(Dispatchers.IO) {
        val code = makeInviteCode()
        restPatch(
            "/rest/v1/cloud_playlists?id=eq.${enc(playlistId)}",
            JSONObject().put("invite_code", code),
            token
        )
        code
    }

    suspend fun joinPlaylistByCode(token: String, code: String): String = withContext(Dispatchers.IO) {
        val raw = postRpc("join_cloud_playlist_by_code", JSONObject().put("p_code", code.trim()), token)
        raw.trim().trim('"')
    }

    suspend fun inviteCollaborator(
        token: String,
        playlistId: String,
        username: String,
        role: String
    ): List<PlaylistCollaborator> = withContext(Dispatchers.IO) {
        val clean = username.trim().removePrefix("@").lowercase()
        val found = restGetArray("/rest/v1/profiles?username=ilike.${enc(clean)}&select=id&limit=1", token)
        val targetId = found.optJSONObject(0)?.optString("id")?.takeIf { it.isNotBlank() }
            ?: throw IllegalStateException("@$clean kullanıcısı bulunamadı")
        restPost(
            "/rest/v1/cloud_playlist_collaborators?on_conflict=playlist_id,user_id",
            JSONObject()
                .put("playlist_id", playlistId)
                .put("user_id", targetId)
                .put("role", role),
            token,
            prefer = "resolution=merge-duplicates"
        )
        fetchCollaborators(token, playlistId)
    }

    suspend fun removeCollaborator(
        token: String,
        playlistId: String,
        targetUserId: String
    ): List<PlaylistCollaborator> = withContext(Dispatchers.IO) {
        restDelete(
            "/rest/v1/cloud_playlist_collaborators?playlist_id=eq.${enc(playlistId)}&user_id=eq.${enc(targetUserId)}",
            token
        )
        fetchCollaborators(token, playlistId)
    }

    private fun fetchCollaborators(token: String, playlistId: String): List<PlaylistCollaborator> {
        val rows = restGetArray(
            "/rest/v1/cloud_playlist_collaborators?playlist_id=eq.${enc(playlistId)}&select=user_id,role",
            token
        )
        if (rows.length() == 0) return emptyList()
        val ids = (0 until rows.length()).mapNotNull { rows.optJSONObject(it)?.optString("user_id")?.takeIf(String::isNotBlank) }
        if (ids.isEmpty()) return emptyList()
        val profs = restGetArray("/rest/v1/profiles?id=in.(${ids.joinToString(",")})&select=id,username,display_name,avatar_color,avatar_url", token)
        val pMap = mutableMapOf<String, JSONObject>()
        for (i in 0 until profs.length()) {
            profs.optJSONObject(i)?.let { pMap[it.optString("id")] = it }
        }
        return (0 until rows.length()).mapNotNull { i ->
            val r = rows.optJSONObject(i) ?: return@mapNotNull null
            val uid = r.optString("user_id")
            val p = pMap[uid]
            PlaylistCollaborator(
                userId = uid,
                username = p?.optString("username").orEmpty(),
                displayName = p?.optString("display_name").orEmpty().ifBlank { "User" },
                avatarColor = p?.optString("avatar_color", "#7c5cff") ?: "#7c5cff",
                avatarUrl = p?.optString("avatar_url")?.takeIf { it.isNotBlank() && it != "null" },
                role = r.optString("role", "viewer")
            )
        }
    }

    // ------------------------------------------------------------- HTTP Helpers

    private fun postAuth(path: String, body: JSONObject): JSONObject {
        val req = Request.Builder()
            .url("$baseUrl$path")
            .post(body.toString().toRequestBody(JSON_MEDIA))
            .header("apikey", apiKey)
            .header("Content-Type", "application/json")
            .build()
        http.newCall(req).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                val obj = runCatching { JSONObject(text) }.getOrNull()
                val msg = obj?.optString("msg")?.takeIf(String::isNotBlank)
                    ?: obj?.optString("error_description")?.takeIf(String::isNotBlank)
                    ?: obj?.optString("message")?.takeIf(String::isNotBlank)
                    ?: "Auth HTTP ${resp.code}"
                throw IllegalStateException(msg)
            }
            return JSONObject(text)
        }
    }

    private fun postRpc(fnName: String, body: JSONObject, token: String?): String {
        val b = Request.Builder()
            .url("$baseUrl/rest/v1/rpc/$fnName")
            .post(body.toString().toRequestBody(JSON_MEDIA))
            .header("apikey", apiKey)
            .header("Content-Type", "application/json")
        if (!token.isNullOrBlank()) b.header("Authorization", "Bearer $token")
        http.newCall(b.build()).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                val msg = runCatching { JSONObject(text).optString("message") }.getOrNull()
                throw IllegalStateException(msg?.takeIf(String::isNotBlank) ?: "RPC $fnName HTTP ${resp.code}")
            }
            return text
        }
    }

    private fun restGetArray(path: String, token: String?): JSONArray {
        val b = Request.Builder()
            .url("$baseUrl$path")
            .header("apikey", apiKey)
            .header("Accept", "application/json")
        if (!token.isNullOrBlank()) b.header("Authorization", "Bearer $token")
        http.newCall(b.build()).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                val msg = runCatching { JSONObject(text).optString("message") }.getOrNull()
                throw IllegalStateException(msg?.takeIf(String::isNotBlank) ?: "REST GET HTTP ${resp.code}")
            }
            return JSONArray(text)
        }
    }

    private fun restPost(path: String, body: Any, token: String, prefer: String = "return=minimal"): String {
        val b = Request.Builder()
            .url("$baseUrl$path")
            .post(body.toString().toRequestBody(JSON_MEDIA))
            .header("apikey", apiKey)
            .header("Authorization", "Bearer $token")
            .header("Content-Type", "application/json")
            .header("Prefer", prefer)
        http.newCall(b.build()).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                val msg = runCatching { JSONObject(text).optString("message") }.getOrNull()
                throw IllegalStateException(msg?.takeIf(String::isNotBlank) ?: "REST POST HTTP ${resp.code}")
            }
            return text
        }
    }

    private fun restPostArray(path: String, body: JSONObject, token: String): JSONArray =
        JSONArray(restPost(path, body, token, prefer = "return=representation"))

    private fun restPatch(path: String, body: JSONObject, token: String) {
        val req = Request.Builder()
            .url("$baseUrl$path")
            .patch(body.toString().toRequestBody(JSON_MEDIA))
            .header("apikey", apiKey)
            .header("Authorization", "Bearer $token")
            .header("Content-Type", "application/json")
            .build()
        http.newCall(req).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                val msg = runCatching { JSONObject(text).optString("message") }.getOrNull()
                throw IllegalStateException(msg?.takeIf(String::isNotBlank) ?: "REST PATCH HTTP ${resp.code}")
            }
        }
    }

    private fun restDelete(path: String, token: String) {
        val req = Request.Builder()
            .url("$baseUrl$path")
            .delete()
            .header("apikey", apiKey)
            .header("Authorization", "Bearer $token")
            .build()
        http.newCall(req).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                val msg = runCatching { JSONObject(text).optString("message") }.getOrNull()
                throw IllegalStateException(msg?.takeIf(String::isNotBlank) ?: "REST DELETE HTTP ${resp.code}")
            }
        }
    }

    private fun trackToJson(t: Track): JSONObject = JSONObject()
        .put("id", t.id)
        .put("title", t.title)
        .put("artist", t.artist)
        .put("album", t.album ?: "YouTube Music")
        .put("duration", t.durationSec)
        .put("artworkUrl", t.artworkUrl)
        .put("source", "youtube")
        .put("artistId", t.artistId)
        .put("albumId", t.albumId)

    private fun jsonToTrack(o: JSONObject): Track? {
        val rawId = o.optString("id").takeIf { it.isNotBlank() && it != "null" }
            ?: o.optString("videoId").takeIf { it.isNotBlank() && it != "null" }
            ?: return null
        val vid = rawId.removePrefix("youtube:").takeIf { it.isNotBlank() } ?: return null
        val dur = o.optDouble("duration", 0.0).takeIf { it.isFinite() && it >= 0.0 } ?: 0.0
        val artwork = o.optString("artworkUrl").takeIf { it.isNotBlank() && it != "null" }
            ?: o.optString("artwork_url").takeIf { it.isNotBlank() && it != "null" }
        val albumId = o.optString("albumId").takeIf { it.isNotBlank() && it != "null" }
            ?: o.optString("album_id").takeIf { it.isNotBlank() && it != "null" }
        val artistId = o.optString("artistId").takeIf { it.isNotBlank() && it != "null" }
            ?: o.optString("artist_id").takeIf { it.isNotBlank() && it != "null" }
        return Track(
            id = if (rawId.startsWith("youtube:")) rawId else "youtube:$vid",
            videoId = vid,
            title = o.optString("title", "Untitled").ifBlank { "Untitled" },
            artist = o.optString("artist", "Artist").ifBlank { "Artist" },
            album = o.optString("album").takeIf { it.isNotBlank() && it != "null" },
            albumId = albumId,
            artistId = artistId,
            durationSec = dur,
            artworkUrl = artwork
        )
    }

    private fun makeInviteCode(): String {
        val chars = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
        val sb = StringBuilder("PL-")
        repeat(6) { sb.append(chars.random()) }
        return sb.toString()
    }

    private fun isoNow(): String {
        val fmt = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'", Locale.US)
        fmt.timeZone = TimeZone.getTimeZone("UTC")
        return fmt.format(Date())
    }

    private fun enc(v: String): String = URLEncoder.encode(v, "UTF-8")

    companion object {
        private val JSON_MEDIA = "application/json; charset=utf-8".toMediaType()
    }
}
