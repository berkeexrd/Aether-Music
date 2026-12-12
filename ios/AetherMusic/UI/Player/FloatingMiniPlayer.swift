import SwiftUI
import UIKit

// MARK: - Spotify Connect Live Remote Banner

struct ConnectLiveBannerView: View {
    let device: ConnectDeviceInfo
    let strings: UiStrings
    let onTogglePlay: () -> Void
    let onNext: () -> Void
    let onTakeover: () -> Void
    var onOpenDevices: (() -> Void)? = nil

    private var deviceSymbol: String {
        let lower = device.kind.lowercased()
        if lower.contains("desktop") || lower.contains("pc") || lower.contains("mac") || lower.contains("laptop") || lower.contains("web") {
            return "laptopcomputer"
        }
        if lower.contains("phone") || lower.contains("ios") || lower.contains("android") || lower.contains("mobile") {
            return "iphone"
        }
        return "hifispeaker.fill"
    }

    private var statusHeadline: String {
        if device.playing {
            return "\(device.name) \(strings.listeningOn)"
        }
        return "\(device.name) · \(strings.pausedOn)"
    }

    var body: some View {
        HStack(spacing: 10) {
            ZStack {
                Circle()
                    .fill(AetherTheme.accentGreen.opacity(0.16))
                    .frame(width: 34, height: 34)
                Image(systemName: deviceSymbol)
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(AetherTheme.accentGreen)
            }

            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    if device.playing {
                        AnimatedEqBars(color: AetherTheme.accentGreen, isPlaying: true)
                            .scaleEffect(0.78)
                            .frame(width: 11, height: 12)
                    }
                    Text(statusHeadline)
                        .font(.system(size: 12, weight: .bold))
                        .foregroundStyle(AetherTheme.accentGreen)
                        .lineLimit(1)
                }

                if let track = device.track {
                    Text("\(track.title) • \(track.artist)")
                        .font(.system(size: 11.5, weight: .medium))
                        .foregroundStyle(AetherTheme.textPrimary.opacity(0.86))
                        .lineLimit(1)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
            .onTapGesture {
                onOpenDevices?()
            }

            HStack(spacing: 6) {
                Button(action: onTogglePlay) {
                    Image(systemName: device.playing ? "pause.fill" : "play.fill")
                        .font(.system(size: 14, weight: .bold))
                        .foregroundStyle(.white)
                        .frame(width: 30, height: 30)
                        .background(Color.white.opacity(0.10))
                        .clipShape(Circle())
                }
                .buttonStyle(.plain)

                Button(action: onNext) {
                    Image(systemName: "forward.end.fill")
                        .font(.system(size: 12.5, weight: .bold))
                        .foregroundStyle(.white)
                        .frame(width: 30, height: 30)
                        .background(Color.white.opacity(0.10))
                        .clipShape(Circle())
                }
                .buttonStyle(.plain)

                Button(action: onTakeover) {
                    Text(strings.transferHere)
                        .font(.system(size: 11.5, weight: .bold))
                        .foregroundStyle(Color(hex: 0x071912))
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(AetherTheme.accentGreen)
                        .clipShape(Capsule())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(Color(hex: 0x14241D))
        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .strokeBorder(AetherTheme.accentGreen.opacity(0.42), lineWidth: 1)
        )
        .shadow(color: Color.black.opacity(0.32), radius: 12, y: 4)
        .padding(.horizontal, 12)
    }
}

// MARK: - Floating Liquid-Glass Mini Player

struct FloatingMiniPlayer: View {
    let track: Track
    let isPlaying: Bool
    let isBuffering: Bool
    var isMixing: Bool = false
    let isLiked: Bool
    let currentTime: Double
    let duration: Double
    let accentColor: Color
    let onExpand: () -> Void
    let onTogglePlay: () -> Void
    let onToggleLike: () -> Void
    let onNext: () -> Void
    let onPrev: () -> Void

    @State private var dragOffset: CGFloat = 0

    private var progressFraction: CGFloat {
        guard duration > 0, currentTime.isFinite, duration.isFinite else { return 0 }
        return CGFloat(min(max(currentTime / duration, 0), 1))
    }

    private var dockTint: Color {
        let ui = UIColor(accentColor)
        var r: CGFloat = 0.25
        var g: CGFloat = 0.20
        var b: CGFloat = 0.45
        var a: CGFloat = 1.0
        ui.getRed(&r, green: &g, blue: &b, alpha: &a)
        return Color(
            red: min(1.0, Double(r * 0.40 + 0.07)),
            green: min(1.0, Double(g * 0.40 + 0.07)),
            blue: min(1.0, Double(b * 0.40 + 0.09)),
            opacity: 0.94
        )
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                ArtworkView(url: track.artworkUrl, size: 42, cornerRadius: 7)
                    .shadow(color: Color.black.opacity(0.28), radius: 4, y: 2)

                VStack(alignment: .leading, spacing: 2) {
                    Text(track.title)
                        .font(.system(size: 13.5, weight: .bold))
                        .foregroundStyle(.white)
                        .lineLimit(1)

                    HStack(spacing: 4) {
                        Text(track.artist)
                            .font(.system(size: 12, weight: .medium))
                            .foregroundStyle(Color.white.opacity(0.74))
                            .lineLimit(1)

                        Text("• \(formatTime(currentTime))\(duration > 0 ? " / \(formatTime(duration))" : "")")
                            .font(.system(size: 10.5, weight: .medium, design: .monospaced))
                            .foregroundStyle(Color.white.opacity(0.56))
                            .lineLimit(1)
                            .layoutPriority(1)

                        if isMixing {
                            Text("MIX")
                                .font(.system(size: 9.5, weight: .heavy))
                                .foregroundStyle(AetherTheme.accentGreen)
                                .padding(.horizontal, 5)
                                .padding(.vertical, 1.5)
                                .background(AetherTheme.accentGreen.opacity(0.16))
                                .clipShape(Capsule())
                                .layoutPriority(2)
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .offset(x: dragOffset * 0.35)

                Button(action: onToggleLike) {
                    Image(systemName: isLiked ? "checkmark.circle.fill" : "heart")
                        .font(.system(size: 19, weight: .semibold))
                        .foregroundStyle(isLiked ? AetherTheme.accentGreen : .white.opacity(0.92))
                        .frame(width: 34, height: 34)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)

                Button(action: onTogglePlay) {
                    ZStack {
                        if isBuffering {
                            ProgressView()
                                .tint(.white)
                                .scaleEffect(0.82)
                        } else {
                            Image(systemName: isPlaying ? "pause.fill" : "play.fill")
                                .font(.system(size: 21, weight: .bold))
                                .foregroundStyle(.white)
                        }
                    }
                    .frame(width: 36, height: 36)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, 10)
            .padding(.top, 8)
            .padding(.bottom, 7)

            // Slim 2.5pt progress bar along the bottom edge
            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    Capsule()
                        .fill(Color.white.opacity(0.20))
                        .frame(height: 2.5)
                    Capsule()
                        .fill(Color.white)
                        .frame(width: max(0, geo.size.width * progressFraction), height: 2.5)
                }
            }
            .frame(height: 2.5)
            .padding(.horizontal, 10)
            .padding(.bottom, 4)
        }
        .background(
            ZStack {
                dockTint
                LinearGradient(
                    colors: [Color.white.opacity(0.12), Color.clear],
                    startPoint: .top,
                    endPoint: .bottom
                )
            }
        )
        .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .strokeBorder(
                    LinearGradient(
                        colors: [Color.white.opacity(0.24), Color.white.opacity(0.06)],
                        startPoint: .top,
                        endPoint: .bottom
                    ),
                    lineWidth: 1
                )
        )
        .shadow(color: Color.black.opacity(0.40), radius: 16, y: 6)
        .padding(.horizontal, 12)
        .contentShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        .onTapGesture(perform: onExpand)
        .highPriorityGesture(
            DragGesture(minimumDistance: 20, coordinateSpace: .local)
                .onChanged { value in
                    guard abs(value.translation.width) > abs(value.translation.height) else { return }
                    dragOffset = min(max(value.translation.width, -70), 70)
                }
                .onEnded { value in
                    let dx = value.translation.width
                    let dy = value.translation.height
                    withAnimation(.spring(response: 0.28, dampingFraction: 0.8)) {
                        dragOffset = 0
                    }
                    guard abs(dx) > abs(dy) else { return }
                    if dx < -54 {
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        onNext()
                    } else if dx > 54 {
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        onPrev()
                    }
                }
        )
        .animation(.easeInOut(duration: 0.35), value: accentColor)
    }
}
