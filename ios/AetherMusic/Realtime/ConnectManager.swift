import Combine
import Foundation

@MainActor
final class ConnectManager: ObservableObject {

    // MARK: - Published State

    @Published var devices: [ConnectDeviceInfo] = []
    @Published var isConnected: Bool = false

    // MARK: - Callbacks

    var playbackProvider: (() -> (track: Track?, positionSec: Double, playing: Bool))?
    var onIncomingTransfer: ((_ track: Track, _ positionSec: Double, _ playing: Bool) -> Void)?
    var onIncomingRemoteCommand: ((_ action: String, _ positionSec: Double) -> Void)?

    // MARK: - Identity

    let deviceId: String = AetherConfig.deviceId

    // MARK: - Socket & Protocol State

    private var webSocketTask: URLSessionWebSocketTask?
    private var receiveTask: Task<Void, Never>?
    private var heartbeatTask: Task<Void, Never>?
    private var reconnectTask: Task<Void, Never>?

    private var activeUserId: String?
    private var topic: String?
    private var joinRef: String?
    private var isJoined: Bool = false
    private var refSequence: UInt64 = 1
    private var reconnectAttempt: Int = 0
    private var connectionToken: UInt64 = 0

    private var presenceDevices: [String: ConnectDeviceInfo] = [:]

    // MARK: - Lifecycle

    deinit {
        receiveTask?.cancel()
        heartbeatTask?.cancel()
        reconnectTask?.cancel()
        webSocketTask?.cancel(with: .normalClosure, reason: nil)
    }

    // MARK: - Public API

    func syncUser(_ userId: String?) {
        let cleaned = userId?.trimmingCharacters(in: .whitespacesAndNewlines)
        let nextUid = (cleaned?.isEmpty == false) ? cleaned : nil

        if nextUid == activeUserId && webSocketTask != nil {
            return
        }

        disconnect()
        activeUserId = nextUid
        if let uid = nextUid {
            reconnectAttempt = 0
            connect(userId: uid)
        }
    }

    func disconnect() {
        connectionToken &+= 1
        reconnectTask?.cancel()
        reconnectTask = nil
        heartbeatTask?.cancel()
        heartbeatTask = nil
        receiveTask?.cancel()
        receiveTask = nil

        webSocketTask?.cancel(with: .normalClosure, reason: nil)
        webSocketTask = nil

        activeUserId = nil
        topic = nil
        joinRef = nil
        isJoined = false
        isConnected = false
        reconnectAttempt = 0
        presenceDevices.removeAll()
        devices = []
    }

    func updatePresence() {
        guard let uid = activeUserId else { return }
        guard let ws = webSocketTask, let ch = topic else {
            connect(userId: uid)
            return
        }
        guard isJoined else { return }
        sendPresence(on: ws, topic: ch)
    }

    func transferTo(targetDeviceId: String, track: Track, positionSec: Double) -> Bool {
        guard let ws = webSocketTask, let ch = topic, isJoined else { return false }

        let inner: [String: Any] = [
            "targetDeviceId": targetDeviceId,
            "fromDeviceId": deviceId,
            "track": trackToJSON(track),
            "position": positionSec,
            "playing": true
        ]
        let payload: [String: Any] = [
            "type": "broadcast",
            "event": "transfer",
            "payload": inner
        ]
        sendFrame(on: ws, topic: ch, event: "broadcast", payload: payload)
        return true
    }

    @discardableResult
    func sendRemoteCommand(targetDeviceId: String, action: String, positionSec: Double = 0) -> Bool {
        guard let ws = webSocketTask, let ch = topic, isJoined else { return false }

        let inner: [String: Any] = [
            "targetDeviceId": targetDeviceId,
            "fromDeviceId": deviceId,
            "action": action,
            "position": positionSec
        ]
        let payload: [String: Any] = [
            "type": "broadcast",
            "event": "remote_cmd",
            "payload": inner
        ]
        sendFrame(on: ws, topic: ch, event: "broadcast", payload: payload)
        return true
    }

    func takeOverFrom(_ device: ConnectDeviceInfo) {
        guard let track = device.track else { return }
        sendRemoteCommand(targetDeviceId: device.deviceId, action: "pause", positionSec: 0)
        onIncomingTransfer?(track, device.positionSec, true)
    }

    // MARK: - Connection & Receive Loop

    private func connect(userId: String) {
        tearDownSocketOnly()

        connectionToken &+= 1
        let myToken = connectionToken
        let chTopic = "realtime:aether-connect-\(userId)"
        topic = chTopic
        isJoined = false
        isConnected = false

        let ws = URLSession.shared.webSocketTask(with: AetherConfig.realtimeWebSocketURL)
        webSocketTask = ws
        ws.resume()

        let joinPayload: [String: Any] = [
            "config": [
                "broadcast": ["self": false],
                "presence": [
                    "key": deviceId,
                    "enabled": true
                ]
            ]
        ]
        joinRef = sendFrame(on: ws, topic: chTopic, event: "phx_join", payload: joinPayload)

        startHeartbeat(token: myToken, ws: ws)
        startReceiveLoop(token: myToken, ws: ws, chTopic: chTopic)
    }

    private func tearDownSocketOnly() {
        heartbeatTask?.cancel()
        heartbeatTask = nil
        receiveTask?.cancel()
        receiveTask = nil
        webSocketTask?.cancel(with: .normalClosure, reason: nil)
        webSocketTask = nil
        isJoined = false
        isConnected = false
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
                    self.handleSocketClosed(token: token)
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

    private func handleSocketClosed(token: UInt64) {
        guard connectionToken == token else { return }
        tearDownSocketOnly()

        guard let uid = activeUserId else { return }
        let delaySec = min(30.0, 2.0 * pow(1.8, Double(reconnectAttempt)))
        reconnectAttempt = min(reconnectAttempt + 1, 8)

        reconnectTask?.cancel()
        reconnectTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: UInt64(delaySec * 1_000_000_000))
            guard !Task.isCancelled,
                  let self,
                  self.activeUserId == uid,
                  self.webSocketTask == nil else {
                return
            }
            self.connect(userId: uid)
        }
    }

    // MARK: - Phoenix Frame Handling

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
            let status = payload["status"] as? String
            if replyRef == joinRef && status == "ok" && !isJoined {
                isJoined = true
                isConnected = true
                reconnectAttempt = 0
                sendPresence(on: ws, topic: chTopic)
            }

        case "presence_state":
            presenceDevices.removeAll()
            for dev in extractDevices(from: payload) {
                presenceDevices[dev.deviceId] = dev
            }
            publishDevicesSnapshot()

        case "presence_diff":
            if let leaves = payload["leaves"] as? [String: Any] {
                for (key, value) in leaves {
                    presenceDevices.removeValue(forKey: key)
                    if let entry = value as? [String: Any],
                       let metas = entry["metas"] as? [[String: Any]],
                       let did = metas.first?["deviceId"] as? String {
                        presenceDevices.removeValue(forKey: did)
                    }
                }
            }
            if let joins = payload["joins"] as? [String: Any] {
                for dev in extractDevices(from: joins) {
                    presenceDevices[dev.deviceId] = dev
                }
            }
            publishDevicesSnapshot()

        case "broadcast":
            let bEvent = payload["event"] as? String ?? ""
            guard let inner = payload["payload"] as? [String: Any] else { return }
            let target = inner["targetDeviceId"] as? String ?? ""
            guard target == deviceId else { return }

            if bEvent == "transfer" {
                guard let trackObj = inner["track"] as? [String: Any],
                      let track = parseTrack(from: trackObj) else {
                    return
                }
                let pos = doubleValue(inner["position"]) ?? 0
                let playing = boolValue(inner["playing"]) ?? true
                onIncomingTransfer?(track, pos, playing)
            } else if bEvent == "remote_cmd" {
                let action = inner["action"] as? String ?? ""
                let pos = doubleValue(inner["position"]) ?? 0
                if !action.isEmpty {
                    onIncomingRemoteCommand?(action, pos)
                }
            }

        case "phx_error", "phx_close":
            handleSocketClosed(token: connectionToken)

        default:
            break
        }
    }

    private func sendPresence(on ws: URLSessionWebSocketTask, topic ch: String) {
        let playback = playbackProvider?() ?? (track: nil, positionSec: 0, playing: false)
        let trackValue: Any = playback.track.map { trackToJSON($0) } ?? NSNull()

        let meta: [String: Any] = [
            "deviceId": deviceId,
            "name": AetherConfig.deviceDisplayName,
            "kind": "mobile",
            "track": trackValue,
            "position": playback.positionSec,
            "playing": playback.playing,
            "lastSeen": Int64(Date().timeIntervalSince1970 * 1000)
        ]

        let payload: [String: Any] = [
            "type": "presence",
            "event": "track",
            "payload": meta
        ]
        sendFrame(on: ws, topic: ch, event: "presence", payload: payload)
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

    // MARK: - Presence & Track Serialization

    private func publishDevicesSnapshot() {
        devices = presenceDevices.values.sorted { lhs, rhs in
            if lhs.playing != rhs.playing {
                return lhs.playing && !rhs.playing
            }
            let cmp = lhs.name.localizedCaseInsensitiveCompare(rhs.name)
            if cmp != .orderedSame {
                return cmp == .orderedAscending
            }
            return lhs.deviceId < rhs.deviceId
        }
    }

    private func extractDevices(from map: [String: Any]) -> [ConnectDeviceInfo] {
        var result: [ConnectDeviceInfo] = []
        for (key, rawValue) in map {
            guard let entry = rawValue as? [String: Any],
                  let metas = entry["metas"] as? [[String: Any]],
                  let meta = metas.first else {
                continue
            }

            let did = (meta["deviceId"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? key
            if did.isEmpty || did == deviceId {
                continue
            }

            let name = (meta["name"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "Aether Device"
            let kind = (meta["kind"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? "desktop"
            let parsedTrack = (meta["track"] as? [String: Any]).flatMap(parseTrack(from:))
            let positionSec = doubleValue(meta["position"]) ?? 0
            let playing = boolValue(meta["playing"]) ?? false

            result.append(
                ConnectDeviceInfo(
                    deviceId: did,
                    name: name,
                    kind: kind,
                    track: parsedTrack,
                    positionSec: positionSec,
                    playing: playing
                )
            )
        }
        return result
    }

    private func trackToJSON(_ track: Track) -> [String: Any] {
        var dict: [String: Any] = [
            "id": track.id,
            "videoId": track.videoId,
            "title": track.title,
            "artist": track.artist,
            "album": track.album ?? "",
            "duration": track.durationSec,
            "source": "youtube"
        ]
        if let artwork = track.artworkUrl {
            dict["artworkUrl"] = artwork
        }
        if let albumId = track.albumId {
            dict["albumId"] = albumId
        }
        if let artistId = track.artistId {
            dict["artistId"] = artistId
        }
        return dict
    }

    private func parseTrack(from obj: [String: Any]) -> Track? {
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

        let artwork = ((obj["artworkUrl"] as? String) ?? (obj["thumbnail"] as? String))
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
            albumId: obj["albumId"] as? String,
            artistId: obj["artistId"] as? String,
            durationSec: duration,
            artworkUrl: artwork
        )
    }

    private func doubleValue(_ raw: Any?) -> Double? {
        if let d = raw as? Double { return d }
        if let i = raw as? Int { return Double(i) }
        if let n = raw as? NSNumber { return n.doubleValue }
        if let s = raw as? String { return Double(s) }
        return nil
    }

    private func boolValue(_ raw: Any?) -> Bool? {
        if let b = raw as? Bool { return b }
        if let n = raw as? NSNumber { return n.boolValue }
        return nil
    }
}
