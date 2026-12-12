import AVFoundation
import CoreGraphics
import CoreImage
import Foundation
import Photos
import QuartzCore
import UIKit

enum ShareCardRenderer {

    // MARK: - Palette Resolution

    static func resolvePalette(theme: ShareCardTheme, albumAccent: UIColor) -> (top: UIColor, bottom: UIColor) {
        if theme != .album {
            return (uiColor(hex: theme.primaryHex), uiColor(hex: theme.secondaryHex))
        }
        var r: CGFloat = 0.31
        var g: CGFloat = 0.22
        var b: CGFloat = 0.79
        var a: CGFloat = 1.0
        if !albumAccent.getRed(&r, green: &g, blue: &b, alpha: &a) {
            var white: CGFloat = 0.3
            albumAccent.getWhite(&white, alpha: &a)
            r = white
            g = white
            b = white
        }
        let vibrant = UIColor(
            red: min(0.96, r * 0.92 + 0.06),
            green: min(0.96, g * 0.92 + 0.06),
            blue: min(0.96, b * 0.92 + 0.06),
            alpha: 1.0
        )
        let dark = UIColor(
            red: r * 0.24,
            green: g * 0.24,
            blue: b * 0.28,
            alpha: 1.0
        )
        return (vibrant, dark)
    }

    static func hexString(from color: UIColor) -> String {
        var r: CGFloat = 0
        var g: CGFloat = 0
        var b: CGFloat = 0
        var a: CGFloat = 0
        if color.getRed(&r, green: &g, blue: &b, alpha: &a) {
            return String(
                format: "#%02X%02X%02X",
                Int((r * 255).rounded().clamped(to: 0...255)),
                Int((g * 255).rounded().clamped(to: 0...255)),
                Int((b * 255).rounded().clamped(to: 0...255))
            )
        }
        return "#4F38C9"
    }

    static func uiColor(hex: UInt32, alpha: CGFloat = 1.0) -> UIColor {
        let r = CGFloat((hex >> 16) & 0xFF) / 255.0
        let g = CGFloat((hex >> 8) & 0xFF) / 255.0
        let b = CGFloat(hex & 0xFF) / 255.0
        return UIColor(red: r, green: g, blue: b, alpha: alpha)
    }

    private static func appLogoImage() -> UIImage? {
        UIImage(named: "AetherLogo")
    }

    private static func editorialFont(size: CGFloat, weight: UIFont.Weight, rounded: Bool = false) -> UIFont {
        let base = UIFont.systemFont(ofSize: size, weight: weight)
        if rounded, let descriptor = base.fontDescriptor.withDesign(.rounded) {
            return UIFont(descriptor: descriptor, size: size)
        }
        return base
    }

    // MARK: - Artwork Loader

    static func loadArtworkImage(urlString: String?) async -> UIImage? {
        guard let raw = urlString, !raw.isEmpty else { return nil }
        let hiRes = upgradeArtworkURL(raw)
        guard let url = URL(string: hiRes) else { return nil }

        var request = URLRequest(url: url, cachePolicy: .returnCacheDataElseLoad, timeoutInterval: 12)
        request.setValue(AetherConfig.webUserAgent, forHTTPHeaderField: "User-Agent")

        do {
            let (data, response) = try await URLSession.shared.data(for: request)
            if let http = response as? HTTPURLResponse, !(200...299).contains(http.statusCode) {
                return nil
            }
            return UIImage(data: data)
        } catch {
            return nil
        }
    }

    // MARK: - 1. Track Share Card (1080 x 1350)

    static func renderTrackCard(
        track: Track,
        artwork: UIImage?,
        theme: ShareCardTheme,
        albumAccent: UIColor,
        progressSec: Double = 0,
        durationSec: Double = 0
    ) -> UIImage {
        let size = CGSize(width: 1080, height: 1350)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1.0
        format.opaque = true

        let (topCol, botCol) = resolvePalette(theme: theme, albumAccent: albumAccent)
        let inkPrimary = theme.isLight
            ? UIColor(red: 18/255, green: 18/255, blue: 26/255, alpha: 1)
            : UIColor.white
        let inkSecondary = theme.isLight
            ? UIColor(red: 24/255, green: 24/255, blue: 34/255, alpha: 0.70)
            : UIColor(red: 240/255, green: 242/255, blue: 255/255, alpha: 0.75)

        return UIGraphicsImageRenderer(size: size, format: format).image { ctx in
            let cg = ctx.cgContext

            // Studio diagonal gradient backdrop
            drawGradientBackdrop(cg: cg, size: size, top: topCol, bottom: botCol, isLight: theme.isLight)

            // Elevated glass container
            let cardRect = CGRect(x: 92, y: 108, width: size.width - 184, height: size.height - 226)
            let cardFill = theme.isLight
                ? UIColor(white: 1.0, alpha: 0.93)
                : UIColor(red: 14/255, green: 14/255, blue: 22/255, alpha: 0.59)
            let cardStroke = theme.isLight
                ? UIColor(white: 0.0, alpha: 0.15)
                : UIColor(white: 1.0, alpha: 0.17)
            drawRoundedCard(cg: cg, rect: cardRect, radius: 54, fill: cardFill, stroke: cardStroke)

            // Large centered artwork (sized cleanly so 2-line titles + real progress bar never collide)
            let effectiveDur = durationSec > 0 ? durationSec : track.durationSec
            let showProgress = effectiveDur > 0
            let artSize: CGFloat = showProgress ? 700 : 744
            let artRect = CGRect(
                x: (size.width - artSize) / 2.0,
                y: cardRect.minY + (showProgress ? 54 : 64),
                width: artSize,
                height: artSize
            )
            drawRoundedArtwork(cg: cg, image: artwork, rect: artRect, radius: 34, fallbackColor: topCol)

            // Title & Artist
            let textX = artRect.minX + 4
            let textW = artSize - 8
            let titleTop = artRect.maxY + (showProgress ? 36 : 46)
            let titleBottom = drawWrappedText(
                track.title,
                in: CGRect(x: textX, y: titleTop, width: textW, height: 130),
                font: editorialFont(size: 48, weight: .heavy),
                color: inkPrimary,
                maxLines: 2,
                lineSpacing: 4
            )
            let artistMaxY = showProgress ? (cardRect.maxY - 196) : (cardRect.maxY - 122)
            let artistY = min(titleBottom + 8, artistMaxY)
            _ = drawWrappedText(
                track.artist,
                in: CGRect(x: textX, y: artistY, width: textW, height: 46),
                font: editorialFont(size: 33, weight: .semibold),
                color: inkSecondary,
                maxLines: 1,
                lineSpacing: 2
            )

            // Real progress bar + exact m:ss timestamps when duration is known
            if showProgress {
                let clampedPos = min(max(progressSec, 0), effectiveDur)
                let fraction = CGFloat(clampedPos / effectiveDur).clamped(to: 0.0...1.0)
                drawProgressBar(
                    cg: cg,
                    x: textX,
                    y: cardRect.maxY - 142,
                    width: artSize - 8,
                    fraction: fraction,
                    progressSec: clampedPos,
                    durationSec: effectiveDur,
                    fgColor: inkPrimary,
                    labelColor: inkSecondary
                )
            }

            // Real Aether logo brand footer
            drawLogoBrandFooter(
                cg: cg,
                x: textX,
                centerY: cardRect.maxY - 56,
                width: artSize - 8,
                inkPrimary: inkPrimary,
                inkSecondary: inkSecondary,
                isLight: theme.isLight
            )
        }
    }

    // MARK: - 2. Lyrics Share Card (1080 x 1350)

    static func renderLyricsCard(
        track: Track,
        selectedLines: [String],
        artwork: UIImage?,
        theme: ShareCardTheme,
        albumAccent: UIColor
    ) -> UIImage {
        let size = CGSize(width: 1080, height: 1350)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1.0
        format.opaque = true

        let (primaryCol, deepCol) = resolvePalette(theme: theme, albumAccent: albumAccent)
        let inkPrimary = theme.isLight
            ? UIColor(red: 16/255, green: 16/255, blue: 24/255, alpha: 1)
            : UIColor.white
        let inkSecondary = theme.isLight
            ? UIColor(red: 22/255, green: 22/255, blue: 32/255, alpha: 0.72)
            : UIColor(red: 245/255, green: 245/255, blue: 255/255, alpha: 0.78)

        return UIGraphicsImageRenderer(size: size, format: format).image { ctx in
            let cg = ctx.cgContext

            // Outer ambient backdrop
            let outerTop = theme.isLight
                ? UIColor(red: 222/255, green: 228/255, blue: 240/255, alpha: 1)
                : UIColor(red: 12/255, green: 12/255, blue: 18/255, alpha: 1)
            let outerBot = theme.isLight
                ? UIColor(red: 198/255, green: 206/255, blue: 222/255, alpha: 1)
                : UIColor(red: 6/255, green: 6/255, blue: 10/255, alpha: 1)
            drawGradientBackdrop(cg: cg, size: size, top: outerTop, bottom: outerBot, isLight: theme.isLight)

            // Central Spotify-grade Lyrics Card with gradient fill + soft elevation shadow
            let cardRect = CGRect(x: 76, y: 110, width: size.width - 152, height: size.height - 220)
            let cardPath = UIBezierPath(roundedRect: cardRect, cornerRadius: 56)

            cg.saveGState()
            cg.setShadow(offset: CGSize(width: 0, height: 22), blur: 48, color: UIColor.black.withAlphaComponent(0.55).cgColor)
            cg.addPath(cardPath.cgPath)
            cg.setFillColor(primaryCol.cgColor)
            cg.fillPath()
            cg.restoreGState()

            cg.saveGState()
            cg.addPath(cardPath.cgPath)
            cg.clip()
            drawLinearGradient(
                cg: cg,
                colors: [primaryCol.cgColor, deepCol.cgColor],
                start: CGPoint(x: cardRect.minX, y: cardRect.minY),
                end: CGPoint(x: cardRect.maxX, y: cardRect.maxY)
            )
            cg.restoreGState()

            // Crisp hairline border
            let strokeColor = theme.isLight
                ? UIColor.black.withAlphaComponent(0.14)
                : UIColor.white.withAlphaComponent(0.18)
            cg.saveGState()
            cg.addPath(cardPath.cgPath)
            cg.setStrokeColor(strokeColor.cgColor)
            cg.setLineWidth(2.5)
            cg.strokePath()
            cg.restoreGState()

            // Header: Artwork + Track Title + Artist
            let pad: CGFloat = 70
            let artRect = CGRect(x: cardRect.minX + pad, y: cardRect.minY + pad, width: 124, height: 124)
            drawRoundedArtwork(cg: cg, image: artwork, rect: artRect, radius: 22, fallbackColor: deepCol)

            let headTextX = artRect.maxX + 28
            let headTextW = max(200, cardRect.maxX - pad - headTextX)
            let titleEnd = drawWrappedText(
                track.title,
                in: CGRect(x: headTextX, y: artRect.minY + 14, width: headTextW, height: 52),
                font: editorialFont(size: 38, weight: .heavy),
                color: inkPrimary,
                maxLines: 1,
                lineSpacing: 2
            )
            _ = drawWrappedText(
                track.artist,
                in: CGRect(x: headTextX, y: titleEnd + 6, width: headTextW, height: 40),
                font: editorialFont(size: 29, weight: .semibold),
                color: inkSecondary,
                maxLines: 1,
                lineSpacing: 2
            )

            // Editorial auto-fitting Lyrics block (1..5 lines, zero clipping)
            let cleanedLines = selectedLines
                .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                .filter { !$0.isEmpty }
                .prefix(5)
            let displayLines = cleanedLines.isEmpty
                ? [track.title, track.artist]
                : Array(cleanedLines)
            let joined = displayLines.joined(separator: "\n")
            let totalChars = joined.count

            let startFontSize: CGFloat
            if displayLines.count <= 2 && totalChars < 75 {
                startFontSize = 64
            } else if displayLines.count <= 3 && totalChars < 130 {
                startFontSize = 56
            } else if displayLines.count <= 4 && totalChars < 190 {
                startFontSize = 48
            } else {
                startFontSize = 41
            }

            let bodyTop = artRect.maxY + 72
            let bodyMaxH = (cardRect.maxY - 148) - bodyTop
            let bodyRect = CGRect(
                x: cardRect.minX + pad,
                y: bodyTop,
                width: cardRect.width - pad * 2,
                height: bodyMaxH
            )
            drawFittedLyricsBlock(
                cg: cg,
                text: joined,
                in: bodyRect,
                startFontSize: startFontSize,
                minFontSize: 28,
                color: inkPrimary
            )

            // Real Aether logo brand footer
            drawLogoBrandFooter(
                cg: cg,
                x: cardRect.minX + pad,
                centerY: cardRect.maxY - 66,
                width: cardRect.width - pad * 2,
                inkPrimary: inkPrimary,
                inkSecondary: inkSecondary,
                isLight: theme.isLight
            )
        }
    }

    // MARK: - 3. Transparent 9:16 Story Overlay (for Live Preview & Moving MP4 Export)

    static func renderStoryOverlayOnly(
        width: Int = 720,
        height: Int = 1280,
        track: Track,
        artwork: UIImage?,
        selectedLines: [String],
        theme: ShareCardTheme,
        albumAccent: UIColor,
        progressSec: Double = 0,
        durationSec: Double = 0
    ) -> UIImage {
        let size = CGSize(width: width, height: height)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1.0
        format.opaque = false

        return UIGraphicsImageRenderer(size: size, format: format).image { ctx in
            let cg = ctx.cgContext
            cg.saveGState()
            cg.scaleBy(x: CGFloat(width) / 1080.0, y: CGFloat(height) / 1920.0)
            drawStoryOverlayOn1080x1920(
                cg: cg,
                track: track,
                artwork: artwork,
                selectedLines: selectedLines,
                theme: theme,
                albumAccent: albumAccent,
                progressSec: progressSec,
                durationSec: durationSec,
                drawVignette: true
            )
            cg.restoreGState()
        }
    }

    // MARK: - 4. Static Vertical 9:16 Canvas Story (1080 x 1920)

    static func renderStoryCanvas(
        track: Track,
        artwork: UIImage?,
        canvasFrame: UIImage?,
        selectedLines: [String],
        theme: ShareCardTheme,
        albumAccent: UIColor,
        progressSec: Double = 0,
        durationSec: Double = 0
    ) -> UIImage {
        let size = CGSize(width: 1080, height: 1920)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1.0
        format.opaque = true

        let (topCol, botCol) = resolvePalette(theme: theme, albumAccent: albumAccent)

        return UIGraphicsImageRenderer(size: size, format: format).image { ctx in
            let cg = ctx.cgContext
            let fullRect = CGRect(origin: .zero, size: size)

            // Full-bleed vertical backdrop (real Video Canvas frame, or soft-blurred Artwork, or rich gradient)
            if let videoFrame = canvasFrame {
                drawAspectFillImage(cg: cg, image: videoFrame, in: fullRect)
            } else if let art = artwork {
                let blurred = blurImageForBackdrop(art, radius: 22) ?? art
                drawAspectFillImage(cg: cg, image: blurred, in: fullRect)
            } else {
                drawGradientBackdrop(cg: cg, size: size, top: topCol, bottom: botCol, isLight: false)
            }

            drawStoryOverlayOn1080x1920(
                cg: cg,
                track: track,
                artwork: artwork,
                selectedLines: selectedLines,
                theme: theme,
                albumAccent: albumAccent,
                progressSec: progressSec,
                durationSec: durationSec,
                drawVignette: true
            )
        }
    }

    private static func drawStoryOverlayOn1080x1920(
        cg: CGContext,
        track: Track,
        artwork: UIImage?,
        selectedLines: [String],
        theme: ShareCardTheme,
        albumAccent: UIColor,
        progressSec: Double,
        durationSec: Double,
        drawVignette: Bool
    ) {
        let size = CGSize(width: 1080, height: 1920)
        let (accentCol, _) = resolvePalette(theme: theme, albumAccent: albumAccent)

        if drawVignette {
            drawStoryVignette(cg: cg, size: size)
        }

        // 1. Editorial Lyrics Box right above the glass music card (zero quotes, frosted glass + vertical accent stripe)
        let cleanLyrics = selectedLines
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
            .prefix(4)
        let cardTop: CGFloat = 1350

        if !cleanLyrics.isEmpty {
            let joined = cleanLyrics.joined(separator: "\n")
            let textW = size.width - 152 - 96 // left stripe/pad 64 + right pad 32 inside 76pt outer inset
            var fontSize: CGFloat = cleanLyrics.count <= 2 ? 50 : (cleanLyrics.count == 3 ? 44 : 39)
            var fittedAttr = NSAttributedString(string: joined)
            var measuredHeight: CGFloat = 0

            while true {
                let paragraph = NSMutableParagraphStyle()
                paragraph.lineSpacing = max(8, fontSize * 0.22)
                paragraph.lineBreakMode = .byWordWrapping

                let shadow = NSShadow()
                shadow.shadowOffset = CGSize(width: 0, height: 3)
                shadow.shadowBlurRadius = 12
                shadow.shadowColor = UIColor.black.withAlphaComponent(0.60)

                let attrs: [NSAttributedString.Key: Any] = [
                    .font: editorialFont(size: fontSize, weight: .heavy, rounded: true),
                    .foregroundColor: UIColor.white,
                    .paragraphStyle: paragraph,
                    .kern: -0.5,
                    .shadow: shadow
                ]
                fittedAttr = NSAttributedString(string: joined, attributes: attrs)
                let bounds = fittedAttr.boundingRect(
                    with: CGSize(width: textW, height: .greatestFiniteMagnitude),
                    options: [.usesLineFragmentOrigin, .usesFontLeading],
                    context: nil
                )
                measuredHeight = ceil(bounds.height)
                if measuredHeight <= 360 || fontSize <= 30 {
                    break
                }
                fontSize -= 3.0
            }

            let boxPadV: CGFloat = 34
            let boxH = min(430, measuredHeight + boxPadV * 2)
            let boxBottom = cardTop - 36
            let boxTop = max(840, boxBottom - boxH)
            let lyricsBox = CGRect(x: 76, y: boxTop, width: size.width - 152, height: boxBottom - boxTop)

            // Frosted editorial glass box
            drawRoundedCard(
                cg: cg,
                rect: lyricsBox,
                radius: 36,
                fill: UIColor(red: 12/255, green: 12/255, blue: 20/255, alpha: 0.58),
                stroke: UIColor.white.withAlphaComponent(0.18)
            )

            // Left vertical accent stripe
            var ar: CGFloat = 0.48
            var ag: CGFloat = 0.36
            var ab: CGFloat = 1.0
            var aa: CGFloat = 1.0
            accentCol.getRed(&ar, green: &ag, blue: &ab, alpha: &aa)
            let brightStripeColor = UIColor(
                red: min(1.0, ar * 0.65 + 0.35),
                green: min(1.0, ag * 0.65 + 0.35),
                blue: min(1.0, ab * 0.65 + 0.35),
                alpha: 1.0
            )
            let stripeRect = CGRect(
                x: lyricsBox.minX + 28,
                y: lyricsBox.minY + 32,
                width: 9,
                height: max(20, lyricsBox.height - 64)
            )
            cg.saveGState()
            cg.setFillColor(brightStripeColor.cgColor)
            cg.addPath(UIBezierPath(roundedRect: stripeRect, cornerRadius: 4.5).cgPath)
            cg.fillPath()
            cg.restoreGState()

            let textDrawRect = CGRect(
                x: lyricsBox.minX + 64,
                y: lyricsBox.minY + boxPadV,
                width: textW,
                height: max(40, lyricsBox.height - boxPadV * 2)
            )
            cg.saveGState()
            cg.clip(to: textDrawRect)
            fittedAttr.draw(
                with: textDrawRect,
                options: [.usesLineFragmentOrigin, .usesFontLeading, .truncatesLastVisibleLine],
                context: nil
            )
            cg.restoreGState()
        }

        // 2. Floating Frosted Glass Music Card in Instagram/Snapchat safe lower-third zone
        let cardRect = CGRect(x: 76, y: cardTop, width: size.width - 152, height: 318)
        drawRoundedCard(
            cg: cg,
            rect: cardRect,
            radius: 44,
            fill: UIColor(red: 14/255, green: 14/255, blue: 22/255, alpha: 0.80),
            stroke: UIColor.white.withAlphaComponent(0.24)
        )

        let artRect = CGRect(x: cardRect.minX + 38, y: cardRect.minY + 38, width: 242, height: 242)
        drawRoundedArtwork(cg: cg, image: artwork, rect: artRect, radius: 26, fallbackColor: accentCol)

        // Real 54x54 rounded Aether logo badge tucked cleanly in top-right corner of the glass card
        let logoSize: CGFloat = 54
        let logoRect = CGRect(
            x: cardRect.maxX - 34 - logoSize,
            y: cardRect.minY + 34,
            width: logoSize,
            height: logoSize
        )
        if let logo = appLogoImage() {
            drawRoundedArtwork(cg: cg, image: logo, rect: logoRect, radius: 14, fallbackColor: accentCol)
            cg.saveGState()
            cg.setStrokeColor(UIColor.white.withAlphaComponent(0.24).cgColor)
            cg.setLineWidth(1.8)
            cg.addPath(UIBezierPath(roundedRect: logoRect, cornerRadius: 14).cgPath)
            cg.strokePath()
            cg.restoreGState()
        }

        let tx = artRect.maxX + 34
        let titleW = max(180, cardRect.maxX - 106 - tx)
        let fullBarW = max(180, cardRect.maxX - 38 - tx)

        let tEnd = drawWrappedText(
            track.title,
            in: CGRect(x: tx, y: artRect.minY + 12, width: titleW, height: 112),
            font: editorialFont(size: 42, weight: .heavy),
            color: .white,
            maxLines: 2,
            lineSpacing: 3
        )
        let artistY = min(tEnd + 6, artRect.maxY - 98)
        _ = drawWrappedText(
            track.artist,
            in: CGRect(x: tx, y: artistY, width: titleW, height: 40),
            font: editorialFont(size: 30, weight: .semibold),
            color: UIColor(red: 228/255, green: 232/255, blue: 248/255, alpha: 0.78),
            maxLines: 1,
            lineSpacing: 2
        )

        // Real live / lyric-snapped progress bar + exact elapsed & total timestamps
        let effectiveDur = durationSec > 0 ? durationSec : (track.durationSec > 0 ? track.durationSec : 180.0)
        let clampedPos = min(max(progressSec, 0), effectiveDur)
        let fraction = CGFloat(clampedPos / effectiveDur).clamped(to: 0.03...0.98)
        drawProgressBar(
            cg: cg,
            x: tx,
            y: artRect.maxY - 46,
            width: fullBarW,
            fraction: fraction,
            progressSec: clampedPos,
            durationSec: effectiveDur,
            fgColor: .white,
            labelColor: UIColor(red: 225/255, green: 228/255, blue: 245/255, alpha: 0.70)
        )
    }

    // MARK: - 5. Moving 9:16 Canvas Story MP4 Export (AVFoundation + CoreAnimation)

    static func exportMovingCanvasStory(
        videoUrl: String,
        userAgent: String,
        overlayImage: UIImage,
        startSec: Double = 15.0,
        durationSec: Double = 8.5
    ) async -> URL? {
        guard !videoUrl.isEmpty,
              let url = URL(string: videoUrl),
              let overlayCG = overlayImage.cgImage else {
            return nil
        }

        let headers: [String: String] = [
            "User-Agent": userAgent.isEmpty ? AetherConfig.webUserAgent : userAgent,
            "Accept-Encoding": "identity"
        ]
        let asset = AVURLAsset(
            url: url,
            options: ["AVURLAssetHTTPHeaderFieldsKey": headers]
        )

        do {
            let assetDuration = try await asset.load(.duration)
            let videoTracks = try await asset.loadTracks(withMediaType: .video)
            guard let sourceTrack = videoTracks.first else {
                return nil
            }

            let totalSec = CMTimeGetSeconds(assetDuration)
            guard totalSec.isFinite && totalSec > 0.6 else {
                return nil
            }

            let actualStart: Double
            let actualDuration: Double
            if totalSec <= durationSec + 0.5 {
                actualStart = 0.0
                actualDuration = min(totalSec, durationSec)
            } else {
                actualStart = min(max(0.0, startSec), max(0.0, totalSec - durationSec - 0.25))
                actualDuration = min(durationSec, totalSec - actualStart)
            }
            guard actualDuration >= 0.5 else { return nil }

            let clipTimeRange = CMTimeRange(
                start: CMTime(seconds: actualStart, preferredTimescale: 600),
                duration: CMTime(seconds: actualDuration, preferredTimescale: 600)
            )

            let composition = AVMutableComposition()
            guard let compVideoTrack = composition.addMutableTrack(
                withMediaType: .video,
                preferredTrackID: kCMPersistentTrackID_Invalid
            ) else {
                return nil
            }
            try compVideoTrack.insertTimeRange(clipTimeRange, of: sourceTrack, at: .zero)

            let naturalSize = try await sourceTrack.load(.naturalSize)
            let preferredTransform = try await sourceTrack.load(.preferredTransform)

            let renderSize = CGSize(width: 720, height: 1280)
            let transformedBounds = CGRect(origin: .zero, size: naturalSize).applying(preferredTransform)
            let displayW = max(1.0, abs(transformedBounds.width))
            let displayH = max(1.0, abs(transformedBounds.height))

            let normalizeTransform = preferredTransform.concatenating(
                CGAffineTransform(translationX: -transformedBounds.origin.x, y: -transformedBounds.origin.y)
            )
            let scale = max(renderSize.width / displayW, renderSize.height / displayH)
            let scaledW = displayW * scale
            let scaledH = displayH * scale
            let tx = (renderSize.width - scaledW) / 2.0
            let ty = (renderSize.height - scaledH) / 2.0
            let finalTransform = normalizeTransform
                .concatenating(CGAffineTransform(scaleX: scale, y: scale))
                .concatenating(CGAffineTransform(translationX: tx, y: ty))

            let videoComposition = AVMutableVideoComposition()
            videoComposition.renderSize = renderSize
            videoComposition.frameDuration = CMTime(value: 1, timescale: 30)

            let instruction = AVMutableVideoCompositionInstruction()
            instruction.timeRange = CMTimeRange(
                start: .zero,
                duration: CMTime(seconds: actualDuration, preferredTimescale: 600)
            )
            let layerInstruction = AVMutableVideoCompositionLayerInstruction(assetTrack: compVideoTrack)
            layerInstruction.setTransform(finalTransform, at: .zero)
            instruction.layerInstructions = [layerInstruction]
            videoComposition.instructions = [instruction]

            let animationTool = await MainActor.run { () -> AVVideoCompositionCoreAnimationTool in
                let frameRect = CGRect(origin: .zero, size: renderSize)
                let parentLayer = CALayer()
                parentLayer.frame = frameRect

                let videoLayer = CALayer()
                videoLayer.frame = frameRect

                let overlayLayer = CALayer()
                overlayLayer.frame = frameRect
                overlayLayer.contents = overlayCG
                overlayLayer.contentsGravity = .resizeAspectFill
                overlayLayer.contentsScale = 1.0
                overlayLayer.masksToBounds = true

                parentLayer.addSublayer(videoLayer)
                parentLayer.addSublayer(overlayLayer)

                return AVVideoCompositionCoreAnimationTool(
                    postProcessingAsVideoLayer: videoLayer,
                    in: parentLayer
                )
            }
            videoComposition.animationTool = animationTool

            let outURL = prepareTempVideoURL()
            try? FileManager.default.removeItem(at: outURL)

            guard let exporter = AVAssetExportSession(
                asset: composition,
                presetName: AVAssetExportPresetHighestQuality
            ) else {
                return nil
            }
            exporter.outputURL = outURL
            exporter.outputFileType = .mp4
            exporter.shouldOptimizeForNetworkUse = true
            exporter.videoComposition = videoComposition

            let timeoutTask = Task {
                try? await Task.sleep(nanoseconds: 22_000_000_000)
                if !Task.isCancelled {
                    exporter.cancelExport()
                }
            }

            await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
                exporter.exportAsynchronously {
                    continuation.resume()
                }
            }
            timeoutTask.cancel()

            if exporter.status == .completed,
               let attrs = try? FileManager.default.attributesOfItem(atPath: outURL.path),
               let fileSize = attrs[.size] as? NSNumber,
               fileSize.int64Value > 24_000 {
                return outURL
            } else {
                try? FileManager.default.removeItem(at: outURL)
                return nil
            }
        } catch {
            return nil
        }
    }

    private static func prepareTempVideoURL() -> URL {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("aether_shared_cards", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)

        if let existing = try? FileManager.default.contentsOfDirectory(
            at: dir,
            includingPropertiesForKeys: [.contentModificationDateKey],
            options: .skipsHiddenFiles
        ) {
            let mp4s = existing.filter { $0.pathExtension.lowercased() == "mp4" }
            if mp4s.count > 3 {
                let sorted = mp4s.sorted { a, b in
                    let da = (try? a.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
                    let db = (try? b.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
                    return da > db
                }
                for stale in sorted.dropFirst(2) {
                    try? FileManager.default.removeItem(at: stale)
                }
            }
        }
        return dir.appendingPathComponent("aether_story_\(Int(Date().timeIntervalSince1970 * 1000)).mp4")
    }

    // MARK: - Direct iOS Sharing Helpers (Image & Video)

    @MainActor
    static func shareToInstagramStory(
        image: UIImage,
        topHex: String,
        bottomHex: String
    ) -> Bool {
        guard let url = URL(string: "instagram-stories://share?source_application=com.aether.music.ios"),
              UIApplication.shared.canOpenURL(url),
              let pngData = image.pngData() else {
            return false
        }

        let isFullBleedStory = image.size.width > 0 && (image.size.height / image.size.width) > 1.5
        var pasteboardItem: [String: Any] = [
            "com.instagram.sharedSticker.backgroundTopColor": topHex,
            "com.instagram.sharedSticker.backgroundBottomColor": bottomHex
        ]
        if isFullBleedStory {
            pasteboardItem["com.instagram.sharedSticker.backgroundImage"] = pngData
        } else {
            pasteboardItem["com.instagram.sharedSticker.stickerImage"] = pngData
        }

        let options: [UIPasteboard.OptionsKey: Any] = [
            .expirationDate: Date().addingTimeInterval(300)
        ]
        UIPasteboard.general.setItems([pasteboardItem], options: options)
        UIApplication.shared.open(url, options: [:], completionHandler: nil)
        return true
    }

    @MainActor
    static func shareVideoToInstagramStory(
        videoURL: URL,
        topHex: String,
        bottomHex: String
    ) -> Bool {
        guard let url = URL(string: "instagram-stories://share?source_application=com.aether.music.ios"),
              UIApplication.shared.canOpenURL(url),
              let videoData = try? Data(contentsOf: videoURL) else {
            return false
        }

        let pasteboardItem: [String: Any] = [
            "com.instagram.sharedSticker.backgroundVideo": videoData,
            "com.instagram.sharedSticker.backgroundTopColor": topHex,
            "com.instagram.sharedSticker.backgroundBottomColor": bottomHex
        ]
        let options: [UIPasteboard.OptionsKey: Any] = [
            .expirationDate: Date().addingTimeInterval(300)
        ]
        UIPasteboard.general.setItems([pasteboardItem], options: options)
        UIApplication.shared.open(url, options: [:], completionHandler: nil)
        return true
    }

    @MainActor
    static func shareToSnapchat(image: UIImage) -> Bool {
        let items: [Any] = writeTempPNG(image: image, prefix: "aether_snap").map { [$0, image] } ?? [image]
        if let snapURL = URL(string: "snapchat://"), UIApplication.shared.canOpenURL(snapURL) {
            presentSystemShareSheet(items: items)
            return true
        }
        presentSystemShareSheet(items: items)
        return false
    }

    @MainActor
    static func shareToWhatsApp(image: UIImage, caption: String) {
        var items: [Any] = []
        if let fileURL = writeTempPNG(image: image, prefix: "aether_wa") {
            items.append(fileURL)
        } else {
            items.append(image)
        }
        if !caption.isEmpty {
            items.append(caption)
        }
        presentSystemShareSheet(items: items)
    }

    @MainActor
    static func presentSystemShareSheet(items: [Any]) {
        guard let presenter = topMostViewController() else { return }
        let activityVC = UIActivityViewController(activityItems: items, applicationActivities: nil)
        if let popover = activityVC.popoverPresentationController {
            popover.sourceView = presenter.view
            popover.sourceRect = CGRect(
                x: presenter.view.bounds.midX,
                y: presenter.view.bounds.maxY - 60,
                width: 1,
                height: 1
            )
            popover.permittedArrowDirections = []
        }
        presenter.present(activityVC, animated: true)
    }

    static func saveToPhotos(image: UIImage) async -> Bool {
        let status = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
        guard status == .authorized || status == .limited else {
            return false
        }
        return await withCheckedContinuation { continuation in
            PHPhotoLibrary.shared().performChanges({
                PHAssetChangeRequest.creationRequestForAsset(from: image)
            }) { success, _ in
                continuation.resume(returning: success)
            }
        }
    }

    static func saveVideoToPhotos(videoURL: URL) async -> Bool {
        let status = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
        guard status == .authorized || status == .limited else {
            return false
        }
        return await withCheckedContinuation { continuation in
            PHPhotoLibrary.shared().performChanges({
                PHAssetChangeRequest.creationRequestForAssetFromVideo(atFileURL: videoURL)
            }) { success, _ in
                continuation.resume(returning: success)
            }
        }
    }

    static func writeTempPNG(image: UIImage, prefix: String = "aether_card") -> URL? {
        guard let data = image.pngData() else { return nil }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("aether_shared_cards", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)

        // Keep temporary share folder lightweight
        if let existing = try? FileManager.default.contentsOfDirectory(
            at: dir,
            includingPropertiesForKeys: [.contentModificationDateKey],
            options: .skipsHiddenFiles
        ) {
            let pngs = existing.filter { $0.pathExtension.lowercased() == "png" }
            if pngs.count > 6 {
                let sorted = pngs.sorted { a, b in
                    let da = (try? a.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
                    let db = (try? b.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate) ?? .distantPast
                    return da > db
                }
                for stale in sorted.dropFirst(5) {
                    try? FileManager.default.removeItem(at: stale)
                }
            }
        }

        let fileURL = dir.appendingPathComponent("\(prefix)_\(Int(Date().timeIntervalSince1970 * 1000)).png")
        do {
            try data.write(to: fileURL, options: .atomic)
            return fileURL
        } catch {
            return nil
        }
    }

    @MainActor
    private static func topMostViewController() -> UIViewController? {
        let scenes = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .filter { $0.activationState == .foregroundActive }
        let root = scenes.first?.windows.first(where: \.isKeyWindow)?.rootViewController
            ?? scenes.first?.windows.first?.rootViewController
        var current = root
        while let presented = current?.presentedViewController {
            current = presented
        }
        return current
    }

    // MARK: - CoreGraphics Drawing Primitives

    private static func drawGradientBackdrop(
        cg: CGContext,
        size: CGSize,
        top: UIColor,
        bottom: UIColor,
        isLight: Bool
    ) {
        drawLinearGradient(
            cg: cg,
            colors: [top.cgColor, bottom.cgColor],
            start: .zero,
            end: CGPoint(x: size.width * 0.85, y: size.height)
        )

        // Subtle atmospheric top-left bloom
        let space = CGColorSpaceCreateDeviceRGB()
        let bloomColor = UIColor.white.withAlphaComponent(isLight ? 0.25 : 0.20).cgColor
        let clearColor = UIColor.white.withAlphaComponent(0.0).cgColor
        if let radial = CGGradient(colorsSpace: space, colors: [bloomColor, clearColor] as CFArray, locations: [0.0, 1.0]) {
            let center = CGPoint(x: size.width * 0.22, y: size.height * 0.14)
            cg.drawRadialGradient(
                radial,
                startCenter: center,
                startRadius: 0,
                endCenter: center,
                endRadius: size.width * 0.85,
                options: [.drawsAfterEndLocation]
            )
        }
    }

    private static func drawStoryVignette(cg: CGContext, size: CGSize) {
        let space = CGColorSpaceCreateDeviceRGB()
        let colors: [CGColor] = [
            UIColor(red: 6/255, green: 6/255, blue: 12/255, alpha: 0.37).cgColor,
            UIColor(red: 6/255, green: 6/255, blue: 12/255, alpha: 0.10).cgColor,
            UIColor(red: 6/255, green: 6/255, blue: 12/255, alpha: 0.65).cgColor,
            UIColor(red: 5/255, green: 5/255, blue: 10/255, alpha: 0.92).cgColor
        ]
        let locations: [CGFloat] = [0.0, 0.36, 0.72, 1.0]
        if let gradient = CGGradient(colorsSpace: space, colors: colors as CFArray, locations: locations) {
            cg.drawLinearGradient(
                gradient,
                start: .zero,
                end: CGPoint(x: 0, y: size.height),
                options: []
            )
        }
    }

    private static func drawLinearGradient(
        cg: CGContext,
        colors: [CGColor],
        start: CGPoint,
        end: CGPoint
    ) {
        let space = CGColorSpaceCreateDeviceRGB()
        if let gradient = CGGradient(colorsSpace: space, colors: colors as CFArray, locations: nil) {
            cg.drawLinearGradient(
                gradient,
                start: start,
                end: end,
                options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
            )
        }
    }

    private static func drawRoundedCard(
        cg: CGContext,
        rect: CGRect,
        radius: CGFloat,
        fill: UIColor,
        stroke: UIColor
    ) {
        let path = UIBezierPath(roundedRect: rect, cornerRadius: radius)
        cg.saveGState()
        cg.setShadow(offset: CGSize(width: 0, height: 18), blur: 38, color: UIColor.black.withAlphaComponent(0.45).cgColor)
        cg.setFillColor(fill.cgColor)
        cg.addPath(path.cgPath)
        cg.fillPath()
        cg.restoreGState()

        cg.saveGState()
        cg.setStrokeColor(stroke.cgColor)
        cg.setLineWidth(2.2)
        cg.addPath(path.cgPath)
        cg.strokePath()
        cg.restoreGState()
    }

    private static func drawRoundedArtwork(
        cg: CGContext,
        image: UIImage?,
        rect: CGRect,
        radius: CGFloat,
        fallbackColor: UIColor
    ) {
        let path = UIBezierPath(roundedRect: rect, cornerRadius: radius)
        cg.saveGState()
        cg.addPath(path.cgPath)
        cg.clip()
        if let img = image {
            drawAspectFillImage(cg: cg, image: img, in: rect)
        } else {
            cg.setFillColor(fallbackColor.cgColor)
            cg.fill(rect)
            if let note = UIImage(systemName: "music.note")?
                .withTintColor(.white.withAlphaComponent(0.5), renderingMode: .alwaysOriginal) {
                let iconSize = min(rect.width, rect.height) * 0.32
                let iconRect = CGRect(
                    x: rect.midX - iconSize / 2,
                    y: rect.midY - iconSize / 2,
                    width: iconSize,
                    height: iconSize
                )
                note.draw(in: iconRect)
            }
        }
        cg.restoreGState()
    }

    private static func drawAspectFillImage(cg: CGContext, image: UIImage, in rect: CGRect) {
        let imgSize = image.size
        guard imgSize.width > 0, imgSize.height > 0 else { return }
        let scale = max(rect.width / imgSize.width, rect.height / imgSize.height)
        let drawW = imgSize.width * scale
        let drawH = imgSize.height * scale
        let drawRect = CGRect(
            x: rect.midX - drawW / 2.0,
            y: rect.midY - drawH / 2.0,
            width: drawW,
            height: drawH
        )
        cg.saveGState()
        cg.clip(to: rect)
        cg.interpolationQuality = .high
        image.draw(in: drawRect)
        cg.restoreGState()
    }

    private static func drawProgressBar(
        cg: CGContext,
        x: CGFloat,
        y: CGFloat,
        width: CGFloat,
        fraction: CGFloat,
        progressSec: Double,
        durationSec: Double,
        fgColor: UIColor,
        labelColor: UIColor
    ) {
        let barH: CGFloat = 9.0
        let bgRect = CGRect(x: x, y: y, width: width, height: barH)
        let fillW = (width * fraction).clamped(to: barH...max(barH, width))
        let fgRect = CGRect(x: x, y: y, width: fillW, height: barH)

        cg.saveGState()
        cg.setFillColor(fgColor.withAlphaComponent(0.24).cgColor)
        cg.addPath(UIBezierPath(roundedRect: bgRect, cornerRadius: 4.5).cgPath)
        cg.fillPath()

        cg.setFillColor(fgColor.cgColor)
        cg.addPath(UIBezierPath(roundedRect: fgRect, cornerRadius: 4.5).cgPath)
        cg.fillPath()

        // Crisp playhead dot
        let dotRadius: CGFloat = 8.5
        let dotCenterX = min(max(x + fillW, x + dotRadius), x + width - dotRadius)
        let dotRect = CGRect(
            x: dotCenterX - dotRadius,
            y: y + barH / 2.0 - dotRadius,
            width: dotRadius * 2.0,
            height: dotRadius * 2.0
        )
        cg.fillEllipse(in: dotRect)
        cg.restoreGState()

        let timeAttrs: [NSAttributedString.Key: Any] = [
            .font: UIFont.monospacedDigitSystemFont(ofSize: 22, weight: .semibold),
            .foregroundColor: labelColor
        ]
        let elapsedStr = NSAttributedString(string: formatShortTime(progressSec), attributes: timeAttrs)
        let totalStr = NSAttributedString(string: formatShortTime(durationSec), attributes: timeAttrs)
        let totalSize = totalStr.size()
        let textY = y + 16.0
        elapsedStr.draw(at: CGPoint(x: x, y: textY))
        totalStr.draw(at: CGPoint(x: x + width - totalSize.width, y: textY))
    }

    private static func formatShortTime(_ seconds: Double) -> String {
        guard seconds.isFinite && seconds >= 0 else { return "0:00" }
        let total = max(0, Int(seconds.rounded(.down)))
        let m = total / 60
        let s = total % 60
        return String(format: "%d:%02d", m, s)
    }

    @discardableResult
    private static func drawWrappedText(
        _ text: String,
        in rect: CGRect,
        font: UIFont,
        color: UIColor,
        maxLines: Int,
        lineSpacing: CGFloat
    ) -> CGFloat {
        let paragraph = NSMutableParagraphStyle()
        paragraph.lineBreakMode = .byTruncatingTail
        paragraph.lineSpacing = lineSpacing

        let attrs: [NSAttributedString.Key: Any] = [
            .font: font,
            .foregroundColor: color,
            .paragraphStyle: paragraph,
            .kern: -0.3
        ]
        let attrStr = NSAttributedString(string: text, attributes: attrs)
        let maxHeight = min(rect.height, font.lineHeight * CGFloat(maxLines) + lineSpacing * CGFloat(max(0, maxLines - 1)) + 8)
        let drawRect = CGRect(x: rect.minX, y: rect.minY, width: rect.width, height: maxHeight)
        let bounding = attrStr.boundingRect(
            with: CGSize(width: rect.width, height: maxHeight),
            options: [.usesLineFragmentOrigin, .usesFontLeading],
            context: nil
        )
        attrStr.draw(with: drawRect, options: [.usesLineFragmentOrigin, .usesFontLeading, .truncatesLastVisibleLine], context: nil)
        return rect.minY + min(maxHeight, ceil(bounding.height))
    }

    private static func drawFittedLyricsBlock(
        cg: CGContext,
        text: String,
        in rect: CGRect,
        startFontSize: CGFloat,
        minFontSize: CGFloat,
        color: UIColor
    ) {
        var fontSize = startFontSize
        var fittedAttr = NSAttributedString(string: text)
        var measuredHeight: CGFloat = 0

        while true {
            let paragraph = NSMutableParagraphStyle()
            paragraph.lineSpacing = max(8, fontSize * 0.22)
            paragraph.lineBreakMode = .byWordWrapping

            let attrs: [NSAttributedString.Key: Any] = [
                .font: editorialFont(size: fontSize, weight: .heavy),
                .foregroundColor: color,
                .paragraphStyle: paragraph,
                .kern: -0.5
            ]
            fittedAttr = NSAttributedString(string: text, attributes: attrs)
            let bounds = fittedAttr.boundingRect(
                with: CGSize(width: rect.width, height: .greatestFiniteMagnitude),
                options: [.usesLineFragmentOrigin, .usesFontLeading],
                context: nil
            )
            measuredHeight = ceil(bounds.height)
            if measuredHeight <= rect.height || fontSize <= minFontSize {
                break
            }
            fontSize -= 3.0
        }

        let verticalOffset = max(0, (rect.height - min(rect.height, measuredHeight)) * 0.24)
        let drawRect = CGRect(
            x: rect.minX,
            y: rect.minY + verticalOffset,
            width: rect.width,
            height: rect.height - verticalOffset
        )

        cg.saveGState()
        cg.clip(to: rect)
        fittedAttr.draw(
            with: drawRect,
            options: [.usesLineFragmentOrigin, .usesFontLeading, .truncatesLastVisibleLine],
            context: nil
        )
        cg.restoreGState()
    }

    private static func drawLogoBrandFooter(
        cg: CGContext,
        x: CGFloat,
        centerY: CGFloat,
        width: CGFloat,
        inkPrimary: UIColor,
        inkSecondary: UIColor,
        isLight: Bool
    ) {
        let logoSize: CGFloat = 44
        let logoRect = CGRect(x: x, y: centerY - logoSize / 2.0, width: logoSize, height: logoSize)
        if let logo = appLogoImage() {
            drawRoundedArtwork(cg: cg, image: logo, rect: logoRect, radius: 11, fallbackColor: .darkGray)
        } else {
            let fallbackColor = isLight
                ? UIColor(red: 92/255, green: 60/255, blue: 224/255, alpha: 1)
                : UIColor(red: 124/255, green: 92/255, blue: 255/255, alpha: 1)
            drawRoundedArtwork(cg: cg, image: nil, rect: logoRect, radius: 11, fallbackColor: fallbackColor)
        }

        let brandAttrs: [NSAttributedString.Key: Any] = [
            .font: editorialFont(size: 29, weight: .heavy),
            .foregroundColor: inkPrimary,
            .kern: 0.3
        ]
        let brandStr = NSAttributedString(string: "Aether", attributes: brandAttrs)
        let brandSize = brandStr.size()
        brandStr.draw(at: CGPoint(x: x + logoSize + 14, y: centerY - brandSize.height / 2.0))

        let tagAttrs: [NSAttributedString.Key: Any] = [
            .font: editorialFont(size: 23, weight: .semibold),
            .foregroundColor: inkSecondary
        ]
        let tagStr = NSAttributedString(string: "aether.music", attributes: tagAttrs)
        let tagSize = tagStr.size()
        tagStr.draw(at: CGPoint(x: x + width - tagSize.width, y: centerY - tagSize.height / 2.0))
    }

    private static func blurImageForBackdrop(_ image: UIImage, radius: CGFloat) -> UIImage? {
        guard let ciInput = CIImage(image: image) else { return nil }
        let clamped = ciInput.clampedToExtent()
        guard let filter = CIFilter(name: "CIGaussianBlur") else { return nil }
        filter.setValue(clamped, forKey: kCIInputImageKey)
        filter.setValue(radius, forKey: kCIInputRadiusKey)
        guard let output = filter.outputImage?.cropped(to: ciInput.extent) else { return nil }
        let ciContext = CIContext(options: [.useSoftwareRenderer: false])
        guard let cgImg = ciContext.createCGImage(output, from: ciInput.extent) else { return nil }
        return UIImage(cgImage: cgImg)
    }

    private static func upgradeArtworkURL(_ url: String) -> String {
        if url.contains("lh3.googleusercontent.com") || url.contains("yt3.ggpht.com") {
            let replacedW = url.replacingOccurrences(
                of: #"=w\d+-h\d+[^&]*"#,
                with: "=w900-h900-l90-rj",
                options: .regularExpression
            )
            if replacedW != url { return replacedW }
            return url.replacingOccurrences(
                of: #"=s\d+[^&]*"#,
                with: "=s900",
                options: .regularExpression
            )
        }
        return url
    }
}

private extension CGFloat {
    func clamped(to range: ClosedRange<CGFloat>) -> CGFloat {
        Swift.min(Swift.max(self, range.lowerBound), range.upperBound)
    }
}
