import Foundation
import UIKit

enum AetherConfig {
    static var supabaseUrl: String {
        let raw = (Bundle.main.object(forInfoDictionaryKey: "AETHER_SUPABASE_URL") as? String)
            ?? ProcessInfo.processInfo.environment["VITE_SUPABASE_URL"]
            ?? ""
        return raw.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "/"))
    }

    static var supabaseKey: String {
        let raw = (Bundle.main.object(forInfoDictionaryKey: "AETHER_SUPABASE_KEY") as? String)
            ?? ProcessInfo.processInfo.environment["VITE_SUPABASE_PUBLISHABLE_KEY"]
            ?? ""
        return raw.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    static var supabaseWsHost: String {
        supabaseUrl
            .replacingOccurrences(of: "https://", with: "")
            .replacingOccurrences(of: "http://", with: "")
            .trimmingCharacters(in: CharacterSet(charactersIn: "/"))
    }

    static var realtimeWebSocketURL: URL {
        let host = supabaseWsHost
        if !host.isEmpty,
           let url = URL(string: "wss://\(host)/realtime/v1/websocket?apikey=\(supabaseKey)&vsn=1.0.0") {
            return url
        }
        return URL(string: "wss://localhost/realtime/v1/websocket")!
    }

    static let webUserAgent = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    static let visionOsUserAgent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
    static let androidVrUserAgent = "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip"

    static var deviceId: String {
        let key = "aether.ios.device_id"
        if let existing = UserDefaults.standard.string(forKey: key), !existing.isEmpty {
            return existing
        }
        let fresh = "ios-\(UUID().uuidString.replacingOccurrences(of: "-", with: "").prefix(8).lowercased())"
        UserDefaults.standard.set(fresh, forKey: key)
        return fresh
    }

    @MainActor
    static var deviceDisplayName: String {
        let name = UIDevice.current.name.trimmingCharacters(in: .whitespacesAndNewlines)
        return name.isEmpty ? "Aether iPhone" : name
    }
}
