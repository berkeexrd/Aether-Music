import SwiftUI

struct LibraryView: View {
    let likedTracks: [Track]
    let playlists: [PlaylistModel]
    let recentlyPlayed: [Track]
    let activeTrackId: String?
    let isPlaying: Bool
    let isImporting: Bool
    let strings: UiStrings

    let onCreatePlaylist: (String, String?) -> Void
    let onImportPlaylist: (String) -> Void
    let onJoinByCode: (String) -> Void
    let onDeletePlaylist: (String) -> Void
    let onOpenLikedSongs: () -> Void
    let onOpenPlaylist: (PlaylistModel) -> Void
    let onPlayTrack: (Track, [Track]) -> Void
    let onMoreTrack: (Track) -> Void

    @State private var showCreateSheet = false
    @State private var showImportSheet = false
    @State private var showJoinSheet = false
    @State private var playlistToDelete: PlaylistModel?

    private var likedIdSet: Set<String> {
        Set(likedTracks.map(\.id))
    }

    var body: some View {
        ZStack(alignment: .top) {
            AetherTheme.bgVoid.ignoresSafeArea()

            ScrollView(.vertical, showsIndicators: false) {
                LazyVStack(alignment: .leading, spacing: AetherTheme.xl) {
                    headerSection

                    quickActionsRow

                    likedSongsFeaturedCard

                    playlistsSection

                    if !recentlyPlayed.isEmpty {
                        recentlyPlayedSection
                    }
                }
                .padding(.top, AetherTheme.md)
                .padding(.bottom, AetherTheme.bottomContentInset)
            }
        }
        .sheet(isPresented: $showCreateSheet) {
            CreatePlaylistSheet(strings: strings, onCreate: onCreatePlaylist)
        }
        .sheet(isPresented: $showImportSheet) {
            ImportPlaylistSheet(strings: strings, isBusy: isImporting, onImport: onImportPlaylist)
        }
        .sheet(isPresented: $showJoinSheet) {
            JoinPlaylistCodeSheet(strings: strings, onJoin: onJoinByCode)
        }
        .confirmationDialog(
            playlistToDelete?.name ?? strings.delete,
            isPresented: Binding(
                get: { playlistToDelete != nil },
                set: { if !$0 { playlistToDelete = nil } }
            ),
            titleVisibility: .visible
        ) {
            Button(strings.delete, role: .destructive) {
                if let target = playlistToDelete {
                    onDeletePlaylist(target.id)
                }
                playlistToDelete = nil
            }
            Button(strings.cancel, role: .cancel) {
                playlistToDelete = nil
            }
        }
        .preferredColorScheme(.dark)
    }

    // MARK: - Header

    private var headerSection: some View {
        HStack(alignment: .center) {
            Text(strings.navLibrary)
                .font(.system(size: 28, weight: .bold, design: .rounded))
                .foregroundStyle(AetherTheme.textPrimary)

            Spacer()

            Button {
                showCreateSheet = true
            } label: {
                ZStack {
                    Circle()
                        .fill(AetherTheme.bgSurface)
                        .overlay(
                            Circle().strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                        )
                    Image(systemName: "plus")
                        .font(.system(size: 16, weight: .bold))
                        .foregroundStyle(AetherTheme.textPrimary)
                }
                .frame(width: 36, height: 36)
            }
            .buttonStyle(.plain)
        }
        .padding(.horizontal, AetherTheme.lg)
    }

    // MARK: - Quick Actions Row (Yeni Liste / İçe Aktar / Kodla Katıl)

    private var quickActionsRow: some View {
        HStack(spacing: AetherTheme.sm) {
            quickActionButton(
                title: strings.createPlaylist,
                icon: "plus.circle.fill",
                tint: AetherTheme.accent
            ) {
                showCreateSheet = true
            }

            quickActionButton(
                title: strings.importPlaylist,
                icon: "arrow.down.circle.fill",
                tint: AetherTheme.accentGreen,
                busy: isImporting
            ) {
                showImportSheet = true
            }

            quickActionButton(
                title: strings.joinByCode,
                icon: "person.2.badge.plus",
                tint: Color(hex: 0x38BDF8)
            ) {
                showJoinSheet = true
            }
        }
        .padding(.horizontal, AetherTheme.lg)
    }

    private func quickActionButton(
        title: String,
        icon: String,
        tint: Color,
        busy: Bool = false,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            VStack(spacing: 6) {
                if busy {
                    ProgressView()
                        .tint(tint)
                        .frame(width: 22, height: 22)
                } else {
                    Image(systemName: icon)
                        .font(.system(size: 20, weight: .semibold))
                        .foregroundStyle(tint)
                        .frame(width: 22, height: 22)
                }

                Text(title)
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(AetherTheme.textPrimary)
                    .lineLimit(1)
                    .minimumScaleFactor(0.85)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 12)
            .padding(.horizontal, 8)
            .background(AetherTheme.bgSurface)
            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .disabled(busy)
    }

    // MARK: - Featured Liked Songs Gradient Card

    private var likedSongsFeaturedCard: some View {
        Button(action: onOpenLikedSongs) {
            HStack(spacing: AetherTheme.md) {
                ZStack {
                    RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                        .fill(
                            LinearGradient(
                                colors: [Color(hex: 0x450AF5), Color(hex: 0x7C5CFF), Color(hex: 0xB6A6FF)],
                                startPoint: .topLeading,
                                endPoint: .bottomTrailing
                            )
                        )
                    Image(systemName: "heart.fill")
                        .font(.system(size: 24, weight: .bold))
                        .foregroundStyle(.white)
                }
                .frame(width: 58, height: 58)
                .shadow(color: Color(hex: 0x450AF5).opacity(0.4), radius: 8, y: 4)

                VStack(alignment: .leading, spacing: 4) {
                    Text(strings.likedSongs)
                        .font(.system(size: 17, weight: .bold))
                        .foregroundStyle(.white)
                        .lineLimit(1)

                    Text("\(likedTracks.count) \(strings.songs.lowercased())")
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(Color.white.opacity(0.78))
                }

                Spacer()

                Image(systemName: "chevron.right")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(Color.white.opacity(0.7))
            }
            .padding(14)
            .background(
                LinearGradient(
                    colors: [
                        Color(hex: 0x361C85).opacity(0.85),
                        Color(hex: 0x1D1638).opacity(0.95)
                    ],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                )
            )
            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                    .strokeBorder(AetherTheme.accent.opacity(0.35), lineWidth: 1)
            )
            .padding(.horizontal, AetherTheme.lg)
        }
        .buttonStyle(.plain)
    }

    // MARK: - Playlists List

    private var playlistsSection: some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            SectionHeaderView(title: strings.yourPlaylists)

            if playlists.isEmpty {
                VStack(spacing: AetherTheme.sm) {
                    Image(systemName: "music.note.list")
                        .font(.system(size: 28, weight: .medium))
                        .foregroundStyle(AetherTheme.textMuted)
                    Text(strings.createPlaylist)
                        .font(.system(size: 14, weight: .medium))
                        .foregroundStyle(AetherTheme.textSecondary)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 28)
                .background(AetherTheme.bgSurface.opacity(0.6))
                .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                        .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                )
                .padding(.horizontal, AetherTheme.lg)
            } else {
                VStack(spacing: 6) {
                    ForEach(playlists) { playlist in
                        playlistRow(playlist)
                    }
                }
                .padding(.horizontal, AetherTheme.lg)
            }
        }
    }

    private func playlistRow(_ playlist: PlaylistModel) -> some View {
        HStack(spacing: AetherTheme.md) {
            ArtworkView(url: playlist.artworkUrl, size: 54, cornerRadius: AetherTheme.radiusSm)

            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Text(playlist.name)
                        .font(.system(size: 15.5, weight: .semibold))
                        .foregroundStyle(AetherTheme.textPrimary)
                        .lineLimit(1)

                    Image(systemName: playlist.isPublic ? "globe" : "lock.fill")
                        .font(.system(size: 10.5, weight: .semibold))
                        .foregroundStyle(AetherTheme.textMuted)
                }

                HStack(spacing: 6) {
                    Text("\(playlist.tracks.count) \(strings.songs.lowercased())")
                        .font(.system(size: 12.5))
                        .foregroundStyle(AetherTheme.textSecondary)

                    if !playlist.collaborators.isEmpty {
                        HStack(spacing: 3) {
                            Image(systemName: "person.2.fill")
                                .font(.system(size: 10))
                            Text("\(playlist.collaborators.count + 1)")
                                .font(.system(size: 11, weight: .semibold))
                        }
                        .foregroundStyle(AetherTheme.accentHover)
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2)
                        .background(AetherTheme.accent.opacity(0.16))
                        .clipShape(Capsule())
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            Menu {
                Button(role: .destructive) {
                    playlistToDelete = playlist
                } label: {
                    Label(strings.delete, systemImage: "trash")
                }
            } label: {
                Image(systemName: "ellipsis")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(AetherTheme.textSecondary)
                    .frame(width: 34, height: 34)
                    .contentShape(Rectangle())
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .background(AetherTheme.bgSurface.opacity(0.8))
        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 0.75)
        )
        .contentShape(Rectangle())
        .onTapGesture {
            onOpenPlaylist(playlist)
        }
        .contextMenu {
            Button(role: .destructive) {
                playlistToDelete = playlist
            } label: {
                Label(strings.delete, systemImage: "trash")
            }
        }
    }

    // MARK: - Recently Played Compact Section

    private var recentlyPlayedSection: some View {
        let compactList = Array(recentlyPlayed.prefix(6))
        return VStack(alignment: .leading, spacing: AetherTheme.sm) {
            SectionHeaderView(title: strings.recentlyPlayed)

            VStack(spacing: 0) {
                ForEach(compactList) { track in
                    TrackRowView(
                        track: track,
                        isActive: track.id == activeTrackId,
                        isPlaying: isPlaying && track.id == activeTrackId,
                        isLiked: likedIdSet.contains(track.id),
                        onTap: { onPlayTrack(track, compactList) },
                        onMore: { onMoreTrack(track) }
                    )
                }
            }
        }
    }
}
