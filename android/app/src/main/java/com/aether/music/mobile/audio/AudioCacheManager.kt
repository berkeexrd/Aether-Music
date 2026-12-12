package com.aether.music.mobile.audio

import android.content.Context
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.media3.database.StandaloneDatabaseProvider
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.cache.CacheDataSource
import androidx.media3.datasource.cache.LeastRecentlyUsedCacheEvictor
import androidx.media3.datasource.cache.SimpleCache
import androidx.media3.datasource.okhttp.OkHttpDataSource
import okhttp3.OkHttpClient
import java.io.File

@OptIn(UnstableApi::class)
class AudioCacheManager(
    private val context: Context,
    private val httpClient: OkHttpClient,
    initialMaxGb: Int = 7
) {
    private val cacheDir = File(context.cacheDir, "aether_audio_cache").apply { mkdirs() }
    private val dbProvider = StandaloneDatabaseProvider(context)

    @Volatile
    private var maxBytes: Long = gbToBytes(initialMaxGb)

    @Volatile
    private var simpleCache: SimpleCache = createCache(maxBytes)

    private fun gbToBytes(gb: Int): Long = gb.coerceIn(1, 7).toLong() * 1024L * 1024L * 1024L

    private fun createCache(limitBytes: Long): SimpleCache =
        SimpleCache(cacheDir, LeastRecentlyUsedCacheEvictor(limitBytes), dbProvider)

    @Synchronized
    fun getDataSourceFactory(cacheEnabled: Boolean): DataSource.Factory {
        val upstream = OkHttpDataSource.Factory(httpClient)
            .setUserAgent(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
            )
        if (!cacheEnabled) return upstream
        return CacheDataSource.Factory()
            .setCache(simpleCache)
            .setUpstreamDataSourceFactory(upstream)
            .setFlags(CacheDataSource.FLAG_IGNORE_CACHE_ON_ERROR)
    }

    @Synchronized
    fun updateMaxGb(maxGb: Int) {
        val nextBytes = gbToBytes(maxGb)
        if (nextBytes == maxBytes) return
        maxBytes = nextBytes
        runCatching { simpleCache.release() }
        simpleCache = createCache(nextBytes)
    }

    @Synchronized
    fun usedBytes(): Long = runCatching { simpleCache.cacheSpace }.getOrDefault(folderSizeBytes(cacheDir))

    fun maxBytesCap(): Long = maxBytes

    @Synchronized
    fun clearCache() {
        runCatching { simpleCache.release() }
        cacheDir.deleteRecursively()
        cacheDir.mkdirs()
        simpleCache = createCache(maxBytes)
    }

    @Synchronized
    fun release() {
        runCatching { simpleCache.release() }
    }

    private fun folderSizeBytes(dir: File): Long =
        dir.walkTopDown().filter { it.isFile }.sumOf { it.length() }
}
