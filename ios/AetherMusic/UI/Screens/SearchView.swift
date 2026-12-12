import SwiftUI

struct SearchView: View {
    @Binding var query: String
    let results: SearchResults?
    let isSearching: Bool
    let recentSearches: [String]
    let language: AppLanguage
    let activeTrackId: String?
    let isPlaying: Bool
    let likedIds: Set<String>
    let strings: UiStrings

    let onSubmitQuery: (String) -> Void
    let onSelectHistory: (String) -> Void
    let onRemoveHistory: (String) -> Void
    let onClearHistory: () -> Void
    let onPickGenre: (GenreCategory) -> Void
    let onPlayTrack: (Track, [Track]) -> Void
    let onMoreTrack: (Track) -> Void
    let onOpenAlbum: (AlbumItem) -> Void
    let onOpenArtist: (ArtistItem) -> Void

    @FocusState private var isSearchFocused: Bool

    private var trimmedQuery: String {
        query.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        ZStack(alignment: .top) {
            AetherTheme.bgVoid.ignoresSafeArea()

            ScrollView(.vertical, showsIndicators: false) {
                LazyVStack(alignment: .leading, spacing: AetherTheme.xl) {
                    headerAndSearchBar

                    if trimmedQuery.isEmpty {
                        if !recentSearches.isEmpty {
                            recentSearchesSection
                        }
                        browseGenresSection
                    } else if isSearching && (results == nil || results?.query != trimmedQuery) {
                        searchingIndicator
                    } else if let results {
                        let hasAny = !results.tracks.isEmpty || !results.albums.isEmpty || !results.artists.isEmpty
                        if !hasAny && !isSearching {
                            emptyResultsView
                        } else {
                            searchResultsContent(results)
                        }
                    } else {
                        searchingIndicator
                    }
                }
                .padding(.top, AetherTheme.md)
                .padding(.bottom, AetherTheme.bottomContentInset)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .preferredColorScheme(.dark)
    }

    // MARK: - Header & Pill Search Bar

    private var headerAndSearchBar: some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            Text(strings.navSearch)
                .font(.system(size: 28, weight: .bold, design: .rounded))
                .foregroundStyle(AetherTheme.textPrimary)
                .padding(.horizontal, AetherTheme.lg)

            HStack(spacing: 10) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(isSearchFocused ? AetherTheme.accentHover : AetherTheme.textSecondary)

                TextField(
                    "",
                    text: $query,
                    prompt: Text(strings.searchPlaceholder)
                        .foregroundStyle(AetherTheme.textMuted)
                )
                .font(.system(size: 15, weight: .medium))
                .foregroundStyle(AetherTheme.textPrimary)
                .focused($isSearchFocused)
                .submitLabel(.search)
                .autocorrectionDisabled()
                .onSubmit {
                    let q = trimmedQuery
                    if !q.isEmpty {
                        onSubmitQuery(q)
                    }
                }

                if isSearching && !trimmedQuery.isEmpty {
                    ProgressView()
                        .tint(AetherTheme.accentHover)
                        .scaleEffect(0.75)
                }

                if !query.isEmpty {
                    Button {
                        query = ""
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.system(size: 17))
                            .foregroundStyle(AetherTheme.textMuted)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
            .background(AetherTheme.bgElevated)
            .clipShape(Capsule())
            .overlay(
                Capsule()
                    .strokeBorder(
                        isSearchFocused ? AetherTheme.accent.opacity(0.7) : AetherTheme.borderSubtle,
                        lineWidth: 1
                    )
            )
            .padding(.horizontal, AetherTheme.lg)
        }
    }

    // MARK: - Recent Searches (Flow Pills with Individual × Delete + Clear All)

    private var recentSearchesSection: some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            SectionHeaderView(
                title: strings.recentSearches,
                actionTitle: strings.clearAll,
                onAction: onClearHistory
            )

            FlowLayout(spacing: AetherTheme.sm) {
                ForEach(recentSearches, id: \.self) { term in
                    HStack(spacing: 6) {
                        Button {
                            isSearchFocused = false
                            onSelectHistory(term)
                        } label: {
                            HStack(spacing: 6) {
                                Image(systemName: "clock.arrow.circlepath")
                                    .font(.system(size: 11.5, weight: .semibold))
                                    .foregroundStyle(AetherTheme.textMuted)
                                Text(term)
                                    .font(.system(size: 13.5, weight: .medium))
                                    .foregroundStyle(AetherTheme.textPrimary)
                                    .lineLimit(1)
                            }
                            .padding(.leading, 12)
                            .padding(.vertical, 8)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)

                        Button {
                            withAnimation(.easeInOut(duration: 0.18)) {
                                onRemoveHistory(term)
                            }
                        } label: {
                            Image(systemName: "xmark")
                                .font(.system(size: 10.5, weight: .bold))
                                .foregroundStyle(AetherTheme.textSecondary)
                                .frame(width: 24, height: 28)
                                .padding(.trailing, 4)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                    .background(AetherTheme.bgSurface)
                    .clipShape(Capsule())
                    .overlay(
                        Capsule()
                            .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                    )
                }
            }
            .padding(.horizontal, AetherTheme.lg)
        }
    }

    // MARK: - Browse Genres (2-Column 112pt Dual-Tone Vinyl Disc Cards)

    private var browseGenresSection: some View {
        let columns = [
            GridItem(.flexible(), spacing: AetherTheme.md),
            GridItem(.flexible(), spacing: AetherTheme.md)
        ]

        return VStack(alignment: .leading, spacing: AetherTheme.md) {
            SectionHeaderView(
                title: strings.browseGenres,
                subtitle: strings.browseGenresSubtitle
            )

            LazyVGrid(columns: columns, spacing: AetherTheme.md) {
                ForEach(defaultGenres) { genre in
                    genreCard(genre)
                }
            }
            .padding(.horizontal, AetherTheme.lg)
        }
    }

    private func genreCard(_ genre: GenreCategory) -> some View {
        Button {
            isSearchFocused = false
            onPickGenre(genre)
        } label: {
            ZStack(alignment: .topLeading) {
                // Dual-tone vibrant gradient base
                LinearGradient(
                    colors: [Color(hex: genre.colorHex), Color(hex: genre.color2Hex)],
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                )

                // Subtle top-left sheen
                LinearGradient(
                    colors: [Color.white.opacity(0.14), Color.clear],
                    startPoint: .topLeading,
                    endPoint: .center
                )

                // Decorative bottom-right vinyl disc clipped neatly inside the card
                vinylDiscDecoration(accentHex: genre.colorHex)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                    .offset(x: 20, y: 20)

                // Top-left icon badge + Title + Artist subtitle
                VStack(alignment: .leading, spacing: 0) {
                    ZStack {
                        RoundedRectangle(cornerRadius: 8, style: .continuous)
                            .fill(Color.black.opacity(0.24))
                            .overlay(
                                RoundedRectangle(cornerRadius: 8, style: .continuous)
                                    .strokeBorder(Color.white.opacity(0.2), lineWidth: 0.75)
                            )
                        Image(systemName: genre.sfSymbol)
                            .font(.system(size: 13, weight: .bold))
                            .foregroundStyle(.white)
                    }
                    .frame(width: 28, height: 28)

                    Spacer(minLength: 6)

                    Text(genre.name(for: language))
                        .font(.system(size: 15, weight: .bold, design: .rounded))
                        .foregroundStyle(.white)
                        .lineLimit(2)
                        .multilineTextAlignment(.leading)
                        .shadow(color: Color.black.opacity(0.25), radius: 2, y: 1)

                    Text(genre.subtitle(for: language))
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(Color.white.opacity(0.82))
                        .lineLimit(1)
                        .padding(.top, 2)
                }
                .padding(12)
                .padding(.trailing, 22)
            }
            .frame(height: 112)
            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                    .strokeBorder(Color.white.opacity(0.12), lineWidth: 0.75)
            )
            .shadow(color: Color(hex: genre.color2Hex).opacity(0.28), radius: 8, y: 4)
        }
        .buttonStyle(.plain)
    }

    private func vinylDiscDecoration(accentHex: UInt32) -> some View {
        ZStack {
            Circle()
                .fill(Color.black.opacity(0.36))
                .frame(width: 72, height: 72)

            Circle()
                .strokeBorder(Color.white.opacity(0.14), lineWidth: 1.5)
                .frame(width: 58, height: 58)

            Circle()
                .strokeBorder(Color.white.opacity(0.1), lineWidth: 1)
                .frame(width: 44, height: 44)

            Circle()
                .fill(Color(hex: accentHex).opacity(0.85))
                .frame(width: 24, height: 24)
                .overlay(
                    Circle().strokeBorder(Color.white.opacity(0.35), lineWidth: 1)
                )

            Circle()
                .fill(Color.black.opacity(0.65))
                .frame(width: 7, height: 7)
        }
        .allowsHitTesting(false)
    }

    // MARK: - Search Results

    @ViewBuilder
    private func searchResultsContent(_ results: SearchResults) -> some View {
        if let topTrack = results.tracks.first {
            VStack(alignment: .leading, spacing: AetherTheme.md) {
                SectionHeaderView(title: strings.topResult)
                topResultCard(track: topTrack, queue: results.tracks)
            }
        }

        if !results.tracks.isEmpty {
            VStack(alignment: .leading, spacing: AetherTheme.sm) {
                SectionHeaderView(title: strings.songs)
                VStack(spacing: 0) {
                    ForEach(results.tracks) { track in
                        TrackRowView(
                            track: track,
                            isActive: track.id == activeTrackId,
                            isPlaying: isPlaying && track.id == activeTrackId,
                            isLiked: likedIds.contains(track.id),
                            onTap: {
                                isSearchFocused = false
                                onPlayTrack(track, results.tracks)
                            },
                            onMore: { onMoreTrack(track) }
                        )
                    }
                }
            }
        }

        if !results.albums.isEmpty {
            VStack(alignment: .leading, spacing: AetherTheme.md) {
                SectionHeaderView(title: strings.albums)
                ScrollView(.horizontal, showsIndicators: false) {
                    LazyHStack(alignment: .top, spacing: AetherTheme.md) {
                        ForEach(results.albums) { album in
                            AlbumCardView(album: album, width: 152) {
                                isSearchFocused = false
                                onOpenAlbum(album)
                            }
                        }
                    }
                    .padding(.horizontal, AetherTheme.lg)
                }
            }
        }

        if !results.artists.isEmpty {
            VStack(alignment: .leading, spacing: AetherTheme.md) {
                SectionHeaderView(title: strings.artists)
                ScrollView(.horizontal, showsIndicators: false) {
                    LazyHStack(alignment: .top, spacing: AetherTheme.md) {
                        ForEach(results.artists) { artist in
                            ArtistCardView(artist: artist, size: 112) {
                                isSearchFocused = false
                                onOpenArtist(artist)
                            }
                        }
                    }
                    .padding(.horizontal, AetherTheme.lg)
                }
            }
        }
    }

    private func topResultCard(track: Track, queue: [Track]) -> some View {
        let isActive = track.id == activeTrackId
        return Button {
            isSearchFocused = false
            onPlayTrack(track, queue)
        } label: {
            HStack(spacing: AetherTheme.md) {
                ArtworkView(url: track.artworkUrl, size: 74, cornerRadius: AetherTheme.radiusMd)
                    .shadow(color: Color.black.opacity(0.35), radius: 8, y: 4)

                VStack(alignment: .leading, spacing: 4) {
                    Text(track.title)
                        .font(.system(size: 17, weight: .bold))
                        .foregroundStyle(isActive ? AetherTheme.accentGreen : AetherTheme.textPrimary)
                        .lineLimit(2)

                    Text(track.artist)
                        .font(.system(size: 13.5, weight: .medium))
                        .foregroundStyle(AetherTheme.textSecondary)
                        .lineLimit(1)

                    if track.durationSec > 0 {
                        Text(formatTime(track.durationSec))
                            .font(.system(size: 11.5, weight: .medium, design: .monospaced))
                            .foregroundStyle(AetherTheme.textMuted)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)

                ZStack {
                    Circle()
                        .fill(AetherTheme.accentGreen)
                        .frame(width: 46, height: 46)
                        .shadow(color: AetherTheme.accentGreen.opacity(0.35), radius: 8, y: 3)

                    Image(systemName: (isActive && isPlaying) ? "pause.fill" : "play.fill")
                        .font(.system(size: 18, weight: .bold))
                        .foregroundStyle(.black)
                        .offset(x: (isActive && isPlaying) ? 0 : 1.5)
                }
            }
            .padding(14)
            .background(AetherTheme.bgSurface)
            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
            )
            .padding(.horizontal, AetherTheme.lg)
        }
        .buttonStyle(.plain)
    }

    private var searchingIndicator: some View {
        VStack(spacing: AetherTheme.md) {
            ProgressView()
                .tint(AetherTheme.accent)
                .scaleEffect(1.1)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 56)
    }

    private var emptyResultsView: some View {
        VStack(spacing: AetherTheme.md) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 32, weight: .semibold))
                .foregroundStyle(AetherTheme.textMuted)
            Text(strings.noResults)
                .font(.system(size: 16, weight: .semibold))
                .foregroundStyle(AetherTheme.textSecondary)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 64)
    }
}
