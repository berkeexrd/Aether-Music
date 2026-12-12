import Foundation

// MARK: - Enums

enum AudioQuality: String, Codable, CaseIterable, Identifiable, Sendable {
    case low
    case normal
    case high
    case best

    var id: String { rawValue }
    var apiValue: String { rawValue }

    var maxBitrateKbps: Int {
        switch self {
        case .low: return 72
        case .normal: return 145
        case .high: return 260
        case .best: return 1000
        }
    }

    func label(for lang: AppLanguage) -> String {
        switch (self, lang) {
        case (.low, .tr): return "Veri Tasarrufu • 64 kbps"
        case (.normal, .tr): return "Normal • 128 kbps"
        case (.high, .tr): return "Yüksek • 256 kbps"
        case (.best, .tr): return "Çok Yüksek • Maksimum"
        case (.low, .en): return "Data Saver • 64 kbps"
        case (.normal, .en): return "Normal • 128 kbps"
        case (.high, .en): return "High • 256 kbps"
        case (.best, .en): return "Very High • Max"
        }
    }
}

enum AppLanguage: String, Codable, CaseIterable, Identifiable, Sendable {
    case tr
    case en

    var id: String { rawValue }

    var displayName: String {
        switch self {
        case .tr: return "Türkçe"
        case .en: return "English"
        }
    }
}

enum RepeatMode: String, Codable, CaseIterable, Sendable {
    case off
    case all
    case one

    func next() -> RepeatMode {
        switch self {
        case .off: return .all
        case .all: return .one
        case .one: return .off
        }
    }
}

enum EqPreset: String, Codable, CaseIterable, Identifiable, Sendable {
    case flat
    case bassBoost = "bass_boost"
    case vocal
    case treble
    case club
    case rock
    case pop
    case acoustic
    case lateNight = "late_night"
    case custom

    var id: String { rawValue }

    var bandsDb: [Float] {
        switch self {
        case .flat:      return [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        case .bassBoost: return [7, 6, 4.5, 2, 0, 0, 0.5, 1, 1.5, 1.5]
        case .vocal:     return [-2, -1.5, 0, 2, 4, 4.5, 3.5, 1.5, 0, -1]
        case .treble:    return [0, 0, 0, 0, 0.5, 2, 4, 5.5, 6.5, 6]
        case .club:      return [4.5, 4, 2.5, 0, 1, 2.5, 3, 2, 3, 3.5]
        case .rock:      return [4, 3, 1.5, 0, -1.5, 0.5, 2.5, 4, 4.5, 4]
        case .pop:       return [-1, 1.5, 3, 4, 2.5, 0, -1, 1.5, 2.5, 3]
        case .acoustic:  return [3, 2.5, 1, 0.5, 1.5, 2, 2.5, 3, 2, 1.5]
        case .lateNight: return [3, 2, 1, 0, 0.5, 1.5, 1, 0, -1, -1.5]
        case .custom:    return [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        }
    }

    func label(for lang: AppLanguage) -> String {
        switch (self, lang) {
        case (.flat, .tr): return "Düz (Flat)"
        case (.bassBoost, .tr): return "Bas Güçlü"
        case (.vocal, .tr): return "Vokal"
        case (.treble, .tr): return "Tiz Netlik"
        case (.club, .tr): return "Kulüp / Dans"
        case (.rock, .tr): return "Rock"
        case (.pop, .tr): return "Pop"
        case (.acoustic, .tr): return "Akustik"
        case (.lateNight, .tr): return "Gece Modu"
        case (.custom, .tr): return "Özel"
        case (.flat, .en): return "Flat"
        case (.bassBoost, .en): return "Bass Boost"
        case (.vocal, .en): return "Vocal Boost"
        case (.treble, .en): return "Treble"
        case (.club, .en): return "Club"
        case (.rock, .en): return "Rock"
        case (.pop, .en): return "Pop"
        case (.acoustic, .en): return "Acoustic"
        case (.lateNight, .en): return "Late Night"
        case (.custom, .en): return "Custom"
        }
    }
}

let eqFrequenciesHz: [Float] = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]

// MARK: - Core Music Models

struct Track: Codable, Identifiable, Hashable, Sendable {
    let id: String
    let videoId: String
    let title: String
    let artist: String
    var album: String?
    var albumId: String?
    var artistId: String?
    var durationSec: Double
    var artworkUrl: String?
    var lastPosition: Double?
    var lastUpdatedMs: Int64?

    init(
        id: String,
        videoId: String,
        title: String,
        artist: String,
        album: String? = nil,
        albumId: String? = nil,
        artistId: String? = nil,
        durationSec: Double = 0,
        artworkUrl: String? = nil,
        lastPosition: Double? = nil,
        lastUpdatedMs: Int64? = nil
    ) {
        self.id = id
        self.videoId = videoId
        self.title = title
        self.artist = artist
        self.album = album
        self.albumId = albumId
        self.artistId = artistId
        self.durationSec = durationSec
        self.artworkUrl = artworkUrl
        self.lastPosition = lastPosition
        self.lastUpdatedMs = lastUpdatedMs
    }

    var highResArtworkUrl: String? {
        guard let raw = artworkUrl, !raw.isEmpty else { return nil }
        if raw.contains("lh3.googleusercontent.com") || raw.contains("yt3.ggpht.com") {
            let replacedW = raw.replacingOccurrences(
                of: #"=w\d+-h\d+[^&]*"#,
                with: "=w900-h900-l90-rj",
                options: .regularExpression
            )
            if replacedW != raw { return replacedW }
            return raw.replacingOccurrences(
                of: #"=s\d+[^&]*"#,
                with: "=s900",
                options: .regularExpression
            )
        }
        return raw
    }

    var cleanAlbumDisplay: String {
        guard let a = album?.trimmingCharacters(in: .whitespacesAndNewlines),
              !a.isEmpty,
              a.caseInsensitiveCompare("YouTube Music") != .orderedSame else {
            return artist
        }
        return a
    }
}

struct AlbumItem: Codable, Identifiable, Hashable, Sendable {
    let id: String
    let title: String
    let artist: String
    var artistId: String?
    var artworkUrl: String?
    var year: String?
    var trackCount: Int
    var description: String?

    init(
        id: String,
        title: String,
        artist: String,
        artistId: String? = nil,
        artworkUrl: String? = nil,
        year: String? = nil,
        trackCount: Int = 0,
        description: String? = nil
    ) {
        self.id = id
        self.title = title
        self.artist = artist
        self.artistId = artistId
        self.artworkUrl = artworkUrl
        self.year = year
        self.trackCount = trackCount
        self.description = description
    }
}

struct ArtistItem: Codable, Identifiable, Hashable, Sendable {
    let id: String
    let name: String
    var artworkUrl: String?
    var subtitle: String?
}

struct HomeFeed: Codable, Sendable {
    var quickPicks: [Track] = []
    var trending: [AlbumItem] = []
    var newReleases: [AlbumItem] = []
    var popular: [AlbumItem] = []
    var recommended: [AlbumItem] = []
    var stations: [AlbumItem] = []
    var recommendedTracks: [Track] = []
}

struct SearchResults: Sendable {
    let query: String
    var tracks: [Track] = []
    var albums: [AlbumItem] = []
    var artists: [ArtistItem] = []
}

struct AlbumDetail: Sendable {
    let album: AlbumItem
    let tracks: [Track]
}

struct ArtistDetail: Sendable {
    let artist: ArtistItem
    let tracks: [Track]
    let albums: [AlbumItem]
    var bio: String?
}

struct GenreCategory: Identifiable, Hashable, Sendable {
    let id: String
    let nameTr: String
    let nameEn: String
    let subtitleTr: String
    let subtitleEn: String
    let query: String
    let colorHex: UInt32
    let color2Hex: UInt32
    let sfSymbol: String

    func name(for lang: AppLanguage) -> String { lang == .tr ? nameTr : nameEn }
    func subtitle(for lang: AppLanguage) -> String { lang == .tr ? subtitleTr : subtitleEn }
}

let defaultGenres: [GenreCategory] = [
    GenreCategory(id: "turkish", nameTr: "Türkçe Pop", nameEn: "Turkish Pop", subtitleTr: "Semicenk, Mabel Matiz, Tarkan", subtitleEn: "Semicenk, Mabel Matiz, Tarkan", query: "Türkçe Pop Hit Şarkılar", colorHex: 0xE11D48, color2Hex: 0x7C3AED, sfSymbol: "sparkles"),
    GenreCategory(id: "turkish-rap", nameTr: "Türkçe Rap & Trap", nameEn: "Turkish Rap", subtitleTr: "Blok3, Lvbel C5, Motive, Sagopa", subtitleEn: "Blok3, Lvbel C5, Motive, Sagopa", query: "Türkçe Rap Trap Hit", colorHex: 0xF97316, color2Hex: 0xDC2626, sfSymbol: "mic.fill"),
    GenreCategory(id: "arabesk", nameTr: "Arabesk & Efkar", nameEn: "Arabesque & Mood", subtitleTr: "Müslüm Gürses, Bergen, Ahiyan", subtitleEn: "Turkish classic emotional hits", query: "Arabesk Damar Türkçe Şarkılar", colorHex: 0xA855F7, color2Hex: 0x3B0764, sfSymbol: "heart.fill"),
    GenreCategory(id: "turkish-rock", nameTr: "Türkçe Rock & Indie", nameEn: "Turkish Rock & Indie", subtitleTr: "Duman, Teoman, Pinhani, Mavi Gri", subtitleEn: "Duman, Teoman, Pinhani", query: "Türkçe Rock Alternatif Indie", colorHex: 0x10B981, color2Hex: 0x0F766E, sfSymbol: "guitars.fill"),
    GenreCategory(id: "nostalji", nameTr: "90'lar & 2000'ler", nameEn: "90s & 2000s", subtitleTr: "Sezen Aksu, Hande Yener, Sertab", subtitleEn: "Timeless Turkish classics", query: "90lar 2000ler Türkçe Pop Klasikleri", colorHex: 0xEAB308, color2Hex: 0xB45309, sfSymbol: "opticaldisc.fill"),
    GenreCategory(id: "chill", nameTr: "Gece & Rahatlatıcı", nameEn: "Chill & Lo-Fi", subtitleTr: "Lo-Fi, akustik ve sakin tınılar", subtitleEn: "Lo-Fi, acoustic & late night", query: "Gece Sakin Akustik Lo-Fi Türkçe", colorHex: 0x06B6D4, color2Hex: 0x1D4ED8, sfSymbol: "headphones"),
    GenreCategory(id: "workout", nameTr: "Antrenman & Enerji", nameEn: "Workout", subtitleTr: "Yüksek tempo, gym ve koşu", subtitleEn: "High energy gym & running", query: "Workout Gym Phonk High Energy", colorHex: 0xEC4899, color2Hex: 0x9F1239, sfSymbol: "flame.fill"),
    GenreCategory(id: "focus", nameTr: "Odaklanma", nameEn: "Focus", subtitleTr: "Enstrümantal, piyano ve ambient", subtitleEn: "Instrumental, piano & ambient", query: "Deep Focus Ambient Instrumental", colorHex: 0x3B82F6, color2Hex: 0x1E3A8A, sfSymbol: "brain.head.profile"),
    GenreCategory(id: "pop", nameTr: "Global Pop", nameEn: "Global Pop", subtitleTr: "The Weeknd, Dua Lipa, Billie Eilish", subtitleEn: "The Weeknd, Dua Lipa, Billie Eilish", query: "Global Pop Hits", colorHex: 0x8B5CF6, color2Hex: 0x4F46E5, sfSymbol: "music.note.list"),
    GenreCategory(id: "hip-hop", nameTr: "Global Hip-Hop", nameEn: "Global Hip-Hop", subtitleTr: "Travis Scott, Drake, Kendrick Lamar", subtitleEn: "Travis Scott, Drake, Kendrick", query: "Hip Hop Rap Classics Hits", colorHex: 0xEF4444, color2Hex: 0x7F1D1D, sfSymbol: "waveform"),
    GenreCategory(id: "electronic", nameTr: "Elektronik & House", nameEn: "Electronic & House", subtitleTr: "Deep House, Melodic Techno, Club", subtitleEn: "Deep House, Melodic Techno", query: "Melodic Techno Deep House Electronic", colorHex: 0x0EA5E9, color2Hex: 0x0369A1, sfSymbol: "dial.high.fill"),
    GenreCategory(id: "rnb", nameTr: "R&B & Soul", nameEn: "R&B & Soul", subtitleTr: "SZA, Frank Ocean, Giveon", subtitleEn: "SZA, Frank Ocean, Giveon", query: "R&B Soul Late Night Vibes", colorHex: 0xC084FC, color2Hex: 0x6B21A8, sfSymbol: "moon.stars.fill")
]

// MARK: - Playlists, Lyrics, Canvas & Streams

struct PlaylistCollaborator: Codable, Identifiable, Hashable, Sendable {
    var id: String { userId }
    let userId: String
    let username: String
    let displayName: String
    var avatarColor: String = "#7c5cff"
    var avatarUrl: String?
    var role: String = "viewer"
}

struct PlaylistModel: Codable, Identifiable, Hashable, Sendable {
    let id: String
    var name: String
    var description: String?
    var tracks: [Track] = []
    var updatedAtMs: Int64 = Int64(Date().timeIntervalSince1970 * 1000)
    var ownerId: String?
    var ownerName: String?
    var isPublic: Bool = true
    var inviteCode: String?
    var role: String = "owner"
    var collaborators: [PlaylistCollaborator] = []

    var artworkUrl: String? {
        tracks.first?.artworkUrl
    }
}

struct ImportedPlaylistResult: Sendable {
    let playlist: PlaylistModel
    let source: String
    let totalFound: Int
    let matchedCount: Int
}

struct LyricLine: Codable, Identifiable, Hashable, Sendable {
    var id: String { "\(timeMs)-\(text)" }
    let timeMs: Int64
    let text: String
}

struct LyricsResult: Codable, Sendable {
    var synced: [LyricLine] = []
    var plain: String?
    var instrumental: Bool = false

    var selectableLines: [String] {
        if !synced.isEmpty {
            return synced.map { $0.text.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
        }
        return (plain ?? "")
            .components(separatedBy: .newlines)
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
    }

    var isEmpty: Bool {
        synced.isEmpty && (plain?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ?? true)
    }
}

struct CanvasMedia: Sendable {
    let videoId: String
    let videoUrl: String?
    let userAgent: String
    let artworkUrl: String?
}

struct ResolvedStream: Sendable {
    let url: String
    let userAgent: String
    let mimeType: String
    let bitrateBps: Int
    let durationMs: Int64
}

// MARK: - Settings, Account, Social & Realtime

struct PlayerAudioSettings: Codable, Equatable, Sendable {
    var audioQuality: AudioQuality = .high
    var crossfadeSeconds: Int = 4
    var automix: Bool = true
    var autoplay: Bool = true
    var normalizeVolume: Bool = true
    var eqEnabled: Bool = false
    var eqPreset: EqPreset = .flat
    var eqBands: [Float] = EqPreset.flat.bandsDb
    var bassBoost: Bool = false
    var cacheEnabled: Bool = true
    var cacheMaxGb: Int = 7
    var canvasEnabled: Bool = true
    var language: AppLanguage = .tr
}

struct SavedPlaybackState: Codable, Sendable {
    var queue: [Track]
    var currentIndex: Int
    var positionSec: Double
    var updatedAtMs: Int64
}

struct TopArtistStat: Identifiable, Hashable, Sendable {
    var id: String { artistId ?? name }
    let name: String
    let artistId: String?
    let artworkUrl: String?
    let trackCount: Int
}

struct AuthAccountSession: Codable, Equatable, Sendable {
    var token: String
    var refreshToken: String = ""
    var expiresAtMs: Int64 = 0
    var userId: String
    var username: String
    var displayName: String
    var bio: String?
    var avatarColor: String = "#7c5cff"
    var avatarUrl: String?
    var bannerUrl: String?
    var likedCount: Int = 0
    var playlistsCount: Int = 0
    var followersCount: Int = 0
    var followingCount: Int = 0
}

struct SignUpOutcome: Sendable {
    let session: AuthAccountSession?
    let confirmationRequired: Bool
    let infoMessage: String?
}

struct FriendActivity: Codable, Identifiable, Hashable, Sendable {
    let id: String
    let username: String
    let displayName: String
    var avatarColor: String = "#7c5cff"
    var avatarUrl: String?
    var lastTrackTitle: String?
    var lastTrackArtist: String?
    var lastVideoId: String?
    var lastArtworkUrl: String?
    var isFollowing: Bool = false
}

struct ConnectDeviceInfo: Identifiable, Hashable, Sendable {
    var id: String { deviceId }
    let deviceId: String
    let name: String
    let kind: String
    var track: Track?
    var positionSec: Double
    var playing: Bool
}

enum JamStatus: String, Sendable {
    case idle
    case connecting
    case connected
    case error
}

struct JamMember: Identifiable, Hashable, Sendable {
    let id: String
    let name: String
    var joinedAtMs: Int64 = 0
    var isHost: Bool = false
}

struct JamRoom: Sendable {
    let code: String
    var hostId: String
    var track: Track?
    var positionSec: Double = 0
    var playing: Bool = false
    var members: [JamMember] = []
}

// MARK: - Home Shortcuts & Share Studio

enum HomeShortcutKind: Hashable, Sendable {
    case likedSongs
    case playlist(id: String)
    case artist(id: String?, name: String)
    case station(id: String)
    case track(Track)
}

struct HomeShortcut: Identifiable, Hashable, Sendable {
    let id: String
    let title: String
    let artworkUrl: String?
    let kind: HomeShortcutKind
}

enum ShareMode: String, CaseIterable, Identifiable, Sendable {
    case track
    case lyrics
    case story

    var id: String { rawValue }

    func label(for lang: AppLanguage) -> String {
        switch (self, lang) {
        case (.track, .tr): return "Şarkı Kartı"
        case (.lyrics, .tr): return "Söz Kartı"
        case (.story, .tr): return "Canvas Hikaye"
        case (.track, .en): return "Track Card"
        case (.lyrics, .en): return "Lyrics Card"
        case (.story, .en): return "Canvas Story"
        }
    }
}

enum ShareCardTheme: String, CaseIterable, Identifiable, Sendable {
    case album
    case midnight
    case emerald
    case crimson
    case obsidian
    case frost

    var id: String { rawValue }

    var isLight: Bool { self == .frost }

    var primaryHex: UInt32 {
        switch self {
        case .album: return 0x4F38C9
        case .midnight: return 0x6B4EFF
        case .emerald: return 0x15803D
        case .crimson: return 0xBE123C
        case .obsidian: return 0x23232E
        case .frost: return 0xF4F6FA
        }
    }

    var secondaryHex: UInt32 {
        switch self {
        case .album: return 0x141122
        case .midnight: return 0x120F24
        case .emerald: return 0x071A12
        case .crimson: return 0x1F0910
        case .obsidian: return 0x09090D
        case .frost: return 0xD9DFEC
        }
    }

    func label(for lang: AppLanguage) -> String {
        switch (self, lang) {
        case (.album, .tr): return "Albüm"
        case (.midnight, .tr): return "Gece"
        case (.emerald, .tr): return "Zümrüt"
        case (.crimson, .tr): return "Kızıl"
        case (.obsidian, .tr): return "Siyah"
        case (.frost, .tr): return "Açık"
        case (.album, .en): return "Album"
        case (.midnight, .en): return "Midnight"
        case (.emerald, .en): return "Emerald"
        case (.crimson, .en): return "Crimson"
        case (.obsidian, .en): return "Obsidian"
        case (.frost, .en): return "Light"
        }
    }
}
