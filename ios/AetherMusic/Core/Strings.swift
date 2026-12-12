import Foundation

struct UiStrings: Sendable {
    let navHome: String
    let navSearch: String
    let navLibrary: String
    let navProfile: String
    let greetingMorning: String
    let greetingAfternoon: String
    let greetingEvening: String
    let greetingNight: String
    let moodAll: String
    let moodTurkish: String
    let moodChill: String
    let moodWorkout: String
    let moodFocus: String
    let newReleases: String
    let trending: String
    let popular: String
    let recommended: String
    let stationsTitle: String
    let mightLikeTitle: String
    let recentlyPlayed: String
    let yourPlaylists: String
    let searchPlaceholder: String
    let recentSearches: String
    let clearAll: String
    let browseGenres: String
    let browseGenresSubtitle: String
    let topResult: String
    let songs: String
    let albums: String
    let artists: String
    let noResults: String
    let likedSongs: String
    let createPlaylist: String
    let importPlaylist: String
    let joinByCode: String
    let playlistNamePlaceholder: String
    let importUrlPlaceholder: String
    let inviteCodePlaceholder: String
    let play: String
    let shuffle: String
    let startRadio: String
    let addToQueue: String
    let addToPlaylist: String
    let shareCard: String
    let openArtist: String
    let delete: String
    let cancel: String
    let save: String
    let create: String
    let nowPlaying: String
    let videoCanvas: String
    let lyrics: String
    let noLyricsFound: String
    let queue: String
    let emptyQueue: String
    let equalizer: String
    let bassBoost: String
    let mixNext: String
    let devicesAndJam: String
    let airplayOutput: String
    let cloudDevices: String
    let noOtherDevices: String
    let playHere: String
    let transferHere: String
    let transferTo: String
    let listeningOn: String
    let pausedOn: String
    let listenTogether: String
    let createRoom: String
    let joinRoom: String
    let leaveRoom: String
    let roomCode: String
    let copyCode: String
    let settings: String
    let audioQuality: String
    let crossfade: String
    let autoplay: String
    let automix: String
    let showVideoCanvas: String
    let cacheTitle: String
    let clearCache: String
    let language: String
    let signIn: String
    let signUp: String
    let signOut: String
    let editProfile: String
    let friendActivity: String
    let searchUsers: String
    let follow: String
    let following: String
    let shareStudio: String
    let selectLyricsPrompt: String
    let addLyricsOptional: String
    let savedToPhotos: String
    let linkCopied: String

    static func `for`(_ lang: AppLanguage) -> UiStrings {
        switch lang {
        case .tr:
            return UiStrings(
                navHome: "Ana Sayfa",
                navSearch: "Ara",
                navLibrary: "Kitaplığın",
                navProfile: "Profil",
                greetingMorning: "Günaydın",
                greetingAfternoon: "İyi günler",
                greetingEvening: "İyi akşamlar",
                greetingNight: "İyi geceler",
                moodAll: "Tümü",
                moodTurkish: "Türkçe",
                moodChill: "Rahatlatıcı",
                moodWorkout: "Antrenman",
                moodFocus: "Odaklanma",
                newReleases: "Yeni Çıkanlar",
                trending: "Şu An Trend",
                popular: "Popüler",
                recommended: "Önerilenler",
                stationsTitle: "Dinlediklerine göre önerilen istasyonlar",
                mightLikeTitle: "Bunları da sevebilirsin",
                recentlyPlayed: "Son Çalınanlar",
                yourPlaylists: "Çalma listelerin",
                searchPlaceholder: "Şarkı, albüm veya sanatçı ara...",
                recentSearches: "Son Aramalar",
                clearAll: "Tümünü Temizle",
                browseGenres: "Türlere Göz At",
                browseGenresSubtitle: "Ruh haline veya tarza göre keşfet",
                topResult: "En İyi Sonuç",
                songs: "Şarkılar",
                albums: "Albümler",
                artists: "Sanatçılar",
                noResults: "Sonuç bulunamadı",
                likedSongs: "Beğenilen Şarkılar",
                createPlaylist: "Yeni Liste",
                importPlaylist: "İçe Aktar",
                joinByCode: "Kodla Katıl",
                playlistNamePlaceholder: "Çalma listesi adı",
                importUrlPlaceholder: "Spotify veya YouTube liste linki yapıştır...",
                inviteCodePlaceholder: "6 haneli davet kodu",
                play: "Çal",
                shuffle: "Karışık",
                startRadio: "Şarkı Radyosu",
                addToQueue: "Sıraya Ekle",
                addToPlaylist: "Listeye Ekle",
                shareCard: "Paylaş (Hikaye / Söz Kartı)",
                openArtist: "Sanatçıya Git",
                delete: "Sil",
                cancel: "Vazgeç",
                save: "Kaydet",
                create: "Oluştur",
                nowPlaying: "ŞİMDİ ÇALIYOR",
                videoCanvas: "VİDEO CANVAS",
                lyrics: "Şarkı Sözleri",
                noLyricsFound: "Bu şarkı için söz bulunamadı",
                queue: "Çalma Sırası",
                emptyQueue: "Sırada şarkı yok",
                equalizer: "Ekolayzır",
                bassBoost: "Bas Güçlendirme",
                mixNext: "Sonrakine Mixle",
                devicesAndJam: "Cihazlar & Birlikte Dinle",
                airplayOutput: "Ses Çıkışı (AirPlay / Bluetooth)",
                cloudDevices: "Aether Connect Cihazların",
                noOtherDevices: "Başka aktif cihaz bulunamadı",
                playHere: "Burada Çal",
                transferHere: "Burada",
                transferTo: "Aktar",
                listeningOn: "üzerinde çalıyor",
                pausedOn: "Duraklatıldı",
                listenTogether: "Birlikte Dinle (Jam)",
                createRoom: "Oda Kur",
                joinRoom: "Odaya Katıl",
                leaveRoom: "Odadan Ayrıl",
                roomCode: "Oda Kodu",
                copyCode: "Kodu Kopyala",
                settings: "Ayarlar",
                audioQuality: "Ses Kalitesi",
                crossfade: "Yumuşak Geçiş (Crossfade)",
                autoplay: "Otomatik Oynatma",
                automix: "Akıllı Geçiş (Automix)",
                showVideoCanvas: "Video Canvas Göster",
                cacheTitle: "Ses Önbelleği",
                clearCache: "Önbelleği Temizle",
                language: "Dil",
                signIn: "Giriş Yap",
                signUp: "Kayıt Ol",
                signOut: "Çıkış Yap",
                editProfile: "Profili Düzenle",
                friendActivity: "Arkadaş Aktivitesi",
                searchUsers: "Kullanıcı ara...",
                follow: "Takip Et",
                following: "Takip Ediliyor",
                shareStudio: "Paylaşım Stüdyosu",
                selectLyricsPrompt: "Paylaşılacak Satırları Seç",
                addLyricsOptional: "Hikayeye Söz Ekle (Opsiyonel)",
                savedToPhotos: "Fotoğraflara kaydedildi",
                linkCopied: "Şarkı linki kopyalandı"
            )
        case .en:
            return UiStrings(
                navHome: "Home",
                navSearch: "Search",
                navLibrary: "Library",
                navProfile: "Profile",
                greetingMorning: "Good morning",
                greetingAfternoon: "Good afternoon",
                greetingEvening: "Good evening",
                greetingNight: "Good night",
                moodAll: "All",
                moodTurkish: "Turkish",
                moodChill: "Chill",
                moodWorkout: "Workout",
                moodFocus: "Focus",
                newReleases: "New Releases",
                trending: "Trending Now",
                popular: "Popular",
                recommended: "Recommended",
                stationsTitle: "Stations based on your listening",
                mightLikeTitle: "You might also like",
                recentlyPlayed: "Recently Played",
                yourPlaylists: "Your playlists",
                searchPlaceholder: "Search songs, albums, artists...",
                recentSearches: "Recent Searches",
                clearAll: "Clear All",
                browseGenres: "Browse Genres",
                browseGenresSubtitle: "Explore by mood or vibe",
                topResult: "Top Result",
                songs: "Songs",
                albums: "Albums",
                artists: "Artists",
                noResults: "No results found",
                likedSongs: "Liked Songs",
                createPlaylist: "New Playlist",
                importPlaylist: "Import",
                joinByCode: "Join by Code",
                playlistNamePlaceholder: "Playlist name",
                importUrlPlaceholder: "Paste Spotify or YouTube playlist link...",
                inviteCodePlaceholder: "6-character invite code",
                play: "Play",
                shuffle: "Shuffle",
                startRadio: "Song Radio",
                addToQueue: "Add to Queue",
                addToPlaylist: "Add to Playlist",
                shareCard: "Share (Story / Lyrics Card)",
                openArtist: "Go to Artist",
                delete: "Delete",
                cancel: "Cancel",
                save: "Save",
                create: "Create",
                nowPlaying: "NOW PLAYING",
                videoCanvas: "VIDEO CANVAS",
                lyrics: "Lyrics",
                noLyricsFound: "No lyrics found for this track",
                queue: "Queue",
                emptyQueue: "Queue is empty",
                equalizer: "Equalizer",
                bassBoost: "Bass Boost",
                mixNext: "Mix Next",
                devicesAndJam: "Devices & Listen Together",
                airplayOutput: "Audio Output (AirPlay / Bluetooth)",
                cloudDevices: "Your Aether Connect Devices",
                noOtherDevices: "No other active devices found",
                playHere: "Play Here",
                transferHere: "Here",
                transferTo: "Transfer",
                listeningOn: "listening on",
                pausedOn: "Paused",
                listenTogether: "Listen Together (Jam)",
                createRoom: "Create Room",
                joinRoom: "Join Room",
                leaveRoom: "Leave Room",
                roomCode: "Room Code",
                copyCode: "Copy Code",
                settings: "Settings",
                audioQuality: "Audio Quality",
                crossfade: "Crossfade",
                autoplay: "Autoplay",
                automix: "Automix",
                showVideoCanvas: "Show Video Canvas",
                cacheTitle: "Audio Cache",
                clearCache: "Clear Cache",
                language: "Language",
                signIn: "Sign In",
                signUp: "Sign Up",
                signOut: "Sign Out",
                editProfile: "Edit Profile",
                friendActivity: "Friend Activity",
                searchUsers: "Search users...",
                follow: "Follow",
                following: "Following",
                shareStudio: "Share Studio",
                selectLyricsPrompt: "Select Lyrics Lines",
                addLyricsOptional: "Add Lyric Quote (Optional)",
                savedToPhotos: "Saved to Photos",
                linkCopied: "Track link copied"
            )
        }
    }
}
