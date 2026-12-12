package com.aether.music.mobile.audio

import android.media.audiofx.BassBoost
import android.media.audiofx.Equalizer
import android.media.audiofx.LoudnessEnhancer
import com.aether.music.mobile.data.EQ_FREQUENCIES_HZ
import com.aether.music.mobile.data.PlayerAudioSettings
import kotlin.math.abs
import kotlin.math.roundToInt

class AudioEqualizerEngine {
    private var attachedSessionId: Int = 0
    private var equalizer: Equalizer? = null
    private var bassBoost: BassBoost? = null
    private var loudnessEnhancer: LoudnessEnhancer? = null

    fun attach(audioSessionId: Int, settings: PlayerAudioSettings) {
        if (audioSessionId <= 0) return
        if (audioSessionId != attachedSessionId) {
            release()
            attachedSessionId = audioSessionId
            equalizer = runCatching { Equalizer(0, audioSessionId) }.getOrNull()
            bassBoost = runCatching { BassBoost(0, audioSessionId) }.getOrNull()
            loudnessEnhancer = runCatching { LoudnessEnhancer(audioSessionId) }.getOrNull()
        }
        apply(settings)
    }

    fun apply(settings: PlayerAudioSettings) {
        equalizer?.let { eq ->
            runCatching {
                eq.enabled = settings.eqEnabled
                if (settings.eqEnabled) {
                    val range = eq.bandLevelRange
                    val minMb = range[0].toInt()
                    val maxMb = range[1].toInt()
                    val numBands = eq.numberOfBands.toInt()
                    for (b in 0 until numBands) {
                        val centerHz = (eq.getCenterFreq(b.toShort()) / 1000).coerceAtLeast(20)
                        val targetDb = interpolateUiBandDb(centerHz, settings.eqBands)
                        val targetMb = (targetDb * 100f).roundToInt().coerceIn(minMb, maxMb)
                        eq.setBandLevel(b.toShort(), targetMb.toShort())
                    }
                }
            }
        }

        bassBoost?.let { bb ->
            runCatching {
                bb.enabled = settings.bassBoost && bb.strengthSupported
                if (bb.enabled) {
                    bb.setStrength(520.toShort())
                }
            }
        }

        loudnessEnhancer?.let { le ->
            runCatching {
                le.enabled = settings.normalizeVolume
                if (settings.normalizeVolume) {
                    le.setTargetGain(250) // subtle +2.5 dB leveling headroom
                }
            }
        }
    }

    private fun interpolateUiBandDb(centerHz: Int, uiBands: List<Float>): Float {
        var bestIdx = 0
        var bestDiff = Int.MAX_VALUE
        EQ_FREQUENCIES_HZ.forEachIndexed { idx, freq ->
            val diff = abs(freq - centerHz)
            if (diff < bestDiff) {
                bestDiff = diff
                bestIdx = idx
            }
        }
        return uiBands.getOrElse(bestIdx) { 0f }
    }

    fun release() {
        runCatching { equalizer?.release() }
        runCatching { bassBoost?.release() }
        runCatching { loudnessEnhancer?.release() }
        equalizer = null
        bassBoost = null
        loudnessEnhancer = null
        attachedSessionId = 0
    }
}
