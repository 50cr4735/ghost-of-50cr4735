package com.mokoko.app

import android.app.Activity
import android.content.Intent
import android.media.projection.MediaProjectionConfig
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import java.io.File
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit

/**
 * Görünmez ekran: Android'in "ekran yakalansın mı" sorusunu açar. Bildirimdeki "Ekran görüntüsü" düğmesi de buraya gelir;
 * o an hangi uygulama açıksa onun üstünde sorulur, GOS öne gelmez.
 */
class YakalaActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) return // yanıt onActivityResult'a gelecek
        val goruntu = intent.action == GORUNTU
        if (goruntu && (Ekran.acik || !Hizmet.hal.gorusme)) {
            finish()
            if (Ekran.acik) cek(null)
            return
        }
        val m = getSystemService(MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
        // Görüntüde tüm ekran; yayında ve kayıtta kullanıcı isterse tek bir uygulama seçer.
        val i = if (goruntu && Build.VERSION.SDK_INT >= 34) m.createScreenCaptureIntent(MediaProjectionConfig.createConfigForDefaultDisplay()) else m.createScreenCaptureIntent()
        @Suppress("DEPRECATION")
        startActivityForResult(i, 1)
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(istek: Int, sonuc: Int, veri: Intent?) {
        val i = if (sonuc == RESULT_OK) veri else null
        finish()
        if (intent.action != GORUNTU) yanit?.complete(i)
        else if (i != null) cek(i)
    }

    override fun onDestroy() {
        super.onDestroy()
        if (!isChangingConfigurations && intent.action != GORUNTU) yanit?.complete(null)
    }

    private fun cek(i: Intent?) = Thread {
        val ayar = Kopru.goruntuAyari()
        val kalite = ayar and 0xff
        val f = File(cacheDir, "Ghost50cr4735/gonderilen/${System.currentTimeMillis()}.${if (kalite == 0) "png" else "jpg"}")
        val y = org.json.JSONObject().put("yol", f.path)
        try {
            Ekran.goruntu(i, 800, f, ayar shr 8, kalite) // bildirim paneli ya da soru kapansın
        } catch (e: Throwable) {
            y.put("hata", e.message ?: "$e")
        }
        Kopru.bildir("goruntu", y)
    }.start()

    companion object {
        const val GORUNTU = "goruntu"
        @Volatile private var yanit: CompletableFuture<Intent?>? = null

        /** İzni sorar, yanıtı bekler. Vazgeçilirse null. */
        fun sor(): Intent? {
            val y = CompletableFuture<Intent?>().also { yanit = it }
            val a = Kopru.ana ?: return null
            // Kendi görevinde: "tek uygulama" olarak GOS seçilirse Android ana ekranı öne getirip üstündekileri kapatır
            a.runOnUiThread { a.startActivity(Intent(a, YakalaActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_ANIMATION)) }
            return try { y.get(180, TimeUnit.SECONDS) } catch (_: java.util.concurrent.TimeoutException) { null } finally { yanit = null }
        }
    }
}
