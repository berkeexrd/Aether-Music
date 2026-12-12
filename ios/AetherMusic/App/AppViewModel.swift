import AVFoundation
import Combine
import Foundation
import SwiftUI

enum MainTab: String, CaseIterable, Identifiable {
    case home
    case search
    case library
    case profile

    var id: String { rawValue }
}

enum AppRoute: Hashable {
    case album(AlbumItem)
    case artist(ArtistItem)
    case playlist(String)
    case genre(GenreCategory)
    case likedSongs
    case settings
}

struct ShareRequest: Identifiable {
    let id = UUID()
    let track: Track
    let initialMode: ShareMode
}

@MainActor
final class AppViewModel: ObservableObject {
    let store: LocalLibraryStore
    let repo: MusicRepository
    let audio: AetherAudioEngine
    let connect: ConnectManager
    let jam: JamManager
    let cacheManager: AudioCacheManager

    // Navigation
    @Published var selectedTab: MainTab = .home
    @Published var homePath = NavigationPath()
    @Published var searchPath = NavigationPath()
    @Published var libraryPath = NavigationPath()
    @Published var profilePath = NavigationPath()

    // Home & Personalization
    @Published var homeFeed: HomeFeed?
    @Published var isLoadingHome: Bool = false
    @Published var homeError: String?
    @Published var selectedMood: String?
    @Published var homeShortcuts: [HomeShortcut] = []
    @Published var ambientAccent: Color = Color(hex: 0x3E2D6B)

    // Search
    @Published var searchQuery: String = ""
    @Published var searchResults: SearchResults?
    @Published var isSearching: Bool = false

    // Detail Caches
    @Published var albumDetails: [String: AlbumDetail] = [:]
    @Published var loadingAlbumIds: Set<String> = []
    @Published var artistDetails: [String: ArtistDetail] = [:]
    @Published var loadingArtistIds: Set<String> = []
    @Published var genreResults: [String: SearchResults] = [:]
    @Published var loadingGenreIds: Set<String> = []

    // Profile & Social
    @Published var friends: [FriendActivity] = []
    @Published var userSearchResults: [FriendActivity] = []
    @Published var isAuthBusy: Bool = false
    @Published var authError: String?
    @Published var authInfoMessage: String?

    // NowPlaying, Lyrics, Canvas & Overlays
    @Published var showNowPlaying: Bool = false
    @Published var showEqualizer: Bool = false
    @Published var showDevicesSheet: Bool = false
    @Published var optionsTrack: Track?
    @Published var optionsPlaylistContextId: String?
    @Published var shareRequest: ShareRequest?
    @Published var isImportingPlaylist: Bool = false

    @Published var currentLyrics: LyricsResult?
    @Published var isLoadingLyrics: Bool = false
    @Published var currentCanvas: CanvasMedia?

    // Spotify Connect Live Banner Latch
    @Published var latchedRemoteDeviceId: String?

    // Cache stats & Toasts
    @Published var usedCacheBytes: Int64 = 0
    @Published var toastMessage: String?
    @Published var toastIsError: Bool = false

    private var cancellables = Set<AnyCancellable>()
    private var searchDebounceTask: Task<Void, Never>?
    private var presenceHeartbeatTask: Task<Void, Never>?
    private var toastDismissTask: Task<Void, Never>?
    private var lyricsTask: Task<Void, Never>?
    private var canvasTask: Task<Void, Never>?
    private var hasBooted = false

    var strings: UiStrings {
        UiStrings.for(store.settings.language)
    }

    var likedIds: Set<String> {
        Set(store.likedTracks.map(\.id))
    }

    var activeOutputName: String {
        let route = AVAudioSession.sharedInstance().currentRoute
        return route.outputs.first?.portName ?? "iPhone"
    }

    var activeRemoteConnectDevice: ConnectDeviceInfo? {
        guard !audio.isPlaying else { return nil }
        if let playing = connect.devices.first(where: { $0.playing && $0.track != nil }) {
            return playing
        }
        if let latched = latchedRemoteDeviceId {
            return connect.devices.first(where: { $0.deviceId == latched && $0.track != nil })
        }
        return nil
    }

    init() {
        let store = LocalLibraryStore()
        let cache = AudioCacheManager.shared
        let repo = MusicRepository(store: store)
        let audio = AetherAudioEngine(cacheManager: cache)
        let connect = ConnectManager()
        let jam = JamManager()

        self.store = store
        self.repo = repo
        self.audio = audio
        self.connect = connect
        self.jam = jam
        self.cacheManager = cache

        bindChildObservables()
        wireCallbacks()
    }

    private func bindChildObservables() {
        store.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)
        audio.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)
        connect.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)
        jam.objectWillChange
            .sink { [weak self] _ in self?.objectWillChange.send() }
            .store(in: &cancellables)

        // Latch active remote device so pausing it remotely keeps the banner visible for 1-tap resume
        connect.$devices
            .sink { [weak self] devs in
                guard let self else { return }
                if !self.audio.isPlaying, let playing = devs.first(where: { $0.playing && $0.track != nil }) {
                    self.latchedRemoteDeviceId = playing.deviceId
                }
            }
            .store(in: &cancellables)

        audio.$isPlaying
            .sink { [weak self] playing in
                guard let self else { return }
                if playing {
                    self.latchedRemoteDeviceId = nil
                }
                self.connect.updatePresence()
            }
            .store(in: &cancellables)

        audio.$errorMessage
            .compactMap { $0 }
            .sink { [weak self] msg in
                self?.showToast(msg, isError: true)
                self?.audio.clearError()
            }
            .store(in: &cancellables)
    }

    private func wireCallbacks() {
        audio.applySettings(store.settings)

        audio.streamResolver = { [weak self] videoId, forceRefresh in
            guard let self else { throw InnerTubeError.streamUnavailable("App deallocated") }
            return try await self.repo.resolveStream(videoId: videoId, forceRefresh: forceRefresh)
        }

        audio.radioFetcher = { [weak self] videoId in
            guard let self else { return [] }
            return try await self.repo.getRadioTracks(videoId)
        }

        audio.onTrackStarted = { [weak self] track in
            guard let self else { return }
            Task { @MainActor in
                await self.repo.recordRecentSynced(track, positionSec: 0)
                await self.updateAmbientAccent(for: track)
                self.loadLyricsAndCanvas(for: track)
                self.connect.updatePresence()
                if self.jam.isHost {
                    self.jam.broadcastCurrentState()
                }
            }
        }

        audio.onPlaybackStateChanged = { [weak self] _, _, _ in
            guard let self else { return }
            self.connect.updatePresence()
            if self.jam.isHost {
                self.jam.broadcastCurrentState()
            }
        }

        audio.onPersistPlayback = { [weak self] saved, pushCloud in
            guard let self else { return }
            self.store.savePlaybackState(saved)
            if pushCloud, saved.currentIndex < saved.queue.count {
                let tr = saved.queue[saved.currentIndex]
                Task { @MainActor in
                    await self.repo.recordRecentSynced(tr, positionSec: saved.positionSec)
                }
            }
        }

        connect.playbackProvider = { [weak self] in
            guard let self else { return (nil, 0, false) }
            return (self.audio.currentTrack, self.audio.progressSec, self.audio.isPlaying)
        }

        connect.onIncomingTransfer = { [weak self] track, positionSec, playing in
            guard let self else { return }
            self.audio.playQueue([track], startIndex: 0, startPositionSec: positionSec)
            if !playing {
                self.audio.pause()
            }
            self.showToast("Aktarıldı: \(track.title)")
        }

        connect.onIncomingRemoteCommand = { [weak self] action, positionSec in
            guard let self else { return }
            switch action {
            case "toggle_play": self.audio.togglePlayPause()
            case "pause": self.audio.pause()
            case "play", "resume": self.audio.resume()
            case "next": self.audio.skipNext()
            case "prev": self.audio.skipPrev()
            case "seek": self.audio.seek(to: positionSec)
            default: break
            }
        }

        jam.playbackProvider = { [weak self] in
            guard let self else { return (nil, 0, false) }
            return (self.audio.currentTrack, self.audio.progressSec, self.audio.isPlaying)
        }

        jam.onRemoteJamSync = { [weak self] track, positionSec, playing in
            guard let self else { return }
            if self.audio.currentTrack?.videoId == track.videoId {
                if abs(self.audio.progressSec - positionSec) > 2.2 {
                    self.audio.seek(to: positionSec)
                }
                if playing && !self.audio.isPlaying {
                    self.audio.resume()
                } else if !playing && self.audio.isPlaying {
                    self.audio.pause()
                }
            } else {
                self.audio.playQueue([track], startIndex: 0, startPositionSec: positionSec)
                if !playing {
                    self.audio.pause()
                }
            }
        }
    }

    // MARK: - Boot & Lifecycle

    func bootIfNeeded() {
        guard !hasBooted else { return }
        hasBooted = true

        // Restore last listening session paused at exact saved second
        if let saved = store.savedPlaybackState, !saved.queue.isEmpty {
            audio.restoreSavedState(saved)
            if let cur = audio.currentTrack {
                Task { await updateAmbientAccent(for: cur) }
            }
        }

        rebuildHomeShortcuts()
        startPresenceLoop()

        Task { @MainActor in
            await repo.warmup()
            await loadHome(forceRefresh: false)
            await refreshCacheStats()
            if let sess = store.authSession {
                connect.syncUser(sess.userId)
                await repo.syncCloudLibrary()
                rebuildHomeShortcuts()
                applyCloudResumeIfNewer()
                friends = await repo.fetchFriends()
            }
        }
    }

    private func startPresenceLoop() {
        presenceHeartbeatTask?.cancel()
        presenceHeartbeatTask = Task { @MainActor [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 3_000_000_000)
                guard let self else { break }
                if self.audio.isPlaying {
                    self.connect.updatePresence()
                }
            }
        }
    }

    private func applyCloudResumeIfNewer() {
        guard !audio.isPlaying,
              let cloudRecent = store.recentTracks.first,
              let cloudUpdated = cloudRecent.lastUpdatedMs,
              let cloudPos = cloudRecent.lastPosition else {
            return
        }
        let localUpdated = store.savedPlaybackState?.updatedAtMs ?? 0
        if cloudUpdated > localUpdated {
            let state = SavedPlaybackState(
                queue: [cloudRecent],
                currentIndex: 0,
                positionSec: max(0, cloudPos),
                updatedAtMs: cloudUpdated
            )
            store.savePlaybackState(state)
            audio.restoreSavedState(state)
            Task { await updateAmbientAccent(for: cloudRecent) }
        }
    }

    // MARK: - Home & Personalization

    func loadHome(forceRefresh: Bool = false) async {
        isLoadingHome = true
        homeError = nil
        do {
            var feed: HomeFeed
            if let moodId = selectedMood, let genre = defaultGenres.first(where: { $0.id == moodId }) {
                let page = try await repo.getGenrePage(genre)
                feed = HomeFeed(
                    quickPicks: Array(page.tracks.prefix(12)),
                    trending: page.albums,
                    newReleases: [],
                    popular: Array(page.albums.dropFirst(4)),
                    recommended: []
                )
            } else {
                feed = try await repo.getHome(forceRefresh: forceRefresh)
                let recs = await repo.getPersonalizedRecommendations()
                feed.stations = recs.stations
                feed.recommendedTracks = recs.tracks
            }
            homeFeed = feed
            if homeShortcuts.count < 6 {
                rebuildHomeShortcuts()
            }
        } catch {
            homeError = error.localizedDescription
        }
        isLoadingHome = false
    }

    func selectMood(_ moodId: String?) {
        selectedMood = moodId
        Task { await loadHome(forceRefresh: false) }
    }

    func rebuildHomeShortcuts() {
        var list: [HomeShortcut] = []
        if !store.likedTracks.isEmpty {
            list.append(
                HomeShortcut(
                    id: "shortcut-liked",
                    title: strings.likedSongs,
                    artworkUrl: store.likedTracks.first?.artworkUrl,
                    kind: .likedSongs
                )
            )
        }
        for pl in store.playlists.prefix(3) {
            list.append(
                HomeShortcut(
                    id: "shortcut-pl-\(pl.id)",
                    title: pl.name,
                    artworkUrl: pl.artworkUrl,
                    kind: .playlist(id: pl.id)
                )
            )
        }
        for art in store.topArtists(limit: 2) {
            list.append(
                HomeShortcut(
                    id: "shortcut-art-\(art.id)",
                    title: art.name,
                    artworkUrl: art.artworkUrl,
                    kind: .artist(id: art.artistId, name: art.name)
                )
            )
        }
        if let feed = homeFeed {
            for st in feed.stations.prefix(2) where list.count < 8 {
                list.append(
                    HomeShortcut(
                        id: "shortcut-st-\(st.id)",
                        title: st.title,
                        artworkUrl: st.artworkUrl,
                        kind: .station(id: st.id)
                    )
                )
            }
            for tr in feed.quickPicks where list.count < 8 {
                if !list.contains(where: { $0.title == tr.title }) {
                    list.append(
                        HomeShortcut(
                            id: "shortcut-tr-\(tr.id)",
                            title: tr.title,
                            artworkUrl: tr.artworkUrl,
                            kind: .track(tr)
                        )
                    )
                }
            }
        }
        homeShortcuts = Array(list.prefix(8))
    }

    func handleShortcutTap(_ shortcut: HomeShortcut) {
        switch shortcut.kind {
        case .likedSongs:
            pushRoute(.likedSongs)
        case .playlist(let id):
            pushRoute(.playlist(id))
        case .artist(let id, let name):
            if let aid = id, !aid.isEmpty {
                pushRoute(.artist(ArtistItem(id: aid, name: name, artworkUrl: shortcut.artworkUrl)))
            } else {
                selectedTab = .search
                triggerSearch(name, immediate: true)
            }
        case .station(let id):
            pushRoute(.album(AlbumItem(id: id, title: shortcut.title, artist: "Aether Radio", artworkUrl: shortcut.artworkUrl)))
        case .track(let track):
            playTrack(track, in: homeFeed?.quickPicks ?? [track])
        }
    }

    // MARK: - Navigation Helpers

    func pushRoute(_ route: AppRoute) {
        switch selectedTab {
        case .home: homePath.append(route)
        case .search: searchPath.append(route)
        case .library: libraryPath.append(route)
        case .profile: profilePath.append(route)
        }
    }

    func openArtist(id: String, name: String = "", artworkUrl: String? = nil) {
        showNowPlaying = false
        pushRoute(.artist(ArtistItem(id: id, name: name.isEmpty ? "Sanatçı" : name, artworkUrl: artworkUrl)))
    }

    // MARK: - Search

    func triggerSearch(_ query: String, immediate: Bool = false) {
        searchQuery = query
        searchDebounceTask?.cancel()
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty {
            searchResults = nil
            isSearching = false
            return
        }
        if immediate {
            store.addSearchHistory(trimmed)
        }
        searchDebounceTask = Task { @MainActor [weak self] in
            if !immediate {
                try? await Task.sleep(nanoseconds: 350_000_000)
            }
            guard !Task.isCancelled, let self else { return }
            self.isSearching = true
            do {
                let res = try await self.repo.searchAll(trimmed)
                if !Task.isCancelled {
                    self.searchResults = res
                }
            } catch {
                if !Task.isCancelled {
                    self.showToast(error.localizedDescription, isError: true)
                }
            }
            self.isSearching = false
        }
    }

    // MARK: - Details Loading

    func loadAlbumDetailIfNeeded(_ album: AlbumItem) {
        guard albumDetails[album.id] == nil, !loadingAlbumIds.contains(album.id) else { return }
        loadingAlbumIds.insert(album.id)
        Task { @MainActor in
            defer { loadingAlbumIds.remove(album.id) }
            do {
                albumDetails[album.id] = try await repo.getAlbumDetail(album.id)
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    func loadArtistDetailIfNeeded(_ artist: ArtistItem) {
        guard artistDetails[artist.id] == nil, !loadingArtistIds.contains(artist.id) else { return }
        loadingArtistIds.insert(artist.id)
        Task { @MainActor in
            defer { loadingArtistIds.remove(artist.id) }
            do {
                artistDetails[artist.id] = try await repo.getArtistDetail(artist.id)
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    func loadGenreDetailIfNeeded(_ genre: GenreCategory) {
        guard genreResults[genre.id] == nil, !loadingGenreIds.contains(genre.id) else { return }
        loadingGenreIds.insert(genre.id)
        Task { @MainActor in
            defer { loadingGenreIds.remove(genre.id) }
            do {
                let page = try await repo.getGenrePage(genre)
                genreResults[genre.id] = SearchResults(query: genre.query, tracks: page.tracks, albums: page.albums, artists: [])
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    // MARK: - Playback & Seamless Radio

    func playTrack(_ track: Track, in queue: [Track]) {
        if let idx = queue.firstIndex(where: { $0.id == track.id }) {
            audio.playQueue(queue, startIndex: idx)
        } else {
            audio.playTrack(track, in: queue)
        }
    }

    func playAll(_ tracks: [Track], shuffled: Bool) {
        guard !tracks.isEmpty else { return }
        let list = shuffled ? tracks.shuffled() : tracks
        audio.playQueue(list, startIndex: 0)
    }

    func startRadio(from track: Track) {
        showToast("\(track.title) radyosu hazırlanıyor...")
        Task { @MainActor in
            do {
                let radioTracks = try await repo.getRadioTracks(track.videoId)
                guard !radioTracks.isEmpty else {
                    showToast("Radyo şarkısı bulunamadı", isError: true)
                    return
                }
                // Seamless radio: if already playing this track, keep playing without restarting!
                if audio.currentTrack?.videoId == track.videoId {
                    let added = audio.applySeamlessRadio(seedVideoId: track.videoId, radioTracks: radioTracks)
                    showToast("Radyo hazır (\(added) şarkı sıraya eklendi)")
                } else {
                    audio.playQueue(radioTracks, startIndex: 0)
                }
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    func loadLyricsAndCanvas(for track: Track) {
        lyricsTask?.cancel()
        canvasTask?.cancel()
        currentLyrics = nil
        isLoadingLyrics = true
        if currentCanvas?.videoId != track.videoId {
            currentCanvas = nil
        }

        lyricsTask = Task { @MainActor [weak self] in
            guard let self else { return }
            let result = await self.repo.getLyrics(track: track)
            if !Task.isCancelled, self.audio.currentTrack?.id == track.id {
                self.currentLyrics = result
                self.isLoadingLyrics = false
            }
        }

        if store.settings.canvasEnabled {
            canvasTask = Task { @MainActor [weak self] in
                guard let self else { return }
                let canvas = await self.repo.getCanvas(track: track)
                if !Task.isCancelled, self.audio.currentTrack?.id == track.id {
                    self.currentCanvas = canvas
                }
            }
        }
    }

    private func updateAmbientAccent(for track: Track) async {
        let color = await ArtworkColorExtractor.shared.dominantColor(for: track.artworkUrl)
        ambientAccent = color
    }

    // MARK: - Library & Cloud Mutations

    func toggleLike(_ track: Track) {
        Task { @MainActor in
            _ = await repo.toggleLikeSynced(track)
            rebuildHomeShortcuts()
        }
    }

    func createPlaylist(name: String, description: String? = nil) {
        Task { @MainActor in
            do {
                _ = try await repo.createPlaylistSynced(name: name, description: description)
                rebuildHomeShortcuts()
                showToast("Çalma listesi oluşturuldu")
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    func importPlaylist(urlString: String) {
        isImportingPlaylist = true
        Task { @MainActor in
            defer { isImportingPlaylist = false }
            do {
                let res = try await repo.importPlaylistSynced(urlString: urlString)
                rebuildHomeShortcuts()
                showToast("\(res.playlist.name) (\(res.matchedCount) şarkı) içe aktarıldı")
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    func joinPlaylistByCode(_ code: String) {
        Task { @MainActor in
            do {
                let pl = try await repo.joinPlaylistByCodeSynced(code: code)
                rebuildHomeShortcuts()
                showToast("Listeye katılındı: \(pl.name)")
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    func updateSettings(_ next: PlayerAudioSettings) {
        store.updateSettings { $0 = next }
        audio.applySettings(next)
        if !next.canvasEnabled {
            currentCanvas = nil
        } else if let cur = audio.currentTrack, currentCanvas == nil {
            loadLyricsAndCanvas(for: cur)
        }
    }

    func refreshCacheStats() async {
        usedCacheBytes = await cacheManager.usedBytes()
    }

    func clearAudioCache() {
        Task { @MainActor in
            await cacheManager.clearCache()
            await refreshCacheStats()
            showToast("Ses önbelleği temizlendi")
        }
    }

    // MARK: - Auth & Profile

    func signIn(usernameOrEmail: String, password: String) {
        isAuthBusy = true
        authError = nil
        authInfoMessage = nil
        Task { @MainActor in
            defer { isAuthBusy = false }
            do {
                let sess = try await repo.signIn(usernameOrEmail: usernameOrEmail, password: password)
                connect.syncUser(sess.userId)
                rebuildHomeShortcuts()
                applyCloudResumeIfNewer()
                friends = await repo.fetchFriends()
                showToast("Hoş geldin, \(sess.displayName)")
            } catch {
                authError = error.localizedDescription
            }
        }
    }

    func signUp(username: String, password: String, displayName: String, email: String?) {
        isAuthBusy = true
        authError = nil
        authInfoMessage = nil
        Task { @MainActor in
            defer { isAuthBusy = false }
            do {
                let outcome = try await repo.signUp(
                    username: username,
                    password: password,
                    displayName: displayName,
                    email: email
                )
                if outcome.confirmationRequired {
                    authInfoMessage = outcome.infoMessage ?? "E-posta adresini onayladıktan sonra giriş yapabilirsin."
                } else if let sess = outcome.session {
                    connect.syncUser(sess.userId)
                    friends = await repo.fetchFriends()
                    showToast("Hesap oluşturuldu, hoş geldin!")
                }
            } catch {
                authError = error.localizedDescription
            }
        }
    }

    func signOut() {
        connect.disconnect()
        jam.leaveRoom()
        repo.signOut()
        friends = []
        userSearchResults = []
        rebuildHomeShortcuts()
        showToast("Oturum kapatıldı")
    }

    func updateProfile(displayName: String, bio: String, avatarColor: String) {
        Task { @MainActor in
            do {
                try await repo.updateProfile(displayName: displayName, bio: bio, avatarColor: avatarColor)
                showToast("Profil güncellendi")
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    func uploadProfileMedia(kind: String, jpegData: Data) {
        Task { @MainActor in
            do {
                _ = try await repo.uploadProfileImage(kind: kind, jpegData: jpegData)
                showToast(kind == "banner" ? "Kapak fotoğrafı güncellendi" : "Profil fotoğrafı güncellendi")
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    func searchUsers(_ query: String) {
        Task { @MainActor in
            userSearchResults = await repo.searchUsers(query)
        }
    }

    func toggleFollow(_ user: FriendActivity) {
        Task { @MainActor in
            do {
                try await repo.toggleFollow(targetUserId: user.id, follow: !user.isFollowing)
                friends = await repo.fetchFriends()
                if let idx = userSearchResults.firstIndex(where: { $0.id == user.id }) {
                    userSearchResults[idx].isFollowing.toggle()
                }
            } catch {
                showToast(error.localizedDescription, isError: true)
            }
        }
    }

    // MARK: - Toasts

    func showToast(_ message: String, isError: Bool = false) {
        toastDismissTask?.cancel()
        toastMessage = message
        toastIsError = isError
        toastDismissTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 2_800_000_000)
            guard !Task.isCancelled else { return }
            withAnimation(.easeOut(duration: 0.25)) {
                self?.toastMessage = nil
            }
        }
    }
}
