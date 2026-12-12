package com.aether.music.mobile.data

enum class AudioQuality(val apiValue: String, val labelTr: String, val labelEn: String, val maxBitrateKbps: Int) {
    LOW("low", "Veri Tasarrufu • 64 kbps", "Data Saver • 64 kbps", 72),
    NORMAL("normal", "Normal • 128 kbps", "Normal • 128 kbps", 145),
    HIGH("high", "Yüksek • 256 kbps", "High • 256 kbps", 260),
    BEST("best", "Çok Yüksek • Maksimum", "Very High • Max", 1000)
}

enum class BackendMode {
    HYBRID,
    STANDALONE,
    PC_BACKEND
}

enum class AppLanguage(val code: String, val displayName: String) {
    TR("tr", "Türkçe"),
    EN("en", "English")
}

enum class RepeatMode {
    OFF,
    ALL,
    ONE
}

enum class EqPreset(
    val id: String,
    val labelTr: String,
    val labelEn: String,
    val bandsDb: List<Float>
) {
    FLAT("flat", "Düz (Flat)", "Flat", listOf(0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f)),
    BASS_BOOST("bass_boost", "Bas Güçlü", "Bass Boost", listOf(7f, 6f, 4.5f, 2f, 0f, 0f, 0.5f, 1f, 1.5f, 1.5f)),
    VOCAL("vocal", "Vokal", "Vocal Boost", listOf(-2f, -1.5f, 0f, 2f, 4f, 4.5f, 3.5f, 1.5f, 0f, -1f)),
    TREBLE("treble", "Tiz Netlik", "Treble", listOf(0f, 0f, 0f, 0f, 0.5f, 2f, 4f, 5.5f, 6.5f, 6f)),
    CLUB("club", "Kulüp / Dans", "Club", listOf(4.5f, 4f, 2.5f, 0f, 1f, 2.5f, 3f, 2f, 3f, 3.5f)),
    ROCK("rock", "Rock", "Rock", listOf(4f, 3f, 1.5f, 0f, -1.5f, 0.5f, 2.5f, 4f, 4.5f, 4f)),
    POP("pop", "Pop", "Pop", listOf(-1f, 1.5f, 3f, 4f, 2.5f, 0f, -1f, 1.5f, 2.5f, 3f)),
    ACOUSTIC("acoustic", "Akustik", "Acoustic", listOf(3f, 2.5f, 1f, 0.5f, 1.5f, 2f, 2.5f, 3f, 2f, 1.5f)),
    LATE_NIGHT("late_night", "Gece Modu", "Late Night", listOf(3f, 2f, 1f, 0f, 0.5f, 1.5f, 1f, 0f, -1f, -1.5f)),
    CUSTOM("custom", "Özel", "Custom", listOf(0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f))
}

val EQ_FREQUENCIES_HZ = listOf(32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000)

data class Track(
    val id: String,
    val videoId: String,
    val title: String,
    val artist: String,
    val album: String? = null,
    val albumId: String? = null,
    val artistId: String? = null,
    val durationSec: Double = 0.0,
    val artworkUrl: String? = null
)

data class AlbumItem(
    val id: String,
    val title: String,
    val artist: String,
    val artistId: String? = null,
    val artworkUrl: String? = null,
    val year: String? = null,
    val trackCount: Int = 0,
    val description: String? = null
)

data class ArtistItem(
    val id: String,
    val name: String,
    val artworkUrl: String? = null,
    val subtitle: String? = null
)

data class HomeFeed(
    val quickPicks: List<Track> = emptyList(),
    val trending: List<AlbumItem> = emptyList(),
    val newReleases: List<AlbumItem> = emptyList(),
    val popular: List<AlbumItem> = emptyList(),
    val recommended: List<AlbumItem> = emptyList(),
    val sourceLabel: String = "Standalone"
)

data class SearchResults(
    val query: String,
    val tracks: List<Track> = emptyList(),
    val albums: List<AlbumItem> = emptyList(),
    val artists: List<ArtistItem> = emptyList()
)

data class AlbumDetail(
    val album: AlbumItem,
    val tracks: List<Track>
)

data class ArtistDetail(
    val artist: ArtistItem,
    val tracks: List<Track>,
    val albums: List<AlbumItem>,
    val bio: String? = null
)

data class GenreCategory(
    val id: String,
    val nameTr: String,
    val nameEn: String,
    val query: String,
    val colorHex: Long
)

data class PlaylistCollaborator(
    val userId: String,
    val username: String,
    val displayName: String,
    val avatarColor: String = "#7c5cff",
    val avatarUrl: String? = null,
    val role: String = "viewer"
)

data class PlaylistModel(
    val id: String,
    val name: String,
    val description: String? = null,
    val tracks: List<Track> = emptyList(),
    val updatedAtMs: Long = System.currentTimeMillis(),
    val ownerId: String? = null,
    val ownerName: String? = null,
    val isPublic: Boolean = true,
    val inviteCode: String? = null,
    val role: String = "owner",
    val collaborators: List<PlaylistCollaborator> = emptyList()
)

data class ImportedPlaylistResult(
    val playlist: PlaylistModel,
    val source: String,
    val totalFound: Int,
    val matchedCount: Int
)

data class LyricLine(
    val timeMs: Long,
    val text: String
)

data class LyricsResult(
    val synced: List<LyricLine> = emptyList(),
    val plain: String? = null,
    val instrumental: Boolean = false
)

data class PlayerAudioSettings(
    val audioQuality: AudioQuality = AudioQuality.HIGH,
    val crossfadeSeconds: Int = 4,
    val automix: Boolean = true,
    val autoplay: Boolean = true,
    val normalizeVolume: Boolean = true,
    val eqEnabled: Boolean = false,
    val eqPreset: EqPreset = EqPreset.FLAT,
    val eqBands: List<Float> = EqPreset.FLAT.bandsDb,
    val bassBoost: Boolean = false,
    val cacheEnabled: Boolean = true,
    val cacheMaxGb: Int = 7,
    val backendMode: BackendMode = BackendMode.STANDALONE,
    val backendUrl: String = "",
    val language: AppLanguage = AppLanguage.TR
)

data class UserProfile(
    val displayName: String = "Aether",
    val handle: String = "@aether",
    val bio: String = "",
    val avatarUri: String? = null,
    val totalPlays: Int = 0,
    val totalMinutes: Int = 0
)

data class TopArtistStat(
    val name: String,
    val artistId: String?,
    val artworkUrl: String?,
    val trackCount: Int
)

data class AuthAccountSession(
    val token: String,
    val refreshToken: String = "",
    val expiresAtMs: Long = 0L,
    val userId: String,
    val username: String,
    val displayName: String,
    val bio: String? = null,
    val avatarColor: String = "#7c5cff",
    val avatarUrl: String? = null,
    val likedCount: Int = 0,
    val playlistsCount: Int = 0,
    val followersCount: Int = 0,
    val followingCount: Int = 0
)

data class SignUpOutcome(
    val session: AuthAccountSession?,
    val confirmationRequired: Boolean,
    val infoMessage: String? = null
)

data class FriendActivity(
    val id: String,
    val username: String,
    val displayName: String,
    val avatarColor: String = "#7c5cff",
    val avatarUrl: String? = null,
    val lastTrackTitle: String? = null,
    val lastTrackArtist: String? = null,
    val lastVideoId: String? = null,
    val isFollowing: Boolean = false
)

data class AndroidAudioOutput(
    val id: Int,
    val name: String,
    val kindLabel: String,
    val isBluetooth: Boolean,
    val isWired: Boolean,
    val isActive: Boolean
)

data class ConnectDeviceInfo(
    val deviceId: String,
    val name: String,
    val kind: String,
    val track: Track? = null,
    val positionSec: Double = 0.0,
    val playing: Boolean = false
)

enum class JamStatus {
    IDLE,
    CONNECTING,
    CONNECTED,
    ERROR
}

data class JamMember(
    val id: String,
    val name: String,
    val joinedAtMs: Long = 0L,
    val isHost: Boolean = false
)

data class JamRoom(
    val code: String,
    val hostId: String,
    val track: Track? = null,
    val positionSec: Double = 0.0,
    val playing: Boolean = false,
    val members: List<JamMember> = emptyList()
)

data class ResolvedStream(
    val url: String,
    val userAgent: String,
    val mimeType: String,
    val bitrateBps: Int,
    val durationMs: Long = 0L,
    val fromBackend: Boolean = false
)

val DEFAULT_GENRES = listOf(
    GenreCategory("turkish", "Türkçe Pop & Rock", "Turkish Hits", "turkish pop rock hits", 0xFFE11D48),
    GenreCategory("pop", "Pop", "Pop", "pop hits top charts", 0xFF7C5CFF),
    GenreCategory("hiphop", "Hip-Hop & Rap", "Hip-Hop & Rap", "rap hip hop hits", 0xFFEA580C),
    GenreCategory("electronic", "Elektronik", "Electronic", "electronic dance club mix", 0xFF0284C7),
    GenreCategory("chill", "Chill & Lo-Fi", "Chill & Lo-Fi", "chill lofi beats relax", 0xFF0D9488),
    GenreCategory("rock", "Rock & Alternatif", "Rock & Alt", "rock alternative classics", 0xFFB91C1C),
    GenreCategory("rnb", "R&B & Soul", "R&B & Soul", "rnb soul hits", 0xFF9333EA),
    GenreCategory("workout", "Spor & Enerji", "Workout", "workout gym energy mix", 0xFFD97706),
    GenreCategory("focus", "Odaklanma", "Focus", "deep focus ambient instrumental", 0xFF2563EB),
    GenreCategory("arabesk", "Akustik & Duygusal", "Acoustic & Mood", "turkish acoustic slow hits", 0xFF4F46E5)
)
