package com.aether.music.mobile.ui.share

import android.graphics.Bitmap
import android.widget.Toast
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Chat
import androidx.compose.material.icons.rounded.CameraAlt
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.FormatQuote
import androidx.compose.material.icons.rounded.Link
import androidx.compose.material.icons.rounded.Movie
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.PhotoCamera
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.aether.music.mobile.data.InnerTubeClient
import com.aether.music.mobile.data.LyricsResult
import com.aether.music.mobile.data.Track
import com.aether.music.mobile.ui.components.VideoCanvasBackground
import com.aether.music.mobile.ui.theme.AetherColors
import com.aether.music.mobile.ui.theme.extractAccentFromArtwork
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import java.io.File

@Composable
fun ShareCardStudioDialog(
    track: Track,
    httpClient: OkHttpClient,
    lyrics: LyricsResult?,
    canvasMedia: InnerTubeClient.CanvasMedia?,
    liveCanvasFrame: Bitmap?,
    initialMode: ShareMode = ShareMode.TRACK,
    currentProgressMs: Long = 0L,
    durationMs: Long = 0L,
    onFetchLyricsIfMissing: (suspend () -> LyricsResult?)? = null,
    onFetchCanvasIfMissing: (suspend () -> InnerTubeClient.CanvasMedia?)? = null,
    onDismiss: () -> Unit
) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    val scope = rememberCoroutineScope()

    var mode by remember { mutableStateOf(initialMode) }
    var theme by remember { mutableStateOf(ShareCardTheme.ALBUM) }
    var albumAccent by remember(track.id) { mutableStateOf(Color(0xFF5A3EE0)) }
    var artworkBmp by remember(track.id) { mutableStateOf<Bitmap?>(null) }
    var resolvedLyrics by remember(track.id, lyrics) { mutableStateOf(lyrics) }
    var resolvedCanvas by remember(track.id, canvasMedia) { mutableStateOf(canvasMedia) }
    var canvasFrameBmp by remember(track.id) { mutableStateOf(liveCanvasFrame) }
    var previewBmp by remember { mutableStateOf<Bitmap?>(null) }
    var transparentStoryOverlay by remember { mutableStateOf<Bitmap?>(null) }
    var rendering by remember { mutableStateOf(false) }
    var exportingLabel by remember { mutableStateOf<String?>(null) }

    val lyricLines = remember(resolvedLyrics) {
        val lr = resolvedLyrics
        when {
            lr == null -> emptyList()
            lr.synced.isNotEmpty() -> lr.synced.map { it.text.trim() }.filter { it.isNotEmpty() }
            !lr.plain.isNullOrBlank() -> lr.plain.lines().map { it.trim() }.filter { it.isNotEmpty() }
            else -> emptyList()
        }
    }

    val selectedIndices = remember(track.id) { mutableStateListOf<Int>() }

    LaunchedEffect(lyricLines) {
        if (lyricLines.isNotEmpty() && selectedIndices.isEmpty()) {
            val activeIdx = resolvedLyrics?.synced
                ?.takeIf { it.isNotEmpty() }
                ?.indexOfLast { it.timeMs <= currentProgressMs }
                ?.coerceAtLeast(0)
                ?: 0
            val start = activeIdx.coerceIn(0, (lyricLines.size - 1).coerceAtLeast(0))
            val end = (start + 2).coerceAtMost(lyricLines.size - 1)
            for (i in start..end) selectedIndices.add(i)
        }
    }

    LaunchedEffect(track.id) {
        albumAccent = extractAccentFromArtwork(context, track.artworkUrl, Color(0xFF5A3EE0))
        artworkBmp = ShareCardRenderer.loadArtworkBitmap(httpClient, track.artworkUrl)
        if (resolvedLyrics == null && onFetchLyricsIfMissing != null) {
            resolvedLyrics = runCatching { onFetchLyricsIfMissing() }.getOrNull()
        }
        if (resolvedCanvas == null && onFetchCanvasIfMissing != null) {
            resolvedCanvas = runCatching { onFetchCanvasIfMissing() }.getOrNull()
        }
        if (canvasFrameBmp == null && !resolvedCanvas?.videoUrl.isNullOrBlank()) {
            canvasFrameBmp = ShareCardRenderer.grabVideoFrame(
                resolvedCanvas?.videoUrl,
                resolvedCanvas?.userAgent ?: ""
            )
        }
    }

    val chosenLyrics = selectedIndices
        .sorted()
        .mapNotNull { idx -> lyricLines.getOrNull(idx) }

    // Real shared timestamp: if synced lyric lines are selected, reflect THAT exact moment of the song!
    // Otherwise use the live playback progress position!
    val sharedProgressMs = remember(currentProgressMs, selectedIndices.toList(), resolvedLyrics) {
        val synced = resolvedLyrics?.synced.orEmpty()
        val firstIdx = selectedIndices.minOrNull()
        if (firstIdx != null && firstIdx in synced.indices) {
            synced[firstIdx].timeMs
        } else {
            currentProgressMs
        }
    }
    val effectiveDurationMs = if (durationMs > 0L) durationMs else (track.durationSec * 1000.0).toLong().coerceAtLeast(180_000L)
    val hasLiveMovingCanvas = mode == ShareMode.STORY && !resolvedCanvas?.videoUrl.isNullOrBlank()

    LaunchedEffect(mode, theme, albumAccent, artworkBmp, canvasFrameBmp, chosenLyrics, sharedProgressMs, effectiveDurationMs) {
        rendering = true
        val accentArgb = albumAccent.toArgb()
        withContext(Dispatchers.Default) {
            when (mode) {
                ShareMode.TRACK -> {
                    previewBmp = ShareCardRenderer.renderTrackCard(
                        context, track, artworkBmp, theme, accentArgb, sharedProgressMs, effectiveDurationMs
                    )
                    transparentStoryOverlay = null
                }
                ShareMode.LYRICS -> {
                    previewBmp = ShareCardRenderer.renderLyricsCard(
                        context, track, chosenLyrics, artworkBmp, theme, accentArgb
                    )
                    transparentStoryOverlay = null
                }
                ShareMode.STORY -> {
                    transparentStoryOverlay = ShareCardRenderer.renderStoryOverlayOnly(
                        context, 720, 1280, track, artworkBmp, chosenLyrics, theme, accentArgb, sharedProgressMs, effectiveDurationMs
                    )
                    previewBmp = ShareCardRenderer.renderStoryCanvas(
                        context, track, artworkBmp, canvasFrameBmp, chosenLyrics, theme, accentArgb, sharedProgressMs, effectiveDurationMs
                    )
                }
            }
        }
        rendering = false
    }

    /**
     * In Canvas Story mode with a real moving Canvas video, exports a real animated 9:16 MP4 video
     * with the transparent glass card + Manrope lyrics + logo + real progress burned on top!
     * Falls back seamlessly to crisp 1080x1920 PNG if no moving video is available.
     */
    fun exportMediaAndRun(
        allowMovingVideo: Boolean = true,
        onReady: suspend (file: File, mimeType: String, fallbackBmp: Bitmap) -> Unit
    ) {
        val bmp = previewBmp ?: return
        if (exportingLabel != null) return
        scope.launch {
            try {
                val videoUrl = resolvedCanvas?.videoUrl
                val overlay = transparentStoryOverlay
                if (allowMovingVideo && mode == ShareMode.STORY && !videoUrl.isNullOrBlank() && overlay != null) {
                    exportingLabel = "Hareketli Canvas videosu hazırlanıyor..."
                    val clipStart = if (sharedProgressMs > 8_000L) (sharedProgressMs - 2_000L).coerceAtMost(90_000L) else 15_000L
                    val mp4 = VideoStoryExporter.exportMovingCanvasStory(
                        context = context,
                        httpClient = httpClient,
                        videoUrl = videoUrl,
                        userAgent = resolvedCanvas?.userAgent ?: "",
                        overlayBitmap = overlay,
                        clipStartMs = clipStart,
                        clipDurationMs = 8_500L
                    )
                    if (mp4 != null) {
                        onReady(mp4, "video/mp4", bmp)
                        return@launch
                    }
                }
                exportingLabel = "Kart hazırlanıyor..."
                val png = withContext(Dispatchers.IO) {
                    ShareCardRenderer.writeTempPng(context, bmp, "aether_share_${System.currentTimeMillis()}")
                }
                onReady(png, "image/png", bmp)
            } finally {
                exportingLabel = null
            }
        }
    }

    val shareCaption = "${track.title} — ${track.artist}\nhttps://music.youtube.com/watch?v=${track.videoId}"

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        0.0f to Color(0xFF14141E),
                        0.55f to Color(0xFF0D0D13),
                        1.0f to Color(0xFF08080C)
                    )
                )
                .statusBarsPadding()
                .navigationBarsPadding()
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 18.dp)
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 8.dp, bottom = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Paylaşım Stüdyosu",
                            color = Color.White,
                            fontWeight = FontWeight.ExtraBold,
                            fontSize = 19.sp
                        )
                        Text(
                            text = "${track.title} • ${track.artist}",
                            color = AetherColors.TextSecondary,
                            fontSize = 12.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                    IconButton(onClick = onDismiss) {
                        Icon(Icons.Rounded.Close, contentDescription = null, tint = Color.White)
                    }
                }

                // 3-Mode Segmented Selector
                Surface(
                    color = Color(0xFF1A1A26),
                    shape = RoundedCornerShape(14.dp),
                    border = BorderStroke(1.dp, Color.White.copy(alpha = 0.08f)),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.padding(4.dp),
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        ShareMode.entries.forEach { m ->
                            val selected = mode == m
                            val bg by animateColorAsState(
                                targetValue = if (selected) Color(0xFF7C5CFF) else Color.Transparent,
                                label = "modeBg"
                            )
                            val icon = when (m) {
                                ShareMode.TRACK -> Icons.Rounded.MusicNote
                                ShareMode.LYRICS -> Icons.Rounded.FormatQuote
                                ShareMode.STORY -> Icons.Rounded.Movie
                            }
                            Row(
                                modifier = Modifier
                                    .weight(1f)
                                    .clip(RoundedCornerShape(11.dp))
                                    .background(bg)
                                    .clickable { mode = m }
                                    .padding(vertical = 9.dp, horizontal = 6.dp),
                                horizontalArrangement = Arrangement.Center,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Icon(
                                    imageVector = icon,
                                    contentDescription = null,
                                    tint = if (selected) Color.White else AetherColors.TextSecondary,
                                    modifier = Modifier.size(15.dp)
                                )
                                Spacer(Modifier.width(5.dp))
                                Text(
                                    text = m.label,
                                    color = if (selected) Color.White else AetherColors.TextSecondary,
                                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                    fontSize = 12.sp,
                                    maxLines = 1
                                )
                            }
                        }
                    }
                }

                Spacer(Modifier.height(12.dp))

                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth()
                        .verticalScroll(rememberScrollState()),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    val previewAspect = if (mode == ShareMode.STORY) 9f / 16f else 4f / 5f
                    val previewMaxH = if (mode == ShareMode.LYRICS && lyricLines.isNotEmpty()) 265.dp else 360.dp

                    Box(
                        modifier = Modifier
                            .heightIn(max = previewMaxH)
                            .aspectRatio(previewAspect)
                            .shadow(22.dp, RoundedCornerShape(18.dp))
                            .clip(RoundedCornerShape(18.dp))
                            .background(Color(0xFF161620)),
                        contentAlignment = Alignment.Center
                    ) {
                        if (hasLiveMovingCanvas && resolvedCanvas?.videoUrl != null) {
                            // LIVE MOVING Video Canvas right inside Share Studio preview!
                            VideoCanvasBackground(
                                videoUrl = resolvedCanvas!!.videoUrl!!,
                                userAgent = resolvedCanvas!!.userAgent,
                                httpClient = httpClient,
                                isPlaying = true
                            )
                            transparentStoryOverlay?.let { ov ->
                                Image(
                                    bitmap = ov.asImageBitmap(),
                                    contentDescription = null,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier.fillMaxSize()
                                )
                            }
                            // Subtle "CANLI VIDEO" indicator pill
                            Box(
                                modifier = Modifier
                                    .align(Alignment.TopStart)
                                    .padding(10.dp)
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(Color.Black.copy(alpha = 0.55f))
                                    .padding(horizontal = 8.dp, vertical = 3.dp)
                            ) {
                                Text("MP4 CANLI", color = AetherColors.AccentGreen, fontWeight = FontWeight.Bold, fontSize = 9.5.sp)
                            }
                        } else {
                            val bmp = previewBmp
                            if (bmp != null) {
                                Image(
                                    bitmap = bmp.asImageBitmap(),
                                    contentDescription = null,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier.fillMaxSize()
                                )
                            } else {
                                CircularProgressIndicator(color = Color.White, strokeWidth = 2.5.dp)
                            }
                        }

                        if (rendering && previewBmp != null) {
                            Box(
                                modifier = Modifier
                                    .align(Alignment.TopEnd)
                                    .padding(10.dp)
                                    .clip(CircleShape)
                                    .background(Color.Black.copy(alpha = 0.55f))
                                    .padding(6.dp)
                            ) {
                                CircularProgressIndicator(color = Color.White, strokeWidth = 2.dp, modifier = Modifier.size(14.dp))
                            }
                        }
                    }

                    Spacer(Modifier.height(14.dp))

                    // Color Palette Swatches
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        ShareCardTheme.entries.forEach { t ->
                            val isSel = theme == t
                            val swatchColor = if (t == ShareCardTheme.ALBUM) albumAccent else Color(t.primaryHex)
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                modifier = Modifier
                                    .padding(horizontal = 6.dp)
                                    .clickable { theme = t }
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(34.dp)
                                        .clip(CircleShape)
                                        .background(swatchColor)
                                        .border(
                                            width = if (isSel) 2.5.dp else 1.dp,
                                            color = if (isSel) Color.White else Color.White.copy(alpha = 0.25f),
                                            shape = CircleShape
                                        ),
                                    contentAlignment = Alignment.Center
                                ) {
                                    if (isSel) {
                                        Icon(
                                            Icons.Rounded.Check,
                                            contentDescription = null,
                                            tint = if (t.isLight) Color.Black else Color.White,
                                            modifier = Modifier.size(16.dp)
                                        )
                                    }
                                }
                                Spacer(Modifier.height(3.dp))
                                Text(
                                    text = t.label,
                                    fontSize = 10.sp,
                                    color = if (isSel) Color.White else AetherColors.TextMuted,
                                    fontWeight = if (isSel) FontWeight.Bold else FontWeight.Normal
                                )
                            }
                        }
                    }

                    if (mode == ShareMode.LYRICS || (mode == ShareMode.STORY && lyricLines.isNotEmpty())) {
                        Spacer(Modifier.height(14.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = if (mode == ShareMode.STORY) "Hikayeye Söz Ekle (Opsiyonel)" else "Paylaşılacak Satırları Seç",
                                color = Color.White,
                                fontWeight = FontWeight.Bold,
                                fontSize = 13.5.sp
                            )
                            Text(
                                text = "${selectedIndices.size} / 5 satır",
                                color = AetherColors.AccentGreen,
                                fontWeight = FontWeight.SemiBold,
                                fontSize = 12.sp
                            )
                        }
                        Spacer(Modifier.height(8.dp))

                        if (lyricLines.isEmpty()) {
                            Surface(
                                color = Color(0xFF171722),
                                shape = RoundedCornerShape(12.dp),
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Text(
                                    text = "Bu şarkı için söz bulunamadı — yine de şık şarkı veya Canvas kartı paylaşabilirsin.",
                                    color = AetherColors.TextSecondary,
                                    fontSize = 12.5.sp,
                                    textAlign = TextAlign.Center,
                                    modifier = Modifier.padding(14.dp)
                                )
                            }
                        } else {
                            Surface(
                                color = Color(0xFF14141F),
                                shape = RoundedCornerShape(14.dp),
                                border = BorderStroke(1.dp, Color.White.copy(alpha = 0.07f)),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(168.dp)
                            ) {
                                LazyColumn(
                                    modifier = Modifier
                                        .fillMaxSize()
                                        .padding(8.dp),
                                    verticalArrangement = Arrangement.spacedBy(5.dp)
                                ) {
                                    itemsIndexed(lyricLines) { idx, line ->
                                        val isPicked = idx in selectedIndices
                                        Row(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .clip(RoundedCornerShape(10.dp))
                                                .background(
                                                    if (isPicked) Color(0xFF7C5CFF).copy(alpha = 0.30f)
                                                    else Color.White.copy(alpha = 0.03f)
                                                )
                                                .border(
                                                    width = 1.dp,
                                                    color = if (isPicked) Color(0xFF9F85FF) else Color.Transparent,
                                                    shape = RoundedCornerShape(10.dp)
                                                )
                                                .clickable {
                                                    if (isPicked) {
                                                        selectedIndices.remove(idx)
                                                    } else if (selectedIndices.size < 5) {
                                                        selectedIndices.add(idx)
                                                    } else {
                                                        Toast.makeText(context, "En fazla 5 satır seçebilirsin", Toast.LENGTH_SHORT).show()
                                                    }
                                                }
                                                .padding(horizontal = 12.dp, vertical = 9.dp),
                                            verticalAlignment = Alignment.CenterVertically
                                        ) {
                                            Text(
                                                text = line,
                                                color = if (isPicked) Color.White else Color.White.copy(alpha = 0.68f),
                                                fontWeight = if (isPicked) FontWeight.Bold else FontWeight.Normal,
                                                fontSize = 13.sp,
                                                modifier = Modifier.weight(1f)
                                            )
                                            if (isPicked) {
                                                Spacer(Modifier.width(8.dp))
                                                Icon(Icons.Rounded.Check, contentDescription = null, tint = Color.White, modifier = Modifier.size(16.dp))
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Spacer(Modifier.height(12.dp))
                }

                // Bottom Direct Social Share Bar
                Surface(
                    color = Color(0xFF14141E),
                    shape = RoundedCornerShape(22.dp),
                    border = BorderStroke(1.dp, Color.White.copy(alpha = 0.09f)),
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(bottom = 12.dp)
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                        horizontalArrangement = Arrangement.spacedBy(16.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        val busy = exportingLabel != null
                        ShareTargetButton(
                            label = "Instagram",
                            icon = Icons.Rounded.PhotoCamera,
                            brush = Brush.linearGradient(listOf(Color(0xFFF58529), Color(0xFFDD2A7B), Color(0xFF8134AF))),
                            iconTint = Color.White,
                            enabled = !busy,
                            onClick = {
                                exportMediaAndRun { file, mime, _ ->
                                    val (c1, c2) = ShareCardRenderer.resolvePalette(theme, albumAccent.toArgb())
                                    ShareCardRenderer.shareToInstagramStory(context, file, mime, c1, c2)
                                }
                            }
                        )
                        ShareTargetButton(
                            label = "Snapchat",
                            icon = Icons.Rounded.CameraAlt,
                            brush = Brush.linearGradient(listOf(Color(0xFFFFFC00), Color(0xFFF4E600))),
                            iconTint = Color(0xFF121216),
                            enabled = !busy,
                            onClick = {
                                exportMediaAndRun { file, mime, _ ->
                                    ShareCardRenderer.shareToSnapchat(context, file, mime)
                                }
                            }
                        )
                        ShareTargetButton(
                            label = "WhatsApp",
                            icon = Icons.AutoMirrored.Rounded.Chat,
                            brush = Brush.linearGradient(listOf(Color(0xFF25D366), Color(0xFF128C7E))),
                            iconTint = Color.White,
                            enabled = !busy,
                            onClick = {
                                exportMediaAndRun { file, mime, _ ->
                                    ShareCardRenderer.shareToWhatsApp(context, file, mime, shareCaption)
                                }
                            }
                        )
                        ShareTargetButton(
                            label = "Kaydet",
                            icon = Icons.Rounded.Download,
                            brush = Brush.linearGradient(listOf(Color(0xFF2D2D3D), Color(0xFF1E1E2B))),
                            iconTint = Color.White,
                            enabled = !busy,
                            onClick = {
                                exportMediaAndRun { file, mime, fallbackBmp ->
                                    val cleanTitle = track.title.replace(Regex("[^A-Za-z0-9_-]"), "_").take(24)
                                    val ok = withContext(Dispatchers.IO) {
                                        if (mime == "video/mp4") {
                                            ShareCardRenderer.saveVideoToGallery(context, file, "Aether_${cleanTitle}_${System.currentTimeMillis()}")
                                        } else {
                                            ShareCardRenderer.saveToGallery(context, fallbackBmp, "Aether_${cleanTitle}_${System.currentTimeMillis()}")
                                        }
                                    }
                                    Toast.makeText(
                                        context,
                                        if (ok) {
                                            if (mime == "video/mp4") "Video galeriye kaydedildi (Movies/AetherMusic)"
                                            else "Galeriye kaydedildi (Pictures/AetherMusic)"
                                        } else "Kaydedilemedi",
                                        Toast.LENGTH_SHORT
                                    ).show()
                                }
                            }
                        )
                        ShareTargetButton(
                            label = "Link",
                            icon = Icons.Rounded.Link,
                            brush = Brush.linearGradient(listOf(Color(0xFF2D2D3D), Color(0xFF1E1E2B))),
                            iconTint = Color.White,
                            enabled = true,
                            onClick = {
                                clipboard.setText(AnnotatedString("https://music.youtube.com/watch?v=${track.videoId}"))
                                Toast.makeText(context, "Şarkı linki kopyalandı", Toast.LENGTH_SHORT).show()
                            }
                        )
                        ShareTargetButton(
                            label = "Diğer",
                            icon = Icons.Rounded.Share,
                            brush = Brush.linearGradient(listOf(Color(0xFF7C5CFF), Color(0xFF5639D6))),
                            iconTint = Color.White,
                            enabled = !busy,
                            onClick = {
                                exportMediaAndRun { file, mime, _ ->
                                    ShareCardRenderer.shareSystemChooser(context, file, mime, shareCaption)
                                }
                            }
                        )
                    }
                }
            }

            // Sleek MP4 video export progress overlay
            exportingLabel?.let { lbl ->
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color.Black.copy(alpha = 0.65f)),
                    contentAlignment = Alignment.Center
                ) {
                    Surface(
                        color = Color(0xFF181824),
                        shape = RoundedCornerShape(20.dp),
                        border = BorderStroke(1.dp, Color.White.copy(alpha = 0.14f))
                    ) {
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            modifier = Modifier.padding(horizontal = 28.dp, vertical = 22.dp)
                        ) {
                            CircularProgressIndicator(color = Color(0xFF7C5CFF), strokeWidth = 3.dp)
                            Spacer(Modifier.height(14.dp))
                            Text(lbl, color = Color.White, fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ShareTargetButton(
    label: String,
    icon: ImageVector,
    brush: Brush,
    iconTint: Color,
    enabled: Boolean,
    onClick: () -> Unit
) {
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier
            .width(62.dp)
            .clickable(enabled = enabled, onClick = onClick)
    ) {
        Box(
            modifier = Modifier
                .size(50.dp)
                .clip(CircleShape)
                .background(brush),
            contentAlignment = Alignment.Center
        ) {
            Icon(icon, contentDescription = label, tint = iconTint, modifier = Modifier.size(23.dp))
        }
        Spacer(Modifier.height(6.dp))
        Text(
            text = label,
            color = Color.White.copy(alpha = 0.88f),
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1
        )
    }
}
