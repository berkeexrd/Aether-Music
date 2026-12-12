import AVFoundation
import Combine
import Foundation
import MediaPlayer
import UIKit

@MainActor
final class AetherAudioEngine: ObservableObject {

    // MARK: - Published Playback State

    @Published var queue: [Track] = []
    @Published var currentIndex: Int? = nil
    @Published var isPlaying: Bool = false
    @Published var isBuffering: Bool = false
    @Published var isMixing: Bool = false
    @Published var shuffle: Bool = false
    @Published var repeatMode: RepeatMode = .off
    @Published var progressSec: Double = 0
    @Published var durationSec: Double = 0
    @Published var activeBitrateKbps: Int = 0
    @Published var errorMessage: String? = nil

    var currentTrack: Track? {
        guard let idx = currentIndex, queue.indices.contains(idx) else { return nil }
        return queue[idx]
    }

    // MARK: - Injected Callbacks

    var streamResolver: ((_ videoId: String, _ forceRefresh: Bool) async throws -> ResolvedStream)?
    var radioFetcher: ((_ videoId: String) async throws -> [Track])?
    var onTrackStarted: ((_ track: Track) -> Void)?
    var onPlaybackStateChanged: ((_ track: Track?, _ positionSec: Double, _ playing: Bool) -> Void)?
    var onPersistPlayback: ((_ state: SavedPlaybackState, _ pushCloud: Bool) -> Void)?

    // MARK: - Native Audio Graph

    private final class DeckState {
        let node = AVAudioPlayerNode()
        var file: AVAudioFile?
        var fileURL: URL?
        var track: Track?
        var connectedFormat: AVAudioFormat?
        var startFrame: AVAudioFramePosition = 0
        var totalFrames: AVAudioFramePosition = 0
        var sampleRate: Double = 44_100
        var generation: UInt64 = 0
        var isScheduled: Bool = false
        var hasTriggeredAutoCrossfade: Bool = false

        var durationSec: Double {
            guard sampleRate > 0 else { return 0 }
            return Double(totalFrames) / sampleRate
        }

        func currentTimeSec() -> Double {
            guard sampleRate > 0 else { return 0 }
            if let nodeTime = node.lastRenderTime,
               nodeTime.isSampleTimeValid,
               let playerTime = node.playerTime(forNodeTime: nodeTime) {
                let frame = startFrame + max(0, playerTime.sampleTime)
                let clamped = max(0, min(frame, totalFrames))
                return Double(clamped) / sampleRate
            }
            return Double(startFrame) / sampleRate
        }

        func reset() {
            generation &+= 1
            node.stop()
            node.volume = 1.0
            file = nil
            fileURL = nil
            track = nil
            startFrame = 0
            totalFrames = 0
            isScheduled = false
            hasTriggeredAutoCrossfade = false
        }
    }

    private let engine = AVAudioEngine()
    private let deckA = DeckState()
    private let deckB = DeckState()
    private let deckMixer = AVAudioMixerNode()
    private let eqNode = AVAudioUnitEQ(numberOfBands: 10)
    private let bassBoostNode = AVAudioUnitEQ(numberOfBands: 1)

    private var activeDeckIndex: Int = 0
    private var activeDeck: DeckState { activeDeckIndex == 0 ? deckA : deckB }
    private var standbyDeck: DeckState { activeDeckIndex == 0 ? deckB : deckA }

    private let cacheManager: AudioCacheManager
    private var settings = PlayerAudioSettings()

    // MARK: - Timers, Tasks & Lifecycle

    private var loadTask: Task<Void, Never>?
    private var prebufferTask: Task<Void, Never>?
    private var artworkTask: Task<Void, Never>?
    private var loadGeneration: UInt64 = 0
    private var progressTimer: Timer?
    private var crossfadeTimer: Timer?
    private var lastPersistDate: Date = .distantPast
    private var pendingRestorePositionSec: Double? = nil
    private var wasPlayingBeforeInterruption: Bool = false
    private var pausedPositionSec: Double = 0
    private var isFetchingAutoplayRadio: Bool = false

    private var artworkCache: [String: UIImage] = [:]
    private var currentArtworkImage: UIImage?
    private var currentArtworkUrlKey: String?
    private var observerTokens: [NSObjectProtocol] = []

    // MARK: - Init & Deinit

    init(cacheManager: AudioCacheManager = .shared) {
        self.cacheManager = cacheManager
        setupAudioGraph()
        applySettings(settings)
        setupAudioSessionObservers()
        setupRemoteCommands()
        startProgressTimer()
    }

    deinit {
        progressTimer?.invalidate()
        crossfadeTimer?.invalidate()
        loadTask?.cancel()
        prebufferTask?.cancel()
        artworkTask?.cancel()
        for token in observerTokens {
            NotificationCenter.default.removeObserver(token)
        }
        engine.stop()
    }

    // MARK: - Audio Graph & Session Setup

    private func setupAudioGraph() {
        engine.attach(deckA.node)
        engine.attach(deckB.node)
        engine.attach(deckMixer)
        engine.attach(eqNode)
        engine.attach(bassBoostNode)

        // Configure 10-band parametric EQ
        for i in 0..<min(eqNode.bands.count, eqFrequenciesHz.count) {
            let band = eqNode.bands[i]
            band.filterType = .parametric
            band.frequency = eqFrequenciesHz[i]
            band.bandwidth = 1.0
            band.gain = 0.0
            band.bypass = false
        }
        eqNode.bypass = true
        eqNode.globalGain = 0.0

        // Configure dedicated Bass Boost low-shelf filter
        if let shelf = bassBoostNode.bands.first {
            shelf.filterType = .lowShelf
            shelf.frequency = 85.0
            shelf.bandwidth = 0.8
            shelf.gain = 5.5
            shelf.bypass = false
        }
        bassBoostNode.bypass = true
        bassBoostNode.globalGain = 0.0

        engine.connect(deckA.node, to: deckMixer, format: nil)
        engine.connect(deckB.node, to: deckMixer, format: nil)
        engine.connect(deckMixer, to: eqNode, format: nil)
        engine.connect(eqNode, to: bassBoostNode, format: nil)
        engine.connect(bassBoostNode, to: engine.mainMixerNode, format: nil)
    }

    private func configureAudioSession() {
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setCategory(.playback, mode: .default, options: [.allowAirPlay, .allowBluetoothA2DP])
        } catch {
            // On strict iOS hardware, .playback automatically enables AirPlay & A2DP and rejects those flags
            try? session.setCategory(.playback, mode: .default, options: [])
        }
        try? session.setActive(true)
    }

    private func ensureEngineRunning() throws {
        configureAudioSession()
        if !engine.isRunning {
            engine.prepare()
            try engine.start()
        }
    }

    private func connectDeckIfNeeded(_ deck: DeckState, format: AVAudioFormat) {
        if let existing = deck.connectedFormat,
           existing.sampleRate == format.sampleRate,
           existing.channelCount == format.channelCount,
           existing.commonFormat == format.commonFormat,
           existing.isInterleaved == format.isInterleaved {
            return
        }
        engine.disconnectNodeOutput(deck.node)
        engine.connect(deck.node, to: deckMixer, format: format)
        deck.connectedFormat = format
    }

    // MARK: - Public Settings & Controls

    func applySettings(_ settings: PlayerAudioSettings) {
        self.settings = settings

        let gains = settings.eqBands.count >= 10 ? settings.eqBands : settings.eqPreset.bandsDb
        var maxPositiveGain: Float = 0
        for i in 0..<min(eqNode.bands.count, gains.count) {
            let clamped = max(-12.0, min(12.0, gains[i]))
            eqNode.bands[i].frequency = eqFrequenciesHz[i]
            eqNode.bands[i].filterType = .parametric
            eqNode.bands[i].bandwidth = 1.0
            eqNode.bands[i].gain = clamped
            eqNode.bands[i].bypass = false
            if clamped > maxPositiveGain {
                maxPositiveGain = clamped
            }
        }

        eqNode.bypass = !settings.eqEnabled
        if settings.eqEnabled && maxPositiveGain > 2.0 {
            eqNode.globalGain = -min(4.5, maxPositiveGain * 0.35)
        } else {
            eqNode.globalGain = 0.0
        }

        if let shelf = bassBoostNode.bands.first {
            shelf.filterType = .lowShelf
            shelf.frequency = 85.0
            shelf.gain = 5.5
            shelf.bypass = false
        }
        bassBoostNode.bypass = !settings.bassBoost
        bassBoostNode.globalGain = settings.bassBoost ? -2.0 : 0.0

        deckMixer.outputVolume = settings.normalizeVolume ? 0.92 : 1.0
    }

    func playQueue(
        _ tracks: [Track],
        startIndex: Int,
        startPositionSec: Double = 0,
        crossfadeSec: Double = 0
    ) {
        guard !tracks.isEmpty else { return }
        let safeIndex = max(0, min(startIndex, tracks.count - 1))
        self.queue = tracks
        self.currentIndex = safeIndex
        self.pendingRestorePositionSec = nil
        self.errorMessage = nil

        loadAndPlay(
            index: safeIndex,
            startPositionSec: max(0, startPositionSec),
            crossfadeSec: max(0, crossfadeSec),
            autoPlay: true
        )
    }

    func playTrack(_ track: Track, in contextQueue: [Track]? = nil) {
        if let ctx = contextQueue, !ctx.isEmpty {
            if let existingIndex = ctx.firstIndex(where: { $0.videoId == track.videoId }) {
                playQueue(ctx, startIndex: existingIndex)
            } else {
                var merged = ctx
                merged.insert(track, at: 0)
                playQueue(merged, startIndex: 0)
            }
        } else {
            playQueue([track], startIndex: 0)
        }
    }

    func restoreSavedState(_ saved: SavedPlaybackState) {
        guard !saved.queue.isEmpty else { return }
        cancelCrossfade(stopOutgoing: true)
        loadTask?.cancel()
        loadGeneration &+= 1
        deckA.reset()
        deckB.reset()

        let safeIndex = max(0, min(saved.currentIndex, saved.queue.count - 1))
        let track = saved.queue[safeIndex]
        let clampedPos = max(0, saved.positionSec)

        self.queue = saved.queue
        self.currentIndex = safeIndex
        self.isPlaying = false
        self.isBuffering = false
        self.isMixing = false
        self.progressSec = clampedPos
        self.pausedPositionSec = clampedPos
        self.durationSec = max(track.durationSec, clampedPos)
        self.pendingRestorePositionSec = clampedPos
        self.errorMessage = nil

        updateNowPlayingInfo()
        fetchArtworkIfNeeded(for: track)
    }

    func togglePlayPause() {
        if isPlaying {
            pause()
        } else {
            resume()
        }
    }

    func pause() {
        cancelCrossfade(stopOutgoing: true)
        if activeDeck.file != nil {
            let current = activeDeck.currentTimeSec()
            pausedPositionSec = current
            progressSec = current
            activeDeck.node.pause()
        }
        isPlaying = false
        updateNowPlayingInfo()
        notifyPlaybackStateChanged()
        emitPersistPlayback(pushCloud: true)
    }

    func resume() {
        guard let idx = currentIndex, queue.indices.contains(idx) else { return }
        errorMessage = nil

        // If restored from disk and audio file isn't loaded yet, load and play at saved offset
        if activeDeck.file == nil {
            let resumePos = pendingRestorePositionSec ?? progressSec
            pendingRestorePositionSec = nil
            loadAndPlay(index: idx, startPositionSec: resumePos, crossfadeSec: 0, autoPlay: true)
            return
        }

        do {
            let wasRunning = engine.isRunning
            try ensureEngineRunning()
            if !wasRunning || !activeDeck.isScheduled {
                scheduleDeck(activeDeck, deckIndex: activeDeckIndex, atSeconds: pausedPositionSec)
            }
            activeDeck.node.volume = 1.0
            activeDeck.node.play()
            isPlaying = true
            updateNowPlayingInfo()
            notifyPlaybackStateChanged()
            emitPersistPlayback(pushCloud: false)
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    func seek(to seconds: Double) {
        let clamped = max(0, min(seconds, max(durationSec, 0)))
        progressSec = clamped
        pausedPositionSec = clamped

        if activeDeck.file == nil {
            pendingRestorePositionSec = clamped
            updateNowPlayingInfo()
            notifyPlaybackStateChanged()
            emitPersistPlayback(pushCloud: false)
            return
        }

        cancelCrossfade(stopOutgoing: true)
        let shouldPlay = isPlaying

        if clamped >= max(activeDeck.durationSec - 0.15, 0) && activeDeck.durationSec > 1.0 {
            if shouldPlay {
                skipNext(autoTriggered: true)
                return
            }
        }

        scheduleDeck(activeDeck, deckIndex: activeDeckIndex, atSeconds: clamped)
        if shouldPlay {
            do {
                try ensureEngineRunning()
                activeDeck.node.volume = 1.0
                activeDeck.node.play()
            } catch {
                errorMessage = error.localizedDescription
            }
        }

        updateNowPlayingInfo()
        notifyPlaybackStateChanged()
        emitPersistPlayback(pushCloud: false)
    }

    func skipNext(autoTriggered: Bool = false) {
        guard !queue.isEmpty, let idx = currentIndex else { return }

        if autoTriggered && repeatMode == .one {
            loadAndPlay(index: idx, startPositionSec: 0, crossfadeSec: 0, autoPlay: true)
            return
        }

        let fade = autoTriggered ? effectiveAutoCrossfadeSeconds() : 0

        if let nextIdx = resolveNextIndex(from: idx) {
            currentIndex = nextIdx
            pendingRestorePositionSec = nil
            loadAndPlay(index: nextIdx, startPositionSec: 0, crossfadeSec: fade, autoPlay: true)
            return
        }

        // End of queue: attempt Autoplay Radio if enabled
        if settings.autoplay, let current = currentTrack, let fetcher = radioFetcher {
            guard !isFetchingAutoplayRadio else { return }
            isFetchingAutoplayRadio = true
            isBuffering = true

            Task { @MainActor [weak self] in
                guard let self else { return }
                defer { self.isFetchingAutoplayRadio = false }
                do {
                    let radioTracks = try await fetcher(current.videoId)
                    let existingIds = Set(self.queue.suffix(25).map(\.videoId))
                    let fresh = radioTracks.filter { !existingIds.contains($0.videoId) && $0.videoId != current.videoId }
                    if !fresh.isEmpty {
                        let startIdx = self.queue.count
                        self.queue.append(contentsOf: fresh)
                        self.currentIndex = startIdx
                        self.loadAndPlay(index: startIdx, startPositionSec: 0, crossfadeSec: fade, autoPlay: true)
                    } else {
                        self.finishPlaybackAtEnd()
                    }
                } catch {
                    self.finishPlaybackAtEnd()
                }
            }
            return
        }

        finishPlaybackAtEnd()
    }

    func skipPrev() {
        guard !queue.isEmpty, let idx = currentIndex else { return }

        if progressSec > 3.0 {
            seek(to: 0)
            return
        }

        if idx > 0 {
            let prevIdx = idx - 1
            currentIndex = prevIdx
            pendingRestorePositionSec = nil
            loadAndPlay(index: prevIdx, startPositionSec: 0, crossfadeSec: 0, autoPlay: true)
        } else if repeatMode == .all {
            let lastIdx = queue.count - 1
            currentIndex = lastIdx
            pendingRestorePositionSec = nil
            loadAndPlay(index: lastIdx, startPositionSec: 0, crossfadeSec: 0, autoPlay: true)
        } else {
            seek(to: 0)
        }
    }

    func mixNext() {
        guard !queue.isEmpty, let idx = currentIndex else { return }
        let mixDuration = max(Double(settings.crossfadeSeconds), 3.0)

        if let nextIdx = resolveNextIndex(from: idx) {
            currentIndex = nextIdx
            pendingRestorePositionSec = nil
            loadAndPlay(index: nextIdx, startPositionSec: 0, crossfadeSec: mixDuration, autoPlay: true)
        } else {
            skipNext(autoTriggered: false)
        }
    }

    func toggleShuffle() {
        shuffle.toggle()
        prebufferNextTrack()
    }

    func cycleRepeat() {
        repeatMode = repeatMode.next()
    }

    func addToQueue(_ tracks: [Track]) {
        guard !tracks.isEmpty else { return }
        let wasEmpty = queue.isEmpty
        queue.append(contentsOf: tracks)
        if wasEmpty {
            currentIndex = 0
            if let first = queue.first {
                durationSec = first.durationSec
                progressSec = 0
                pausedPositionSec = 0
                pendingRestorePositionSec = 0
            }
        }
        prebufferNextTrack()
        emitPersistPlayback(pushCloud: false)
    }

    func removeFromQueue(at index: Int) {
        guard queue.indices.contains(index) else { return }

        let removingCurrent = (currentIndex == index)
        queue.remove(at: index)

        if queue.isEmpty {
            cancelCrossfade(stopOutgoing: true)
            loadTask?.cancel()
            loadGeneration &+= 1
            deckA.reset()
            deckB.reset()
            currentIndex = nil
            isPlaying = false
            isBuffering = false
            progressSec = 0
            pausedPositionSec = 0
            durationSec = 0
            activeBitrateKbps = 0
            MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
            notifyPlaybackStateChanged()
            return
        }

        guard let cur = currentIndex else { return }
        if index < cur {
            currentIndex = cur - 1
        } else if removingCurrent {
            let nextIdx = min(index, queue.count - 1)
            currentIndex = nextIdx
            if isPlaying {
                loadAndPlay(index: nextIdx, startPositionSec: 0, crossfadeSec: 0, autoPlay: true)
            } else {
                deckA.reset()
                deckB.reset()
                progressSec = 0
                pausedPositionSec = 0
                durationSec = queue[nextIdx].durationSec
                pendingRestorePositionSec = 0
                updateNowPlayingInfo()
            }
        }
        prebufferNextTrack()
        emitPersistPlayback(pushCloud: false)
    }

    func jumpToQueueIndex(_ index: Int) {
        guard queue.indices.contains(index) else { return }
        currentIndex = index
        pendingRestorePositionSec = nil
        loadAndPlay(index: index, startPositionSec: 0, crossfadeSec: 0, autoPlay: true)
    }

    @discardableResult
    func applySeamlessRadio(seedVideoId: String, radioTracks: [Track]) -> Int {
        var seen = Set<String>([seedVideoId])
        var filtered: [Track] = []
        for track in radioTracks where !seen.contains(track.videoId) {
            seen.insert(track.videoId)
            filtered.append(track)
        }

        guard let idx = currentIndex,
              queue.indices.contains(idx),
              queue[idx].videoId == seedVideoId else {
            return 0
        }

        let keptPrefix = Array(queue[0...idx])
        queue = keptPrefix + filtered
        prebufferNextTrack()
        emitPersistPlayback(pushCloud: false)
        return filtered.count
    }

    func clearError() {
        errorMessage = nil
    }

    // MARK: - Core Loading & Dual-Deck Crossfade Pipeline

    private func loadAndPlay(
        index: Int,
        startPositionSec: Double,
        crossfadeSec: Double,
        autoPlay: Bool
    ) {
        guard queue.indices.contains(index) else { return }
        let track = queue[index]

        loadTask?.cancel()
        loadGeneration &+= 1
        let myGen = loadGeneration

        isBuffering = true
        errorMessage = nil

        if crossfadeSec <= 0.05 {
            progressSec = startPositionSec
            pausedPositionSec = startPositionSec
            durationSec = max(track.durationSec, startPositionSec)
        }

        fetchArtworkIfNeeded(for: track)

        loadTask = Task { @MainActor [weak self] in
            guard let self else { return }
            do {
                let (fileURL, bitrateKbps) = try await self.resolveAndCacheAudioFile(for: track, forceRefresh: false)
                guard self.loadGeneration == myGen, !Task.isCancelled else { return }

                let audioFile: AVAudioFile
                do {
                    audioFile = try AVAudioFile(forReading: fileURL)
                } catch {
                    // Corrupted or incompatible cache entry — purge and retry once with fresh stream
                    await self.cacheManager.remove(videoId: track.videoId, quality: self.settings.audioQuality)
                    let (retryURL, retryBitrate) = try await self.resolveAndCacheAudioFile(for: track, forceRefresh: true)
                    guard self.loadGeneration == myGen, !Task.isCancelled else { return }
                    audioFile = try AVAudioFile(forReading: retryURL)
                    self.activeBitrateKbps = retryBitrate
                    self.startAudioFile(
                        audioFile,
                        fileURL: retryURL,
                        track: track,
                        startPositionSec: startPositionSec,
                        crossfadeSec: crossfadeSec,
                        autoPlay: autoPlay
                    )
                    return
                }

                self.activeBitrateKbps = bitrateKbps
                self.startAudioFile(
                    audioFile,
                    fileURL: fileURL,
                    track: track,
                    startPositionSec: startPositionSec,
                    crossfadeSec: crossfadeSec,
                    autoPlay: autoPlay
                )
            } catch is CancellationError {
                // Superseded by newer playback request
            } catch {
                guard self.loadGeneration == myGen else { return }
                self.isBuffering = false
                self.isMixing = false
                self.errorMessage = error.localizedDescription
            }
        }
    }

    private func resolveAndCacheAudioFile(
        for track: Track,
        forceRefresh: Bool
    ) async throws -> (url: URL, bitrateKbps: Int) {
        let quality = settings.audioQuality

        if !forceRefresh, settings.cacheEnabled,
           let cached = await cacheManager.cachedFileURL(videoId: track.videoId, quality: quality) {
            return (cached, estimatedCachedBitrateKbps(for: quality))
        }

        guard let resolver = streamResolver else {
            throw NSError(
                domain: "AetherAudioEngine",
                code: -1,
                userInfo: [NSLocalizedDescriptionKey: "Stream resolver is not configured"]
            )
        }

        let stream = try await resolver(track.videoId, forceRefresh)
        let bitrateKbps = max(stream.bitrateBps / 1000, estimatedCachedBitrateKbps(for: quality))

        do {
            let localURL = try await cacheManager.downloadAndCache(
                videoId: track.videoId,
                quality: quality,
                stream: stream,
                enabled: settings.cacheEnabled,
                maxGb: settings.cacheMaxGb
            )
            return (localURL, bitrateKbps)
        } catch {
            if forceRefresh || Task.isCancelled {
                throw error
            }
            // Retry once with refreshed signed URL
            let freshStream = try await resolver(track.videoId, true)
            let freshBitrate = max(freshStream.bitrateBps / 1000, estimatedCachedBitrateKbps(for: quality))
            let localURL = try await cacheManager.downloadAndCache(
                videoId: track.videoId,
                quality: quality,
                stream: freshStream,
                enabled: settings.cacheEnabled,
                maxGb: settings.cacheMaxGb
            )
            return (localURL, freshBitrate)
        }
    }

    private func startAudioFile(
        _ audioFile: AVAudioFile,
        fileURL: URL,
        track: Track,
        startPositionSec: Double,
        crossfadeSec: Double,
        autoPlay: Bool
    ) {
        do {
            let canCrossfade = crossfadeSec > 0.15
                && autoPlay
                && isPlaying
                && activeDeck.file != nil
                && activeDeck.node.isPlaying

            if canCrossfade {
                let outgoingIndex = activeDeckIndex
                let incomingIndex = activeDeckIndex == 0 ? 1 : 0
                let outgoingDeck = outgoingIndex == 0 ? deckA : deckB
                let incomingDeck = incomingIndex == 0 ? deckA : deckB

                cancelCrossfade(stopOutgoing: false)
                incomingDeck.reset()
                populateDeck(incomingDeck, file: audioFile, fileURL: fileURL, track: track)
                connectDeckIfNeeded(incomingDeck, format: audioFile.processingFormat)
                try ensureEngineRunning()

                scheduleDeck(incomingDeck, deckIndex: incomingIndex, atSeconds: startPositionSec)
                incomingDeck.node.volume = 0.0
                incomingDeck.node.play()

                activeDeckIndex = incomingIndex
                isBuffering = false
                isPlaying = true
                isMixing = true
                durationSec = incomingDeck.durationSec > 0 ? incomingDeck.durationSec : track.durationSec
                progressSec = startPositionSec
                pausedPositionSec = startPositionSec

                beginEqualPowerCrossfade(
                    outgoing: outgoingDeck,
                    incoming: incomingDeck,
                    duration: crossfadeSec
                )
            } else {
                cancelCrossfade(stopOutgoing: true)
                standbyDeck.reset()
                activeDeck.reset()

                populateDeck(activeDeck, file: audioFile, fileURL: fileURL, track: track)
                connectDeckIfNeeded(activeDeck, format: audioFile.processingFormat)
                try ensureEngineRunning()

                scheduleDeck(activeDeck, deckIndex: activeDeckIndex, atSeconds: startPositionSec)
                activeDeck.node.volume = 1.0
                if autoPlay {
                    activeDeck.node.play()
                }

                isBuffering = false
                isPlaying = autoPlay
                isMixing = false
                durationSec = activeDeck.durationSec > 0 ? activeDeck.durationSec : track.durationSec
                progressSec = startPositionSec
                pausedPositionSec = startPositionSec
            }

            onTrackStarted?(track)
            updateNowPlayingInfo()
            notifyPlaybackStateChanged()
            emitPersistPlayback(pushCloud: true)
            prebufferNextTrack()
        } catch {
            isBuffering = false
            isMixing = false
            errorMessage = error.localizedDescription
        }
    }

    private func populateDeck(_ deck: DeckState, file: AVAudioFile, fileURL: URL, track: Track) {
        deck.file = file
        deck.fileURL = fileURL
        deck.track = track
        deck.totalFrames = file.length
        deck.sampleRate = file.processingFormat.sampleRate
        deck.hasTriggeredAutoCrossfade = false
    }

    private func scheduleDeck(_ deck: DeckState, deckIndex: Int, atSeconds: Double) {
        guard let file = deck.file, deck.sampleRate > 0, deck.totalFrames > 0 else { return }

        deck.generation &+= 1
        let gen = deck.generation
        deck.node.stop()

        let requestedFrame = AVAudioFramePosition(max(0, atSeconds) * deck.sampleRate)
        let safeStart = max(0, min(requestedFrame, deck.totalFrames - 1))
        let remaining = deck.totalFrames - safeStart
        guard remaining > 0 else { return }

        let frameCount = AVAudioFrameCount(min(remaining, AVAudioFramePosition(UInt32.max)))
        deck.startFrame = safeStart
        deck.isScheduled = true

        deck.node.scheduleSegment(
            file,
            startingFrame: safeStart,
            frameCount: frameCount,
            at: nil,
            completionCallbackType: .dataPlayedBack
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.handleDeckPlaybackFinished(deckIndex: deckIndex, generation: gen)
            }
        }
    }

    private func handleDeckPlaybackFinished(deckIndex: Int, generation: UInt64) {
        let deck = deckIndex == 0 ? deckA : deckB
        guard deckIndex == activeDeckIndex,
              deck.generation == generation,
              isPlaying else {
            return
        }
        deck.isScheduled = false
        skipNext(autoTriggered: true)
    }

    private func beginEqualPowerCrossfade(
        outgoing: DeckState,
        incoming: DeckState,
        duration: Double
    ) {
        crossfadeTimer?.invalidate()
        let startTime = ProcessInfo.processInfo.systemUptime
        let totalDuration = max(0.25, duration)
        let outgoingStartVol = outgoing.node.volume
        let outgoingIsA = (outgoing === deckA)

        // 30Hz equal-power crossfade curve: cos(t * pi/2) & sin(t * pi/2)
        crossfadeTimer = Timer.scheduledTimer(withTimeInterval: 1.0 / 30.0, repeats: true) { [weak self] timer in
            Task { @MainActor [weak self] in
                guard let self else {
                    timer.invalidate()
                    return
                }
                let outDeck = outgoingIsA ? self.deckA : self.deckB
                let inDeck = outgoingIsA ? self.deckB : self.deckA
                let elapsed = ProcessInfo.processInfo.systemUptime - startTime
                let t = min(1.0, max(0.0, elapsed / totalDuration))
                let angle = t * (.pi / 2.0)

                outDeck.node.volume = outgoingStartVol * Float(cos(angle))
                inDeck.node.volume = Float(sin(angle))

                if t >= 1.0 {
                    timer.invalidate()
                    self.crossfadeTimer = nil
                    outDeck.reset()
                    inDeck.node.volume = 1.0
                    self.isMixing = false
                }
            }
        }
    }

    private func cancelCrossfade(stopOutgoing: Bool) {
        crossfadeTimer?.invalidate()
        crossfadeTimer = nil
        if isMixing {
            isMixing = false
        }
        if stopOutgoing {
            standbyDeck.reset()
        }
        activeDeck.node.volume = 1.0
    }

    // MARK: - Progress Polling, Prebuffering & Queue Helpers

    private func startProgressTimer() {
        progressTimer?.invalidate()
        progressTimer = Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.onProgressTick()
            }
        }
    }

    private func onProgressTick() {
        guard isPlaying, activeDeck.file != nil else { return }

        let current = activeDeck.currentTimeSec()
        progressSec = current
        pausedPositionSec = current

        let dur = activeDeck.durationSec
        if dur > 0 && abs(durationSec - dur) > 0.5 {
            durationSec = dur
        }

        // Trigger smooth auto-crossfade near track end when enabled
        let fadeSec = effectiveAutoCrossfadeSeconds()
        if fadeSec > 0.5,
           !isMixing,
           repeatMode != .one,
           !activeDeck.hasTriggeredAutoCrossfade,
           dur > fadeSec + 6.0,
           (dur - current) <= fadeSec,
           let idx = currentIndex,
           resolveNextIndex(from: idx) != nil {
            activeDeck.hasTriggeredAutoCrossfade = true
            skipNext(autoTriggered: true)
            return
        }

        // Periodic local persistence every 10 seconds
        if Date().timeIntervalSince(lastPersistDate) >= 10.0 {
            emitPersistPlayback(pushCloud: false)
        }
    }

    private func effectiveAutoCrossfadeSeconds() -> Double {
        if settings.crossfadeSeconds > 0 {
            return Double(settings.crossfadeSeconds)
        }
        return settings.automix ? 3.0 : 0.0
    }

    private func resolveNextIndex(from index: Int) -> Int? {
        guard !queue.isEmpty else { return nil }
        if shuffle && queue.count > 1 {
            var candidates = Array(queue.indices)
            candidates.removeAll { $0 == index }
            return candidates.randomElement()
        }
        if index + 1 < queue.count {
            return index + 1
        }
        if repeatMode == .all {
            return 0
        }
        return nil
    }

    private func finishPlaybackAtEnd() {
        cancelCrossfade(stopOutgoing: true)
        activeDeck.node.stop()
        activeDeck.isScheduled = false
        isPlaying = false
        isBuffering = false
        progressSec = durationSec
        pausedPositionSec = 0
        updateNowPlayingInfo()
        notifyPlaybackStateChanged()
        emitPersistPlayback(pushCloud: true)
    }

    private func prebufferNextTrack() {
        prebufferTask?.cancel()
        guard settings.cacheEnabled,
              !shuffle,
              let idx = currentIndex,
              let nextIdx = resolveNextIndex(from: idx),
              queue.indices.contains(nextIdx) else {
            return
        }
        let nextTrack = queue[nextIdx]
        let quality = settings.audioQuality
        let maxGb = settings.cacheMaxGb
        let resolver = streamResolver

        prebufferTask = Task(priority: .utility) { [weak self] in
            guard let self else { return }
            if await self.cacheManager.cachedFileURL(videoId: nextTrack.videoId, quality: quality) != nil {
                return
            }
            guard let resolver else { return }
            do {
                try Task.checkCancellation()
                let stream = try await resolver(nextTrack.videoId, false)
                try Task.checkCancellation()
                _ = try await self.cacheManager.downloadAndCache(
                    videoId: nextTrack.videoId,
                    quality: quality,
                    stream: stream,
                    enabled: true,
                    maxGb: maxGb
                )
            } catch {
                // Silent best-effort prebuffer
            }
        }
    }

    private func estimatedCachedBitrateKbps(for quality: AudioQuality) -> Int {
        switch quality {
        case .low: return 64
        case .normal: return 128
        case .high: return 256
        case .best: return 320
        }
    }

    private func notifyPlaybackStateChanged() {
        onPlaybackStateChanged?(currentTrack, progressSec, isPlaying)
    }

    private func emitPersistPlayback(pushCloud: Bool) {
        guard !queue.isEmpty, let idx = currentIndex, queue.indices.contains(idx) else { return }
        lastPersistDate = Date()
        let state = SavedPlaybackState(
            queue: queue,
            currentIndex: idx,
            positionSec: progressSec,
            updatedAtMs: Int64(Date().timeIntervalSince1970 * 1000)
        )
        onPersistPlayback?(state, pushCloud)
    }

    // MARK: - Lock Screen & Control Center (MediaPlayer)

    private func setupRemoteCommands() {
        let center = MPRemoteCommandCenter.shared()

        center.playCommand.isEnabled = true
        center.playCommand.addTarget { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.resume()
            }
            return .success
        }

        center.pauseCommand.isEnabled = true
        center.pauseCommand.addTarget { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.pause()
            }
            return .success
        }

        center.togglePlayPauseCommand.isEnabled = true
        center.togglePlayPauseCommand.addTarget { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.togglePlayPause()
            }
            return .success
        }

        center.nextTrackCommand.isEnabled = true
        center.nextTrackCommand.addTarget { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.skipNext(autoTriggered: false)
            }
            return .success
        }

        center.previousTrackCommand.isEnabled = true
        center.previousTrackCommand.addTarget { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.skipPrev()
            }
            return .success
        }

        center.changePlaybackPositionCommand.isEnabled = true
        center.changePlaybackPositionCommand.addTarget { [weak self] event in
            guard let positionEvent = event as? MPChangePlaybackPositionCommandEvent else {
                return .commandFailed
            }
            let targetSec = positionEvent.positionTime
            Task { @MainActor [weak self] in
                self?.seek(to: targetSec)
            }
            return .success
        }
    }

    private func updateNowPlayingInfo() {
        guard let track = currentTrack else {
            MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
            return
        }

        var info: [String: Any] = [
            MPMediaItemPropertyTitle: track.title,
            MPMediaItemPropertyArtist: track.artist,
            MPMediaItemPropertyAlbumTitle: track.cleanAlbumDisplay,
            MPMediaItemPropertyPlaybackDuration: max(durationSec, track.durationSec),
            MPNowPlayingInfoPropertyElapsedPlaybackTime: progressSec,
            MPNowPlayingInfoPropertyPlaybackRate: isPlaying ? 1.0 : 0.0,
            MPNowPlayingInfoPropertyDefaultPlaybackRate: 1.0,
            MPNowPlayingInfoPropertyMediaType: MPNowPlayingInfoMediaType.audio.rawValue
        ]

        if let artwork = currentArtworkImage {
            let size = artwork.size
            info[MPMediaItemPropertyArtwork] = MPMediaItemArtwork(boundsSize: size) { _ in artwork }
        }

        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    }

    private func fetchArtworkIfNeeded(for track: Track) {
        let urlString = track.highResArtworkUrl ?? track.artworkUrl
        guard let urlString, !urlString.isEmpty else {
            artworkTask?.cancel()
            currentArtworkUrlKey = nil
            currentArtworkImage = nil
            updateNowPlayingInfo()
            return
        }

        if currentArtworkUrlKey == urlString && currentArtworkImage != nil {
            return
        }

        currentArtworkUrlKey = urlString
        if let cached = artworkCache[urlString] {
            currentArtworkImage = cached
            updateNowPlayingInfo()
            return
        }

        artworkTask?.cancel()
        guard let url = URL(string: urlString) else { return }

        artworkTask = Task { @MainActor [weak self] in
            guard let self else { return }
            do {
                let (data, _) = try await URLSession.shared.data(from: url)
                guard !Task.isCancelled, self.currentArtworkUrlKey == urlString else { return }
                if let image = UIImage(data: data) {
                    if self.artworkCache.count >= 24, let firstKey = self.artworkCache.keys.first {
                        self.artworkCache.removeValue(forKey: firstKey)
                    }
                    self.artworkCache[urlString] = image
                    self.currentArtworkImage = image
                    self.updateNowPlayingInfo()
                }
            } catch {
                // Keep existing metadata without artwork on network failure
            }
        }
    }

    // MARK: - AVAudioSession Interruption, Route Change & Engine Config Observers

    private func setupAudioSessionObservers() {
        let nc = NotificationCenter.default

        let interruptionToken = nc.addObserver(
            forName: AVAudioSession.interruptionNotification,
            object: AVAudioSession.sharedInstance(),
            queue: .main
        ) { [weak self] notification in
            guard let userInfo = notification.userInfo,
                  let typeRaw = userInfo[AVAudioSessionInterruptionTypeKey] as? UInt,
                  let type = AVAudioSession.InterruptionType(rawValue: typeRaw) else {
                return
            }
            let optionsRaw = userInfo[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
            let options = AVAudioSession.InterruptionOptions(rawValue: optionsRaw)

            Task { @MainActor [weak self] in
                self?.handleAudioInterruption(type: type, options: options)
            }
        }
        observerTokens.append(interruptionToken)

        let routeToken = nc.addObserver(
            forName: AVAudioSession.routeChangeNotification,
            object: AVAudioSession.sharedInstance(),
            queue: .main
        ) { [weak self] notification in
            guard let userInfo = notification.userInfo,
                  let reasonRaw = userInfo[AVAudioSessionRouteChangeReasonKey] as? UInt,
                  let reason = AVAudioSession.RouteChangeReason(rawValue: reasonRaw) else {
                return
            }
            if reason == .oldDeviceUnavailable {
                Task { @MainActor [weak self] in
                    guard let self, self.isPlaying else { return }
                    self.pause()
                }
            }
        }
        observerTokens.append(routeToken)

        let configToken = nc.addObserver(
            forName: .AVAudioEngineConfigurationChange,
            object: engine,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.handleEngineConfigurationChange()
            }
        }
        observerTokens.append(configToken)
    }

    private func handleAudioInterruption(
        type: AVAudioSession.InterruptionType,
        options: AVAudioSession.InterruptionOptions
    ) {
        switch type {
        case .began:
            wasPlayingBeforeInterruption = isPlaying
            if isPlaying {
                pause()
            }
        case .ended:
            if options.contains(.shouldResume) && wasPlayingBeforeInterruption {
                wasPlayingBeforeInterruption = false
                resume()
            } else {
                wasPlayingBeforeInterruption = false
            }
        @unknown default:
            break
        }
    }

    private func handleEngineConfigurationChange() {
        guard activeDeck.file != nil else { return }
        let shouldResume = isPlaying
        let resumeAt = pausedPositionSec

        cancelCrossfade(stopOutgoing: true)
        activeDeck.isScheduled = false

        guard shouldResume else { return }
        do {
            try ensureEngineRunning()
            scheduleDeck(activeDeck, deckIndex: activeDeckIndex, atSeconds: resumeAt)
            activeDeck.node.volume = 1.0
            activeDeck.node.play()
        } catch {
            isPlaying = false
            errorMessage = error.localizedDescription
        }
    }
}
