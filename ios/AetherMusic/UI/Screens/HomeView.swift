import SwiftUI

struct HomeView: View {
    let feed: HomeFeed?
    let isLoading: Bool
    let errorMessage: String?
    let selectedMood: String?
    let homeShortcuts: [HomeShortcut]
    let recentlyPlayed: [Track]
    let playlists: [PlaylistModel]
    let activeTrackId: String?
    let isPlaying: Bool
    let likedIds: Set<String>
    let ambientTint: Color
    let strings: UiStrings

    let onRefresh: () -> Void
    let onSelectMood: (String?) -> Void
    let onTapShortcut: (HomeShortcut) -> Void
    let onPlayTrack: (Track, [Track]) -> Void
    let onMoreTrack: (Track) -> Void
    let onOpenAlbum: (AlbumItem) -> Void
    let onOpenPlaylist: (PlaylistModel) -> Void

    private struct MoodChip: Identifiable {
        let id: String
        let title: String
        let query: String?
    }

    private var moodChips: [MoodChip] {
        [
            MoodChip(id: "all", title: strings.moodAll, query: nil),
            MoodChip(id: "turkish", title: strings.moodTurkish, query: "turkish"),
            MoodChip(id: "chill", title: strings.moodChill, query: "chill"),
            MoodChip(id: "workout", title: strings.moodWorkout, query: "workout"),
            MoodChip(id: "focus", title: strings.moodFocus, query: "focus")
        ]
    }

    private var greetingText: String {
        let hour = Calendar.current.component(.hour, from: Date())
        switch hour {
        case 5..<12: return strings.greetingMorning
        case 12..<18: return strings.greetingAfternoon
        case 18..<23: return strings.greetingEvening
        default: return strings.greetingNight
        }
    }

    var body: some View {
        ZStack(alignment: .top) {
            AetherTheme.bgVoid.ignoresSafeArea()

            // Subtle ambient top wash
            LinearGradient(
                colors: [
                    ambientTint.opacity(0.28),
                    ambientTint.opacity(0.08),
                    AetherTheme.bgVoid.opacity(0)
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            .frame(height: 300)
            .ignoresSafeArea(edges: .top)
            .allowsHitTesting(false)

            ScrollView(.vertical, showsIndicators: false) {
                LazyVStack(alignment: .leading, spacing: AetherTheme.xl) {
                    headerAndMoodBar

                    if let errorMessage, feed == nil && !isLoading {
                        errorCard(errorMessage)
                    }

                    if isLoading && feed == nil {
                        loadingPlaceholder
                    }

                    // 2-Column Stable Spotify Shortcut Grid
                    if !homeShortcuts.isEmpty {
                        shortcutGrid
                    }

                    // Personalized Stations
                    if let stations = feed?.stations, !stations.isEmpty {
                        albumShelf(title: strings.stationsTitle, items: stations)
                    }

                    // Recommended Tracks ("Bunları da sevebilirsin")
                    if let recTracks = feed?.recommendedTracks, !recTracks.isEmpty {
                        recommendedTracksSection(tracks: recTracks)
                    }

                    // Recently Played Horizontal Shelf
                    if !recentlyPlayed.isEmpty {
                        recentTracksShelf(tracks: Array(recentlyPlayed.prefix(12)))
                    }

                    // Your Playlists Horizontal Shelf
                    if !playlists.isEmpty {
                        playlistsShelf
                    }

                    // Real YouTube Music Shelves
                    if let newReleases = feed?.newReleases, !newReleases.isEmpty {
                        albumShelf(title: strings.newReleases, items: newReleases)
                    }

                    if let trending = feed?.trending, !trending.isEmpty {
                        albumShelf(title: strings.trending, items: trending)
                    }

                    if let popular = feed?.popular, !popular.isEmpty {
                        albumShelf(title: strings.popular, items: popular)
                    }

                    if let recommended = feed?.recommended, !recommended.isEmpty {
                        albumShelf(title: strings.recommended, items: recommended)
                    }
                }
                .padding(.top, AetherTheme.md)
                .padding(.bottom, AetherTheme.bottomContentInset)
            }
            .refreshable {
                onRefresh()
            }
        }
        .preferredColorScheme(.dark)
    }

    // MARK: - Header & Mood Filter Chips

    private var headerAndMoodBar: some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            HStack(alignment: .center, spacing: AetherTheme.md) {
                Text(greetingText)
                    .font(.system(size: 26, weight: .bold, design: .rounded))
                    .foregroundStyle(AetherTheme.textPrimary)
                    .lineLimit(1)

                Spacer()

                Button(action: onRefresh) {
                    ZStack {
                        Circle()
                            .fill(AetherTheme.bgSurface.opacity(0.9))
                            .overlay(
                                Circle().strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                            )
                        if isLoading {
                            ProgressView()
                                .tint(AetherTheme.accentHover)
                                .scaleEffect(0.75)
                        } else {
                            Image(systemName: "arrow.clockwise")
                                .font(.system(size: 14, weight: .semibold))
                                .foregroundStyle(AetherTheme.textPrimary)
                        }
                    }
                    .frame(width: 36, height: 36)
                }
                .buttonStyle(.plain)
                .disabled(isLoading)
            }
            .padding(.horizontal, AetherTheme.lg)

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: AetherTheme.sm) {
                    ForEach(moodChips) { chip in
                        let isSelected = selectedMood == chip.query
                        Button {
                            onSelectMood(chip.query)
                        } label: {
                            Text(chip.title)
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(isSelected ? Color.black : AetherTheme.textPrimary)
                                .padding(.horizontal, 14)
                                .padding(.vertical, 8)
                                .background(
                                    isSelected
                                        ? AetherTheme.accentGreen
                                        : AetherTheme.bgSurface.opacity(0.9)
                                )
                                .clipShape(Capsule())
                                .overlay(
                                    Capsule()
                                        .strokeBorder(
                                            isSelected ? Color.clear : AetherTheme.borderSubtle,
                                            lineWidth: 1
                                        )
                                )
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, AetherTheme.lg)
            }
        }
    }

    // MARK: - Stable 2-Column Spotify Shortcut Grid

    private var shortcutGrid: some View {
        let columns = [
            GridItem(.flexible(), spacing: AetherTheme.sm),
            GridItem(.flexible(), spacing: AetherTheme.sm)
        ]

        return LazyVGrid(columns: columns, spacing: AetherTheme.sm) {
            ForEach(homeShortcuts.prefix(8)) { shortcut in
                Button {
                    onTapShortcut(shortcut)
                } label: {
                    HStack(spacing: 10) {
                        shortcutThumbnail(for: shortcut)

                        Text(shortcut.title)
                            .font(.system(size: 13, weight: .bold))
                            .foregroundStyle(AetherTheme.textPrimary)
                            .lineLimit(2)
                            .multilineTextAlignment(.leading)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.trailing, AetherTheme.sm)
                    }
                    .frame(height: 54)
                    .background(AetherTheme.bgSurface.opacity(0.95))
                    .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusSm, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: AetherTheme.radiusSm, style: .continuous)
                            .strokeBorder(AetherTheme.borderSubtle, lineWidth: 0.75)
                    )
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, AetherTheme.lg)
    }

    @ViewBuilder
    private func shortcutThumbnail(for shortcut: HomeShortcut) -> some View {
        switch shortcut.kind {
        case .likedSongs:
            ZStack {
                LinearGradient(
                    colors: [Color(hex: 0x450AF5), Color(hex: 0x8E7BFF), Color(hex: 0xC4EFD9)],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                )
                Image(systemName: "heart.fill")
                    .font(.system(size: 18, weight: .bold))
                    .foregroundStyle(.white)
            }
            .frame(width: 54, height: 54)
            .clipped()
        case .artist:
            ArtworkView(url: shortcut.artworkUrl, size: 54, cornerRadius: 0)
        case .station:
            if let url = shortcut.artworkUrl, !url.isEmpty {
                ArtworkView(url: url, size: 54, cornerRadius: 0)
            } else {
                ZStack {
                    LinearGradient(
                        colors: [AetherTheme.accent, Color(hex: 0x3B1D8E)],
                        startPoint: .topLeading,
                        endPoint: .bottomTrailing
                    )
                    Image(systemName: "dot.radiowaves.left.and.right")
                        .font(.system(size: 18, weight: .bold))
                        .foregroundStyle(.white)
                }
                .frame(width: 54, height: 54)
            }
        case .playlist, .track:
            ArtworkView(url: shortcut.artworkUrl, size: 54, cornerRadius: 0)
        }
    }

    // MARK: - Shelves

    private func albumShelf(title: String, items: [AlbumItem]) -> some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            SectionHeaderView(title: title)

            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(alignment: .top, spacing: AetherTheme.md) {
                    ForEach(items) { album in
                        AlbumCardView(album: album, width: 152) {
                            onOpenAlbum(album)
                        }
                    }
                }
                .padding(.horizontal, AetherTheme.lg)
            }
        }
    }

    private func recommendedTracksSection(tracks: [Track]) -> some View {
        let preview = Array(tracks.prefix(6))
        return VStack(alignment: .leading, spacing: AetherTheme.sm) {
            SectionHeaderView(title: strings.mightLikeTitle)

            VStack(spacing: 0) {
                ForEach(preview) { track in
                    TrackRowView(
                        track: track,
                        isActive: track.id == activeTrackId,
                        isPlaying: isPlaying && track.id == activeTrackId,
                        isLiked: likedIds.contains(track.id),
                        onTap: { onPlayTrack(track, tracks) },
                        onMore: { onMoreTrack(track) }
                    )
                }
            }
        }
    }

    private func recentTracksShelf(tracks: [Track]) -> some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            SectionHeaderView(title: strings.recentlyPlayed)

            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(alignment: .top, spacing: AetherTheme.md) {
                    ForEach(tracks) { track in
                        let isActive = track.id == activeTrackId
                        Button {
                            onPlayTrack(track, tracks)
                        } label: {
                            VStack(alignment: .leading, spacing: AetherTheme.sm) {
                                ZStack(alignment: .bottomTrailing) {
                                    ArtworkView(url: track.artworkUrl, size: 132, cornerRadius: AetherTheme.radiusMd)
                                        .shadow(color: Color.black.opacity(0.3), radius: 6, y: 3)

                                    if isActive {
                                        Circle()
                                            .fill(AetherTheme.bgVoid.opacity(0.85))
                                            .frame(width: 28, height: 28)
                                            .overlay(
                                                AnimatedEqBars(color: AetherTheme.accentGreen, isPlaying: isPlaying)
                                                    .scaleEffect(0.75)
                                            )
                                            .padding(6)
                                    }
                                }

                                VStack(alignment: .leading, spacing: 2) {
                                    Text(track.title)
                                        .font(.system(size: 13.5, weight: .semibold))
                                        .foregroundStyle(isActive ? AetherTheme.accentGreen : AetherTheme.textPrimary)
                                        .lineLimit(1)
                                    Text(track.artist)
                                        .font(.system(size: 12))
                                        .foregroundStyle(AetherTheme.textSecondary)
                                        .lineLimit(1)
                                }
                            }
                            .frame(width: 132, alignment: .leading)
                        }
                        .buttonStyle(.plain)
                        .contextMenu {
                            Button {
                                onMoreTrack(track)
                            } label: {
                                Label(strings.addToPlaylist, systemImage: "ellipsis.circle")
                            }
                        }
                    }
                }
                .padding(.horizontal, AetherTheme.lg)
            }
        }
    }

    private var playlistsShelf: some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            SectionHeaderView(title: strings.yourPlaylists)

            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(alignment: .top, spacing: AetherTheme.md) {
                    ForEach(playlists) { playlist in
                        Button {
                            onOpenPlaylist(playlist)
                        } label: {
                            VStack(alignment: .leading, spacing: AetherTheme.sm) {
                                ArtworkView(url: playlist.artworkUrl, size: 142, cornerRadius: AetherTheme.radiusMd)
                                    .shadow(color: Color.black.opacity(0.3), radius: 6, y: 3)

                                VStack(alignment: .leading, spacing: 2) {
                                    Text(playlist.name)
                                        .font(.system(size: 14, weight: .semibold))
                                        .foregroundStyle(AetherTheme.textPrimary)
                                        .lineLimit(1)
                                    Text("\(playlist.tracks.count) \(strings.songs.lowercased())")
                                        .font(.system(size: 12))
                                        .foregroundStyle(AetherTheme.textSecondary)
                                        .lineLimit(1)
                                }
                            }
                            .frame(width: 142, alignment: .leading)
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, AetherTheme.lg)
            }
        }
    }

    // MARK: - Loading & Error States

    private var loadingPlaceholder: some View {
        VStack(spacing: AetherTheme.md) {
            ProgressView()
                .tint(AetherTheme.accent)
                .scaleEffect(1.1)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 48)
    }

    private func errorCard(_ message: String) -> some View {
        VStack(spacing: AetherTheme.md) {
            Image(systemName: "wifi.exclamationmark")
                .font(.system(size: 28, weight: .semibold))
                .foregroundStyle(AetherTheme.textMuted)
            Text(message)
                .font(.system(size: 14))
                .foregroundStyle(AetherTheme.textSecondary)
                .multilineTextAlignment(.center)
            Button(action: onRefresh) {
                Text(strings.navHome == "Ana Sayfa" ? "Tekrar Dene" : "Try Again")
                    .font(.system(size: 14, weight: .bold))
                    .foregroundStyle(.white)
                    .padding(.horizontal, 20)
                    .padding(.vertical, 10)
                    .background(AetherTheme.accent)
                    .clipShape(Capsule())
            }
            .buttonStyle(.plain)
        }
        .frame(maxWidth: .infinity)
        .padding(AetherTheme.xl)
        .background(AetherTheme.bgSurface)
        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
        )
        .padding(.horizontal, AetherTheme.lg)
    }
}
