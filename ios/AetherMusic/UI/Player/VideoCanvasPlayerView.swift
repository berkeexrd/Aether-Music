import AVFoundation
import SwiftUI
import UIKit

// MARK: - Container UIView backed by AVPlayerLayer

final class CanvasContainerUIView: UIView {
    override class var layerClass: AnyClass {
        AVPlayerLayer.self
    }

    var playerLayer: AVPlayerLayer {
        guard let avLayer = layer as? AVPlayerLayer else {
            fatalError("CanvasContainerUIView layer must be AVPlayerLayer")
        }
        return avLayer
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        configure()
    }

    required init?(coder: NSCoder) {
        super.init(coder: coder)
        configure()
    }

    private func configure() {
        backgroundColor = .clear
        isOpaque = false
        clipsToBounds = true
        playerLayer.videoGravity = .resizeAspectFill
        playerLayer.backgroundColor = UIColor.clear.cgColor
    }
}

// MARK: - Looping Muted Video Canvas View

struct VideoCanvasPlayerView: UIViewRepresentable {
    let videoUrl: String
    let userAgent: String
    let isPlaying: Bool
    var onReadyToDisplay: ((Bool) -> Void)? = nil

    func makeCoordinator() -> Coordinator {
        Coordinator(onReadyToDisplay: onReadyToDisplay)
    }

    func makeUIView(context: Context) -> CanvasContainerUIView {
        let container = CanvasContainerUIView(frame: .zero)
        context.coordinator.attach(to: container)
        context.coordinator.load(urlString: videoUrl, userAgent: userAgent, isPlaying: isPlaying)
        return container
    }

    func updateUIView(_ uiView: CanvasContainerUIView, context: Context) {
        context.coordinator.onReadyToDisplay = onReadyToDisplay
        context.coordinator.attach(to: uiView)

        if context.coordinator.currentUrl != videoUrl || context.coordinator.currentUserAgent != userAgent {
            context.coordinator.load(urlString: videoUrl, userAgent: userAgent, isPlaying: isPlaying)
        } else {
            context.coordinator.updatePlayback(isPlaying: isPlaying)
        }
    }

    static func dismantleUIView(_ uiView: CanvasContainerUIView, coordinator: Coordinator) {
        coordinator.teardown()
        uiView.playerLayer.player = nil
    }

    final class Coordinator: NSObject, @unchecked Sendable {
        var onReadyToDisplay: ((Bool) -> Void)?
        private(set) var currentUrl: String?
        private(set) var currentUserAgent: String?

        private weak var containerView: CanvasContainerUIView?
        private var queuePlayer: AVQueuePlayer?
        private var looper: AVPlayerLooper?
        private var readyForDisplayObs: NSKeyValueObservation?
        private var itemStatusObs: NSKeyValueObservation?
        private var didInitialSeek = false
        private var notifiedReady = false
        private var desiredPlaying = false

        init(onReadyToDisplay: ((Bool) -> Void)?) {
            self.onReadyToDisplay = onReadyToDisplay
            super.init()
        }

        deinit {
            readyForDisplayObs?.invalidate()
            itemStatusObs?.invalidate()
            looper?.disableLooping()
            queuePlayer?.pause()
            queuePlayer?.removeAllItems()
        }

        @MainActor
        func attach(to view: CanvasContainerUIView) {
            containerView = view
            if let player = queuePlayer, view.playerLayer.player !== player {
                view.playerLayer.player = player
            }
        }

        @MainActor
        func load(urlString: String, userAgent: String, isPlaying: Bool) {
            teardown()
            currentUrl = urlString
            currentUserAgent = userAgent
            desiredPlaying = isPlaying
            didInitialSeek = false
            notifiedReady = false

            DispatchQueue.main.async { [weak self] in
                self?.onReadyToDisplay?(false)
            }

            guard let url = URL(string: urlString), !urlString.isEmpty else {
                return
            }

            let headers: [String: String] = [
                "User-Agent": userAgent.isEmpty ? AetherConfig.webUserAgent : userAgent,
                "Accept-Encoding": "identity"
            ]
            let asset = AVURLAsset(
                url: url,
                options: ["AVURLAssetHTTPHeaderFieldsKey": headers]
            )
            let templateItem = AVPlayerItem(asset: asset)
            templateItem.preferredForwardBufferDuration = 4.0

            let player = AVQueuePlayer()
            player.isMuted = true
            player.volume = 0
            player.actionAtItemEnd = .none
            player.automaticallyWaitsToMinimizeStalling = true
            player.preventsDisplaySleepDuringVideoPlayback = false

            let playerLooper = AVPlayerLooper(player: player, templateItem: templateItem)

            self.queuePlayer = player
            self.looper = playerLooper

            if let layer = containerView?.playerLayer {
                layer.videoGravity = .resizeAspectFill
                layer.player = player
                readyForDisplayObs = layer.observe(\.isReadyForDisplay, options: [.initial, .new]) { [weak self] observedLayer, _ in
                    guard let self else { return }
                    let ready = observedLayer.isReadyForDisplay
                    if ready && !self.notifiedReady {
                        self.notifiedReady = true
                        DispatchQueue.main.async {
                            self.onReadyToDisplay?(true)
                        }
                    }
                }
            }

            if let currentItem = player.currentItem {
                observeItemStatus(currentItem, player: player)
            }

            if isPlaying {
                player.play()
            } else {
                player.pause()
            }
        }

        private func observeItemStatus(_ item: AVPlayerItem, player: AVQueuePlayer) {
            itemStatusObs = item.observe(\.status, options: [.initial, .new]) { [weak self] observedItem, _ in
                guard let self else { return }
                guard observedItem.status == .readyToPlay, !self.didInitialSeek else { return }
                self.didInitialSeek = true

                let durationSec = CMTimeGetSeconds(observedItem.duration)
                // Skip black intro title cards on full-length music videos while keeping short clips from 0s
                if durationSec.isFinite && durationSec > 22.0 {
                    let target = CMTime(seconds: 15.0, preferredTimescale: 600)
                    let tolerance = CMTime(seconds: 1.0, preferredTimescale: 600)
                    player.seek(to: target, toleranceBefore: tolerance, toleranceAfter: tolerance) { [weak self] _ in
                        guard let self else { return }
                        DispatchQueue.main.async {
                            if self.desiredPlaying {
                                self.queuePlayer?.play()
                            } else {
                                self.queuePlayer?.pause()
                            }
                        }
                    }
                } else {
                    DispatchQueue.main.async {
                        if self.desiredPlaying {
                            self.queuePlayer?.play()
                        } else {
                            self.queuePlayer?.pause()
                        }
                    }
                }
            }
        }

        @MainActor
        func updatePlayback(isPlaying: Bool) {
            desiredPlaying = isPlaying
            guard let player = queuePlayer else { return }
            if isPlaying {
                if player.timeControlStatus != .playing {
                    player.play()
                }
            } else {
                if player.timeControlStatus != .paused {
                    player.pause()
                }
            }
        }

        @MainActor
        func teardown() {
            readyForDisplayObs?.invalidate()
            readyForDisplayObs = nil
            itemStatusObs?.invalidate()
            itemStatusObs = nil

            looper?.disableLooping()
            looper = nil

            queuePlayer?.pause()
            queuePlayer?.removeAllItems()
            queuePlayer = nil

            if let layer = containerView?.playerLayer {
                layer.player = nil
            }
            didInitialSeek = false
            notifiedReady = false
        }
    }
}

// MARK: - Video Canvas Frame Grabber for Story Sharing

enum VideoCanvasFrameGrabber {
    static func captureFrame(
        url: String,
        userAgent: String,
        at seconds: Double = 16.0
    ) async -> UIImage? {
        guard !url.isEmpty, let videoURL = URL(string: url) else { return nil }

        let headers: [String: String] = [
            "User-Agent": userAgent.isEmpty ? AetherConfig.webUserAgent : userAgent,
            "Accept-Encoding": "identity"
        ]
        let asset = AVURLAsset(
            url: videoURL,
            options: ["AVURLAssetHTTPHeaderFieldsKey": headers]
        )

        let generator = AVAssetImageGenerator(asset: asset)
        generator.appliesPreferredTrackTransform = true
        generator.maximumSize = CGSize(width: 1080, height: 1920)
        generator.requestedTimeToleranceBefore = CMTime(seconds: 2.0, preferredTimescale: 600)
        generator.requestedTimeToleranceAfter = CMTime(seconds: 2.0, preferredTimescale: 600)

        var targetSec = seconds
        if let duration = try? await asset.load(.duration) {
            let totalSec = CMTimeGetSeconds(duration)
            if totalSec.isFinite && totalSec > 1.0 {
                if totalSec <= targetSec + 1.0 {
                    targetSec = max(0.5, totalSec * 0.35)
                }
            }
        }

        let primaryTime = CMTime(seconds: targetSec, preferredTimescale: 600)
        if let cgImage = try? await generator.image(at: primaryTime).image {
            return UIImage(cgImage: cgImage)
        }

        let fallbackTime = CMTime(seconds: 2.0, preferredTimescale: 600)
        if let cgImage = try? await generator.image(at: fallbackTime).image {
            return UIImage(cgImage: cgImage)
        }

        return nil
    }
}
