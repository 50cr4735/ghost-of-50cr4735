package com.mokoko.app

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraAccessException
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.params.OutputConfiguration
import android.hardware.camera2.params.SessionConfiguration
import android.hardware.display.DisplayManager
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.util.Range
import android.util.Size
import android.view.Display
import android.view.Surface
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ExecutionException
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import kotlin.math.abs

/**
 * Görüntülü görüşmenin kamerası. Ekran kartı her kareyi telefonun duruşuna göre döndürüp kodlayıcıya çizer; boyunu,
 * hızını ve anahtar kareleri ekran paylaşımındaki gibi Rust ister (`Yayin`). Yalnızca görüşme ekranı (KameraActivity)
 * görünürken açıktır.
 */
object Kamera {
    private val is_ = HandlerThread("gos-kamera", Process.THREAD_PRIORITY_DISPLAY).apply { start() }
    private val el = Handler(is_.looper)
    private val kameralar get() = Kopru.uyg.getSystemService(Context.CAMERA_SERVICE) as CameraManager
    private val ekranlar get() = Kopru.uyg.getSystemService(Context.DISPLAY_SERVICE) as DisplayManager

    // Aşağıdakiler yalnızca `el`in iş parçacığında değişir.
    /** Açılan her kamerada artar: kapatılmış olanın geç gelen haberlerine bakılmaz */
    private var sira = 0
    private var aygit: CameraDevice? = null
    private var cizer: Cizer? = null
    private var yuzey: Surface? = null
    private var yayin: Yayin? = null
    private var boyut = Size(1280, 720)
    /** Sensörün telefona göre dönüklüğü */
    private var sensor = 90
    private var on = false
    private var sonKare = 0L
    /** Açılmasını bekleyen */
    private var bekleyen: CompletableFuture<Unit>? = null

    private class Aday(val ad: String, val id: String, val ozellik: CameraCharacteristics)

    /** Önce ön kamera. Aynı yöne bakanların ilki ana kameradır; öbürleri (geniş açı, makro) sunulmaz. */
    private fun adaylar(): List<Aday> {
        val hepsi = kameralar.cameraIdList.mapNotNull { id ->
            try {
                id to kameralar.getCameraCharacteristics(id)
            } catch (_: Exception) { // bozuk ya da o an çıkarılan
                null
            }
        }.filter { (_, o) -> o.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES)?.contains(CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_BACKWARD_COMPATIBLE) == true }
        return YONLER.mapNotNull { (ad, yon) -> hepsi.find { it.second.get(CameraCharacteristics.LENS_FACING) == yon }?.let { Aday(ad, it.first, it.second) } }
    }

    fun liste() = JSONArray().apply { adaylar().forEach { put(JSONObject().put("id", it.ad).put("ad", ADLAR[it.ad])) } }

    /** Kamerayı açar, görüntü akmaya başlayana dek bekler. Arayüz iş parçacığından çağrılmaz. */
    fun ac(v: JSONObject) {
        val s = CompletableFuture<Unit>()
        el.post {
            birak()
            bekleyen = s
            try {
                baslat(v)
            } catch (e: Throwable) {
                bozuldu(sira, neden(e))
            }
        }
        try {
            s.get(8, TimeUnit.SECONDS)
        } catch (e: ExecutionException) {
            throw e.cause ?: e
        } catch (_: TimeoutException) {
            el.post { if (bekleyen === s) birak() }
            throw Exception("Kamera açılamadı")
        }
    }

    fun kapat() {
        val s = CompletableFuture<Unit>()
        el.post { birak(); s.complete(Unit) }
        try { s.get(3, TimeUnit.SECONDS) } catch (_: TimeoutException) {}
    }

    @SuppressLint("MissingPermission") // Rust önce izni ister (`Kopru.izin`)
    private fun baslat(v: JSONObject) {
        val hepsi = adaylar()
        val a = hepsi.find { it.ad == v.optString("id") } ?: hepsi.firstOrNull() ?: throw Exception("Kamera bulunamadı")
        val fps = v.getInt("fps")
        on = a.ozellik.get(CameraCharacteristics.LENS_FACING) == CameraMetadata.LENS_FACING_FRONT
        sensor = a.ozellik.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
        boyut = boySec(a.ozellik, fps)
        val c = Cizer().also { cizer = it }
        c.kaynak.setDefaultBufferSize(boyut.width, boyut.height)
        c.kaynak.setOnFrameAvailableListener({ geldi() }, el)
        val s = Surface(c.kaynak).also { yuzey = it }
        yayin = Yayin(c, Yayin.KAMERA, v.getInt("kisa"), fps, v.getInt("kbps"), "h264")
        dondur()
        ekranlar.registerDisplayListener(dondu, el)
        val no = sira
        kameralar.openCamera(a.id, object : CameraDevice.StateCallback() {
            override fun onOpened(d: CameraDevice) {
                if (no != sira) return d.close()
                aygit = d
                try {
                    akit(no, d, s, a.ozellik, fps)
                } catch (e: Throwable) {
                    bozuldu(no, neden(e))
                }
            }

            override fun onDisconnected(d: CameraDevice) {
                d.close()
                bozuldu(no, BASKASINDA)
            }

            override fun onError(d: CameraDevice, hata: Int) {
                d.close()
                bozuldu(no, when (hata) {
                    ERROR_CAMERA_IN_USE, ERROR_MAX_CAMERAS_IN_USE -> BASKASINDA
                    ERROR_CAMERA_DISABLED -> KAPALI
                    else -> "Kamera açılamadı"
                })
            }
        }, el)
    }

    private fun akit(no: Int, d: CameraDevice, s: Surface, o: CameraCharacteristics, fps: Int) {
        val istek = d.createCaptureRequest(CameraDevice.TEMPLATE_RECORD).apply {
            addTarget(s)
            hizAraligi(o, fps)?.let { set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, it) }
            if (o.get(CameraCharacteristics.CONTROL_AF_AVAILABLE_MODES)?.contains(CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_VIDEO) == true)
                set(CaptureRequest.CONTROL_AF_MODE, CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_VIDEO)
        }
        d.createCaptureSession(SessionConfiguration(SessionConfiguration.SESSION_REGULAR, listOf(OutputConfiguration(s)), { el.post(it) }, object : CameraCaptureSession.StateCallback() {
            override fun onConfigured(c: CameraCaptureSession) {
                if (no != sira) return
                try {
                    c.setRepeatingRequest(istek.build(), null, el)
                } catch (e: Exception) {
                    return bozuldu(no, neden(e))
                }
                sonKare = System.nanoTime()
                tur(false)
            }

            override fun onConfigureFailed(c: CameraCaptureSession) = bozuldu(no, "Kamera açılamadı")
        }))
    }

    /** 720 noktalık 16:9'a en yakın boy */
    private fun boySec(o: CameraCharacteristics, fps: Int): Size {
        val h = o.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP) ?: throw Exception("Kamera açılamadı")
        val hepsi = h.getOutputSizes(SurfaceTexture::class.java).toList()
        val hizli = hepsi.filter { h.getOutputMinFrameDuration(SurfaceTexture::class.java, it) <= 1_100_000_000L / fps }
        return hizli.ifEmpty { hepsi }.minByOrNull { b ->
            abs(b.width * 9f / (b.height * 16f) - 1) * 2000 + if (b.height < 720) (720 - b.height) * 4 else b.height - 720
        } ?: Size(640, 480)
    }

    /** Karanlıkta görüntü aydınlık kalsın diye hızın düşmesine izin verilir. */
    private fun hizAraligi(o: CameraCharacteristics, fps: Int): Range<Int>? =
        o.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES)?.filter { it.upper >= fps }?.minByOrNull { (it.upper - fps) * 100 + if (it.lower < 10) 50 else it.lower }

    private val dondu = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(n: Int) {}
        override fun onDisplayRemoved(n: Int) {}
        override fun onDisplayChanged(n: Int) {
            if (n != Display.DEFAULT_DISPLAY) return
            try {
                dondur()
            } catch (e: Throwable) {
                bozuldu(sira, neden(e))
            }
        }
    }

    /** Görüntünün boyu ve yönü telefonun duruşuna uydurulur. */
    private fun dondur() {
        val y = yayin ?: return
        val ekran = ekranlar.getDisplay(Display.DEFAULT_DISPLAY).rotation * 90
        y.kose = Cizer.donuk(ekran, on)
        if ((sensor + ekran) % 180 == 0) y.boyut(boyut.width, boyut.height) else y.boyut(boyut.height, boyut.width)
    }

    private fun geldi() {
        (cizer ?: return).yenile(1)
        sonKare = System.nanoTime()
        bekleyen?.complete(Unit)
        bekleyen = null
        tur(true)
    }

    /** Her karede ve (kare gelmese de) saniyede birkaç kez */
    private fun tur(yeni: Boolean) {
        el.removeCallbacks(turIsi)
        val y = yayin ?: return
        val simdi = System.nanoTime()
        try {
            if (!y.yokla(simdi)) return birak()
            // Kamera istenenden hızlı verebilir
            if (yeni && y.istiyor() && simdi + y.aralik / 4 >= y.sonra && y.ciz(simdi)) y.sonra = maxOf(y.sonra + y.aralik, simdi)
            if (simdi - sonKare > KARE_BEKLE) throw Exception("Kameradan görüntü gelmiyor")
        } catch (e: Throwable) {
            return bozuldu(sira, neden(e))
        }
        el.postDelayed(turIsi, 250)
    }

    private val turIsi = Runnable { tur(false) }

    private fun neden(e: Throwable) = when {
        e is CameraAccessException && e.reason in listOf(CameraAccessException.CAMERA_IN_USE, CameraAccessException.MAX_CAMERAS_IN_USE) -> BASKASINDA
        e is CameraAccessException && e.reason == CameraAccessException.CAMERA_DISABLED -> KAPALI
        e is CameraAccessException -> "Kamera açılamadı"
        else -> e.message ?: "$e"
    }

    private fun bozuldu(no: Int, neden: String) {
        if (no != sira) return
        android.util.Log.w("GOS", "Kamera: $neden")
        val b = bekleyen
        bekleyen = null // nedenini `birak` değil biz söyleriz
        birak()
        if (b != null) b.completeExceptionally(Exception(neden)) else Kopru.yayinDurdu(Yayin.KAMERA, neden)
    }

    private fun birak() {
        sira++
        el.removeCallbacks(turIsi)
        ekranlar.unregisterDisplayListener(dondu)
        aygit?.close()
        aygit = null
        yayin?.kapat()
        yayin = null
        yuzey?.release()
        yuzey = null
        cizer?.kapat()
        cizer = null
        bekleyen?.completeExceptionally(Exception("Kamera açılamadı"))
        bekleyen = null
    }

    private const val KARE_BEKLE = 8_000_000_000L
    private const val BASKASINDA = "Kamerayı şu an başka bir uygulama kullanıyor."
    private const val KAPALI = "Telefon kameranın açılmasına izin vermiyor (kamera erişimi kapatılmış olabilir)."
    /** Rust ve sayfa kameraları bu adlarla bilir */
    private val YONLER = listOf("on" to CameraMetadata.LENS_FACING_FRONT, "arka" to CameraMetadata.LENS_FACING_BACK, "dis" to CameraMetadata.LENS_FACING_EXTERNAL)
    private val ADLAR = mapOf("on" to "Ön kamera", "arka" to "Arka kamera", "dis" to "Takılı kamera")
}
