package com.mokoko.app

import android.annotation.SuppressLint
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import org.json.JSONObject
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException

/**
 * GOS ekranda değilken yaşatan hizmet: görüşme sürerken (mikrofon ve ses) ve ayar açıksa çağrı beklerken. İkisi de
 * yoksa çalışmaz. İşlemci yalnızca `uyanik` iken hep açık tutulur; çağrı beklerken `Nabiz` yeter.
 */
class Hizmet : Service() {
    data class Hal(
        val arka: Boolean = false, val gorusme: Boolean = false, val uyanik: Boolean = false, val baslik: String = "",
        val sessiz: Boolean = false, val bas: Long = 0, val ekran: Boolean = false,
    )

    private var uyanik: PowerManager.WakeLock? = null
    private var wifi: WifiManager.WifiLock? = null

    override fun onBind(i: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        ben = this
    }

    override fun onStartCommand(i: Intent?, f: Int, id: Int): Int {
        if (Kopru.ana == null) ekransiz = true
        // Android bellek için süreci kapatmış, şimdi hizmeti yeniden başlatıyor: Rust da yeniden başlamalı.
        if (i == null && !hal.arka && !hal.gorusme) {
            basliyor = true
            Kopru.ekransizBasla(this, false) {
                basliyor = false
                if (!it && !hal.gorusme) dur()
            }
        } else uygula()
        return START_STICKY
    }

    @SuppressLint("WakelockTimeout") // hizmet yaşadıkça: durunca bırakılır
    private fun uygula(): Boolean {
        val h = hal
        if (!h.arka && !h.gorusme) return dur()
        var oldu = true
        var tur = when {
            Build.VERSION.SDK_INT < 30 -> 0
            h.gorusme -> ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
            Build.VERSION.SDK_INT >= 34 -> ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
            else -> ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
        }
        if (h.ekran && Build.VERSION.SDK_INT >= 29) tur = tur or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION
        try {
            ServiceCompat.startForeground(this, Bildirimler.HIZMET, Bildirimler.hizmet(h), tur)
        } catch (e: RuntimeException) {
            android.util.Log.w("GOS", "Hizmet öne alınamadı: $e")
            if (!h.gorusme) return dur()
            oldu = false
        }
        if (!h.uyanik) {
            uyanik?.release()
            uyanik = null
        } else if (uyanik == null) {
            uyanik = (getSystemService(Context.POWER_SERVICE) as PowerManager).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "gos:bagli").apply {
                setReferenceCounted(false)
                acquire()
            }
        }
        if (h.gorusme && wifi == null) {
            @Suppress("DEPRECATION")
            wifi = (applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager).createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "gos:gorusme").apply {
                setReferenceCounted(false)
                acquire()
            }
        } else if (!h.gorusme) {
            wifi?.release()
            wifi = null
        }
        return oldu
    }

    private fun dur(): Boolean {
        birak()
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelf()
        return false
    }

    private fun birak() {
        uyanik?.release()
        uyanik = null
        wifi?.release()
        wifi = null
    }

    override fun onDestroy() {
        birak()
        if (ben === this) ben = null
        super.onDestroy()
    }

    companion object {
        private var ben: Hizmet? = null
        /** Hizmet ekran yokken başladı (telefon açılınca) */
        private var ekransiz = false
        /** Rust ekransız başlıyor: istenen durum henüz belli değil, hizmet durmasın */
        private var basliyor = false
        var hal = Hal()
            private set

        /** Rust'tan: istenen durum. Hizmet gerekiyorsa başlar, gerekmiyorsa durur. */
        fun ayarla(v: JSONObject) = Kopru.arayuzde {
            val once = hal
            val gorusme = v.getBoolean("gorusme")
            hal = Hal(
                v.getBoolean("arka"), gorusme, v.getBoolean("uyanik"), v.optString("baslik"), v.optBoolean("sessiz"),
                if (once.gorusme && gorusme) once.bas else System.currentTimeMillis(), once.ekran,
            )
            if (gorusme != once.gorusme) Ses.gorusme(gorusme)
            CagriActivity.hal(hal)
            tazele()
        }

        /**
         * Android ekranı ancak bu türde bir hizmet sürerken yakalatır. `bekle`: tür değişene kadar bekler (arayüz iş
         * parçacığından çağrılmaz), olup olmadığını döner.
         */
        fun ekran(acik: Boolean, bekle: Boolean = true): Boolean {
            val s = CompletableFuture<Boolean>()
            Kopru.arayuzde {
                hal = hal.copy(ekran = acik)
                s.complete(ben?.uygula() ?: false)
            }
            return !bekle || try { s.get(5, TimeUnit.SECONDS) } catch (_: TimeoutException) { false }
        }

        fun tazele() = Kopru.arayuzde {
            val b = ben
            if (b == null) baslat() else if (!basliyor || hal.arka || hal.gorusme) b.uygula()
        }

        private fun baslat() {
            if (!hal.arka && !hal.gorusme) return
            try {
                ContextCompat.startForegroundService(Kopru.uyg, Intent(Kopru.uyg, Hizmet::class.java))
            } catch (e: RuntimeException) { // Android arka plandan başlatmaya izin vermedi: ekran açılınca yeniden denenir
                android.util.Log.w("GOS", "Hizmet başlatılamadı: $e")
            }
        }

        /**
         * Ana ekran görünür oldu. Telefon açılınca başlamış hizmete Android mikrofonu sonradan da vermez ("not allowed to
         * start from BOOT_COMPLETED"): görüşmeler için yenisi başlatılır.
         */
        fun ekranAcildi() {
            if (!ekransiz) return
            ekransiz = false
            ben?.dur()
            ben = null
            baslat()
        }

        fun durdur() {
            hal = Hal()
            ben?.dur()
        }
    }
}
