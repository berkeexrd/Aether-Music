package com.aether.music.mobile.ui.share

import android.content.Context
import android.graphics.Bitmap
import android.os.Handler
import android.os.Looper
import androidx.annotation.OptIn
import androidx.media3.common.Effect
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSourceBitmapLoader
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.effect.BitmapOverlay
import androidx.media3.effect.OverlayEffect
import androidx.media3.effect.Presentation
import androidx.media3.effect.TextureOverlay
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.transformer.Composition
import androidx.media3.transformer.EditedMediaItem
import androidx.media3.transformer.Effects
import androidx.media3.transformer.ExportException
import androidx.media3.transformer.ExportResult
import androidx.media3.transformer.Transformer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import java.io.File
import kotlin.coroutines.resume

/**
 * Hardware-accelerated Media3 Transformer exporter that burns a crisp transparent 9:16 PNG overlay
 * (frosted music card + real progress + Manrope lyrics + Aether logo) directly onto an 8-second
 * moving clip of the track's Video Canvas MP4 for real animated Instagram/Snapchat Stories!
 */
@OptIn(UnstableApi::class)
object VideoStoryExporter {

    suspend fun exportMovingCanvasStory(
        context: Context,
        httpClient: OkHttpClient,
        videoUrl: String,
        userAgent: String,
        overlayBitmap: Bitmap,
        clipStartMs: Long = 15_000L,
        clipDurationMs: Long = 8_500L
    ): File? {
        val dir = File(context.cacheDir, "shared_cards").apply { mkdirs() }
        // Keep cache tiny
        dir.listFiles()?.filter { it.extension == "mp4" }
            ?.sortedByDescending { it.lastModified() }
            ?.drop(3)
            ?.forEach { it.delete() }
        val outFile = File(dir, "aether_story_${System.currentTimeMillis()}.mp4")
        if (outFile.exists()) outFile.delete()

        val ok = withContext(Dispatchers.Main) {
            suspendCancellableCoroutine<Boolean> { cont ->
                val dsFactory = OkHttpDataSource.Factory(httpClient)
                    .setUserAgent(userAgent)
                    .setDefaultRequestProperties(mapOf("Accept-Encoding" to "identity"))

                val mediaSourceFactory = DefaultMediaSourceFactory(dsFactory)

                val clippedItem = MediaItem.Builder()
                    .setUri(videoUrl)
                    .setClippingConfiguration(
                        MediaItem.ClippingConfiguration.Builder()
                            .setStartPositionMs(clipStartMs.coerceAtLeast(0L))
                            .setEndPositionMs(clipStartMs.coerceAtLeast(0L) + clipDurationMs)
                            .build()
                    )
                    .build()

                val crop916 = Presentation.createForWidthAndHeight(
                    720,
                    1280,
                    Presentation.LAYOUT_SCALE_TO_FIT_WITH_CROP
                )
                val staticOverlay: TextureOverlay = BitmapOverlay.createStaticBitmapOverlay(overlayBitmap)
                val overlayEffect = OverlayEffect(listOf(staticOverlay))

                val videoEffects: List<Effect> = listOf(crop916, overlayEffect)
                val edited = EditedMediaItem.Builder(clippedItem)
                    .setRemoveAudio(true)
                    .setEffects(Effects(emptyList(), videoEffects))
                    .build()

                val transformer = Transformer.Builder(context)
                    .setVideoMimeType(MimeTypes.VIDEO_H264)
                    .setAssetLoaderFactory(
                        androidx.media3.transformer.DefaultAssetLoaderFactory(
                            context,
                            androidx.media3.transformer.DefaultDecoderFactory.Builder(context).build(),
                            androidx.media3.common.util.Clock.DEFAULT,
                            mediaSourceFactory,
                            DataSourceBitmapLoader(context)
                        )
                    )
                    .addListener(object : Transformer.Listener {
                        override fun onCompleted(composition: Composition, exportResult: ExportResult) {
                            if (cont.isActive) cont.resume(true)
                        }

                        override fun onError(
                            composition: Composition,
                            exportResult: ExportResult,
                            exportException: ExportException
                        ) {
                            if (cont.isActive) cont.resume(false)
                        }
                    })
                    .build()

                // Safety 22-second timeout so UI never hangs on slow networks
                val mainHandler = Handler(Looper.getMainLooper())
                val timeoutRunnable = Runnable {
                    if (cont.isActive) {
                        runCatching { transformer.cancel() }
                        cont.resume(false)
                    }
                }
                mainHandler.postDelayed(timeoutRunnable, 22_000L)

                cont.invokeOnCancellation {
                    mainHandler.removeCallbacks(timeoutRunnable)
                    mainHandler.post { runCatching { transformer.cancel() } }
                }

                runCatching {
                    transformer.start(edited, outFile.absolutePath)
                }.onFailure {
                    mainHandler.removeCallbacks(timeoutRunnable)
                    if (cont.isActive) cont.resume(false)
                }
            }
        }

        return if (ok && outFile.exists() && outFile.length() > 32_000L) {
            outFile
        } else {
            outFile.delete()
            null
        }
    }
}
