package com.mokoko.app

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Process

/**
 * Uygulamayı kapatıp yeniden açar. Ayrı bir süreçte çalışır: kapanan süreç kendini yeniden açamaz, Android onun açtığı
 * ekranı da onunla birlikte kapatır.
 */
class YenidenActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val eski = intent.getIntExtra(ESKI, 0)
        if (eski != 0 && eski != Process.myPid()) Process.killProcess(eski)
        window.decorView.postDelayed({
            startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK))
            finish()
            window.decorView.postDelayed({ Process.killProcess(Process.myPid()) }, 2000)
        }, 300)
    }

    companion object {
        private const val ESKI = "eski"

        fun ac(c: Context) = c.startActivity(
            Intent(c, YenidenActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK).putExtra(ESKI, Process.myPid())
        )

        /**
         * Görüntülü görüşme ve yayın izleme ekranları yaşayan sürecin pencereleridir; `super.onCreate`ten önce çağırırlar.
         * Süreç öldüyse (telefonun belleği azalınca olur) Android, "son uygulamalar"dan dönülünce en üstte kalan ekranı kendi
         * başına yeniden kurar; uygulama o ekranın içinde, verisiz başlardı. Onun yerine baştan, ana ekranla açılır.
         */
        fun yetim(a: Activity) {
            if (Kopru.ekranAcildi) return
            ac(a)
            Process.killProcess(Process.myPid())
        }
    }
}
