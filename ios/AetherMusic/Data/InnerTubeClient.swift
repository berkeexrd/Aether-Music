import Foundation

enum InnerTubeError: LocalizedError, Sendable {
    case invalidInput(String)
    case httpError(endpoint: String, statusCode: Int)
    case invalidResponse(String)
    case streamUnavailable(String)
    case importFailed(String)

    var errorDescription: String? {
        switch self {
        case .invalidInput(let msg): return msg
        case .httpError(let endpoint, let code): return "InnerTube \(endpoint) HTTP \(code)"
        case .invalidResponse(let msg): return msg
        case .streamUnavailable(let msg): return msg
        case .importFailed(let msg): return msg
        }
    }
}

actor InnerTubeClient {

    private let session: URLSession
    private var cachedVisitorData: String?
    private var visitorRefreshTask: Task<String?, Never>?

    private var homeCache: (expiresAt: Date, value: HomeFeed)?
    private var recsCache: [String: (expiresAt: Date, stations: [AlbumItem], tracks: [Track])] = [:]
    private var albumCache: [String: (expiresAt: Date, value: AlbumDetail)] = [:]
    private var artistCache: [String: (expiresAt: Date, value: ArtistDetail)] = [:]
    private var radioCache: [String: (expiresAt: Date, value: [Track])] = [:]
    private var streamCache: [String: (expiresAt: Date, value: ResolvedStream)] = [:]
    private var canvasCache: [String: (expiresAt: Date, value: CanvasMedia)] = [:]

    private let dataTTL: TimeInterval = 10 * 60
    private let streamTTL: TimeInterval = 45 * 60

    private static let webRemixVersion = "1.20260707.12.00"

    init(session: URLSession? = nil) {
        if let session {
            self.session = session
        } else {
            let cfg = URLSessionConfiguration.default
            cfg.timeoutIntervalForRequest = 18
            cfg.timeoutIntervalForResource = 35
            cfg.httpMaximumConnectionsPerHost = 12
            cfg.requestCachePolicy = .reloadIgnoringLocalCacheData
            self.session = URLSession(configuration: cfg)
        }
    }

    // MARK: - Warmup & Visitor Data

    func warmup() async {
        _ = await ensureVisitorData()
    }

    func ensureVisitorData() async -> String? {
        if let cached = cachedVisitorData, !cached.isEmpty {
            return cached
        }
        return await refreshVisitorData()
    }

    /// Mint a clean 48-byte `visitorData` token via YouTube Music's `visitor_id` endpoint
    /// (avoids the 450-byte HTML experiment/PoToken blob that causes googlevideo HTTP 403 on VISIONOS).
    func refreshVisitorData() async -> String? {
        if let activeTask = visitorRefreshTask {
            return await activeTask.value
        }

        let httpSession = self.session
        let task = Task<String?, Never> {
            // 1. Primary path: clean 48-byte visitor_id endpoint
            if let apiURL = URL(string: "https://music.youtube.com/youtubei/v1/visitor_id?prettyPrint=false") {
                var req = URLRequest(url: apiURL)
                req.httpMethod = "POST"
                req.setValue("application/json", forHTTPHeaderField: "Content-Type")
                req.setValue(AetherConfig.webUserAgent, forHTTPHeaderField: "User-Agent")
                req.setValue("https://music.youtube.com", forHTTPHeaderField: "Origin")
                req.setValue("https://music.youtube.com/", forHTTPHeaderField: "Referer")
                req.setValue("67", forHTTPHeaderField: "X-YouTube-Client-Name")
                req.setValue(Self.webRemixVersion, forHTTPHeaderField: "X-YouTube-Client-Version")

                let payload: [String: Any] = [
                    "context": [
                        "client": [
                            "clientName": "WEB_REMIX",
                            "clientVersion": Self.webRemixVersion,
                            "hl": "tr",
                            "gl": "TR"
                        ]
                    ]
                ]
                req.httpBody = try? JSONSerialization.data(withJSONObject: payload)

                if let (data, response) = try? await httpSession.data(for: req),
                   let http = response as? HTTPURLResponse,
                   (200..<300).contains(http.statusCode),
                   let root = try? JSONNode.parse(data),
                   let vd = root.path("responseContext", "visitorData")?.nonEmptyString {
                    return vd
                }
            }

            // 2. Fallback only if visitor_id endpoint is unreachable
            if let fallbackURL = URL(string: "https://music.youtube.com/") {
                var req = URLRequest(url: fallbackURL)
                req.httpMethod = "GET"
                req.setValue(AetherConfig.webUserAgent, forHTTPHeaderField: "User-Agent")
                req.setValue("en-US,en;q=0.9", forHTTPHeaderField: "Accept-Language")

                if let (data, _) = try? await httpSession.data(for: req),
                   let html = String(data: data, encoding: .utf8),
                   let regex = try? NSRegularExpression(pattern: #""VISITOR_DATA":"([^"]+)""#),
                   let match = regex.firstMatch(in: html, range: NSRange(html.startIndex..., in: html)),
                   let range = Range(match.range(at: 1), in: html) {
                    let vd = String(html[range])
                    if !vd.isEmpty { return vd }
                }
            }

            return nil
        }

        visitorRefreshTask = task
        let result = await task.value
        visitorRefreshTask = nil
        if let result, !result.isEmpty {
            cachedVisitorData = result
        }
        return result
    }

    func invalidateHomeCache() {
        homeCache = nil
    }

    func invalidateStream(videoId: String, quality: AudioQuality) {
        streamCache.removeValue(forKey: "\(videoId):\(quality.apiValue)")
    }

    // MARK: - Home Feed (Authentic FEmusic_home + Continuations + Explore + Charts)

    func getHome(forceRefresh: Bool = false) async throws -> HomeFeed {
        let now = Date()
        if !forceRefresh, let cached = homeCache, cached.expiresAt > now {
            return cached.value
        }

        // Authentic YouTube Music feeds (exact parity with Rust engine & official YTM):
        // FEmusic_home (+ continuations) + FEmusic_explore + FEmusic_charts.
        async let homeTask: JSONNode? = try? postMusic(endpoint: "browse", payload: ["browseId": .string("FEmusic_home")])
        async let exploreTask: JSONNode? = try? postMusic(endpoint: "browse", payload: ["browseId": .string("FEmusic_explore")])
        async let chartsTask: JSONNode? = try? postMusic(endpoint: "browse", payload: ["browseId": .string("FEmusic_charts")])

        let (homeJson, exploreJson, chartsJson) = await (homeTask, exploreTask, chartsTask)

        var quickPicks: [Track] = []
        var trending: [AlbumItem] = []
        var newReleases: [AlbumItem] = []
        var popular: [AlbumItem] = []
        var recommended: [AlbumItem] = []

        // 1. Parse FEmusic_explore: real "Yeni albümler ve single'lar" & trending shelves
        if let exploreJson {
            for sec in Self.extractSectionContents(exploreJson) {
                guard let carousel = sec["musicCarouselShelfRenderer"] else { continue }
                let title = (Self.readRunsText(carousel.path("header", "musicCarouselShelfBasicHeaderRenderer", "title")) ?? "")
                    .lowercased()

                if title.contains("video") || title.contains("ruh hal") || title.contains("mood") {
                    continue
                }

                var albumsHere: [AlbumItem] = []
                for entry in carousel["contents"]?.array ?? [] {
                    if let twoRow = entry["musicTwoRowItemRenderer"] {
                        switch Self.parseTwoRow(twoRow) {
                        case .track(let track):
                            if quickPicks.count < 16 { quickPicks.append(track) }
                        case .album(let album):
                            albumsHere.append(album)
                        case nil:
                            break
                        }
                    } else if let mrlir = entry["musicResponsiveListItemRenderer"],
                              let track = Self.parseResponsiveTrack(mrlir) {
                        if quickPicks.count < 16 { quickPicks.append(track) }
                    }
                }

                if title.contains("yeni") || title.contains("new") || title.contains("single") || title.contains("albüm") {
                    newReleases.append(contentsOf: albumsHere)
                } else if !albumsHere.isEmpty {
                    trending.append(contentsOf: albumsHere)
                }
            }
        }

        // 2. Parse FEmusic_charts: official YouTube Music chart playlists
        if let chartsJson {
            for sec in Self.extractSectionContents(chartsJson) {
                guard let carousel = sec["musicCarouselShelfRenderer"] else { continue }
                for entry in carousel["contents"]?.array ?? [] {
                    if let twoRow = entry["musicTwoRowItemRenderer"],
                       case .album(let album)? = Self.parseTwoRow(twoRow) {
                        trending.append(album)
                    }
                }
            }
        }

        // 3. Parse FEmusic_home + up to 2 continuation pages
        if let homeJson {
            let responseVisitor = homeJson.path("responseContext", "visitorData")?.nonEmptyString
            var allHomeShelves: [(String, [AlbumItem])] = []

            func collectHomeSections(_ sections: [JSONNode]) {
                for sec in sections {
                    guard let carousel = sec["musicCarouselShelfRenderer"] else { continue }
                    let rawTitle = Self.readRunsText(carousel.path("header", "musicCarouselShelfBasicHeaderRenderer", "title")) ?? ""
                    let lower = rawTitle.lowercased()
                    if lower.contains("video") { continue }

                    var albumsHere: [AlbumItem] = []
                    for entry in carousel["contents"]?.array ?? [] {
                        if let twoRow = entry["musicTwoRowItemRenderer"] {
                            switch Self.parseTwoRow(twoRow) {
                            case .track(let track):
                                if quickPicks.count < 18 { quickPicks.append(track) }
                            case .album(let album):
                                albumsHere.append(album)
                            case nil:
                                break
                            }
                        } else if let mrlir = entry["musicResponsiveListItemRenderer"],
                                  let track = Self.parseResponsiveTrack(mrlir) {
                            if quickPicks.count < 18 { quickPicks.append(track) }
                        }
                    }

                    if !albumsHere.isEmpty {
                        allHomeShelves.append((lower, albumsHere))
                    }
                }
            }

            collectHomeSections(Self.extractSectionContents(homeJson))

            var nextCont = Self.extractContinuationToken(homeJson)
            for _ in 0..<2 {
                guard let token = nextCont else { break }
                nextCont = nil
                if let contJson = try? await postMusicBrowseContinuation(continuation: token, visitorOverride: responseVisitor) {
                    collectHomeSections(Self.extractContinuationSections(contJson))
                    nextCont = Self.extractContinuationToken(contJson)
                } else {
                    break
                }
            }

            var generalShelfIdx = 0
            for (lower, albumsHere) in allHomeShelves {
                if lower.contains("yeni") || lower.contains("new") || lower.contains("release") {
                    newReleases.append(contentsOf: albumsHere)
                } else if lower.contains("trend")
                            || lower.contains("chart")
                            || lower.contains("hit")
                            || lower.contains("öne çıkan")
                            || lower.contains("liste") {
                    trending.append(contentsOf: albumsHere)
                } else {
                    if generalShelfIdx % 2 == 0 {
                        popular.append(contentsOf: albumsHere)
                    } else {
                        recommended.append(contentsOf: albumsHere)
                    }
                    generalShelfIdx += 1
                }
            }
        }

        // Cross-shelf deduplication so Trending / Popular / Recommended stay distinct
        quickPicks = Self.dedupTracks(quickPicks, max: 14)
        newReleases = Self.dedupAlbums(newReleases, max: 16)
        trending = Self.dedupAlbums(trending, max: 16)

        var seenAcross = Set(trending.map(\.id))
        popular = Self.dedupAlbums(popular.filter { seenAcross.insert($0.id).inserted }, max: 16)
        recommended = Self.dedupAlbums(recommended.filter { seenAcross.insert($0.id).inserted }, max: 16)

        if popular.isEmpty {
            popular = Array(trending.dropFirst(3).prefix(12))
            if popular.isEmpty { popular = Array(trending.prefix(12)) }
        }
        if recommended.isEmpty {
            recommended = Array(newReleases.dropFirst(4).prefix(12))
            if recommended.isEmpty { recommended = Array(newReleases.prefix(12)) }
        }

        let feed = HomeFeed(
            quickPicks: quickPicks,
            trending: trending,
            newReleases: newReleases,
            popular: popular,
            recommended: recommended,
            stations: [],
            recommendedTracks: []
        )

        if !feed.quickPicks.isEmpty || !feed.newReleases.isEmpty || !feed.trending.isEmpty {
            homeCache = (Date().addingTimeInterval(dataTTL), feed)
        } else if homeJson == nil && exploreJson == nil && chartsJson == nil {
            throw InnerTubeError.invalidResponse("YouTube Music ana sayfa verisi alınamadı")
        }

        return feed
    }

    // MARK: - Personalized Recommendations

    func getPersonalizedRecommendations(seedVideoIds: [String]) async -> (stations: [AlbumItem], tracks: [Track]) {
        let cleanSeeds = Array(
            seedVideoIds
                .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                .filter { Self.isValidVideoId($0) }
                .reduce(into: [String]()) { acc, vid in
                    if !acc.contains(vid) { acc.append(vid) }
                }
                .prefix(3)
        )

        let cacheKey = cleanSeeds.joined(separator: ",")
        let now = Date()
        if let hit = recsCache[cacheKey], hit.expiresAt > now {
            return (hit.stations, hit.tracks)
        }

        var stations: [AlbumItem] = []
        var tracks: [Track] = []

        for seed in cleanSeeds {
            if let radio = try? await getRadioTracks(videoId: seed, limit: 16), !radio.isEmpty {
                if let first = radio.first {
                    stations.append(
                        AlbumItem(
                            id: "RDAMVM\(seed)",
                            title: "\(first.title) Radio",
                            artist: first.artist,
                            artistId: first.artistId,
                            artworkUrl: first.artworkUrl,
                            year: nil,
                            trackCount: radio.count,
                            description: "Personalized radio station"
                        )
                    )
                }
                for track in radio where track.videoId != seed {
                    tracks.append(track)
                }
            }
        }

        if tracks.isEmpty {
            if let hits = try? await searchSongs(query: "top hits popular songs", limit: 16) {
                tracks = hits
            }
        }

        let finalStations = Self.dedupAlbums(stations, max: 10)
        let finalTracks = Self.dedupTracks(tracks, max: 24)

        if recsCache.count > 40 {
            recsCache = recsCache.filter { $0.value.expiresAt > now }
        }
        recsCache[cacheKey] = (now.addingTimeInterval(dataTTL), finalStations, finalTracks)
        return (finalStations, finalTracks)
    }

    // MARK: - Search

    func searchAll(query: String, limit: Int = 24) async throws -> SearchResults {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            return SearchResults(query: "", tracks: [], albums: [], artists: [])
        }

        async let songsTask = (try? searchSongs(query: trimmed, limit: limit)) ?? []
        async let albumsTask = (try? searchAlbums(query: trimmed, limit: 12)) ?? []
        async let artistsTask = (try? searchArtists(query: trimmed, limit: 8)) ?? []

        let (songs, albums, artists) = await (songsTask, albumsTask, artistsTask)
        return SearchResults(query: trimmed, tracks: songs, albums: albums, artists: artists)
    }

    func searchSongs(query: String, limit: Int = 24) async throws -> [Track] {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return [] }

        let root = try await postMusic(
            endpoint: "search",
            payload: [
                "query": .string(trimmed),
                "params": .string("EgWKAQIIAWoKEAoQAxAEEAkQBQ%3D%3D")
            ]
        )
        var tracks = Self.extractSearchItems(root).compactMap { Self.parseResponsiveTrack($0) }

        if tracks.isEmpty {
            if let fallback = try? await postMusic(endpoint: "search", payload: ["query": .string(trimmed)]) {
                tracks = Self.extractSearchItems(fallback).compactMap { Self.parseResponsiveTrack($0) }
            }
        }

        return Self.dedupTracks(tracks, max: limit)
    }

    func searchAlbums(query: String, limit: Int = 12) async throws -> [AlbumItem] {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return [] }

        let root = try await postMusic(
            endpoint: "search",
            payload: [
                "query": .string(trimmed),
                "params": .string("EgWKAQIYAWoKEAoQAxAEEAkQBQ%3D%3D")
            ]
        )
        var albums = Self.extractSearchItems(root).compactMap { Self.parseResponsiveAlbum($0) }

        if albums.count < 4 {
            if let plRoot = try? await postMusic(
                endpoint: "search",
                payload: [
                    "query": .string(trimmed),
                    "params": .string("EgeKAQQoAEABagwQDhAKEAMQBRAJEAQ%3D")
                ]
            ) {
                albums.append(contentsOf: Self.extractSearchItems(plRoot).compactMap { Self.parseResponsiveAlbum($0) })
            }
        }

        return Self.dedupAlbums(albums, max: limit)
    }

    func searchArtists(query: String, limit: Int = 8) async throws -> [ArtistItem] {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return [] }

        let root = try await postMusic(
            endpoint: "search",
            payload: [
                "query": .string(trimmed),
                "params": .string("EgWKAQIgAWoKEAoQAxAEEAkQBQ%3D%3D")
            ]
        )
        let artists = Self.extractSearchItems(root).compactMap { Self.parseResponsiveArtist($0) }
        return Self.dedupArtists(artists, max: limit)
    }

    // MARK: - Album, Artist, Genre & Radio

    func getAlbumDetail(id: String) async throws -> AlbumDetail {
        let cleanId = id.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleanId.isEmpty else {
            throw InnerTubeError.invalidInput("Geçersiz albüm kimliği")
        }

        let now = Date()
        if let hit = albumCache[cleanId], hit.expiresAt > now {
            return hit.value
        }

        // Handle RDAMVM* radio playlists directly
        if cleanId.hasPrefix("RDAMVM"), cleanId.count > 6 {
            let seed = String(cleanId.dropFirst(6))
            let tracks = try await getRadioTracks(videoId: seed, limit: 30)
            let first = tracks.first
            let detail = AlbumDetail(
                album: AlbumItem(
                    id: cleanId,
                    title: first.map { "\($0.title) Radio" } ?? "Song Radio",
                    artist: first?.artist ?? "Aether Radio",
                    artistId: first?.artistId,
                    artworkUrl: first?.artworkUrl,
                    year: nil,
                    trackCount: tracks.count,
                    description: "Continuous personalized mix"
                ),
                tracks: tracks
            )
            if !tracks.isEmpty {
                cacheAlbum(cleanId, detail)
            }
            return detail
        }

        let browseId: String
        if cleanId.hasPrefix("PL")
            || cleanId.hasPrefix("RDCLAK")
            || cleanId.hasPrefix("OLAK")
            || cleanId.hasPrefix("UU")
            || cleanId.hasPrefix("LL")
            || cleanId.hasPrefix("FL") {
            browseId = "VL\(cleanId)"
        } else {
            browseId = cleanId
        }

        let root: JSONNode
        do {
            root = try await postMusic(endpoint: "browse", payload: ["browseId": .string(browseId)])
        } catch {
            if browseId != cleanId {
                root = try await postMusic(endpoint: "browse", payload: ["browseId": .string(cleanId)])
            } else {
                throw error
            }
        }

        let header = Self.extractBrowseHeader(root)
        let title = header.title ?? "Playlist"
        let artist = header.subtitle ?? "YouTube Music"
        let thumb = header.thumbnail
        var tracks: [Track] = []

        for sec in Self.extractSectionContents(root) {
            let shelf = sec["musicShelfRenderer"] ?? sec["musicPlaylistShelfRenderer"]
            for entry in shelf?["contents"]?.array ?? [] {
                if let mrlir = entry["musicResponsiveListItemRenderer"],
                   let track = Self.parseResponsiveTrack(
                        mrlir,
                        fallbackAlbum: title,
                        fallbackAlbumId: cleanId,
                        fallbackArtwork: thumb
                   ) {
                    tracks.append(track)
                }
            }
        }

        let deduped = Self.dedupTracks(tracks, max: 200)
        let detail = AlbumDetail(
            album: AlbumItem(
                id: cleanId,
                title: title,
                artist: artist,
                artistId: deduped.first?.artistId,
                artworkUrl: thumb ?? deduped.first?.artworkUrl,
                year: nil,
                trackCount: deduped.count,
                description: header.description
            ),
            tracks: deduped
        )
        if !deduped.isEmpty {
            cacheAlbum(cleanId, detail)
        }
        return detail
    }

    func getArtistDetail(id: String) async throws -> ArtistDetail {
        let channelId = id.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !channelId.isEmpty else {
            throw InnerTubeError.invalidInput("Geçersiz sanatçı kimliği")
        }

        let now = Date()
        if let hit = artistCache[channelId], hit.expiresAt > now {
            return hit.value
        }

        let root = try await postMusic(endpoint: "browse", payload: ["browseId": .string(channelId)])
        let header = root.path("header", "musicImmersiveHeaderRenderer")
            ?? root.path("header", "musicVisualHeaderRenderer")
            ?? root.path("header", "musicHeaderRenderer")

        let name = Self.readRunsText(header?["title"]) ?? "Artist"
        let bio = Self.readRunsText(header?["description"])
        let art = Self.pickBestThumbnail(header?.path("thumbnail", "musicThumbnailRenderer", "thumbnail"))

        var tracks: [Track] = []
        var albums: [AlbumItem] = []

        for sec in Self.extractSectionContents(root) {
            if let shelfContents = sec.path("musicShelfRenderer", "contents")?.array {
                for entry in shelfContents {
                    if let mrlir = entry["musicResponsiveListItemRenderer"],
                       let track = Self.parseResponsiveTrack(mrlir, fallbackArtwork: art) {
                        tracks.append(track)
                    }
                }
            }
            if let carouselContents = sec.path("musicCarouselShelfRenderer", "contents")?.array {
                for entry in carouselContents {
                    if let twoRow = entry["musicTwoRowItemRenderer"] {
                        switch Self.parseTwoRow(twoRow) {
                        case .album(let album): albums.append(album)
                        case .track(let track): tracks.append(track)
                        case nil: break
                        }
                    }
                }
            }
        }

        let finalTracks = Self.dedupTracks(tracks, max: 30)
        let finalAlbums = Self.dedupAlbums(albums, max: 24)

        let detail = ArtistDetail(
            artist: ArtistItem(
                id: channelId,
                name: name,
                artworkUrl: art ?? finalTracks.first?.artworkUrl,
                subtitle: nil
            ),
            tracks: finalTracks,
            albums: finalAlbums,
            bio: bio
        )

        if artistCache.count > 60 {
            artistCache = artistCache.filter { $0.value.expiresAt > now }
        }
        artistCache[channelId] = (now.addingTimeInterval(dataTTL), detail)
        return detail
    }

    func getGenrePage(genre: GenreCategory) async throws -> (albums: [AlbumItem], tracks: [Track]) {
        async let albumsTask = (try? searchAlbums(query: genre.query, limit: 18)) ?? []
        async let tracksTask = (try? searchSongs(query: genre.query, limit: 24)) ?? []
        return await (albumsTask, tracksTask)
    }

    func getRadioTracks(videoId: String, limit: Int = 25) async throws -> [Track] {
        let vid = videoId.trimmingCharacters(in: .whitespacesAndNewlines)
        guard Self.isValidVideoId(vid) else {
            throw InnerTubeError.invalidInput("Geçersiz video kimliği")
        }

        let cacheKey = "\(vid):\(limit)"
        let now = Date()
        if let hit = radioCache[cacheKey], hit.expiresAt > now {
            return hit.value
        }

        let root = try await postMusic(
            endpoint: "next",
            payload: [
                "videoId": .string(vid),
                "playlistId": .string("RDAMVM\(vid)"),
                "isAudioOnly": .bool(true)
            ]
        )

        let contents = root.path(
            "contents",
            "singleColumnMusicWatchNextResultsRenderer",
            "tabbedRenderer",
            "watchNextTabbedResultsRenderer",
            "tabs", 0,
            "tabRenderer",
            "content",
            "musicQueueRenderer",
            "content",
            "playlistPanelRenderer",
            "contents"
        )?.array ?? []

        var out: [Track] = []
        for entry in contents {
            guard let item = entry["playlistPanelVideoRenderer"],
                  let itemVid = item["videoId"]?.nonEmptyString else { continue }
            let title = Self.readRunsText(item["title"]) ?? "Track"
            let firstRun = item.path("longBylineText", "runs", 0)
            let artist = firstRun?["text"]?.nonEmptyString
                ?? Self.readRunsText(item["shortBylineText"])
                ?? "Artist"
            let artistId = firstRun?.path("navigationEndpoint", "browseEndpoint", "browseId")?.nonEmptyString
            let durationSec = Self.parseDurationSec(Self.readRunsText(item["lengthText"]))
            let thumb = Self.pickBestThumbnail(item["thumbnail"])
                ?? "https://i.ytimg.com/vi/\(itemVid)/hqdefault.jpg"

            out.append(
                Track(
                    id: "youtube:\(itemVid)",
                    videoId: itemVid,
                    title: title,
                    artist: artist,
                    artistId: artistId,
                    durationSec: durationSec,
                    artworkUrl: thumb
                )
            )
            if out.count >= limit { break }
        }

        let deduped = Self.dedupTracks(out, max: limit)
        if !deduped.isEmpty {
            if radioCache.count > 80 {
                radioCache = radioCache.filter { $0.value.expiresAt > now }
            }
            radioCache[cacheKey] = (now.addingTimeInterval(dataTTL), deduped)
        }
        return deduped
    }

    // MARK: - External Playlist Import (YouTube & Spotify)

    func importExternalPlaylist(urlString: String) async throws -> ImportedPlaylistResult {
        let trimmed = urlString.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            throw InnerTubeError.importFailed("Playlist linki boş olamaz")
        }

        var resolvedUrl = trimmed
        if trimmed.contains("spotify.link/") || trimmed.contains("spoti.fi/") {
            if let shortUrl = URL(string: trimmed) {
                var req = URLRequest(url: shortUrl)
                req.setValue(AetherConfig.webUserAgent, forHTTPHeaderField: "User-Agent")
                if let (_, resp) = try? await session.data(for: req),
                   let finalUrl = resp.url?.absoluteString,
                   !finalUrl.isEmpty {
                    resolvedUrl = finalUrl
                }
            }
        }

        // 1. Spotify playlist or album
        if let spotifyInfo = Self.extractSpotifyTarget(from: resolvedUrl) {
            return try await importSpotifyPlaylist(kind: spotifyInfo.kind, id: spotifyInfo.id)
        }

        // 2. YouTube / YouTube Music playlist URL or raw ID
        if let listId = Self.extractYouTubePlaylistId(from: resolvedUrl) {
            if let detail = try? await getAlbumDetail(id: listId), !detail.tracks.isEmpty {
                let playlist = PlaylistModel(
                    id: "import-\(UUID().uuidString.lowercased())",
                    name: detail.album.title,
                    description: detail.album.description ?? "YouTube Music içe aktarma",
                    tracks: detail.tracks,
                    updatedAtMs: Int64(Date().timeIntervalSince1970 * 1000)
                )
                return ImportedPlaylistResult(
                    playlist: playlist,
                    source: "youtube",
                    totalFound: detail.tracks.count,
                    matchedCount: detail.tracks.count
                )
            }

            // Fallback: scrape public YouTube playlist ytInitialData
            let (title, webTracks) = try await fetchYouTubeWebPlaylist(listId: listId)
            if !webTracks.isEmpty {
                let playlist = PlaylistModel(
                    id: "import-\(UUID().uuidString.lowercased())",
                    name: title,
                    description: "YouTube içe aktarma",
                    tracks: webTracks,
                    updatedAtMs: Int64(Date().timeIntervalSince1970 * 1000)
                )
                return ImportedPlaylistResult(
                    playlist: playlist,
                    source: "youtube",
                    totalFound: webTracks.count,
                    matchedCount: webTracks.count
                )
            }
            throw InnerTubeError.importFailed("Bu YouTube listesinde oynatılabilir şarkı bulunamadı")
        }

        throw InnerTubeError.importFailed("Geçerli bir Spotify veya YouTube oynatma listesi linki girin")
    }

    private func importSpotifyPlaylist(kind: String, id: String) async throws -> ImportedPlaylistResult {
        guard let embedUrl = URL(string: "https://open.spotify.com/embed/\(kind)/\(id)") else {
            throw InnerTubeError.importFailed("Geçersiz Spotify bağlantısı")
        }

        var req = URLRequest(url: embedUrl)
        req.setValue(AetherConfig.webUserAgent, forHTTPHeaderField: "User-Agent")
        req.setValue("en-US,en;q=0.9,tr;q=0.8", forHTTPHeaderField: "Accept-Language")

        let (data, response) = try await session.data(for: req)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            let code = (response as? HTTPURLResponse)?.statusCode ?? 0
            throw InnerTubeError.importFailed("Spotify listesi açılamadı (HTTP \(code))")
        }

        let html = String(data: data, encoding: .utf8) ?? ""
        var title = "Spotify Playlist"
        var description: String? = "Spotify (\(kind)) içe aktarma"
        var trackQueries: [(query: String, durationSec: Double)] = []

        if let nextDataJson = Self.extractNextDataJSON(from: html),
           let root = try? JSONNode.parse(Data(nextDataJson.utf8)),
           let entity = root.path("props", "pageProps", "state", "data", "entity") {
            title = entity["name"]?.nonEmptyString ?? entity["title"]?.nonEmptyString ?? title
            if let sub = entity["subtitle"]?.nonEmptyString {
                let cleanSub = sub.replacingOccurrences(of: "\u{00a0}", with: " ").trimmingCharacters(in: .whitespacesAndNewlines)
                if !cleanSub.isEmpty { description = cleanSub }
            }

            let rawTracks = entity["trackList"]?.array ?? []
            for row in rawTracks.prefix(60) {
                guard let tName = row["title"]?.nonEmptyString else { continue }
                let tSub = (row["subtitle"]?.nonEmptyString ?? "")
                    .replacingOccurrences(of: "\u{00a0}", with: " ")
                    .trimmingCharacters(in: .whitespacesAndNewlines)
                let durMs = row["duration"]?.double ?? 0
                let query = tSub.isEmpty ? tName : "\(tSub) - \(tName)"
                trackQueries.append((query: query, durationSec: durMs > 0 ? round(durMs / 1000.0) : 0))
            }
        }

        // oEmbed fallback for playlist title if embed HTML didn't carry it
        if trackQueries.isEmpty {
            if let oembedTitle = await fetchSpotifyOEmbedTitle(kind: kind, id: id) {
                title = oembedTitle
            }
            throw InnerTubeError.importFailed("Spotify liste içeriği okunamadı (liste gizli veya boş olabilir)")
        }

        let totalFound = trackQueries.count
        var matched: [Track] = []
        let batchSize = 5

        for start in stride(from: 0, to: trackQueries.count, by: batchSize) {
            let end = min(start + batchSize, trackQueries.count)
            let batch = Array(trackQueries[start..<end])

            let batchResults: [Track] = await withTaskGroup(of: (Int, Track?).self) { group in
                for (offset, item) in batch.enumerated() {
                    group.addTask {
                        let found = (try? await self.searchSongs(query: item.query, limit: 1))?.first
                        guard var track = found else { return (offset, nil) }
                        if track.durationSec <= 0 && item.durationSec > 0 {
                            track.durationSec = item.durationSec
                        }
                        return (offset, track)
                    }
                }

                var ordered: [(Int, Track)] = []
                for await (idx, track) in group {
                    if let track { ordered.append((idx, track)) }
                }
                return ordered.sorted { $0.0 < $1.0 }.map(\.1)
            }
            matched.append(contentsOf: batchResults)
        }

        let distinct = Self.dedupTracks(matched, max: 100)
        guard !distinct.isEmpty else {
            throw InnerTubeError.importFailed("Spotify şarkıları YouTube Music'te eşleştirilemedi")
        }

        let playlist = PlaylistModel(
            id: "import-\(UUID().uuidString.lowercased())",
            name: title,
            description: description,
            tracks: distinct,
            updatedAtMs: Int64(Date().timeIntervalSince1970 * 1000)
        )
        return ImportedPlaylistResult(
            playlist: playlist,
            source: "spotify",
            totalFound: totalFound,
            matchedCount: distinct.count
        )
    }

    private func fetchSpotifyOEmbedTitle(kind: String, id: String) async -> String? {
        let encoded = Self.urlEncode("https://open.spotify.com/\(kind)/\(id)")
        guard let url = URL(string: "https://open.spotify.com/oembed?url=\(encoded)") else { return nil }
        var req = URLRequest(url: url)
        req.setValue(AetherConfig.webUserAgent, forHTTPHeaderField: "User-Agent")
        guard let (data, resp) = try? await session.data(for: req),
              let http = resp as? HTTPURLResponse,
              (200..<300).contains(http.statusCode),
              let node = try? JSONNode.parse(data) else {
            return nil
        }
        return node["title"]?.nonEmptyString
    }

    private func fetchYouTubeWebPlaylist(listId: String) async throws -> (String, [Track]) {
        let clean = listId.hasPrefix("VL") ? String(listId.dropFirst(2)) : listId
        guard let url = URL(string: "https://www.youtube.com/playlist?list=\(Self.urlEncode(clean))") else {
            throw InnerTubeError.importFailed("Geçersiz YouTube playlist bağlantısı")
        }
        var req = URLRequest(url: url)
        req.setValue(AetherConfig.webUserAgent, forHTTPHeaderField: "User-Agent")
        req.setValue("en-US,en;q=0.9", forHTTPHeaderField: "Accept-Language")

        let (data, _) = try await session.data(for: req)
        let html = String(data: data, encoding: .utf8) ?? ""
        guard let initialData = Self.extractYtInitialData(from: html) else {
            throw InnerTubeError.importFailed("YouTube playlist verisi okunamadı")
        }

        let title = initialData.path("metadata", "playlistMetadataRenderer", "title")?.nonEmptyString ?? "Imported Playlist"
        var tracks: [Track] = []
        Self.collectPlaylistVideoRenderers(initialData, albumTitle: title, out: &tracks, limit: 200)
        return (title, Self.dedupTracks(tracks, max: 200))
    }

    // MARK: - Audio Stream Resolution (VISIONOS -> ANDROID_VR + Visitor Refresh Retry)

    func resolveStreamUrl(videoId: String, quality: AudioQuality, forceRefresh: Bool = false) async throws -> ResolvedStream {
        let vid = videoId.trimmingCharacters(in: .whitespacesAndNewlines)
        guard Self.isValidVideoId(vid) else {
            throw InnerTubeError.invalidInput("Geçersiz video kimliği: \(vid)")
        }

        let cacheKey = "\(vid):\(quality.apiValue)"
        let now = Date()
        if !forceRefresh, let hit = streamCache[cacheKey], hit.expiresAt > now {
            return hit.value
        }

        var visitor = await ensureVisitorData()
        var lastError: String = "Ses akışı çözülemedi"

        // Pass 0: VISIONOS -> ANDROID_VR
        for clientKind in [PlayerClientKind.visionOS, PlayerClientKind.androidVR] {
            do {
                let resolved = try await resolveWithClient(videoId: vid, quality: quality, visitorData: visitor, kind: clientKind)
                storeStreamCache(cacheKey, resolved)
                return resolved
            } catch {
                lastError = error.localizedDescription
            }
        }

        // Pass 1: refresh 48-byte visitorData once and retry VISIONOS
        visitor = await refreshVisitorData()
        do {
            let resolved = try await resolveWithClient(videoId: vid, quality: quality, visitorData: visitor, kind: .visionOS)
            storeStreamCache(cacheKey, resolved)
            return resolved
        } catch {
            lastError = error.localizedDescription
        }

        throw InnerTubeError.streamUnavailable(lastError)
    }

    private func storeStreamCache(_ key: String, _ stream: ResolvedStream) {
        let now = Date()
        if streamCache.count > 250 {
            streamCache = streamCache.filter { $0.value.expiresAt > now }
        }
        streamCache[key] = (now.addingTimeInterval(streamTTL), stream)
    }

    private enum PlayerClientKind: Sendable {
        case visionOS
        case androidVR

        var userAgent: String {
            switch self {
            case .visionOS: return AetherConfig.visionOsUserAgent
            case .androidVR: return AetherConfig.androidVrUserAgent
            }
        }

        var clientNameId: String {
            switch self {
            case .visionOS: return "101"
            case .androidVR: return "28"
            }
        }

        var clientVersion: String {
            switch self {
            case .visionOS: return "1.02"
            case .androidVR: return "1.65.10"
            }
        }
    }

    private func fetchPlayerJSON(videoId: String, visitorData: String?, kind: PlayerClientKind) async throws -> JSONNode {
        guard let url = URL(string: "https://www.youtube.com/youtubei/v1/player?prettyPrint=false") else {
            throw InnerTubeError.invalidResponse("Geçersiz player URL")
        }

        var clientObj: [String: Any]
        switch kind {
        case .visionOS:
            clientObj = [
                "clientName": "VISIONOS",
                "clientVersion": "1.02",
                "deviceMake": "Apple",
                "deviceModel": "RealityDevice17,1",
                "osName": "visionOS",
                "osVersion": "26.5.23O471",
                "userAgent": kind.userAgent,
                "hl": "en"
            ]
        case .androidVR:
            clientObj = [
                "clientName": "ANDROID_VR",
                "clientVersion": "1.65.10",
                "deviceMake": "Oculus",
                "deviceModel": "Quest 3",
                "androidSdkVersion": 32,
                "osName": "Android",
                "osVersion": "12L",
                "userAgent": kind.userAgent,
                "hl": "en"
            ]
        }

        if let visitorData, !visitorData.isEmpty {
            clientObj["visitorData"] = visitorData
        }

        let body: [String: Any] = [
            "videoId": videoId,
            "context": ["client": clientObj],
            "contentCheckOk": true,
            "racyCheckOk": true,
            "playbackContext": [
                "contentPlaybackContext": [
                    "html5Preference": "HTML5_PREF_WANTS"
                ]
            ]
        ]

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = 14
        req.httpBody = try JSONSerialization.data(withJSONObject: body)
        req.setValue(kind.userAgent, forHTTPHeaderField: "User-Agent")
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue(kind.clientNameId, forHTTPHeaderField: "X-YouTube-Client-Name")
        req.setValue(kind.clientVersion, forHTTPHeaderField: "X-YouTube-Client-Version")
        if let visitorData, !visitorData.isEmpty {
            req.setValue(visitorData, forHTTPHeaderField: "X-Goog-Visitor-Id")
        }

        let (data, response) = try await session.data(for: req)
        guard let http = response as? HTTPURLResponse else {
            throw InnerTubeError.invalidResponse("Geçersiz HTTP yanıtı")
        }
        guard (200..<300).contains(http.statusCode) else {
            throw InnerTubeError.httpError(endpoint: "player", statusCode: http.statusCode)
        }
        return try JSONNode.parse(data)
    }

    private func resolveWithClient(
        videoId: String,
        quality: AudioQuality,
        visitorData: String?,
        kind: PlayerClientKind
    ) async throws -> ResolvedStream {
        let root = try await fetchPlayerJSON(videoId: videoId, visitorData: visitorData, kind: kind)

        if let status = root.path("playabilityStatus", "status")?.nonEmptyString,
           status != "OK" && status != "CONTENT_CHECK_REQUIRED" {
            let reason = root.path("playabilityStatus", "reason")?.nonEmptyString ?? status
            throw InnerTubeError.streamUnavailable("Parça oynatılamıyor: \(reason)")
        }

        guard let sd = root["streamingData"] else {
            throw InnerTubeError.streamUnavailable("streamingData bulunamadı")
        }

        let allFormats = (sd["adaptiveFormats"]?.array ?? []) + (sd["formats"]?.array ?? [])

        // Strictly prefer audio/mp4 AAC-LC (`mp4a.40.2`) for native iOS AVFoundation hardware decoding!
        var candidates = allFormats.filter { fmt in
            let mime = (fmt["mimeType"]?.string ?? "").lowercased()
            let url = fmt["url"]?.nonEmptyString
            return mime.hasPrefix("audio/mp4") && mime.contains("mp4a.40.2") && url != nil
        }

        if candidates.isEmpty {
            candidates = allFormats.filter { fmt in
                let mime = (fmt["mimeType"]?.string ?? "").lowercased()
                let url = fmt["url"]?.nonEmptyString
                return mime.hasPrefix("audio/mp4") && mime.contains("mp4a") && !mime.contains("mp4a.40.5") && url != nil
            }
        }

        if candidates.isEmpty {
            candidates = allFormats.filter { fmt in
                let mime = (fmt["mimeType"]?.string ?? "").lowercased()
                let url = fmt["url"]?.nonEmptyString
                let supported = mime.hasPrefix("audio/mpeg")
                    || (mime.hasPrefix("audio/mp4") && !mime.contains("opus") && !mime.contains("ec-3") && !mime.contains("ac-3"))
                return supported && url != nil
            }
        }

        if candidates.isEmpty {
            candidates = allFormats.filter { fmt in
                let mime = (fmt["mimeType"]?.string ?? "").lowercased()
                let url = fmt["url"]?.nonEmptyString
                return (mime.hasPrefix("audio/mp4") || mime.hasPrefix("video/mp4")) && url != nil
            }
        }

        guard !candidates.isEmpty else {
            throw InnerTubeError.streamUnavailable("iOS AVFoundation uyumlu AAC/MP4 akışı bulunamadı")
        }

        let picked = Self.pickByQuality(candidates, quality: quality)
        guard let streamUrl = picked["url"]?.nonEmptyString else {
            throw InnerTubeError.streamUnavailable("Seçilen ses akışında URL yok")
        }

        let approxMs = picked["approxDurationMs"]?.int64 ?? 0
        let lengthSec = root.path("videoDetails", "lengthSeconds")?.int64 ?? 0
        let durationMs = approxMs > 0 ? approxMs : lengthSec * 1000

        return ResolvedStream(
            url: streamUrl,
            userAgent: kind.userAgent,
            mimeType: picked["mimeType"]?.nonEmptyString ?? "audio/mp4",
            bitrateBps: picked["bitrate"]?.int ?? 128_000,
            durationMs: durationMs
        )
    }

    private static func pickByQuality(_ candidates: [JSONNode], quality: AudioQuality) -> JSONNode {
        let sorted = candidates.sorted { ($0["bitrate"]?.int ?? 0) < ($1["bitrate"]?.int ?? 0) }
        switch quality {
        case .low:
            return sorted.last(where: { ($0["bitrate"]?.int ?? 0) <= 96_000 }) ?? sorted[0]
        case .normal:
            return sorted.last(where: { ($0["bitrate"]?.int ?? 0) <= 160_000 }) ?? sorted[0]
        case .high:
            return sorted.last(where: { ($0["bitrate"]?.int ?? 0) <= 265_000 }) ?? sorted[sorted.count - 1]
        case .best:
            return sorted[sorted.count - 1]
        }
    }

    // MARK: - Canvas Moving Video Extraction

    private struct DirectCanvasProbe: Sendable {
        let videoUrl: String?
        let artworkUrl: String?
        let resolvedTitle: String?
        let resolvedArtist: String?
    }

    func extractCanvas(videoId: String, titleHint: String? = nil, artistHint: String? = nil) async -> CanvasMedia {
        let vid = videoId.trimmingCharacters(in: .whitespacesAndNewlines)
        let fallbackArt = "https://i.ytimg.com/vi/\(vid)/hqdefault.jpg"
        guard Self.isValidVideoId(vid) else {
            return CanvasMedia(videoId: vid, videoUrl: nil, userAgent: AetherConfig.visionOsUserAgent, artworkUrl: fallbackArt)
        }

        let now = Date()
        if let hit = canvasCache[vid], hit.expiresAt > now {
            return hit.value
        }

        let visitor = await ensureVisitorData()
        let direct = await probeMovingCanvas(videoId: vid, visitorData: visitor)

        let result: CanvasMedia
        if let directUrl = direct?.videoUrl {
            result = CanvasMedia(
                videoId: vid,
                videoUrl: directUrl,
                userAgent: AetherConfig.visionOsUserAgent,
                artworkUrl: direct?.artworkUrl ?? fallbackArt
            )
        } else {
            // Topic / Art Track (1:1 static square image) detected — search YouTube Music Videos for official MV/Live
            let qTitle = (titleHint ?? direct?.resolvedTitle ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            let qArtist = (artistHint ?? direct?.resolvedArtist ?? "")
                .replacingOccurrences(of: " - Topic", with: "", options: .caseInsensitive)
                .trimmingCharacters(in: .whitespacesAndNewlines)

            var foundMvUrl: String?
            var mvArt: String?

            if !qTitle.isEmpty,
               let mvId = await searchOfficialMusicVideoId(title: qTitle, artist: qArtist, excludeVideoId: vid),
               let mvProbe = await probeMovingCanvas(videoId: mvId, visitorData: visitor),
               let mvUrl = mvProbe.videoUrl {
                foundMvUrl = mvUrl
                mvArt = mvProbe.artworkUrl
            }

            result = CanvasMedia(
                videoId: vid,
                videoUrl: foundMvUrl,
                userAgent: AetherConfig.visionOsUserAgent,
                artworkUrl: direct?.artworkUrl ?? mvArt ?? fallbackArt
            )
        }

        if canvasCache.count > 120 {
            canvasCache = canvasCache.filter { $0.value.expiresAt > now }
        }
        canvasCache[vid] = (now.addingTimeInterval(streamTTL), result)
        return result
    }

    private func probeMovingCanvas(videoId: String, visitorData: String?) async -> DirectCanvasProbe? {
        guard let root = try? await fetchPlayerJSON(videoId: videoId, visitorData: visitorData, kind: .visionOS) else {
            return nil
        }

        let vd = root["videoDetails"]
        let author = vd?["author"]?.nonEmptyString ?? ""
        let resolvedTitle = vd?["title"]?.nonEmptyString
        let thumb = Self.pickBestThumbnail(vd?["thumbnail"])
        let isTopicArtTrack = author.lowercased().hasSuffix(" - topic")

        var bestUrl: String?
        var bestHeight = 0

        if !isTopicArtTrack, let sd = root["streamingData"] {
            let formats = (sd["adaptiveFormats"]?.array ?? []) + (sd["formats"]?.array ?? [])
            for fmt in formats {
                let mime = (fmt["mimeType"]?.string ?? "").lowercased()
                guard let url = fmt["url"]?.nonEmptyString else { continue }
                let w = fmt["width"]?.int ?? 0
                let h = fmt["height"]?.int ?? 0
                let isSquareArtTrack = w > 0 && h > 0 && abs(w - h) <= 16

                // Strictly prefer H.264 (avc1) non-square moving video 360..720p
                if mime.hasPrefix("video/mp4")
                    && mime.contains("avc1")
                    && (360...720).contains(h)
                    && !isSquareArtTrack
                    && h > bestHeight {
                    bestHeight = h
                    bestUrl = url
                }
            }
        }

        return DirectCanvasProbe(
            videoUrl: bestUrl,
            artworkUrl: thumb,
            resolvedTitle: resolvedTitle,
            resolvedArtist: author.isEmpty ? nil : author
        )
    }

    private func searchOfficialMusicVideoId(title: String, artist: String, excludeVideoId: String) async -> String? {
        let query = [artist, title].filter { !$0.isEmpty }.joined(separator: " ").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !query.isEmpty else { return nil }

        guard let root = try? await postMusic(
            endpoint: "search",
            payload: [
                "query": .string(query),
                "params": .string("EgWKAQIQAWoKEAoQAxAEEAkQBQ%3D%3D")
            ]
        ) else {
            return nil
        }

        let titleLower = title.lowercased()
        let cleanedWords = titleLower
            .replacingOccurrences(of: #"[^\p{L}\p{N}\s]"#, with: " ", options: .regularExpression)
            .split(whereSeparator: \.isWhitespace)
            .map(String.init)
            .filter { $0.count >= 3 }

        for item in Self.extractSearchItems(root).prefix(5) {
            guard let candVid = item.path("playlistItemData", "videoId")?.nonEmptyString,
                  candVid.count >= 6,
                  candVid != excludeVideoId else { continue }

            let candTitle = (Self.readRunsText(
                item.path("flexColumns", 0, "musicResponsiveListItemFlexColumnRenderer", "text")
            ) ?? "").lowercased()

            if (candTitle.contains("karaoke") || candTitle.contains("bağlama") || candTitle.contains("cover"))
                && !titleLower.contains("cover") {
                continue
            }

            let matchesTitle = cleanedWords.isEmpty || cleanedWords.contains { candTitle.contains($0) }
            if matchesTitle {
                return candVid
            }
        }
        return nil
    }

    // MARK: - Synced & Plain Lyrics (LRCLIB)

    func getLyrics(artist: String, title: String, durationSec: Double? = nil) async -> LyricsResult? {
        let cleanArtist = artist
            .components(separatedBy: CharacterSet(charactersIn: ",&"))
            .first?
            .replacingOccurrences(of: #"\s+(?:feat\.?|ft\.?).*$"#, with: "", options: [.regularExpression, .caseInsensitive])
            .trimmingCharacters(in: .whitespacesAndNewlines) ?? artist.trimmingCharacters(in: .whitespacesAndNewlines)

        let strippedTitle = title
            .replacingOccurrences(of: #"\s*[\[(].*?[\])]"#, with: "", options: .regularExpression)
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let cleanTitle = strippedTitle.isEmpty ? title.trimmingCharacters(in: .whitespacesAndNewlines) : strippedTitle

        guard !cleanTitle.isEmpty else { return nil }

        // 1. Direct exact lookup
        var queryParts = [
            "artist_name=\(Self.urlEncode(cleanArtist))",
            "track_name=\(Self.urlEncode(cleanTitle))"
        ]
        if let durationSec, durationSec > 0 {
            queryParts.append("duration=\(Int(durationSec.rounded()))")
        }

        if let directURL = URL(string: "https://lrclib.net/api/get?\(queryParts.joined(separator: "&"))") {
            var req = URLRequest(url: directURL)
            req.setValue("AetherMusicIOS/1.0", forHTTPHeaderField: "User-Agent")
            if let (data, resp) = try? await session.data(for: req),
               let http = resp as? HTTPURLResponse,
               (200..<300).contains(http.statusCode),
               let node = try? JSONNode.parse(data) {
                let parsed = Self.parseLrcLibObject(node)
                if !parsed.isEmpty || parsed.instrumental {
                    return parsed
                }
            }
        }

        // 2. Fuzzy search fallback
        let searchQuery = [cleanArtist, cleanTitle].filter { !$0.isEmpty }.joined(separator: " ")
        if let searchURL = URL(string: "https://lrclib.net/api/search?q=\(Self.urlEncode(searchQuery))") {
            var req = URLRequest(url: searchURL)
            req.setValue("AetherMusicIOS/1.0", forHTTPHeaderField: "User-Agent")
            if let (data, resp) = try? await session.data(for: req),
               let http = resp as? HTTPURLResponse,
               (200..<300).contains(http.statusCode),
               let arrNode = try? JSONNode.parse(data) {
                let items = arrNode.array
                if !items.isEmpty {
                    let chosen = items.first(where: { $0["syncedLyrics"]?.nonEmptyString != nil }) ?? items[0]
                    let parsed = Self.parseLrcLibObject(chosen)
                    if !parsed.isEmpty || parsed.instrumental {
                        return parsed
                    }
                }
            }
        }

        return nil
    }

    private static func parseLrcLibObject(_ node: JSONNode) -> LyricsResult {
        let syncedRaw = node["syncedLyrics"]?.nonEmptyString
        let plain = node["plainLyrics"]?.nonEmptyString
        let instrumental = node["instrumental"]?.bool ?? false

        var lines: [LyricLine] = []
        if let syncedRaw {
            let tagRegex = try? NSRegularExpression(pattern: #"\[(\d{1,3}):(\d{1,2}(?:\.\d{1,3})?)\]"#)
            for rawLine in syncedRaw.components(separatedBy: .newlines) {
                let trimmed = rawLine.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !trimmed.isEmpty, let tagRegex else { continue }
                let nsRange = NSRange(trimmed.startIndex..., in: trimmed)
                let matches = tagRegex.matches(in: trimmed, range: nsRange)
                guard !matches.isEmpty else { continue }

                let textStartIndex: String.Index
                if let lastMatch = matches.last, let swiftRange = Range(lastMatch.range, in: trimmed) {
                    textStartIndex = swiftRange.upperBound
                } else {
                    continue
                }
                let text = String(trimmed[textStartIndex...]).trimmingCharacters(in: .whitespacesAndNewlines)
                guard !text.isEmpty else { continue }

                for match in matches {
                    guard let minRange = Range(match.range(at: 1), in: trimmed),
                          let secRange = Range(match.range(at: 2), in: trimmed),
                          let mins = Int64(trimmed[minRange]),
                          let secs = Double(trimmed[secRange]) else { continue }
                    let timeMs = mins * 60_000 + Int64((secs * 1000.0).rounded())
                    lines.append(LyricLine(timeMs: timeMs, text: text))
                }
            }
            lines.sort { $0.timeMs < $1.timeMs }
        }

        return LyricsResult(synced: lines, plain: plain, instrumental: instrumental)
    }

    // MARK: - InnerTube Transport Helpers

    private enum JSONValue: Sendable {
        case string(String)
        case bool(Bool)
        case int(Int)

        var anyValue: Any {
            switch self {
            case .string(let s): return s
            case .bool(let b): return b
            case .int(let i): return i
            }
        }
    }

    private func postMusic(endpoint: String, payload: [String: JSONValue]) async throws -> JSONNode {
        let visitor = await ensureVisitorData()
        var clientObj: [String: Any] = [
            "clientName": "WEB_REMIX",
            "clientVersion": Self.webRemixVersion,
            "hl": "tr",
            "gl": "TR"
        ]
        if let visitor, !visitor.isEmpty {
            clientObj["visitorData"] = visitor
        }

        var body: [String: Any] = payload.mapValues(\.anyValue)
        body["context"] = ["client": clientObj]

        guard let url = URL(string: "https://music.youtube.com/youtubei/v1/\(endpoint)?prettyPrint=false") else {
            throw InnerTubeError.invalidResponse("Geçersiz InnerTube URL: \(endpoint)")
        }

        let bodyData = try JSONSerialization.data(withJSONObject: body)
        var lastError: Error = InnerTubeError.invalidResponse("InnerTube \(endpoint) isteği başarısız")

        for attempt in 0..<3 {
            var req = URLRequest(url: url)
            req.httpMethod = "POST"
            req.httpBody = bodyData
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.setValue(AetherConfig.webUserAgent, forHTTPHeaderField: "User-Agent")
            req.setValue("67", forHTTPHeaderField: "X-YouTube-Client-Name")
            req.setValue(Self.webRemixVersion, forHTTPHeaderField: "X-YouTube-Client-Version")
            req.setValue("https://music.youtube.com", forHTTPHeaderField: "Origin")
            req.setValue("https://music.youtube.com/", forHTTPHeaderField: "Referer")
            if let visitor, !visitor.isEmpty {
                req.setValue(visitor, forHTTPHeaderField: "X-Goog-Visitor-Id")
            }

            do {
                let (data, response) = try await session.data(for: req)
                guard let http = response as? HTTPURLResponse else {
                    throw InnerTubeError.invalidResponse("Geçersiz HTTP yanıtı")
                }
                if (200..<300).contains(http.statusCode) {
                    return try JSONNode.parse(data)
                }
                lastError = InnerTubeError.httpError(endpoint: endpoint, statusCode: http.statusCode)
            } catch {
                lastError = error
            }

            if attempt < 2 {
                try? await Task.sleep(nanoseconds: UInt64(200_000_000 * (attempt + 1)))
            }
        }

        throw lastError
    }

    private func postMusicBrowseContinuation(continuation: String, visitorOverride: String?) async throws -> JSONNode {
        let visitor: String?
        if let visitorOverride, !visitorOverride.isEmpty {
            visitor = visitorOverride
        } else {
            visitor = await ensureVisitorData()
        }

        var clientObj: [String: Any] = [
            "clientName": "WEB_REMIX",
            "clientVersion": Self.webRemixVersion,
            "hl": "tr",
            "gl": "TR"
        ]
        if let visitor, !visitor.isEmpty {
            clientObj["visitorData"] = visitor
        }

        let enc = Self.urlEncode(continuation)
        guard let url = URL(string: "https://music.youtube.com/youtubei/v1/browse?ctoken=\(enc)&continuation=\(enc)&type=next&prettyPrint=false") else {
            throw InnerTubeError.invalidResponse("Geçersiz continuation URL")
        }

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.httpBody = try JSONSerialization.data(withJSONObject: ["context": ["client": clientObj]])
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue(AetherConfig.webUserAgent, forHTTPHeaderField: "User-Agent")
        req.setValue("67", forHTTPHeaderField: "X-YouTube-Client-Name")
        req.setValue(Self.webRemixVersion, forHTTPHeaderField: "X-YouTube-Client-Version")
        req.setValue("https://music.youtube.com", forHTTPHeaderField: "Origin")
        req.setValue("https://music.youtube.com/", forHTTPHeaderField: "Referer")
        if let visitor, !visitor.isEmpty {
            req.setValue(visitor, forHTTPHeaderField: "X-Goog-Visitor-Id")
        }

        let (data, response) = try await session.data(for: req)
        guard let http = response as? HTTPURLResponse, (200..<300).contains(http.statusCode) else {
            let code = (response as? HTTPURLResponse)?.statusCode ?? 0
            throw InnerTubeError.httpError(endpoint: "browse/continuation", statusCode: code)
        }
        return try JSONNode.parse(data)
    }

    private func cacheAlbum(_ id: String, _ detail: AlbumDetail) {
        let now = Date()
        if albumCache.count > 80 {
            albumCache = albumCache.filter { $0.value.expiresAt > now }
        }
        albumCache[id] = (now.addingTimeInterval(dataTTL), detail)
    }

    // MARK: - JSON Extraction & Parsing Helpers

    private enum TwoRowParsed {
        case track(Track)
        case album(AlbumItem)
    }

    private static func extractContinuationToken(_ root: JSONNode) -> String? {
        root.path(
            "contents", "singleColumnBrowseResultsRenderer", "tabs", 0, "tabRenderer",
            "content", "sectionListRenderer", "continuations", 0, "nextContinuationData", "continuation"
        )?.nonEmptyString
        ?? root.path(
            "continuationContents", "sectionListContinuation", "continuations", 0, "nextContinuationData", "continuation"
        )?.nonEmptyString
    }

    private static func extractContinuationSections(_ root: JSONNode) -> [JSONNode] {
        root.path("continuationContents", "sectionListContinuation", "contents")?.array ?? []
    }

    private static func extractSectionContents(_ root: JSONNode) -> [JSONNode] {
        var out: [JSONNode] = []
        if let arr = root.path("contents", "singleColumnBrowseResultsRenderer", "tabs", 0, "tabRenderer", "content", "sectionListRenderer", "contents")?.array {
            out.append(contentsOf: arr)
        }
        if let arr = root.path("contents", "twoColumnBrowseResultsRenderer", "secondaryContents", "sectionListRenderer", "contents")?.array {
            out.append(contentsOf: arr)
        }
        if let arr = root.path("contents", "twoColumnBrowseResultsRenderer", "tabs", 0, "tabRenderer", "content", "sectionListRenderer", "contents")?.array {
            out.append(contentsOf: arr)
        }
        return out
    }

    private static func extractBrowseHeader(_ root: JSONNode) -> (title: String?, subtitle: String?, thumbnail: String?, description: String?) {
        let header = root.path("header", "musicDetailHeaderRenderer")
            ?? root.path("header", "musicResponsiveHeaderRenderer")
            ?? root.path("header", "musicEditablePlaylistDetailHeaderRenderer", "header", "musicDetailHeaderRenderer")
            ?? root.path("header", "musicEditablePlaylistDetailHeaderRenderer", "header", "musicResponsiveHeaderRenderer")
            ?? root.path("contents", "twoColumnBrowseResultsRenderer", "tabs", 0, "tabRenderer", "content", "sectionListRenderer", "contents", 0, "musicResponsiveHeaderRenderer")

        guard let header else { return (nil, nil, nil, nil) }
        let title = readRunsText(header["title"])
        let subtitle = readRunsText(header["straplineTextOne"]) ?? readRunsText(header["subtitle"])
        let desc = readRunsText(header["description"])
        let thumb = pickBestThumbnail(
            header.path("thumbnail", "musicThumbnailRenderer", "thumbnail")
                ?? header.path("thumbnail", "croppedSquareThumbnailRenderer", "thumbnail")
        )
        return (title, subtitle, thumb, desc)
    }

    private static func extractSearchItems(_ root: JSONNode) -> [JSONNode] {
        let secs = root.path(
            "contents", "tabbedSearchResultsRenderer", "tabs", 0, "tabRenderer",
            "content", "sectionListRenderer", "contents"
        )?.array ?? []

        var out: [JSONNode] = []
        for sec in secs {
            for item in sec.path("musicShelfRenderer", "contents")?.array ?? [] {
                if let mrlir = item["musicResponsiveListItemRenderer"] {
                    out.append(mrlir)
                }
            }
        }
        return out
    }

    private static func parseTwoRow(_ item: JSONNode) -> TwoRowParsed? {
        guard let title = readRunsText(item["title"]) else { return nil }
        let sub = readRunsText(item["subtitle"]) ?? "YouTube Music"
        let thumb = pickBestThumbnail(item.path("thumbnailRenderer", "musicThumbnailRenderer", "thumbnail"))
        let browseId = item.path("navigationEndpoint", "browseEndpoint", "browseId")?.nonEmptyString
        let videoId = item.path("navigationEndpoint", "watchEndpoint", "videoId")?.nonEmptyString

        if let videoId, browseId == nil {
            let artist = sub.components(separatedBy: "•").first?.trimmingCharacters(in: .whitespacesAndNewlines)
            return .track(
                Track(
                    id: "youtube:\(videoId)",
                    videoId: videoId,
                    title: title,
                    artist: (artist?.isEmpty == false ? artist! : sub),
                    artworkUrl: thumb ?? "https://i.ytimg.com/vi/\(videoId)/hqdefault.jpg"
                )
            )
        }

        if let browseId {
            // Filter out artist channels (UC...) and mood/category browse buttons (FE...)
            if browseId.hasPrefix("UC") || browseId.hasPrefix("FE") {
                return nil
            }
            return .album(
                AlbumItem(
                    id: browseId,
                    title: title,
                    artist: sub,
                    artworkUrl: thumb
                )
            )
        }

        return nil
    }

    private static func parseResponsiveTrack(
        _ item: JSONNode,
        fallbackAlbum: String? = nil,
        fallbackAlbumId: String? = nil,
        fallbackArtwork: String? = nil
    ) -> Track? {
        let vid = item.path("playlistItemData", "videoId")?.nonEmptyString
            ?? item.path("overlay", "musicItemThumbnailOverlayRenderer", "content", "musicPlayButtonRenderer", "playNavigationEndpoint", "watchEndpoint", "videoId")?.nonEmptyString
            ?? item.path("flexColumns", 0, "musicResponsiveListItemFlexColumnRenderer", "text", "runs", 0, "navigationEndpoint", "watchEndpoint", "videoId")?.nonEmptyString

        guard let vid else { return nil }

        let cols = item["flexColumns"]?.array ?? []
        let col0 = cols.indices.contains(0) ? cols[0].path("musicResponsiveListItemFlexColumnRenderer", "text") : nil
        let col1 = cols.indices.contains(1) ? cols[1].path("musicResponsiveListItemFlexColumnRenderer", "text") : nil

        let title = readRunsText(col0) ?? "Untitled"
        var artistParts: [String] = []
        var artistId: String?
        var album = fallbackAlbum
        var albumId = fallbackAlbumId
        var durationSec: Double = 0

        if let runs = col1?["runs"]?.array {
            for r in runs {
                let text = (r["text"]?.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
                if text.isEmpty || text == "•" || text == "&" || text == "," { continue }

                if let bId = r.path("navigationEndpoint", "browseEndpoint", "browseId")?.nonEmptyString {
                    if bId.hasPrefix("UC") {
                        if artistId == nil { artistId = bId }
                        artistParts.append(text)
                        continue
                    } else if bId.hasPrefix("MPRE") {
                        album = text
                        albumId = bId
                        continue
                    }
                }

                if isDurationString(text) {
                    durationSec = parseDurationSec(text)
                } else if artistParts.isEmpty && text != "Song" && text != "Video" && text != "Şarkı" {
                    artistParts.append(text)
                }
            }
        }

        if durationSec <= 0, let fixedCols = item["fixedColumns"]?.array {
            for fc in fixedCols {
                if let text = readRunsText(fc.path("musicResponsiveListItemFixedColumnRenderer", "text")),
                   isDurationString(text) {
                    durationSec = parseDurationSec(text)
                    break
                }
            }
        }

        let artist = artistParts.isEmpty ? "Unknown artist" : artistParts.joined(separator: ", ")
        let thumb = pickBestThumbnail(item.path("thumbnail", "musicThumbnailRenderer", "thumbnail"))
            ?? fallbackArtwork
            ?? "https://i.ytimg.com/vi/\(vid)/hqdefault.jpg"

        return Track(
            id: "youtube:\(vid)",
            videoId: vid,
            title: title,
            artist: artist,
            album: album,
            albumId: albumId,
            artistId: artistId,
            durationSec: durationSec,
            artworkUrl: thumb
        )
    }

    private static func parseResponsiveAlbum(_ item: JSONNode) -> AlbumItem? {
        guard let browseId = item.path("navigationEndpoint", "browseEndpoint", "browseId")?.nonEmptyString else {
            return nil
        }
        if browseId.hasPrefix("UC") || browseId.hasPrefix("FE") { return nil }

        let cols = item["flexColumns"]?.array ?? []
        guard cols.indices.contains(0),
              let title = readRunsText(cols[0].path("musicResponsiveListItemFlexColumnRenderer", "text")) else {
            return nil
        }
        let sub = (cols.indices.contains(1) ? readRunsText(cols[1].path("musicResponsiveListItemFlexColumnRenderer", "text")) : nil)
            ?? "YouTube Music"
        let thumb = pickBestThumbnail(item.path("thumbnail", "musicThumbnailRenderer", "thumbnail"))
        let year = sub.components(separatedBy: "•")
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .first { $0.count == 4 && $0.allSatisfy(\.isNumber) }

        return AlbumItem(id: browseId, title: title, artist: sub, artworkUrl: thumb, year: year)
    }

    private static func parseResponsiveArtist(_ item: JSONNode) -> ArtistItem? {
        guard let browseId = item.path("navigationEndpoint", "browseEndpoint", "browseId")?.nonEmptyString else {
            return nil
        }
        let cols = item["flexColumns"]?.array ?? []
        guard cols.indices.contains(0),
              let name = readRunsText(cols[0].path("musicResponsiveListItemFlexColumnRenderer", "text")) else {
            return nil
        }
        let sub = cols.indices.contains(1) ? readRunsText(cols[1].path("musicResponsiveListItemFlexColumnRenderer", "text")) : nil
        let thumb = pickBestThumbnail(item.path("thumbnail", "musicThumbnailRenderer", "thumbnail"))
        return ArtistItem(id: browseId, name: name, artworkUrl: thumb, subtitle: sub)
    }

    private static func readRunsText(_ node: JSONNode?) -> String? {
        guard let node else { return nil }
        if let simple = node["simpleText"]?.nonEmptyString {
            return simple
        }
        let runs = node["runs"]?.array ?? []
        guard !runs.isEmpty else { return nil }
        let joined = runs.compactMap { $0["text"]?.string }.joined().trimmingCharacters(in: .whitespacesAndNewlines)
        return joined.isEmpty ? nil : joined
    }

    private static func pickBestThumbnail(_ container: JSONNode?) -> String? {
        let thumbnails = container?["thumbnails"]?.array ?? []
        var bestUrl: String?
        var bestArea = -1
        for item in thumbnails {
            guard let u = item["url"]?.nonEmptyString else { continue }
            let area = (item["width"]?.int ?? 0) * (item["height"]?.int ?? 0)
            if area >= bestArea {
                bestArea = area
                bestUrl = u
            }
        }
        guard let bestUrl else { return nil }
        if bestUrl.contains("googleusercontent.com") || bestUrl.contains("ggpht.com") {
            let step1 = bestUrl.replacingOccurrences(of: #"=w\d+-h\d+[^?#]*"#, with: "=w544-h544-l90-rj", options: .regularExpression)
            return step1.replacingOccurrences(of: #"=s\d+[^?#]*"#, with: "=s544", options: .regularExpression)
        }
        return bestUrl
    }

    private static func isDurationString(_ text: String) -> Bool {
        text.range(of: #"^\d+:\d+(?::\d+)?$"#, options: .regularExpression) != nil
    }

    private static func parseDurationSec(_ raw: String?) -> Double {
        guard let raw, !raw.isEmpty else { return 0 }
        var total: Double = 0
        for part in raw.trimmingCharacters(in: .whitespacesAndNewlines).split(separator: ":") {
            guard let v = Double(part.trimmingCharacters(in: .whitespaces)) else { return 0 }
            total = total * 60.0 + v
        }
        return total
    }

    private static func isValidVideoId(_ vid: String) -> Bool {
        vid.range(of: #"^[A-Za-z0-9_-]{6,20}$"#, options: .regularExpression) != nil
    }

    private static func dedupTracks(_ list: [Track], max: Int) -> [Track] {
        var seen = Set<String>()
        var out: [Track] = []
        out.reserveCapacity(min(list.count, max))
        for t in list where seen.insert(t.videoId).inserted {
            out.append(t)
            if out.count >= max { break }
        }
        return out
    }

    private static func dedupAlbums(_ list: [AlbumItem], max: Int) -> [AlbumItem] {
        var seen = Set<String>()
        var out: [AlbumItem] = []
        out.reserveCapacity(min(list.count, max))
        for a in list where seen.insert(a.id).inserted {
            out.append(a)
            if out.count >= max { break }
        }
        return out
    }

    private static func dedupArtists(_ list: [ArtistItem], max: Int) -> [ArtistItem] {
        var seen = Set<String>()
        var out: [ArtistItem] = []
        out.reserveCapacity(min(list.count, max))
        for a in list where seen.insert(a.id).inserted {
            out.append(a)
            if out.count >= max { break }
        }
        return out
    }

    private static func extractSpotifyTarget(from url: String) -> (kind: String, id: String)? {
        let pattern = #"open\.spotify\.com/(?:intl-[a-z-]+/)?(playlist|album)/([A-Za-z0-9]+)|spotify:(playlist|album):([A-Za-z0-9]+)"#
        guard let regex = try? NSRegularExpression(pattern: pattern),
              let match = regex.firstMatch(in: url, range: NSRange(url.startIndex..., in: url)) else {
            return nil
        }
        let kindRange = match.range(at: 1).location != NSNotFound ? match.range(at: 1) : match.range(at: 3)
        let idRange = match.range(at: 2).location != NSNotFound ? match.range(at: 2) : match.range(at: 4)
        guard let kR = Range(kindRange, in: url), let iR = Range(idRange, in: url) else { return nil }
        return (String(url[kR]), String(url[iR]))
    }

    private static func extractYouTubePlaylistId(from url: String) -> String? {
        if let regex = try? NSRegularExpression(pattern: #"[?&]list=([A-Za-z0-9_-]+)"#),
           let match = regex.firstMatch(in: url, range: NSRange(url.startIndex..., in: url)),
           let range = Range(match.range(at: 1), in: url) {
            return String(url[range])
        }
        let validPrefixes = ["PL", "VL", "OLAK", "RDCLAK", "UU", "LL", "FL"]
        if validPrefixes.contains(where: { url.hasPrefix($0) }),
           url.range(of: #"^[A-Za-z0-9_-]{10,80}$"#, options: .regularExpression) != nil {
            return url
        }
        return nil
    }

    private static func extractNextDataJSON(from html: String) -> String? {
        let pattern = #"<script id="__NEXT_DATA__"[^>]*>(.*?)</script>"#
        guard let regex = try? NSRegularExpression(pattern: pattern, options: [.dotMatchesLineSeparators]),
              let match = regex.firstMatch(in: html, range: NSRange(html.startIndex..., in: html)),
              let range = Range(match.range(at: 1), in: html) else {
            return nil
        }
        return String(html[range])
    }

    private static func extractYtInitialData(from html: String) -> JSONNode? {
        let marker = "var ytInitialData = "
        guard let markerRange = html.range(of: marker) else { return nil }
        let slice = html[markerRange.upperBound...]
        let bytes = Array(slice.utf8)

        var depth = 0
        var inString = false
        var escaped = false
        for (i, b) in bytes.enumerated() {
            if inString {
                if escaped {
                    escaped = false
                } else if b == 0x5C { // '\'
                    escaped = true
                } else if b == 0x22 { // '"'
                    inString = false
                }
                continue
            }
            if b == 0x22 {
                inString = true
            } else if b == 0x7B { // '{'
                depth += 1
            } else if b == 0x7D { // '}'
                depth -= 1
                if depth == 0 {
                    let jsonData = Data(bytes[0...i])
                    return try? JSONNode.parse(jsonData)
                }
            }
        }
        return nil
    }

    private static func collectPlaylistVideoRenderers(
        _ node: JSONNode,
        albumTitle: String,
        out: inout [Track],
        limit: Int
    ) {
        if out.count >= limit { return }
        if let dict = node.raw as? [String: Any] {
            if let pvrRaw = dict["playlistVideoRenderer"] {
                let pvr = JSONNode(pvrRaw)
                if let vid = pvr["videoId"]?.nonEmptyString, isValidVideoId(vid) {
                    let title = readRunsText(pvr["title"]) ?? "Untitled"
                    let artist = readRunsText(pvr["shortBylineText"]) ?? "YouTube"
                    let dur = pvr["lengthSeconds"]?.double ?? 0
                    let thumb = pickBestThumbnail(pvr["thumbnail"]) ?? "https://i.ytimg.com/vi/\(vid)/hqdefault.jpg"
                    out.append(
                        Track(
                            id: "youtube:\(vid)",
                            videoId: vid,
                            title: title,
                            artist: artist,
                            album: albumTitle,
                            durationSec: dur,
                            artworkUrl: thumb
                        )
                    )
                }
            }
            for (_, v) in dict where !(v is NSNull) {
                if out.count >= limit { return }
                collectPlaylistVideoRenderers(JSONNode(v), albumTitle: albumTitle, out: &out, limit: limit)
            }
        } else if let arr = node.raw as? [Any] {
            for v in arr where !(v is NSNull) {
                if out.count >= limit { return }
                collectPlaylistVideoRenderers(JSONNode(v), albumTitle: albumTitle, out: &out, limit: limit)
            }
        }
    }

    private static func urlEncode(_ value: String) -> String {
        var allowed = CharacterSet.urlQueryAllowed
        allowed.remove(charactersIn: "+&=?/#;:@$,!")
        return value.addingPercentEncoding(withAllowedCharacters: allowed) ?? value
    }
}

// MARK: - Lightweight Sendable JSON Wrapper

private struct JSONNode: @unchecked Sendable {
    let raw: Any

    init(_ raw: Any) {
        self.raw = raw
    }

    static func parse(_ data: Data) throws -> JSONNode {
        let obj = try JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed])
        return JSONNode(obj)
    }

    subscript(_ key: String) -> JSONNode? {
        guard let dict = raw as? [String: Any], let val = dict[key], !(val is NSNull) else { return nil }
        return JSONNode(val)
    }

    subscript(_ index: Int) -> JSONNode? {
        guard let arr = raw as? [Any], index >= 0, index < arr.count else { return nil }
        let val = arr[index]
        return (val is NSNull) ? nil : JSONNode(val)
    }

    func path(_ components: Any...) -> JSONNode? {
        var cur: JSONNode? = self
        for component in components {
            if let key = component as? String {
                cur = cur?[key]
            } else if let idx = component as? Int {
                cur = cur?[idx]
            } else {
                return nil
            }
            if cur == nil { return nil }
        }
        return cur
    }

    var string: String? { raw as? String }

    var nonEmptyString: String? {
        guard let s = raw as? String else { return nil }
        let trimmed = s.trimmingCharacters(in: .whitespacesAndNewlines)
        return (trimmed.isEmpty || trimmed == "null") ? nil : trimmed
    }

    var int: Int? {
        if let v = raw as? Int { return v }
        if let v = raw as? NSNumber { return v.intValue }
        if let s = raw as? String { return Int(s) }
        return nil
    }

    var int64: Int64? {
        if let v = raw as? Int64 { return v }
        if let v = raw as? Int { return Int64(v) }
        if let v = raw as? NSNumber { return v.int64Value }
        if let s = raw as? String { return Int64(s) }
        return nil
    }

    var double: Double? {
        if let v = raw as? Double { return v }
        if let v = raw as? NSNumber { return v.doubleValue }
        if let s = raw as? String { return Double(s) }
        return nil
    }

    var bool: Bool? {
        if let v = raw as? Bool { return v }
        if let v = raw as? NSNumber { return v.boolValue }
        return nil
    }

    var array: [JSONNode] {
        guard let arr = raw as? [Any] else { return [] }
        return arr.compactMap { ($0 is NSNull) ? nil : JSONNode($0) }
    }
}
