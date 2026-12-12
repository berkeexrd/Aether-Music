import AVFoundation
import SwiftUI
import UIKit

// MARK: - Full-Screen Now Playing View

struct NowPlayingView: View {
    let track: Track
    let queue: [Track]
    let currentIndex: Int
    let isPlaying: Bool
    let isBuffering: Bool
    var isMixing: Bool = false
    let currentTime: Double
    let duration: Double
    let shuffle: Bool
    let repeatMode: RepeatMode
    let isLiked: Bool
    let settings: PlayerAudioSettings
    let strings: UiStrings
    let lyrics: LyricsResult?
    let isLoadingLyrics: Bool
    var canvasMedia: CanvasMedia? = nil
    var activeOutputName: String? = nil
    var activeBitrateKbps: Int = 0

    let onDismiss: () -> Void
    let onTogglePlay: () -> Void
    let onSeek: (Double) -> Void
    let onNext: () -> Void
    let onPrev: () -> Void
    let onMixNext: () -> Void
    let onToggleShuffle: () -> Void
    let onCycleRepeat: () -> Void
    let onToggleLike: () -> Void
    let onStartRadio: () -> Void
    let onOpenEqualizer: () -> Void
    let onOpenDevices: () -> Void
    var onOpenArtist: ((String) -> Void)? = nil
    let onJumpQueueIndex: (Int) -> Void
    let onRemoveQueueIndex: (Int) -> Void
    var onShare: ((ShareMode) -> Void)? = nil

    @State private var accentColor: Color = Color(hex: 0x3E2D6B)
    @State private var canvasEnabled: Bool = true
    @State private var canvasReady: Bool = false
    @State private var showFullLyrics: Bool = false
    @State private var showQueueSheet: Bool = false
    @State private var isScrubbing: Bool = false
    @State private var scrubTime: Double = 0
    @State private var detectedRouteName: String = ""

    private var hasCanvasVideo: Bool {
        guard let url = canvasMedia?.videoUrl else { return false }
        return !url.isEmpty
    }

    private var showLiveCanvas: Bool {
        hasCanvasVideo && settings.canvasEnabled && canvasEnabled && !showFullLyrics
    }

    private var midGradientColor: Color {
        let ui = UIColor(accentColor)
        var r: CGFloat = 0.24
        var g: CGFloat = 0.18
        var b: CGFloat = 0.42
        var a: CGFloat = 1.0
        ui.getRed(&r, green: &g, blue: &b, alpha: &a)
        return Color(
            red: Double(r * 0.40),
            green: Double(g * 0.40),
            blue: Double(b * 0.40)
        )
    }

    private var shownTime: Double {
        let safeDuration = max(duration, 1)
        if isScrubbing {
            return min(max(scrubTime, 0), safeDuration)
        }
        return min(max(currentTime, 0), safeDuration)
    }

    private var progressFraction: Double {
        guard duration > 0 else { return 0 }
        return min(max(shownTime / duration, 0), 1)
    }

    private var outputPillLabel: String {
        let base = activeOutputName ?? (detectedRouteName.isEmpty ? AetherConfig.deviceDisplayName : detectedRouteName)
        if activeBitrateKbps > 0 {
            return "\(base) • \(activeBitrateKbps)k"
        }
        return base
    }

    var body: some View {
        ZStack {
            // 1. Dynamic Artwork Gradient Backdrop
            LinearGradient(
                stops: [
                    .init(color: accentColor, location: 0.0),
                    .init(color: midGradientColor, location: 0.54),
                    .init(color: Color(hex: 0x09090D), location: 1.0)
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            .ignoresSafeArea()
            .animation(.easeInOut(duration: 0.45), value: accentColor)

            // 2. Full-Bleed Looping Video Canvas with Cinematic Scrim
            if showLiveCanvas, let media = canvasMedia, let videoUrl = media.videoUrl {
                VideoCanvasPlayerView(
                    videoUrl: videoUrl,
                    userAgent: media.userAgent,
                    isPlaying: isPlaying,
                    onReadyToDisplay: { ready in
                        withAnimation(.easeInOut(duration: 0.50)) {
                            canvasReady = ready
                        }
                    }
                )
                .ignoresSafeArea()
                .opacity(canvasReady ? 1.0 : 0.0)
                .allowsHitTesting(false)

                LinearGradient(
                    stops: [
                        .init(color: Color(hex: 0x08080D, alpha: 0.56), location: 0.0),
                        .init(color: Color(hex: 0x08080D, alpha: 0.16), location: 0.30),
                        .init(color: Color(hex: 0x08080D, alpha: 0.72), location: 0.62),
                        .init(color: Color(hex: 0x08080D, alpha: 0.96), location: 1.0)
                    ],
                    startPoint: .top,
                    endPoint: .bottom
                )
                .ignoresSafeArea()
                .opacity(canvasReady ? 1.0 : 0.0)
                .allowsHitTesting(false)
            }

            // 3. Main Scrollable Player Content OR Full-Screen Synced Lyrics Overlay
            if showFullLyrics {
                FullScreenLyricsView(
                    track: track,
                    accentColor: accentColor,
                    isPlaying: isPlaying,
                    currentTime: currentTime,
                    duration: duration,
                    lyrics: lyrics,
                    isLoading: isLoadingLyrics,
                    emptyText: strings.noLyricsFound,
                    onClose: {
                        withAnimation(.easeInOut(duration: 0.25)) {
                            showFullLyrics = false
                        }
                    },
                    onTogglePlay: onTogglePlay,
                    onSeek: onSeek,
                    onShareLyrics: onShare.map { share in { share(.lyrics) } }
                )
                .transition(.opacity.combined(with: .move(edge: .bottom)))
            } else {
                GeometryReader { proxy in
                    let artSize = min(proxy.size.width - 48, 344)

                    ScrollView(showsIndicators: false) {
                        VStack(spacing: 0) {
                            topHeader
                                .padding(.top, 6)
                                .padding(.bottom, 16)

                            // Artwork OR 290pt open breathing window over Video Canvas
                            if showLiveCanvas {
                                Spacer()
                                    .frame(height: 290)
                            } else {
                                ArtworkView(
                                    url: track.artworkUrl,
                                    size: max(220, artSize),
                                    cornerRadius: 14,
                                    highRes: true
                                )
                                .scaleEffect(isPlaying ? 1.0 : 0.94)
                                .shadow(color: Color.black.opacity(0.45), radius: 24, y: 12)
                                .animation(
                                    .spring(response: 0.42, dampingFraction: 0.76),
                                    value: isPlaying
                                )
                                .padding(.vertical, 8)
                            }

                            Spacer().frame(height: 22)

                            // Track Title + Clickable Artist + Like
                            trackMetaRow

                            Spacer().frame(height: 16)

                            // Custom Interactive Spotify Scrubber
                            SpotifyScrubberView(
                                fraction: progressFraction,
                                onScrubChanged: { frac in
                                    isScrubbing = true
                                    scrubTime = frac * max(duration, 1)
                                },
                                onScrubEnded: { frac in
                                    let target = frac * max(duration, 1)
                                    onSeek(target)
                                    isScrubbing = false
                                }
                            )

                            HStack {
                                Text(formatTime(shownTime))
                                    .font(.system(size: 11.5, weight: .medium, design: .monospaced))
                                    .foregroundStyle(Color.white.opacity(0.70))
                                Spacer()
                                Text(formatTime(duration))
                                    .font(.system(size: 11.5, weight: .medium, design: .monospaced))
                                    .foregroundStyle(Color.white.opacity(0.70))
                            }
                            .padding(.top, 4)

                            Spacer().frame(height: 12)

                            // Transport Row
                            transportRow

                            Spacer().frame(height: 18)

                            // Bottom Utility Row (Connect/Output + AirPlay + Mix + Radio + Share + Queue)
                            utilityRow

                            Spacer().frame(height: 22)

                            // Synced Lyrics Preview Card
                            LyricsPreviewCardView(
                                title: strings.lyrics,
                                accentColor: accentColor,
                                lyrics: lyrics,
                                isLoading: isLoadingLyrics,
                                currentTime: currentTime,
                                emptyText: strings.noLyricsFound,
                                onExpand: {
                                    withAnimation(.easeInOut(duration: 0.25)) {
                                        showFullLyrics = true
                                    }
                                },
                                onShareLyrics: onShare.map { share in { share(.lyrics) } }
                            )
                        }
                        .padding(.horizontal, 22)
                        .padding(.bottom, 34)
                    }
                }
            }
        }
        .preferredColorScheme(.dark)
        .task(id: track.id) {
            canvasReady = false
            refreshAudioRouteName()
            let extracted = await ArtworkColorExtractor.shared.dominantColor(for: track.artworkUrl)
            accentColor = extracted
        }
        .onChange(of: canvasMedia?.videoUrl) { _, _ in
            canvasReady = false
        }
        .sheet(isPresented: $showQueueSheet) {
            QueueSheetView(
                title: strings.queue,
                emptyText: strings.emptyQueue,
                queue: queue,
                currentIndex: currentIndex,
                isPlaying: isPlaying,
                onSelectIndex: { idx in
                    onJumpQueueIndex(idx)
                    showQueueSheet = false
                },
                onRemoveIndex: onRemoveQueueIndex
            )
        }
    }

    // MARK: - Top Header

    private var topHeader: some View {
        HStack(spacing: 8) {
            Button(action: onDismiss) {
                Image(systemName: "chevron.down")
                    .font(.system(size: 20, weight: .bold))
                    .foregroundStyle(.white)
                    .frame(width: 38, height: 38)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)

            VStack(spacing: 2) {
                Text(showLiveCanvas ? strings.videoCanvas : strings.nowPlaying)
                    .font(.system(size: 10, weight: .heavy))
                    .tracking(1.4)
                    .foregroundStyle(showLiveCanvas ? AetherTheme.accentGreen : Color.white.opacity(0.72))
                    .lineLimit(1)

                Text(track.cleanAlbumDisplay)
                    .font(.system(size: 12.5, weight: .bold))
                    .foregroundStyle(.white)
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity)

            HStack(spacing: 4) {
                if hasCanvasVideo && settings.canvasEnabled {
                    Button {
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        withAnimation(.easeInOut(duration: 0.25)) {
                            canvasEnabled.toggle()
                        }
                    } label: {
                        Image(systemName: canvasEnabled ? "film.fill" : "film")
                            .font(.system(size: 17, weight: .semibold))
                            .foregroundStyle(canvasEnabled ? AetherTheme.accentGreen : Color.white.opacity(0.75))
                            .frame(width: 34, height: 34)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }

                Button(action: onOpenEqualizer) {
                    Image(systemName: "slider.horizontal.3")
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundStyle(settings.eqEnabled ? AetherTheme.accentGreen : .white)
                        .frame(width: 34, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
    }

    // MARK: - Track Meta Row

    private var trackMetaRow: some View {
        HStack(alignment: .center, spacing: 12) {
            VStack(alignment: .leading, spacing: 3) {
                Text(track.title)
                    .font(.system(size: 22, weight: .heavy))
                    .foregroundStyle(.white)
                    .lineLimit(1)

                Button {
                    if let aid = track.artistId, !aid.isEmpty, let onOpenArtist {
                        onDismiss()
                        onOpenArtist(aid)
                    }
                } label: {
                    Text(track.artist)
                        .font(.system(size: 15, weight: .medium))
                        .foregroundStyle(Color.white.opacity(0.76))
                        .lineLimit(1)
                }
                .buttonStyle(.plain)
                .disabled(track.artistId == nil || track.artistId?.isEmpty == true || onOpenArtist == nil)
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            Button {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                onToggleLike()
            } label: {
                Image(systemName: isLiked ? "checkmark.circle.fill" : "heart")
                    .font(.system(size: 25, weight: .semibold))
                    .foregroundStyle(isLiked ? AetherTheme.accentGreen : .white)
                    .frame(width: 40, height: 40)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        }
    }

    // MARK: - Transport Row

    private var transportRow: some View {
        HStack {
            dotControlButton(
                systemName: "shuffle",
                isActive: shuffle,
                action: {
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    onToggleShuffle()
                }
            )

            Spacer()

            Button {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                onPrev()
            } label: {
                Image(systemName: "backward.end.fill")
                    .font(.system(size: 28, weight: .bold))
                    .foregroundStyle(.white)
                    .frame(width: 50, height: 50)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)

            Spacer()

            Button {
                UIImpactFeedbackGenerator(style: .medium).impactOccurred()
                onTogglePlay()
            } label: {
                ZStack {
                    Circle()
                        .fill(Color.white)
                        .frame(width: 66, height: 66)
                        .shadow(color: Color.black.opacity(0.32), radius: 10, y: 4)

                    if isBuffering {
                        ProgressView()
                            .tint(.black)
                            .scaleEffect(1.0)
                    } else {
                        Image(systemName: isPlaying ? "pause.fill" : "play.fill")
                            .font(.system(size: 27, weight: .bold))
                            .foregroundStyle(.black)
                            .offset(x: isPlaying ? 0 : 2)
                    }
                }
            }
            .buttonStyle(.plain)

            Spacer()

            Button {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                onNext()
            } label: {
                Image(systemName: "forward.end.fill")
                    .font(.system(size: 28, weight: .bold))
                    .foregroundStyle(.white)
                    .frame(width: 50, height: 50)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)

            Spacer()

            dotControlButton(
                systemName: repeatMode == .one ? "repeat.1" : "repeat",
                isActive: repeatMode != .off,
                action: {
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    onCycleRepeat()
                }
            )
        }
    }

    private func dotControlButton(
        systemName: String,
        isActive: Bool,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            VStack(spacing: 4) {
                Image(systemName: systemName)
                    .font(.system(size: 20, weight: .semibold))
                    .foregroundStyle(isActive ? AetherTheme.accentGreen : Color.white.opacity(0.84))
                Circle()
                    .fill(isActive ? AetherTheme.accentGreen : Color.clear)
                    .frame(width: 4, height: 4)
            }
            .frame(width: 42, height: 42)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    // MARK: - Bottom Utility Row

    private var utilityRow: some View {
        HStack(spacing: 6) {
            // Connect / Active Output Pill
            Button(action: onOpenDevices) {
                HStack(spacing: 6) {
                    Image(systemName: "hifispeaker.2.fill")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(AetherTheme.accentGreen)
                    Text(outputPillLabel)
                        .font(.system(size: 11.5, weight: .semibold))
                        .foregroundStyle(AetherTheme.accentGreen)
                        .lineLimit(1)
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 6)
                .background(AetherTheme.accentGreen.opacity(0.14))
                .clipShape(Capsule())
                .overlay(
                    Capsule()
                        .strokeBorder(AetherTheme.accentGreen.opacity(0.28), lineWidth: 1)
                )
            }
            .buttonStyle(.plain)

            AirPlayRoutePickerView(
                tintColor: UIColor.white.withAlphaComponent(0.86),
                activeTintColor: UIColor(red: 0.25, green: 0.73, blue: 0.52, alpha: 1.0),
                prioritizesVideoDevices: false,
                onEndPresentingRoutes: {
                    refreshAudioRouteName()
                }
            )
            .frame(width: 28, height: 28)

            Spacer(minLength: 4)

            HStack(spacing: 4) {
                Button(action: onMixNext) {
                    Image(systemName: "sparkles")
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundStyle(isMixing ? AetherTheme.accentGreen : Color.white.opacity(queue.count > 1 ? 0.86 : 0.35))
                        .frame(width: 34, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(queue.count <= 1)

                Button(action: onStartRadio) {
                    Image(systemName: "dot.radiowaves.left.and.right")
                        .font(.system(size: 17, weight: .semibold))
                        .foregroundStyle(Color.white.opacity(0.86))
                        .frame(width: 34, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)

                if let onShare {
                    Button {
                        onShare(showLiveCanvas ? .story : .track)
                    } label: {
                        Image(systemName: "square.and.arrow.up")
                            .font(.system(size: 17, weight: .semibold))
                            .foregroundStyle(Color.white.opacity(0.90))
                            .frame(width: 34, height: 34)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }

                Button {
                    showQueueSheet = true
                } label: {
                    Image(systemName: "list.bullet")
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundStyle(Color.white.opacity(0.90))
                        .frame(width: 34, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
    }

    private func refreshAudioRouteName() {
        if let port = AVAudioSession.sharedInstance().currentRoute.outputs.first?.portName, !port.isEmpty {
            detectedRouteName = port
        }
    }
}

// MARK: - Interactive Spotify Scrubber

private struct SpotifyScrubberView: View {
    let fraction: Double
    let onScrubChanged: (Double) -> Void
    let onScrubEnded: (Double) -> Void

    @State private var isDragging: Bool = false

    var body: some View {
        GeometryReader { geo in
            let width = max(1, geo.size.width)
            let clamped = CGFloat(min(max(fraction, 0), 1))
            let barHeight: CGFloat = isDragging ? 5.5 : 3.5
            let thumbSize: CGFloat = isDragging ? 14 : 10
            let fillWidth = width * clamped

            ZStack(alignment: .leading) {
                Capsule()
                    .fill(Color.white.opacity(0.24))
                    .frame(height: barHeight)

                Capsule()
                    .fill(Color.white)
                    .frame(width: max(0, fillWidth), height: barHeight)

                Circle()
                    .fill(Color.white)
                    .frame(width: thumbSize, height: thumbSize)
                    .shadow(color: Color.black.opacity(0.35), radius: 3, y: 1)
                    .offset(x: min(max(fillWidth - thumbSize / 2, 0), max(0, width - thumbSize)))
            }
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { value in
                        if !isDragging {
                            withAnimation(.easeOut(duration: 0.12)) {
                                isDragging = true
                            }
                        }
                        let nextFrac = Double(min(max(value.location.x / width, 0), 1))
                        onScrubChanged(nextFrac)
                    }
                    .onEnded { value in
                        let nextFrac = Double(min(max(value.location.x / width, 0), 1))
                        withAnimation(.easeOut(duration: 0.14)) {
                            isDragging = false
                        }
                        onScrubEnded(nextFrac)
                    }
            )
        }
        .frame(height: 24)
    }
}

// MARK: - Synced Lyrics Preview Card

private struct LyricsPreviewCardView: View {
    let title: String
    let accentColor: Color
    let lyrics: LyricsResult?
    let isLoading: Bool
    let currentTime: Double
    let emptyText: String
    let onExpand: () -> Void
    var onShareLyrics: (() -> Void)? = nil

    private var cardGradientColors: [Color] {
        let ui = UIColor(accentColor)
        var r: CGFloat = 0.25
        var g: CGFloat = 0.20
        var b: CGFloat = 0.45
        var a: CGFloat = 1.0
        ui.getRed(&r, green: &g, blue: &b, alpha: &a)
        let top = Color(
            red: min(max(Double(r * 0.68 + 0.06), 0.10), 0.48),
            green: min(max(Double(g * 0.68 + 0.06), 0.10), 0.48),
            blue: min(max(Double(b * 0.68 + 0.08), 0.14), 0.54),
            opacity: 0.96
        )
        let bot = Color(
            red: min(max(Double(r * 0.34 + 0.04), 0.06), 0.28),
            green: min(max(Double(g * 0.34 + 0.04), 0.06), 0.28),
            blue: min(max(Double(b * 0.38 + 0.06), 0.08), 0.34),
            opacity: 0.98
        )
        return [top, bot]
    }

    private var hasSyncedLyrics: Bool {
        guard let lyrics else { return false }
        return !lyrics.synced.isEmpty
    }

    private var hasLyricsContent: Bool {
        guard let lyrics else { return false }
        return !lyrics.isEmpty
    }

    private var activeSyncedIndex: Int {
        guard let synced = lyrics?.synced, !synced.isEmpty else { return 0 }
        let nowMs = Int64(currentTime * 1000)
        if let idx = synced.lastIndex(where: { $0.timeMs <= nowMs }) {
            return idx
        }
        return 0
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 8) {
                HStack(spacing: 8) {
                    Text(title)
                        .font(.system(size: 15.5, weight: .heavy))
                        .foregroundStyle(.white)

                    if hasSyncedLyrics {
                        Text("SENKRONİZE")
                            .font(.system(size: 9, weight: .bold))
                            .tracking(0.8)
                            .foregroundStyle(Color.white.opacity(0.85))
                            .padding(.horizontal, 6)
                            .padding(.vertical, 2.5)
                            .background(Color.white.opacity(0.14))
                            .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
                    }
                }

                Spacer(minLength: 6)

                HStack(spacing: 8) {
                    if let onShareLyrics, hasLyricsContent {
                        Button(action: onShareLyrics) {
                            HStack(spacing: 4) {
                                Image(systemName: "square.and.arrow.up")
                                    .font(.system(size: 11.5, weight: .bold))
                                Text("Paylaş")
                                    .font(.system(size: 11, weight: .bold))
                            }
                            .foregroundStyle(.white)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5.5)
                            .background(Color.white.opacity(0.14))
                            .clipShape(Capsule())
                        }
                        .buttonStyle(.plain)
                    }

                    Button(action: onExpand) {
                        Image(systemName: "arrow.up.left.and.arrow.down.right")
                            .font(.system(size: 13.5, weight: .bold))
                            .foregroundStyle(.white)
                            .frame(width: 30, height: 30)
                            .background(Color.white.opacity(0.14))
                            .clipShape(Circle())
                    }
                    .buttonStyle(.plain)
                }
            }

            if isLoading {
                HStack(spacing: 8) {
                    ProgressView()
                        .tint(.white)
                        .scaleEffect(0.85)
                    Text("Sözler yükleniyor...")
                        .font(.system(size: 15, weight: .semibold))
                        .foregroundStyle(Color.white.opacity(0.68))
                }
                .padding(.vertical, 8)
            } else if !hasLyricsContent {
                Text(emptyText)
                    .font(.system(size: 14, weight: .medium))
                    .foregroundStyle(Color.white.opacity(0.70))
                    .padding(.vertical, 4)
            } else if let synced = lyrics?.synced, !synced.isEmpty {
                let idx = activeSyncedIndex
                let upcoming = Array(synced.dropFirst(idx + 1).prefix(2))
                VStack(alignment: .leading, spacing: 8) {
                    if idx > 0 {
                        Text(synced[idx - 1].text)
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundStyle(Color.white.opacity(0.34))
                            .lineLimit(2)
                            .lineSpacing(3)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }

                    HStack(alignment: .center, spacing: 10) {
                        RoundedRectangle(cornerRadius: 2, style: .continuous)
                            .fill(Color.white)
                            .frame(width: 3, height: 22)

                        Text(synced[idx].text)
                            .font(.system(size: 19.5, weight: .heavy))
                            .foregroundStyle(.white)
                            .lineSpacing(3)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }

                    ForEach(Array(upcoming.enumerated()), id: \.offset) { nextOff, line in
                        Text(line.text)
                            .font(.system(size: 16, weight: .bold))
                            .foregroundStyle(Color.white.opacity(nextOff == 0 ? 0.60 : 0.36))
                            .lineLimit(2)
                            .lineSpacing(3)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .id(idx)
                .transition(.opacity.combined(with: .move(edge: .bottom)))
                .animation(.easeInOut(duration: 0.28), value: idx)
            } else if let plain = lyrics?.plain {
                let preview = plain
                    .components(separatedBy: .newlines)
                    .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                    .filter { !$0.isEmpty }
                    .prefix(6)
                    .joined(separator: "\n")
                Text(preview)
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(Color.white.opacity(0.92))
                    .lineSpacing(5)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            LinearGradient(
                colors: cardGradientColors,
                startPoint: .top,
                endPoint: .bottom
            )
        )
        .clipShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 20, style: .continuous)
                .strokeBorder(
                    LinearGradient(
                        colors: [Color.white.opacity(0.22), Color.white.opacity(0.06)],
                        startPoint: .top,
                        endPoint: .bottom
                    ),
                    lineWidth: 1
                )
        )
        .contentShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
        .onTapGesture(perform: onExpand)
    }
}

// MARK: - Full-Screen Synced Lyrics Overlay

struct FullScreenLyricsView: View {
    let track: Track
    let accentColor: Color
    let isPlaying: Bool
    let currentTime: Double
    var duration: Double = 0
    let lyrics: LyricsResult?
    let isLoading: Bool
    let emptyText: String
    let onClose: () -> Void
    let onTogglePlay: () -> Void
    let onSeek: (Double) -> Void
    var onShareLyrics: (() -> Void)? = nil

    @State private var isScrubbing: Bool = false
    @State private var scrubTime: Double = 0

    private var backdropTopColor: Color {
        let ui = UIColor(accentColor)
        var r: CGFloat = 0.22
        var g: CGFloat = 0.18
        var b: CGFloat = 0.42
        var a: CGFloat = 1.0
        ui.getRed(&r, green: &g, blue: &b, alpha: &a)
        return Color(
            red: min(max(Double(r * 0.72 + 0.05), 0.10), 0.46),
            green: min(max(Double(g * 0.72 + 0.05), 0.10), 0.46),
            blue: min(max(Double(b * 0.72 + 0.07), 0.14), 0.52)
        )
    }

    private var effectiveDuration: Double {
        if duration > 0 { return duration }
        return max(track.durationSec, 0)
    }

    private var shownTime: Double {
        let safeDur = max(effectiveDuration, 1)
        if isScrubbing {
            return min(max(scrubTime, 0), safeDur)
        }
        return min(max(currentTime, 0), safeDur)
    }

    private var progressFraction: Double {
        guard effectiveDuration > 0 else { return 0 }
        return min(max(shownTime / effectiveDuration, 0), 1)
    }

    private var activeIndex: Int {
        guard let synced = lyrics?.synced, !synced.isEmpty else { return 0 }
        let nowMs = Int64(currentTime * 1000)
        return synced.lastIndex(where: { $0.timeMs <= nowMs }) ?? 0
    }

    var body: some View {
        ZStack {
            LinearGradient(
                stops: [
                    .init(color: backdropTopColor, location: 0.0),
                    .init(color: backdropTopColor.opacity(0.55), location: 0.65),
                    .init(color: Color(hex: 0x0A0A10), location: 1.0)
                ],
                startPoint: .top,
                endPoint: .bottom
            )
            .ignoresSafeArea()

            VStack(spacing: 10) {
                // Header with Artwork + Track Info + "Paylaş" Pill + Close
                HStack(spacing: 12) {
                    ArtworkView(url: track.artworkUrl, size: 40, cornerRadius: 8)

                    VStack(alignment: .leading, spacing: 2) {
                        Text(track.title)
                            .font(.system(size: 15.5, weight: .heavy))
                            .foregroundStyle(.white)
                            .lineLimit(1)
                        Text(track.artist)
                            .font(.system(size: 12.5, weight: .semibold))
                            .foregroundStyle(Color.white.opacity(0.72))
                            .lineLimit(1)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)

                    if let onShareLyrics, let lyrics, !lyrics.isEmpty {
                        Button(action: onShareLyrics) {
                            HStack(spacing: 5) {
                                Image(systemName: "square.and.arrow.up")
                                    .font(.system(size: 12.5, weight: .bold))
                                Text("Paylaş")
                                    .font(.system(size: 11.5, weight: .bold))
                            }
                            .foregroundStyle(.white)
                            .padding(.horizontal, 11)
                            .padding(.vertical, 6.5)
                            .background(Color.white.opacity(0.16))
                            .clipShape(Capsule())
                        }
                        .buttonStyle(.plain)
                    }

                    Button(action: onClose) {
                        Image(systemName: "xmark")
                            .font(.system(size: 15, weight: .bold))
                            .foregroundStyle(.white)
                            .frame(width: 36, height: 36)
                            .background(Color.white.opacity(0.14))
                            .clipShape(Circle())
                    }
                    .buttonStyle(.plain)
                }
                .padding(.horizontal, 20)
                .padding(.top, 8)

                // Lyrics Body
                if isLoading {
                    Spacer()
                    ProgressView()
                        .tint(.white)
                        .scaleEffect(1.2)
                    Spacer()
                } else if let lyrics, !lyrics.synced.isEmpty {
                    ScrollViewReader { proxy in
                        ScrollView(showsIndicators: false) {
                            LazyVStack(alignment: .leading, spacing: 20) {
                                ForEach(Array(lyrics.synced.enumerated()), id: \.offset) { idx, line in
                                    let isCurrent = idx == activeIndex
                                    Button {
                                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                                        onSeek(Double(line.timeMs) / 1000.0)
                                    } label: {
                                        Text(line.text)
                                            .font(.system(size: isCurrent ? 23.5 : 21, weight: .bold))
                                            .foregroundStyle(
                                                isCurrent
                                                    ? Color.white
                                                    : (idx < activeIndex ? Color.white.opacity(0.42) : Color.white.opacity(0.36))
                                            )
                                            .lineSpacing(5)
                                            .multilineTextAlignment(.leading)
                                            .frame(maxWidth: .infinity, alignment: .leading)
                                            .scaleEffect(isCurrent ? 1.03 : 0.97, anchor: .leading)
                                            .animation(.spring(response: 0.35, dampingFraction: 0.84), value: isCurrent)
                                    }
                                    .buttonStyle(.plain)
                                    .id(idx)
                                }
                            }
                            .padding(.horizontal, 22)
                            .padding(.vertical, 44)
                        }
                        .onAppear {
                            proxy.scrollTo(activeIndex, anchor: .center)
                        }
                        .onChange(of: activeIndex) { _, newIdx in
                            withAnimation(.easeInOut(duration: 0.38)) {
                                proxy.scrollTo(newIdx, anchor: .center)
                            }
                        }
                    }
                } else if let plain = lyrics?.plain, !plain.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    ScrollView(showsIndicators: false) {
                        Text(plain)
                            .font(.system(size: 18, weight: .semibold))
                            .foregroundStyle(.white)
                            .lineSpacing(8)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 22)
                            .padding(.vertical, 20)
                    }
                } else {
                    Spacer()
                    Text(emptyText)
                        .font(.system(size: 15, weight: .medium))
                        .foregroundStyle(Color.white.opacity(0.75))
                        .multilineTextAlignment(.center)
                        .padding(.horizontal, 32)
                    Spacer()
                }

                // Interactive Seekbar + Elapsed & Total Timestamps
                VStack(spacing: 4) {
                    SpotifyScrubberView(
                        fraction: progressFraction,
                        onScrubChanged: { frac in
                            isScrubbing = true
                            scrubTime = frac * max(effectiveDuration, 1)
                        },
                        onScrubEnded: { frac in
                            let target = frac * max(effectiveDuration, 1)
                            onSeek(target)
                            isScrubbing = false
                        }
                    )

                    HStack {
                        Text(formatTime(shownTime))
                            .font(.system(size: 11, weight: .medium, design: .monospaced))
                            .foregroundStyle(Color.white.opacity(0.68))
                        Spacer()
                        Text(formatTime(effectiveDuration))
                            .font(.system(size: 11, weight: .medium, design: .monospaced))
                            .foregroundStyle(Color.white.opacity(0.68))
                    }
                }
                .padding(.horizontal, 22)

                // Bottom Play / Pause Circle
                Button {
                    UIImpactFeedbackGenerator(style: .medium).impactOccurred()
                    onTogglePlay()
                } label: {
                    ZStack {
                        Circle()
                            .fill(Color.white)
                            .frame(width: 56, height: 56)
                            .shadow(color: Color.black.opacity(0.35), radius: 10, y: 4)
                        Image(systemName: isPlaying ? "pause.fill" : "play.fill")
                            .font(.system(size: 24, weight: .bold))
                            .foregroundStyle(.black)
                            .offset(x: isPlaying ? 0 : 2)
                    }
                }
                .buttonStyle(.plain)
                .padding(.top, 2)
                .padding(.bottom, 14)
            }
        }
    }
}

// MARK: - Queue Sheet

struct QueueSheetView: View {
    let title: String
    let emptyText: String
    let queue: [Track]
    let currentIndex: Int
    let isPlaying: Bool
    let onSelectIndex: (Int) -> Void
    let onRemoveIndex: (Int) -> Void

    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ZStack {
                AetherTheme.bgShell.ignoresSafeArea()

                if queue.isEmpty {
                    VStack(spacing: 10) {
                        Image(systemName: "music.note.list")
                            .font(.system(size: 32))
                            .foregroundStyle(AetherTheme.textMuted)
                        Text(emptyText)
                            .font(.system(size: 15, weight: .medium))
                            .foregroundStyle(AetherTheme.textSecondary)
                    }
                } else {
                    List {
                        ForEach(Array(queue.enumerated()), id: \.offset) { idx, track in
                            let isCurrent = idx == currentIndex
                            HStack(spacing: 12) {
                                ZStack {
                                    ArtworkView(url: track.artworkUrl, size: 46, cornerRadius: 8)
                                    if isCurrent {
                                        RoundedRectangle(cornerRadius: 8, style: .continuous)
                                            .fill(Color.black.opacity(0.54))
                                            .frame(width: 46, height: 46)
                                        AnimatedEqBars(color: AetherTheme.accentGreen, isPlaying: isPlaying)
                                    }
                                }

                                VStack(alignment: .leading, spacing: 3) {
                                    Text(track.title)
                                        .font(.system(size: 14.5, weight: isCurrent ? .bold : .semibold))
                                        .foregroundStyle(isCurrent ? AetherTheme.accentGreen : AetherTheme.textPrimary)
                                        .lineLimit(1)
                                    Text(track.artist)
                                        .font(.system(size: 12.5, weight: .regular))
                                        .foregroundStyle(AetherTheme.textSecondary)
                                        .lineLimit(1)
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)

                                if !isCurrent {
                                    Button {
                                        onRemoveIndex(idx)
                                    } label: {
                                        Image(systemName: "trash")
                                            .font(.system(size: 14, weight: .medium))
                                            .foregroundStyle(AetherTheme.textMuted)
                                            .frame(width: 32, height: 32)
                                            .contentShape(Rectangle())
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                            .padding(.vertical, 4)
                            .contentShape(Rectangle())
                            .onTapGesture {
                                onSelectIndex(idx)
                            }
                            .listRowBackground(isCurrent ? AetherTheme.accentGreen.opacity(0.08) : AetherTheme.bgShell)
                            .listRowSeparatorTint(AetherTheme.borderSubtle)
                            .swipeActions(edge: .trailing, allowsFullSwipe: true) {
                                if !isCurrent {
                                    Button(role: .destructive) {
                                        onRemoveIndex(idx)
                                    } label: {
                                        Label("Sil", systemImage: "trash")
                                    }
                                }
                            }
                        }
                    }
                    .listStyle(.plain)
                    .scrollContentBackground(.hidden)
                }
            }
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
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
}
