package com.aether.music.mobile.ui.components

import android.graphics.Bitmap
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.BluetoothAudio
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Group
import androidx.compose.material.icons.rounded.Headphones
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.Laptop
import androidx.compose.material.icons.rounded.Movie
import androidx.compose.material.icons.rounded.OpenInFull
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Radio
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Speaker
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.aether.music.mobile.R
import com.aether.music.mobile.audio.PlayerProgress
import com.aether.music.mobile.audio.PlayerUiState
import kotlinx.coroutines.flow.StateFlow
import com.aether.music.mobile.data.AndroidAudioOutput
import com.aether.music.mobile.data.AppLanguage
import com.aether.music.mobile.data.ConnectDeviceInfo
import com.aether.music.mobile.data.EQ_FREQUENCIES_HZ
import com.aether.music.mobile.data.EqPreset
import com.aether.music.mobile.data.InnerTubeClient
import com.aether.music.mobile.data.JamRoom
import com.aether.music.mobile.data.JamStatus
import com.aether.music.mobile.data.LyricsResult
import com.aether.music.mobile.data.PlayerAudioSettings
import com.aether.music.mobile.data.RepeatMode
import com.aether.music.mobile.data.Track
import com.aether.music.mobile.data.UiStrings
import com.aether.music.mobile.ui.share.ShareMode
import com.aether.music.mobile.ui.theme.AetherColors
import com.aether.music.mobile.ui.theme.extractAccentFromArtwork
import com.aether.music.mobile.ui.theme.formatMillis
import okhttp3.OkHttpClient

@Composable
fun FloatingMiniPlayer(
    state: PlayerUiState,
    progressFlow: StateFlow<PlayerProgress>,
    isLiked: Boolean,
    accentColor: Color,
    onExpand: () -> Unit,
    onTogglePlay: () -> Unit,
    onToggleLike: () -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
    modifier: Modifier = Modifier
) {
    val track = state.currentTrack ?: return
    val dockColor by animateColorAsState(
        targetValue = Color(
            red = (accentColor.red * 0.42f + 0.08f).coerceIn(0f, 1f),
            green = (accentColor.green * 0.42f + 0.08f).coerceIn(0f, 1f),
            blue = (accentColor.blue * 0.42f + 0.10f).coerceIn(0f, 1f),
            alpha = 0.98f
        ),
        label = "miniDock"
    )
    var dragAccum by remember { mutableFloatStateOf(0f) }

    Surface(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 4.dp)
            .shadow(16.dp, RoundedCornerShape(16.dp))
            .clip(RoundedCornerShape(16.dp))
            .border(
                width = 1.dp,
                brush = Brush.verticalGradient(
                    listOf(Color.White.copy(alpha = 0.24f), Color.White.copy(alpha = 0.05f))
                ),
                shape = RoundedCornerShape(16.dp)
            )
            .pointerInput(track.id) {
                detectHorizontalDragGestures(
                    onDragEnd = {
                        if (dragAccum < -80f) onNext()
                        else if (dragAccum > 80f) onPrev()
                        dragAccum = 0f
                    },
                    onHorizontalDrag = { _, dragAmount ->
                        dragAccum += dragAmount
                    }
                )
            }
            .clickable(onClick = onExpand),
        color = dockColor.copy(alpha = 0.90f),
        shape = RoundedCornerShape(16.dp)
    ) {
        Column {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 7.dp)
            ) {
                ArtworkImage(url = track.artworkUrl, size = 42.dp, cornerRadius = 6.dp)
                Spacer(Modifier.width(10.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = track.title,
                        color = Color.White,
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    MiniArtistAndTime(
                        artist = track.artist,
                        progressFlow = progressFlow,
                        isMixing = state.isMixing
                    )
                }
                IconButton(onClick = onToggleLike, modifier = Modifier.size(36.dp)) {
                    Icon(
                        imageVector = if (isLiked) Icons.Rounded.CheckCircle else Icons.Rounded.FavoriteBorder,
                        contentDescription = null,
                        tint = if (isLiked) AetherColors.AccentGreen else Color.White,
                        modifier = Modifier.size(20.dp)
                    )
                }
                IconButton(onClick = onTogglePlay, modifier = Modifier.size(38.dp)) {
                    if (state.isBuffering) {
                        CircularProgressIndicator(
                            color = Color.White,
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(18.dp)
                        )
                    } else {
                        Icon(
                            imageVector = if (state.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                            contentDescription = null,
                            tint = Color.White,
                            modifier = Modifier.size(26.dp)
                        )
                    }
                }
            }

            MiniProgressBar(progressFlow = progressFlow)
            Spacer(Modifier.height(2.dp))
        }
    }
}

@Composable
private fun MiniArtistAndTime(
    artist: String,
    progressFlow: StateFlow<PlayerProgress>,
    isMixing: Boolean
) {
    val prog by progressFlow.collectAsState()
    val elapsed = formatMillis(prog.progressMs)
    val total = if (prog.durationMs > 0L) " / ${formatMillis(prog.durationMs)}" else ""
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = artist,
            color = Color.White.copy(alpha = 0.72f),
            fontSize = 12.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false)
        )
        Text(
            text = "  •  $elapsed$total${if (isMixing) " • MIX" else ""}",
            color = if (isMixing) AetherColors.AccentGreen else Color.White.copy(alpha = 0.58f),
            fontSize = 11.sp,
            maxLines = 1
        )
    }
}

@Composable
private fun MiniProgressBar(progressFlow: StateFlow<PlayerProgress>) {
    val prog by progressFlow.collectAsState()
    val pct = if (prog.durationMs > 0) (prog.progressMs.toFloat() / prog.durationMs).coerceIn(0f, 1f) else 0f
    Canvas(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp)
            .height(3.dp)
    ) {
        val h = size.height
        val radius = CornerRadius(h / 2f, h / 2f)
        drawRoundRect(
            color = Color.White.copy(alpha = 0.22f),
            topLeft = Offset.Zero,
            size = Size(size.width, h),
            cornerRadius = radius
        )
        val fillW = (size.width * pct).coerceIn(0f, size.width)
        if (fillW > 0f) {
            drawRoundRect(
                color = Color.White,
                topLeft = Offset.Zero,
                size = Size(fillW, h),
                cornerRadius = radius
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NowPlayingDialog(
    state: PlayerUiState,
    progressFlow: StateFlow<PlayerProgress>,
    settings: PlayerAudioSettings,
    strings: UiStrings,
    isLiked: Boolean,
    lyrics: LyricsResult?,
    loadingLyrics: Boolean,
    onDismiss: () -> Unit,
    onTogglePlay: () -> Unit,
    onSeekTo: (Long) -> Unit,
    onNext: () -> Unit,
    onPrev: () -> Unit,
    onMixNext: () -> Unit,
    onToggleShuffle: () -> Unit,
    onCycleRepeat: () -> Unit,
    onToggleLike: () -> Unit,
    onStartRadio: () -> Unit,
    onOpenEqualizer: () -> Unit,
    onOpenDevices: () -> Unit,
    onOpenArtist: ((String) -> Unit)? = null,
    onJumpQueueIndex: (Int) -> Unit,
    onRemoveQueueIndex: (Int) -> Unit,
    canvasMedia: InnerTubeClient.CanvasMedia? = null,
    httpClient: OkHttpClient? = null,
    onShare: ((ShareMode, Bitmap?) -> Unit)? = null
) {
    val track = state.currentTrack ?: return
    val context = LocalContext.current
    var rawAccent by remember(track.id) { mutableStateOf(Color(0xFF3E2D6B)) }
    LaunchedEffect(track.artworkUrl) {
        rawAccent = extractAccentFromArtwork(context, track.artworkUrl, Color(0xFF3E2D6B))
    }
    val topBg by animateColorAsState(targetValue = rawAccent, label = "npTop")
    val midBg by animateColorAsState(
        targetValue = Color(
            red = rawAccent.red * 0.42f,
            green = rawAccent.green * 0.42f,
            blue = rawAccent.blue * 0.42f,
            alpha = 1f
        ),
        label = "npMid"
    )

    var showQueueSheet by remember { mutableStateOf(false) }
    var showFullLyrics by remember { mutableStateOf(false) }
    var canvasEnabled by remember { mutableStateOf(true) }
    var captureCanvasFrame by remember { mutableStateOf<(() -> Bitmap?)?>(null) }
    var scrubbing by remember { mutableStateOf(false) }
    var scrubMs by remember { mutableFloatStateOf(0f) }

    val hasCanvasVideo = !canvasMedia?.videoUrl.isNullOrBlank() && httpClient != null
    val showLiveCanvas = hasCanvasVideo && canvasEnabled && !showFullLyrics

    val artScale by animateFloatAsState(
        targetValue = if (state.isPlaying) 1f else 0.94f,
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "artScale"
    )

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        0.0f to topBg,
                        0.55f to midBg,
                        1.0f to Color(0xFF0A0A0D)
                    )
                )
        ) {
            if (showLiveCanvas && canvasMedia?.videoUrl != null && httpClient != null) {
                VideoCanvasBackground(
                    videoUrl = canvasMedia.videoUrl,
                    userAgent = canvasMedia.userAgent,
                    httpClient = httpClient,
                    isPlaying = state.isPlaying,
                    onFrameCapturerReady = { captureCanvasFrame = it }
                )
                // Spotify-style cinematic vignette over Canvas so controls remain crisp
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(
                            Brush.verticalGradient(
                                0.0f to Color(0x8808080D),
                                0.30f to Color(0x2808080D),
                                0.62f to Color(0xB808080D),
                                1.0f to Color(0xF508080D)
                            )
                        )
                )
            }

            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .statusBarsPadding()
                    .navigationBarsPadding()
            ) {
                if (showFullLyrics) {
                    FullScreenLyricsOverlay(
                        track = track,
                        accentColor = rawAccent,
                        state = state,
                        progressFlow = progressFlow,
                        lyrics = lyrics,
                        loading = loadingLyrics,
                        emptyText = strings.noLyricsFound,
                        onClose = { showFullLyrics = false },
                        onTogglePlay = onTogglePlay,
                        onSeekMs = onSeekTo,
                        onShareLyrics = onShare?.let { share ->
                            { share(ShareMode.LYRICS, captureCanvasFrame?.invoke()) }
                        }
                    )
                } else {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .verticalScroll(rememberScrollState())
                            .padding(horizontal = 22.dp)
                            .padding(bottom = 28.dp)
                    ) {
                        // Clean Spotify Top Header
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(top = 6.dp, bottom = 14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            IconButton(onClick = onDismiss) {
                                Icon(
                                    imageVector = Icons.Rounded.KeyboardArrowDown,
                                    contentDescription = null,
                                    tint = Color.White,
                                    modifier = Modifier.size(30.dp)
                                )
                            }
                            Column(
                                horizontalAlignment = Alignment.CenterHorizontally,
                                modifier = Modifier.weight(1f)
                            ) {
                                Text(
                                    text = if (showLiveCanvas) "VIDEO CANVAS" else strings.nowPlaying,
                                    fontSize = 10.sp,
                                    fontWeight = FontWeight.Bold,
                                    letterSpacing = 1.4.sp,
                                    color = if (showLiveCanvas) AetherColors.AccentGreen else Color.White.copy(alpha = 0.72f)
                                )
                                Text(
                                    text = track.album ?: track.artist,
                                    fontSize = 12.5.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = Color.White,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                if (hasCanvasVideo) {
                                    IconButton(
                                        onClick = { canvasEnabled = !canvasEnabled },
                                        modifier = Modifier.size(38.dp)
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.Movie,
                                            contentDescription = "Canvas",
                                            tint = if (canvasEnabled) AetherColors.AccentGreen else Color.White.copy(alpha = 0.7f),
                                            modifier = Modifier.size(21.dp)
                                        )
                                    }
                                }
                                IconButton(onClick = onOpenEqualizer, modifier = Modifier.size(38.dp)) {
                                    Icon(
                                        imageVector = Icons.Rounded.Tune,
                                        contentDescription = strings.equalizer,
                                        tint = if (settings.eqEnabled) AetherColors.AccentGreen else Color.White
                                    )
                                }
                            }
                        }

                        // Large Crisp Album Artwork (or transparent breather space when full-bleed Canvas is active!)
                        if (showLiveCanvas) {
                            Spacer(Modifier.height(310.dp))
                        } else {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(vertical = 8.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                ArtworkImage(
                                    url = track.artworkUrl,
                                    size = 330.dp,
                                    cornerRadius = 12.dp,
                                    highRes = true,
                                    modifier = Modifier
                                        .fillMaxWidth(0.94f)
                                        .aspectRatio(1f)
                                        .graphicsLayer {
                                            scaleX = artScale
                                            scaleY = artScale
                                        }
                                        .shadow(24.dp, RoundedCornerShape(12.dp))
                                )
                            }
                        }

                    Spacer(Modifier.height(22.dp))

                    // Title + Artist + Like check
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = track.title,
                                fontSize = 21.sp,
                                fontWeight = FontWeight.ExtraBold,
                                color = Color.White,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = track.artist,
                                fontSize = 15.sp,
                                color = Color.White.copy(alpha = 0.74f),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.clickable(enabled = !track.artistId.isNullOrBlank()) {
                                    track.artistId?.let { aid ->
                                        onDismiss()
                                        onOpenArtist?.invoke(aid)
                                    }
                                }
                            )
                        }
                        Spacer(Modifier.width(8.dp))
                        IconButton(onClick = onToggleLike, modifier = Modifier.size(40.dp)) {
                            Icon(
                                imageVector = if (isLiked) Icons.Rounded.CheckCircle else Icons.Rounded.FavoriteBorder,
                                contentDescription = null,
                                tint = if (isLiked) AetherColors.AccentGreen else Color.White,
                                modifier = Modifier.size(28.dp)
                            )
                        }
                    }

                    Spacer(Modifier.height(14.dp))

                    // Sleek Custom Spotify Seek Bar (scoped progress collection)
                    val prog by progressFlow.collectAsState()
                    val durMs = prog.durationMs.coerceAtLeast(1L)
                    val shownMs = if (scrubbing) scrubMs.toLong() else prog.progressMs.coerceIn(0L, durMs)
                    val fraction = (shownMs.toFloat() / durMs.toFloat()).coerceIn(0f, 1f)

                    SleekSeekBar(
                        fraction = fraction,
                        onScrub = { frac ->
                            scrubbing = true
                            scrubMs = frac * durMs
                        },
                        onScrubFinish = {
                            onSeekTo(scrubMs.toLong())
                            scrubbing = false
                        }
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(formatMillis(shownMs), fontSize = 11.5.sp, color = Color.White.copy(alpha = 0.68f))
                        Text(formatMillis(prog.durationMs), fontSize = 11.5.sp, color = Color.White.copy(alpha = 0.68f))
                    }

                    Spacer(Modifier.height(10.dp))

                    // Spotify Transport Row
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        DotControlIcon(
                            icon = Icons.Rounded.Shuffle,
                            active = state.shuffle,
                            onClick = onToggleShuffle
                        )
                        IconButton(onClick = onPrev, modifier = Modifier.size(52.dp)) {
                            Icon(
                                imageVector = Icons.Rounded.SkipPrevious,
                                contentDescription = null,
                                tint = Color.White,
                                modifier = Modifier.size(38.dp)
                            )
                        }
                        Surface(
                            modifier = Modifier
                                .size(66.dp)
                                .clip(CircleShape)
                                .clickable(onClick = onTogglePlay),
                            color = Color.White,
                            shape = CircleShape
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                if (state.isBuffering) {
                                    CircularProgressIndicator(
                                        color = Color.Black,
                                        strokeWidth = 2.5.dp,
                                        modifier = Modifier.size(24.dp)
                                    )
                                } else {
                                    Icon(
                                        imageVector = if (state.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                        contentDescription = null,
                                        tint = Color.Black,
                                        modifier = Modifier.size(36.dp)
                                    )
                                }
                            }
                        }
                        IconButton(onClick = onNext, modifier = Modifier.size(52.dp)) {
                            Icon(
                                imageVector = Icons.Rounded.SkipNext,
                                contentDescription = null,
                                tint = Color.White,
                                modifier = Modifier.size(38.dp)
                            )
                        }
                        DotControlIcon(
                            icon = if (state.repeat == RepeatMode.ONE) Icons.Rounded.RepeatOne else Icons.Rounded.Repeat,
                            active = state.repeat != RepeatMode.OFF,
                            onClick = onCycleRepeat
                        )
                    }

                    Spacer(Modifier.height(14.dp))

                    // Output Device / Audio Quality + Mix Next + Radio + Queue
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier
                                .clip(RoundedCornerShape(16.dp))
                                .clickable(onClick = onOpenDevices)
                                .padding(vertical = 4.dp, horizontal = 6.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Headphones,
                                contentDescription = null,
                                tint = AetherColors.AccentGreen,
                                modifier = Modifier.size(16.dp)
                            )
                            Spacer(Modifier.width(6.dp))
                            val sourceText = buildString {
                                append(if (state.fromBackend) "PC Wi-Fi" else "Mobile")
                                append(" • ")
                                append(settings.audioQuality.name)
                                if (state.activeBitrateKbps > 0) append(" ${state.activeBitrateKbps}k")
                            }
                            Text(
                                text = sourceText,
                                color = AetherColors.AccentGreen,
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                        }

                        Row(verticalAlignment = Alignment.CenterVertically) {
                            IconButton(
                                onClick = onMixNext,
                                enabled = state.queue.size > 1,
                                modifier = Modifier.size(38.dp)
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.AutoAwesome,
                                    contentDescription = strings.mixNext,
                                    tint = if (state.isMixing) AetherColors.AccentGreen else Color.White.copy(alpha = 0.85f),
                                    modifier = Modifier.size(20.dp)
                                )
                            }
                            IconButton(onClick = onStartRadio, modifier = Modifier.size(38.dp)) {
                                Icon(
                                    imageVector = Icons.Rounded.Radio,
                                    contentDescription = strings.startRadio,
                                    tint = Color.White.copy(alpha = 0.85f),
                                    modifier = Modifier.size(20.dp)
                                )
                            }
                            if (onShare != null) {
                                IconButton(
                                    onClick = {
                                        val mode = if (showLiveCanvas) ShareMode.STORY else ShareMode.TRACK
                                        onShare(mode, captureCanvasFrame?.invoke())
                                    },
                                    modifier = Modifier.size(38.dp)
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.Share,
                                        contentDescription = "Paylaş",
                                        tint = Color.White.copy(alpha = 0.9f),
                                        modifier = Modifier.size(20.dp)
                                    )
                                }
                            }
                            IconButton(onClick = { showQueueSheet = true }, modifier = Modifier.size(38.dp)) {
                                Icon(
                                    imageVector = Icons.AutoMirrored.Rounded.QueueMusic,
                                    contentDescription = strings.queue,
                                    tint = Color.White.copy(alpha = 0.9f),
                                    modifier = Modifier.size(22.dp)
                                )
                            }
                        }
                    }

                    Spacer(Modifier.height(18.dp))

                    // Spotify Scroll-Down Lyrics Preview Card
                    val lyricsProg by progressFlow.collectAsState()
                    LyricsPreviewCard(
                        title = strings.lyrics,
                        accent = rawAccent,
                        lyrics = lyrics,
                        loading = loadingLyrics,
                        progressMs = lyricsProg.progressMs,
                        emptyText = strings.noLyricsFound,
                        onExpand = { showFullLyrics = true },
                        onShareLyrics = onShare?.let { share ->
                            { share(ShareMode.LYRICS, captureCanvasFrame?.invoke()) }
                        }
                    )
                }
            }
            }
        }
    }

    if (showQueueSheet) {
        ModalBottomSheet(
            onDismissRequest = { showQueueSheet = false },
            containerColor = AetherColors.BgSurface,
            contentColor = Color.White
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(440.dp)
                    .padding(horizontal = 16.dp)
            ) {
                Text(
                    text = strings.queue,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(bottom = 10.dp)
                )
                QueueView(
                    queue = state.queue,
                    currentIndex = state.currentIndex,
                    emptyText = strings.emptyQueue,
                    onSelectIndex = { idx ->
                        onJumpQueueIndex(idx)
                        showQueueSheet = false
                    },
                    onRemoveIndex = onRemoveQueueIndex
                )
            }
        }
    }
}

@Composable
private fun SleekSeekBar(
    fraction: Float,
    onScrub: (Float) -> Unit,
    onScrubFinish: () -> Unit
) {
    var dragging by remember { mutableStateOf(false) }
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(26.dp)
            .pointerInput(Unit) {
                detectTapGestures { offset ->
                    val f = (offset.x / size.width.toFloat()).coerceIn(0f, 1f)
                    onScrub(f)
                    onScrubFinish()
                }
            }
            .pointerInput(Unit) {
                detectHorizontalDragGestures(
                    onDragStart = { dragging = true },
                    onDragEnd = {
                        dragging = false
                        onScrubFinish()
                    },
                    onDragCancel = {
                        dragging = false
                        onScrubFinish()
                    },
                    onHorizontalDrag = { change, _ ->
                        val f = (change.position.x / size.width.toFloat()).coerceIn(0f, 1f)
                        onScrub(f)
                    }
                )
            },
        contentAlignment = Alignment.Center
    ) {
        Canvas(modifier = Modifier.fillMaxWidth().height(16.dp)) {
            val barHeight = if (dragging) 5.dp.toPx() else 3.5.dp.toPx()
            val y = (size.height - barHeight) / 2f
            drawRoundRect(
                color = Color.White.copy(alpha = 0.24f),
                topLeft = Offset(0f, y),
                size = Size(size.width, barHeight),
                cornerRadius = CornerRadius(barHeight / 2f, barHeight / 2f)
            )
            val fillWidth = (size.width * fraction).coerceIn(0f, size.width)
            drawRoundRect(
                color = Color.White,
                topLeft = Offset(0f, y),
                size = Size(fillWidth, barHeight),
                cornerRadius = CornerRadius(barHeight / 2f, barHeight / 2f)
            )
            val thumbRadius = if (dragging) 7.dp.toPx() else 5.dp.toPx()
            drawCircle(
                color = Color.White,
                radius = thumbRadius,
                center = Offset(fillWidth, size.height / 2f)
            )
        }
    }
}

@Composable
private fun DotControlIcon(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    active: Boolean,
    onClick: () -> Unit
) {
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier
            .clip(CircleShape)
            .clickable(onClick = onClick)
            .padding(8.dp)
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = if (active) AetherColors.AccentGreen else Color.White.copy(alpha = 0.85f),
            modifier = Modifier.size(23.dp)
        )
        Spacer(Modifier.height(3.dp))
        Box(
            modifier = Modifier
                .size(4.dp)
                .clip(CircleShape)
                .background(if (active) AetherColors.AccentGreen else Color.Transparent)
        )
    }
}

private val ManropeLyricsFont = FontFamily(
    Font(R.font.manrope_semibold, FontWeight.SemiBold),
    Font(R.font.manrope_bold, FontWeight.Bold),
    Font(R.font.manrope_extrabold, FontWeight.ExtraBold)
)

@Composable
private fun LyricsPreviewCard(
    title: String,
    accent: Color,
    lyrics: LyricsResult?,
    loading: Boolean,
    progressMs: Long,
    emptyText: String,
    onExpand: () -> Unit,
    onShareLyrics: (() -> Unit)? = null
) {
    val topCard = Color(
        red = (accent.red * 0.68f + 0.06f).coerceIn(0.10f, 0.48f),
        green = (accent.green * 0.68f + 0.06f).coerceIn(0.10f, 0.48f),
        blue = (accent.blue * 0.68f + 0.08f).coerceIn(0.14f, 0.54f),
        alpha = 0.96f
    )
    val botCard = Color(
        red = (accent.red * 0.34f + 0.04f).coerceIn(0.06f, 0.28f),
        green = (accent.green * 0.34f + 0.04f).coerceIn(0.06f, 0.28f),
        blue = (accent.blue * 0.38f + 0.06f).coerceIn(0.08f, 0.34f),
        alpha = 0.98f
    )
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(20.dp))
            .background(Brush.verticalGradient(listOf(topCard, botCard)))
            .border(
                width = 1.dp,
                brush = Brush.verticalGradient(
                    listOf(Color.White.copy(alpha = 0.22f), Color.White.copy(alpha = 0.06f))
                ),
                shape = RoundedCornerShape(20.dp)
            )
            .clickable(onClick = onExpand)
            .padding(18.dp)
    ) {
        Column {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = title,
                        color = Color.White,
                        fontFamily = ManropeLyricsFont,
                        fontWeight = FontWeight.ExtraBold,
                        fontSize = 15.5.sp
                    )
                    if (lyrics != null && lyrics.synced.isNotEmpty()) {
                        Spacer(Modifier.width(8.dp))
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(6.dp))
                                .background(Color.White.copy(alpha = 0.14f))
                                .padding(horizontal = 6.dp, vertical = 2.dp)
                        ) {
                            Text(
                                text = "SENKRONİZE",
                                color = Color.White.copy(alpha = 0.85f),
                                fontFamily = ManropeLyricsFont,
                                fontWeight = FontWeight.Bold,
                                fontSize = 9.sp,
                                letterSpacing = 0.8.sp
                            )
                        }
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (onShareLyrics != null && lyrics != null && (lyrics.synced.isNotEmpty() || !lyrics.plain.isNullOrBlank())) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(14.dp))
                                .background(Color.White.copy(alpha = 0.14f))
                                .clickable(onClick = onShareLyrics)
                                .padding(horizontal = 10.dp, vertical = 5.dp)
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Icon(
                                    imageVector = Icons.Rounded.Share,
                                    contentDescription = "Sözleri Paylaş",
                                    tint = Color.White,
                                    modifier = Modifier.size(13.dp)
                                )
                                Spacer(Modifier.width(4.dp))
                                Text(
                                    text = "Paylaş",
                                    color = Color.White,
                                    fontFamily = ManropeLyricsFont,
                                    fontWeight = FontWeight.Bold,
                                    fontSize = 11.sp
                                )
                            }
                        }
                        Spacer(Modifier.width(8.dp))
                    }
                    Box(
                        modifier = Modifier
                            .size(30.dp)
                            .clip(CircleShape)
                            .background(Color.White.copy(alpha = 0.14f)),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.OpenInFull,
                            contentDescription = null,
                            tint = Color.White,
                            modifier = Modifier.size(15.dp)
                        )
                    }
                }
            }
            Spacer(Modifier.height(14.dp))
            if (loading) {
                Text(
                    text = "Sözler yükleniyor...",
                    color = Color.White.copy(alpha = 0.65f),
                    fontFamily = ManropeLyricsFont,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold
                )
            } else if (lyrics == null || (lyrics.synced.isEmpty() && lyrics.plain.isNullOrBlank())) {
                Text(
                    text = emptyText,
                    color = Color.White.copy(alpha = 0.68f),
                    fontFamily = ManropeLyricsFont,
                    fontSize = 14.sp
                )
            } else if (lyrics.synced.isNotEmpty()) {
                val activeIdx = lyrics.synced.indexOfLast { it.timeMs <= progressMs }.coerceAtLeast(0)
                AnimatedContent(
                    targetState = activeIdx,
                    transitionSpec = {
                        (slideInVertically(tween(340)) { it / 4 } + fadeIn(tween(320))) togetherWith
                            (slideOutVertically(tween(220)) { -it / 4 } + fadeOut(tween(200)))
                    },
                    label = "lyricsPreviewSlide"
                ) { idx ->
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (idx > 0) {
                            Text(
                                text = lyrics.synced[idx - 1].text,
                                color = Color.White.copy(alpha = 0.34f),
                                fontFamily = ManropeLyricsFont,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.SemiBold,
                                lineHeight = 21.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(
                                modifier = Modifier
                                    .width(3.dp)
                                    .height(22.dp)
                                    .clip(RoundedCornerShape(2.dp))
                                    .background(Color.White)
                            )
                            Spacer(Modifier.width(10.dp))
                            Text(
                                text = lyrics.synced[idx].text,
                                color = Color.White,
                                fontFamily = ManropeLyricsFont,
                                fontSize = 19.5.sp,
                                fontWeight = FontWeight.ExtraBold,
                                lineHeight = 26.sp
                            )
                        }
                        lyrics.synced.drop(idx + 1).take(2).forEachIndexed { nextOff, line ->
                            Text(
                                text = line.text,
                                color = Color.White.copy(alpha = if (nextOff == 0) 0.60f else 0.36f),
                                fontFamily = ManropeLyricsFont,
                                fontSize = 16.sp,
                                fontWeight = FontWeight.Bold,
                                lineHeight = 22.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
            } else {
                Text(
                    text = lyrics.plain.orEmpty().lines().take(6).joinToString("\n"),
                    color = Color.White.copy(alpha = 0.92f),
                    fontFamily = ManropeLyricsFont,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                    lineHeight = 24.sp
                )
            }
        }
    }
}

@Composable
private fun FullScreenLyricsOverlay(
    track: Track,
    accentColor: Color,
    state: PlayerUiState,
    progressFlow: StateFlow<PlayerProgress>,
    lyrics: LyricsResult?,
    loading: Boolean,
    emptyText: String,
    onClose: () -> Unit,
    onTogglePlay: () -> Unit,
    onSeekMs: (Long) -> Unit,
    onShareLyrics: (() -> Unit)? = null
) {
    val prog by progressFlow.collectAsState()
    val durMs = prog.durationMs.coerceAtLeast(1L)
    var scrubbing by remember { mutableStateOf(false) }
    var scrubMs by remember { mutableFloatStateOf(0f) }
    val shownMs = if (scrubbing) scrubMs.toLong() else prog.progressMs.coerceIn(0L, durMs)
    val fraction = (shownMs.toFloat() / durMs.toFloat()).coerceIn(0f, 1f)

    val bgTop = Color(
        red = (accentColor.red * 0.72f + 0.05f).coerceIn(0.10f, 0.46f),
        green = (accentColor.green * 0.72f + 0.05f).coerceIn(0.10f, 0.46f),
        blue = (accentColor.blue * 0.72f + 0.07f).coerceIn(0.14f, 0.52f),
        alpha = 1f
    )
    val bgBot = Color(0xFF0A0A10)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Brush.verticalGradient(0.0f to bgTop, 0.65f to bgTop.copy(alpha = 0.55f), 1.0f to bgBot))
            .padding(horizontal = 20.dp, vertical = 10.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            ArtworkImage(url = track.artworkUrl, size = 40.dp, cornerRadius = 8.dp)
            Spacer(Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    track.title,
                    color = Color.White,
                    fontFamily = ManropeLyricsFont,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 15.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    track.artist,
                    color = Color.White.copy(alpha = 0.72f),
                    fontFamily = ManropeLyricsFont,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 12.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            if (onShareLyrics != null && lyrics != null && (lyrics.synced.isNotEmpty() || !lyrics.plain.isNullOrBlank())) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(16.dp))
                        .background(Color.White.copy(alpha = 0.16f))
                        .clickable(onClick = onShareLyrics)
                        .padding(horizontal = 11.dp, vertical = 6.dp)
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Rounded.Share, contentDescription = "Sözleri Paylaş", tint = Color.White, modifier = Modifier.size(14.dp))
                        Spacer(Modifier.width(5.dp))
                        Text("Paylaş", color = Color.White, fontFamily = ManropeLyricsFont, fontWeight = FontWeight.Bold, fontSize = 11.5.sp)
                    }
                }
                Spacer(Modifier.width(6.dp))
            }
            IconButton(onClick = onClose) {
                Icon(Icons.Rounded.Close, contentDescription = null, tint = Color.White)
            }
        }
        Spacer(Modifier.height(12.dp))
        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            LyricsView(
                lyrics = lyrics,
                loading = loading,
                progressMs = prog.progressMs,
                emptyText = emptyText,
                onSeekMs = onSeekMs
            )
        }
        Spacer(Modifier.height(10.dp))
        SleekSeekBar(
            fraction = fraction,
            onScrub = { frac ->
                scrubbing = true
                scrubMs = frac * durMs
            },
            onScrubFinish = {
                onSeekMs(scrubMs.toLong())
                scrubbing = false
            }
        )
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(formatMillis(shownMs), fontSize = 11.sp, color = Color.White.copy(alpha = 0.68f))
            Text(formatMillis(prog.durationMs), fontSize = 11.sp, color = Color.White.copy(alpha = 0.68f))
        }
        Spacer(Modifier.height(6.dp))
        Row(
            modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
            horizontalArrangement = Arrangement.Center
        ) {
            Surface(
                modifier = Modifier
                    .size(56.dp)
                    .clip(CircleShape)
                    .clickable(onClick = onTogglePlay),
                color = Color.White,
                shape = CircleShape
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = if (state.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                        contentDescription = null,
                        tint = Color.Black,
                        modifier = Modifier.size(30.dp)
                    )
                }
            }
        }
    }
}

@Composable
private fun LyricsView(
    lyrics: LyricsResult?,
    loading: Boolean,
    progressMs: Long,
    emptyText: String,
    onSeekMs: (Long) -> Unit
) {
    if (loading) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            CircularProgressIndicator(color = Color.White)
        }
        return
    }
    if (lyrics == null || (lyrics.synced.isEmpty() && lyrics.plain.isNullOrBlank())) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(text = emptyText, color = Color.White.copy(alpha = 0.7f), fontSize = 15.sp, textAlign = TextAlign.Center)
        }
        return
    }
    if (lyrics.synced.isNotEmpty()) {
        val activeIndex = lyrics.synced.indexOfLast { it.timeMs <= progressMs }.coerceAtLeast(0)
        val listState = rememberLazyListState()
        LaunchedEffect(activeIndex) {
            if (activeIndex >= 0) {
                listState.animateScrollToItem((activeIndex - 2).coerceAtLeast(0))
            }
        }
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            itemsIndexed(lyrics.synced) { idx, line ->
                val isCurrent = idx == activeIndex
                val lineColor by animateColorAsState(
                    targetValue = if (isCurrent) Color.White else Color.White.copy(alpha = 0.36f),
                    animationSpec = tween(360),
                    label = "lyricColor"
                )
                val lineScale by animateFloatAsState(
                    targetValue = if (isCurrent) 1.04f else 0.96f,
                    animationSpec = spring(dampingRatio = 0.85f, stiffness = 280f),
                    label = "lyricScale"
                )
                Text(
                    text = line.text,
                    color = lineColor,
                    fontSize = 21.sp,
                    fontWeight = FontWeight.Bold,
                    lineHeight = 28.sp,
                    modifier = Modifier
                        .fillMaxWidth()
                        .graphicsLayer {
                            scaleX = lineScale
                            scaleY = lineScale
                            transformOrigin = TransformOrigin(0f, 0.5f)
                        }
                        .clip(RoundedCornerShape(8.dp))
                        .clickable { onSeekMs(line.timeMs) }
                        .padding(horizontal = 4.dp, vertical = 4.dp)
                )
            }
        }
    } else {
        Column(modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            Text(
                text = lyrics.plain.orEmpty(),
                color = Color.White,
                fontSize = 17.sp,
                fontWeight = FontWeight.Medium,
                lineHeight = 27.sp
            )
        }
    }
}

@Composable
private fun QueueView(
    queue: List<Track>,
    currentIndex: Int,
    emptyText: String,
    onSelectIndex: (Int) -> Unit,
    onRemoveIndex: (Int) -> Unit
) {
    if (queue.isEmpty()) {
        Text(text = emptyText, color = AetherColors.TextSecondary)
        return
    }
    LazyColumn(modifier = Modifier.fillMaxSize()) {
        itemsIndexed(queue, key = { idx, t -> "${t.id}_$idx" }) { idx, track ->
            val current = idx == currentIndex
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onSelectIndex(idx) }
                    .padding(vertical = 8.dp, horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                ArtworkImage(url = track.artworkUrl, size = 44.dp, cornerRadius = 6.dp)
                Spacer(Modifier.width(10.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        track.title,
                        color = if (current) AetherColors.AccentGreen else AetherColors.TextPrimary,
                        fontWeight = if (current) FontWeight.Bold else FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        fontSize = 14.sp
                    )
                    Text(
                        track.artist,
                        color = AetherColors.TextSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        fontSize = 12.sp
                    )
                }
                if (!current) {
                    IconButton(onClick = { onRemoveIndex(idx) }) {
                        Icon(Icons.Rounded.DeleteOutline, contentDescription = null, tint = AetherColors.TextMuted)
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun EqualizerBottomSheet(
    settings: PlayerAudioSettings,
    strings: UiStrings,
    onDismiss: () -> Unit,
    onToggleEnabled: (Boolean) -> Unit,
    onToggleBassBoost: (Boolean) -> Unit,
    onSelectPreset: (EqPreset) -> Unit,
    onBandChange: (Int, Float) -> Unit
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = AetherColors.BgSurface,
        contentColor = AetherColors.TextPrimary
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 18.dp)
                .padding(bottom = 28.dp)
                .verticalScroll(rememberScrollState())
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text(strings.eqTitle, fontSize = 19.sp, fontWeight = FontWeight.Bold)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Switch(
                        checked = settings.eqEnabled,
                        onCheckedChange = onToggleEnabled,
                        colors = SwitchDefaults.colors(checkedTrackColor = AetherColors.AccentGreen)
                    )
                    Spacer(Modifier.width(4.dp))
                    IconButton(onClick = onDismiss) {
                        Icon(Icons.Rounded.Close, contentDescription = null)
                    }
                }
            }

            EqCurveCanvas(bands = settings.eqBands, enabled = settings.eqEnabled)
            Spacer(Modifier.height(10.dp))

            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                EqPreset.entries.filter { it != EqPreset.CUSTOM }.forEach { preset ->
                    val label = if (settings.language == AppLanguage.TR) preset.labelTr else preset.labelEn
                    FilterChip(
                        selected = settings.eqPreset == preset,
                        onClick = { onSelectPreset(preset) },
                        label = { Text(label, fontSize = 12.sp) }
                    )
                }
            }

            Spacer(Modifier.height(12.dp))

            EQ_FREQUENCIES_HZ.forEachIndexed { idx, hz ->
                val valDb = settings.eqBands.getOrElse(idx) { 0f }
                val hzLabel = if (hz >= 1000) "${hz / 1000} kHz" else "$hz Hz"
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(hzLabel, fontSize = 12.sp, color = AetherColors.TextSecondary, modifier = Modifier.width(56.dp))
                    Slider(
                        value = valDb,
                        onValueChange = { onBandChange(idx, it) },
                        valueRange = -12f..12f,
                        enabled = settings.eqEnabled,
                        modifier = Modifier.weight(1f),
                        colors = SliderDefaults.colors(
                            thumbColor = AetherColors.AccentGreen,
                            activeTrackColor = AetherColors.AccentGreen
                        )
                    )
                    Text(
                        text = "%+.0f dB".format(valDb),
                        fontSize = 11.sp,
                        color = AetherColors.TextPrimary,
                        modifier = Modifier.width(44.dp),
                        textAlign = TextAlign.End
                    )
                }
            }

            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(strings.eqBassBoost, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                Switch(
                    checked = settings.bassBoost,
                    onCheckedChange = onToggleBassBoost,
                    colors = SwitchDefaults.colors(checkedTrackColor = AetherColors.AccentGreen)
                )
            }
        }
    }
}

@Composable
private fun EqCurveCanvas(bands: List<Float>, enabled: Boolean) {
    Surface(
        color = AetherColors.BgVoid,
        shape = RoundedCornerShape(12.dp),
        modifier = Modifier
            .fillMaxWidth()
            .height(88.dp)
    ) {
        Canvas(modifier = Modifier.fillMaxSize().padding(horizontal = 14.dp, vertical = 12.dp)) {
            val midY = size.height / 2f
            drawLine(
                color = Color.White.copy(alpha = 0.12f),
                start = Offset(0f, midY),
                end = Offset(size.width, midY),
                strokeWidth = 2f
            )
            val path = Path()
            val stepX = size.width / (bands.size - 1).coerceAtLeast(1)
            bands.forEachIndexed { idx, db ->
                val x = idx * stepX
                val norm = (db.coerceIn(-12f, 12f) / 12f)
                val y = midY - norm * (size.height * 0.42f)
                if (idx == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            drawPath(
                path = path,
                color = if (enabled) AetherColors.AccentGreen else AetherColors.TextMuted,
                style = Stroke(width = 5f, cap = StrokeCap.Round)
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ConnectAndJamSheet(
    strings: UiStrings,
    outputs: List<AndroidAudioOutput>,
    connectDevices: List<ConnectDeviceInfo>,
    hasActiveTrack: Boolean,
    jamRoom: JamRoom?,
    jamStatus: JamStatus,
    jamError: String?,
    onDismiss: () -> Unit,
    onRefreshDevices: () -> Unit,
    onSelectOutput: (Int) -> Unit,
    onTransferToDevice: (ConnectDeviceInfo) -> Unit,
    onCreateJam: () -> Unit,
    onJoinJam: (String) -> Unit,
    onLeaveJam: () -> Unit
) {
    val clipboard = LocalClipboardManager.current
    var jamCodeInput by remember { mutableStateOf("") }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = AetherColors.BgSurface,
        contentColor = Color.White
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 18.dp)
                .padding(bottom = 28.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text(strings.connectDevicesTitle, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                Row {
                    IconButton(onClick = onRefreshDevices) {
                        Icon(Icons.Rounded.Refresh, contentDescription = null, tint = Color.White)
                    }
                    IconButton(onClick = onDismiss) {
                        Icon(Icons.Rounded.Close, contentDescription = null, tint = Color.White)
                    }
                }
            }

            // 1. Phone Audio Outputs (Speaker / Bluetooth / Wired)
            Text(
                strings.audioOutputsTitle,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                color = AetherColors.TextSecondary
            )
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                outputs.forEach { out ->
                    Surface(
                        color = if (out.isActive) AetherColors.AccentViolet.copy(alpha = 0.22f) else AetherColors.BgElevated,
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .clickable { onSelectOutput(out.id) }
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 11.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Icon(
                                imageVector = when {
                                    out.isBluetooth -> Icons.Rounded.BluetoothAudio
                                    out.isWired -> Icons.Rounded.Headphones
                                    else -> Icons.Rounded.Speaker
                                },
                                contentDescription = null,
                                tint = if (out.isActive) AetherColors.AccentGreen else Color.White,
                                modifier = Modifier.size(20.dp)
                            )
                            Spacer(Modifier.width(10.dp))
                            Text(
                                out.name,
                                color = Color.White,
                                fontWeight = if (out.isActive) FontWeight.Bold else FontWeight.Medium,
                                fontSize = 13.5.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f)
                            )
                            if (out.isActive) {
                                Icon(Icons.Rounded.Check, contentDescription = null, tint = AetherColors.AccentGreen, modifier = Modifier.size(18.dp))
                            }
                        }
                    }
                }
            }

            HorizontalDivider(color = AetherColors.BorderSubtle)

            // 2. Spotify-Connect style transfer to PC Desktop
            Text(
                strings.transferToDevice,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                color = AetherColors.TextSecondary
            )
            if (connectDevices.isEmpty()) {
                Text(strings.noOtherDevices, color = AetherColors.TextMuted, fontSize = 12.5.sp)
            } else {
                connectDevices.forEach { dev ->
                    Surface(
                        color = if (dev.playing) Color(0xFF14241D) else AetherColors.BgElevated,
                        shape = RoundedCornerShape(10.dp),
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .clickable(enabled = hasActiveTrack) { onTransferToDevice(dev) }
                    ) {
                        Row(
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 11.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Icon(
                                Icons.Rounded.Laptop,
                                contentDescription = null,
                                tint = if (dev.playing) AetherColors.AccentGreen else AetherColors.AccentCyan,
                                modifier = Modifier.size(20.dp)
                            )
                            Spacer(Modifier.width(10.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    if (dev.playing) "${dev.name} • Çalıyor" else dev.name,
                                    color = if (dev.playing) AetherColors.AccentGreen else Color.White,
                                    fontWeight = FontWeight.SemiBold,
                                    fontSize = 13.5.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                                Text(
                                    dev.track?.let { "${it.title} • ${it.artist}" } ?: strings.transferToDevice,
                                    color = AetherColors.TextSecondary,
                                    fontSize = 11.5.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                            Icon(Icons.AutoMirrored.Rounded.Send, contentDescription = null, tint = AetherColors.AccentGreen, modifier = Modifier.size(18.dp))
                        }
                    }
                }
            }

            HorizontalDivider(color = AetherColors.BorderSubtle)

            // 3. Listen Together (Jam) via Supabase Realtime
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Icon(Icons.Rounded.Group, contentDescription = null, tint = AetherColors.AccentVioletBright, modifier = Modifier.size(18.dp))
                Text(strings.jamTitle, fontSize = 15.sp, fontWeight = FontWeight.Bold)
            }

            if (jamRoom != null) {
                Surface(
                    color = AetherColors.BgElevated,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column {
                                Text(jamRoom.code, color = AetherColors.AccentGreen, fontWeight = FontWeight.ExtraBold, fontSize = 17.sp)
                                Text(
                                    "${jamRoom.members.size} ${strings.jamMembers} • ${jamStatus.name}",
                                    color = AetherColors.TextSecondary,
                                    fontSize = 12.sp
                                )
                            }
                            Row {
                                IconButton(onClick = { clipboard.setText(AnnotatedString(jamRoom.code)) }) {
                                    Icon(Icons.Rounded.ContentCopy, contentDescription = null, tint = Color.White, modifier = Modifier.size(18.dp))
                                }
                                OutlinedButton(onClick = onLeaveJam) {
                                    Text(strings.leaveJam, fontSize = 12.sp, color = AetherColors.Danger)
                                }
                            }
                        }
                    }
                }
            } else {
                Button(
                    onClick = onCreateJam,
                    colors = ButtonDefaults.buttonColors(containerColor = AetherColors.AccentViolet),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text(strings.createJam, fontWeight = FontWeight.Bold)
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    OutlinedTextField(
                        value = jamCodeInput,
                        onValueChange = { jamCodeInput = it.uppercase() },
                        placeholder = { Text(strings.jamCodeHint, fontSize = 12.sp) },
                        singleLine = true,
                        modifier = Modifier.weight(1f)
                    )
                    Button(
                        onClick = { onJoinJam(jamCodeInput) },
                        enabled = jamCodeInput.isNotBlank() && jamStatus != JamStatus.CONNECTING
                    ) {
                        Text(strings.joinJam, fontSize = 12.sp)
                    }
                }
            }

            if (!jamError.isNullOrBlank()) {
                Text(jamError, color = AetherColors.Danger, fontSize = 12.sp)
            }
        }
    }
}
