package com.mokoko.app

import android.content.pm.ApplicationInfo
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecInfo.CodecCapabilities
import android.media.MediaCodecInfo.CodecProfileLevel
import android.media.MediaCodecInfo.EncoderCapabilities
import android.media.MediaCodecList
import android.media.MediaFormat
import android.opengl.EGLSurface
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.view.Surface
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.min

/**
 * Ekranın ve kameranın görüntü kodlayıcısı (telefonun donanımı). Kareler `yuzey`e çizilir; kodlanmışı `cikti`ya kendi iş
 * parçacığında gelir. `cizer`in iş parçacığından kullanılır.
 */
class Kodlayici(
    private val cizer: Cizer, tur: String, val en: Int, val boy: Int, val fps: Int, kbps: Int, sabitHiz: Boolean,
    private val cikti: (ByteBuffer, MediaCodec.BufferInfo) -> Unit,
    private val bicim: (MediaFormat) -> Unit,
    private val hata: () -> Unit
) {
    private val is_ = HandlerThread("gos-kodla", Process.THREAD_PRIORITY_DISPLAY).apply { start() }
    private val codec: MediaCodec
    private val giris: Surface
    private val yuzey: EGLSurface
    private val icerde = AtomicInteger()

    @Volatile var kbps = kbps
        private set

    init {
        val bilgi = bul(tur) ?: throw Exception("Bu telefon bu biçimi kodlayamıyor. Sıkıştırmayı H.264 yap.")
        val yetenek = bilgi.getCapabilitiesForType(tur)
        fun ayar() = MediaFormat.createVideoFormat(tur, en, boy).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, CodecCapabilities.COLOR_FormatSurface)
            setInteger(MediaFormat.KEY_BIT_RATE, kbps * 1000)
            setInteger(MediaFormat.KEY_FRAME_RATE, fps)
            // Yayında anahtar kareyi izleyiciler ister; kayıtta ileri geri sarılabilsin
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, if (sabitHiz) 3600 else 2)
        }
        val tam = ayar().apply {
            setInteger(MediaFormat.KEY_PRIORITY, 0)
            setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709)
            setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED)
            setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO)
            setInteger(MediaFormat.KEY_LATENCY, 1)
            if (Build.VERSION.SDK_INT >= 29) setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0)
            if (sabitHiz && yetenek.encoderCapabilities?.isBitrateModeSupported(EncoderCapabilities.BITRATE_MODE_CBR) == true) {
                setInteger(MediaFormat.KEY_BITRATE_MODE, EncoderCapabilities.BITRATE_MODE_CBR)
            }
            if (tur == MediaFormat.MIMETYPE_VIDEO_AVC && yetenek.profileLevels.any { it.profile == CodecProfileLevel.AVCProfileHigh }) {
                setInteger(MediaFormat.KEY_PROFILE, CodecProfileLevel.AVCProfileHigh)
                setInteger(MediaFormat.KEY_LEVEL, avcDuzeyi(en, boy, fps))
            }
        }
        var acilan: Pair<MediaCodec, Surface>? = null
        var neden: Exception? = null
        // İnce ayarları kabul etmeyen telefonlar var: olmazsa yalnızca zorunlularla
        for (f in listOf(tam, ayar())) {
            val c = MediaCodec.createByCodecName(bilgi.name)
            try {
                c.setCallback(geri, Handler(is_.looper))
                c.configure(f, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
                val g = c.createInputSurface()
                c.start()
                acilan = c to g
                break
            } catch (e: Exception) {
                neden = e
                c.release()
            }
        }
        if (acilan == null) {
            is_.quit()
            throw Exception("Görüntü kodlayıcı açılamadı: ${neden?.message ?: neden}")
        }
        codec = acilan.first
        giris = acilan.second
        yuzey = try {
            cizer.yuzey(giris)
        } catch (e: Exception) {
            codec.release()
            giris.release()
            is_.quit()
            throw e
        }
    }

    private val geri get() = object : MediaCodec.Callback() {
        override fun onInputBufferAvailable(c: MediaCodec, i: Int) {}
        override fun onOutputBufferAvailable(c: MediaCodec, i: Int, b: MediaCodec.BufferInfo) {
            try {
                if (b.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) icerde.updateAndGet { maxOf(0, it - 1) }
                c.getOutputBuffer(i)?.let { cikti(it, b) }
                c.releaseOutputBuffer(i, false)
            } catch (_: IllegalStateException) { // bu arada kapatıldı
            }
        }
        override fun onOutputFormatChanged(c: MediaCodec, f: MediaFormat) = bicim(f)
        override fun onError(c: MediaCodec, e: MediaCodec.CodecException) {
            android.util.Log.w("GOS", "Kodlayıcı hatası: ${e.diagnosticInfo}")
            hata()
        }
    }

    /** Kodlayıcı yetişiyor mu (yetişmiyorsa çizmek ekran iş parçacığını bekletirdi) */
    fun alir() = icerde.get() < 4

    fun ciz(ken: Int, kboy: Int, zamanNs: Long, kose: ByteBuffer = Cizer.DUZ) {
        icerde.incrementAndGet()
        cizer.ciz(yuzey, en, boy, ken, kboy, zamanNs, kose)
    }

    /** Kodlayıcı son kareyi tutuyor olabilir (bazıları yenisi gelene dek çıkarmaz): sayaç takılı kalmasın. */
    fun unut() = icerde.set(0)

    private fun ayarla(ad: String, v: Int) = try {
        codec.setParameters(Bundle().apply { putInt(ad, v) })
    } catch (_: IllegalStateException) {
    }

    fun hiz(yeni: Int) {
        kbps = yeni
        ayarla(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, yeni * 1000)
    }

    fun anahtar() = ayarla(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0)

    /** Başka kare gelmeyecek: kalanlar çıkınca `cikti`ya BUFFER_FLAG_END_OF_STREAM gelir. */
    fun bitir() = codec.signalEndOfInputStream()

    fun kapat() {
        cizer.birak(yuzey)
        // Çıktı işlevinin ortasında kapanmasın: aynı iş parçacığında
        Handler(is_.looper).post {
            try { codec.stop() } catch (_: IllegalStateException) {}
            codec.release()
            giris.release()
            is_.quitSafely()
        }
    }

    companion object {
        val TURLER = mapOf("h264" to MediaFormat.MIMETYPE_VIDEO_AVC, "hevc" to MediaFormat.MIMETYPE_VIDEO_HEVC, "av1" to "video/av01")

        private val hepsi by lazy { MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos.filter { it.isEncoder } }

        private fun donanim(b: MediaCodecInfo) =
            if (Build.VERSION.SDK_INT >= 29) b.isHardwareAccelerated else !b.name.startsWith("OMX.google.") && !b.name.startsWith("c2.android.")

        /**
         * `tur`un kodlayıcısı. HEVC ve AV1'i yalnızca donanım kodlar (yazılım telefonu yorar, yetişmez); deneme derlemesinde
         * öykünücüde denenebilsin diye yazılım da olur.
         */
        fun bul(tur: String): MediaCodecInfo? {
            val v = hepsi.filter { b -> b.supportedTypes.any { it.equals(tur, true) } }
            val deneme = Kopru.uyg.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0
            return v.find(::donanim) ?: if (tur == MediaFormat.MIMETYPE_VIDEO_AVC || deneme) v.firstOrNull() else null
        }

        /** Kısa kenarı en fazla `kisa` olan, oranı korunmuş, kodlayıcının kabul ettiği boyut ve kare hızı */
        fun olc(tur: String, en: Int, boy: Int, kisa: Int, fps: Int): Triple<Int, Int, Int> {
            val y = bul(tur)?.getCapabilitiesForType(tur)?.videoCapabilities ?: throw Exception("Bu telefon bu biçimi kodlayamıyor. Sıkıştırmayı H.264 yap.")
            var k = min(1.0, kisa.toDouble() / min(en, boy))
            while (true) {
                val (ha, va) = maxOf(2, y.widthAlignment) to maxOf(2, y.heightAlignment)
                val w = (en * k / ha + 0.5).toInt() * ha
                val h = (boy * k / va + 0.5).toInt() * va
                if (w < 160 || h < 160) throw Exception("Görüntü kodlayıcı bu ekran boyutunu kabul etmiyor")
                if (y.isSizeSupported(w, h)) {
                    val hiz = listOf(fps, 60, 30).filter { it <= fps }.firstOrNull { y.areSizeAndRateSupported(w, h, it.toDouble()) } ?: min(fps, 30)
                    return Triple(w, h, hiz)
                }
                k *= 0.96
            }
        }

        /** Boyuta ve hıza yeten en düşük H.264 düzeyi */
        private fun avcDuzeyi(en: Int, boy: Int, fps: Int): Int {
            val kare = ((en + 15) / 16) * ((boy + 15) / 16)
            val sn = kare * fps
            return when {
                kare <= 3600 && sn <= 108_000 -> CodecProfileLevel.AVCLevel31
                kare <= 5120 && sn <= 216_000 -> CodecProfileLevel.AVCLevel32
                kare <= 8192 && sn <= 245_760 -> CodecProfileLevel.AVCLevel4
                kare <= 8704 && sn <= 522_240 -> CodecProfileLevel.AVCLevel42
                kare <= 22_080 && sn <= 589_824 -> CodecProfileLevel.AVCLevel5
                kare <= 36_864 && sn <= 983_040 -> CodecProfileLevel.AVCLevel51
                else -> CodecProfileLevel.AVCLevel52
            }
        }
    }
}
