package com.mokoko.app

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.os.Bundle
import androidx.core.app.AppComponentFactory

/**
 * Görüntülü görüşme ve yayın izleme ekranları yaşayan sürecin pencereleridir. Süreç öldüyse (telefonun belleği azalınca
 * olur) Android, "son uygulamalar"dan dönülünce en üstte kalan ekranı kendi başına yeniden kurar; uygulama o ekranın
 * içinde, verisiz başlardı. Onun yerine hiçbir şey başlatmayan bir ekran kurulup hemen kapanır, alttaki ana ekran açılır.
 */
class Kurucu : AppComponentFactory() {
    override fun instantiateActivityCompat(cl: ClassLoader, className: String, intent: Intent?): Activity =
        if (className in YAVRULAR && !Kopru.ekranAcildi) GecisActivity() else super.instantiateActivityCompat(cl, className, intent)

    private companion object {
        val YAVRULAR = setOf("com.mokoko.app.KameraActivity", "com.mokoko.app.IzleActivity")
    }
}

@SuppressLint("Registered") // yalnızca Kurucu kurar
class GecisActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(null)
        finish()
    }
}
