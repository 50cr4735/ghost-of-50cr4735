package com.mokoko.app

import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecInfo.CodecCapabilities
import android.media.MediaCodecList
import android.media.MediaFormat
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.view.GestureDetector
import android.view.Gravity
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewGroup
import android.webkit.WebView
import android.widget.FrameLayout
import java.nio.ByteBuffer
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * İzlenen yayının görüntüsü. Kareleri telefonun donanımı çözer ve doğrudan ekranın video katmanına verir; sayfa onun
 * üstünde saydamdır, yalnızca denetimleri ve durum yazısını gösterir. (Sayfa çözerken her kare ona üç ayrı istekle
 * gidiyor, sonra ekran kartıyla bir daha çiziliyordu.) Kareler Rust'tan gelir: gui/src/sahne_android.rs.
 */
class Goruntu(private val ekran: IzleActivity, private val sayfa: WebView) : SurfaceHolder.Callback {
    private val kutu = FrameLayout(ekran)
    private val gorunum = SurfaceView(ekran)
    private val kilit = Any()
    private var yuzey: Surface? = null
    private var cozucu: Cozucu? = null
    private val hatalar = ArrayList<Long>()
    private val cizilen = AtomicInteger()
    private var sonCizim = 0L

    // Görüntünün boyutu; iki parmakla büyütme ve kaydırma (arayüz iş parçacığında)
    private var en = 0
    private var boy = 0
    private var buyutme = 1f
    private var x = 0f
    private var y = 0f
    private var tutuldu = false
    /** Üstteki denetimlerin alanı: oradan başlayan tek parmak görüntüyü kaydırmaz */
    private val ust = 110 * ekran.resources.displayMetrics.density

    init {
        Cozucu.yenile()
        gorunum.holder.addCallback(this)
        kutu.addView(gorunum, FrameLayout.LayoutParams(-1, -1, Gravity.CENTER))
        (sayfa.parent as? ViewGroup)?.removeView(sayfa)
        sayfa.setBackgroundColor(0)
        kutu.addView(sayfa, FrameLayout.LayoutParams(-1, -1))
        ekran.setContentView(kutu)
        kutu.addOnLayoutChangeListener { _, s, u, sg, a, es, eu, esg, ea -> if (sg - s != esg - es || a - u != ea - eu) kutu.post(::yerlestir) }
    }

    // ── Çözme (Rust'ın iş parçacığından) ─────────────────────────────────────

    /** Alt 8 bit: aşağıdaki sonuçlardan biri; üstü: son çağrıdan beri gösterilen kare sayısı. Çözücü doluysa biraz bekler. */
    fun kare(b: ByteBuffer, tur: Int, anahtar: Boolean, ms: Long, en: Int, boy: Int, fps: Int): Int {
        val c = synchronized(kilit) {
            val yuzey = yuzey ?: return YUZEY_YOK
            var c = cozucu
            if (c != null && (c.bozuk() || anahtar && !c.uyar(tur, en, boy))) {
                if (c.bozuk()) bozuldu(c)
                c.kapat()
                cozucu = null
                c = null
            }
            if (c == null) {
                if (!anahtar) return HATA
                c = ac(tur, en, boy, yuzey) ?: return COZULEMEZ
                cozucu = c
            }
            if (anahtar) c.hiz(fps)
            c
        }
        return c.ver(b, anahtar, ms * 1000) or (if (c.donanim) DONANIM else 0) or (cizilen.getAndSet(0) shl 8)
    }

    /** Açılamayan çözücünün yerine sıradaki denenir; hiçbiri kalmadıysa null. */
    private fun ac(tur: Int, en: Int, boy: Int, yuzey: Surface): Cozucu? {
        while (true) {
            val b = Cozucu.bul(Cozucu.TURLER[tur], en, boy) ?: return null
            try {
                // İlk kare gelmeden yeri hazırlanır; yoksa bir an ekrana yayılmış görünür
                return Cozucu(b, tur, en, boy, yuzey, ::cizildi, ::boyutlandi).also { boyutlandi(en, boy) }
            } catch (e: Exception) {
                android.util.Log.w("GOS", "Çözücü açılamadı (${b.name}): ${e.message}")
                Cozucu.bozuklar.add(b.name)
            }
        }
    }

    /** Hiç görüntü vermeyen ya da sık sık bozulan çözücü bir daha seçilmez; sıradaki denenir. */
    private fun bozuldu(c: Cozucu) {
        val simdi = System.nanoTime()
        hatalar.removeAll { simdi - it > 30_000_000_000 }
        hatalar.add(simdi)
        if (!c.cikti || hatalar.size >= 3) {
            hatalar.clear()
            Cozucu.bozuklar.add(c.ad)
        }
    }

    private fun cizildi(ns: Long) {
        cizilen.incrementAndGet()
        // İlk kare ya da uzunca bir aradan sonraki: sayfadaki durum yazısı kalksın
        if (ns - sonCizim > 500_000_000) sayfa.post { sayfa.evaluateJavascript("window.goruntuGeldi?.()", null) }
        sonCizim = ns
    }

    override fun surfaceCreated(h: SurfaceHolder) {
        synchronized(kilit) { yuzey = h.surface }
        Kopru.bildir("goruntu_yuzey") // çözmeye anahtar kareden başlanır
    }

    override fun surfaceChanged(h: SurfaceHolder, bicim: Int, en: Int, boy: Int) {}

    override fun surfaceDestroyed(h: SurfaceHolder) = birak()

    private fun birak() = synchronized(kilit) {
        yuzey = null
        cozucu?.kapat()
        cozucu = null
    }

    fun kapat() {
        birak()
        gorunum.holder.removeCallback(this)
    }

    // ── Yerleşim, büyütme ────────────────────────────────────────────────────

    private fun boyutlandi(en: Int, boy: Int) {
        ekran.runOnUiThread {
            this.en = en
            this.boy = boy
            yerlestir()
        }
    }

    /** Görüntü, oranı bozulmadan ekrana sığdırılır. */
    private fun yerlestir() {
        if (en <= 0 || boy <= 0 || kutu.width == 0 || kutu.height == 0) return
        val o = min(kutu.width / en.toFloat(), kutu.height / boy.toFloat())
        val (w, h) = (en * o).roundToInt() to (boy * o).roundToInt()
        if (gorunum.layoutParams.width != w || gorunum.layoutParams.height != h) gorunum.layoutParams = FrameLayout.LayoutParams(w, h, Gravity.CENTER)
        tasi()
    }

    private fun tasi() {
        val (w, h) = gorunum.layoutParams.run { width to height }
        val (sx, sy) = max(0f, (w * buyutme - kutu.width) / 2) to max(0f, (h * buyutme - kutu.height) / 2)
        x = x.coerceIn(-sx, sx)
        y = y.coerceIn(-sy, sy)
        gorunum.scaleX = buyutme
        gorunum.scaleY = buyutme
        gorunum.translationX = x
        gorunum.translationY = y
    }

    private val buyut = ScaleGestureDetector(ekran, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(d: ScaleGestureDetector): Boolean {
            val yeni = (buyutme * d.scaleFactor).coerceIn(1f, 6f)
            val k = yeni / buyutme
            // Parmakların altındaki nokta yerinde kalır.
            val (fx, fy) = d.focusX - kutu.width / 2f to d.focusY - kutu.height / 2f
            x = fx - (fx - x) * k
            y = fy - (fy - y) * k
            buyutme = yeni
            tutuldu = true
            tasi()
            return true
        }
    })

    private val kaydir = GestureDetector(ekran, object : GestureDetector.SimpleOnGestureListener() {
        override fun onScroll(e1: MotionEvent?, e2: MotionEvent, dx: Float, dy: Float): Boolean {
            if (buyutme <= 1f || e2.pointerCount < 2 && !tutuldu && (e1?.y ?: 0f) < ust) return false
            x -= dx
            y -= dy
            tutuldu = true
            tasi()
            return true
        }
    })

    /** Dokunuş görüntüyü büyütüyor ya da kaydırıyorsa `true`: sayfaya gitmemeli. */
    fun dokun(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_DOWN) tutuldu = false
        buyut.onTouchEvent(e)
        kaydir.onTouchEvent(e)
        return tutuldu
    }

    companion object {
        // gui/src/sahne_android.rs'dekilerle aynı
        const val ALINDI = 0
        const val YUZEY_YOK = 1
        const val COZULEMEZ = 2
        const val HATA = 3
        const val DOLU = 4
        const val DONANIM = 0x80
    }
}

/** Telefonun görüntü çözücüsü; çıkan kareleri `yuzey`e verir. */
class Cozucu(
    b: MediaCodecInfo, private val tur: Int, private val en: Int, private val boy: Int, private val yuzey: Surface,
    private val cizildi: (Long) -> Unit, private val boyutlandi: (Int, Int) -> Unit
) {
    val ad: String = b.name
    val donanim: Boolean = donanim(b)
    private val codec = MediaCodec.createByCodecName(ad)
    private val is_ = HandlerThread("gos-coz", Process.THREAD_PRIORITY_DISPLAY).apply { start() }
    /** Boş giriş arabellekleri; -1: kapandı ya da bozuldu */
    private val girisler = LinkedBlockingQueue<Int>()
    /** Giriş arabelleği kalmadı: içerdekiler çıkmıyor */
    private var dolu = false
    private var verilen = 0
    /** Son verilen karenin zamanı (µs) */
    @Volatile private var sonuncu = 0L
    private var fps = 0
    @Volatile var cikti = false
        private set
    @Volatile private var hata = false
    /** Son karenin çıktığı an (çıkmadıysa ilkinin verildiği) */
    @Volatile private var son = 0L
    /** Ekrana verilmiş karelerin gösterilmesi için gereken süre (ns) */
    private var borc = 0L
    /** Çözücü, kare arabelleğine kopyalanırken kapatılmasın */
    private val kilit = Any()

    init {
        val mime = TURLER[tur]
        val f = MediaFormat.createVideoFormat(mime, en, boy)
        // Sıkıştırılmış kare, ham karenin en çok yarısıdır (Android'in kendi çözücüleri de böyle hesaplar).
        f.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, max(en * boy * 3 / 4, 1 shl 19))
        f.setInteger(MediaFormat.KEY_PRIORITY, 0)
        if (Build.VERSION.SDK_INT >= 30 && b.getCapabilitiesForType(mime).isFeatureSupported(CodecCapabilities.FEATURE_LowLatency)) f.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
        try {
            codec.setCallback(geri, Handler(is_.looper))
            codec.configure(f, yuzey, null, 0)
            codec.start()
        } catch (e: Exception) {
            codec.release()
            is_.quit()
            throw e
        }
    }

    private val geri get() = object : MediaCodec.Callback() {
        override fun onInputBufferAvailable(c: MediaCodec, i: Int) {
            girisler.add(i)
        }

        override fun onOutputBufferAvailable(c: MediaCodec, i: Int, b: MediaCodec.BufferInfo) {
            val simdi = System.nanoTime()
            borc = max(0, borc - (simdi - son))
            son = simdi
            cikti = true
            // Ağ takılmasının ardından birikmiş kareler bir anda çıkar. Hepsi sırayla gösterilseydi görüntü geride kalırdı:
            // arkasından yenisi gelecekse atlanır.
            val goster = borc < 2 * TIK || b.presentationTimeUs >= sonuncu
            try {
                if (goster) c.releaseOutputBuffer(i, simdi) else c.releaseOutputBuffer(i, false)
            } catch (_: IllegalStateException) { // bu arada kapatıldı
                return
            }
            if (goster) {
                borc += TIK
                cizildi(simdi)
            }
        }

        override fun onOutputFormatChanged(c: MediaCodec, f: MediaFormat) {
            fun boyut(son: String, bas: String, yoksa: String) = if (f.containsKey(son) && f.containsKey(bas)) f.getInteger(son) - f.getInteger(bas) + 1 else f.getInteger(yoksa)
            boyutlandi(boyut("crop-right", "crop-left", MediaFormat.KEY_WIDTH), boyut("crop-bottom", "crop-top", MediaFormat.KEY_HEIGHT))
        }

        override fun onError(c: MediaCodec, e: MediaCodec.CodecException) {
            android.util.Log.w("GOS", "Çözücü hatası ($ad): ${e.diagnosticInfo}")
            hata = true
            girisler.add(-1)
        }
    }

    /** Hata verdi ya da kareleri alıp görüntü vermiyor */
    fun bozuk() = hata || (dolu || !cikti && verilen > 30) && System.nanoTime() - son > 3_000_000_000

    fun uyar(tur: Int, en: Int, boy: Int) = tur == this.tur && en == this.en && boy == this.boy

    /** Ekranın yenileme hızı yayına uydurulabilsin (120 Hz ekran 30 karelik yayında boşuna çalışmasın). */
    fun hiz(yeni: Int) {
        if (Build.VERSION.SDK_INT < 30 || yeni == fps) return
        fps = yeni
        try { yuzey.setFrameRate(yeni.toFloat(), Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE) } catch (_: RuntimeException) {}
    }

    fun ver(b: ByteBuffer, anahtar: Boolean, us: Long): Int {
        val i = girisler.poll(200, TimeUnit.MILLISECONDS)
        dolu = i == null
        if (i == null) return Goruntu.DOLU
        if (i < 0) return Goruntu.HATA
        try {
            synchronized(kilit) {
                val n = b.remaining()
                codec.getInputBuffer(i)!!.apply { clear(); put(b) }
                if (verilen++ == 0) son = System.nanoTime()
                sonuncu = us
                codec.queueInputBuffer(i, 0, n, us, if (anahtar) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0)
            }
        } catch (e: RuntimeException) { // kapatıldı, hata durumunda ya da kare arabelleğe sığmadı
            hata = true
            return Goruntu.HATA
        }
        return Goruntu.ALINDI
    }

    fun kapat() {
        girisler.add(-1)
        synchronized(kilit) {
            try { codec.stop() } catch (_: IllegalStateException) {}
            codec.release()
        }
        is_.quitSafely()
    }

    companion object {
        /** Sırası `mokoko::video::Bicim::HEPSI` ile aynı */
        val TURLER = listOf(MediaFormat.MIMETYPE_VIDEO_AVC, MediaFormat.MIMETYPE_VIDEO_HEVC, "video/av01")
        /** Bir kare en az bu kadar ekranda kalır (60 Hz) */
        private const val TIK = 16_600_000L
        /** Bu telefonda çalışmadığı görülen çözücüler (uygulama açık kaldıkça) */
        val bozuklar: MutableSet<String> = ConcurrentHashMap.newKeySet()

        private val hepsi by lazy { MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos.filter { !it.isEncoder } }

        fun donanim(b: MediaCodecInfo) =
            if (Build.VERSION.SDK_INT >= 29) b.isHardwareAccelerated else !b.name.startsWith("OMX.google.") && !b.name.startsWith("c2.android.")

        private fun cozenler(mime: String) = hepsi.filter { b -> b.supportedTypes.any { it.equals(mime, true) } }

        /** Yeni izleme: hiç çözücüsü kalmamış biçimlerinkiler yeniden denenir (yalnızca meşgul olabilirler). */
        fun yenile() {
            for (t in TURLER) cozenler(t).map { it.name }.let { if (bozuklar.containsAll(it)) bozuklar.removeAll(it.toSet()) }
        }

        /** `mime`ı çözen: önce bu boyutu kaldıranlar, onlardan da donanım olanı. Yoksa null. */
        fun bul(mime: String, en: Int, boy: Int): MediaCodecInfo? = cozenler(mime).filter { it.name !in bozuklar }
            .maxByOrNull { b ->
                val v = b.getCapabilitiesForType(mime).videoCapabilities
                (if (v == null || v.isSizeSupported(en, boy) || v.isSizeSupported(boy, en)) 2 else 0) + (if (donanim(b)) 1 else 0)
            }
    }
}
