import SwiftUI
import UIKit

// MARK: - Spotify-Grade Share Studio Modal

struct ShareStudioView: View {
    let track: Track
    let strings: UiStrings
    var language: AppLanguage = .tr
    let lyrics: LyricsResult?
    var canvasMedia: CanvasMedia? = nil
    var initialMode: ShareMode = .track
    var currentTime: Double = 0
    var duration: Double = 0
    var onFetchLyricsIfMissing: (() async -> LyricsResult?)? = nil
    var onFetchCanvasIfMissing: (() async -> CanvasMedia?)? = nil
    let onDismiss: () -> Void

    @State private var mode: ShareMode = .track
    @State private var theme: ShareCardTheme = .album
    @State private var albumAccent: Color = Color(hex: 0x5A3EE0)
    @State private var artworkImage: UIImage? = nil
    @State private var resolvedLyrics: LyricsResult? = nil
    @State private var resolvedCanvas: CanvasMedia? = nil
    @State private var canvasFrameImage: UIImage? = nil
    @State private var selectedLineIndices: [Int] = []
    @State private var previewImage: UIImage? = nil
    @State private var storyOverlayImage: UIImage? = nil
    @State private var isRendering: Bool = false
    @State private var exportingLabel: String? = nil
    @State private var toastMessage: String? = nil

    private var isExporting: Bool {
        exportingLabel != nil
    }

    private var lyricLines: [String] {
        resolvedLyrics?.selectableLines ?? []
    }

    private var chosenLyrics: [String] {
        selectedLineIndices
            .sorted()
            .compactMap { idx in
                (idx >= 0 && idx < lyricLines.count) ? lyricLines[idx] : nil
            }
    }

    /// Snaps the shared progress bar timestamp to the first selected synced lyric line,
    /// or falls back to the live playback position when no synced line is selected.
    private var sharedProgressSec: Double {
        if let synced = resolvedLyrics?.synced,
           !synced.isEmpty,
           let firstIdx = selectedLineIndices.min(),
           firstIdx >= 0 && firstIdx < synced.count {
            return max(0, Double(synced[firstIdx].timeMs) / 1000.0)
        }
        return max(0, currentTime)
    }

    private var effectiveDurationSec: Double {
        if duration > 0 { return duration }
        if track.durationSec > 0 { return track.durationSec }
        return 180.0
    }

    private var hasLiveMovingCanvas: Bool {
        guard mode == .story, let videoUrl = resolvedCanvas?.videoUrl else { return false }
        return !videoUrl.isEmpty
    }

    private var shareCaption: String {
        "\(track.title) — \(track.artist)\nhttps://music.youtube.com/watch?v=\(track.videoId)"
    }

    private var renderKey: String {
        let progBucket = Int(sharedProgressSec.rounded())
        let durBucket = Int(effectiveDurationSec.rounded())
        return "\(track.id)|\(mode.rawValue)|\(theme.rawValue)|\(selectedLineIndices.sorted())|\(progBucket)|\(durBucket)|\(artworkImage != nil)|\(canvasFrameImage != nil)|\(albumAccent.description)"
    }

    var body: some View {
        ZStack {
            LinearGradient(
                stops: [
                    .init(color: Color(hex: 0x14141E), location: 0.0),
                    .init(color: Color(hex: 0x0D0D13), location: 0.55),
                    .init(color: Color(hex: 0x08080C), location: 1.0)
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            .ignoresSafeArea()

            VStack(spacing: 12) {
                // Header
                headerView

                // 3-Mode Segmented Pill (Track Card | Lyrics Card | Canvas Story)
                modeSegmentedControl

                // Scrollable Center: Live Rendered Preview + 6 Swatches + Optional Lyrics Picker
                ScrollView(showsIndicators: false) {
                    VStack(spacing: 16) {
                        previewCardContainer

                        colorSwatchesRow

                        if mode == .lyrics || (mode == .story && !lyricLines.isEmpty) {
                            lyricsLinePickerSection
                        }
                    }
                    .padding(.vertical, 4)
                }

                // Bottom Branded Destination Bar
                destinationShareBar
            }
            .padding(.horizontal, 18)
            .padding(.top, 8)
            .padding(.bottom, 10)

            // Subtle Feedback Toast Pill
            if let toastMessage {
                VStack {
                    Spacer()
                    Text(toastMessage)
                        .font(.system(size: 13, weight: .bold))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 16)
                        .padding(.vertical, 10)
                        .background(AetherTheme.bgElevated.opacity(0.96))
                        .clipShape(Capsule())
                        .overlay(
                            Capsule()
                                .strokeBorder(AetherTheme.accentGreen.opacity(0.45), lineWidth: 1)
                        )
                        .shadow(color: Color.black.opacity(0.45), radius: 12, y: 4)
                        .padding(.bottom, 108)
                }
                .transition(.opacity.combined(with: .move(edge: .bottom)))
                .allowsHitTesting(false)
            }

            // Sleek MP4 / Card Export Loading Overlay
            if let label = exportingLabel {
                ZStack {
                    Color.black.opacity(0.65)
                        .ignoresSafeArea()

                    VStack(spacing: 14) {
                        ProgressView()
                            .tint(AetherTheme.accent)
                            .scaleEffect(1.2)
                        Text(label)
                            .font(.system(size: 13.5, weight: .semibold))
                            .foregroundStyle(.white)
                            .multilineTextAlignment(.center)
                    }
                    .padding(.horizontal, 28)
                    .padding(.vertical, 22)
                    .background(Color(hex: 0x181824))
                    .clipShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 20, style: .continuous)
                            .strokeBorder(Color.white.opacity(0.14), lineWidth: 1)
                    )
                    .shadow(color: Color.black.opacity(0.5), radius: 24, y: 10)
                    .padding(.horizontal, 32)
                }
                .transition(.opacity)
            }
        }
        .preferredColorScheme(.dark)
        .onAppear {
            mode = initialMode
            resolvedLyrics = lyrics
            resolvedCanvas = canvasMedia
            preselectActiveLyricsIfNeeded()
        }
        .task(id: track.id) {
            await loadStudioAssets()
        }
        .task(id: renderKey) {
            await renderPreviewCard()
        }
    }

    // MARK: - Header

    private var headerView: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text(strings.shareStudio)
                    .font(.system(size: 19, weight: .heavy))
                    .foregroundStyle(.white)
                Text("\(track.title) • \(track.artist)")
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(AetherTheme.textSecondary)
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            Button(action: onDismiss) {
                Image(systemName: "xmark")
                    .font(.system(size: 15, weight: .bold))
                    .foregroundStyle(.white)
                    .frame(width: 34, height: 34)
                    .background(Color.white.opacity(0.10))
                    .clipShape(Circle())
            }
            .buttonStyle(.plain)
        }
    }

    // MARK: - 3-Mode Segmented Pill

    private var modeSegmentedControl: some View {
        HStack(spacing: 4) {
            ForEach(ShareMode.allCases) { item in
                let isSelected = mode == item
                Button {
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    withAnimation(.easeInOut(duration: 0.18)) {
                        mode = item
                    }
                } label: {
                    HStack(spacing: 5) {
                        Image(systemName: symbol(for: item))
                            .font(.system(size: 12.5, weight: .semibold))
                        Text(item.label(for: language))
                            .font(.system(size: 12, weight: isSelected ? .bold : .medium))
                            .lineLimit(1)
                    }
                    .foregroundStyle(isSelected ? .white : AetherTheme.textSecondary)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 9)
                    .padding(.horizontal, 6)
                    .background(isSelected ? AetherTheme.accent : Color.clear)
                    .clipShape(RoundedRectangle(cornerRadius: 11, style: .continuous))
                }
                .buttonStyle(.plain)
            }
        }
        .padding(4)
        .background(Color(hex: 0x1A1A26))
        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .strokeBorder(Color.white.opacity(0.08), lineWidth: 1)
        )
    }

    private func symbol(for mode: ShareMode) -> String {
        switch mode {
        case .track: return "music.note"
        case .lyrics: return "quote.opening"
        case .story: return "film"
        }
    }

    // MARK: - Live Card Preview

    private var previewCardContainer: some View {
        let aspect: CGFloat = mode == .story ? (9.0 / 16.0) : (4.0 / 5.0)
        let maxHeight: CGFloat = (mode == .lyrics && !lyricLines.isEmpty) ? 268 : 356

        return Color(hex: 0x161620)
            .aspectRatio(aspect, contentMode: .fit)
            .frame(maxHeight: maxHeight)
            .overlay {
                if hasLiveMovingCanvas, let media = resolvedCanvas, let videoUrl = media.videoUrl {
                    ZStack {
                        // Live looping Video Canvas underneath transparent Story overlay
                        VideoCanvasPlayerView(
                            videoUrl: videoUrl,
                            userAgent: media.userAgent,
                            isPlaying: !isExporting
                        )
                        .allowsHitTesting(false)

                        if let overlay = storyOverlayImage {
                            Image(uiImage: overlay)
                                .resizable()
                                .scaledToFill()
                                .allowsHitTesting(false)
                        }

                        // Subtle "MP4 CANLI" indicator pill
                        VStack {
                            HStack {
                                Text(language == .tr ? "MP4 CANLI" : "LIVE MP4")
                                    .font(.system(size: 9.5, weight: .bold))
                                    .foregroundStyle(AetherTheme.accentGreen)
                                    .padding(.horizontal, 8)
                                    .padding(.vertical, 3.5)
                                    .background(Color.black.opacity(0.58))
                                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                                    .overlay(
                                        RoundedRectangle(cornerRadius: 8, style: .continuous)
                                            .strokeBorder(AetherTheme.accentGreen.opacity(0.35), lineWidth: 0.75)
                                    )
                                Spacer()
                            }
                            Spacer()
                        }
                        .padding(10)
                        .allowsHitTesting(false)
                    }
                } else if let img = previewImage {
                    Image(uiImage: img)
                        .resizable()
                        .scaledToFill()
                } else {
                    ProgressView()
                        .tint(.white)
                }
            }
            .overlay(alignment: .topTrailing) {
                if isRendering && previewImage != nil {
                    ProgressView()
                        .tint(.white)
                        .scaleEffect(0.75)
                        .padding(7)
                        .background(Color.black.opacity(0.55))
                        .clipShape(Circle())
                        .padding(10)
                }
            }
            .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 18, style: .continuous)
                    .strokeBorder(Color.white.opacity(0.10), lineWidth: 1)
            )
            .shadow(color: Color.black.opacity(0.55), radius: 22, y: 10)
    }

    // MARK: - 6 Color Theme Swatches

    private var colorSwatchesRow: some View {
        HStack(spacing: 12) {
            ForEach(ShareCardTheme.allCases) { swatchTheme in
                let isSelected = theme == swatchTheme
                let fillColor: Color = swatchTheme == .album ? albumAccent : Color(hex: swatchTheme.primaryHex)

                Button {
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    withAnimation(.easeInOut(duration: 0.16)) {
                        theme = swatchTheme
                    }
                } label: {
                    VStack(spacing: 5) {
                        ZStack {
                            Circle()
                                .fill(fillColor)
                                .frame(width: 34, height: 34)
                                .overlay(
                                    Circle()
                                        .strokeBorder(
                                            isSelected ? Color.white : Color.white.opacity(0.25),
                                            lineWidth: isSelected ? 2.5 : 1
                                        )
                                )
                            if isSelected {
                                Image(systemName: "checkmark")
                                    .font(.system(size: 13, weight: .heavy))
                                    .foregroundStyle(swatchTheme.isLight ? .black : .white)
                            }
                        }

                        Text(swatchTheme.label(for: language))
                            .font(.system(size: 10.5, weight: isSelected ? .bold : .regular))
                            .foregroundStyle(isSelected ? .white : AetherTheme.textMuted)
                            .lineLimit(1)
                    }
                }
                .buttonStyle(.plain)
            }
        }
        .frame(maxWidth: .infinity)
    }

    // MARK: - Interactive Lyrics Line Picker

    private var lyricsLinePickerSection: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(mode == .story ? strings.addLyricsOptional : strings.selectLyricsPrompt)
                    .font(.system(size: 13.5, weight: .bold))
                    .foregroundStyle(.white)
                Spacer()
                Text("\(selectedLineIndices.count) / 5")
                    .font(.system(size: 12, weight: .bold, design: .monospaced))
                    .foregroundStyle(AetherTheme.accentGreen)
            }

            if lyricLines.isEmpty {
                Text(strings.noLyricsFound)
                    .font(.system(size: 12.5, weight: .medium))
                    .foregroundStyle(AetherTheme.textSecondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity)
                    .padding(14)
                    .background(Color(hex: 0x171722))
                    .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
            } else {
                ScrollView(showsIndicators: true) {
                    LazyVStack(spacing: 6) {
                        ForEach(Array(lyricLines.enumerated()), id: \.offset) { idx, line in
                            let isPicked = selectedLineIndices.contains(idx)
                            Button {
                                toggleLyricLine(idx)
                            } label: {
                                HStack(spacing: 8) {
                                    Text(line)
                                        .font(.system(size: 13, weight: isPicked ? .bold : .regular))
                                        .foregroundStyle(isPicked ? .white : Color.white.opacity(0.70))
                                        .multilineTextAlignment(.leading)
                                        .frame(maxWidth: .infinity, alignment: .leading)

                                    if isPicked {
                                        Image(systemName: "checkmark.circle.fill")
                                            .font(.system(size: 15, weight: .bold))
                                            .foregroundStyle(AetherTheme.accentHover)
                                    }
                                }
                                .padding(.horizontal, 12)
                                .padding(.vertical, 9)
                                .background(
                                    isPicked
                                        ? AetherTheme.accent.opacity(0.28)
                                        : Color.white.opacity(0.03)
                                )
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                                .overlay(
                                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                                        .strokeBorder(
                                            isPicked ? AetherTheme.accentHover : Color.clear,
                                            lineWidth: 1
                                        )
                                )
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(8)
                }
                .frame(height: 168)
                .background(Color(hex: 0x14141F))
                .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .strokeBorder(Color.white.opacity(0.07), lineWidth: 1)
                )
            }
        }
    }

    // MARK: - Branded Destination Bar

    private var destinationShareBar: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 16) {
                destinationButton(
                    label: "Instagram",
                    systemImage: "camera.aperture",
                    gradient: [Color(hex: 0xF58529), Color(hex: 0xDD2A7B), Color(hex: 0x8134AF)],
                    iconTint: .white
                ) {
                    exportMediaAndRun { videoURL, fallbackImage in
                        let palette = ShareCardRenderer.resolvePalette(theme: theme, albumAccent: UIColor(albumAccent))
                        let topHex = ShareCardRenderer.hexString(from: palette.top)
                        let botHex = ShareCardRenderer.hexString(from: palette.bottom)

                        if let videoURL {
                            let launched = ShareCardRenderer.shareVideoToInstagramStory(
                                videoURL: videoURL,
                                topHex: topHex,
                                bottomHex: botHex
                            )
                            if !launched {
                                ShareCardRenderer.presentSystemShareSheet(items: [videoURL, shareCaption])
                            }
                        } else {
                            let launched = ShareCardRenderer.shareToInstagramStory(
                                image: fallbackImage,
                                topHex: topHex,
                                bottomHex: botHex
                            )
                            if !launched {
                                if let fileURL = ShareCardRenderer.writeTempPNG(image: fallbackImage, prefix: "aether_ig") {
                                    ShareCardRenderer.presentSystemShareSheet(items: [fileURL, shareCaption])
                                } else {
                                    ShareCardRenderer.presentSystemShareSheet(items: [fallbackImage, shareCaption])
                                }
                            }
                        }
                    }
                }

                destinationButton(
                    label: "Snapchat",
                    systemImage: "camera.fill",
                    gradient: [Color(hex: 0xFFFC00), Color(hex: 0xF4E600)],
                    iconTint: Color(hex: 0x121216)
                ) {
                    exportMediaAndRun { videoURL, fallbackImage in
                        if let videoURL {
                            ShareCardRenderer.presentSystemShareSheet(items: [videoURL])
                        } else {
                            _ = ShareCardRenderer.shareToSnapchat(image: fallbackImage)
                        }
                    }
                }

                destinationButton(
                    label: "WhatsApp",
                    systemImage: "message.fill",
                    gradient: [Color(hex: 0x25D366), Color(hex: 0x128C7E)],
                    iconTint: .white
                ) {
                    exportMediaAndRun { videoURL, fallbackImage in
                        if let videoURL {
                            ShareCardRenderer.presentSystemShareSheet(items: [videoURL, shareCaption])
                        } else {
                            ShareCardRenderer.shareToWhatsApp(image: fallbackImage, caption: shareCaption)
                        }
                    }
                }

                destinationButton(
                    label: strings.save,
                    systemImage: "arrow.down.to.line",
                    gradient: [Color(hex: 0x2D2D3D), Color(hex: 0x1E1E2B)],
                    iconTint: .white
                ) {
                    exportMediaAndRun { videoURL, fallbackImage in
                        if let videoURL {
                            let saved = await ShareCardRenderer.saveVideoToPhotos(videoURL: videoURL)
                            let successMsg = language == .tr ? "Video Fotoğraflara kaydedildi" : "Video saved to Photos"
                            let failMsg = language == .tr ? "Fotoğraflar izni gerekli" : "Photos permission required"
                            showToast(saved ? successMsg : failMsg)
                        } else {
                            let saved = await ShareCardRenderer.saveToPhotos(image: fallbackImage)
                            let failMsg = language == .tr ? "Fotoğraflar izni gerekli" : "Photos permission required"
                            showToast(saved ? strings.savedToPhotos : failMsg)
                        }
                    }
                }

                destinationButton(
                    label: "Link",
                    systemImage: "link",
                    gradient: [Color(hex: 0x2D2D3D), Color(hex: 0x1E1E2B)],
                    iconTint: .white
                ) {
                    UIPasteboard.general.string = "https://music.youtube.com/watch?v=\(track.videoId)"
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    showToast(strings.linkCopied)
                }

                destinationButton(
                    label: language == .tr ? "Diğer" : "More",
                    systemImage: "square.and.arrow.up",
                    gradient: [AetherTheme.accent, Color(hex: 0x5639D6)],
                    iconTint: .white
                ) {
                    exportMediaAndRun { videoURL, fallbackImage in
                        if let videoURL {
                            ShareCardRenderer.presentSystemShareSheet(items: [videoURL, shareCaption])
                        } else if let fileURL = ShareCardRenderer.writeTempPNG(image: fallbackImage, prefix: "aether_share") {
                            ShareCardRenderer.presentSystemShareSheet(items: [fileURL, shareCaption])
                        } else {
                            ShareCardRenderer.presentSystemShareSheet(items: [fallbackImage, shareCaption])
                        }
                    }
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 12)
        }
        .background(Color(hex: 0x14141E))
        .clipShape(RoundedRectangle(cornerRadius: 22, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 22, style: .continuous)
                .strokeBorder(Color.white.opacity(0.09), lineWidth: 1)
        )
    }

    private func destinationButton(
        label: String,
        systemImage: String,
        gradient: [Color],
        iconTint: Color,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            VStack(spacing: 6) {
                ZStack {
                    Circle()
                        .fill(
                            LinearGradient(
                                colors: gradient,
                                startPoint: .topLeading,
                                endPoint: .bottomTrailing
                            )
                        )
                        .frame(width: 50, height: 50)
                    Image(systemName: systemImage)
                        .font(.system(size: 20, weight: .semibold))
                        .foregroundStyle(iconTint)
                }
                Text(label)
                    .font(.system(size: 11, weight: .medium))
                    .foregroundStyle(Color.white.opacity(0.88))
                    .lineLimit(1)
            }
            .frame(width: 60)
        }
        .buttonStyle(.plain)
        .disabled(isExporting)
        .opacity(isExporting ? 0.65 : 1.0)
    }

    // MARK: - Studio Logic

    private func toggleLyricLine(_ idx: Int) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        if let existing = selectedLineIndices.firstIndex(of: idx) {
            selectedLineIndices.remove(at: existing)
        } else if selectedLineIndices.count < 5 {
            selectedLineIndices.append(idx)
        } else {
            showToast(language == .tr ? "En fazla 5 satır seçebilirsin" : "Up to 5 lines allowed")
        }
    }

    private func preselectActiveLyricsIfNeeded() {
        guard selectedLineIndices.isEmpty, !lyricLines.isEmpty else { return }
        let startIndex: Int
        if let synced = resolvedLyrics?.synced, !synced.isEmpty {
            let nowMs = Int64(currentTime * 1000)
            let active = synced.lastIndex(where: { $0.timeMs <= nowMs }) ?? 0
            startIndex = min(max(active, 0), lyricLines.count - 1)
        } else {
            startIndex = 0
        }
        let endIndex = min(startIndex + 2, lyricLines.count - 1)
        selectedLineIndices = Array(startIndex...endIndex)
    }

    private func loadStudioAssets() async {
        async let accentTask = ArtworkColorExtractor.shared.dominantColor(for: track.artworkUrl)
        async let artworkTask = ShareCardRenderer.loadArtworkImage(urlString: track.artworkUrl)

        let (accent, art) = await (accentTask, artworkTask)
        albumAccent = accent
        artworkImage = art

        if resolvedLyrics == nil, let fetchLyrics = onFetchLyricsIfMissing {
            resolvedLyrics = await fetchLyrics()
            preselectActiveLyricsIfNeeded()
        }

        if resolvedCanvas == nil, let fetchCanvas = onFetchCanvasIfMissing {
            resolvedCanvas = await fetchCanvas()
        }

        if canvasFrameImage == nil, let videoUrl = resolvedCanvas?.videoUrl, !videoUrl.isEmpty {
            let ua = resolvedCanvas?.userAgent ?? AetherConfig.webUserAgent
            canvasFrameImage = await VideoCanvasFrameGrabber.captureFrame(
                url: videoUrl,
                userAgent: ua,
                at: 16.0
            )
        }
    }

    private func renderPreviewCard() async {
        isRendering = true
        let currentTrack = track
        let currentMode = mode
        let currentTheme = theme
        let currentArt = artworkImage
        let currentCanvasFrame = canvasFrameImage
        let currentLines = chosenLyrics
        let accentUIColor = UIColor(albumAccent)
        let progSec = sharedProgressSec
        let durSec = effectiveDurationSec

        let result: (preview: UIImage, overlay: UIImage?) = await Task.detached(priority: .userInitiated) {
            switch currentMode {
            case .track:
                let img = ShareCardRenderer.renderTrackCard(
                    track: currentTrack,
                    artwork: currentArt,
                    theme: currentTheme,
                    albumAccent: accentUIColor,
                    progressSec: progSec,
                    durationSec: durSec
                )
                return (img, nil)
            case .lyrics:
                let img = ShareCardRenderer.renderLyricsCard(
                    track: currentTrack,
                    selectedLines: currentLines,
                    artwork: currentArt,
                    theme: currentTheme,
                    albumAccent: accentUIColor
                )
                return (img, nil)
            case .story:
                let storyLines = Array(currentLines.prefix(4))
                let overlay = ShareCardRenderer.renderStoryOverlayOnly(
                    width: 720,
                    height: 1280,
                    track: currentTrack,
                    artwork: currentArt,
                    selectedLines: storyLines,
                    theme: currentTheme,
                    albumAccent: accentUIColor,
                    progressSec: progSec,
                    durationSec: durSec
                )
                let img = ShareCardRenderer.renderStoryCanvas(
                    track: currentTrack,
                    artwork: currentArt,
                    canvasFrame: currentCanvasFrame,
                    selectedLines: storyLines,
                    theme: currentTheme,
                    albumAccent: accentUIColor,
                    progressSec: progSec,
                    durationSec: durSec
                )
                return (img, overlay)
            }
        }.value

        previewImage = result.preview
        storyOverlayImage = result.overlay
        isRendering = false
    }

    private func exportMediaAndRun(
        _ action: @escaping @MainActor (_ videoURL: URL?, _ fallbackImage: UIImage) async -> Void
    ) {
        guard let fallbackImage = previewImage, !isExporting else { return }

        let shouldExportVideo = mode == .story
            && !(resolvedCanvas?.videoUrl?.isEmpty ?? true)
            && storyOverlayImage != nil
        let videoUrl = resolvedCanvas?.videoUrl ?? ""
        let userAgent = resolvedCanvas?.userAgent ?? AetherConfig.webUserAgent
        let overlay = storyOverlayImage
        let progSec = sharedProgressSec
        let videoLabel = language == .tr ? "Hareketli Canvas videosu hazırlanıyor..." : "Preparing moving Canvas video..."
        let cardLabel = language == .tr ? "Kart hazırlanıyor..." : "Preparing card..."

        withAnimation(.easeInOut(duration: 0.16)) {
            exportingLabel = shouldExportVideo ? videoLabel : cardLabel
        }

        Task { @MainActor in
            defer {
                withAnimation(.easeInOut(duration: 0.16)) {
                    exportingLabel = nil
                }
            }

            if shouldExportVideo, let overlay {
                let clipStart = progSec > 8.0 ? min(progSec - 2.0, 90.0) : 15.0
                let exportedURL = await ShareCardRenderer.exportMovingCanvasStory(
                    videoUrl: videoUrl,
                    userAgent: userAgent,
                    overlayImage: overlay,
                    startSec: clipStart,
                    durationSec: 8.5
                )
                await action(exportedURL, fallbackImage)
                return
            }

            await action(nil, fallbackImage)
        }
    }

    @MainActor
    private func showToast(_ text: String) {
        withAnimation(.easeInOut(duration: 0.2)) {
            toastMessage = text
        }
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 2_200_000_000)
            if toastMessage == text {
                withAnimation(.easeInOut(duration: 0.2)) {
                    toastMessage = nil
                }
            }
        }
    }
}
