package com.aether.music.mobile.data

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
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
import java.util.concurrent.TimeUnit
import java.util.regex.Pattern

class InnerTubeClient(private val http: OkHttpClient) {

    @Volatile
    private var cachedVisitorData: String? = null
    private val visitorLock = Mutex()
    private val streamCache = mutableMapOf<String, Pair<Long, ResolvedStream>>()
    private val canvasCache = mutableMapOf<String, Pair<Long, CanvasMedia>>()

    suspend fun warmup() {
        ensureVisitorData()
    }

    private suspend fun ensureVisitorData(): String? {
        cachedVisitorData?.let { return it }
        return visitorLock.withLock {
            cachedVisitorData?.let { return@withLock it }
            withContext(Dispatchers.IO) {
                // Mint a clean 48-byte visitorData via music.youtube.com/youtubei/v1/visitor_id
                // (avoids the 450-byte HTML experiment blob that causes googlevideo 403s on VISIONOS).
                val apiVd = runCatching {
                    val payload = JSONObject().put(
                        "context",
                        JSONObject().put(
                            "client",
                            JSONObject()
                                .put("clientName", "WEB_REMIX")
                                .put("clientVersion", "1.20260707.12.00")
                                .put("hl", "tr")
                                .put("gl", "TR")
                        )
                    )
                    val req = Request.Builder()
                        .url("https://music.youtube.com/youtubei/v1/visitor_id?prettyPrint=false")
                        .post(payload.toString().toRequestBody(JSON_MEDIA))
                        .header("User-Agent", WEB_UA)
                        .header("Origin", "https://music.youtube.com")
                        .header("Referer", "https://music.youtube.com/")
                        .header("X-YouTube-Client-Name", "67")
                        .header("X-YouTube-Client-Version", "1.20260707.12.00")
                        .build()
                    http.newCall(req).execute().use { resp ->
                        if (!resp.isSuccessful) return@use null
                        val json = JSONObject(resp.body?.string().orEmpty())
                        json.optJSONObject("responseContext")
                            ?.optString("visitorData")
                            ?.takeIf { it.isNotBlank() }
                    }
                }.getOrNull()
                if (apiVd != null) {
                    cachedVisitorData = apiVd
                    return@withContext apiVd
                }
                runCatching {
                    val req = Request.Builder()
                        .url("https://music.youtube.com/")
                        .header("User-Agent", WEB_UA)
                        .header("Accept-Language", "en-US,en;q=0.9")
                        .build()
                    http.newCall(req).execute().use { resp ->
                        val body = resp.body?.string().orEmpty()
                        val m = VISITOR_RE.matcher(body)
                        if (m.find()) {
                            m.group(1)?.also { cachedVisitorData = it }
                        } else null
                    }
                }.getOrNull()
            }
        }
    }

    private suspend fun postMusic(endpoint: String, payload: JSONObject): JSONObject =
        withContext(Dispatchers.IO) {
            val visitor = ensureVisitorData()
            val clientObj = JSONObject()
                .put("clientName", "WEB_REMIX")
                .put("clientVersion", "1.20260707.12.00")
                .put("hl", "en")
                .put("gl", "TR")
            if (!visitor.isNullOrBlank()) {
                clientObj.put("visitorData", visitor)
            }
            payload.put("context", JSONObject().put("client", clientObj))

            val reqBuilder = Request.Builder()
                .url("https://music.youtube.com/youtubei/v1/$endpoint?prettyPrint=false")
                .post(payload.toString().toRequestBody(JSON_MEDIA))
                .header("Content-Type", "application/json")
                .header("User-Agent", WEB_UA)
                .header("X-YouTube-Client-Name", "67")
                .header("X-YouTube-Client-Version", "1.20260707.12.00")
                .header("Origin", "https://music.youtube.com")
                .header("Referer", "https://music.youtube.com/")
            if (!visitor.isNullOrBlank()) {
                reqBuilder.header("X-Goog-Visitor-Id", visitor)
            }
            http.newCall(reqBuilder.build()).execute().use { resp ->
                val text = resp.body?.string().orEmpty()
                if (!resp.isSuccessful) {
                    throw IllegalStateException("InnerTube $endpoint HTTP ${resp.code}")
                }
                JSONObject(text)
            }
        }

    suspend fun getHome(seedTrackIds: List<String> = emptyList()): HomeFeed = coroutineScope {
        val homeDef = async {
            runCatching { postMusic("browse", JSONObject().put("browseId", "FEmusic_home")) }.getOrNull()
        }
        val hitsDef = async {
            runCatching {
                searchSongs("turkish pop global top hits", limit = 16)
            }.getOrDefault(emptyList())
        }
        val recDef = async {
            val firstSeed = seedTrackIds.firstOrNull()
            if (firstSeed != null) {
                runCatching { getRadioTracks(firstSeed, limit = 18) }.getOrDefault(emptyList())
            } else {
                emptyList()
            }
        }

        val homeJson = homeDef.await()
        val quickPicks = mutableListOf<Track>()
        val trending = mutableListOf<AlbumItem>()
        val newReleases = mutableListOf<AlbumItem>()
        val popular = mutableListOf<AlbumItem>()
        val recommended = mutableListOf<AlbumItem>()

        if (homeJson != null) {
            val sections = extractSectionContents(homeJson)
            sections.forEachIndexed { idx, sec ->
                val carousel = sec.optJSONObject("musicCarouselShelfRenderer") ?: return@forEachIndexed
                val title = carousel.optJSONObject("header")
                    ?.optJSONObject("musicCarouselShelfBasicHeaderRenderer")
                    ?.let { readRunsText(it.optJSONObject("title")) }
                    ?.lowercase().orEmpty()
                val items = carousel.optJSONArray("contents") ?: JSONArray()
                val albumsHere = mutableListOf<AlbumItem>()
                for (i in 0 until items.length()) {
                    val entry = items.optJSONObject(i) ?: continue
                    val twoRow = entry.optJSONObject("musicTwoRowItemRenderer")
                    if (twoRow != null) {
                        parseTwoRow(twoRow)?.let { item ->
                            when (item) {
                                is TwoRowParsed.TrackItem -> if (quickPicks.size < 14) quickPicks.add(item.track)
                                is TwoRowParsed.AlbumEntry -> albumsHere.add(item.album)
                            }
                        }
                    } else {
                        entry.optJSONObject("musicResponsiveListItemRenderer")?.let(::parseResponsiveTrack)?.let {
                            if (quickPicks.size < 14) quickPicks.add(it)
                        }
                    }
                }
                when {
                    title.contains("new") || title.contains("yeni") -> newReleases.addAll(albumsHere)
                    title.contains("trend") || title.contains("chart") || idx == 0 -> trending.addAll(albumsHere)
                    idx == 1 -> recommended.addAll(albumsHere)
                    else -> popular.addAll(albumsHere)
                }
            }
        }

        val hits = hitsDef.await()
        hits.forEach { t ->
            if (quickPicks.none { it.videoId == t.videoId } && quickPicks.size < 16) {
                quickPicks.add(t)
            }
        }

        val radioSeedTracks = recDef.await()
        if (radioSeedTracks.isNotEmpty() && recommended.isEmpty()) {
            radioSeedTracks.take(6).forEach { seed ->
                recommended.add(
                    AlbumItem(
                        id = "RDAMVM${seed.videoId}",
                        title = "${seed.title} Radio",
                        artist = seed.artist,
                        artistId = seed.artistId,
                        artworkUrl = seed.artworkUrl,
                        trackCount = 25,
                        description = "Personalized station"
                    )
                )
            }
        }
        if (newReleases.isEmpty()) newReleases.addAll(trending.take(10))
        if (popular.isEmpty()) popular.addAll(trending.drop(2).ifEmpty { trending })
        if (recommended.isEmpty()) recommended.addAll(popular.take(10))

        HomeFeed(
            quickPicks = quickPicks.distinctBy { it.videoId }.take(12),
            trending = trending.distinctBy { it.id }.take(16),
            newReleases = newReleases.distinctBy { it.id }.take(16),
            popular = popular.distinctBy { it.id }.take(16),
            recommended = recommended.distinctBy { it.id }.take(16),
            sourceLabel = "Direct Mobile Engine"
        )
    }

    suspend fun searchAll(query: String, limit: Int = 24): SearchResults = coroutineScope {
        val songsDef = async { runCatching { searchSongs(query, limit) }.getOrDefault(emptyList()) }
        val albumsDef = async { runCatching { searchAlbums(query, 12) }.getOrDefault(emptyList()) }
        val artistsDef = async { runCatching { searchArtists(query, 8) }.getOrDefault(emptyList()) }
        SearchResults(
            query = query,
            tracks = songsDef.await(),
            albums = albumsDef.await(),
            artists = artistsDef.await()
        )
    }

    suspend fun searchSongs(query: String, limit: Int = 24): List<Track> {
        val json = postMusic(
            "search",
            JSONObject()
                .put("query", query)
                .put("params", "EgWKAQIIAWoKEAoQAxAEEAkQBQ%3D%3D")
        )
        return extractSearchItems(json).mapNotNull(::parseResponsiveTrack).take(limit)
    }

    suspend fun searchAlbums(query: String, limit: Int = 12): List<AlbumItem> {
        val json = postMusic(
            "search",
            JSONObject()
                .put("query", query)
                .put("params", "EgWKAQIYAWoKEAoQAxAEEAkQBQ%3D%3D")
        )
        val albums = extractSearchItems(json).mapNotNull(::parseResponsiveAlbum).toMutableList()
        if (albums.size < 4) {
            val plJson = runCatching {
                postMusic(
                    "search",
                    JSONObject()
                        .put("query", query)
                        .put("params", "EgeKAQQoAEABagwQDhAKEAMQBRAJEAQ%3D")
                )
            }.getOrNull()
            if (plJson != null) {
                albums.addAll(extractSearchItems(plJson).mapNotNull(::parseResponsiveAlbum))
            }
        }
        return albums.distinctBy { it.id }.take(limit)
    }

    suspend fun searchArtists(query: String, limit: Int = 8): List<ArtistItem> {
        val json = postMusic(
            "search",
            JSONObject()
                .put("query", query)
                .put("params", "EgWKAQIgAWoKEAoQAxAEEAkQBQ%3D%3D")
        )
        return extractSearchItems(json).mapNotNull(::parseResponsiveArtist).distinctBy { it.id }.take(limit)
    }

    suspend fun getAlbumDetail(browseId: String): AlbumDetail {
        if (browseId.startsWith("RDAMVM") && browseId.length > 6) {
            val seed = browseId.removePrefix("RDAMVM")
            val tracks = getRadioTracks(seed, 30)
            val first = tracks.firstOrNull()
            return AlbumDetail(
                album = AlbumItem(
                    id = browseId,
                    title = if (first != null) "${first.title} Radio" else "Song Radio",
                    artist = first?.artist ?: "Aether Radio",
                    artworkUrl = first?.artworkUrl,
                    trackCount = tracks.size,
                    description = "Continuous personalized mix"
                ),
                tracks = tracks
            )
        }

        val json = postMusic("browse", JSONObject().put("browseId", browseId))
        val header = extractBrowseHeader(json)
        val title = header.first ?: "Playlist"
        val artist = header.second ?: "YouTube Music"
        val thumb = header.third
        val tracks = mutableListOf<Track>()

        val sections = extractSectionContents(json)
        for (sec in sections) {
            val shelf = sec.optJSONObject("musicShelfRenderer")
                ?: sec.optJSONObject("musicPlaylistShelfRenderer")
            val contents = shelf?.optJSONArray("contents") ?: continue
            for (i in 0 until contents.length()) {
                val mrlir = contents.optJSONObject(i)?.optJSONObject("musicResponsiveListItemRenderer") ?: continue
                parseResponsiveTrack(mrlir, fallbackAlbum = title, fallbackAlbumId = browseId, fallbackArtwork = thumb)
                    ?.let { tracks.add(it) }
            }
        }

        return AlbumDetail(
            album = AlbumItem(
                id = browseId,
                title = title,
                artist = artist,
                artworkUrl = thumb ?: tracks.firstOrNull()?.artworkUrl,
                trackCount = tracks.size
            ),
            tracks = tracks
        )
    }

    suspend fun getArtistDetail(channelId: String): ArtistDetail {
        val json = postMusic("browse", JSONObject().put("browseId", channelId))
        val header = json.optJSONObject("header")?.optJSONObject("musicImmersiveHeaderRenderer")
            ?: json.optJSONObject("header")?.optJSONObject("musicVisualHeaderRenderer")
        val name = header?.let { readRunsText(it.optJSONObject("title")) } ?: "Artist"
        val bio = header?.let { readRunsText(it.optJSONObject("description")) }
        val art = pickBestThumbnail(
            header?.optJSONObject("thumbnail")?.optJSONObject("musicThumbnailRenderer")?.optJSONObject("thumbnail")
        )
        val tracks = mutableListOf<Track>()
        val albums = mutableListOf<AlbumItem>()

        for (sec in extractSectionContents(json)) {
            sec.optJSONObject("musicShelfRenderer")?.optJSONArray("contents")?.let { arr ->
                for (i in 0 until arr.length()) {
                    arr.optJSONObject(i)?.optJSONObject("musicResponsiveListItemRenderer")?.let {
                        parseResponsiveTrack(it, fallbackArtwork = art)?.let(tracks::add)
                    }
                }
            }
            sec.optJSONObject("musicCarouselShelfRenderer")?.optJSONArray("contents")?.let { arr ->
                for (i in 0 until arr.length()) {
                    arr.optJSONObject(i)?.optJSONObject("musicTwoRowItemRenderer")?.let { two ->
                        when (val parsed = parseTwoRow(two)) {
                            is TwoRowParsed.AlbumEntry -> albums.add(parsed.album)
                            is TwoRowParsed.TrackItem -> tracks.add(parsed.track)
                            null -> Unit
                        }
                    }
                }
            }
        }

        return ArtistDetail(
            artist = ArtistItem(id = channelId, name = name, artworkUrl = art),
            tracks = tracks.distinctBy { it.videoId }.take(25),
            albums = albums.distinctBy { it.id }.take(20),
            bio = bio
        )
    }

    suspend fun getRadioTracks(videoId: String, limit: Int = 25): List<Track> {
        val json = postMusic(
            "next",
            JSONObject()
                .put("videoId", videoId)
                .put("playlistId", "RDAMVM$videoId")
                .put("isAudioOnly", true)
        )
        val contents = json.optJSONObject("contents")
            ?.optJSONObject("singleColumnMusicWatchNextResultsRenderer")
            ?.optJSONObject("tabbedRenderer")
            ?.optJSONObject("watchNextTabbedResultsRenderer")
            ?.optJSONArray("tabs")
            ?.optJSONObject(0)
            ?.optJSONObject("tabRenderer")
            ?.optJSONObject("content")
            ?.optJSONObject("musicQueueRenderer")
            ?.optJSONObject("content")
            ?.optJSONObject("playlistPanelRenderer")
            ?.optJSONArray("contents")
            ?: return emptyList()

        val out = mutableListOf<Track>()
        for (i in 0 until contents.length()) {
            val item = contents.optJSONObject(i)
                ?.optJSONObject("playlistPanelVideoRenderer") ?: continue
            val vid = item.optString("videoId").takeIf { it.isNotBlank() } ?: continue
            val title = readRunsText(item.optJSONObject("title")) ?: "Track"
            val artistRun = item.optJSONObject("longBylineText")?.optJSONArray("runs")?.optJSONObject(0)
            val artist = artistRun?.optString("text")?.takeIf { it.isNotBlank() }
                ?: readRunsText(item.optJSONObject("shortBylineText"))
                ?: "Artist"
            val artistId = artistRun?.optJSONObject("navigationEndpoint")?.optJSONObject("browseEndpoint")?.optString("browseId")
            val durationStr = readRunsText(item.optJSONObject("lengthText"))
            val thumb = pickBestThumbnail(item.optJSONObject("thumbnail"))
            out.add(
                Track(
                    id = "youtube:$vid",
                    videoId = vid,
                    title = title,
                    artist = artist,
                    artistId = artistId?.takeIf { it.isNotBlank() },
                    durationSec = parseDurationSec(durationStr),
                    artworkUrl = thumb
                )
            )
            if (out.size >= limit) break
        }
        return out
    }

    fun invalidateStream(videoId: String, quality: AudioQuality) {
        val cacheKey = "$videoId:${quality.apiValue}"
        synchronized(streamCache) {
            streamCache.remove(cacheKey)
        }
    }

    suspend fun resolveStreamUrl(videoId: String, quality: AudioQuality): ResolvedStream {
        val cacheKey = "$videoId:${quality.apiValue}"
        val now = System.currentTimeMillis()
        synchronized(streamCache) {
            streamCache[cacheKey]?.let { (ts, cached) ->
                if (now - ts < 45 * 60 * 1000L) return cached
            }
        }

        val visitor = ensureVisitorData()
        val resolved = withContext(Dispatchers.IO) {
            resolveWithClient(videoId, quality, visitor, useVisionOs = true)
                ?: resolveWithClient(videoId, quality, visitor, useVisionOs = false)
                ?: throw IllegalStateException("Could not resolve audio stream for $videoId")
        }
        synchronized(streamCache) {
            if (streamCache.size > 200) streamCache.clear()
            streamCache[cacheKey] = now to resolved
        }
        return resolved
    }

    data class CanvasMedia(
        val videoId: String,
        val videoUrl: String?,
        val userAgent: String,
        val artworkUrl: String?
    )

    suspend fun extractCanvas(
        videoId: String,
        titleHint: String? = null,
        artistHint: String? = null
    ): CanvasMedia {
        val vid = videoId.trim()
        val fallbackArt = "https://i.ytimg.com/vi/$vid/hqdefault.jpg"
        if (vid.length < 6) return CanvasMedia(vid, null, VISIONOS_UA, fallbackArt)
        val now = System.currentTimeMillis()
        synchronized(canvasCache) {
            canvasCache[vid]?.let { (ts, cached) ->
                if (now - ts < 45 * 60 * 1000L) return cached
            }
        }
        val visitor = ensureVisitorData()
        val result = withContext(Dispatchers.IO) {
            val direct = fetchMovingCanvasForId(vid, visitor)
            if (direct?.videoUrl != null) {
                return@withContext CanvasMedia(
                    videoId = vid,
                    videoUrl = direct.videoUrl,
                    userAgent = VISIONOS_UA,
                    artworkUrl = direct.artworkUrl ?: fallbackArt
                )
            }
            // Topic / Art Track detected (static 1:1 square image video like 720x720)!
            // Automatically search YouTube Music Videos for the song's real Official Music Video / Live Video.
            val qTitle = (titleHint ?: direct?.resolvedTitle).orEmpty().trim()
            val qArtist = (artistHint ?: direct?.resolvedArtist).orEmpty()
                .replace(" - Topic", "", ignoreCase = true)
                .trim()
            if (qTitle.isNotBlank()) {
                val mvId = searchOfficialMusicVideoId(qTitle, qArtist, vid)
                if (!mvId.isNullOrBlank()) {
                    val mv = fetchMovingCanvasForId(mvId, visitor)
                    if (mv?.videoUrl != null) {
                        return@withContext CanvasMedia(
                            videoId = vid,
                            videoUrl = mv.videoUrl,
                            userAgent = VISIONOS_UA,
                            artworkUrl = direct?.artworkUrl ?: mv.artworkUrl ?: fallbackArt
                        )
                    }
                }
            }
            CanvasMedia(vid, null, VISIONOS_UA, direct?.artworkUrl ?: fallbackArt)
        }
        synchronized(canvasCache) {
            if (canvasCache.size > 120) canvasCache.clear()
            canvasCache[vid] = now to result
        }
        return result
    }

    private data class DirectCanvasProbe(
        val videoUrl: String?,
        val artworkUrl: String?,
        val resolvedTitle: String?,
        val resolvedArtist: String?
    )

    private fun fetchMovingCanvasForId(vid: String, visitor: String?): DirectCanvasProbe? {
        return runCatching {
            val clientObj = JSONObject().apply {
                put("clientName", "VISIONOS")
                put("clientVersion", "1.02")
                put("deviceMake", "Apple")
                put("deviceModel", "RealityDevice17,1")
                put("osName", "visionOS")
                put("osVersion", "26.5.23O471")
                put("userAgent", VISIONOS_UA)
                put("hl", "en")
                if (!visitor.isNullOrBlank()) put("visitorData", visitor)
            }
            val bodyJson = JSONObject()
                .put("videoId", vid)
                .put("context", JSONObject().put("client", clientObj))
                .put("contentCheckOk", true)
                .put("racyCheckOk", true)
                .put(
                    "playbackContext",
                    JSONObject().put(
                        "contentPlaybackContext",
                        JSONObject().put("html5Preference", "HTML5_PREF_WANTS")
                    )
                )
            val req = Request.Builder()
                .url("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
                .post(bodyJson.toString().toRequestBody(JSON_MEDIA))
                .header("User-Agent", VISIONOS_UA)
                .header("Content-Type", "application/json")
                .header("X-YouTube-Client-Name", "101")
                .header("X-YouTube-Client-Version", "1.02")
                .apply { if (!visitor.isNullOrBlank()) header("X-Goog-Visitor-Id", visitor) }
                .build()
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return@use null
                val root = JSONObject(resp.body?.string().orEmpty())
                val vd = root.optJSONObject("videoDetails")
                val author = vd?.optString("author").orEmpty()
                val rTitle = vd?.optString("title")?.takeIf { it.isNotBlank() }
                val thumb = vd?.optJSONObject("thumbnail")?.let(::pickBestThumbnail)
                val isTopicArtTrack = author.endsWith(" - Topic", ignoreCase = true)

                var bestUrl: String? = null
                var bestHeight = 0
                val sd = root.optJSONObject("streamingData")
                if (!isTopicArtTrack && sd != null) {
                    for (key in listOf("adaptiveFormats", "formats")) {
                        val arr = sd.optJSONArray(key) ?: continue
                        for (i in 0 until arr.length()) {
                            val f = arr.optJSONObject(i) ?: continue
                            val mime = f.optString("mimeType").lowercase()
                            val url = f.optString("url")
                            val w = f.optInt("width", 0)
                            val h = f.optInt("height", 0)
                            // Strictly require H.264 (avc1) + non-square real moving video (skip static 1:1 Art Tracks!)
                            val isSquareArtTrack = w > 0 && h > 0 && kotlin.math.abs(w - h) <= 16
                            if (mime.startsWith("video/mp4")
                                && mime.contains("avc1")
                                && url.isNotBlank()
                                && h in 360..720
                                && !isSquareArtTrack
                                && h > bestHeight
                            ) {
                                bestHeight = h
                                bestUrl = url
                            }
                        }
                    }
                }
                DirectCanvasProbe(bestUrl, thumb, rTitle, author.takeIf { it.isNotBlank() })
            }
        }.getOrNull()
    }

    private suspend fun searchOfficialMusicVideoId(title: String, artist: String, excludeVid: String): String? {
        val query = listOf(artist, title).filter { it.isNotBlank() }.joinToString(" ").trim()
        if (query.isBlank()) return null
        val root = runCatching {
            postMusic(
                "search",
                JSONObject()
                    .put("query", query)
                    .put("params", "EgWKAQIQAWoKEAoQAxAEEAkQBQ%3D%3D")
            )
        }.getOrNull() ?: return null

        val normTitleWords = title.lowercase()
            .replace(Regex("[^\\p{L}\\p{N}\\s]"), " ")
            .split(Regex("\\s+"))
            .filter { it.length >= 3 }
        val items = extractSearchItems(root)
        for (item in items.take(5)) {
            val candVid = item.optJSONObject("playlistItemData")?.optString("videoId").orEmpty()
            if (candVid.length < 6 || candVid == excludeVid) continue
            val flex = item.optJSONArray("flexColumns") ?: continue
            val candTitle = flex.optJSONObject(0)
                ?.optJSONObject("musicResponsiveListItemFlexColumnRenderer")
                ?.optJSONObject("text")
                ?.let(::readRunsText)
                .orEmpty()
                .lowercase()
            // Skip fan covers/karaoke unless title itself asks for it
            if ((candTitle.contains("karaoke") || candTitle.contains("bağlama") || candTitle.contains("cover"))
                && !title.lowercase().contains("cover")
            ) {
                continue
            }
            val matchesTitle = normTitleWords.isEmpty() || normTitleWords.any { w -> candTitle.contains(w) }
            if (matchesTitle) return candVid
        }
        return null
    }

    private fun resolveWithClient(
        videoId: String,
        quality: AudioQuality,
        visitorData: String?,
        useVisionOs: Boolean
    ): ResolvedStream? {
        val ua = if (useVisionOs) VISIONOS_UA else ANDROID_VR_UA
        val clientId = if (useVisionOs) "101" else "28"
        val clientVer = if (useVisionOs) "1.02" else "1.65.10"
        val clientObj = JSONObject().apply {
            if (useVisionOs) {
                put("clientName", "VISIONOS")
                put("clientVersion", "1.02")
                put("deviceMake", "Apple")
                put("deviceModel", "RealityDevice17,1")
                put("osName", "visionOS")
                put("osVersion", "26.5.23O471")
            } else {
                put("clientName", "ANDROID_VR")
                put("clientVersion", "1.65.10")
                put("deviceMake", "Oculus")
                put("deviceModel", "Quest 3")
                put("androidSdkVersion", 32)
                put("osName", "Android")
                put("osVersion", "12L")
            }
            put("userAgent", ua)
            put("hl", "en")
            if (!visitorData.isNullOrBlank()) put("visitorData", visitorData)
        }

        val bodyJson = JSONObject()
            .put("videoId", videoId)
            .put("context", JSONObject().put("client", clientObj))
            .put(
                "playbackContext",
                JSONObject().put(
                    "contentPlaybackContext",
                    JSONObject().put("html5Preference", "HTML5_PREF_WANTS")
                )
            )

        val req = Request.Builder()
            .url("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .post(bodyJson.toString().toRequestBody(JSON_MEDIA))
            .header("User-Agent", ua)
            .header("Content-Type", "application/json")
            .header("X-YouTube-Client-Name", clientId)
            .header("X-YouTube-Client-Version", clientVer)
            .apply {
                if (!visitorData.isNullOrBlank()) header("X-Goog-Visitor-Id", visitorData)
            }
            .build()

        return runCatching {
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return null
                val root = JSONObject(resp.body?.string().orEmpty())
                val status = root.optJSONObject("playabilityStatus")?.optString("status")
                if (status != null && status != "OK" && status != "CONTENT_CHECK_REQUIRED") {
                    return null
                }
                val sd = root.optJSONObject("streamingData") ?: return null
                val formats = mutableListOf<JSONObject>()
                sd.optJSONArray("adaptiveFormats")?.let { arr ->
                    for (i in 0 until arr.length()) arr.optJSONObject(i)?.let(formats::add)
                }
                sd.optJSONArray("formats")?.let { arr ->
                    for (i in 0 until arr.length()) arr.optJSONObject(i)?.let(formats::add)
                }
                val audioOnly = formats.filter {
                    val mime = it.optString("mimeType")
                    mime.startsWith("audio/") && it.optString("url").isNotBlank()
                }
                val candidates = audioOnly.ifEmpty {
                    formats.filter { it.optString("url").isNotBlank() }
                }
                if (candidates.isEmpty()) return null

                val picked = pickByQuality(candidates, quality)
                val approxMs = picked.optString("approxDurationMs").toLongOrNull() ?: 0L
                val detailSec = root.optJSONObject("videoDetails")
                    ?.optString("lengthSeconds")?.toLongOrNull() ?: 0L
                val durMs = if (approxMs > 0L) approxMs else detailSec * 1000L
                ResolvedStream(
                    url = picked.optString("url"),
                    userAgent = ua,
                    mimeType = picked.optString("mimeType", "audio/mp4"),
                    bitrateBps = picked.optInt("bitrate", 128000),
                    durationMs = durMs,
                    fromBackend = false
                )
            }
        }.getOrNull()
    }

    private fun pickByQuality(candidates: List<JSONObject>, quality: AudioQuality): JSONObject {
        val sorted = candidates.sortedBy { it.optInt("bitrate", 0) }
        return when (quality) {
            AudioQuality.LOW -> sorted.first()
            AudioQuality.NORMAL -> sorted.lastOrNull { it.optInt("bitrate", 0) <= 145_000 } ?: sorted.first()
            AudioQuality.HIGH -> sorted.lastOrNull { it.optInt("bitrate", 0) <= 265_000 } ?: sorted.last()
            AudioQuality.BEST -> sorted.last()
        }
    }

    suspend fun getLyrics(artist: String, title: String, durationSec: Double?): LyricsResult? =
        withContext(Dispatchers.IO) {
            runCatching {
                val cleanArtist = artist.split(",", "&", "feat.", "ft.").firstOrNull()?.trim().orEmpty()
                val cleanTitle = title.replace(Regex("\\s*[\\[(].*?[\\])]"), "").trim().ifEmpty { title }
                val enc = { s: String -> URLEncoder.encode(s, "UTF-8") }
                val q = "artist_name=${enc(cleanArtist)}&track_name=${enc(cleanTitle)}" +
                    if (durationSec != null && durationSec > 0) "&duration=${durationSec.toInt()}" else ""
                val directReq = Request.Builder()
                    .url("https://lrclib.net/api/get?$q")
                    .header("User-Agent", "AetherMusicMobile/1.0")
                    .build()
                http.newCall(directReq).execute().use { resp ->
                    if (resp.isSuccessful) {
                        return@runCatching parseLrcLibObject(JSONObject(resp.body?.string().orEmpty()))
                    }
                }
                val searchReq = Request.Builder()
                    .url("https://lrclib.net/api/search?q=${enc("$cleanArtist $cleanTitle")}")
                    .header("User-Agent", "AetherMusicMobile/1.0")
                    .build()
                http.newCall(searchReq).execute().use { resp ->
                    if (resp.isSuccessful) {
                        val arr = JSONArray(resp.body?.string().orEmpty())
                        if (arr.length() > 0) {
                            return@runCatching parseLrcLibObject(arr.getJSONObject(0))
                        }
                    }
                }
                null
            }.getOrNull()
        }

    private fun parseLrcLibObject(obj: JSONObject): LyricsResult {
        val syncedRaw = obj.optString("syncedLyrics").takeIf { it.isNotBlank() && it != "null" }
        val plain = obj.optString("plainLyrics").takeIf { it.isNotBlank() && it != "null" }
        val instrumental = obj.optBoolean("instrumental", false)
        val lines = mutableListOf<LyricLine>()
        if (syncedRaw != null) {
            val lrcLineRe = Pattern.compile("^\\[(\\d+):(\\d+(?:\\.\\d+)?)]\\s*(.*)$")
            syncedRaw.lines().forEach { line ->
                val m = lrcLineRe.matcher(line.trim())
                if (m.find()) {
                    val mins = m.group(1)?.toLongOrNull() ?: 0L
                    val secs = m.group(2)?.toDoubleOrNull() ?: 0.0
                    val text = m.group(3)?.trim().orEmpty()
                    if (text.isNotEmpty()) {
                        lines.add(LyricLine(timeMs = (mins * 60_000L) + (secs * 1000.0).toLong(), text = text))
                    }
                }
            }
        }
        return LyricsResult(synced = lines, plain = plain, instrumental = instrumental)
    }

    // -------------------------------------------------------------- helpers

    private sealed interface TwoRowParsed {
        data class TrackItem(val track: Track) : TwoRowParsed
        data class AlbumEntry(val album: AlbumItem) : TwoRowParsed
    }

    private fun extractSectionContents(root: JSONObject): List<JSONObject> {
        val singleTabs = root.optJSONObject("contents")
            ?.optJSONObject("singleColumnBrowseResultsRenderer")
            ?.optJSONArray("tabs")
        val twoCol = root.optJSONObject("contents")
            ?.optJSONObject("twoColumnBrowseResultsRenderer")
        val arr = if (singleTabs != null && singleTabs.length() > 0) {
            singleTabs.optJSONObject(0)
                ?.optJSONObject("tabRenderer")
                ?.optJSONObject("content")
                ?.optJSONObject("sectionListRenderer")
                ?.optJSONArray("contents")
        } else {
            twoCol?.optJSONObject("secondaryContents")
                ?.optJSONObject("sectionListRenderer")
                ?.optJSONArray("contents")
                ?: twoCol?.optJSONArray("tabs")?.optJSONObject(0)
                    ?.optJSONObject("tabRenderer")
                    ?.optJSONObject("content")
                    ?.optJSONObject("sectionListRenderer")
                    ?.optJSONArray("contents")
        } ?: return emptyList()
        return (0 until arr.length()).mapNotNull { arr.optJSONObject(it) }
    }

    private fun extractBrowseHeader(root: JSONObject): Triple<String?, String?, String?> {
        val header = root.optJSONObject("header")?.optJSONObject("musicDetailHeaderRenderer")
            ?: root.optJSONObject("header")?.optJSONObject("musicResponsiveHeaderRenderer")
            ?: root.optJSONObject("contents")?.optJSONObject("twoColumnBrowseResultsRenderer")
                ?.optJSONArray("tabs")?.optJSONObject(0)?.optJSONObject("tabRenderer")
                ?.optJSONObject("content")?.optJSONObject("sectionListRenderer")
                ?.optJSONArray("contents")?.optJSONObject(0)?.optJSONObject("musicResponsiveHeaderRenderer")
        if (header != null) {
            val title = readRunsText(header.optJSONObject("title"))
            val subtitle = readRunsText(header.optJSONObject("straplineTextOne"))
                ?: readRunsText(header.optJSONObject("subtitle"))
            val thumb = pickBestThumbnail(
                header.optJSONObject("thumbnail")?.optJSONObject("musicThumbnailRenderer")?.optJSONObject("thumbnail")
                    ?: header.optJSONObject("thumbnail")?.optJSONObject("croppedSquareThumbnailRenderer")?.optJSONObject("thumbnail")
            )
            return Triple(title, subtitle, thumb)
        }
        return Triple(null, null, null)
    }

    private fun extractSearchItems(root: JSONObject): List<JSONObject> {
        val secs = root.optJSONObject("contents")
            ?.optJSONObject("tabbedSearchResultsRenderer")
            ?.optJSONArray("tabs")
            ?.optJSONObject(0)
            ?.optJSONObject("tabRenderer")
            ?.optJSONObject("content")
            ?.optJSONObject("sectionListRenderer")
            ?.optJSONArray("contents")
            ?: return emptyList()

        val out = mutableListOf<JSONObject>()
        for (i in 0 until secs.length()) {
            val contents = secs.optJSONObject(i)?.optJSONObject("musicShelfRenderer")?.optJSONArray("contents")
                ?: continue
            for (j in 0 until contents.length()) {
                contents.optJSONObject(j)?.optJSONObject("musicResponsiveListItemRenderer")?.let(out::add)
            }
        }
        return out
    }

    private fun parseTwoRow(item: JSONObject): TwoRowParsed? {
        val title = readRunsText(item.optJSONObject("title")) ?: return null
        val sub = readRunsText(item.optJSONObject("subtitle")) ?: "YouTube Music"
        val thumb = pickBestThumbnail(
            item.optJSONObject("thumbnailRenderer")?.optJSONObject("musicThumbnailRenderer")?.optJSONObject("thumbnail")
        )
        val nav = item.optJSONObject("navigationEndpoint")
        val browseId = nav?.optJSONObject("browseEndpoint")?.optString("browseId")?.takeIf { it.isNotBlank() }
        val videoId = nav?.optJSONObject("watchEndpoint")?.optString("videoId")?.takeIf { it.isNotBlank() }

        if (videoId != null && browseId == null) {
            return TwoRowParsed.TrackItem(
                Track(
                    id = "youtube:$videoId",
                    videoId = videoId,
                    title = title,
                    artist = sub.split("•").firstOrNull()?.trim() ?: sub,
                    artworkUrl = thumb
                )
            )
        }
        if (browseId != null) {
            return TwoRowParsed.AlbumEntry(
                AlbumItem(
                    id = browseId,
                    title = title,
                    artist = sub,
                    artworkUrl = thumb
                )
            )
        }
        return null
    }

    private fun parseResponsiveTrack(
        item: JSONObject,
        fallbackAlbum: String? = null,
        fallbackAlbumId: String? = null,
        fallbackArtwork: String? = null
    ): Track? {
        val vid = item.optJSONObject("playlistItemData")?.optString("videoId")?.takeIf { it.isNotBlank() }
            ?: item.optJSONObject("overlay")?.optJSONObject("musicItemThumbnailOverlayRenderer")
                ?.optJSONObject("content")?.optJSONObject("musicPlayButtonRenderer")
                ?.optJSONObject("playNavigationEndpoint")?.optJSONObject("watchEndpoint")
                ?.optString("videoId")?.takeIf { it.isNotBlank() }
            ?: return null

        val cols = item.optJSONArray("flexColumns") ?: JSONArray()
        val col0 = cols.optJSONObject(0)?.optJSONObject("musicResponsiveListItemFlexColumnRenderer")
            ?.optJSONObject("text")
        val col1 = cols.optJSONObject(1)?.optJSONObject("musicResponsiveListItemFlexColumnRenderer")
            ?.optJSONObject("text")

        val title = readRunsText(col0) ?: "Untitled"
        val runs1 = col1?.optJSONArray("runs")
        var artist = "Artist"
        var artistId: String? = null
        var album = fallbackAlbum
        var albumId = fallbackAlbumId
        var durationSec = 0.0

        if (runs1 != null && runs1.length() > 0) {
            val sb = mutableListOf<String>()
            for (i in 0 until runs1.length()) {
                val r = runs1.optJSONObject(i) ?: continue
                val text = r.optString("text").trim()
                if (text.isEmpty() || text == "•" || text == "&" || text == ",") continue
                val bId = r.optJSONObject("navigationEndpoint")?.optJSONObject("browseEndpoint")?.optString("browseId")
                if (bId?.startsWith("UC") == true) {
                    if (artistId == null) artistId = bId
                    sb.add(text)
                } else if (bId?.startsWith("MPRE") == true) {
                    album = text
                    albumId = bId
                } else if (DURATION_RE.matcher(text).matches()) {
                    durationSec = parseDurationSec(text)
                } else if (sb.isEmpty()) {
                    sb.add(text)
                }
            }
            if (sb.isNotEmpty()) artist = sb.joinToString(", ")
        }

        val thumb = pickBestThumbnail(
            item.optJSONObject("thumbnail")?.optJSONObject("musicThumbnailRenderer")?.optJSONObject("thumbnail")
        ) ?: fallbackArtwork

        return Track(
            id = "youtube:$vid",
            videoId = vid,
            title = title,
            artist = artist,
            album = album,
            albumId = albumId,
            artistId = artistId,
            durationSec = durationSec,
            artworkUrl = thumb
        )
    }

    private fun parseResponsiveAlbum(item: JSONObject): AlbumItem? {
        val browseId = item.optJSONObject("navigationEndpoint")
            ?.optJSONObject("browseEndpoint")?.optString("browseId")?.takeIf { it.isNotBlank() }
            ?: return null
        val cols = item.optJSONArray("flexColumns") ?: JSONArray()
        val title = readRunsText(
            cols.optJSONObject(0)?.optJSONObject("musicResponsiveListItemFlexColumnRenderer")?.optJSONObject("text")
        ) ?: return null
        val sub = readRunsText(
            cols.optJSONObject(1)?.optJSONObject("musicResponsiveListItemFlexColumnRenderer")?.optJSONObject("text")
        ) ?: "YouTube Music"
        val thumb = pickBestThumbnail(
            item.optJSONObject("thumbnail")?.optJSONObject("musicThumbnailRenderer")?.optJSONObject("thumbnail")
        )
        return AlbumItem(id = browseId, title = title, artist = sub, artworkUrl = thumb)
    }

    private fun parseResponsiveArtist(item: JSONObject): ArtistItem? {
        val browseId = item.optJSONObject("navigationEndpoint")
            ?.optJSONObject("browseEndpoint")?.optString("browseId")?.takeIf { it.isNotBlank() }
            ?: return null
        val cols = item.optJSONArray("flexColumns") ?: JSONArray()
        val name = readRunsText(
            cols.optJSONObject(0)?.optJSONObject("musicResponsiveListItemFlexColumnRenderer")?.optJSONObject("text")
        ) ?: return null
        val sub = readRunsText(
            cols.optJSONObject(1)?.optJSONObject("musicResponsiveListItemFlexColumnRenderer")?.optJSONObject("text")
        )
        val thumb = pickBestThumbnail(
            item.optJSONObject("thumbnail")?.optJSONObject("musicThumbnailRenderer")?.optJSONObject("thumbnail")
        )
        return ArtistItem(id = browseId, name = name, artworkUrl = thumb, subtitle = sub)
    }

    private fun readRunsText(obj: JSONObject?): String? {
        if (obj == null) return null
        obj.optString("simpleText").takeIf { it.isNotBlank() }?.let { return it }
        val runs = obj.optJSONArray("runs") ?: return null
        val sb = StringBuilder()
        for (i in 0 until runs.length()) {
            sb.append(runs.optJSONObject(i)?.optString("text").orEmpty())
        }
        return sb.toString().trim().takeIf { it.isNotEmpty() }
    }

    private fun pickBestThumbnail(thumbContainer: JSONObject?): String? {
        val arr = thumbContainer?.optJSONArray("thumbnails") ?: return null
        var bestUrl: String? = null
        var bestArea = -1
        for (i in 0 until arr.length()) {
            val t = arr.optJSONObject(i) ?: continue
            val u = t.optString("url").takeIf { it.isNotBlank() } ?: continue
            val area = t.optInt("width", 0) * t.optInt("height", 0)
            if (area >= bestArea) {
                bestArea = area
                bestUrl = u
            }
        }
        return bestUrl?.let { u ->
            if (u.contains("googleusercontent.com") || u.contains("ggpht.com")) {
                u.replace(Regex("=w\\d+-h\\d+[^?#]*"), "=w544-h544-l90-rj")
                    .replace(Regex("=s\\d+[^?#]*"), "=s544")
            } else {
                u
            }
        }
    }

    private fun parseDurationSec(raw: String?): Double {
        if (raw.isNullOrBlank()) return 0.0
        var total = 0.0
        for (part in raw.trim().split(":")) {
            total = total * 60.0 + (part.toDoubleOrNull() ?: return 0.0)
        }
        return total
    }

    data class ImportedRemotePlaylist(
        val title: String,
        val description: String?,
        val source: String,
        val totalFound: Int,
        val tracks: List<Track>
    )

    suspend fun importPlaylistUrl(rawUrl: String): ImportedRemotePlaylist = coroutineScope {
        val url = rawUrl.trim()
        require(url.isNotBlank()) { "Playlist linki boş olamaz" }

        val spMatch = SPOTIFY_PLAYLIST_RE.matcher(url)
        if (spMatch.find()) {
            val spKind = spMatch.group(1) ?: "playlist"
            val spId = spMatch.group(2) ?: throw IllegalStateException("Spotify ID okunamadı")
            return@coroutineScope importSpotifyPlaylist(spKind, spId)
        }

        val listMatch = YT_LIST_RE.matcher(url)
        val browseId = if (listMatch.find()) {
            val rawId = listMatch.group(1).orEmpty()
            if (rawId.startsWith("VL") || rawId.startsWith("MPRE")) rawId else "VL$rawId"
        } else {
            throw IllegalStateException("Geçerli bir Spotify veya YouTube oynatma listesi linki girin")
        }

        val detail = getAlbumDetail(browseId)
        if (detail.tracks.isEmpty()) {
            throw IllegalStateException("Bu YouTube listesinde şarkı bulunamadı")
        }
        ImportedRemotePlaylist(
            title = detail.album.title,
            description = detail.album.description,
            source = "youtube",
            totalFound = detail.tracks.size,
            tracks = detail.tracks
        )
    }

    private suspend fun importSpotifyPlaylist(kind: String, id: String): ImportedRemotePlaylist = coroutineScope {
        val embedHtml = withContext(Dispatchers.IO) {
            val req = Request.Builder()
                .url("https://open.spotify.com/embed/$kind/$id")
                .header("User-Agent", WEB_UA)
                .header("Accept-Language", "en-US,en;q=0.9,tr;q=0.8")
                .build()
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) throw IllegalStateException("Spotify listesi açılamadı (HTTP ${resp.code})")
                resp.body?.string().orEmpty()
            }
        }
        val nextMatch = NEXT_DATA_RE.matcher(embedHtml)
        if (!nextMatch.find()) {
            throw IllegalStateException("Spotify liste verisi okunamadı (gizli liste olabilir)")
        }
        val json = JSONObject(nextMatch.group(1).orEmpty())
        val entity = json.optJSONObject("props")
            ?.optJSONObject("pageProps")
            ?.optJSONObject("state")
            ?.optJSONObject("data")
            ?.optJSONObject("entity")
            ?: throw IllegalStateException("Spotify liste içeriği boş")

        val title = entity.optString("name").ifBlank { entity.optString("title", "Spotify Playlist") }
        val trackList = entity.optJSONArray("trackList") ?: JSONArray()
        val queries = mutableListOf<String>()
        for (i in 0 until minOf(trackList.length(), 45)) {
            val row = trackList.optJSONObject(i) ?: continue
            val tName = row.optString("title").trim()
            val tSub = row.optString("subtitle").trim()
            if (tName.isNotEmpty()) {
                queries.add(if (tSub.isNotEmpty()) "$tName $tSub" else tName)
            }
        }
        if (queries.isEmpty()) {
            throw IllegalStateException("Spotify listesinde şarkı bulunamadı")
        }

        val matched = mutableListOf<Track>()
        queries.chunked(6).forEach { batch ->
            val found = batch.map { q ->
                async { runCatching { searchSongs(q, limit = 1).firstOrNull() }.getOrNull() }
            }.mapNotNull { it.await() }
            matched.addAll(found)
        }
        val distinct = matched.distinctBy { it.videoId }
        if (distinct.isEmpty()) {
            throw IllegalStateException("Spotify şarkıları YouTube Music'te eşleştirilemedi")
        }
        ImportedRemotePlaylist(
            title = title,
            description = "Spotify ($kind) içe aktarma",
            source = "spotify",
            totalFound = queries.size,
            tracks = distinct
        )
    }

    companion object {
        private val SPOTIFY_PLAYLIST_RE = Pattern.compile("open\\.spotify\\.com/(playlist|album)/([A-Za-z0-9]+)")
        private val YT_LIST_RE = Pattern.compile("[?&]list=([A-Za-z0-9_-]+)")
        private val NEXT_DATA_RE = Pattern.compile("<script id=\"__NEXT_DATA__\" type=\"application/json\">(.*?)</script>", Pattern.DOTALL)
        private const val WEB_UA =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36"
        private const val VISIONOS_UA =
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
        private const val ANDROID_VR_UA =
            "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip"
        private val JSON_MEDIA = "application/json; charset=utf-8".toMediaType()
        private val VISITOR_RE = Pattern.compile("\"VISITOR_DATA\":\"([^\"]+)\"")
        private val DURATION_RE = Pattern.compile("^\\d+:\\d+(?::\\d+)?$")
    }
}
