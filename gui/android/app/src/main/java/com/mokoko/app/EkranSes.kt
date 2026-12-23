package com.mokoko.app

import android.annotation.SuppressLint
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioPlaybackCaptureConfiguration
import android.media.AudioRecord
import android.os.Build
import android.os.Process
import androidx.annotation.RequiresApi
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Telefonda çalan ses (oyun, video, müzik): yayına ve kayda gider. GOS'un kendi sesi hariçtir, görüşmedekiler kendilerini
 * duymaz. Android 10 ve üstü; sesini paylaşmaya kapatan uygulamalar (bazı müzik ve film uygulamaları) sessiz gelir.
 */
object EkranSes {
    const val HIZ = 48_000
    /** 20 ms, 16 bit stereo */
    const val PARCA = HIZ / 50 * 4

    val olur get() = Build.VERSION.SDK_INT >= 29 && Kopru.mikrofonVar()

    private var yayinda = false
    @Volatile private var kayit: Kayit? = null
    private var calisan: Calisan? = null

    @Synchronized
    fun yayin(acik: Boolean) {
        if (acik && Build.VERSION.SDK_INT < 29) throw Exception("Telefonun sesi Android 10 ve üstünde paylaşılabilir.")
        yayinda = acik
        try {
            uydur()
        } catch (e: Throwable) {
            yayinda = false
            throw e
        }
    }

    @Synchronized
    fun kayit(k: Kayit?) {
        kayit = k
        try {
            uydur()
        } catch (e: Exception) {
            android.util.Log.w("GOS", "Kaydın sesi açılamadı: $e")
        }
    }

    @Synchronized
    fun kapat() {
        yayinda = false
        kayit = null
        uydur()
    }

    private fun uydur() {
        val gerek = yayinda || kayit != null
        if (!gerek) {
            calisan?.bitir()
            calisan = null
        } else if (calisan == null && olur) {
            calisan = Calisan(ac()).apply { start() }
        }
    }

    @SuppressLint("MissingPermission")
    @RequiresApi(29)
    private fun ac(): AudioRecord {
        val p = Ekran.izin ?: throw Exception("Ekran yakalanmıyor")
        val ayar = AudioPlaybackCaptureConfiguration.Builder(p)
            .addMatchingUsage(AudioAttributes.USAGE_MEDIA).addMatchingUsage(AudioAttributes.USAGE_GAME).addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
            .excludeUid(Process.myUid()).build()
        val r = AudioRecord.Builder().setAudioPlaybackCaptureConfig(ayar)
            .setAudioFormat(AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(HIZ).setChannelMask(AudioFormat.CHANNEL_IN_STEREO).build())
            .setBufferSizeInBytes(PARCA * 8).build()
        if (r.state != AudioRecord.STATE_INITIALIZED) {
            r.release()
            throw Exception("Telefonun sesi yakalanamadı")
        }
        r.startRecording()
        return r
    }

    private class Calisan(private val r: AudioRecord) : Thread("gos-ekran-ses") {
        @Volatile private var surer = true

        /** Döndüğünde kayda artık ses verilmez. */
        fun bitir() {
            surer = false
            if (currentThread() !== this) join(1000)
        }

        override fun run() {
            Process.setThreadPriority(Process.THREAD_PRIORITY_AUDIO)
            val b = ByteBuffer.allocateDirect(PARCA).order(ByteOrder.nativeOrder())
            var sessiz = 0
            try {
                while (surer) {
                    b.clear()
                    val n = r.read(b, PARCA)
                    if (n <= 0) {
                        if (n < 0) break
                        continue
                    }
                    val an = System.nanoTime()
                    kayit?.ses(b, n, an)
                    if (!yayinda) continue
                    // Bir saniyedir hiçbir şey çalmıyorsa izleyicilere boşuna veri gitmesin
                    b.position(0)
                    val s = b.asLongBuffer()
                    var dolu = false
                    for (i in 0 until n / 8) if (s.get(i) != 0L) { dolu = true; break }
                    sessiz = if (dolu) 0 else sessiz + 1
                    if (sessiz <= 50) Kopru.yayinSes(b, n)
                }
            } catch (e: IllegalStateException) {
                android.util.Log.w("GOS", "Telefonun sesi kesildi: $e")
            } finally {
                r.release()
            }
        }
    }
}
