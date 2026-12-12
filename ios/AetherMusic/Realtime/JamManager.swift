import Combine
import Foundation

@MainActor
final class JamManager: ObservableObject {

    // MARK: - Published State

    @Published var status: JamStatus = .idle
    @Published var room: JamRoom? = nil
    @Published var errorMessage: String? = nil

    var isHost: Bool {
        guard let current = room else { return false }
        return current.hostId == memberId
    }

    // MARK: - Callbacks

    var playbackProvider: (() -> (track: Track?, positionSec: Double, playing: Bool))?
    var onRemoteJamSync: ((_ track: Track, _ positionSec: Double, _ playing: Bool) -> Void)?

    // MARK: - Internal State

    private let memberId: String = "ios-\(UUID().uuidString.replacingOccurrences(of: "-", with: "").prefix(8).lowercased())"
    private let memberColor: String = "#7c5cff"

    private var webSocketTask: URLSessionWebSocketTask?
    private var receiveTask: Task<Void, Never>?
    private var heartbeatTask: Task<Void, Never>?
    private var hostSyncTask: Task<Void, Never>?

    private var topic: String?
    private var joinRef: String?
    private var isJoined: Bool = false
    private var isRoomCreator: Bool = false
    private var currentDisplayName: String = "Listener"
    private var joinedAtMs: Int64 = 0
    private var refSequence: UInt64 = 1
    private var connectionToken: UInt64 = 0

    private var presenceMembers: [String: JamMember] = [:]
    private var lastBroadcastSignature: String = ""
    private var lastBroadcastPosSec: Double = 0
    private var lastBroadcastTimestamp: Date = .distantPast
    private var suppressHostBroadcastUntil: Date = .distantPast

    // MARK: - Lifecycle

    deinit {
        receiveTask?.cancel()
        heartbeatTask?.cancel()
        hostSyncTask?.cancel()
        webSocketTask?.cancel(with: .normalClosure, reason: nil)
    }

    // MARK: - Public API

    func createRoom(displayName: String) {
        let code = generateRoomCode()
        let name = sanitizeDisplayName(displayName)
        let playback = playbackProvider?() ?? (track: nil, positionSec: 0, playing: false)

        connect(
            code: code,
            displayName: name,
            isCreator: true,
            initialTrack: playback.track,
            initialPositionSec: playback.positionSec,
            initialPlaying: playback.playing
        )
    }

    func joinRoom(code: String, displayName: String) {
        let cleanCode = code
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .uppercased()
        guard !cleanCode.isEmpty else {
            status = .error
            errorMessage = "Please enter a room code"
            return
        }

        let name = sanitizeDisplayName(displayName)
        connect(
            code: cleanCode,
            displayName: name,
            isCreator: false,
            initialTrack: nil,
            initialPositionSec: 0,
            initialPlaying: false
        )
    }

    func leaveRoom() {
        connectionToken &+= 1
        heartbeatTask?.cancel()
        heartbeatTask = nil
        hostSyncTask?.cancel()
        hostSyncTask = nil
        receiveTask?.cancel()
        receiveTask = nil

        webSocketTask?.cancel(with: .normalClosure, reason: nil)
        webSocketTask = nil

        topic = nil
        joinRef = nil
        isJoined = false
        isRoomCreator = false
        presenceMembers.removeAll()
        lastBroadcastSignature = ""
        lastBroadcastPosSec = 0
        lastBroadcastTimestamp = .distantPast
        suppressHostBroadcastUntil = .distantPast

        room = nil
        status = .idle
        errorMessage = nil
    }

    func broadcastCurrentState() {
        guard isJoined,
              let ws = webSocketTask,
              let ch = topic,
              Date() >= suppressHostBroadcastUntil else {
            return
        }
        let playback = playbackProvider?() ?? (track: nil, positionSec: 0, playing: false)
        sendStateBroadcast(
            on: ws,
            topic: ch,
            track: playback.track,
            positionSec: playback.positionSec,
            playing: playback.playing
        )
    }

    // MARK: - Connection & Receive Loop

    private func connect(
        code: String,
        displayName: String,
        isCreator: Bool,
        initialTrack: Track?,
        initialPositionSec: Double,
        initialPlaying: Bool
    ) {
        leaveRoom()

        connectionToken &+= 1
        let myToken = connectionToken
        let chTopic = "realtime:aether-jam-\(code)"

        topic = chTopic
        isJoined = false
        isRoomCreator = isCreator
        currentDisplayName = displayName
        joinedAtMs = Int64(Date().timeIntervalSince1970 * 1000)
        status = .connecting
        errorMessage = nil

        let selfMember = JamMember(
            id: memberId,
            name: displayName,
            joinedAtMs: joinedAtMs,
            isHost: isCreator
        )
        presenceMembers = [memberId: selfMember]

        room = JamRoom(
            code: code,
            hostId: isCreator ? memberId : "",
            track: initialTrack,
            positionSec: initialPositionSec,
            playing: initialPlaying,
            members: [selfMember]
        )

        let ws = URLSession.shared.webSocketTask(with: AetherConfig.realtimeWebSocketURL)
        webSocketTask = ws
        ws.resume()

        let joinPayload: [String: Any] = [
            "config": [
                "broadcast": ["self": false],
                "presence": [
                    "key": memberId,
                    "enabled": true
                ]
            ]
        ]
        joinRef = sendFrame(on: ws, topic: chTopic, event: "phx_join", payload: joinPayload)

        startHeartbeat(token: myToken, ws: ws)
        startReceiveLoop(token: myToken, ws: ws, chTopic: chTopic)
    }

    private func startReceiveLoop(token: UInt64, ws: URLSessionWebSocketTask, chTopic: String) {
        receiveTask?.cancel()
        receiveTask = Task { @MainActor [weak self] in
            while !Task.isCancelled {
                do {
                    let message = try await ws.receive()
                    guard let self, self.connectionToken == token else { return }

                    let text: String?
                    switch message {
                    case .string(let str):
                        text = str
                    case .data(let data):
                        text = String(data: data, encoding: .utf8)
                    @unknown default:
                        text = nil
                    }

                    if let text {
                        self.handleIncomingText(text, ws: ws, chTopic: chTopic)
                    }
                } catch {
                    guard let self, self.connectionToken == token else { return }
                    self.handleConnectionFailure(message: error.localizedDescription)
                    return
                }
            }
        }
    }

    private func startHeartbeat(token: UInt64, ws: URLSessionWebSocketTask) {
        heartbeatTask?.cancel()
        heartbeatTask = Task { @MainActor [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 25_000_000_000)
                guard !Task.isCancelled, let self, self.connectionToken == token else { return }
                self.sendFrame(on: ws, topic: "phoenix", event: "heartbeat", payload: [:])
            }
        }
    }

    private func startHostSyncLoop(token: UInt64) {
        hostSyncTask?.cancel()
        hostSyncTask = Task { @MainActor [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 450_000_000)
                guard !Task.isCancelled, let self, self.connectionToken == token else { return }
                guard self.isJoined,
                      self.isHost,
                      Date() >= self.suppressHostBroadcastUntil,
                      let ws = self.webSocketTask,
                      let ch = self.topic else {
                    continue
                }

                let playback = self.playbackProvider?() ?? (track: nil, positionSec: 0, playing: false)
                guard let track = playback.track else { continue }

                let signature = "\(track.videoId):\(playback.playing)"
                let elapsed = Date().timeIntervalSince(self.lastBroadcastTimestamp)
                let expectedPos = playback.playing
                    ? (self.lastBroadcastPosSec + elapsed)
                    : self.lastBroadcastPosSec
                let positionJumped = abs(playback.positionSec - expectedPos) > 2.2

                if signature != self.lastBroadcastSignature || positionJumped {
                    self.sendStateBroadcast(
                        on: ws,
                        topic: ch,
                        track: track,
                        positionSec: playback.positionSec,
                        playing: playback.playing
                    )
                }
            }
        }
    }

    private func handleConnectionFailure(message: String) {
        heartbeatTask?.cancel()
        heartbeatTask = nil
        hostSyncTask?.cancel()
        hostSyncTask = nil
        receiveTask?.cancel()
        receiveTask = nil
        webSocketTask?.cancel(with: .goingAway, reason: nil)
        webSocketTask = nil
        isJoined = false

        status = .error
        errorMessage = message.isEmpty ? "Jam connection lost" : message
    }

    // MARK: - Phoenix Message Handling

    private func handleIncomingText(_ text: String, ws: URLSessionWebSocketTask, chTopic: String) {
        guard let data = text.data(using: .utf8),
              let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let event = json["event"] as? String else {
            return
        }

        let payload = json["payload"] as? [String: Any] ?? [:]

        switch event {
        case "phx_reply":
            let replyRef = json["ref"] as? String
            let replyStatus = payload["status"] as? String
            if replyRef == joinRef {
                if replyStatus == "ok" && !isJoined {
                    isJoined = true
                    status = .connected
                    errorMessage = nil

                    let trackPayload: [String: Any] = [
                        "type": "presence",
                        "event": "track",
                        "payload": [
                            "id": memberId,
                            "name": currentDisplayName,
                            "color": memberColor,
                            "joinedAt": joinedAtMs,
                            "host": isRoomCreator
                        ]
                    ]
                    sendFrame(on: ws, topic: chTopic, event: "presence", payload: trackPayload)

                    if isRoomCreator {
                        let playback = playbackProvider?() ?? (track: nil, positionSec: 0, playing: false)
                        if playback.track != nil {
                            sendStateBroadcast(
                                on: ws,
                                topic: chTopic,
                                track: playback.track,
                                positionSec: playback.positionSec,
                                playing: playback.playing
                            )
                        }
                    } else {
                        let syncReq: [String: Any] = [
                            "type": "broadcast",
                            "event": "sync_request",
                            "payload": ["from": memberId]
                        ]
                        sendFrame(on: ws, topic: chTopic, event: "broadcast", payload: syncReq)
                    }

                    startHostSyncLoop(token: connectionToken)
                } else if replyStatus == "error" {
                    handleConnectionFailure(message: "Unable to join Jam room")
                }
            }

        case "presence_state":
            presenceMembers.removeAll()
            for member in extractMembers(from: payload) {
                presenceMembers[member.id] = member
            }
            rebuildRoomMembers()

        case "presence_diff":
            if let leaves = payload["leaves"] as? [String: Any] {
                for (key, value) in leaves {
                    presenceMembers.removeValue(forKey: key)
                    if let entry = value as? [String: Any],
                       let metas = entry["metas"] as? [[String: Any]],
                       let mid = metas.first?["id"] as? String {
                        presenceMembers.removeValue(forKey: mid)
                    }
                }
            }
            if let joins = payload["joins"] as? [String: Any] {
                for member in extractMembers(from: joins) {
                    presenceMembers[member.id] = member
                }
            }
            rebuildRoomMembers()

        case "broadcast":
            let bEvent = payload["event"] as? String ?? ""
            if bEvent == "sync_request" {
                if isHost {
                    broadcastCurrentState()
                }
            } else if bEvent == "state" {
                guard let inner = payload["payload"] as? [String: Any] else { return }
                let parsedTrack = (inner["track"] as? [String: Any]).flatMap(parseJamTrack(from:))
                let pos = doubleValue(inner["position"]) ?? 0
                let playing = boolValue(inner["playing"]) ?? false

                if var current = room {
                    current.track = parsedTrack
                    current.positionSec = pos
                    current.playing = playing
                    room = current
                }

                if !isHost, let track = parsedTrack {
                    suppressHostBroadcastUntil = Date().addingTimeInterval(1.2)
                    onRemoteJamSync?(track, pos, playing)
                }
            }

        case "phx_error", "phx_close":
            handleConnectionFailure(message: "Jam room disconnected")

        default:
            break
        }
    }

    // MARK: - Broadcasting & Serialization

    private func sendStateBroadcast(
        on ws: URLSessionWebSocketTask,
        topic ch: String,
        track: Track?,
        positionSec: Double,
        playing: Bool
    ) {
        let trackValue: Any
        if let track {
            var dict: [String: Any] = [
                "videoId": track.videoId,
                "title": track.title,
                "artist": track.artist,
                "duration": track.durationSec
            ]
            if let album = track.album {
                dict["album"] = album
            }
            if let artwork = track.artworkUrl {
                dict["thumbnail"] = artwork
            }
            trackValue = dict
        } else {
            trackValue = NSNull()
        }

        let inner: [String: Any] = [
            "track": trackValue,
            "position": positionSec,
            "playing": playing,
            "updatedAt": Int64(Date().timeIntervalSince1970 * 1000)
        ]

        let payload: [String: Any] = [
            "type": "broadcast",
            "event": "state",
            "payload": inner
        ]

        sendFrame(on: ws, topic: ch, event: "broadcast", payload: payload)

        lastBroadcastSignature = "\(track?.videoId ?? ""):\(playing)"
        lastBroadcastPosSec = positionSec
        lastBroadcastTimestamp = Date()

        if var current = room {
            current.track = track
            current.positionSec = positionSec
            current.playing = playing
            room = current
        }
    }

    @discardableResult
    private func sendFrame(
        on ws: URLSessionWebSocketTask,
        topic: String,
        event: String,
        payload: [String: Any]
    ) -> String {
        let ref = String(refSequence)
        refSequence &+= 1

        let frame: [String: Any] = [
            "topic": topic,
            "event": event,
            "payload": payload,
            "ref": ref
        ]

        guard JSONSerialization.isValidJSONObject(frame),
              let data = try? JSONSerialization.data(withJSONObject: frame),
              let text = String(data: data, encoding: .utf8) else {
            return ref
        }

        ws.send(.string(text)) { _ in }
        return ref
    }

    private func rebuildRoomMembers() {
        guard var current = room else { return }

        var sorted = presenceMembers.values.sorted { lhs, rhs in
            if lhs.joinedAtMs != rhs.joinedAtMs {
                return lhs.joinedAtMs < rhs.joinedAtMs
            }
            return lhs.id < rhs.id
        }

        let hostId = sorted.first?.id ?? (current.hostId.isEmpty ? memberId : current.hostId)
        for i in sorted.indices {
            sorted[i].isHost = (sorted[i].id == hostId)
        }

        current.hostId = hostId
        current.members = sorted
        room = current
    }

    private func extractMembers(from map: [String: Any]) -> [JamMember] {
        var result: [JamMember] = []
        for (key, rawValue) in map {
            guard let entry = rawValue as? [String: Any],
                  let metas = entry["metas"] as? [[String: Any]],
                  let meta = metas.first else {
                continue
            }

            let id = (meta["id"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? key
            let name = (meta["name"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "Listener"
            let joinedAt = int64Value(meta["joinedAt"]) ?? 0
            let hostFlag = boolValue(meta["host"]) ?? false

            result.append(
                JamMember(
                    id: id,
                    name: name,
                    joinedAtMs: joinedAt,
                    isHost: hostFlag
                )
            )
        }
        return result
    }

    private func parseJamTrack(from obj: [String: Any]) -> Track? {
        let rawId = (obj["id"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let explicitVid = (obj["videoId"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""

        let videoId: String
        if !explicitVid.isEmpty {
            videoId = explicitVid
        } else if rawId.hasPrefix("youtube:") {
            videoId = String(rawId.dropFirst("youtube:".count))
        } else if !rawId.isEmpty {
            videoId = rawId
        } else {
            return nil
        }
        guard !videoId.isEmpty else { return nil }

        let title = (obj["title"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "Track"
        let artist = (obj["artist"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "Artist"

        let rawAlbum = (obj["album"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines)
        let album: String?
        if let a = rawAlbum, !a.isEmpty, a != "null", a.caseInsensitiveCompare("YouTube Music") != .orderedSame {
            album = a
        } else {
            album = nil
        }

        let artwork = ((obj["thumbnail"] as? String) ?? (obj["artworkUrl"] as? String))
            .flatMap { val -> String? in
                let trimmed = val.trimmingCharacters(in: .whitespacesAndNewlines)
                return (!trimmed.isEmpty && trimmed != "null") ? trimmed : nil
            }

        let duration = doubleValue(obj["duration"]) ?? doubleValue(obj["durationSec"]) ?? 0

        return Track(
            id: "youtube:\(videoId)",
            videoId: videoId,
            title: title,
            artist: artist,
            album: album,
            durationSec: duration,
            artworkUrl: artwork
        )
    }

    // MARK: - Helpers

    private func generateRoomCode() -> String {
        let alphabet = Array("ABCDEFGHJKLMNPQRSTUVWXYZ23456789")
        return String((0..<6).compactMap { _ in alphabet.randomElement() })
    }

    private func sanitizeDisplayName(_ raw: String) -> String {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? AetherConfig.deviceDisplayName : trimmed
    }

    private func doubleValue(_ raw: Any?) -> Double? {
        if let d = raw as? Double { return d }
        if let i = raw as? Int { return Double(i) }
        if let n = raw as? NSNumber { return n.doubleValue }
        if let s = raw as? String { return Double(s) }
        return nil
    }

    private func int64Value(_ raw: Any?) -> Int64? {
        if let i = raw as? Int64 { return i }
        if let i = raw as? Int { return Int64(i) }
        if let n = raw as? NSNumber { return n.int64Value }
        if let s = raw as? String { return Int64(s) }
        return nil
    }

    private func boolValue(_ raw: Any?) -> Bool? {
        if let b = raw as? Bool { return b }
        if let n = raw as? NSNumber { return n.boolValue }
        return nil
    }
}
