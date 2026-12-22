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

/**
 * GOS ekranda değilken yaşatan hizmet: görüşme sürerken (mikrofon ve ses) ve ayar açıksa çağrı beklerken. İkisi de
 * yoksa çalışmaz.
 */
class Hizmet : Service() {
    data class Hal(val arka: Boolean = false, val gorusme: Boolean = false, val baslik: String = "", val sessiz: Boolean = false, val bas: Long = 0)

    private var uyanik: PowerManager.WakeLock? = null
    private var wifi: WifiManager.WifiLock? = null

    override fun onBind(i: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        ben = this
    }

    override fun onStartCommand(i: Intent?, f: Int, id: Int): Int {
        uygula()
        return START_NOT_STICKY // süreç öldüyse yalnızca hizmetin yeniden açılması bir işe yaramaz: Rust çalışmıyordur
    }

    @SuppressLint("WakelockTimeout") // hizmet yaşadıkça: durunca bırakılır
    private fun uygula() {
        val h = hal
        if (!h.arka && !h.gorusme) return dur()
        val tur = when {
            Build.VERSION.SDK_INT < 30 -> 0
            h.gorusme -> ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
            Build.VERSION.SDK_INT >= 34 -> ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
            else -> ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
        }
        try {
            ServiceCompat.startForeground(this, Bildirimler.HIZMET, Bildirimler.hizmet(h), tur)
        } catch (e: RuntimeException) {
            android.util.Log.w("GOS", "Hizmet öne alınamadı: $e")
            if (!h.gorusme) return dur()
        }
        if (uyanik == null) {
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
    }

    private fun dur() {
        birak()
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelf()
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
        var hal = Hal()
            private set

        /** Rust'tan: istenen durum. Hizmet gerekiyorsa başlar, gerekmiyorsa durur. */
        fun ayarla(v: JSONObject) = Kopru.arayuzde {
            val once = hal
            val gorusme = v.getBoolean("gorusme")
            hal = Hal(v.getBoolean("arka"), gorusme, v.optString("baslik"), v.optBoolean("sessiz"), if (once.gorusme && gorusme) once.bas else System.currentTimeMillis())
            if (gorusme != once.gorusme) Ses.gorusme(gorusme)
            CagriActivity.hal(hal)
            tazele()
        }

        fun tazele() = Kopru.arayuzde {
            val b = ben
            if (b != null) b.uygula()
            else if (hal.arka || hal.gorusme) {
                try {
                    ContextCompat.startForegroundService(Kopru.uyg, Intent(Kopru.uyg, Hizmet::class.java))
                } catch (e: RuntimeException) { // Android arka plandan başlatmaya izin vermedi: ekran açılınca yeniden denenir
                    android.util.Log.w("GOS", "Hizmet başlatılamadı: $e")
                }
            }
        }

        fun durdur() {
            hal = Hal()
            ben?.dur()
        }
    }
}
