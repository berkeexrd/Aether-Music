package com.aether.music.mobile.ui.components

import android.graphics.Bitmap
import android.graphics.Matrix
import android.view.TextureView
import androidx.annotation.OptIn
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.VideoSize
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import okhttp3.OkHttpClient

/**
 * Muted, looping vertical-fill Video Canvas player backed by Media3 ExoPlayer + TextureView.
 * Smoothly fades in on first rendered frame and exposes instant live-frame capture for Story sharing.
 */
@OptIn(UnstableApi::class)
@Composable
fun VideoCanvasBackground(
    videoUrl: String,
    userAgent: String,
    httpClient: OkHttpClient,
    isPlaying: Boolean,
    modifier: Modifier = Modifier,
    onFrameCapturerReady: ((() -> Bitmap?) -> Unit)? = null
) {
    val context = LocalContext.current
    var hasRenderedFrame by remember(videoUrl) { mutableStateOf(false) }
    var videoW by remember(videoUrl) { mutableStateOf(0) }
    var videoH by remember(videoUrl) { mutableStateOf(0) }
    var textureRef by remember { mutableStateOf<TextureView?>(null) }

    val exoPlayer = remember(videoUrl) {
        val dsFactory = OkHttpDataSource.Factory(httpClient)
            .setUserAgent(userAgent)
            .setDefaultRequestProperties(mapOf("Accept-Encoding" to "identity"))
        ExoPlayer.Builder(context)
            .setMediaSourceFactory(DefaultMediaSourceFactory(dsFactory))
            .build()
            .apply {
                volume = 0f
                repeatMode = Player.REPEAT_MODE_ONE
                setMediaItem(MediaItem.fromUri(videoUrl))
                prepare()
                // Skip black intro title cards on official music videos
                seekTo(15_000L)
                playWhenReady = isPlaying
            }
    }

    LaunchedEffect(isPlaying, exoPlayer) {
        exoPlayer.playWhenReady = isPlaying
    }

    DisposableEffect(exoPlayer) {
        val listener = object : Player.Listener {
            override fun onRenderedFirstFrame() {
                hasRenderedFrame = true
            }

            override fun onVideoSizeChanged(videoSize: VideoSize) {
                videoW = videoSize.width
                videoH = videoSize.height
                textureRef?.let { tv -> applyCenterCrop(tv, videoW, videoH) }
            }
        }
        exoPlayer.addListener(listener)
        onDispose {
            onFrameCapturerReady?.invoke { null }
            exoPlayer.removeListener(listener)
            exoPlayer.clearVideoTextureView(textureRef)
            exoPlayer.release()
        }
    }

    val fadeAlpha by animateFloatAsState(
        targetValue = if (hasRenderedFrame) 1f else 0f,
        animationSpec = tween(durationMillis = 520),
        label = "canvasFade"
    )

    Box(modifier = modifier.fillMaxSize().alpha(fadeAlpha)) {
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                TextureView(ctx).apply {
                    isOpaque = false
                    addOnLayoutChangeListener { v, _, _, _, _, _, _, _, _ ->
                        applyCenterCrop(v as TextureView, videoW, videoH)
                    }
                    exoPlayer.setVideoTextureView(this)
                    textureRef = this
                    onFrameCapturerReady?.invoke {
                        runCatching { if (hasRenderedFrame) getBitmap() else null }.getOrNull()
                    }
                }
            },
            update = { tv ->
                textureRef = tv
                applyCenterCrop(tv, videoW, videoH)
            }
        )
    }
}

private fun applyCenterCrop(tv: TextureView, videoW: Int, videoH: Int) {
    val vw = tv.width.toFloat()
    val vh = tv.height.toFloat()
    if (vw <= 0f || vh <= 0f || videoW <= 0 || videoH <= 0) return

    val viewRatio = vw / vh
    val videoRatio = videoW.toFloat() / videoH.toFloat()

    val scaleX: Float
    val scaleY: Float
    if (videoRatio > viewRatio) {
        scaleX = videoRatio / viewRatio
        scaleY = 1f
    } else {
        scaleX = 1f
        scaleY = viewRatio / videoRatio
    }

    val matrix = Matrix().apply {
        setScale(scaleX, scaleY, vw / 2f, vh / 2f)
    }
    tv.setTransform(matrix)
}
