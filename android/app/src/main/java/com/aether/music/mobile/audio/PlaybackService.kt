package com.aether.music.mobile.audio

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.wifi.WifiManager
import android.os.Build
import android.os.PowerManager
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import com.aether.music.mobile.AetherApp
import com.aether.music.mobile.MainActivity
import com.aether.music.mobile.R

@OptIn(UnstableApi::class)
class PlaybackService : MediaSessionService() {

    private var mediaSession: MediaSession? = null
    private var cpuWakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null

    override fun onCreate() {
        super.onCreate()
        activeInstance = this
        ensureNotificationChannel()
        setMediaNotificationProvider(
            DefaultMediaNotificationProvider.Builder(this)
                .setChannelId(CHANNEL_ID)
                .setChannelName(R.string.playback_channel_name)
                .build()
        )

        val app = application as AetherApp
        val controller = app.playerController
        val initialPlayer = controller.attachServicePlayers(this)

        val launchIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pendingIntent = PendingIntent.getActivity(
            this,
            0,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        mediaSession = MediaSession.Builder(this, initialPlayer)
            .setSessionActivity(pendingIntent)
            .build()

        controller.onActiveDeckSwapped = { nextPlayer ->
            mediaSession?.player = nextPlayer
            mediaSession?.let { sess ->
                onUpdateNotification(sess, controller.shouldKeepServiceAlive())
            }
        }
        applyKeepAwake(controller.shouldKeepServiceAlive())
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        super.onStartCommand(intent, flags, startId)
        return START_STICKY
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = mediaSession

    override fun isPlaybackOngoing(): Boolean {
        val app = application as? AetherApp ?: return super.isPlaybackOngoing()
        return super.isPlaybackOngoing() || app.playerController.shouldKeepServiceAlive()
    }

    override fun onUpdateNotification(session: MediaSession, startInForegroundRequired: Boolean) {
        val app = application as? AetherApp
        val keepForeground = startInForegroundRequired || (app?.playerController?.shouldKeepServiceAlive() == true)
        super.onUpdateNotification(session, keepForeground)
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        // When user explicitly swipes the app away from Recents, stop playback cleanly!
        // (Lock-screen & Home button background playback do NOT invoke onTaskRemoved.)
        val app = application as AetherApp
        app.playerController.stopAndShutdown()
        applyKeepAwake(false)
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
        super.onTaskRemoved(rootIntent)
    }

    override fun onDestroy() {
        if (activeInstance === this) {
            activeInstance = null
        }
        applyKeepAwake(false)
        val app = application as AetherApp
        app.playerController.onActiveDeckSwapped = null
        mediaSession?.run {
            player.release()
            release()
        }
        app.playerController.releasePlayers()
        mediaSession = null
        super.onDestroy()
    }

    private fun ensureNotificationChannel() {
        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
        if (nm.getNotificationChannel(CHANNEL_ID) != null) return
        val ch = NotificationChannel(
            CHANNEL_ID,
            getString(R.string.playback_channel_name),
            NotificationManager.IMPORTANCE_LOW
        ).apply {
            description = "Background & lock-screen audio controls"
            setShowBadge(false)
            setSound(null, null)
            enableVibration(false)
            lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        }
        nm.createNotificationChannel(ch)
    }

    internal fun applyKeepAwake(active: Boolean) {
        if (active) {
            runCatching {
                val pm = getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return@runCatching
                val wl = cpuWakeLock ?: pm.newWakeLock(
                    PowerManager.PARTIAL_WAKE_LOCK,
                    "AetherMusic:PlaybackCpuLock"
                ).apply {
                    setReferenceCounted(false)
                    cpuWakeLock = this
                }
                if (!wl.isHeld) {
                    wl.acquire()
                }
            }
            runCatching {
                val wm = applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
                    ?: return@runCatching
                val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    WifiManager.WIFI_MODE_FULL_LOW_LATENCY
                } else {
                    @Suppress("DEPRECATION")
                    WifiManager.WIFI_MODE_FULL_HIGH_PERF
                }
                val wl = wifiLock ?: wm.createWifiLock(mode, "AetherMusic:PlaybackWifiLock").apply {
                    setReferenceCounted(false)
                    wifiLock = this
                }
                if (!wl.isHeld) {
                    wl.acquire()
                }
            }
        } else {
            runCatching {
                cpuWakeLock?.let { if (it.isHeld) it.release() }
            }
            runCatching {
                wifiLock?.let { if (it.isHeld) it.release() }
            }
        }
    }

    companion object {
        private const val CHANNEL_ID = "aether_playback_channel"

        @Volatile
        private var activeInstance: PlaybackService? = null

        val MUSIC_AUDIO_ATTRIBUTES: AudioAttributes = AudioAttributes.Builder()
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .setUsage(C.USAGE_MEDIA)
            .build()

        fun setKeepAwake(context: Context, active: Boolean) {
            activeInstance?.applyKeepAwake(active)
        }

        fun buildExoPlayer(app: AetherApp, useCache: Boolean, handleAudioFocus: Boolean = true): ExoPlayer {
            val loadControl = DefaultLoadControl.Builder()
                .setBufferDurationsMs(
                    /* minBufferMs = */ 30_000,
                    /* maxBufferMs = */ 75_000,
                    /* bufferForPlaybackMs = */ 650,
                    /* bufferForPlaybackAfterRebufferMs = */ 1_200
                )
                .setPrioritizeTimeOverSizeThresholds(true)
                .build()

            val factory = app.cacheManager.getDataSourceFactory(useCache)
            return ExoPlayer.Builder(app)
                .setLoadControl(loadControl)
                .setMediaSourceFactory(
                    DefaultMediaSourceFactory(factory)
                        .setLoadErrorHandlingPolicy(DefaultLoadErrorHandlingPolicy(6))
                )
                .setAudioAttributes(MUSIC_AUDIO_ATTRIBUTES, handleAudioFocus)
                .setHandleAudioBecomingNoisy(true)
                .setWakeMode(C.WAKE_MODE_NETWORK)
                .setPauseAtEndOfMediaItems(false)
                .build()
                .apply {
                    repeatMode = Player.REPEAT_MODE_OFF
                }
        }
    }
}
