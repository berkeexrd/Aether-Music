import SwiftUI

struct ContentView: View {
    @EnvironmentObject var vm: AppViewModel

    var body: some View {
        ZStack(alignment: .bottom) {
            // Main Tab Content
            Group {
                switch vm.selectedTab {
                case .home:
                    NavigationStack(path: $vm.homePath) {
                        HomeView(
                            feed: vm.homeFeed,
                            isLoading: vm.isLoadingHome,
                            errorMessage: vm.homeError,
                            selectedMood: vm.selectedMood,
                            homeShortcuts: vm.homeShortcuts,
                            recentlyPlayed: vm.store.recentTracks,
                            playlists: vm.store.playlists,
                            activeTrackId: vm.audio.currentTrack?.id,
                            isPlaying: vm.audio.isPlaying,
                            likedIds: vm.likedIds,
                            ambientTint: vm.ambientAccent,
                            strings: vm.strings,
                            onRefresh: { Task { await vm.loadHome(forceRefresh: true) } },
                            onSelectMood: { vm.selectMood($0) },
                            onTapShortcut: { vm.handleShortcutTap($0) },
                            onPlayTrack: { tr, q in vm.playTrack(tr, in: q) },
                            onMoreTrack: { tr in
                                vm.optionsPlaylistContextId = nil
                                vm.optionsTrack = tr
                            },
                            onOpenAlbum: { alb in vm.pushRoute(.album(alb)) },
                            onOpenPlaylist: { pl in vm.pushRoute(.playlist(pl.id)) }
                        )
                        .navigationDestination(for: AppRoute.self) { route in
                            routeDestination(route)
                        }
                    }

                case .search:
                    NavigationStack(path: $vm.searchPath) {
                        SearchView(
                            query: Binding(
                                get: { vm.searchQuery },
                                set: { vm.triggerSearch($0, immediate: false) }
                            ),
                            results: vm.searchResults,
                            isSearching: vm.isSearching,
                            recentSearches: vm.store.searchHistory,
                            language: vm.store.settings.language,
                            activeTrackId: vm.audio.currentTrack?.id,
                            isPlaying: vm.audio.isPlaying,
                            likedIds: vm.likedIds,
                            strings: vm.strings,
                            onSubmitQuery: { vm.triggerSearch($0, immediate: true) },
                            onSelectHistory: { vm.triggerSearch($0, immediate: true) },
                            onRemoveHistory: { vm.store.removeSearchHistory($0) },
                            onClearHistory: { vm.store.clearSearchHistory() },
                            onPickGenre: { vm.pushRoute(.genre($0)) },
                            onPlayTrack: { tr, q in vm.playTrack(tr, in: q) },
                            onMoreTrack: { tr in
                                vm.optionsPlaylistContextId = nil
                                vm.optionsTrack = tr
                            },
                            onOpenAlbum: { alb in vm.pushRoute(.album(alb)) },
                            onOpenArtist: { art in vm.pushRoute(.artist(art)) }
                        )
                        .navigationDestination(for: AppRoute.self) { route in
                            routeDestination(route)
                        }
                    }

                case .library:
                    NavigationStack(path: $vm.libraryPath) {
                        LibraryView(
                            likedTracks: vm.store.likedTracks,
                            playlists: vm.store.playlists,
                            recentlyPlayed: vm.store.recentTracks,
                            activeTrackId: vm.audio.currentTrack?.id,
                            isPlaying: vm.audio.isPlaying,
                            isImporting: vm.isImportingPlaylist,
                            strings: vm.strings,
                            onCreatePlaylist: { name, desc in vm.createPlaylist(name: name, description: desc) },
                            onImportPlaylist: { url in vm.importPlaylist(urlString: url) },
                            onJoinByCode: { code in vm.joinPlaylistByCode(code) },
                            onDeletePlaylist: { id in
                                Task {
                                    do {
                                        try await vm.repo.deletePlaylistSynced(id: id)
                                        vm.rebuildHomeShortcuts()
                                    } catch {
                                        vm.showToast(error.localizedDescription, isError: true)
                                    }
                                }
                            },
                            onOpenLikedSongs: { vm.pushRoute(.likedSongs) },
                            onOpenPlaylist: { pl in vm.pushRoute(.playlist(pl.id)) },
                            onPlayTrack: { tr, q in vm.playTrack(tr, in: q) },
                            onMoreTrack: { tr in
                                vm.optionsPlaylistContextId = nil
                                vm.optionsTrack = tr
                            }
                        )
                        .navigationDestination(for: AppRoute.self) { route in
                            routeDestination(route)
                        }
                    }

                case .profile:
                    NavigationStack(path: $vm.profilePath) {
                        ProfileView(
                            authSession: vm.store.authSession,
                            likedCount: vm.store.likedTracks.count,
                            playlistsCount: vm.store.playlists.count,
                            topArtists: vm.store.topArtists(limit: 8),
                            friends: vm.friends,
                            userSearchResults: vm.userSearchResults,
                            isAuthBusy: vm.isAuthBusy,
                            authError: vm.authError,
                            authInfoMessage: vm.authInfoMessage,
                            strings: vm.strings,
                            onSignIn: { u, p in vm.signIn(usernameOrEmail: u, password: p) },
                            onSignUp: { u, p, d, e in vm.signUp(username: u, password: p, displayName: d, email: e) },
                            onSignOut: { vm.signOut() },
                            onUpdateProfile: { d, b, c in vm.updateProfile(displayName: d, bio: b, avatarColor: c) },
                            onUploadAvatar: { data in vm.uploadProfileMedia(kind: "avatar", jpegData: data) },
                            onUploadBanner: { data in vm.uploadProfileMedia(kind: "banner", jpegData: data) },
                            onSearchUsers: { vm.searchUsers($0) },
                            onToggleFollow: { vm.toggleFollow($0) },
                            onOpenArtist: { stat in
                                if let aid = stat.artistId, !aid.isEmpty {
                                    vm.pushRoute(.artist(ArtistItem(id: aid, name: stat.name, artworkUrl: stat.artworkUrl)))
                                } else {
                                    vm.selectedTab = .search
                                    vm.triggerSearch(stat.name, immediate: true)
                                }
                            },
                            onOpenSettings: {
                                Task { await vm.refreshCacheStats() }
                                vm.pushRoute(.settings)
                            }
                        )
                        .navigationDestination(for: AppRoute.self) { route in
                            routeDestination(route)
                        }
                    }
                }
            }
            .tint(.white)

            // Bottom Overlay Stack: Connect Live Strip + Floating MiniPlayer + Liquid Glass Tab Dock
            VStack(spacing: 6) {
                if let remote = vm.activeRemoteConnectDevice {
                    ConnectLiveBannerView(
                        device: remote,
                        strings: vm.strings,
                        onTogglePlay: {
                            vm.connect.sendRemoteCommand(targetDeviceId: remote.deviceId, action: "toggle_play")
                        },
                        onNext: {
                            vm.connect.sendRemoteCommand(targetDeviceId: remote.deviceId, action: "next")
                        },
                        onTakeover: {
                            vm.connect.takeOverFrom(remote)
                            vm.showToast("Bu cihaza alındı")
                        },
                        onOpenDevices: { vm.showDevicesSheet = true }
                    )
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                }

                if let current = vm.audio.currentTrack {
                    FloatingMiniPlayer(
                        track: current,
                        isPlaying: vm.audio.isPlaying,
                        isBuffering: vm.audio.isBuffering,
                        isMixing: vm.audio.isMixing,
                        isLiked: vm.likedIds.contains(current.id),
                        currentTime: vm.audio.progressSec,
                        duration: vm.audio.durationSec > 0 ? vm.audio.durationSec : current.durationSec,
                        accentColor: vm.ambientAccent,
                        onExpand: {
                            if vm.currentLyrics == nil && !vm.isLoadingLyrics {
                                vm.loadLyricsAndCanvas(for: current)
                            }
                            vm.showNowPlaying = true
                        },
                        onTogglePlay: { vm.audio.togglePlayPause() },
                        onToggleLike: { vm.toggleLike(current) },
                        onNext: { vm.audio.skipNext() },
                        onPrev: { vm.audio.skipPrev() }
                    )
                }

                LiquidGlassTabDock(
                    selectedTab: $vm.selectedTab,
                    strings: vm.strings
                )
            }
            .padding(.bottom, 4)
            .background(
                LinearGradient(
                    colors: [.clear, Color(hex: 0x09090D, alpha: 0.85), Color(hex: 0x08080B, alpha: 0.98)],
                    startPoint: .top,
                    endPoint: .bottom
                )
                .ignoresSafeArea(edges: .bottom)
            )

            // Toast Banner
            if let toast = vm.toastMessage {
                VStack {
                    HStack(spacing: 10) {
                        Circle()
                            .fill(vm.toastIsError ? AetherTheme.danger : AetherTheme.accentGreen)
                            .frame(width: 8, height: 8)
                        Text(toast)
                            .font(.system(size: 13.5, weight: .semibold))
                            .foregroundColor(.white)
                            .lineLimit(2)
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 11)
                    .background(
                        RoundedRectangle(cornerRadius: 14, style: .continuous)
                            .fill(Color(hex: 0x1A1A26, alpha: 0.96))
                            .overlay(
                                RoundedRectangle(cornerRadius: 14, style: .continuous)
                                    .stroke(
                                        (vm.toastIsError ? AetherTheme.danger : AetherTheme.accentGreen).opacity(0.45),
                                        lineWidth: 1
                                    )
                            )
                    )
                    .shadow(color: .black.opacity(0.45), radius: 14, y: 6)
                    .padding(.horizontal, 20)
                    .padding(.top, 12)
                    Spacer()
                }
                .transition(.move(edge: .top).combined(with: .opacity))
                .zIndex(99)
            }
        }
        .background(AetherTheme.bgVoid.ignoresSafeArea())
        .preferredColorScheme(.dark)
        .task { vm.bootIfNeeded() }
        // Track Options Bottom Sheet
        .sheet(item: $vm.optionsTrack) { track in
            let playlistCtxId = vm.optionsPlaylistContextId
            TrackOptionsSheet(
                track: track,
                strings: vm.strings,
                isLiked: vm.likedIds.contains(track.id),
                playlists: vm.store.playlists,
                onToggleLike: { vm.toggleLike(track) },
                onAddToQueue: {
                    vm.audio.addToQueue([track])
                    vm.showToast("Sıraya eklendi")
                },
                onStartRadio: { vm.startRadio(from: track) },
                onShare: {
                    vm.shareRequest = ShareRequest(track: track, initialMode: .track)
                },
                onAddToPlaylist: { pid in
                    Task {
                        do {
                            try await vm.repo.addTrackToPlaylistSynced(playlistId: pid, track: track)
                            vm.showToast("Listeye eklendi")
                        } catch {
                            vm.showToast(error.localizedDescription, isError: true)
                        }
                    }
                },
                onCreateAndAdd: { name in
                    Task {
                        do {
                            let pl = try await vm.repo.createPlaylistSynced(name: name, description: nil)
                            try await vm.repo.addTrackToPlaylistSynced(playlistId: pl.id, track: track)
                            vm.rebuildHomeShortcuts()
                            vm.showToast("\(name) oluşturuldu ve eklendi")
                        } catch {
                            vm.showToast(error.localizedDescription, isError: true)
                        }
                    }
                },
                onRemoveFromPlaylist: playlistCtxId.map { pid in
                    {
                        Task {
                            do {
                                try await vm.repo.removeTrackFromPlaylistSynced(playlistId: pid, trackId: track.id)
                                vm.showToast("Listeden kaldırıldı")
                            } catch {
                                vm.showToast(error.localizedDescription, isError: true)
                            }
                        }
                    }
                },
                onOpenArtist: track.artistId.map { aid in
                    { _ in vm.openArtist(id: aid, name: track.artist, artworkUrl: track.artworkUrl) }
                }
            )
            .presentationDetents([.medium, .large])
            .presentationDragIndicator(.visible)
        }
        // Full-Screen NowPlaying Player with Video Canvas & Synced Lyrics
        .fullScreenCover(isPresented: $vm.showNowPlaying) {
            if let current = vm.audio.currentTrack {
                NowPlayingView(
                    track: current,
                    queue: vm.audio.queue,
                    currentIndex: vm.audio.currentIndex ?? 0,
                    isPlaying: vm.audio.isPlaying,
                    isBuffering: vm.audio.isBuffering,
                    isMixing: vm.audio.isMixing,
                    currentTime: vm.audio.progressSec,
                    duration: vm.audio.durationSec > 0 ? vm.audio.durationSec : current.durationSec,
                    shuffle: vm.audio.shuffle,
                    repeatMode: vm.audio.repeatMode,
                    isLiked: vm.likedIds.contains(current.id),
                    settings: vm.store.settings,
                    strings: vm.strings,
                    lyrics: vm.currentLyrics,
                    isLoadingLyrics: vm.isLoadingLyrics,
                    canvasMedia: vm.store.settings.canvasEnabled ? vm.currentCanvas : nil,
                    activeOutputName: vm.activeOutputName,
                    activeBitrateKbps: vm.audio.activeBitrateKbps,
                    onDismiss: { vm.showNowPlaying = false },
                    onTogglePlay: { vm.audio.togglePlayPause() },
                    onSeek: { vm.audio.seek(to: $0) },
                    onNext: { vm.audio.skipNext() },
                    onPrev: { vm.audio.skipPrev() },
                    onMixNext: { vm.audio.mixNext() },
                    onToggleShuffle: { vm.audio.toggleShuffle() },
                    onCycleRepeat: { vm.audio.cycleRepeat() },
                    onToggleLike: { vm.toggleLike(current) },
                    onStartRadio: { vm.startRadio(from: current) },
                    onOpenEqualizer: { vm.showEqualizer = true },
                    onOpenDevices: {
                        vm.connect.updatePresence()
                        vm.showDevicesSheet = true
                    },
                    onOpenArtist: { aid in vm.openArtist(id: aid, name: current.artist, artworkUrl: current.artworkUrl) },
                    onJumpQueueIndex: { vm.audio.jumpToQueueIndex($0) },
                    onRemoveQueueIndex: { vm.audio.removeFromQueue(at: $0) },
                    onShare: { mode in
                        vm.shareRequest = ShareRequest(track: current, initialMode: mode)
                    }
                )
                .sheet(isPresented: $vm.showEqualizer) {
                    equalizerSheetContent
                }
                .sheet(isPresented: $vm.showDevicesSheet) {
                    connectAndJamSheetContent
                }
                .fullScreenCover(item: $vm.shareRequest) { req in
                    shareStudioContent(for: req)
                }
            }
        }
        // Sheets when opened outside NowPlaying (e.g. from Settings / Connect Banner / Track Options)
        .sheet(isPresented: Binding(
            get: { vm.showEqualizer && !vm.showNowPlaying },
            set: { if !$0 { vm.showEqualizer = false } }
        )) {
            equalizerSheetContent
        }
        .sheet(isPresented: Binding(
            get: { vm.showDevicesSheet && !vm.showNowPlaying },
            set: { if !$0 { vm.showDevicesSheet = false } }
        )) {
            connectAndJamSheetContent
        }
        .fullScreenCover(item: Binding(
            get: { vm.showNowPlaying ? nil : vm.shareRequest },
            set: { if $0 == nil { vm.shareRequest = nil } }
        )) { req in
            shareStudioContent(for: req)
        }
    }

    // MARK: - Route Destinations

    @ViewBuilder
    private func routeDestination(_ route: AppRoute) -> some View {
        switch route {
        case .album(let album):
            AlbumDetailView(
                album: album,
                detail: vm.albumDetails[album.id],
                isLoading: vm.loadingAlbumIds.contains(album.id),
                activeTrackId: vm.audio.currentTrack?.id,
                isPlaying: vm.audio.isPlaying,
                likedIds: vm.likedIds,
                strings: vm.strings,
                onPlayAll: { shuffled in
                    if let tracks = vm.albumDetails[album.id]?.tracks {
                        vm.playAll(tracks, shuffled: shuffled)
                    }
                },
                onStartRadio: {
                    if let first = vm.albumDetails[album.id]?.tracks.first {
                        vm.startRadio(from: first)
                    }
                },
                onPlayTrack: { tr, q in vm.playTrack(tr, in: q) },
                onMoreTrack: { tr in
                    vm.optionsPlaylistContextId = nil
                    vm.optionsTrack = tr
                },
                onOpenArtist: { aid in vm.openArtist(id: aid, name: album.artist, artworkUrl: album.artworkUrl) }
            )
            .onAppear { vm.loadAlbumDetailIfNeeded(album) }

        case .artist(let artist):
            ArtistDetailView(
                artist: artist,
                detail: vm.artistDetails[artist.id],
                isLoading: vm.loadingArtistIds.contains(artist.id),
                activeTrackId: vm.audio.currentTrack?.id,
                isPlaying: vm.audio.isPlaying,
                likedIds: vm.likedIds,
                strings: vm.strings,
                onPlayAll: { shuffled in
                    if let tracks = vm.artistDetails[artist.id]?.tracks {
                        vm.playAll(tracks, shuffled: shuffled)
                    }
                },
                onStartRadio: {
                    if let first = vm.artistDetails[artist.id]?.tracks.first {
                        vm.startRadio(from: first)
                    }
                },
                onPlayTrack: { tr, q in vm.playTrack(tr, in: q) },
                onMoreTrack: { tr in
                    vm.optionsPlaylistContextId = nil
                    vm.optionsTrack = tr
                },
                onOpenAlbum: { alb in vm.pushRoute(.album(alb)) }
            )
            .onAppear { vm.loadArtistDetailIfNeeded(artist) }

        case .playlist(let playlistId):
            if let playlist = vm.store.playlists.first(where: { $0.id == playlistId }) {
                PlaylistDetailView(
                    playlist: playlist,
                    activeTrackId: vm.audio.currentTrack?.id,
                    isPlaying: vm.audio.isPlaying,
                    likedIds: vm.likedIds,
                    strings: vm.strings,
                    onPlayAll: { shuffled in vm.playAll(playlist.tracks, shuffled: shuffled) },
                    onPlayTrack: { tr, q in vm.playTrack(tr, in: q) },
                    onMoreTrack: { tr in
                        vm.optionsPlaylistContextId = playlist.id
                        vm.optionsTrack = tr
                    },
                    onRemoveTrack: { tr in
                        Task {
                            do {
                                try await vm.repo.removeTrackFromPlaylistSynced(playlistId: playlist.id, trackId: tr.id)
                            } catch {
                                vm.showToast(error.localizedDescription, isError: true)
                            }
                        }
                    },
                    onRename: { newName in
                        Task {
                            do {
                                try await vm.repo.renamePlaylistSynced(id: playlist.id, name: newName)
                                vm.rebuildHomeShortcuts()
                            } catch {
                                vm.showToast(error.localizedDescription, isError: true)
                            }
                        }
                    },
                    onDelete: {
                        Task {
                            do {
                                try await vm.repo.deletePlaylistSynced(id: playlist.id)
                                vm.rebuildHomeShortcuts()
                            } catch {
                                vm.showToast(error.localizedDescription, isError: true)
                            }
                        }
                    }
                )
            } else {
                Text("Çalma listesi bulunamadı")
                    .foregroundColor(AetherTheme.textSecondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(AetherTheme.bgVoid)
            }

        case .genre(let genre):
            GenreDetailView(
                genre: genre,
                results: vm.genreResults[genre.id],
                isLoading: vm.loadingGenreIds.contains(genre.id),
                language: vm.store.settings.language,
                activeTrackId: vm.audio.currentTrack?.id,
                isPlaying: vm.audio.isPlaying,
                likedIds: vm.likedIds,
                strings: vm.strings,
                onPlayAll: { shuffled in
                    if let tracks = vm.genreResults[genre.id]?.tracks {
                        vm.playAll(tracks, shuffled: shuffled)
                    }
                },
                onPlayTrack: { tr, q in vm.playTrack(tr, in: q) },
                onMoreTrack: { tr in
                    vm.optionsPlaylistContextId = nil
                    vm.optionsTrack = tr
                },
                onOpenAlbum: { alb in vm.pushRoute(.album(alb)) }
            )
            .onAppear { vm.loadGenreDetailIfNeeded(genre) }

        case .likedSongs:
            LikedSongsView(
                tracks: vm.store.likedTracks,
                activeTrackId: vm.audio.currentTrack?.id,
                isPlaying: vm.audio.isPlaying,
                strings: vm.strings,
                onPlayAll: { shuffled in vm.playAll(vm.store.likedTracks, shuffled: shuffled) },
                onPlayTrack: { tr, q in vm.playTrack(tr, in: q) },
                onMoreTrack: { tr in
                    vm.optionsPlaylistContextId = nil
                    vm.optionsTrack = tr
                }
            )

        case .settings:
            SettingsView(
                settings: vm.store.settings,
                usedCacheBytes: vm.usedCacheBytes,
                strings: vm.strings,
                onUpdateSettings: { vm.updateSettings($0) },
                onOpenEqualizer: { vm.showEqualizer = true },
                onClearCache: { vm.clearAudioCache() }
            )
            .onAppear { Task { await vm.refreshCacheStats() } }
        }
    }

    // MARK: - Shared Sheet Builders

    @ViewBuilder
    private var equalizerSheetContent: some View {
        EqualizerSheet(
            settings: vm.store.settings,
            strings: vm.strings,
            onToggleEnabled: { en in
                var s = vm.store.settings
                s.eqEnabled = en
                vm.updateSettings(s)
            },
            onToggleBassBoost: { bb in
                var s = vm.store.settings
                s.bassBoost = bb
                vm.updateSettings(s)
            },
            onSelectPreset: { preset in
                var s = vm.store.settings
                s.eqEnabled = true
                s.eqPreset = preset
                s.eqBands = preset.bandsDb
                vm.updateSettings(s)
            },
            onBandChange: { idx, db in
                var s = vm.store.settings
                if idx >= 0 && idx < s.eqBands.count {
                    s.eqBands[idx] = db
                }
                s.eqEnabled = true
                s.eqPreset = .custom
                vm.updateSettings(s)
            }
        )
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
    }

    @ViewBuilder
    private var connectAndJamSheetContent: some View {
        ConnectAndJamSheet(
            strings: vm.strings,
            connectDevices: vm.connect.devices,
            hasActiveTrack: vm.audio.currentTrack != nil,
            jamRoom: vm.jam.room,
            jamStatus: vm.jam.status,
            jamError: vm.jam.errorMessage,
            onRefreshDevices: { vm.connect.updatePresence() },
            onRemoteTogglePlay: { dev in
                vm.connect.sendRemoteCommand(targetDeviceId: dev.deviceId, action: "toggle_play")
            },
            onRemoteNext: { dev in
                vm.connect.sendRemoteCommand(targetDeviceId: dev.deviceId, action: "next")
            },
            onTakeoverDevice: { dev in
                vm.connect.takeOverFrom(dev)
                vm.showDevicesSheet = false
                vm.showToast("Bu cihaza alındı")
            },
            onTransferToDevice: { dev in
                guard let tr = vm.audio.currentTrack else { return }
                let ok = vm.connect.transferTo(
                    targetDeviceId: dev.deviceId,
                    track: tr,
                    positionSec: vm.audio.progressSec
                )
                if ok {
                    vm.audio.pause()
                    vm.showDevicesSheet = false
                    vm.showToast("-> \(dev.name)")
                } else {
                    vm.showToast("Aktarım için giriş yapmalısın", isError: true)
                }
            },
            onCreateJam: {
                let name = vm.store.authSession?.displayName ?? AetherConfig.deviceDisplayName
                vm.jam.createRoom(displayName: name)
            },
            onJoinJam: { code in
                let name = vm.store.authSession?.displayName ?? AetherConfig.deviceDisplayName
                vm.jam.joinRoom(code: code, displayName: name)
            },
            onLeaveJam: { vm.jam.leaveRoom() }
        )
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }

    @ViewBuilder
    private func shareStudioContent(for req: ShareRequest) -> some View {
        let isCurrent = vm.audio.currentTrack?.id == req.track.id
        let resolvedDuration = isCurrent
            ? (vm.audio.durationSec > 0 ? vm.audio.durationSec : req.track.durationSec)
            : req.track.durationSec
        ShareStudioView(
            track: req.track,
            strings: vm.strings,
            language: vm.store.settings.language,
            lyrics: isCurrent ? vm.currentLyrics : nil,
            canvasMedia: isCurrent ? vm.currentCanvas : nil,
            initialMode: req.initialMode,
            currentTime: isCurrent ? vm.audio.progressSec : 0,
            duration: resolvedDuration,
            onFetchLyricsIfMissing: { await vm.repo.getLyrics(track: req.track) },
            onFetchCanvasIfMissing: { await vm.repo.getCanvas(track: req.track) },
            onDismiss: { vm.shareRequest = nil }
        )
    }
}

// MARK: - Liquid Glass Bottom Tab Dock

private struct LiquidGlassTabDock: View {
    @Binding var selectedTab: MainTab
    let strings: UiStrings

    private var tabs: [(MainTab, String, String)] {
        [
            (.home, strings.navHome, "house.fill"),
            (.search, strings.navSearch, "magnifyingglass"),
            (.library, strings.navLibrary, "music.note.list"),
            (.profile, strings.navProfile, "person.fill")
        ]
    }

    var body: some View {
        HStack(spacing: 4) {
            ForEach(tabs, id: \.0) { tab, label, icon in
                let isSelected = selectedTab == tab
                Button {
                    withAnimation(.spring(response: 0.28, dampingFraction: 0.82)) {
                        selectedTab = tab
                    }
                } label: {
                    VStack(spacing: 4) {
                        Image(systemName: icon)
                            .font(.system(size: 19, weight: isSelected ? .bold : .medium))
                        Text(label)
                            .font(.system(size: 10.5, weight: isSelected ? .bold : .medium))
                            .lineLimit(1)
                    }
                    .foregroundColor(isSelected ? .white : AetherTheme.textMuted)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 8)
                    .background(
                        RoundedRectangle(cornerRadius: 20, style: .continuous)
                            .fill(isSelected ? Color.white.opacity(0.10) : .clear)
                    )
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 6)
        .background(
            RoundedRectangle(cornerRadius: 28, style: .continuous)
                .fill(
                    LinearGradient(
                        colors: [Color(hex: 0x1E1E28, alpha: 0.94), Color(hex: 0x121218, alpha: 0.96)],
                        startPoint: .top,
                        endPoint: .bottom
                    )
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 28, style: .continuous)
                        .stroke(
                            LinearGradient(
                                colors: [Color.white.opacity(0.22), Color.white.opacity(0.05)],
                                startPoint: .top,
                                endPoint: .bottom
                            ),
                            lineWidth: 1
                        )
                )
        )
        .shadow(color: .black.opacity(0.45), radius: 16, y: 6)
        .padding(.horizontal, 14)
    }
}
