package com.aether.music.mobile.ui.share

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import androidx.core.content.FileProvider
import androidx.core.content.res.ResourcesCompat
import com.aether.music.mobile.R
import com.aether.music.mobile.data.Track
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import kotlin.math.min

enum class ShareMode(val label: String) {
    TRACK("Şarkı Kartı"),
    LYRICS("Söz Kartı"),
    STORY("Canvas Hikaye")
}

enum class ShareCardTheme(
    val label: String,
    val primaryHex: Int,
    val secondaryHex: Int,
    val isLight: Boolean = false
) {
    ALBUM("Albüm", 0xFF4F38C9.toInt(), 0xFF141122.toInt()),
    MIDNIGHT("Gece", 0xFF6B4EFF.toInt(), 0xFF120F24.toInt()),
    EMERALD("Zümrüt", 0xFF15803D.toInt(), 0xFF071A12.toInt()),
    CRIMSON("Kızıl", 0xFFBE123C.toInt(), 0xFF1F0910.toInt()),
    OBSIDIAN("Siyah", 0xFF23232E.toInt(), 0xFF09090D.toInt()),
    FROST("Açık", 0xFFF4F6FA.toInt(), 0xFFD9DFEC.toInt(), isLight = true)
}

object ShareCardRenderer {

    private var cachedExtraBold: Typeface? = null
    private var cachedBold: Typeface? = null
    private var cachedSemiBold: Typeface? = null
    private var cachedLogo: Bitmap? = null

    private fun fontExtraBold(context: Context): Typeface =
        cachedExtraBold ?: (runCatching { ResourcesCompat.getFont(context, R.font.manrope_extrabold) }.getOrNull()
            ?: Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)).also { cachedExtraBold = it }

    private fun fontBold(context: Context): Typeface =
        cachedBold ?: (runCatching { ResourcesCompat.getFont(context, R.font.manrope_bold) }.getOrNull()
            ?: Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)).also { cachedBold = it }

    private fun fontSemiBold(context: Context): Typeface =
        cachedSemiBold ?: (runCatching { ResourcesCompat.getFont(context, R.font.manrope_semibold) }.getOrNull()
            ?: Typeface.create(Typeface.SANS_SERIF, Typeface.NORMAL)).also { cachedSemiBold = it }

    private fun appLogo(context: Context): Bitmap? =
        cachedLogo ?: runCatching {
            BitmapFactory.decodeResource(context.resources, R.drawable.aether_logo)
        }.getOrNull()?.also { cachedLogo = it }

    suspend fun loadArtworkBitmap(http: OkHttpClient, url: String?): Bitmap? = withContext(Dispatchers.IO) {
        if (url.isNullOrBlank()) return@withContext null
        val hiRes = upgradeArtworkUrl(url)
        runCatching {
            val req = Request.Builder().url(hiRes).build()
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return@use null
                val bytes = resp.body?.bytes() ?: return@use null
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
            }
        }.getOrNull()
    }

    suspend fun grabVideoFrame(videoUrl: String?, userAgent: String): Bitmap? = withContext(Dispatchers.IO) {
        if (videoUrl.isNullOrBlank()) return@withContext null
        val retriever = MediaMetadataRetriever()
        try {
            retriever.setDataSource(videoUrl, mapOf("User-Agent" to userAgent))
            retriever.getFrameAtTime(16_000_000L, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
                ?: retriever.getFrameAtTime(2_000_000L, MediaMetadataRetriever.OPTION_CLOSEST_SYNC)
        } catch (_: Throwable) {
            null
        } finally {
            runCatching { retriever.release() }
        }
    }

    fun resolvePalette(theme: ShareCardTheme, albumAccentArgb: Int): Pair<Int, Int> {
        if (theme != ShareCardTheme.ALBUM) return theme.primaryHex to theme.secondaryHex
        val r = Color.red(albumAccentArgb)
        val g = Color.green(albumAccentArgb)
        val b = Color.blue(albumAccentArgb)
        val dark = Color.rgb((r * 0.24f).toInt(), (g * 0.24f).toInt(), (b * 0.28f).toInt())
        val vibrant = Color.rgb(
            (r * 0.92f + 16).toInt().coerceAtMost(245),
            (g * 0.92f + 16).toInt().coerceAtMost(245),
            (b * 0.92f + 16).toInt().coerceAtMost(245)
        )
        return vibrant to dark
    }

    /**
     * Renders a crisp 1080x1350 Spotify-grade Track Share Card with real Manrope typography & real Aether logo.
     */
    fun renderTrackCard(
        context: Context,
        track: Track,
        artwork: Bitmap?,
        theme: ShareCardTheme,
        albumAccentArgb: Int,
        progressMs: Long = 0L,
        durationMs: Long = 0L
    ): Bitmap {
        val w = 1080
        val h = 1350
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        val (topCol, botCol) = resolvePalette(theme, albumAccentArgb)
        val inkPrimary = if (theme.isLight) Color.rgb(18, 18, 26) else Color.WHITE
        val inkSecondary = if (theme.isLight) Color.argb(175, 24, 24, 34) else Color.argb(190, 240, 242, 255)

        paintGradientBackdrop(c, w, h, topCol, botCol, theme.isLight)

        val cardRect = RectF(92f, 108f, w - 92f, h - 118f)
        val cardBg = if (theme.isLight) Color.argb(238, 255, 255, 255) else Color.argb(150, 14, 14, 22)
        val cardStroke = if (theme.isLight) Color.argb(38, 0, 0, 0) else Color.argb(44, 255, 255, 255)
        drawRoundedCard(c, cardRect, 54f, cardBg, cardStroke)

        val artSize = 744f
        val artLeft = (w - artSize) / 2f
        val artTop = cardRect.top + 64f
        val artRect = RectF(artLeft, artTop, artLeft + artSize, artTop + artSize)
        drawRoundedBitmap(c, artwork, artRect, 34f, topCol)

        val textLeft = artLeft + 4f
        val textW = (artSize - 8f).toInt()
        val titleTop = artRect.bottom + 46f
        val titleBottom = drawWrappedText(
            c, track.title, textLeft, titleTop, textW,
            textSize = 50f, color = inkPrimary, typeface = fontExtraBold(context), maxLines = 2
        )
        drawWrappedText(
            c, track.artist, textLeft, titleBottom + 8f, textW,
            textSize = 34f, color = inkSecondary, typeface = fontSemiBold(context), maxLines = 1
        )

        // Real progress strip if duration is known
        val effectiveDur = if (durationMs > 0L) durationMs else (track.durationSec * 1000.0).toLong()
        if (effectiveDur > 0L) {
            val frac = (progressMs.toFloat() / effectiveDur.toFloat()).coerceIn(0f, 1f)
            val barY = cardRect.bottom - 134f
            drawProgressBar(c, context, textLeft, barY, artSize, frac, progressMs, effectiveDur, inkPrimary, inkSecondary)
        }

        drawLogoBrandFooter(c, context, textLeft, cardRect.bottom - 58f, artSize, inkPrimary, inkSecondary)
        return bmp
    }

    /**
     * Renders a crisp 1080x1350 Spotify-style Selectable Lyrics Share Card with Manrope ExtraBold & real Aether logo.
     */
    fun renderLyricsCard(
        context: Context,
        track: Track,
        selectedLines: List<String>,
        artwork: Bitmap?,
        theme: ShareCardTheme,
        albumAccentArgb: Int
    ): Bitmap {
        val w = 1080
        val h = 1350
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        val (primaryCol, deepCol) = resolvePalette(theme, albumAccentArgb)
        val inkPrimary = if (theme.isLight) Color.rgb(16, 16, 24) else Color.WHITE
        val inkSecondary = if (theme.isLight) Color.argb(175, 22, 22, 32) else Color.argb(200, 245, 245, 255)

        val outerTop = if (theme.isLight) Color.rgb(222, 228, 240) else Color.rgb(12, 12, 18)
        val outerBot = if (theme.isLight) Color.rgb(198, 206, 222) else Color.rgb(6, 6, 10)
        paintGradientBackdrop(c, w, h, outerTop, outerBot, theme.isLight)

        val cardRect = RectF(76f, 110f, w - 76f, h - 110f)
        val cardPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = LinearGradient(
                cardRect.left, cardRect.top, cardRect.right, cardRect.bottom,
                primaryCol, deepCol, Shader.TileMode.CLAMP
            )
            setShadowLayer(42f, 0f, 18f, Color.argb(135, 0, 0, 0))
        }
        c.drawRoundRect(cardRect, 56f, 56f, cardPaint)
        val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = 2.5f
            color = if (theme.isLight) Color.argb(35, 0, 0, 0) else Color.argb(46, 255, 255, 255)
        }
        c.drawRoundRect(cardRect, 56f, 56f, strokePaint)

        val pad = 70f
        val artRect = RectF(cardRect.left + pad, cardRect.top + pad, cardRect.left + pad + 124f, cardRect.top + pad + 124f)
        drawRoundedBitmap(c, artwork, artRect, 22f, deepCol)

        val headTextX = artRect.right + 28f
        val headTextW = (cardRect.right - pad - headTextX).toInt().coerceAtLeast(200)
        val tEnd = drawWrappedText(
            c, track.title, headTextX, artRect.top + 14f, headTextW,
            textSize = 38f, color = inkPrimary, typeface = fontExtraBold(context), maxLines = 1
        )
        drawWrappedText(
            c, track.artist, headTextX, tEnd + 6f, headTextW,
            textSize = 29f, color = inkSecondary, typeface = fontSemiBold(context), maxLines = 1
        )

        val lines = selectedLines.filter { it.isNotBlank() }.ifEmpty {
            listOf(track.title, track.artist)
        }
        val joined = lines.joinToString("\n")
        val totalChars = joined.length
        val fontSize = when {
            lines.size <= 2 && totalChars < 75 -> 64f
            lines.size <= 3 && totalChars < 130 -> 56f
            lines.size <= 4 && totalChars < 190 -> 48f
            else -> 41f
        }
        val bodyTop = artRect.bottom + 72f
        val bodyMaxH = (cardRect.bottom - 148f) - bodyTop
        val bodyW = (cardRect.width() - pad * 2).toInt()
        drawFittedLyricsBlock(c, joined, cardRect.left + pad, bodyTop, bodyW, bodyMaxH, fontSize, inkPrimary, fontExtraBold(context))

        drawLogoBrandFooter(c, context, cardRect.left + pad, cardRect.bottom - 66f, cardRect.width() - pad * 2, inkPrimary, inkSecondary)
        return bmp
    }

    /**
     * Renders a crisp TRANSPARENT 9:16 overlay bitmap (for burning over live moving Video Canvas MP4
     * AND for live preview over VideoCanvasBackground!).
     * - Zero ugly centered top pill — uses crisp real Aether logo tucked in the corner!
     * - Editorial Manrope ExtraBold lyrics with subtle frosted glass backdrop & left accent bar
     * - Real playback/lyric-snapped progress bar with exact elapsed & total duration timestamps!
     */
    fun renderStoryOverlayOnly(
        context: Context,
        width: Int,
        height: Int,
        track: Track,
        artwork: Bitmap?,
        selectedLines: List<String>,
        theme: ShareCardTheme,
        albumAccentArgb: Int,
        progressMs: Long,
        durationMs: Long
    ): Bitmap {
        val bmp = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        val sx = width / 1080f
        val sy = height / 1920f
        c.save()
        c.scale(sx, sy)
        drawStoryOverlayOn1080x1920(
            c, context, track, artwork, selectedLines, theme, albumAccentArgb, progressMs, durationMs, drawVignette = true
        )
        c.restore()
        return bmp
    }

    /**
     * Renders a full static 1080x1920 9:16 Story PNG (fallback when a song has no moving video canvas).
     */
    fun renderStoryCanvas(
        context: Context,
        track: Track,
        artwork: Bitmap?,
        canvasFrame: Bitmap?,
        selectedLines: List<String>,
        theme: ShareCardTheme,
        albumAccentArgb: Int,
        progressMs: Long,
        durationMs: Long
    ): Bitmap {
        val w = 1080
        val h = 1920
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        val (topCol, botCol) = resolvePalette(theme, albumAccentArgb)

        val bgSource = canvasFrame ?: artwork
        if (bgSource != null) {
            drawCenterCropBitmap(c, bgSource, RectF(0f, 0f, w.toFloat(), h.toFloat()))
        } else {
            paintGradientBackdrop(c, w, h, topCol, botCol, false)
        }
        drawStoryOverlayOn1080x1920(
            c, context, track, artwork, selectedLines, theme, albumAccentArgb, progressMs, durationMs, drawVignette = true
        )
        return bmp
    }

    private fun drawStoryOverlayOn1080x1920(
        c: Canvas,
        context: Context,
        track: Track,
        artwork: Bitmap?,
        selectedLines: List<String>,
        theme: ShareCardTheme,
        albumAccentArgb: Int,
        progressMs: Long,
        durationMs: Long,
        drawVignette: Boolean
    ) {
        val w = 1080f
        val h = 1920f
        val (accentCol, _) = resolvePalette(theme, albumAccentArgb)

        if (drawVignette) {
            val scrim = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                shader = LinearGradient(
                    0f, 0f, 0f, h,
                    intArrayOf(
                        Color.argb(95, 6, 6, 12),
                        Color.argb(25, 6, 6, 12),
                        Color.argb(165, 6, 6, 12),
                        Color.argb(235, 5, 5, 10)
                    ),
                    floatArrayOf(0f, 0.36f, 0.72f, 1f),
                    Shader.TileMode.CLAMP
                )
            }
            c.drawRect(0f, 0f, w, h, scrim)
        }

        // 1. Editorial Lyrics Block positioned right above the glass music card (Manrope ExtraBold + frosted glass panel + accent stripe)
        val cleanLyrics = selectedLines.filter { it.isNotBlank() }.take(4)
        val cardTop = 1350f
        if (cleanLyrics.isNotEmpty()) {
            val joined = cleanLyrics.joinToString("\n")
            val textW = (w - 156f - 84f).toInt()
            var sz = if (cleanLyrics.size <= 2) 52f else if (cleanLyrics.size == 3) 45f else 40f
            var layout: StaticLayout
            while (true) {
                val tp = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = Color.WHITE
                    textSize = sz
                    typeface = fontExtraBold(context)
                    letterSpacing = -0.015f
                    setShadowLayer(12f, 0f, 3f, Color.argb(150, 0, 0, 0))
                }
                layout = StaticLayout.Builder.obtain(joined, 0, joined.length, tp, textW)
                    .setAlignment(Layout.Alignment.ALIGN_NORMAL)
                    .setLineSpacing(10f, 1.14f)
                    .build()
                if (layout.height <= 360 || sz <= 32f) break
                sz -= 3f
            }

            val boxPadV = 34f
            val boxH = layout.height + boxPadV * 2
            val boxBottom = cardTop - 36f
            val boxTop = (boxBottom - boxH).coerceAtLeast(860f)
            val lyricsBox = RectF(76f, boxTop, w - 76f, boxBottom)

            // Frosted editorial backdrop
            drawRoundedCard(c, lyricsBox, 36f, Color.argb(148, 12, 12, 20), Color.argb(46, 255, 255, 255))

            // Sleek vertical accent stripe on the left edge
            val stripe = RectF(lyricsBox.left + 28f, lyricsBox.top + 32f, lyricsBox.left + 37f, lyricsBox.bottom - 32f)
            val stripePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = Color.rgb(
                    (Color.red(accentCol) * 0.65f + 90).toInt().coerceAtMost(255),
                    (Color.green(accentCol) * 0.65f + 90).toInt().coerceAtMost(255),
                    (Color.blue(accentCol) * 0.65f + 90).toInt().coerceAtMost(255)
                )
            }
            c.drawRoundRect(stripe, 5f, 5f, stripePaint)

            c.save()
            c.translate(lyricsBox.left + 64f, lyricsBox.top + boxPadV)
            layout.draw(c)
            c.restore()
        }

        // 2. Floating Frosted Glass Music Card in Instagram/Snapchat safe lower-third zone
        val cardRect = RectF(76f, cardTop, w - 76f, cardTop + 318f)
        drawRoundedCard(c, cardRect, 44f, Color.argb(202, 14, 14, 22), Color.argb(62, 255, 255, 255))

        val artRect = RectF(cardRect.left + 38f, cardRect.top + 38f, cardRect.left + 38f + 242f, cardRect.top + 38f + 242f)
        drawRoundedBitmap(c, artwork, artRect, 26f, accentCol)

        // Subtle crisp real Aether Logo tucked cleanly in top-right corner of the glass card!
        appLogo(context)?.let { logo ->
            val logoSize = 54f
            val logoRect = RectF(
                cardRect.right - 34f - logoSize,
                cardRect.top + 34f,
                cardRect.right - 34f,
                cardRect.top + 34f + logoSize
            )
            drawRoundedBitmap(c, logo, logoRect, 14f, Color.DKGRAY)
            val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
                strokeWidth = 1.8f
                color = Color.argb(60, 255, 255, 255)
            }
            c.drawRoundRect(logoRect, 14f, 14f, ring)
        }

        val tx = artRect.right + 34f
        val titleW = (cardRect.right - 106f - tx).toInt().coerceAtLeast(180)
        val fullBarW = (cardRect.right - 38f - tx).coerceAtLeast(180f)

        val tEnd = drawWrappedText(
            c, track.title, tx, artRect.top + 14f, titleW,
            textSize = 44f, color = Color.WHITE, typeface = fontExtraBold(context), maxLines = 2
        )
        drawWrappedText(
            c, track.artist, tx, tEnd + 6f, titleW,
            textSize = 31f, color = Color.argb(200, 228, 232, 248), typeface = fontSemiBold(context), maxLines = 1
        )

        // Real Progress Bar + Exact Elapsed & Total Timestamps!
        val effectiveDur = if (durationMs > 0L) durationMs else (track.durationSec * 1000.0).toLong().coerceAtLeast(180_000L)
        val clampedPos = progressMs.coerceIn(0L, effectiveDur)
        val fraction = (clampedPos.toFloat() / effectiveDur.toFloat()).coerceIn(0.03f, 0.98f)
        drawProgressBar(
            c, context, tx, artRect.bottom - 42f, fullBarW, fraction, clampedPos, effectiveDur,
            Color.WHITE, Color.argb(175, 225, 228, 245)
        )
    }

    private fun drawProgressBar(
        c: Canvas,
        context: Context,
        x: Float,
        y: Float,
        width: Float,
        fraction: Float,
        progressMs: Long,
        durationMs: Long,
        fgColor: Int,
        labelColor: Int
    ) {
        val barH = 9f
        val bgP = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.argb(62, Color.red(fgColor), Color.green(fgColor), Color.blue(fgColor)) }
        val fgP = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = fgColor }
        c.drawRoundRect(RectF(x, y, x + width, y + barH), 5f, 5f, bgP)
        val fillW = (width * fraction).coerceIn(barH, width)
        c.drawRoundRect(RectF(x, y, x + fillW, y + barH), 5f, 5f, fgP)
        // Subtle playhead dot
        c.drawCircle(x + fillW, y + barH / 2f, 8.5f, fgP)

        val timeP = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = labelColor
            textSize = 23f
            typeface = fontSemiBold(context)
        }
        c.drawText(formatShortTime(progressMs), x, y + 36f, timeP)
        val rightP = Paint(timeP).apply { textAlign = Paint.Align.RIGHT }
        c.drawText(formatShortTime(durationMs), x + width, y + 36f, rightP)
    }

    private fun formatShortTime(ms: Long): String {
        val totalSec = (ms / 1000L).coerceAtLeast(0L)
        val m = totalSec / 60L
        val s = totalSec % 60L
        return "%d:%02d".format(m, s)
    }

    // --------------------------------------------------- File & Sharing Helpers (Image & Moving MP4 Video)

    fun writeTempPng(context: Context, bitmap: Bitmap, name: String): File {
        val dir = File(context.cacheDir, "shared_cards").apply { mkdirs() }
        dir.listFiles()?.filter { it.extension == "png" }?.sortedByDescending { it.lastModified() }?.drop(5)?.forEach { it.delete() }
        val file = File(dir, "$name.png")
        FileOutputStream(file).use { out -> bitmap.compress(Bitmap.CompressFormat.PNG, 100, out) }
        return file
    }

    fun uriForFile(context: Context, file: File): Uri =
        FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)

    fun saveToGallery(context: Context, bitmap: Bitmap, displayName: String): Boolean {
        return runCatching {
            val resolver = context.contentResolver
            val values = ContentValues().apply {
                put(MediaStore.Images.Media.DISPLAY_NAME, "$displayName.png")
                put(MediaStore.Images.Media.MIME_TYPE, "image/png")
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/AetherMusic")
                    put(MediaStore.Images.Media.IS_PENDING, 1)
                }
            }
            val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values) ?: return false
            resolver.openOutputStream(uri)?.use { out -> bitmap.compress(Bitmap.CompressFormat.PNG, 100, out) }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                values.clear()
                values.put(MediaStore.Images.Media.IS_PENDING, 0)
                resolver.update(uri, values, null, null)
            }
            true
        }.getOrDefault(false)
    }

    fun saveVideoToGallery(context: Context, videoFile: File, displayName: String): Boolean {
        return runCatching {
            val resolver = context.contentResolver
            val values = ContentValues().apply {
                put(MediaStore.Video.Media.DISPLAY_NAME, "$displayName.mp4")
                put(MediaStore.Video.Media.MIME_TYPE, "video/mp4")
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    put(MediaStore.Video.Media.RELATIVE_PATH, "${Environment.DIRECTORY_MOVIES}/AetherMusic")
                    put(MediaStore.Video.Media.IS_PENDING, 1)
                }
            }
            val uri = resolver.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, values) ?: return false
            resolver.openOutputStream(uri)?.use { out ->
                FileInputStream(videoFile).use { input -> input.copyTo(out) }
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                values.clear()
                values.put(MediaStore.Video.Media.IS_PENDING, 0)
                resolver.update(uri, values, null, null)
            }
            true
        }.getOrDefault(false)
    }

    fun shareToInstagramStory(context: Context, file: File, mimeType: String, topColorInt: Int, bottomColorInt: Int): Boolean {
        val uri = uriForFile(context, file)
        val topHex = String.format("#%06X", 0xFFFFFF and topColorInt)
        val botHex = String.format("#%06X", 0xFFFFFF and bottomColorInt)
        val storyIntent = Intent("com.instagram.share.ADD_TO_STORY").apply {
            setDataAndType(uri, mimeType)
            putExtra("top_background_color", topHex)
            putExtra("bottom_background_color", botHex)
            putExtra("source_application", context.packageName)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        context.grantUriPermission("com.instagram.android", uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        if (canResolve(context, storyIntent)) {
            context.startActivity(storyIntent)
            return true
        }
        return shareToPackageOrChooser(context, uri, mimeType, "com.instagram.android", null)
    }

    fun shareToSnapchat(context: Context, file: File, mimeType: String): Boolean {
        val uri = uriForFile(context, file)
        context.grantUriPermission("com.snapchat.android", uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        return shareToPackageOrChooser(context, uri, mimeType, "com.snapchat.android", null)
    }

    fun shareToWhatsApp(context: Context, file: File, mimeType: String, caption: String): Boolean {
        val uri = uriForFile(context, file)
        context.grantUriPermission("com.whatsapp", uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        return shareToPackageOrChooser(context, uri, mimeType, "com.whatsapp", caption)
    }

    fun shareSystemChooser(context: Context, file: File, mimeType: String, caption: String) {
        val uri = uriForFile(context, file)
        val send = Intent(Intent.ACTION_SEND).apply {
            type = mimeType
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_TEXT, caption)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        context.startActivity(Intent.createChooser(send, "Aether Music ile Paylaş"))
    }

    private fun shareToPackageOrChooser(context: Context, uri: Uri, mimeType: String, pkg: String, caption: String?): Boolean {
        val targeted = Intent(Intent.ACTION_SEND).apply {
            type = mimeType
            `package` = pkg
            putExtra(Intent.EXTRA_STREAM, uri)
            if (!caption.isNullOrBlank()) putExtra(Intent.EXTRA_TEXT, caption)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        if (canResolve(context, targeted)) {
            context.startActivity(targeted)
            return true
        }
        val fallback = Intent(Intent.ACTION_SEND).apply {
            type = mimeType
            putExtra(Intent.EXTRA_STREAM, uri)
            if (!caption.isNullOrBlank()) putExtra(Intent.EXTRA_TEXT, caption)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        context.startActivity(Intent.createChooser(fallback, "Paylaş"))
        return false
    }

    private fun canResolve(context: Context, intent: Intent): Boolean {
        val pm = context.packageManager
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.queryIntentActivities(intent, PackageManager.ResolveInfoFlags.of(0)).isNotEmpty()
        } else {
            @Suppress("DEPRECATION")
            pm.queryIntentActivities(intent, 0).isNotEmpty()
        }
    }

    // --------------------------------------------------- Low-level Canvas helpers

    private fun paintGradientBackdrop(c: Canvas, w: Int, h: Int, topCol: Int, botCol: Int, isLight: Boolean) {
        val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = LinearGradient(0f, 0f, w * 0.85f, h.toFloat(), topCol, botCol, Shader.TileMode.CLAMP)
        }
        c.drawRect(0f, 0f, w.toFloat(), h.toFloat(), bgPaint)
        val glow = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            shader = RadialGradient(
                w * 0.22f, h * 0.14f, w * 0.85f,
                if (isLight) Color.argb(65, 255, 255, 255) else Color.argb(55, 255, 255, 255),
                Color.TRANSPARENT,
                Shader.TileMode.CLAMP
            )
        }
        c.drawRect(0f, 0f, w.toFloat(), h.toFloat(), glow)
    }

    private fun drawRoundedCard(c: Canvas, rect: RectF, radius: Float, fill: Int, stroke: Int) {
        val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = fill
            setShadowLayer(36f, 0f, 16f, Color.argb(120, 0, 0, 0))
        }
        c.drawRoundRect(rect, radius, radius, fillPaint)
        val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = 2.2f
            color = stroke
        }
        c.drawRoundRect(rect, radius, radius, strokePaint)
    }

    private fun drawRoundedBitmap(c: Canvas, bmp: Bitmap?, dst: RectF, radius: Float, fallbackColor: Int) {
        val path = Path().apply { addRoundRect(dst, radius, radius, Path.Direction.CW) }
        c.save()
        c.clipPath(path)
        if (bmp != null) {
            drawCenterCropBitmap(c, bmp, dst)
        } else {
            val fb = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = fallbackColor }
            c.drawRect(dst, fb)
        }
        c.restore()
    }

    private fun drawCenterCropBitmap(c: Canvas, bmp: Bitmap, dst: RectF) {
        val bw = bmp.width.toFloat()
        val bh = bmp.height.toFloat()
        val dw = dst.width()
        val dh = dst.height()
        if (bw <= 0f || bh <= 0f) return
        val scale = maxOf(dw / bw, dh / bh)
        val sw = dw / scale
        val sh = dh / scale
        val sx = ((bw - sw) / 2f).toInt().coerceAtLeast(0)
        val sy = ((bh - sh) / 2f).toInt().coerceAtLeast(0)
        val src = Rect(sx, sy, (sx + sw).toInt().coerceAtMost(bmp.width), (sy + sh).toInt().coerceAtMost(bmp.height))
        val p = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        c.drawBitmap(bmp, src, dst, p)
    }

    private fun drawWrappedText(
        c: Canvas,
        text: String,
        x: Float,
        y: Float,
        width: Int,
        textSize: Float,
        color: Int,
        typeface: Typeface,
        maxLines: Int
    ): Float {
        val tp = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            this.color = color
            this.textSize = textSize
            this.typeface = typeface
            letterSpacing = -0.01f
        }
        val layout = StaticLayout.Builder.obtain(text, 0, text.length, tp, width.coerceAtLeast(60))
            .setAlignment(Layout.Alignment.ALIGN_NORMAL)
            .setMaxLines(maxLines)
            .setEllipsize(android.text.TextUtils.TruncateAt.END)
            .setLineSpacing(4f, 1.08f)
            .build()
        c.save()
        c.translate(x, y)
        layout.draw(c)
        c.restore()
        return y + layout.height
    }

    private fun drawFittedLyricsBlock(
        c: Canvas,
        text: String,
        x: Float,
        y: Float,
        width: Int,
        maxHeight: Float,
        startSize: Float,
        color: Int,
        typeface: Typeface
    ) {
        var sz = startSize
        var layout: StaticLayout
        while (true) {
            val tp = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
                this.color = color
                textSize = sz
                this.typeface = typeface
                letterSpacing = -0.015f
            }
            layout = StaticLayout.Builder.obtain(text, 0, text.length, tp, width.coerceAtLeast(100))
                .setAlignment(Layout.Alignment.ALIGN_NORMAL)
                .setLineSpacing(10f, 1.15f)
                .build()
            if (layout.height <= maxHeight || sz <= 30f) break
            sz -= 4f
        }
        val offsetY = y + ((maxHeight - min(maxHeight, layout.height.toFloat())) * 0.25f)
        c.save()
        c.clipRect(x, y, x + width, y + maxHeight)
        c.translate(x, offsetY)
        layout.draw(c)
        c.restore()
    }

    private fun drawLogoBrandFooter(
        c: Canvas,
        context: Context,
        x: Float,
        y: Float,
        width: Float,
        inkPrimary: Int,
        inkSecondary: Int
    ) {
        val logoSize = 44f
        val logoRect = RectF(x, y - logoSize / 2f, x + logoSize, y + logoSize / 2f)
        appLogo(context)?.let { logo ->
            drawRoundedBitmap(c, logo, logoRect, 11f, Color.DKGRAY)
        }
        val brandPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = inkPrimary
            textSize = 29f
            typeface = fontExtraBold(context)
            letterSpacing = 0.01f
        }
        c.drawText("Aether", x + logoSize + 14f, y + 10f, brandPaint)

        val tagPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = inkSecondary
            textSize = 23f
            typeface = fontSemiBold(context)
            textAlign = Paint.Align.RIGHT
        }
        c.drawText("aether.music", x + width, y + 8f, tagPaint)
    }

    private fun upgradeArtworkUrl(url: String): String {
        return url
            .replace(Regex("=w\\d+-h\\d+"), "=w900-h900")
            .replace(Regex("=s\\d+"), "=s900")
    }
}
