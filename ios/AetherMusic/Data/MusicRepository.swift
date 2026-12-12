import Combine
import Foundation

@MainActor
final class MusicRepository: ObservableObject {

    let store: LocalLibraryStore
    let innerTube: InnerTubeClient
    let supabase: SupabaseClient

    @Published var isSyncingCloud: Bool = false

    private var storeCancellable: AnyCancellable?

    init(
        store: LocalLibraryStore? = nil,
        innerTube: InnerTubeClient = InnerTubeClient(),
        supabase: SupabaseClient = SupabaseClient()
    ) {
        let resolvedStore = store ?? LocalLibraryStore()
        self.store = resolvedStore
        self.innerTube = innerTube
        self.supabase = supabase
        self.storeCancellable = resolvedStore.objectWillChange.sink { [weak self] _ in
            self?.objectWillChange.send()
        }
    }

    // MARK: - Lifecycle & Warmup

    func warmup() async {
        await innerTube.warmup()
        if store.authSession != nil {
            await syncCloudLibrary()
        }
    }

    func activeSession() async -> AuthAccountSession? {
        await activeFreshSession()
    }

    // MARK: - Catalog & Discovery

    func getHome(forceRefresh: Bool = false) async throws -> HomeFeed {
        try await innerTube.getHome(forceRefresh: forceRefresh)
    }

    func getPersonalizedRecommendations() async -> (stations: [AlbumItem], tracks: [Track]) {
        var seeds: [String] = []
        for track in store.recentTracks.prefix(3) where !seeds.contains(track.videoId) {
            seeds.append(track.videoId)
        }
        if seeds.count < 3 {
            for track in store.likedTracks.prefix(3) where !seeds.contains(track.videoId) {
                seeds.append(track.videoId)
                if seeds.count >= 3 { break }
            }
        }
        return await innerTube.getPersonalizedRecommendations(seedVideoIds: seeds)
    }

    func searchAll(_ query: String) async throws -> SearchResults {
        try await innerTube.searchAll(query: query)
    }

    func getAlbumDetail(_ id: String) async throws -> AlbumDetail {
        try await innerTube.getAlbumDetail(id: id)
    }

    func getArtistDetail(_ id: String) async throws -> ArtistDetail {
        try await innerTube.getArtistDetail(id: id)
    }

    func getGenrePage(_ genre: GenreCategory) async throws -> (albums: [AlbumItem], tracks: [Track]) {
        try await innerTube.getGenrePage(genre: genre)
    }

    func getRadioTracks(_ videoId: String, limit: Int = 25) async throws -> [Track] {
        try await innerTube.getRadioTracks(videoId: videoId, limit: limit)
    }

    // MARK: - Playback Stream, Lyrics & Canvas

    func resolveStream(videoId: String, forceRefresh: Bool = false) async throws -> ResolvedStream {
        try await innerTube.resolveStreamUrl(
            videoId: videoId,
            quality: store.settings.audioQuality,
            forceRefresh: forceRefresh
        )
    }

    func getLyrics(track: Track) async -> LyricsResult? {
        await innerTube.getLyrics(
            artist: track.artist,
            title: track.title,
            durationSec: track.durationSec > 0 ? track.durationSec : nil
        )
    }

    func getCanvas(track: Track) async -> CanvasMedia {
        await innerTube.extractCanvas(
            videoId: track.videoId,
            titleHint: track.title,
            artistHint: track.artist
        )
    }

    // MARK: - Cloud Library Sync

    func syncCloudLibrary() async {
        guard let session = await activeFreshSession() else { return }
        isSyncingCloud = true
        defer { isSyncingCloud = false }

        async let profileTask = try? supabase.fetchProfile(token: session.token, userId: session.userId)
        async let likesTask = supabase.fetchLikes(token: session.token, userId: session.userId)
        async let recentsTask = supabase.fetchRecents(token: session.token, userId: session.userId)
        async let playlistsTask = supabase.fetchPlaylists(token: session.token, userId: session.userId)

        let (profile, likes, recents, playlists) = await (profileTask, likesTask, recentsTask, playlistsTask)

        store.replaceCloudData(likes: likes, recents: recents, playlists: playlists)

        if var refreshedProfile = profile {
            refreshedProfile.token = session.token
            refreshedProfile.refreshToken = session.refreshToken
            refreshedProfile.expiresAtMs = session.expiresAtMs
            store.setAuthSession(refreshedProfile)
        }
    }

    // MARK: - Synced Library Mutations

    @discardableResult
    func toggleLikeSynced(_ track: Track) async -> Bool {
        let nowLiked = store.toggleLike(track)
        if var session = await activeFreshSession() {
            await supabase.setLike(token: session.token, userId: session.userId, track: track, liked: nowLiked)
            session.likedCount = store.likedTracks.count
            store.setAuthSession(session)
        }
        return nowLiked
    }

    func recordRecentSynced(_ track: Track, positionSec: Double? = nil) async {
        var updated = track
        if let pos = positionSec, pos.isFinite, pos >= 0 {
            updated.lastPosition = pos
            updated.lastUpdatedMs = Int64(Date().timeIntervalSince1970 * 1000)
        }
        store.recordRecent(updated)
        if let session = await activeFreshSession() {
            await supabase.recordRecent(
                token: session.token,
                userId: session.userId,
                track: updated,
                lastPosition: positionSec
            )
        }
    }

    @discardableResult
    func createPlaylistSynced(name: String, description: String? = nil) async throws -> PlaylistModel {
        if var session = await activeFreshSession() {
            var created = try await supabase.createPlaylist(
                token: session.token,
                userId: session.userId,
                name: name,
                description: description
            )
            created.ownerName = session.displayName
            store.upsertPlaylist(created)
            session.playlistsCount = store.playlists.count
            store.setAuthSession(session)
            return created
        }
        return store.createPlaylist(name: name, description: description)
    }

    func renamePlaylistSynced(id: String, name: String) async throws {
        store.renamePlaylist(id: id, name: name)
        if !id.hasPrefix("local-"), let session = await activeFreshSession() {
            try await supabase.renamePlaylist(token: session.token, playlistId: id, name: name)
        }
    }

    func deletePlaylistSynced(id: String) async throws {
        store.deletePlaylist(id: id)
        if !id.hasPrefix("local-"), var session = await activeFreshSession() {
            try await supabase.deletePlaylist(token: session.token, playlistId: id)
            session.playlistsCount = store.playlists.count
            store.setAuthSession(session)
        }
    }

    func addTrackToPlaylistSynced(playlistId: String, track: Track) async throws {
        store.addTrackToPlaylist(playlistId: playlistId, track: track)
        if !playlistId.hasPrefix("local-"), let session = await activeFreshSession() {
            try await supabase.addTrackToPlaylist(token: session.token, playlistId: playlistId, track: track)
        }
    }

    func removeTrackFromPlaylistSynced(playlistId: String, trackId: String) async throws {
        store.removeTrackFromPlaylist(playlistId: playlistId, trackId: trackId)
        if !playlistId.hasPrefix("local-"), let session = await activeFreshSession() {
            try await supabase.removeTrackFromPlaylist(token: session.token, playlistId: playlistId, trackId: trackId)
        }
    }

    func importPlaylistSynced(urlString: String) async throws -> ImportedPlaylistResult {
        let imported = try await innerTube.importExternalPlaylist(urlString: urlString)

        if var session = await activeFreshSession() {
            var cloudPlaylist = try await supabase.createPlaylist(
                token: session.token,
                userId: session.userId,
                name: imported.playlist.name,
                description: imported.playlist.description
            )
            if !imported.playlist.tracks.isEmpty {
                try await supabase.addTracksToPlaylist(
                    token: session.token,
                    playlistId: cloudPlaylist.id,
                    tracks: imported.playlist.tracks
                )
            }
            cloudPlaylist.tracks = imported.playlist.tracks
            cloudPlaylist.ownerName = session.displayName
            store.upsertPlaylist(cloudPlaylist)
            session.playlistsCount = store.playlists.count
            store.setAuthSession(session)

            return ImportedPlaylistResult(
                playlist: cloudPlaylist,
                source: imported.source,
                totalFound: imported.totalFound,
                matchedCount: imported.matchedCount
            )
        }

        let localPlaylist = PlaylistModel(
            id: "local-\(UUID().uuidString.lowercased())",
            name: imported.playlist.name,
            description: imported.playlist.description,
            tracks: imported.playlist.tracks,
            updatedAtMs: Int64(Date().timeIntervalSince1970 * 1000)
        )
        store.upsertPlaylist(localPlaylist)
        return ImportedPlaylistResult(
            playlist: localPlaylist,
            source: imported.source,
            totalFound: imported.totalFound,
            matchedCount: imported.matchedCount
        )
    }

    func joinPlaylistByCodeSynced(code: String) async throws -> PlaylistModel {
        guard let session = await activeFreshSession() else {
            throw SupabaseError.invalidInput("Davet koduyla katılmak için giriş yapmalısın")
        }
        let joined = try await supabase.joinPlaylistByCode(token: session.token, code: code)
        store.upsertPlaylist(joined)
        return joined
    }

    // MARK: - Authentication & Profile

    func signIn(usernameOrEmail: String, password: String) async throws -> AuthAccountSession {
        let session = try await supabase.signIn(usernameOrEmail: usernameOrEmail, password: password)
        store.setAuthSession(session)
        await syncCloudLibrary()
        return store.authSession ?? session
    }

    func signUp(
        username: String,
        password: String,
        displayName: String,
        email: String? = nil
    ) async throws -> SignUpOutcome {
        let outcome = try await supabase.signUp(
            username: username,
            password: password,
            displayName: displayName,
            email: email
        )
        if let session = outcome.session {
            store.setAuthSession(session)
            await syncCloudLibrary()
        }
        return outcome
    }

    func signOut() {
        store.setAuthSession(nil)
    }

    func updateProfile(displayName: String, bio: String, avatarColor: String) async throws {
        guard var session = await activeFreshSession() else {
            throw SupabaseError.invalidInput("Önce giriş yapmalısın")
        }
        try await supabase.updateProfile(
            token: session.token,
            userId: session.userId,
            displayName: displayName,
            bio: bio,
            avatarColor: avatarColor
        )
        session.displayName = displayName.trimmingCharacters(in: .whitespacesAndNewlines)
        let cleanBio = bio.trimmingCharacters(in: .whitespacesAndNewlines)
        session.bio = cleanBio.isEmpty ? nil : cleanBio
        session.avatarColor = avatarColor.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "#7c5cff" : avatarColor
        store.setAuthSession(session)
    }

    func uploadProfileImage(kind: String, jpegData: Data) async throws -> String {
        guard var session = await activeFreshSession() else {
            throw SupabaseError.invalidInput("Önce giriş yapmalısın")
        }
        let url = try await supabase.uploadProfileImage(
            token: session.token,
            userId: session.userId,
            kind: kind,
            jpegData: jpegData
        )
        if kind.lowercased() == "banner" {
            session.bannerUrl = url
        } else {
            session.avatarUrl = url
        }
        store.setAuthSession(session)
        return url
    }

    // MARK: - Social

    func fetchFriends() async -> [FriendActivity] {
        guard let session = await activeFreshSession() else { return [] }
        return await supabase.fetchFriendActivity(token: session.token, userId: session.userId)
    }

    func searchUsers(_ query: String) async -> [FriendActivity] {
        guard let session = await activeFreshSession() else { return [] }
        return await supabase.searchUsers(token: session.token, currentUserId: session.userId, query: query)
    }

    func toggleFollow(targetUserId: String, follow: Bool) async throws {
        guard var session = await activeFreshSession() else {
            throw SupabaseError.invalidInput("Önce giriş yapmalısın")
        }
        try await supabase.setFollow(
            token: session.token,
            currentUserId: session.userId,
            targetUserId: targetUserId,
            follow: follow
        )
        session.followingCount = max(0, session.followingCount + (follow ? 1 : -1))
        store.setAuthSession(session)
    }

    // MARK: - Internal Session Helper

    private func activeFreshSession() async -> AuthAccountSession? {
        guard let current = store.authSession else { return nil }
        let fresh = await supabase.ensureFreshSession(current)
        if fresh != current {
            store.setAuthSession(fresh)
        }
        return fresh
    }
}
