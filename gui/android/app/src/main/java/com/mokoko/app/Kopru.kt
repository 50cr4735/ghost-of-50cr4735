package com.mokoko.app

import android.annotation.SuppressLint
import android.app.Activity
import android.app.ActivityManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.media.MediaScannerConnection
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.Process
import android.os.SystemClock
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.provider.Settings
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.nio.ByteBuffer
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference

/**
 * Rust ile Android arasındaki tek kapı (öbür ucu: gui/src/android.rs). Rust `cagir` ile bir iş ister; Android `olay` ile
 * haber verir. İkisi de JSON taşır. `cagir` Rust'ın iş parçacıklarından gelir, arayüz iş parçacığından asla.
 */
object Kopru {
    init {
        System.loadLibrary("gos")
    }

    lateinit var uyg: Context
    val arayuz = Handler(Looper.getMainLooper())

    @Volatile var ana: MainActivity? = null
    /** Ana ekran bu süreçte bir kez olsun açıldı (bkz. `yetim`, YenidenActivity.kt) */
    @Volatile var ekranAcildi = false
    @Volatile var izle: IzleActivity? = null
    @Volatile var kamera: KameraActivity? = null
    /** Bu ekran kapatıldı ama Android onu daha yok etmemiş olabilir; yenisi kurulunca biter (android.rs, `eskisi_gitsin`) */
    @Volatile var izleGidiyor = false
    @Volatile var kameraGidiyor = false

    /** Bu sınıfı Rust'a tanıtır ve klasörleri bildirir (satır satır AD=yol). Rust'ın ana işlevi başlamadan önce çağrılır. */
    @JvmStatic private external fun kur(ortam: String)
    @JvmStatic private external fun olay(ad: String, veri: String)
    @JvmStatic private external fun ekransiz(dil: String, acilis: Boolean): Boolean
    /** Ana ekran birazdan kurulacak: bir çağrı yanıtlandığı için mi? */
    @JvmStatic external fun cagriyla(evet: Boolean)
    /** Alarm çaldı (bkz. Nabiz). Sonraki alarma kalan süreyi döner; 0: kurulmasın. */
    @JvmStatic external fun nabiz(gec: Long): Long
    @JvmStatic fun uyanik(ms: Long) = Nabiz.uyanik(ms)

    // Ekran paylaşımı ve kamera (`Yayin`, Ekran.kt): kareler ve ses kopyalanmadan geçer. `kanal`: `Yayin.EKRAN`, `Yayin.KAMERA`
    /**
     * Yayının istedikleri: kbps | izleniyor << 32 | anahtar kare << 33 | hatta yer var << 34 | görüntünün kısa kenarı << 40
     * (0: baştaki) | kare hızı << 52. Yayın yoksa -1.
     */
    @JvmStatic external fun yayinIstek(kanal: Int): Long
    /** `bayrak`: 1 anahtar kare, 2 kodlayıcının ayar bilgisi (kare değil) */
    @JvmStatic external fun yayinKare(kanal: Int, b: ByteBuffer, bas: Int, n: Int, bayrak: Int, ms: Int)
    @JvmStatic external fun yayinBoyut(kanal: Int, en: Int, boy: Int, fps: Int)
    @JvmStatic external fun yayinDurdu(kanal: Int, neden: String)
    @JvmStatic external fun yayinSes(b: ByteBuffer, n: Int)

    /** Ekran görüntüsünün ayarları: en çok boy << 8 (0: ekranınki) | JPEG kalitesi (0: PNG) */
    @JvmStatic external fun goruntuAyari(): Int

    // İzlenen yayın (Goruntu.kt). `b` yalnızca çağrı sürerken geçerlidir.
    @JvmStatic fun goruntuKare(b: ByteBuffer, tur: Int, anahtar: Boolean, ms: Long, en: Int, boy: Int, fps: Int): Int =
        izle?.goruntu?.kare(b, tur, anahtar, ms, en, boy, fps) ?: Goruntu.YUZEY_YOK

    fun hazirla(c: Context) {
        if (::uyg.isInitialized) return
        uyg = c.applicationContext
        val (d, g) = uyg.filesDir.path to uyg.cacheDir.path
        @Suppress("DEPRECATION")
        val inen = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).path
        kur("HOME=$d\nTMPDIR=$g\nXDG_DATA_HOME=$d/veri\nXDG_CONFIG_HOME=$d/ayar\nXDG_CACHE_HOME=$g\nGOS_INDIRILENLER=$inen")
        agiIzle()
    }

    /**
     * Ekran açılmadan çağrı beklemeye başlar (ayarlar izin veriyorsa). `acilis`: telefon açıldı. `son`, arayüz iş
     * parçacığında, başlayıp başlamadığını alır.
     */
    fun ekransizBasla(c: Context, acilis: Boolean, son: (Boolean) -> Unit) {
        hazirla(c)
        val dil = java.util.Locale.getDefault().language
        Thread {
            val oldu = ekransiz(dil, acilis)
            arayuz.post { son(oldu) }
        }.start()
    }

    fun bildir(ad: String, veri: JSONObject = JSONObject()) = olay(ad, veri.toString())

    @JvmStatic
    fun cagir(komut: String, veri: String): String {
        val y = JSONObject()
        try {
            y.put("tamam", yap(komut, JSONObject(veri)) ?: JSONObject.NULL)
        } catch (e: Throwable) {
            y.put("hata", e.message ?: e.toString())
        }
        return y.toString()
    }

    private fun yap(komut: String, v: JSONObject): Any? = when (komut) {
        "metinler" -> Bildirimler.metinler(v)
        "izin" -> izin(v.getString("ad"))
        "hizmet" -> Hizmet.ayarla(v)
        "hizmet_tazele" -> Hizmet.tazele()
        "nabiz" -> Nabiz.kur(v.getLong("ms"))
        "ekran" -> Ekran.bilgi()
        "kodlayicilar" -> JSONObject().apply { for ((ad, tur) in Kodlayici.TURLER) Kodlayici.bul(tur)?.let { put(ad, it.name) } }
        "cozuculer" -> JSONObject().apply { for ((n, ad) in listOf("h264", "hevc", "av1").withIndex()) put(ad, Cozucu.bul(Cozucu.TURLER[n], 1920, 1080) != null) }
        "yayin_baslat" -> Ekran.yayinBaslat(v)
        "yayin_durdur" -> Ekran.yayinDurdur()
        "yayin_ses" -> EkranSes.yayin(v.getBoolean("acik"))
        "kameralar" -> Kamera.liste()
        "kamera_ac" -> Kamera.ac(v)
        "kamera_kapat" -> Kamera.kapat()
        "kamera_ekrani_kapat" -> arayuzde { kamera?.finish() }
        "gidiyor" -> if (v.getString("ekran") == "kamera") kameraGidiyor else izleGidiyor
        "arayuz_bitsin" -> arayuzBitsin()
        "kayit_baslat" -> Ekran.kayitBaslat(v)
        "kayit_durdur" -> Ekran.kayitDurdur()
        "anlik_bildir" -> Bildirimler.anlik(v)
        "anlik_sil" -> Bildirimler.anlikSil(v.optInt("no", -1))
        "cagri" -> Bildirimler.cagri(v)
        "cagri_bitti" -> Bildirimler.cagriBitti(v)
        "bildirim" -> Bildirimler.goster(v)
        "bildirim_sil" -> Bildirimler.sil(v.getInt("no"))
        "hoparlor" -> Ses.hoparlor(v.getBoolean("acik"))
        "ses_otursun" -> Ses.otursun(v.getBoolean("gorusme"))
        "dosya_sec" -> dosyaSec(v)
        "belge_yeri" -> belgeYeri(v.getString("ad"))
        "belge_yaz" -> belgeYaz(Uri.parse(v.getString("uri")), File(v.getString("yol")))
        "dosya_ac" -> dosyaAc(File(v.getString("yol")))
        "tara" -> MediaScannerConnection.scanFile(uyg, arrayOf(v.getString("yol")), null, null)
        "klasor_ac" -> klasorAc()
        "adres_ac" -> adresAc(v.getString("adres"))
        "pano" -> pano(v.getString("metin"))
        "http" -> http(v)
        "izle_kapat" -> arayuzde { izle?.finish() }
        "bugun" -> java.time.LocalDate.now().toString()
        "simdi" -> java.time.LocalDateTime.now().format(java.time.format.DateTimeFormatter.ofPattern("yyyy-MM-dd HH.mm.ss", java.util.Locale.ROOT))
        "pil" -> pil(v.optBoolean("iste"))
        "izinler" -> JSONObject().put("bildirim", Bildirimler.acik()).put("baslatma", baslatmaEkrani != null)
        "bir_kez" -> birKez(v.getString("ad"))
        "ayar_ac" -> when (v.getString("ne")) {
            "bildirim" -> bildirimAc()
            "baslatma" -> baslatmaAc()
            else -> uygulamaAyari()
        }
        "yeniden_baslat" -> yenidenBaslat()
        "cik" -> cik(v.optBoolean("ekransiz"))
        "her_seyi_sil" -> (uyg.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).clearApplicationUserData()
        else -> throw IllegalArgumentException("Bilinmeyen komut: $komut")
    }

    fun arayuzde(f: () -> Unit) {
        arayuz.post(f)
    }

    /** wry'nin arayüz iş parçacığındaki sırasında en çok 8 iş bekler, her turda biri yapılır: hepsi bitene dek bekler. */
    private fun arayuzBitsin() {
        val kalan = CountDownLatch(10)
        fun tur() {
            kalan.countDown()
            if (kalan.count > 0) arayuz.post(::tur)
        }
        arayuz.post(::tur)
        kalan.await(5, TimeUnit.SECONDS)
    }

    // ── İzinler ──────────────────────────────────────────────────────────────

    fun mikrofonVar() = uyg.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) == android.content.pm.PackageManager.PERMISSION_GRANTED

    /** İzin yoksa ister ve yanıtı bekler. */
    private fun izin(ad: String): Boolean {
        val i = when (ad) {
            "mikrofon" -> android.Manifest.permission.RECORD_AUDIO
            "kamera" -> android.Manifest.permission.CAMERA
            "bildirim" -> if (Build.VERSION.SDK_INT >= 33) android.Manifest.permission.POST_NOTIFICATIONS else return true
            // Android 10 ve öncesinde ortak İndirilenler klasörüne yazmak izin ister
            "depo" -> if (Build.VERSION.SDK_INT <= 29) android.Manifest.permission.WRITE_EXTERNAL_STORAGE else return true
            else -> throw IllegalArgumentException(ad)
        }
        if (uyg.checkSelfPermission(i) == android.content.pm.PackageManager.PERMISSION_GRANTED) return true
        // Öndeki ekran sorar: arkadakine Android yanıtı ancak öne gelince verirdi.
        val ekran: IzinliActivity? = kamera ?: ana
        // İki kez reddedilen izni Android bir daha sormaz, hemen "hayır" der: artık yalnızca ayarlardan açılabilir. İlk ret
        // `yineSorar`dan anlaşılır (hiç sorulmamışken ve ikinci retten sonra yanlıştır).
        val yineSorar = { ekran?.shouldShowRequestPermissionRationale(i) == true }
        if (yineSorar()) birKez("$ad-reddedildi")
        val bas = SystemClock.elapsedRealtime()
        val tamam = bekle<IzinliActivity, Boolean>(180, ekran) { a, son -> a.izinIste(i, son) } ?: return false
        val sorulmadi = SystemClock.elapsedRealtime() - bas < 700
        if (!tamam && !yineSorar() && (sorulmadi || kayit.getBoolean("$ad-reddedildi", false))) bildir("izin_kapali", JSONObject().put("ad", ad))
        return tamam
    }

    /** Bildirim iznini Android hâlâ soruyorsa sorar, yoksa GOS'un bildirim ayarlarını açar. */
    private fun bildirimAc() {
        if (Build.VERSION.SDK_INT >= 33 && ana?.shouldShowRequestPermissionRationale(android.Manifest.permission.POST_NOTIFICATIONS) == true) izin("bildirim")
        else baslat(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, uyg.packageName))
    }

    private fun uygulamaAyari() = baslat(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${uyg.packageName}")))

    /**
     * Honor ve Huawei'nin "Uygulama başlatma" ayarı. Orada otomatik yönetilen uygulamaya telefonun açıldığı ve uygulamanın
     * güncellendiği haber verilmez (`Acilis` hiç çalışmaz). Ayarın durumu okunamaz; kullanıcı kendisi değiştirir.
     */
    private val baslatmaEkrani: Intent? by lazy {
        listOf("hihonor", "huawei").firstNotNullOfOrNull { marka ->
            val i = Intent("$marka.intent.action.HSM_STARTUPAPP_MANAGER")
            uyg.packageManager.queryIntentActivities(i, 0).firstOrNull()?.activityInfo?.let { i.setClassName(it.packageName, it.name) }
        }
    }

    private fun baslatmaAc() {
        try {
            baslat(baslatmaEkrani!!)
        } catch (_: RuntimeException) { // bazı sürümlerde başka uygulamalara kapalı
            uygulamaAyari()
        }
    }

    /** Bu telefona ait küçük notlar (ayarlar yedekle başka cihaza taşınabilir, bunlar taşınmaz) */
    private val kayit get() = uyg.getSharedPreferences("telefon", Context.MODE_PRIVATE)

    /** Bu telefonda ilk kez mi soruluyor? */
    private fun birKez(ad: String): Boolean {
        if (kayit.getBoolean(ad, false)) return false
        kayit.edit().putBoolean(ad, true).apply()
        return true
    }

    /** Ana ekrandan bir başkasını açtırıp sonucunu bekler. */
    private fun sonuc(sn: Long, i: Intent): Intent? = bekle<MainActivity, Intent>(sn, ana) { a, son -> a.sonucIcin(i, son) }

    /** Bir ekrana iş yaptırıp sonucunu bekler. Ekran yoksa ya da süre dolarsa null. */
    private fun <A, T> bekle(sn: Long, a: A?, f: (A, (T?) -> Unit) -> Unit): T? {
        if (a == null) return null
        val sonuc = AtomicReference<T?>()
        val kilit = CountDownLatch(1)
        arayuz.post {
            try {
                f(a) { sonuc.set(it); kilit.countDown() }
            } catch (e: Throwable) {
                kilit.countDown()
            }
        }
        kilit.await(sn, TimeUnit.SECONDS)
        return sonuc.get()
    }

    // ── Dosyalar ─────────────────────────────────────────────────────────────

    /** Seçilen dosyaları `hedef` klasörüne kopyalar, yollarını döner. */
    private fun dosyaSec(v: JSONObject): JSONArray {
        val hedef = File(v.getString("hedef"))
        val i = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
            .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, v.optBoolean("coklu"))
        val r = sonuc(3600, i)
        val adresler = ArrayList<Uri>()
        r?.clipData?.let { c -> for (n in 0 until c.itemCount) adresler.add(c.getItemAt(n).uri) }
        if (adresler.isEmpty()) r?.data?.let { adresler.add(it) }
        val y = JSONArray()
        for ((n, u) in adresler.withIndex()) {
            val ad = (belgeAdi(u) ?: "dosya").replace(Regex("[/\\\\\\u0000]"), "_").trimStart('.').ifEmpty { "dosya" }
            // Aynı adlı iki dosya birbirini ezmesin: her biri kendi klasöründe
            val f = File(File(hedef, "${System.currentTimeMillis()}-$n").apply { mkdirs() }, ad)
            (uyg.contentResolver.openInputStream(u) ?: throw Exception("Dosya açılamadı")).use { g -> f.outputStream().use { g.copyTo(it, 1 shl 18) } }
            y.put(f.path)
        }
        return y
    }

    private fun belgeAdi(u: Uri): String? =
        uyg.contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }

    private fun belgeYeri(ad: String): String? {
        val i = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(tur(ad)).putExtra(Intent.EXTRA_TITLE, ad)
        return sonuc(3600, i)?.data?.toString()
    }

    private fun belgeYaz(u: Uri, f: File): String? {
        try {
            (uyg.contentResolver.openOutputStream(u, "wt") ?: throw Exception("Dosya kaydedilemedi")).use { c -> f.inputStream().use { it.copyTo(c, 1 shl 18) } }
        } catch (e: Throwable) {
            try { DocumentsContract.deleteDocument(uyg.contentResolver, u) } catch (_: Throwable) {}
            throw e
        }
        return belgeAdi(u)
    }

    private fun tur(ad: String): String =
        MimeTypeMap.getSingleton().getMimeTypeFromExtension(ad.substringAfterLast('.', "").lowercase()) ?: "application/octet-stream"

    private fun paylas(f: File): Uri = FileProvider.getUriForFile(uyg, "${uyg.packageName}.dosya", f)

    private fun dosyaAc(f: File) = baslat(
        Intent.createChooser(
            Intent(Intent.ACTION_VIEW).setDataAndType(paylas(f), tur(f.name)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), null
        ).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    )

    private fun klasorAc() {
        val u = DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", "primary:Download/Ghost of 50cr4735")
        try {
            baslat(Intent(Intent.ACTION_VIEW).setDataAndType(u, DocumentsContract.Document.MIME_TYPE_DIR).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
        } catch (_: Throwable) {
            baslat(Intent(android.app.DownloadManager.ACTION_VIEW_DOWNLOADS))
        }
    }

    /**
     * Adresi tarayıcıda açar. Güncelleme dosyası, tarayıcının sekmelerine girmeyen geçici pencerede ("Custom Tab") iner: sıradan sekme
     * geride boş kalır, tarayıcı da yeniden açıldığında aynı dosyayı bir daha indirmeyi sorar. Pencere ayrı görevdedir; yoksa kurulumdan
     * sonra son uygulamalarda GOS'un yerine o çıkar. Seçici, araya GitHub uygulaması girmesin diye.
     */
    private fun adresAc(adres: String) = baslat(Intent(Intent.ACTION_VIEW, Uri.parse(adres)).apply {
        if (adres.endsWith(".apk")) {
            selector = Intent(Intent.ACTION_VIEW, Uri.parse("http:")).addCategory(Intent.CATEGORY_BROWSABLE)
            putExtras(Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
    })

    private fun baslat(i: Intent) {
        val a: Activity? = ana
        if (a != null) a.startActivity(i) else uyg.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    private fun pano(metin: String) {
        val p = uyg.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        p.setPrimaryClip(ClipData.newPlainText("GOS", metin))
    }

    // ── Ağ ───────────────────────────────────────────────────────────────────

    /** HTTPS isteği; yanıtın gövdesi `hedef` dosyasına yazılır. Durum kodunu döner. */
    private fun http(v: JSONObject): Int {
        val enCok = v.optLong("en_cok", Long.MAX_VALUE)
        val son = System.nanoTime() + TimeUnit.SECONDS.toNanos(v.optLong("sure", 20))
        val u = URL(v.getString("adres"))
        require(u.protocol == "https" || (u.protocol == "http" && u.host == "127.0.0.1")) { "Yalnızca HTTPS" }
        val b = u.openConnection() as HttpURLConnection
        try {
            b.connectTimeout = 15_000
            b.readTimeout = 20_000
            b.setRequestProperty("User-Agent", "Ghost50cr4735")
            v.optString("kabul").takeIf { it.isNotEmpty() }?.let { b.setRequestProperty("Accept", it) }
            val kod = b.responseCode
            (if (kod >= 400) b.errorStream else b.inputStream)?.use { g ->
                File(v.getString("hedef")).outputStream().use { c ->
                    val t = ByteArray(1 shl 16)
                    var n = 0L
                    while (true) {
                        val k = g.read(t)
                        if (k < 0) break
                        n += k
                        if (n > enCok) throw Exception("Yanıt çok büyük")
                        if (System.nanoTime() > son) throw Exception("Süre doldu")
                        c.write(t, 0, k)
                    }
                }
            }
            return kod
        } finally {
            b.disconnect()
        }
    }

    /** Wi-Fi ↔ mobil veri geçişleri: Rust bağlantılarını yeni ağdan yeniden kurar. */
    private fun agiIzle() {
        val c = uyg.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
        try {
            c.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
                private var onceki: Network? = c.activeNetwork
                override fun onAvailable(n: Network) {
                    if (n == onceki) return
                    onceki = n
                    if (Hizmet.hal.arka) Nabiz.uyanik(15_000)
                    bildir("ag")
                }
                override fun onLost(n: Network) {
                    onceki = null
                }
            })
        } catch (_: RuntimeException) {
        }
    }

    // ── Uygulama ─────────────────────────────────────────────────────────────

    /**
     * Pil kısıtlaması kaldırılmış mı? Uygulama bunu kendisi kaldıramaz: `iste` ise Android'in onay penceresi açılır ve
     * yanıt beklenir.
     */
    @SuppressLint("BatteryLife")
    private fun pil(iste: Boolean): Boolean {
        val p = uyg.getSystemService(Context.POWER_SERVICE) as PowerManager
        if (p.isIgnoringBatteryOptimizations(uyg.packageName)) return true
        if (!iste) return false
        val i = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${uyg.packageName}"))
        sonuc(600, i)
        return p.isIgnoringBatteryOptimizations(uyg.packageName)
    }

    private fun yenidenBaslat() {
        arayuz.post {
            Hizmet.durdur()
            Bildirimler.hepsiniSil()
            YenidenActivity.ac(ana ?: uyg) // bu süreci o kapatır
        }
    }

    /** `ekransiz`: ekranı kapatıldığı için bitiyor. O arada yeniden açılmışsa baştan başlatılır, yeni ekran da kapanmasın. */
    private fun cik(ekransiz: Boolean) {
        arayuz.post {
            if (!ekransiz) {
                izle?.finish()
                kamera?.finish()
                ana?.finishAndRemoveTask()
            }
            Hizmet.durdur()
            Bildirimler.hepsiniSil()
            arayuz.postDelayed({
                val a = ana
                if (ekransiz && a != null) YenidenActivity.ac(a) else Process.killProcess(Process.myPid())
            }, 300)
        }
    }
}
