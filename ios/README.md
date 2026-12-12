# Aether Music — Native iOS (SwiftUI / iOS 17+)

100% saf Swift 5.9+ ve Apple sistem kütüphaneleriyle (`SwiftUI`, `AVFoundation`, `AVKit`, `MediaPlayer`, `CoreImage`, `Photos`, `PhotosUI`) yazılmış, sıfır harici paket bağımlılığı olan yerel iOS uygulaması.

## Özellikler (PC & Android ile %100 Eşit)
- **Gerçek YouTube Music Akışı:** `FEmusic_home` (+ continuation), `FEmusic_explore` ve `FEmusic_charts` + temiz 48-byte `visitor_id` ile 403'süz anında akış.
- **Arka Plan & Kilit Ekranı Ses Motoru:** `AVAudioSession (.playback)` + çift deck `AVAudioEngine` yumuşak Crossfade / Mix Next + donanım hızlandırmalı **10 Bantlı Ekolayzır (`AVAudioUnitEQ`)** + Bas Güçlendirme + Kilit Ekranı / Denetim Merkezi (`MPNowPlayingInfoCenter` / `MPRemoteCommandCenter`) + yerel LRU disk önbelleği.
- **Canlı Video Canvas:** `AVPlayerLayer` + `AVPlayerLooper` sessiz tam ekran dikey döngü; sabit Topic / Art Track şarkılarda otomatik gerçek hareketli H.264 klip/canlı performans bulucu.
- **Spotify Tarzı Paylaşım Stüdyosu:** `1080×1350` Şarkı Kartı, 1–5 satır seçilebilir Şarkı Sözü Kartı, `1080×1920` 9:16 Canvas Hikaye + 6 renk teması + tek dokunuşla **Instagram Hikaye**, **Snapchat**, **WhatsApp**, **Fotoğraflara Kaydet**, Link Kopyala ve sistem paylaşımı.
- **Spotify Connect Canlı Kontrol & Birlikte Dinle (Jam):** Supabase Realtime (`URLSessionWebSocketTask`) ile PC ↔ Android ↔ iOS arası canlı çalma gösterimi, uzaktan Duraklat/Devam/Sonraki kontrolü, tek tıkla **"Burada Çal"** devralma, aktarım ve oda kodlu Jam.
- **Bulut Kütüphane & Sosyal:** Supabase giriş/kayıt, beğeniler, son çalınanlar + kaldığı saniyeden cihazlar arası devam etme, çalma listeleri (oluştur, Spotify/YouTube içe aktar, davet koduyla katıl), arkadaş aktivitesi, kullanıcı arama & takip, gizlilik dostu profil (e-posta gizli).
- **Kesintisiz Radyo & Arama Geçmişi:** Çalan şarkıyı başa sarmadan sıraya radyo ekleme; tek tek (`×`) ve toplu arama geçmişi silme; 12 Türkçe/global kategori kartı.

## Kurulum & Derleme

### 1. Mac + Xcode (Doğrudan Çalıştırma)
1. `ios/AetherMusic.xcodeproj` dosyasını Xcode 15/16+ ile açın (veya `cd ios && xcodegen generate`).
2. **Signing & Capabilities** sekmesinden kendi Apple ID / Team hesabınızı seçin.
3. iPhone veya iOS Simulator seçip **Run (`⌘R`)** tuşuna basın.

### 2. Mac Olmadan GitHub Actions ile `.ipa` Derleme
1. Repoyu GitHub'a push ettiğinizde `.github/workflows/ios-build.yml` iş akışını **Actions → Build Aether Music iOS (.ipa) → Run workflow** ile tetikleyin.
2. `macos-15` üzerinde otomatik olarak `AetherMusic-iOS-unsigned.ipa` üretilir ve Artifact olarak indirilebilir.
3. İndirdiğiniz `.ipa` dosyasını **Sideloadly**, **AltStore** veya **TrollStore** ile iPhone'unuza kurabilirsiniz.
