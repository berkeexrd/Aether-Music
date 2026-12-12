import SwiftUI
import UIKit

// MARK: - Shared Detail Action Row

private struct DetailActionRow: View {
    let strings: UiStrings
    let hasTracks: Bool
    let onPlay: () -> Void
    let onShuffle: () -> Void
    var onStartRadio: (() -> Void)? = nil

    var body: some View {
        HStack(spacing: AetherTheme.sm) {
            Button(action: onPlay) {
                HStack(spacing: 6) {
                    Image(systemName: "play.fill")
                        .font(.system(size: 14, weight: .bold))
                    Text(strings.play)
                        .font(.system(size: 14.5, weight: .bold))
                }
                .foregroundStyle(.black)
                .frame(maxWidth: .infinity)
                .frame(height: 44)
                .background(hasTracks ? AetherTheme.accentGreen : AetherTheme.bgElevated)
                .clipShape(Capsule())
            }
            .buttonStyle(.plain)
            .disabled(!hasTracks)

            Button(action: onShuffle) {
                HStack(spacing: 6) {
                    Image(systemName: "shuffle")
                        .font(.system(size: 14, weight: .semibold))
                    Text(strings.shuffle)
                        .font(.system(size: 14.5, weight: .semibold))
                }
                .foregroundStyle(AetherTheme.textPrimary)
                .frame(maxWidth: .infinity)
                .frame(height: 44)
                .background(AetherTheme.bgElevated)
                .clipShape(Capsule())
                .overlay(
                    Capsule().strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                )
            }
            .buttonStyle(.plain)
            .disabled(!hasTracks)

            if let onStartRadio {
                Button(action: onStartRadio) {
                    Image(systemName: "dot.radiowaves.left.and.right")
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(AetherTheme.textPrimary)
                        .frame(width: 44, height: 44)
                        .background(AetherTheme.bgElevated)
                        .clipShape(Circle())
                        .overlay(
                            Circle().strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                        )
                }
                .buttonStyle(.plain)
                .disabled(!hasTracks)
            }
        }
        .padding(.horizontal, AetherTheme.lg)
    }
}

// MARK: - 1. Album Detail View

struct AlbumDetailView: View {
    let album: AlbumItem
    let detail: AlbumDetail?
    let isLoading: Bool
    let activeTrackId: String?
    let isPlaying: Bool
    let likedIds: Set<String>
    let strings: UiStrings

    let onPlayAll: (Bool) -> Void
    let onStartRadio: () -> Void
    let onPlayTrack: (Track, [Track]) -> Void
    let onMoreTrack: (Track) -> Void
    let onOpenArtist: (String) -> Void

    @State private var heroTint: Color = AetherTheme.accent

    private var resolvedAlbum: AlbumItem {
        detail?.album ?? album
    }

    private var tracks: [Track] {
        detail?.tracks ?? []
    }

    private var metadataLine: String {
        var parts: [String] = []
        if let year = resolvedAlbum.year, !year.isEmpty {
            parts.append(year)
        }
        let count = tracks.isEmpty ? resolvedAlbum.trackCount : tracks.count
        if count > 0 {
            parts.append("\(count) \(strings.songs.lowercased())")
        }
        return parts.joined(separator: " • ")
    }

    var body: some View {
        ZStack(alignment: .top) {
            AetherTheme.bgVoid.ignoresSafeArea()

            // Borderless ambient top gradient hero
            LinearGradient(
                colors: [
                    heroTint.opacity(0.45),
                    heroTint.opacity(0.14),
                    AetherTheme.bgVoid
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            .frame(height: 420)
            .ignoresSafeArea(edges: .top)
            .allowsHitTesting(false)

            ScrollView(.vertical, showsIndicators: false) {
                VStack(spacing: AetherTheme.lg) {
                    // Hero Artwork & Typography
                    VStack(spacing: AetherTheme.md) {
                        ArtworkView(
                            url: resolvedAlbum.artworkUrl ?? tracks.first?.artworkUrl,
                            size: 216,
                            cornerRadius: AetherTheme.radiusLg,
                            highRes: true
                        )
                        .shadow(color: Color.black.opacity(0.48), radius: 22, y: 12)

                        VStack(spacing: 6) {
                            Text(resolvedAlbum.title)
                                .font(.system(size: 23, weight: .bold, design: .rounded))
                                .foregroundStyle(AetherTheme.textPrimary)
                                .multilineTextAlignment(.center)
                                .lineLimit(3)

                            if let artistId = resolvedAlbum.artistId, !artistId.isEmpty {
                                Button {
                                    onOpenArtist(artistId)
                                } label: {
                                    HStack(spacing: 4) {
                                        Text(resolvedAlbum.artist)
                                            .font(.system(size: 15, weight: .semibold))
                                        Image(systemName: "chevron.right")
                                            .font(.system(size: 11, weight: .bold))
                                    }
                                    .foregroundStyle(AetherTheme.accentHover)
                                }
                                .buttonStyle(.plain)
                            } else if !resolvedAlbum.artist.isEmpty {
                                Text(resolvedAlbum.artist)
                                    .font(.system(size: 15, weight: .semibold))
                                    .foregroundStyle(AetherTheme.textSecondary)
                            }

                            if !metadataLine.isEmpty {
                                Text(metadataLine)
                                    .font(.system(size: 12.5, weight: .medium))
                                    .foregroundStyle(AetherTheme.textMuted)
                            }
                        }
                        .padding(.horizontal, AetherTheme.xl)
                    }
                    .padding(.top, AetherTheme.md)

                    // Separate clean Action Row
                    DetailActionRow(
                        strings: strings,
                        hasTracks: !tracks.isEmpty,
                        onPlay: { onPlayAll(false) },
                        onShuffle: { onPlayAll(true) },
                        onStartRadio: onStartRadio
                    )

                    if isLoading && tracks.isEmpty {
                        ProgressView()
                            .tint(AetherTheme.accent)
                            .padding(.vertical, 40)
                    } else {
                        LazyVStack(spacing: 0) {
                            ForEach(Array(tracks.enumerated()), id: \.element.id) { idx, track in
                                TrackRowView(
                                    track: track,
                                    index: idx + 1,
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
                .padding(.bottom, AetherTheme.bottomContentInset)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(.hidden, for: .navigationBar)
        .task(id: resolvedAlbum.artworkUrl ?? tracks.first?.artworkUrl) {
            let color = await ArtworkColorExtractor.shared.dominantColor(
                for: resolvedAlbum.artworkUrl ?? tracks.first?.artworkUrl
            )
            withAnimation(.easeInOut(duration: 0.35)) {
                heroTint = color
            }
        }
        .preferredColorScheme(.dark)
    }
}

// MARK: - 2. Artist Detail View

struct ArtistDetailView: View {
    let artist: ArtistItem
    let detail: ArtistDetail?
    let isLoading: Bool
    let activeTrackId: String?
    let isPlaying: Bool
    let likedIds: Set<String>
    let strings: UiStrings

    let onPlayAll: (Bool) -> Void
    let onStartRadio: () -> Void
    let onPlayTrack: (Track, [Track]) -> Void
    let onMoreTrack: (Track) -> Void
    let onOpenAlbum: (AlbumItem) -> Void

    @State private var heroTint: Color = AetherTheme.accent
    @State private var expandBio = false

    private var resolvedArtist: ArtistItem {
        detail?.artist ?? artist
    }

    private var tracks: [Track] {
        detail?.tracks ?? []
    }

    private var albums: [AlbumItem] {
        detail?.albums ?? []
    }

    var body: some View {
        ZStack(alignment: .top) {
            AetherTheme.bgVoid.ignoresSafeArea()

            // Open atmospheric artist gradient
            LinearGradient(
                colors: [
                    heroTint.opacity(0.42),
                    heroTint.opacity(0.12),
                    AetherTheme.bgVoid
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            .frame(height: 380)
            .ignoresSafeArea(edges: .top)
            .allowsHitTesting(false)

            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: AetherTheme.xl) {
                    // Centered Atmospheric Artist Hero
                    VStack(spacing: AetherTheme.md) {
                        ArtworkView(
                            url: resolvedArtist.artworkUrl,
                            size: 168,
                            cornerRadius: 84,
                            highRes: true,
                            circular: true
                        )
                        .shadow(color: Color.black.opacity(0.45), radius: 18, y: 10)

                        VStack(spacing: 4) {
                            Text(resolvedArtist.name)
                                .font(.system(size: 26, weight: .bold, design: .rounded))
                                .foregroundStyle(AetherTheme.textPrimary)
                                .multilineTextAlignment(.center)

                            if let subtitle = resolvedArtist.subtitle, !subtitle.isEmpty {
                                Text(subtitle)
                                    .font(.system(size: 13.5, weight: .medium))
                                    .foregroundStyle(AetherTheme.textSecondary)
                            }
                        }
                        .padding(.horizontal, AetherTheme.lg)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.top, AetherTheme.md)

                    DetailActionRow(
                        strings: strings,
                        hasTracks: !tracks.isEmpty,
                        onPlay: { onPlayAll(false) },
                        onShuffle: { onPlayAll(true) },
                        onStartRadio: onStartRadio
                    )

                    if isLoading && detail == nil {
                        ProgressView()
                            .tint(AetherTheme.accent)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 40)
                    }

                    if !tracks.isEmpty {
                        VStack(alignment: .leading, spacing: AetherTheme.sm) {
                            SectionHeaderView(title: strings.popular)
                            LazyVStack(spacing: 0) {
                                ForEach(Array(tracks.enumerated()), id: \.element.id) { idx, track in
                                    TrackRowView(
                                        track: track,
                                        index: idx + 1,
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

                    if !albums.isEmpty {
                        VStack(alignment: .leading, spacing: AetherTheme.md) {
                            SectionHeaderView(title: strings.albums)
                            ScrollView(.horizontal, showsIndicators: false) {
                                LazyHStack(alignment: .top, spacing: AetherTheme.md) {
                                    ForEach(albums) { album in
                                        AlbumCardView(album: album, width: 152) {
                                            onOpenAlbum(album)
                                        }
                                    }
                                }
                                .padding(.horizontal, AetherTheme.lg)
                            }
                        }
                    }

                    if let bio = detail?.bio?.trimmingCharacters(in: .whitespacesAndNewlines), !bio.isEmpty {
                        VStack(alignment: .leading, spacing: AetherTheme.sm) {
                            Text(bio)
                                .font(.system(size: 13.5))
                                .foregroundStyle(AetherTheme.textSecondary)
                                .lineLimit(expandBio ? nil : 4)
                                .lineSpacing(3)

                            Button {
                                withAnimation(.easeInOut(duration: 0.2)) {
                                    expandBio.toggle()
                                }
                            } label: {
                                Text(expandBio ? "▲" : "•••")
                                    .font(.system(size: 12, weight: .bold))
                                    .foregroundStyle(AetherTheme.accentHover)
                            }
                            .buttonStyle(.plain)
                        }
                        .padding(AetherTheme.lg)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(AetherTheme.bgSurface)
                        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                        )
                        .padding(.horizontal, AetherTheme.lg)
                    }
                }
                .padding(.bottom, AetherTheme.bottomContentInset)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(.hidden, for: .navigationBar)
        .task(id: resolvedArtist.artworkUrl) {
            let color = await ArtworkColorExtractor.shared.dominantColor(for: resolvedArtist.artworkUrl)
            withAnimation(.easeInOut(duration: 0.35)) {
                heroTint = color
            }
        }
        .preferredColorScheme(.dark)
    }
}

// MARK: - 3. Playlist Detail View

struct PlaylistDetailView: View {
    let playlist: PlaylistModel
    let activeTrackId: String?
    let isPlaying: Bool
    let likedIds: Set<String>
    let strings: UiStrings

    let onPlayAll: (Bool) -> Void
    let onPlayTrack: (Track, [Track]) -> Void
    let onMoreTrack: (Track) -> Void
    let onRemoveTrack: (Track) -> Void
    let onRename: (String) -> Void
    let onDelete: () -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var heroTint: Color = AetherTheme.accent
    @State private var copiedInvite = false
    @State private var showRenameAlert = false
    @State private var draftName = ""
    @State private var showDeleteConfirm = false

    var body: some View {
        ZStack(alignment: .top) {
            AetherTheme.bgVoid.ignoresSafeArea()

            LinearGradient(
                colors: [
                    heroTint.opacity(0.42),
                    heroTint.opacity(0.12),
                    AetherTheme.bgVoid
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            .frame(height: 400)
            .ignoresSafeArea(edges: .top)
            .allowsHitTesting(false)

            ScrollView(.vertical, showsIndicators: false) {
                VStack(spacing: AetherTheme.lg) {
                    // Open Hero
                    VStack(spacing: AetherTheme.md) {
                        ArtworkView(
                            url: playlist.artworkUrl,
                            size: 204,
                            cornerRadius: AetherTheme.radiusLg,
                            highRes: true
                        )
                        .shadow(color: Color.black.opacity(0.45), radius: 20, y: 10)

                        VStack(spacing: 6) {
                            Text(playlist.name)
                                .font(.system(size: 23, weight: .bold, design: .rounded))
                                .foregroundStyle(AetherTheme.textPrimary)
                                .multilineTextAlignment(.center)
                                .lineLimit(2)

                            if let desc = playlist.description?.trimmingCharacters(in: .whitespacesAndNewlines),
                               !desc.isEmpty {
                                Text(desc)
                                    .font(.system(size: 13.5))
                                    .foregroundStyle(AetherTheme.textSecondary)
                                    .multilineTextAlignment(.center)
                                    .lineLimit(3)
                            }

                            HStack(spacing: 8) {
                                Text("\(playlist.tracks.count) \(strings.songs.lowercased())")
                                    .font(.system(size: 13, weight: .medium))
                                    .foregroundStyle(AetherTheme.textSecondary)

                                Image(systemName: playlist.isPublic ? "globe" : "lock.fill")
                                    .font(.system(size: 11, weight: .semibold))
                                    .foregroundStyle(AetherTheme.textMuted)

                                if !playlist.collaborators.isEmpty {
                                    Text("• \(playlist.collaborators.count + 1)")
                                        .font(.system(size: 12.5, weight: .semibold))
                                        .foregroundStyle(AetherTheme.accentHover)
                                }
                            }

                            // Tap-to-Copy Invite Code Pill
                            if let code = playlist.inviteCode, !code.isEmpty {
                                Button {
                                    UIPasteboard.general.string = code
                                    withAnimation(.easeInOut(duration: 0.2)) {
                                        copiedInvite = true
                                    }
                                    DispatchQueue.main.asyncAfter(deadline: .now() + 2.0) {
                                        withAnimation(.easeInOut(duration: 0.2)) {
                                            copiedInvite = false
                                        }
                                    }
                                } label: {
                                    HStack(spacing: 6) {
                                        Image(systemName: copiedInvite ? "checkmark.circle.fill" : "doc.on.doc")
                                            .font(.system(size: 12, weight: .bold))
                                        Text(copiedInvite ? strings.copyCode + " ✓" : code)
                                            .font(.system(size: 12.5, weight: .bold, design: .monospaced))
                                    }
                                    .foregroundStyle(copiedInvite ? AetherTheme.accentGreen : AetherTheme.accentHover)
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 6)
                                    .background(AetherTheme.bgSurface.opacity(0.9))
                                    .clipShape(Capsule())
                                    .overlay(
                                        Capsule().strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                                    )
                                }
                                .buttonStyle(.plain)
                                .padding(.top, 4)
                            }
                        }
                        .padding(.horizontal, AetherTheme.xl)
                    }
                    .padding(.top, AetherTheme.md)

                    DetailActionRow(
                        strings: strings,
                        hasTracks: !playlist.tracks.isEmpty,
                        onPlay: { onPlayAll(false) },
                        onShuffle: { onPlayAll(true) }
                    )

                    if playlist.tracks.isEmpty {
                        VStack(spacing: AetherTheme.sm) {
                            Image(systemName: "music.note")
                                .font(.system(size: 28))
                                .foregroundStyle(AetherTheme.textMuted)
                            Text(strings.emptyQueue)
                                .font(.system(size: 14, weight: .medium))
                                .foregroundStyle(AetherTheme.textSecondary)
                        }
                        .padding(.vertical, 48)
                    } else {
                        LazyVStack(spacing: 0) {
                            ForEach(Array(playlist.tracks.enumerated()), id: \.offset) { idx, track in
                                TrackRowView(
                                    track: track,
                                    index: idx + 1,
                                    isActive: track.id == activeTrackId,
                                    isPlaying: isPlaying && track.id == activeTrackId,
                                    isLiked: likedIds.contains(track.id),
                                    onTap: { onPlayTrack(track, playlist.tracks) },
                                    onMore: { onMoreTrack(track) }
                                )
                                .contextMenu {
                                    Button(role: .destructive) {
                                        onRemoveTrack(track)
                                    } label: {
                                        Label(strings.delete, systemImage: "trash")
                                    }
                                }
                            }
                        }
                    }
                }
                .padding(.bottom, AetherTheme.bottomContentInset)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(.hidden, for: .navigationBar)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    Button {
                        draftName = playlist.name
                        showRenameAlert = true
                    } label: {
                        Label(strings.editProfile == "Profili Düzenle" ? "Yeniden Adlandır" : "Rename", systemImage: "pencil")
                    }

                    Button(role: .destructive) {
                        showDeleteConfirm = true
                    } label: {
                        Label(strings.delete, systemImage: "trash")
                    }
                } label: {
                    Image(systemName: "ellipsis.circle")
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundStyle(AetherTheme.textPrimary)
                }
            }
        }
        .alert(
            strings.editProfile == "Profili Düzenle" ? "Listeyi Yeniden Adlandır" : "Rename Playlist",
            isPresented: $showRenameAlert
        ) {
            TextField(strings.playlistNamePlaceholder, text: $draftName)
            Button(strings.save) {
                let trimmed = draftName.trimmingCharacters(in: .whitespacesAndNewlines)
                if !trimmed.isEmpty {
                    onRename(trimmed)
                }
            }
            Button(strings.cancel, role: .cancel) {}
        }
        .confirmationDialog(playlist.name, isPresented: $showDeleteConfirm, titleVisibility: .visible) {
            Button(strings.delete, role: .destructive) {
                onDelete()
                dismiss()
            }
            Button(strings.cancel, role: .cancel) {}
        }
        .task(id: playlist.artworkUrl) {
            let color = await ArtworkColorExtractor.shared.dominantColor(for: playlist.artworkUrl)
            withAnimation(.easeInOut(duration: 0.35)) {
                heroTint = color
            }
        }
        .preferredColorScheme(.dark)
    }
}

// MARK: - 4. Genre Detail View

struct GenreDetailView: View {
    let genre: GenreCategory
    let results: SearchResults?
    let isLoading: Bool
    let language: AppLanguage
    let activeTrackId: String?
    let isPlaying: Bool
    let likedIds: Set<String>
    let strings: UiStrings

    let onPlayAll: (Bool) -> Void
    let onPlayTrack: (Track, [Track]) -> Void
    let onMoreTrack: (Track) -> Void
    let onOpenAlbum: (AlbumItem) -> Void

    private var tracks: [Track] {
        results?.tracks ?? []
    }

    private var albums: [AlbumItem] {
        results?.albums ?? []
    }

    var body: some View {
        ZStack(alignment: .top) {
            AetherTheme.bgVoid.ignoresSafeArea()

            // Dual-tone Category Ambient Hero
            LinearGradient(
                colors: [
                    Color(hex: genre.colorHex).opacity(0.65),
                    Color(hex: genre.color2Hex).opacity(0.32),
                    AetherTheme.bgVoid
                ],
                startPoint: .topLeading,
                endPoint: .bottom
            )
            .frame(height: 340)
            .ignoresSafeArea(edges: .top)
            .allowsHitTesting(false)

            ScrollView(.vertical, showsIndicators: false) {
                VStack(alignment: .leading, spacing: AetherTheme.xl) {
                    VStack(alignment: .leading, spacing: AetherTheme.md) {
                        ZStack {
                            RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                .fill(Color.black.opacity(0.28))
                                .overlay(
                                    RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                        .strokeBorder(Color.white.opacity(0.22), lineWidth: 1)
                                )
                            Image(systemName: genre.sfSymbol)
                                .font(.system(size: 24, weight: .bold))
                                .foregroundStyle(.white)
                        }
                        .frame(width: 54, height: 54)

                        VStack(alignment: .leading, spacing: 6) {
                            Text(genre.name(for: language))
                                .font(.system(size: 28, weight: .bold, design: .rounded))
                                .foregroundStyle(.white)

                            Text(genre.subtitle(for: language))
                                .font(.system(size: 14, weight: .medium))
                                .foregroundStyle(Color.white.opacity(0.8))
                        }
                    }
                    .padding(.horizontal, AetherTheme.lg)
                    .padding(.top, AetherTheme.md)

                    DetailActionRow(
                        strings: strings,
                        hasTracks: !tracks.isEmpty,
                        onPlay: { onPlayAll(false) },
                        onShuffle: { onPlayAll(true) }
                    )

                    if isLoading && results == nil {
                        ProgressView()
                            .tint(AetherTheme.accent)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 48)
                    } else {
                        if !tracks.isEmpty {
                            VStack(alignment: .leading, spacing: AetherTheme.sm) {
                                SectionHeaderView(title: strings.songs)
                                LazyVStack(spacing: 0) {
                                    ForEach(Array(tracks.enumerated()), id: \.element.id) { idx, track in
                                        TrackRowView(
                                            track: track,
                                            index: idx + 1,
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

                        if !albums.isEmpty {
                            let columns = [
                                GridItem(.flexible(), spacing: AetherTheme.md),
                                GridItem(.flexible(), spacing: AetherTheme.md)
                            ]
                            VStack(alignment: .leading, spacing: AetherTheme.md) {
                                SectionHeaderView(title: strings.albums)
                                LazyVGrid(columns: columns, spacing: AetherTheme.lg) {
                                    ForEach(albums) { album in
                                        GeometryReader { proxy in
                                            AlbumCardView(album: album, width: max(100, proxy.size.width)) {
                                                onOpenAlbum(album)
                                            }
                                        }
                                        .aspectRatio(0.74, contentMode: .fit)
                                    }
                                }
                                .padding(.horizontal, AetherTheme.lg)
                            }
                        }
                    }
                }
                .padding(.bottom, AetherTheme.bottomContentInset)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(.hidden, for: .navigationBar)
        .preferredColorScheme(.dark)
    }
}

// MARK: - 5. Liked Songs View

struct LikedSongsView: View {
    let tracks: [Track]
    let activeTrackId: String?
    let isPlaying: Bool
    let strings: UiStrings

    let onPlayAll: (Bool) -> Void
    let onPlayTrack: (Track, [Track]) -> Void
    let onMoreTrack: (Track) -> Void

    var body: some View {
        ZStack(alignment: .top) {
            AetherTheme.bgVoid.ignoresSafeArea()

            // Deep violet heart hero wash
            LinearGradient(
                colors: [
                    Color(hex: 0x450AF5).opacity(0.55),
                    AetherTheme.accent.opacity(0.22),
                    AetherTheme.bgVoid
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            .frame(height: 360)
            .ignoresSafeArea(edges: .top)
            .allowsHitTesting(false)

            ScrollView(.vertical, showsIndicators: false) {
                VStack(spacing: AetherTheme.lg) {
                    VStack(spacing: AetherTheme.md) {
                        ZStack {
                            RoundedRectangle(cornerRadius: AetherTheme.radiusXl, style: .continuous)
                                .fill(
                                    LinearGradient(
                                        colors: [Color(hex: 0x450AF5), Color(hex: 0x7C5CFF), Color(hex: 0xC4EFD9)],
                                        startPoint: .topLeading,
                                        endPoint: .bottomTrailing
                                    )
                                )
                            Image(systemName: "heart.fill")
                                .font(.system(size: 56, weight: .bold))
                                .foregroundStyle(.white)
                                .shadow(color: Color.black.opacity(0.25), radius: 8, y: 4)
                        }
                        .frame(width: 152, height: 152)
                        .shadow(color: Color(hex: 0x450AF5).opacity(0.45), radius: 20, y: 10)

                        VStack(spacing: 4) {
                            Text(strings.likedSongs)
                                .font(.system(size: 25, weight: .bold, design: .rounded))
                                .foregroundStyle(.white)

                            Text("\(tracks.count) \(strings.songs.lowercased())")
                                .font(.system(size: 13.5, weight: .medium))
                                .foregroundStyle(AetherTheme.textSecondary)
                        }
                    }
                    .padding(.top, AetherTheme.md)

                    DetailActionRow(
                        strings: strings,
                        hasTracks: !tracks.isEmpty,
                        onPlay: { onPlayAll(false) },
                        onShuffle: { onPlayAll(true) }
                    )

                    if tracks.isEmpty {
                        VStack(spacing: AetherTheme.sm) {
                            Image(systemName: "heart")
                                .font(.system(size: 30, weight: .semibold))
                                .foregroundStyle(AetherTheme.textMuted)
                            Text(strings.emptyQueue)
                                .font(.system(size: 14, weight: .medium))
                                .foregroundStyle(AetherTheme.textSecondary)
                        }
                        .padding(.vertical, 52)
                    } else {
                        LazyVStack(spacing: 0) {
                            ForEach(Array(tracks.enumerated()), id: \.element.id) { idx, track in
                                TrackRowView(
                                    track: track,
                                    index: idx + 1,
                                    isActive: track.id == activeTrackId,
                                    isPlaying: isPlaying && track.id == activeTrackId,
                                    isLiked: true,
                                    onTap: { onPlayTrack(track, tracks) },
                                    onMore: { onMoreTrack(track) }
                                )
                            }
                        }
                    }
                }
                .padding(.bottom, AetherTheme.bottomContentInset)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(.hidden, for: .navigationBar)
        .preferredColorScheme(.dark)
    }
}
