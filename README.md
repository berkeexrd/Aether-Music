# Aether Music

Cross-platform native music streaming ecosystem with **Windows PC (Pure Rust)**, **Android (Kotlin / Jetpack Compose)**, and **iOS (SwiftUI / AVFoundation)** clients — powered by direct YouTube Music InnerTube streaming and **Supabase** cloud sync.

Zero Python, zero Node.js, zero WebView.

---

## Platforms & Tech Stack

| Platform | Stack | Output |
|----------|-------|--------|
| **Windows PC** | Pure Rust — `eframe` / `egui`, `rodio`, `symphonia`, `reqwest` (rustls), `rusqlite`, Windows WASAPI | Single standalone `aether-music.exe` |
| **Android** | Native Kotlin, Jetpack Compose, Material 3, Media3 ExoPlayer & Transformer, OkHttp | `app-debug.apk` / release APK |
| **iOS** | Native Swift 5.9+, SwiftUI (iOS 17+), `AVAudioEngine`, `AVFoundation`, `MediaPlayer` (0 external dependencies) | `AetherMusic-iOS-unsigned.ipa` (Xcode / GitHub Actions) |
| **Cloud & Realtime** | Supabase Auth, PostgreSQL REST, Storage (`profile-media`), Realtime Channels | Shared across all 3 platforms |

---

## Key Features

- **Direct YouTube Music Streaming** — Native InnerTube client (`visitor_id` session bootstrapping + multi-client stream fallback) with zero external server required.
- **Cross-Platform Cloud Library (Supabase)** — Accounts, profiles & avatars, liked songs, recently played history, cloud playlists, public/private visibility, invite codes, and playlist collaborators stay synced across PC, Android, and iOS.
- **Cross-Device Resume & Connect** — Real-time device presence, remote playback control, and instant playback transfer between PC and mobile (Spotify Connect-style), plus **Jam** group listening rooms.
- **Audiophile Playback Engine** — Gapless/crossfade mixing, 10-band equalizer with presets, disk audio caching, seamless Radio mode, WASAPI output device switching (PC), lock-screen & Dynamic Island / notification controls (mobile).
- **Synced Lyrics & Video Canvas** — Time-synced lyrics (`LRCLIB`) with full-screen interactive view and muted looping Video Canvas backgrounds.
- **Share Studio (Android & iOS)** — Export 9:16 cards and animated **MP4 Video Canvas Stories** with real playback/lyric progress bars, frosted editorial lyrics, and Aether branding for Instagram Stories, Snapchat, WhatsApp, and Gallery.
- **Local Music & Desktop Extras (PC)** — Import local audio folders (`lofty` metadata), Discord Rich Presence, collapsible Spotify-style sidebar, and Turkish / English UI.

---

## Repository Layout

```text
.
├── Cargo.toml                 # Pure Rust desktop app manifest
├── build.rs                   # Windows icon & resource embedding
├── assets/                    # App icons, SVG icon set, fonts
├── src/                       # Windows PC client (Pure Rust)
│   ├── main.rs
│   ├── app.rs                 # App shell, navigation, player bar, modals
│   ├── core/                  # InnerTube, Supabase, Realtime, Audio Engine, Cache, SQLite, WASAPI, Discord RPC
│   ├── pages/                 # Home, Search, Discover, Library, Playlist/Album/Artist, Profile, Settings
│   └── ui/                    # Custom theme, typography, animations, widgets, SVG icons
├── android/                   # Android client (Kotlin + Jetpack Compose)
│   └── app/src/main/java/com/aether/music/mobile/
│       ├── audio/             # PlayerController, PlaybackService, EQ, Cache, Connect, Jam
│       ├── data/              # InnerTubeClient, SupabaseClient, MusicRepository, LocalLibraryStore
│       └── ui/                # Screens, NowPlaying, VideoCanvas, Share Studio & MP4 Exporter
├── ios/                       # iOS client (SwiftUI + AVFoundation, iOS 17+)
│   ├── project.yml            # XcodeGen spec
│   ├── AetherMusic.xcodeproj/ # Ready-to-open Xcode project
│   └── AetherMusic/
│       ├── App/               # AppViewModel, ContentView, AetherMusicApp
│       ├── Audio/             # AetherAudioEngine (dual-deck + EQ), AudioCacheManager
│       ├── Core/              # Config, Models, Localization (TR/EN)
│       ├── Data/              # InnerTubeClient, SupabaseClient, MusicRepository, LocalLibraryStore
│       ├── Realtime/          # ConnectManager, JamManager
│       └── UI/                # Theme, Screens, NowPlaying, VideoCanvas, Share Studio & MP4 Exporter
└── .github/workflows/
    └── ios-build.yml          # Automated macOS-15 Xcode build -> unsigned .ipa artifact
```

---

## Building

### 1. Windows PC (Rust)

Requires [Rust](https://rustup.rs/) (`1.77+`).

```powershell
cargo build --release
# Output: target\release\aether-music.exe
```

### 2. Android (Gradle)

Requires JDK 17 and Android SDK (`compileSdk 35`, `minSdk 26`).

```powershell
cd android
gradle assembleDebug
# Output: android\app\build\outputs\apk\debug\app-debug.apk
```

### 3. iOS (Xcode / GitHub Actions)

- **Automated CI (Recommended on Windows):** Every push to `ios/` or manual trigger on the **Build Aether Music iOS (.ipa)** workflow in GitHub Actions builds an ARM64 Release archive on `macos-15` and uploads `AetherMusic-iOS-unsigned.ipa` (installable via AltStore, SideStore, Sideloadly, or TrollStore).
- **On macOS:** Open `ios/AetherMusic.xcodeproj` in Xcode 16+, select your Apple Developer team under *Signing & Capabilities*, and run on an iOS 17+ device.

---

## Configuration

Optional `.env` overrides (never committed — excluded by `.gitignore`):

```env
VITE_SUPABASE_URL=https://your-project.supabase.co
VITE_SUPABASE_PUBLISHABLE_KEY=your-publishable-key
```
