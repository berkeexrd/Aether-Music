import Combine
import Foundation

@MainActor
final class LocalLibraryStore: ObservableObject {

    @Published var settings: PlayerAudioSettings
    @Published var likedTracks: [Track]
    @Published var recentTracks: [Track]
    @Published var playlists: [PlaylistModel]
    @Published var searchHistory: [String]
    @Published var authSession: AuthAccountSession?
    @Published var savedPlaybackState: SavedPlaybackState?

    private let directoryURL: URL
    private let encoder: JSONEncoder
    private let decoder: JSONDecoder

    private enum StoreFile: String {
        case settings = "settings.json"
        case likedTracks = "liked_tracks.json"
        case recentTracks = "recent_tracks.json"
        case playlists = "playlists.json"
        case searchHistory = "search_history.json"
        case authSession = "auth_session.json"
        case savedPlaybackState = "playback_state.json"
    }

    init(directoryURL: URL? = nil) {
        let baseDir = directoryURL ?? {
            let appSupport = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
                ?? FileManager.default.temporaryDirectory
            return appSupport.appendingPathComponent("AetherMusic", isDirectory: true)
        }()
        self.directoryURL = baseDir

        let enc = JSONEncoder()
        enc.outputFormatting = [.sortedKeys]
        self.encoder = enc
        self.decoder = JSONDecoder()

        try? FileManager.default.createDirectory(at: baseDir, withIntermediateDirectories: true)

        self.settings = Self.load(StoreFile.settings, from: baseDir, decoder: self.decoder) ?? PlayerAudioSettings()
        self.likedTracks = Self.load(StoreFile.likedTracks, from: baseDir, decoder: self.decoder) ?? []
        self.recentTracks = Self.load(StoreFile.recentTracks, from: baseDir, decoder: self.decoder) ?? []
        self.playlists = Self.load(StoreFile.playlists, from: baseDir, decoder: self.decoder) ?? []
        self.searchHistory = Self.load(StoreFile.searchHistory, from: baseDir, decoder: self.decoder) ?? []
        self.authSession = Self.load(StoreFile.authSession, from: baseDir, decoder: self.decoder)
        self.savedPlaybackState = Self.load(StoreFile.savedPlaybackState, from: baseDir, decoder: self.decoder)
    }

    // MARK: - Likes

    func isLiked(_ trackId: String) -> Bool {
        let normalized = normalizeTrackId(trackId)
        return likedTracks.contains { $0.id == trackId || $0.videoId == trackId || $0.id == normalized }
    }

    @discardableResult
    func toggleLike(_ track: Track) -> Bool {
        if let idx = likedTracks.firstIndex(where: { $0.id == track.id || $0.videoId == track.videoId }) {
            likedTracks.remove(at: idx)
            persist(likedTracks, to: .likedTracks)
            return false
        } else {
            likedTracks.insert(track, at: 0)
            persist(likedTracks, to: .likedTracks)
            return true
        }
    }

    // MARK: - Recents

    func recordRecent(_ track: Track) {
        recentTracks.removeAll { $0.id == track.id || $0.videoId == track.videoId }
        recentTracks.insert(track, at: 0)
        if recentTracks.count > 50 {
            recentTracks = Array(recentTracks.prefix(50))
        }
        persist(recentTracks, to: .recentTracks)
    }

    // MARK: - Search History

    func addSearchHistory(_ query: String) {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        searchHistory.removeAll { $0.caseInsensitiveCompare(trimmed) == .orderedSame }
        searchHistory.insert(trimmed, at: 0)
        if searchHistory.count > 20 {
            searchHistory = Array(searchHistory.prefix(20))
        }
        persist(searchHistory, to: .searchHistory)
    }

    func removeSearchHistory(_ query: String) {
        searchHistory.removeAll { $0.caseInsensitiveCompare(query) == .orderedSame }
        persist(searchHistory, to: .searchHistory)
    }

    func clearSearchHistory() {
        searchHistory.removeAll()
        persist(searchHistory, to: .searchHistory)
    }

    // MARK: - Playlists

    @discardableResult
    func createPlaylist(name: String, description: String? = nil) -> PlaylistModel {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let finalName = trimmed.isEmpty ? "Playlist" : trimmed
        let cleanDesc = description?.trimmingCharacters(in: .whitespacesAndNewlines)
        let playlist = PlaylistModel(
            id: "local-\(UUID().uuidString.lowercased())",
            name: finalName,
            description: (cleanDesc?.isEmpty == false) ? cleanDesc : nil,
            tracks: [],
            updatedAtMs: Self.nowMs(),
            ownerId: authSession?.userId,
            ownerName: authSession?.displayName,
            isPublic: true,
            inviteCode: nil,
            role: "owner",
            collaborators: []
        )
        playlists.insert(playlist, at: 0)
        persist(playlists, to: .playlists)
        return playlist
    }

    func upsertPlaylist(_ playlist: PlaylistModel) {
        if let idx = playlists.firstIndex(where: { $0.id == playlist.id }) {
            playlists[idx] = playlist
        } else {
            playlists.insert(playlist, at: 0)
        }
        persist(playlists, to: .playlists)
    }

    func renamePlaylist(id: String, name: String) {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty,
              let idx = playlists.firstIndex(where: { $0.id == id }) else {
            return
        }
        playlists[idx].name = trimmed
        playlists[idx].updatedAtMs = Self.nowMs()
        persist(playlists, to: .playlists)
    }

    func deletePlaylist(id: String) {
        playlists.removeAll { $0.id == id }
        persist(playlists, to: .playlists)
    }

    func addTrackToPlaylist(playlistId: String, track: Track) {
        guard let idx = playlists.firstIndex(where: { $0.id == playlistId }) else { return }
        if !playlists[idx].tracks.contains(where: { $0.id == track.id || $0.videoId == track.videoId }) {
            playlists[idx].tracks.append(track)
            playlists[idx].updatedAtMs = Self.nowMs()
            persist(playlists, to: .playlists)
        }
    }

    func removeTrackFromPlaylist(playlistId: String, trackId: String) {
        guard let idx = playlists.firstIndex(where: { $0.id == playlistId }) else { return }
        let normalized = normalizeTrackId(trackId)
        playlists[idx].tracks.removeAll {
            $0.id == trackId || $0.videoId == trackId || $0.id == normalized
        }
        playlists[idx].updatedAtMs = Self.nowMs()
        persist(playlists, to: .playlists)
    }

    // MARK: - Cloud Sync Replacement

    func replaceCloudData(likes: [Track], recents: [Track], playlists: [PlaylistModel]) {
        var seenLikes = Set<String>()
        self.likedTracks = likes.filter { seenLikes.insert($0.videoId).inserted }

        var seenRecents = Set<String>()
        self.recentTracks = Array(recents.filter { seenRecents.insert($0.videoId).inserted }.prefix(50))

        var seenPlaylists = Set<String>()
        self.playlists = playlists.filter { seenPlaylists.insert($0.id).inserted }

        persist(self.likedTracks, to: .likedTracks)
        persist(self.recentTracks, to: .recentTracks)
        persist(self.playlists, to: .playlists)
    }

    // MARK: - Settings, Playback & Auth

    func updateSettings(_ transform: (inout PlayerAudioSettings) -> Void) {
        var copy = settings
        transform(&copy)
        settings = copy
        persist(settings, to: .settings)
    }

    func savePlaybackState(_ state: SavedPlaybackState) {
        savedPlaybackState = state
        persist(state, to: .savedPlaybackState)
    }

    func setAuthSession(_ session: AuthAccountSession?) {
        authSession = session
        if let session {
            persist(session, to: .authSession)
        } else {
            removeFile(.authSession)
        }
    }

    // MARK: - Analytics

    func topArtists(limit: Int = 8) -> [TopArtistStat] {
        guard limit > 0 else { return [] }

        struct Bucket {
            var name: String
            var artistId: String?
            var artworkUrl: String?
            var count: Int
        }

        var buckets: [String: Bucket] = [:]
        let combined = recentTracks + likedTracks

        for track in combined {
            let primaryArtist = track.artist
                .components(separatedBy: CharacterSet(charactersIn: ",&•"))
                .first?
                .trimmingCharacters(in: .whitespacesAndNewlines) ?? track.artist.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !primaryArtist.isEmpty,
                  primaryArtist.caseInsensitiveCompare("Artist") != .orderedSame,
                  primaryArtist.caseInsensitiveCompare("Unknown artist") != .orderedSame else {
                continue
            }

            let key: String
            if let aid = track.artistId, !aid.isEmpty {
                key = "id:\(aid)"
            } else {
                key = "name:\(primaryArtist.lowercased())"
            }

            if var existing = buckets[key] {
                existing.count += 1
                if existing.artistId == nil, let aid = track.artistId, !aid.isEmpty {
                    existing.artistId = aid
                }
                if existing.artworkUrl == nil, let art = track.artworkUrl, !art.isEmpty {
                    existing.artworkUrl = art
                }
                buckets[key] = existing
            } else {
                buckets[key] = Bucket(
                    name: primaryArtist,
                    artistId: track.artistId,
                    artworkUrl: track.artworkUrl,
                    count: 1
                )
            }
        }

        return buckets.values
            .sorted { lhs, rhs in
                if lhs.count != rhs.count { return lhs.count > rhs.count }
                return lhs.name.localizedCaseInsensitiveCompare(rhs.name) == .orderedAscending
            }
            .prefix(limit)
            .map {
                TopArtistStat(
                    name: $0.name,
                    artistId: $0.artistId,
                    artworkUrl: $0.artworkUrl,
                    trackCount: $0.count
                )
            }
    }

    // MARK: - Persistence Helpers

    private func fileURL(for file: StoreFile) -> URL {
        directoryURL.appendingPathComponent(file.rawValue, isDirectory: false)
    }

    private func persist<T: Encodable>(_ value: T, to file: StoreFile) {
        let url = fileURL(for: file)
        do {
            try FileManager.default.createDirectory(at: directoryURL, withIntermediateDirectories: true)
            let data = try encoder.encode(value)
            try data.write(to: url, options: [.atomic])
        } catch {
            // Silently ignore disk full / transient sandbox errors to avoid crashing UI
        }
    }

    private func removeFile(_ file: StoreFile) {
        let url = fileURL(for: file)
        try? FileManager.default.removeItem(at: url)
    }

    private static func load<T: Decodable>(_ file: StoreFile, from directory: URL, decoder: JSONDecoder) -> T? {
        let url = directory.appendingPathComponent(file.rawValue, isDirectory: false)
        guard let data = try? Data(contentsOf: url) else { return nil }
        return try? decoder.decode(T.self, from: data)
    }

    private func normalizeTrackId(_ id: String) -> String {
        id.hasPrefix("youtube:") ? id : "youtube:\(id)"
    }

    private static func nowMs() -> Int64 {
        Int64(Date().timeIntervalSince1970 * 1000)
    }
}
