package com.mokoko.app

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaCodec
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.util.DisplayMetrics
import android.view.Display
import android.view.Surface
import org.json.JSONObject
import java.io.File
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ExecutionException
import java.util.concurrent.TimeUnit
import kotlin.math.min
import kotlin.math.roundToInt

/** Yakalanan ekranı isteyen: yayın ya da kayıt */
abstract class Hedef {
    /** Sıradaki karenin zamanı ve son çizilen kare */
    var sonra = 0L
    var sonKare = 0L
    var sonCizim = 0L
    abstract val aralik: Long
    /** Şu an kare istiyor mu (izleyen yoksa yayın istemez) */
    abstract fun istiyor(): Boolean
    /** Her turda: ayar değişiklikleri. false: bitti */
    abstract fun yokla(simdi: Long): Boolean
    /** Yeni kare olmasa da çizilmeli mi (anahtar kare istendi) */
    open fun zorunlu() = false
    abstract fun ciz(simdi: Long): Boolean
    abstract fun boyut(en: Int, boy: Int)
}

/**
 * Telefonun ekranını yakalar. Android her izinle tek yakalamaya izin verir: yayın, kayıt ve ekran görüntüsü aynı
 * yakalamadan beslenir; hiçbiri kalmayınca yakalama biter. Kare isteyen yokken (yayını izleyen yok) ekran yakalanmaz.
 */
object Ekran {
    private val is_ = HandlerThread("gos-ekran", Process.THREAD_PRIORITY_DISPLAY).apply { start() }
    private val el = Handler(is_.looper)
    private val ekranlar get() = Kopru.uyg.getSystemService(Context.DISPLAY_SERVICE) as DisplayManager

    // Aşağıdakiler yalnızca `el`in iş parçacığında değişir.
    @Volatile var izin: MediaProjection? = null
        private set
    private var sanal: VirtualDisplay? = null
    private var cizer: Cizer? = null
    private var yuzey: Surface? = null
    private var en = 0
    private var boy = 0
    /** Android yakalananın boyutunu kendisi bildiriyor (14 ve üstü; tek uygulama paylaşılıyorsa onunki) */
    private var bildirilen = false
    private var bagli = false
    private var gelen = 0
    private var kareNo = 0L
    private var sonIsteyen = 0L
    private var yayin: Yayin? = null
    private var kayit: Kayit? = null
    private val resimler = ArrayList<CompletableFuture<Bitmap>>()
    /** Yakalamayı açıp henüz işine başlamamış olanlar */
    private var tutan = 0

    val acik get() = izin != null

    /** İşi ekran iş parçacığında yapar, sonucunu bekler. */
    private fun <T> yap(f: () -> T): T {
        val s = CompletableFuture<T>()
        el.post { try { s.complete(f()) } catch (e: Throwable) { s.completeExceptionally(e) } }
        return al(s, 15)
    }

    private fun <T> al(s: CompletableFuture<T>, sn: Long): T = try {
        s.get(sn, TimeUnit.SECONDS)
    } catch (e: ExecutionException) {
        throw e.cause ?: e
    } catch (_: java.util.concurrent.TimeoutException) {
        throw Exception("Ekran yakalanamadı")
    }

    /** Yakalama açık değilse izin ister (ya da verilmiş izinle) açar, `f`i yapar. Arayüz iş parçacığından çağrılmaz. */
    @Synchronized
    fun <T> ile(verilen: Intent?, f: () -> T): T {
        if (!yap { tutan++; acik }) {
            try {
                val i = verilen ?: YakalaActivity.sor() ?: throw Exception("Ekranı yakalama izni verilmedi.")
                if (!Hizmet.ekran(true)) throw Exception("Android ekranın yakalanmasına izin vermedi.")
                yap { ac(i) }
            } catch (e: Throwable) {
                yap { tutan--; if (!acik) Hizmet.ekran(false, false) }
                throw e
            }
        }
        try {
            return f()
        } finally {
            yap { tutan--; gereksizseKapat() }
        }
    }

    private fun ac(i: Intent) {
        val m = (Kopru.uyg.getSystemService(Context.MEDIA_PROJECTION_SERVICE) as MediaProjectionManager).getMediaProjection(Activity.RESULT_OK, i)
            ?: throw Exception("Ekranı yakalama izni verilmedi.")
        try {
            m.registerCallback(geri, el)
            bildirilen = false
            val o = olcum()
            en = o.widthPixels
            boy = o.heightPixels
            val c = Cizer().also { cizer = it }
            c.kaynak.setDefaultBufferSize(en, boy)
            gelen = 0
            kareNo = 0
            c.kaynak.setOnFrameAvailableListener({ gelen++; tur() }, el)
            val y = Surface(c.kaynak).also { yuzey = it }
            sanal = m.createVirtualDisplay("GOS", en, boy, o.densityDpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, y, null, el)
            bagli = true
            sonIsteyen = System.nanoTime()
            ekranlar.registerDisplayListener(dondu, el)
            izin = m
        } catch (e: Throwable) {
            m.unregisterCallback(geri)
            m.stop()
            birak()
            throw e
        }
        el.post(::tur)
    }

    private fun olcum(): DisplayMetrics {
        val m = DisplayMetrics()
        @Suppress("DEPRECATION")
        ekranlar.getDisplay(Display.DEFAULT_DISPLAY).getRealMetrics(m)
        return m
    }

    /** En, boy (dik), yenileme hızı */
    fun bilgi(): JSONObject {
        val d = ekranlar.getDisplay(Display.DEFAULT_DISPLAY)
        val o = olcum()
        val hz = d.supportedModes.filter { it.physicalWidth == d.mode.physicalWidth }.maxOfOrNull { it.refreshRate } ?: d.refreshRate
        return JSONObject().put("en", min(o.widthPixels, o.heightPixels)).put("boy", maxOf(o.widthPixels, o.heightPixels)).put("hz", hz.roundToInt())
    }

    private val geri = object : MediaProjection.Callback() {
        override fun onStop() = durduruldu()
        override fun onCapturedContentResize(w: Int, h: Int) {
            bildirilen = true
            boyutla(w, h)
        }
    }

    private val dondu = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(n: Int) {}
        override fun onDisplayRemoved(n: Int) {}
        override fun onDisplayChanged(n: Int) {
            if (n != Display.DEFAULT_DISPLAY || bildirilen) return
            val o = olcum()
            boyutla(o.widthPixels, o.heightPixels)
        }
    }

    private fun boyutla(w: Int, h: Int) {
        if (w < 2 || h < 2 || w == en && h == boy) return
        en = w
        boy = h
        cizer?.kaynak?.setDefaultBufferSize(w, h)
        sanal?.resize(w, h, olcum().densityDpi)
        try {
            yayin?.boyut(w, h)
            kayit?.boyut(w, h)
        } catch (e: Throwable) {
            yayinHata(e.message ?: "$e")
        }
    }

    // ── Döngü ────────────────────────────────────────────────────────────────

    /** Yeni kare geldiğinde, sırası gelen hedefte ve en geç `NABIZ`da (yayın izlenmiyorsa daha seyrek) bir çalışır. */
    private fun tur() {
        el.removeCallbacks(turIsi)
        if (!acik) return
        val simdi = System.nanoTime()
        try {
            if (yayin?.yokla(simdi) == false) yayinBitir()
        } catch (e: Throwable) {
            yayinHata(e.message ?: "$e")
        }
        if (kayit?.yokla(simdi) == false) kayitBitir()
        if (!acik) return
        val isteyen = listOfNotNull(yayin, kayit).filter { it.istiyor() }
        val c = cizer ?: return
        if (isteyen.isNotEmpty() || resimler.isNotEmpty() || tutan > 0) {
            sonIsteyen = simdi
            if (!bagli) { // yeniden bağlanınca Android son görüntüyü hemen verir; eskisi gönderilmez
                // Kuyrukta okunmamış kare kalırsa Android yenisini onun yerine koyar ve haber vermez.
                c.yenile(3)
                gelen = 0
                kareNo = 0
                sanal?.surface = yuzey
                bagli = true
            }
        } else if (bagli && simdi - sonIsteyen > BOSTA_KAPAT) {
            sanal?.surface = null
            bagli = false
        }
        var uyan = simdi + if (yayin?.istiyor() == true) NABIZ else BOS_NABIZ
        val sirada = isteyen.filter { simdi >= it.sonra - 1_000_000 }
        if (gelen > 0 && (sirada.isNotEmpty() || resimler.isNotEmpty())) {
            c.yenile(min(gelen, 3))
            gelen = 0
            kareNo++
        }
        if (kareNo > 0) {
            for (h in sirada) {
                if (h.sonKare == kareNo && !h.zorunlu() && simdi - h.sonCizim < TAZELE) continue
                try {
                    if (!h.ciz(simdi)) continue
                } catch (e: Throwable) {
                    if (h === yayin) yayinHata(e.message ?: "$e") else kayitBitir()
                    continue
                }
                h.sonKare = kareNo
                h.sonCizim = simdi
                h.sonra = if (simdi - h.sonra > h.aralik) simdi + h.aralik else h.sonra + h.aralik
            }
            if (resimler.isNotEmpty()) {
                val b = try { Result.success(c.resim(en, boy)) } catch (e: Throwable) { Result.failure(e) }
                resimler.forEach { r -> b.fold({ r.complete(it) }, { r.completeExceptionally(it) }) }
                resimler.clear()
            }
        }
        for (h in isteyen) if (gelen > 0 || h.sonKare != kareNo) uyan = min(uyan, maxOf(h.sonra, simdi + 4_000_000))
        el.postDelayed(turIsi, maxOf(1, (uyan - System.nanoTime()) / 1_000_000))
    }

    private val turIsi = Runnable { tur() }

    // ── Bitiş ────────────────────────────────────────────────────────────────

    private fun gereksizseKapat() {
        if (acik && yayin == null && kayit == null && resimler.isEmpty() && tutan <= 0) kapat()
    }

    private fun kapat() {
        izin?.unregisterCallback(geri)
        izin?.stop()
        birak()
        Hizmet.ekran(false, false)
    }

    private fun birak() {
        izin = null
        EkranSes.kapat()
        el.removeCallbacks(turIsi)
        ekranlar.unregisterDisplayListener(dondu)
        sanal?.release()
        sanal = null
        yuzey?.release()
        yuzey = null
        cizer?.kapat()
        cizer = null
        resimler.forEach { it.completeExceptionally(Exception("Ekran yakalanamadı")) }
        resimler.clear()
        bagli = false
    }

    /** Android (ekran kilidi, durum çubuğundaki düğme, başka bir uygulamanın yakalaması) yakalamayı bitirdi. */
    private fun durduruldu() {
        if (!acik) return
        yayinHata("Android ekran yakalamayı durdurdu (telefon kilitlenmiş ya da bildirim panelinden durdurulmuş olabilir).")
        kayitBitir()
        birak()
        Hizmet.ekran(false, false)
    }

    // ── Yayın ────────────────────────────────────────────────────────────────

    fun yayinBaslat(v: JSONObject): JSONObject = ile(null) {
        yap {
            val y = Yayin(cizer ?: throw Exception("Ekran yakalanamadı"), Yayin.EKRAN, v.getInt("kisa"), v.getInt("fps"), v.getInt("kbps"), v.getString("bicim"))
            y.boyut(en, boy)
            yayin?.kapat()
            yayin = y
            bildir()
            y.bilgi()
        }
    }

    fun yayinDurdur() = yap { yayinBitir() }

    private fun yayinBitir() {
        val y = yayin ?: return
        yayin = null
        EkranSes.yayin(false)
        y.kapat()
        bildir()
        gereksizseKapat()
    }

    private fun yayinHata(neden: String) {
        if (yayin == null) return
        Kopru.yayinDurdu(Yayin.EKRAN, neden)
        yayinBitir()
    }

    // ── Kayıt ────────────────────────────────────────────────────────────────

    fun kayitBaslat(v: JSONObject) = ile(null) {
        yap {
            if (kayit != null) throw Exception("Zaten kayıt yapılıyor")
            val k = Kayit(cizer ?: throw Exception("Ekran yakalanamadı"), v, en, boy)
            kayit = k
            if (k.sesli) EkranSes.kayit(k)
            bildir()
        }
    }

    fun kayitDurdur() = yap { kayitBitir() }

    /** Dosyanın tamamlanması ayrı iş parçacığında sürer; bitince Rust'a haber verilir. */
    private fun kayitBitir() {
        val k = kayit ?: return
        kayit = null
        EkranSes.kayit(null)
        tutan++ // kodlayıcının son kareleri çıksın
        k.bitir(kareNo > 0)
        bildir()
        gereksizseKapat()
    }

    fun kayitKapandi(k: Kodlayici) = el.post { k.kapat(); tutan--; gereksizseKapat() }

    private fun bildir() = Bildirimler.ekran(yayin != null, kayit?.basladi ?: 0)

    // ── Ekran görüntüsü ──────────────────────────────────────────────────────

    /**
     * Ekranın o anki görüntüsü. İzin sorusu ya da bildirim paneli kapanana kadar `bekle` ms beklenir. Kısa kenarı `kisa`dan
     * (0 değilse) uzunsa küçültülür. `kalite`: JPEG, 0 ise PNG
     */
    fun goruntu(verilen: Intent?, bekle: Long, dosya: File, kisa: Int, kalite: Int) {
        ile(verilen) {
            Thread.sleep(bekle)
            val s = CompletableFuture<Bitmap>()
            yap { gelen = maxOf(gelen, 1); resimler.add(s); tur() }
            val b = al(s, 3)
            val k = if (kisa == 0) 1f else kisa.toFloat() / minOf(b.width, b.height)
            yaz(if (k >= 1) b else Bitmap.createScaledBitmap(b, (b.width * k).roundToInt(), (b.height * k).roundToInt(), true).also { b.recycle() }, dosya, kalite)
        }
    }

    fun yaz(b: Bitmap, dosya: File, kalite: Int = 90) {
        dosya.parentFile?.mkdirs()
        dosya.outputStream().use { b.compress(if (kalite == 0) Bitmap.CompressFormat.PNG else Bitmap.CompressFormat.JPEG, if (kalite == 0) 100 else kalite, it) }
        b.recycle()
    }

    /** İzleyicilerin anahtar kare isteği en geç bu sürede görülür */
    private const val NABIZ = 50_000_000L
    private const val BOS_NABIZ = 250_000_000L
    /** Ekran durağansa da saniyede bir kare gider (yeni izleyici, kayıp kurtarma) */
    private const val TAZELE = 1_000_000_000L
    private const val BOSTA_KAPAT = 2_000_000_000L
}

/**
 * Ekranı ya da kamerayı (`kanal`) izleyicilere gönderen hedef. Hız, anahtar kare ve izleyici bilgisi Rust'tan
 * (`Kopru.yayinIstek`) gelir.
 */
class Yayin(private val cizer: Cizer, private val kanal: Int, private var kisa: Int, private var istenenFps: Int, kbps: Int, bicim: String) : Hedef() {
    private val tur = Kodlayici.TURLER[bicim] ?: throw Exception("Bilinmeyen sıkıştırma biçimi")
    /** Kaynağın yönü (bkz. `Cizer.donuk`) */
    var kose = Cizer.DUZ
    /** Kameranın o anki ışıkta ve sıcaklıkta kaldırabildiği: Rust daha fazlasını istese de aşılmaz */
    var enFps = 60
    var enKisa = 1080
    /** İstenen kare hızı */
    val hiz get() = istenenFps
    private var kod: Kodlayici? = null
    @Volatile private var sira = 0
    private var kbps = kbps
    private var ken = 0
    private var kboy = 0
    private var izleniyor = false
    private var yer = true
    private var anahtar = true
    private var hizDegisti = 0L
    private var takili = 0L
    private val bas = System.nanoTime()
    @Volatile private var bozuk = false
    private val onarim = ArrayDeque<Long>()

    override val aralik get() = 1_000_000_000L / (kod?.fps ?: 30)
    override fun istiyor() = izleniyor
    override fun zorunlu() = anahtar

    /** Yakalanan görüntünün boyutu belli oldu ya da değişti (telefon döndü): kodlayıcı yeni boyutla kurulur. */
    override fun boyut(en: Int, boy: Int) {
        ken = en
        kboy = boy
        val (w, h, f) = Kodlayici.olc(tur, en, boy, kisa, istenenFps)
        val k = kod
        if (k != null && k.en == w && k.boy == h && k.fps == f) return
        kur(w, h, f)
    }

    private fun kur(w: Int, h: Int, f: Int) {
        kod?.kapat()
        kod = null
        bozuk = false
        // Eski kodlayıcının kapanırken çıkardığı kareler yeninin arasına karışmasın
        val no = ++sira
        kod = Kodlayici(cizer, tur, w, h, f, kbps, true, { b, i ->
            if (sira == no) {
                val bayrak = (if (i.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0) 1 else 0) or (if (i.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) 2 else 0)
                if (i.size > 0) Kopru.yayinKare(kanal, b, i.offset, i.size, bayrak, ((i.presentationTimeUs * 1000 - bas) / 1_000_000).toInt())
            }
        }, {}, { if (sira == no) bozuk = true })
        anahtar = true
        Kopru.yayinBoyut(kanal, w, h, f)
    }

    fun bilgi(): JSONObject = kod!!.let { JSONObject().put("en", it.en).put("boy", it.boy).put("fps", it.fps).put("kodlayici", Kodlayici.bul(tur)!!.name) }

    override fun yokla(simdi: Long): Boolean {
        val i = Kopru.yayinIstek(kanal)
        if (i < 0) return false
        val yeniKisa = minOf((i shr 40 and 0xfff).toInt(), enKisa)
        val yeniHiz = minOf((i shr 52 and 0xff).toInt(), enFps)
        if (yeniKisa != 0 && (yeniKisa != kisa || yeniHiz != istenenFps)) {
            kisa = yeniKisa
            istenenFps = yeniHiz
            boyut(ken, kboy)
        }
        val k = kod ?: return false
        kbps = (i and 0xffffffffL).toInt()
        val once = izleniyor
        izleniyor = i shr 32 and 1 != 0L
        if (i shr 33 and 1 != 0L) anahtar = true
        yer = i shr 34 and 1 != 0L
        if (izleniyor && !once) {
            anahtar = true
            sonra = simdi
        }
        // Düşüş hemen, artış seyrek: bazı kodlayıcılar her hız değişiminde tam kare üretir.
        if (kbps < k.kbps || kbps > k.kbps && simdi - hizDegisti > 2_000_000_000L) {
            k.hiz(kbps)
            hizDegisti = simdi
        }
        if (k.alir()) takili = 0 else if (takili == 0L) takili = simdi
        if (bozuk || takili != 0L && simdi - takili > 3_000_000_000L) {
            while (onarim.isNotEmpty() && simdi - onarim.first() > 60_000_000_000L) onarim.removeFirst()
            if (onarim.size >= 3) throw Exception("Kodlayıcı görüntü üretmiyor")
            onarim.add(simdi)
            takili = 0
            kur(k.en, k.boy, k.fps)
        }
        return true
    }

    override fun ciz(simdi: Long): Boolean {
        val k = kod ?: return false
        if (!yer || !k.alir()) return false // hat ya da kodlayıcı dolu: kare kodlanmadan atlanır
        if (anahtar) k.anahtar()
        anahtar = false
        k.ciz(ken, kboy, simdi, kose)
        return true
    }

    fun kapat() {
        sira++
        kod?.kapat()
        kod = null
    }

    companion object {
        const val EKRAN = 0
        const val KAMERA = 1
    }
}
