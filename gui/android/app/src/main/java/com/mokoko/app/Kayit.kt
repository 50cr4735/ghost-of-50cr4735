package com.mokoko.app

import android.media.AudioFormat
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.MediaMuxer
import org.json.JSONObject
import java.io.File
import java.nio.ByteBuffer
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.pow

/**
 * Ekran kaydı: H.264 + telefonun sesi (AAC) → MP4. Görüşmedekilerin sesi kayda girmez. Kayıt sürerken telefon dönerse
 * görüntü ilk boyutun içine sığdırılır (MP4'te boyut değişmez).
 */
class Kayit(private val cizer: Cizer, v: JSONObject, private var ken: Int, private var kboy: Int) : Hedef() {
    private val yol = File(v.getString("yol"))
    private val onizleme = File(v.getString("onizleme"))
    private val enCok = v.getLong("en_cok")
    val basladi = System.currentTimeMillis()
    private val kod: Kodlayici
    private val kap: MediaMuxer
    val sesli = v.getBoolean("ses") && EkranSes.olur
    private val ses: MediaCodec?

    // `kap` ve izler iki iş parçacığından yazılır: `this` kilidiyle
    private var goruntuIzi = -1
    private var sesIzi = -1
    private var yaziyor = false
    private val bekleyen = ArrayList<Triple<Boolean, ByteArray, MediaCodec.BufferInfo>>()
    private var bayt = 0L
    private var yazilan = 0

    private val goruntuBitti = CountDownLatch(1)
    @Volatile private var ilk = 0L
    private var son = 0L
    private var sesUs = 0L
    private var sesBitti = false
    @Volatile private var bozuk = false
    private var neden = ""
    private var bakildi = 0L
    private var resimVar = false

    init {
        val tur = MediaFormat.MIMETYPE_VIDEO_AVC
        val kisa = v.getInt("boy").let { if (it == 0) Int.MAX_VALUE else it }
        val (w, h, f) = Kodlayici.olc(tur, ken, kboy, kisa, v.getInt("fps"))
        // Bilgisayardakiyle aynı (`KayitAyari::hiz`): istenen hız 1080p 60 içindir, boya göre azalır, artar
        val oran = w.toDouble() * h * f / (1920.0 * 1080 * 60)
        val kbps = (v.getInt("kbps") * if (oran > 1) oran.pow(0.8) else maxOf(oran, 0.25)).toInt()
        yol.parentFile?.mkdirs()
        kap = MediaMuxer(yol.path, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4)
        try {
            kod = Kodlayici(cizer, tur, w, h, f, kbps, false, ::goruntuCikti, { b -> iz(true, b) }, { bozuk = true; goruntuBitti.countDown() })
        } catch (e: Throwable) {
            kap.release()
            yol.delete()
            throw e
        }
        ses = if (!sesli) null else try {
            MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_AAC).apply {
                configure(MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_AAC, EkranSes.HIZ, 2).apply {
                    setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC)
                    setInteger(MediaFormat.KEY_BIT_RATE, 160_000)
                    setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, EkranSes.PARCA)
                    setInteger(MediaFormat.KEY_PCM_ENCODING, AudioFormat.ENCODING_PCM_16BIT)
                }, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
                start()
            }
        } catch (e: Exception) { // sessiz kayıt hiç kayıt olmamasından iyidir
            android.util.Log.w("GOS", "AAC kodlayıcı açılamadı: $e")
            null
        }
    }

    override val aralik get() = 1_000_000_000L / kod.fps
    override fun istiyor() = true
    override fun boyut(en: Int, boy: Int) {
        ken = en
        kboy = boy
    }

    override fun yokla(simdi: Long): Boolean {
        if (bozuk) return false
        if (simdi - bakildi > 1_000_000_000L) {
            bakildi = simdi
            if (!kod.alir()) kod.unut()
            if (synchronized(this) { bayt } > enCok) neden = "sinir"
            else if ((yol.parentFile?.usableSpace ?: Long.MAX_VALUE) < BOS_YER) neden = "yer"
            if (neden.isNotEmpty()) return false
        }
        return true
    }

    override fun ciz(simdi: Long): Boolean {
        if (!kod.alir()) return false
        if (ilk == 0L) ilk = simdi
        son = simdi
        kod.ciz(ken, kboy, simdi - ilk)
        if (!resimVar) {
            resimVar = true
            try {
                val k = min(1.0, 640.0 / maxOf(ken, kboy))
                Ekran.yaz(cizer.resim((ken * k).toInt(), (kboy * k).toInt()), onizleme)
            } catch (e: Exception) {
                android.util.Log.w("GOS", "Önizleme yazılamadı: $e")
            }
        }
        return true
    }

    private fun goruntuCikti(b: ByteBuffer, i: MediaCodec.BufferInfo) {
        if (i.size > 0 && i.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) yaz(true, b, i)
        if (i.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) goruntuBitti.countDown()
    }

    @Synchronized
    private fun iz(goruntu: Boolean, f: MediaFormat) {
        if (yaziyor) return
        if (goruntu) goruntuIzi = kap.addTrack(f) else sesIzi = kap.addTrack(f)
        if (goruntuIzi < 0 || ses != null && sesIzi < 0) return
        kap.start()
        yaziyor = true
        for ((g, d, i) in bekleyen) yaz(g, ByteBuffer.wrap(d), i)
        bekleyen.clear()
    }

    @Synchronized
    private fun yaz(goruntu: Boolean, b: ByteBuffer, i: MediaCodec.BufferInfo) {
        if (!yaziyor) { // öbür iz henüz belli değil
            val d = ByteArray(i.size)
            b.position(i.offset)
            b.get(d)
            bekleyen.add(Triple(goruntu, d, MediaCodec.BufferInfo().apply { set(0, d.size, i.presentationTimeUs, i.flags) }))
            return
        }
        try {
            kap.writeSampleData(if (goruntu) goruntuIzi else sesIzi, b, i)
            bayt += i.size
            if (goruntu) yazilan++
        } catch (e: Exception) {
            android.util.Log.w("GOS", "Kayda yazılamadı: $e")
            bozuk = true
        }
    }

    /** Telefonun sesi (16 bit stereo), ses iş parçacığından. `an`: parçanın bittiği an. */
    fun ses(pcm: ByteBuffer, n: Int, an: Long) {
        val c = ses ?: return
        if (ilk != 0L) synchronized(c) { if (!sesBitti) sesVer(c, pcm, n, an) }
    }

    private fun sesVer(c: MediaCodec, pcm: ByteBuffer, n: Int, an: Long) {
        val bas = (an - ilk) / 1000 - n * 1_000_000L / (4 * EkranSes.HIZ)
        if (bas < 0) return
        if (abs(sesUs - bas) > 150_000) sesUs = maxOf(sesUs, bas) // yakalama aksadı: boşluk kalsın, görüntüyle kaymasın
        val i = c.dequeueInputBuffer(10_000)
        if (i >= 0) {
            c.getInputBuffer(i)!!.apply { clear(); put(pcm.duplicate().apply { position(0); limit(n) }) }
            c.queueInputBuffer(i, 0, n, sesUs, 0)
        }
        sesUs += n * 1_000_000L / (4 * EkranSes.HIZ)
        sesCikar(false)
    }

    private fun sesCikar(son: Boolean) {
        val c = ses ?: return
        val b = MediaCodec.BufferInfo()
        val sure = System.nanoTime() + 1_000_000_000L
        while (true) {
            val i = c.dequeueOutputBuffer(b, if (son) 20_000 else 0)
            when {
                i == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> iz(false, c.outputFormat)
                i >= 0 -> {
                    if (b.size > 0 && b.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) yaz(false, c.getOutputBuffer(i)!!, b)
                    c.releaseOutputBuffer(i, false)
                    if (b.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) return
                }
                !son || System.nanoTime() > sure -> return
            }
        }
    }

    /** Ses artık gelmiyor (EkranSes bıraktı). Son kareyi yazar, dosyayı ayrı iş parçacığında tamamlar, Rust'a bildirir. */
    fun bitir(kareVar: Boolean) {
        try {
            if (kareVar && ilk != 0L) { // görüntünün süresi sonuna kadar uzasın
                son = System.nanoTime()
                kod.unut()
                kod.ciz(ken, kboy, son - ilk)
            }
            kod.bitir()
        } catch (e: Exception) {
            goruntuBitti.countDown()
        }
        Thread({
            val y = JSONObject().put("yol", yol.path).put("onizleme", onizleme.path).put("sure_ms", if (ilk == 0L) 0 else (son - ilk) / 1_000_000).put("neden", neden)
            goruntuBitti.await(3, TimeUnit.SECONDS)
            try {
                ses?.let { c ->
                    synchronized(c) {
                        sesBitti = true
                        val i = c.dequeueInputBuffer(100_000)
                        if (i >= 0) c.queueInputBuffer(i, 0, 0, sesUs, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
                        sesCikar(i >= 0)
                        c.stop()
                    }
                }
            } catch (e: Exception) {
                android.util.Log.w("GOS", "Ses kodlayıcı kapanırken: $e")
            }
            ses?.release()
            Ekran.kayitKapandi(kod)
            synchronized(this) {
                try {
                    if (!yaziyor || yazilan == 0) throw Exception("Görüntü yakalanamadı")
                    kap.stop()
                } catch (e: Exception) {
                    y.put("hata", e.message ?: "$e")
                    yol.delete()
                    onizleme.delete()
                }
                yaziyor = false
                kap.release()
            }
            Kopru.bildir("kayit_bitti", y)
        }, "gos-kayit-son").start()
    }

    private companion object {
        /** Telefonda bundan az yer kalınca kayıt biter */
        const val BOS_YER = 400L shl 20
    }
}
