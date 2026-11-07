package com.yazri.focus.service

import kotlinx.coroutines.*
import java.io.BufferedInputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import javax.sound.sampled.*
import kotlin.math.*

class DesktopSoundEngine {
    private val scope = CoroutineScope(Dispatchers.Default + SupervisorJob())
    private var currentClip: Clip? = null

    @Volatile
    private var currentSound: String = "none"

    @Volatile
    private var volume: Float = 0.6f

    private val sampleRate = 22050

    fun setVolume(newVol: Float) {
        volume = newVol.coerceIn(0f, 1f)
        currentClip?.let { applyVolumeToClip(it, volume) }
    }

    private fun applyVolumeToClip(clip: Clip, vol: Float) {
        try {
            if (clip.isControlSupported(FloatControl.Type.MASTER_GAIN)) {
                val gainControl = clip.getControl(FloatControl.Type.MASTER_GAIN) as FloatControl
                val min = gainControl.minimum
                val max = gainControl.maximum
                if (vol <= 0.0001f) {
                    gainControl.value = min
                } else {
                    val dB = (20.0 * log10(vol.toDouble())).toFloat()
                    gainControl.value = dB.coerceIn(min, max)
                }
            }
        } catch (_: Exception) {}
    }

    fun stop() {
        currentSound = "none"
        scope.launch(Dispatchers.IO) {
            try {
                currentClip?.let {
                    if (it.isRunning) it.stop()
                    it.close()
                }
            } catch (_: Exception) {}
            currentClip = null
        }
    }

    fun play(soundType: String, vol: Float = 0.6f) {
        stop()
        currentSound = soundType
        volume = vol.coerceIn(0f, 1f)
        if (soundType == "none") return

        scope.launch(Dispatchers.IO) {
            try {
                val resourcePath = "/raw/$soundType.wav"
                val audioStream = javaClass.getResourceAsStream(resourcePath) ?: return@launch
                val bufferedIn = BufferedInputStream(audioStream)
                val audioIn = AudioSystem.getAudioInputStream(bufferedIn)
                val clip = AudioSystem.getClip()
                clip.open(audioIn)
                applyVolumeToClip(clip, volume)
                clip.loop(Clip.LOOP_CONTINUOUSLY)
                clip.start()
                currentClip = clip
            } catch (e: Exception) {
                System.err.println("DesktopSoundEngine: Failed to play $soundType: ${e.message}")
            }
        }
    }

    fun playChime() {
        scope.launch(Dispatchers.IO) {
            try {
                val durationSecs = 5.0
                val totalSamples = (sampleRate * durationSecs).toInt()
                val samples = ShortArray(totalSamples)

                data class Note(val freq: Double, val start: Double, val dur: Double)
                val notes = listOf(
                    Note(523.25, 0.0, 2.2),  // C5
                    Note(783.99, 0.4, 2.2),  // G5
                    Note(880.00, 0.8, 2.2),  // A5
                    Note(1318.51, 1.3, 2.2), // E6
                    Note(1174.66, 1.9, 2.2), // D6
                    Note(1046.50, 2.5, 2.2), // C6
                    Note(880.00, 3.1, 2.2),  // A5
                    Note(1046.50, 3.7, 1.3), // C6
                    Note(1567.98, 3.7, 1.3)  // G6
                )

                val gainScale = volume.coerceAtLeast(0.4f).toDouble()

                for (i in 0 until totalSamples) {
                    val t = i.toDouble() / sampleRate.toDouble()
                    var mix = 0.0
                    for (n in notes) {
                        if (t >= n.start && t <= n.start + n.dur) {
                            val localT = t - n.start
                            val attack = (localT / 0.04).coerceAtMost(1.0)
                            val decay = exp(-localT * 2.4)
                            val fundamental = sin(2.0 * PI * n.freq * localT) * attack * decay * 0.22
                            val overtone = sin(2.0 * PI * (n.freq * 2.0) * localT) * attack * exp(-localT * 4.0) * 0.06
                            mix += (fundamental + overtone) * gainScale
                        }
                    }
                    samples[i] = (mix.coerceIn(-1.0, 1.0) * Short.MAX_VALUE).toInt().toShort()
                }

                val format = AudioFormat(sampleRate.toFloat(), 16, 1, true, false)
                val info = DataLine.Info(SourceDataLine::class.java, format)
                if (AudioSystem.isLineSupported(info)) {
                    val line = AudioSystem.getLine(info) as SourceDataLine
                    line.open(format)
                    line.start()

                    val buffer = ByteBuffer.allocate(samples.size * 2).order(ByteOrder.LITTLE_ENDIAN)
                    for (s in samples) buffer.putShort(s)
                    val rawBytes = buffer.array()

                    line.write(rawBytes, 0, rawBytes.size)
                    line.drain()
                    line.close()
                }
            } catch (e: Exception) {
                System.err.println("DesktopSoundEngine: Failed to play chime: ${e.message}")
            }
        }
    }
}
