import SwiftUI
import CoreImage
import UIKit

// MARK: - Design Tokens

enum AetherTheme {
    // Surfaces & Depth
    static let bgVoid = Color(hex: 0x09090D)
    static let bgShell = Color(hex: 0x0E0E15)
    static let bgSurface = Color(hex: 0x14141E)
    static let bgElevated = Color(hex: 0x1C1C29)

    // Accents
    static let accent = Color(hex: 0x7C5CFF)
    static let accentHover = Color(hex: 0x967BFF)
    static let accentGreen = Color(hex: 0x3FB984)

    // Typography Colors
    static let textPrimary = Color(hex: 0xF5F5FA)
    static let textSecondary = Color(hex: 0xA6A8B8)
    static let textMuted = Color(hex: 0x6E7185)

    // Borders & Semantic
    static let borderSubtle = Color.white.opacity(0.08)
    static let danger = Color(hex: 0xEF4444)

    // Spacing Scale
    static let xs: CGFloat = 4
    static let sm: CGFloat = 8
    static let md: CGFloat = 12
    static let lg: CGFloat = 16
    static let xl: CGFloat = 24

    // Corner Radius Scale
    static let radiusSm: CGFloat = 8
    static let radiusMd: CGFloat = 12
    static let radiusLg: CGFloat = 16
    static let radiusXl: CGFloat = 20

    // Bottom clearance for MiniPlayer + Floating Tab Bar
    static let bottomContentInset: CGFloat = 148
}

// MARK: - Color Hex Extensions

extension Color {
    init(hex: UInt32, alpha: Double = 1.0) {
        let r = Double((hex >> 16) & 0xFF) / 255.0
        let g = Double((hex >> 8) & 0xFF) / 255.0
        let b = Double(hex & 0xFF) / 255.0
        self.init(.sRGB, red: r, green: g, blue: b, opacity: alpha)
    }

    init(hexString: String) {
        let cleaned = hexString
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .replacingOccurrences(of: "#", with: "")
            .uppercased()

        var value: UInt64 = 0
        guard Scanner(string: cleaned).scanHexInt64(&value) else {
            self = AetherTheme.accent
            return
        }

        switch cleaned.count {
        case 6:
            self.init(hex: UInt32(value & 0xFFFFFF))
        case 8:
            let a = Double((value >> 24) & 0xFF) / 255.0
            self.init(hex: UInt32(value & 0xFFFFFF), alpha: a)
        default:
            self = AetherTheme.accent
        }
    }
}

// MARK: - Time & Byte Formatting

func formatTime(_ seconds: Double) -> String {
    guard seconds.isFinite && seconds >= 0 else { return "0:00" }
    let total = Int(seconds.rounded(.down))
    let hours = total / 3600
    let mins = (total % 3600) / 60
    let secs = total % 60
    if hours > 0 {
        return String(format: "%d:%02d:%02d", hours, mins, secs)
    }
    return String(format: "%d:%02d", mins, secs)
}

func formatByteCount(_ bytes: Int64) -> String {
    guard bytes > 0 else { return "0 MB" }
    let gb = Double(bytes) / 1_073_741_824.0
    if gb >= 1.0 {
        return String(format: "%.2f GB", gb)
    }
    let mb = Double(bytes) / 1_048_576.0
    if mb >= 1.0 {
        return String(format: "%.1f MB", mb)
    }
    let kb = Double(bytes) / 1024.0
    return String(format: "%.0f KB", max(1, kb))
}

// MARK: - Artwork Dominant Color Extractor

actor ArtworkColorExtractor {
    static let shared = ArtworkColorExtractor()

    private var cache: [String: Color] = [:]
    private let ciContext = CIContext(options: [.workingColorSpace: kCFNull as Any])

    func dominantColor(for urlString: String?) async -> Color {
        guard let raw = urlString?.trimmingCharacters(in: .whitespacesAndNewlines),
              !raw.isEmpty else {
            return AetherTheme.accent
        }

        if let cached = cache[raw] {
            return cached
        }

        guard let url = URL(string: raw) else {
            return AetherTheme.accent
        }

        do {
            var request = URLRequest(url: url)
            request.timeoutInterval = 8
            request.cachePolicy = .returnCacheDataElseLoad
            let (data, _) = try await URLSession.shared.data(for: request)

            guard let ciImage = CIImage(data: data) else {
                return AetherTheme.accent
            }

            let extent = ciImage.extent
            guard !extent.isEmpty else {
                return AetherTheme.accent
            }

            let extentVector = CIVector(
                x: extent.origin.x,
                y: extent.origin.y,
                z: extent.size.width,
                w: extent.size.height
            )

            guard let filter = CIFilter(
                name: "CIAreaAverage",
                parameters: [
                    kCIInputImageKey: ciImage,
                    kCIInputExtentKey: extentVector
                ]
            ),
            let outputImage = filter.outputImage else {
                return AetherTheme.accent
            }

            var bitmap = [UInt8](repeating: 0, count: 4)
            ciContext.render(
                outputImage,
                toBitmap: &bitmap,
                rowBytes: 4,
                bounds: CGRect(x: 0, y: 0, width: 1, height: 1),
                format: .RGBA8,
                colorSpace: CGColorSpaceCreateDeviceRGB()
            )

            let uiColor = UIColor(
                red: CGFloat(bitmap[0]) / 255.0,
                green: CGFloat(bitmap[1]) / 255.0,
                blue: CGFloat(bitmap[2]) / 255.0,
                alpha: 1.0
            )

            var hue: CGFloat = 0
            var sat: CGFloat = 0
            var bri: CGFloat = 0
            var alpha: CGFloat = 0
            uiColor.getHue(&hue, saturation: &sat, brightness: &bri, alpha: &alpha)

            let tunedSaturation = min(max(sat * 1.25, 0.36), 0.85)
            let tunedBrightness = min(max(bri * 1.15, 0.32), 0.72)

            let vibrantColor = Color(
                uiColor: UIColor(
                    hue: hue,
                    saturation: tunedSaturation,
                    brightness: tunedBrightness,
                    alpha: 1.0
                )
            )

            if cache.count > 120 {
                cache.removeAll()
            }
            cache[raw] = vibrantColor
            return vibrantColor
        } catch {
            return AetherTheme.accent
        }
    }
}

// MARK: - Artwork High-Res Helper

private func resolvedArtworkURL(_ raw: String?, highRes: Bool) -> URL? {
    guard let raw = raw?.trimmingCharacters(in: .whitespacesAndNewlines),
          !raw.isEmpty else {
        return nil
    }
    var target = raw
    if highRes && (raw.contains("lh3.googleusercontent.com") || raw.contains("yt3.ggpht.com")) {
        let replacedW = raw.replacingOccurrences(
            of: #"=w\d+-h\d+[^&]*"#,
            with: "=w900-h900-l90-rj",
            options: .regularExpression
        )
        if replacedW != raw {
            target = replacedW
        } else {
            target = raw.replacingOccurrences(
                of: #"=s\d+[^&]*"#,
                with: "=s900",
                options: .regularExpression
            )
        }
    }
    return URL(string: target)
}

// MARK: - Reusable Components

struct ArtworkView: View {
    let url: String?
    let size: CGFloat
    var cornerRadius: CGFloat = 10
    var highRes: Bool = false
    var circular: Bool = false

    var body: some View {
        let shapeCorner = circular ? size / 2 : cornerRadius
        Group {
            if let imageURL = resolvedArtworkURL(url, highRes: highRes) {
                AsyncImage(url: imageURL, transaction: Transaction(animation: .easeInOut(duration: 0.2))) { phase in
                    switch phase {
                    case .success(let image):
                        image
                            .resizable()
                            .scaledToFill()
                    case .failure, .empty:
                        fallbackPlaceholder
                    @unknown default:
                        fallbackPlaceholder
                    }
                }
            } else {
                fallbackPlaceholder
            }
        }
        .frame(width: size, height: size)
        .clipShape(RoundedRectangle(cornerRadius: shapeCorner, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: shapeCorner, style: .continuous)
                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 0.75)
        )
    }

    private var fallbackPlaceholder: some View {
        ZStack {
            LinearGradient(
                colors: [AetherTheme.bgElevated, AetherTheme.bgSurface],
                startPoint: .topLeading,
                endPoint: .bottomTrailing
            )
            Image(systemName: "music.note")
                .font(.system(size: max(14, size * 0.34), weight: .semibold))
                .foregroundStyle(AetherTheme.textMuted)
        }
    }
}

struct AnimatedEqBars: View {
    var color: Color = AetherTheme.accentGreen
    var isPlaying: Bool = true

    @State private var phase: Bool = false

    private let minHeights: [CGFloat] = [4, 7, 5]
    private let maxHeights: [CGFloat] = [14, 16, 12]
    private let durations: [Double] = [0.42, 0.56, 0.48]

    var body: some View {
        HStack(alignment: .bottom, spacing: 2.5) {
            ForEach(0..<3, id: \.self) { idx in
                RoundedRectangle(cornerRadius: 1.5, style: .continuous)
                    .fill(color)
                    .frame(
                        width: 3,
                        height: isPlaying ? (phase ? maxHeights[idx] : minHeights[idx]) : 4
                    )
                    .animation(
                        isPlaying
                            ? .easeInOut(duration: durations[idx]).repeatForever(autoreverses: true)
                            : .easeOut(duration: 0.2),
                        value: phase
                    )
            }
        }
        .frame(width: 14, height: 16, alignment: .bottom)
        .onAppear {
            if isPlaying { phase = true }
        }
        .onChange(of: isPlaying) { _, playing in
            phase = playing
        }
    }
}

struct SectionHeaderView: View {
    let title: String
    var subtitle: String? = nil
    var actionTitle: String? = nil
    var onAction: (() -> Void)? = nil

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: AetherTheme.sm) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.system(size: 19, weight: .bold, design: .rounded))
                    .foregroundStyle(AetherTheme.textPrimary)
                    .lineLimit(1)
                if let subtitle, !subtitle.isEmpty {
                    Text(subtitle)
                        .font(.system(size: 12.5, weight: .regular))
                        .foregroundStyle(AetherTheme.textSecondary)
                        .lineLimit(1)
                }
            }
            Spacer(minLength: AetherTheme.sm)
            if let actionTitle, let onAction {
                Button(action: onAction) {
                    Text(actionTitle)
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(AetherTheme.accentHover)
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, AetherTheme.lg)
    }
}

struct TrackRowView: View {
    let track: Track
    var index: Int? = nil
    let isActive: Bool
    let isPlaying: Bool
    let isLiked: Bool
    let onTap: () -> Void
    let onMore: () -> Void

    var body: some View {
        HStack(spacing: AetherTheme.md) {
            if let index {
                Group {
                    if isActive {
                        AnimatedEqBars(color: AetherTheme.accentGreen, isPlaying: isPlaying)
                    } else {
                        Text("\(index)")
                            .font(.system(size: 13, weight: .medium, design: .monospaced))
                            .foregroundStyle(AetherTheme.textMuted)
                    }
                }
                .frame(width: 22, alignment: .center)
            }

            ZStack {
                ArtworkView(url: track.artworkUrl, size: 48, cornerRadius: AetherTheme.radiusSm)
                if index == nil && isActive {
                    RoundedRectangle(cornerRadius: AetherTheme.radiusSm, style: .continuous)
                        .fill(Color.black.opacity(0.55))
                        .frame(width: 48, height: 48)
                    AnimatedEqBars(color: AetherTheme.accentGreen, isPlaying: isPlaying)
                }
            }

            VStack(alignment: .leading, spacing: 3) {
                Text(track.title)
                    .font(.system(size: 15, weight: isActive ? .bold : .semibold))
                    .foregroundStyle(isActive ? AetherTheme.accentGreen : AetherTheme.textPrimary)
                    .lineLimit(1)

                HStack(spacing: 5) {
                    if isLiked {
                        Image(systemName: "heart.fill")
                            .font(.system(size: 10, weight: .bold))
                            .foregroundStyle(AetherTheme.accent)
                    }
                    Text(track.artist)
                        .font(.system(size: 13, weight: .regular))
                        .foregroundStyle(AetherTheme.textSecondary)
                        .lineLimit(1)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            if track.durationSec > 0 {
                Text(formatTime(track.durationSec))
                    .font(.system(size: 12, weight: .medium, design: .monospaced))
                    .foregroundStyle(AetherTheme.textMuted)
            }

            Button(action: onMore) {
                Image(systemName: "ellipsis")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(AetherTheme.textSecondary)
                    .frame(width: 34, height: 34)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        }
        .padding(.horizontal, AetherTheme.lg)
        .padding(.vertical, 7)
        .background(
            isActive
                ? AetherTheme.accent.opacity(0.08)
                : Color.clear
        )
        .contentShape(Rectangle())
        .onTapGesture(perform: onTap)
    }
}

struct AlbumCardView: View {
    let album: AlbumItem
    var width: CGFloat = 152
    let onTap: () -> Void

    var body: some View {
        Button(action: onTap) {
            VStack(alignment: .leading, spacing: AetherTheme.sm) {
                ArtworkView(url: album.artworkUrl, size: width, cornerRadius: AetherTheme.radiusMd)
                    .shadow(color: Color.black.opacity(0.32), radius: 8, y: 4)

                VStack(alignment: .leading, spacing: 2) {
                    Text(album.title)
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(AetherTheme.textPrimary)
                        .lineLimit(1)

                    Text(album.artist.isEmpty ? (album.year ?? "") : album.artist)
                        .font(.system(size: 12, weight: .regular))
                        .foregroundStyle(AetherTheme.textSecondary)
                        .lineLimit(1)
                }
            }
            .frame(width: width, alignment: .leading)
        }
        .buttonStyle(.plain)
    }
}

struct ArtistCardView: View {
    let artist: ArtistItem
    var size: CGFloat = 112
    let onTap: () -> Void

    var body: some View {
        Button(action: onTap) {
            VStack(spacing: AetherTheme.sm) {
                ArtworkView(url: artist.artworkUrl, size: size, cornerRadius: size / 2, circular: true)
                    .shadow(color: Color.black.opacity(0.35), radius: 8, y: 4)

                Text(artist.name)
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(AetherTheme.textPrimary)
                    .lineLimit(1)
                    .frame(width: size)
            }
        }
        .buttonStyle(.plain)
    }
}

// MARK: - Wrapping Flow Layout (iOS 16+)

struct FlowLayout: Layout {
    var spacing: CGFloat = 8

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let maxWidth = proposal.width ?? UIScreen.main.bounds.width
        var currentX: CGFloat = 0
        var currentY: CGFloat = 0
        var lineHeight: CGFloat = 0

        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if currentX + size.width > maxWidth && currentX > 0 {
                currentX = 0
                currentY += lineHeight + spacing
                lineHeight = 0
            }
            currentX += size.width + spacing
            lineHeight = max(lineHeight, size.height)
        }
        return CGSize(width: maxWidth, height: currentY + lineHeight)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var currentX = bounds.minX
        var currentY = bounds.minY
        var lineHeight: CGFloat = 0

        for subview in subviews {
            let size = subview.sizeThatFits(.unspecified)
            if currentX + size.width > bounds.maxX && currentX > bounds.minX {
                currentX = bounds.minX
                currentY += lineHeight + spacing
                lineHeight = 0
            }
            subview.place(
                at: CGPoint(x: currentX, y: currentY),
                proposal: ProposedViewSize(size)
            )
            currentX += size.width + spacing
            lineHeight = max(lineHeight, size.height)
        }
    }
}

// MARK: - Sheets

struct TrackOptionsSheet: View {
    let track: Track
    let strings: UiStrings
    let isLiked: Bool
    let playlists: [PlaylistModel]
    let onToggleLike: () -> Void
    let onAddToQueue: () -> Void
    let onStartRadio: () -> Void
    let onShare: () -> Void
    let onAddToPlaylist: (String) -> Void
    let onCreateAndAdd: (String) -> Void
    var onRemoveFromPlaylist: (() -> Void)? = nil
    var onOpenArtist: ((String) -> Void)? = nil

    @Environment(\.dismiss) private var dismiss
    @State private var showPlaylistPicker = false
    @State private var newPlaylistName = ""

    var body: some View {
        NavigationStack {
            ZStack {
                AetherTheme.bgShell.ignoresSafeArea()

                ScrollView {
                    VStack(spacing: AetherTheme.md) {
                        // Track Header
                        HStack(spacing: AetherTheme.md) {
                            ArtworkView(url: track.artworkUrl, size: 58, cornerRadius: AetherTheme.radiusMd)
                            VStack(alignment: .leading, spacing: 3) {
                                Text(track.title)
                                    .font(.system(size: 16, weight: .bold))
                                    .foregroundStyle(AetherTheme.textPrimary)
                                    .lineLimit(2)
                                Text(track.artist)
                                    .font(.system(size: 13.5, weight: .medium))
                                    .foregroundStyle(AetherTheme.textSecondary)
                                    .lineLimit(1)
                            }
                            Spacer()
                        }
                        .padding(AetherTheme.lg)
                        .background(AetherTheme.bgSurface)
                        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
                        .overlay(
                            RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                        )

                        if showPlaylistPicker {
                            playlistPickerSection
                        } else {
                            mainActionsSection
                        }
                    }
                    .padding(AetherTheme.lg)
                }
            }
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    if showPlaylistPicker {
                        Button(strings.cancel) {
                            withAnimation(.easeInOut(duration: 0.2)) {
                                showPlaylistPicker = false
                            }
                        }
                        .foregroundStyle(AetherTheme.textSecondary)
                    }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        dismiss()
                    } label: {
                        Image(systemName: "xmark.circle.fill")
                            .font(.system(size: 20))
                            .foregroundStyle(AetherTheme.textMuted)
                    }
                }
            }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .preferredColorScheme(.dark)
    }

    private var mainActionsSection: some View {
        VStack(spacing: 2) {
            optionRow(
                icon: isLiked ? "heart.fill" : "heart",
                tint: isLiked ? AetherTheme.accent : AetherTheme.textPrimary,
                title: isLiked ? "\(strings.likedSongs) ✓" : strings.likedSongs
            ) {
                onToggleLike()
                dismiss()
            }

            optionRow(icon: "text.badge.plus", title: strings.addToQueue) {
                onAddToQueue()
                dismiss()
            }

            optionRow(icon: "plus.rectangle.on.folder", title: strings.addToPlaylist) {
                withAnimation(.easeInOut(duration: 0.2)) {
                    showPlaylistPicker = true
                }
            }

            optionRow(icon: "dot.radiowaves.left.and.right", title: strings.startRadio) {
                onStartRadio()
                dismiss()
            }

            optionRow(icon: "square.and.arrow.up", title: strings.shareCard) {
                dismiss()
                onShare()
            }

            if let artistId = track.artistId, !artistId.isEmpty, let onOpenArtist {
                optionRow(icon: "person.crop.circle", title: strings.openArtist) {
                    dismiss()
                    onOpenArtist(artistId)
                }
            }

            if let onRemoveFromPlaylist {
                Divider()
                    .background(AetherTheme.borderSubtle)
                    .padding(.vertical, AetherTheme.xs)
                optionRow(icon: "trash", tint: AetherTheme.danger, title: strings.delete) {
                    onRemoveFromPlaylist()
                    dismiss()
                }
            }
        }
        .padding(.vertical, AetherTheme.xs)
        .background(AetherTheme.bgSurface)
        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
        )
    }

    private var playlistPickerSection: some View {
        VStack(alignment: .leading, spacing: AetherTheme.md) {
            Text(strings.addToPlaylist)
                .font(.system(size: 15, weight: .bold))
                .foregroundStyle(AetherTheme.textPrimary)

            HStack(spacing: AetherTheme.sm) {
                TextField(strings.playlistNamePlaceholder, text: $newPlaylistName)
                    .font(.system(size: 14))
                    .foregroundStyle(AetherTheme.textPrimary)
                    .padding(.horizontal, AetherTheme.md)
                    .padding(.vertical, 10)
                    .background(AetherTheme.bgElevated)
                    .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                            .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                    )

                Button {
                    let trimmed = newPlaylistName.trimmingCharacters(in: .whitespacesAndNewlines)
                    guard !trimmed.isEmpty else { return }
                    onCreateAndAdd(trimmed)
                    dismiss()
                } label: {
                    Text(strings.create)
                        .font(.system(size: 13.5, weight: .bold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 10)
                        .background(AetherTheme.accent)
                        .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                }
                .disabled(newPlaylistName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                .opacity(newPlaylistName.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? 0.5 : 1)
            }

            if !playlists.isEmpty {
                VStack(spacing: 2) {
                    ForEach(playlists) { playlist in
                        Button {
                            onAddToPlaylist(playlist.id)
                            dismiss()
                        } label: {
                            HStack(spacing: AetherTheme.md) {
                                ArtworkView(url: playlist.artworkUrl, size: 42, cornerRadius: AetherTheme.radiusSm)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(playlist.name)
                                        .font(.system(size: 14.5, weight: .semibold))
                                        .foregroundStyle(AetherTheme.textPrimary)
                                        .lineLimit(1)
                                    Text("\(playlist.tracks.count) \(strings.songs.lowercased())")
                                        .font(.system(size: 12))
                                        .foregroundStyle(AetherTheme.textSecondary)
                                }
                                Spacer()
                                Image(systemName: "plus.circle.fill")
                                    .font(.system(size: 18))
                                    .foregroundStyle(AetherTheme.accent)
                            }
                            .padding(.horizontal, AetherTheme.md)
                            .padding(.vertical, 8)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
                .background(AetherTheme.bgSurface)
                .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: AetherTheme.radiusLg, style: .continuous)
                        .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                )
            }
        }
    }

    private func optionRow(
        icon: String,
        tint: Color = AetherTheme.textPrimary,
        title: String,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            HStack(spacing: AetherTheme.md) {
                Image(systemName: icon)
                    .font(.system(size: 17, weight: .semibold))
                    .foregroundStyle(tint)
                    .frame(width: 26, alignment: .center)
                Text(title)
                    .font(.system(size: 15, weight: .medium))
                    .foregroundStyle(tint == AetherTheme.danger ? AetherTheme.danger : AetherTheme.textPrimary)
                Spacer()
            }
            .padding(.horizontal, AetherTheme.lg)
            .padding(.vertical, 13)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

struct CreatePlaylistSheet: View {
    let strings: UiStrings
    let onCreate: (String, String?) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var descriptionText = ""

    private var canSubmit: Bool {
        !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    var body: some View {
        NavigationStack {
            ZStack {
                AetherTheme.bgShell.ignoresSafeArea()

                VStack(alignment: .leading, spacing: AetherTheme.lg) {
                    VStack(alignment: .leading, spacing: AetherTheme.sm) {
                        Text(strings.playlistNamePlaceholder)
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(AetherTheme.textSecondary)

                        TextField(strings.playlistNamePlaceholder, text: $name)
                            .font(.system(size: 16, weight: .medium))
                            .foregroundStyle(AetherTheme.textPrimary)
                            .padding(AetherTheme.md)
                            .background(AetherTheme.bgElevated)
                            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                            )
                    }

                    VStack(alignment: .leading, spacing: AetherTheme.sm) {
                        Text(strings.createPlaylist == "Yeni Liste" ? "Açıklama (Opsiyonel)" : "Description (Optional)")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(AetherTheme.textSecondary)

                        TextField("", text: $descriptionText, axis: .vertical)
                            .lineLimit(2...4)
                            .font(.system(size: 14.5))
                            .foregroundStyle(AetherTheme.textPrimary)
                            .padding(AetherTheme.md)
                            .background(AetherTheme.bgElevated)
                            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                            )
                    }

                    Button {
                        let trimmedName = name.trimmingCharacters(in: .whitespacesAndNewlines)
                        let trimmedDesc = descriptionText.trimmingCharacters(in: .whitespacesAndNewlines)
                        onCreate(trimmedName, trimmedDesc.isEmpty ? nil : trimmedDesc)
                        dismiss()
                    } label: {
                        Text(strings.create)
                            .font(.system(size: 15, weight: .bold))
                            .foregroundStyle(.white)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 14)
                            .background(canSubmit ? AetherTheme.accent : AetherTheme.bgElevated)
                            .clipShape(Capsule())
                    }
                    .disabled(!canSubmit)

                    Spacer()
                }
                .padding(AetherTheme.lg)
            }
            .navigationTitle(strings.createPlaylist)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button(strings.cancel) { dismiss() }
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            }
        }
        .presentationDetents([.medium])
        .presentationDragIndicator(.visible)
        .preferredColorScheme(.dark)
    }
}

struct ImportPlaylistSheet: View {
    let strings: UiStrings
    let isBusy: Bool
    let onImport: (String) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var urlText = ""

    private var canSubmit: Bool {
        !isBusy && !urlText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    var body: some View {
        NavigationStack {
            ZStack {
                AetherTheme.bgShell.ignoresSafeArea()

                VStack(alignment: .leading, spacing: AetherTheme.lg) {
                    VStack(alignment: .leading, spacing: AetherTheme.sm) {
                        Text(strings.importPlaylist)
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(AetherTheme.textSecondary)

                        TextField(strings.importUrlPlaceholder, text: $urlText)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .keyboardType(.URL)
                            .font(.system(size: 14.5))
                            .foregroundStyle(AetherTheme.textPrimary)
                            .padding(AetherTheme.md)
                            .background(AetherTheme.bgElevated)
                            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                            )
                    }

                    Button {
                        let trimmed = urlText.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard !trimmed.isEmpty else { return }
                        onImport(trimmed)
                        dismiss()
                    } label: {
                        HStack(spacing: AetherTheme.sm) {
                            if isBusy {
                                ProgressView()
                                    .tint(.white)
                                    .scaleEffect(0.85)
                            } else {
                                Image(systemName: "arrow.down.circle.fill")
                                    .font(.system(size: 16, weight: .semibold))
                            }
                            Text(strings.importPlaylist)
                                .font(.system(size: 15, weight: .bold))
                        }
                        .foregroundStyle(.white)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 14)
                        .background(canSubmit ? AetherTheme.accent : AetherTheme.bgElevated)
                        .clipShape(Capsule())
                    }
                    .disabled(!canSubmit)

                    Spacer()
                }
                .padding(AetherTheme.lg)
            }
            .navigationTitle(strings.importPlaylist)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button(strings.cancel) { dismiss() }
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            }
        }
        .presentationDetents([.height(290)])
        .presentationDragIndicator(.visible)
        .preferredColorScheme(.dark)
    }
}

struct JoinPlaylistCodeSheet: View {
    let strings: UiStrings
    let onJoin: (String) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var code = ""

    private var normalizedCode: String {
        code.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
    }

    var body: some View {
        NavigationStack {
            ZStack {
                AetherTheme.bgShell.ignoresSafeArea()

                VStack(alignment: .leading, spacing: AetherTheme.lg) {
                    VStack(alignment: .leading, spacing: AetherTheme.sm) {
                        Text(strings.inviteCodePlaceholder)
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(AetherTheme.textSecondary)

                        TextField("ABC123", text: $code)
                            .textInputAutocapitalization(.characters)
                            .autocorrectionDisabled()
                            .font(.system(size: 20, weight: .bold, design: .monospaced))
                            .multilineTextAlignment(.center)
                            .foregroundStyle(AetherTheme.textPrimary)
                            .padding(AetherTheme.md)
                            .background(AetherTheme.bgElevated)
                            .clipShape(RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: AetherTheme.radiusMd, style: .continuous)
                                    .strokeBorder(AetherTheme.borderSubtle, lineWidth: 1)
                            )
                            .onChange(of: code) { _, newValue in
                                let filtered = newValue.uppercased().filter { $0.isLetter || $0.isNumber }
                                if filtered != newValue {
                                    code = String(filtered.prefix(12))
                                }
                            }
                    }

                    Button {
                        guard !normalizedCode.isEmpty else { return }
                        onJoin(normalizedCode)
                        dismiss()
                    } label: {
                        HStack(spacing: AetherTheme.sm) {
                            Image(systemName: "person.badge.plus")
                                .font(.system(size: 16, weight: .semibold))
                            Text(strings.joinByCode)
                                .font(.system(size: 15, weight: .bold))
                        }
                        .foregroundStyle(.white)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 14)
                        .background(!normalizedCode.isEmpty ? AetherTheme.accent : AetherTheme.bgElevated)
                        .clipShape(Capsule())
                    }
                    .disabled(normalizedCode.isEmpty)

                    Spacer()
                }
                .padding(AetherTheme.lg)
            }
            .navigationTitle(strings.joinByCode)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button(strings.cancel) { dismiss() }
                        .foregroundStyle(AetherTheme.textSecondary)
                }
            }
        }
        .presentationDetents([.height(290)])
        .presentationDragIndicator(.visible)
        .preferredColorScheme(.dark)
    }
}
