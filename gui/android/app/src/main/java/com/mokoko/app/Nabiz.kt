package com.mokoko.app

import android.app.AlarmManager
import android.content.Context
import android.os.PowerManager
import android.os.SystemClock

/**
 * Çağrı beklerken telefon uyuyabilsin diye: bağlantıları yoklama zamanını bir alarm söyler, işlemci yalnızca yoklama
 * sürerken ve gelen veri işlenirken uyanık tutulur. Ne zaman kullanılacağına Rust karar verir (gui/src/android.rs, `uydur`).
 *
 * Dinleyicili tam zamanlı alarm izin istemez; pil kısıtlaması kaldırılmış uygulamalarda derin uykuda (Doze) da çalar.
 */
object Nabiz : AlarmManager.OnAlarmListener {
    private fun kilit(ad: String) =
        (Kopru.uyg.getSystemService(Context.POWER_SERVICE) as PowerManager).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, ad).apply { setReferenceCounted(false) }

    private val yoklama by lazy { kilit("gos:nabiz") }
    private val veri by lazy { kilit("gos:veri") }
    private var veriSon = 0L
    @Volatile private var vakti = 0L

    /** İşlemciyi en az `ms` daha uyanık tutar. */
    @Synchronized
    fun uyanik(ms: Long) {
        val simdi = SystemClock.elapsedRealtime()
        if (veri.isHeld && simdi + ms <= veriSon) return
        veriSon = simdi + ms
        veri.acquire(ms)
    }

    /** Sonraki yoklama `ms` sonra; 0: yoklama yok. */
    @Synchronized
    fun kur(ms: Long) {
        val a = Kopru.uyg.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        a.cancel(this)
        vakti = SystemClock.elapsedRealtime() + ms
        if (ms > 0) a.setExact(AlarmManager.ELAPSED_REALTIME_WAKEUP, vakti, "gos:nabiz", this, Kopru.arayuz)
    }

    override fun onAlarm() {
        yoklama.acquire(25_000)
        val gec = SystemClock.elapsedRealtime() - vakti
        Thread({
            val sonra = Kopru.nabiz(gec)
            if (sonra > 0) kur(sonra)
            yoklama.release()
        }, "gos-alarm").start()
    }
}
