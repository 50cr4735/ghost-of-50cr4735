package com.mokoko.app

import android.app.Activity
import android.app.KeyguardManager
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.util.Base64
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.widget.Chronometer
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.graphics.drawable.RoundedBitmapDrawableFactory
import org.json.JSONObject
import java.util.Locale

/**
 * Gelen çağrı ekranı: kilit ekranının üstünde de açılır. Sayfa değil, yerel ekran: hemen görünmesi gerekir. Kilitli
 * telefonda yanıtlanınca kilit açılmadan konuşulur: bu ekran süre, sustur, hoparlör ve bitir düğmeleriyle kalır. Görüntülü
 * görüşmek için kilit açılır.
 */
class CagriActivity : Activity() {
    /** Yanıtlandı, görüşme bu ekrandan yürüyor */
    private var suren = false
    private var basladi = false
    private lateinit var c: JSONObject
    private var sure: Chronometer? = null
    private var mik: ImageButton? = null
    private var hop: ImageButton? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true)
            setTurnScreenOn(true)
        }
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        c = Bildirimler.calan ?: return finish()
        acik = this
        setContentView(ekran())
    }

    override fun onDestroy() {
        if (acik === this) acik = null
        super.onDestroy()
    }

    private fun dp(n: Int) = (n * resources.displayMetrics.density).toInt()

    private fun ekran(): View {
        val ad = c.optString("ad").ifEmpty { "?" }
        val kok = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            background = GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM, intArrayOf(0xFF16263A.toInt(), 0xFF0C121E.toInt()))
            setPadding(dp(24), dp(96), dp(24), dp(72))
        }
        fun yazi(s: String, boy: Float, renk: Int, kalin: Boolean = false) = TextView(this).apply {
            text = s
            textSize = boy
            setTextColor(renk)
            gravity = Gravity.CENTER
            maxLines = 2
            if (kalin) typeface = Typeface.DEFAULT_BOLD
        }
        val resim = c.optString("gorsel").takeIf { it.isNotEmpty() }?.let { Base64.decode(it, Base64.DEFAULT) }?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }
        val yuz: View = if (resim != null) ImageView(this).apply {
            setImageDrawable(RoundedBitmapDrawableFactory.create(resources, resim).apply { isCircular = true })
            scaleType = ImageView.ScaleType.CENTER_CROP
        } else yazi(basHarfler(ad), 40f, 0xFF071311.toInt(), true).apply {
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                var h = 0
                ad.codePoints().forEach { h = h * 31 + it }
                setColor(Color.HSVToColor(floatArrayOf(Integer.remainderUnsigned(h, 360).toFloat(), 0.45f, 0.83f)))
            }
        }
        kok.addView(yuz, LinearLayout.LayoutParams(dp(128), dp(128)))
        kok.addView(yazi(ad, 28f, Color.WHITE, true), boslukla(24))
        if (suren) {
            sure = Chronometer(this).apply { textSize = 16f; setTextColor(0xFFB9C9D8.toInt()); gravity = Gravity.CENTER; text = Bildirimler.metin("baglaniyor") }
            kok.addView(sure, boslukla(8))
        } else kok.addView(yazi(c.optString("alt"), 16f, 0xFFB9C9D8.toInt()), boslukla(8))
        c.optString("ekip").takeIf { it.isNotEmpty() }?.let { kok.addView(yazi(it, 14f, 0xFF8A9CB2.toInt()), boslukla(4)) }
        kok.addView(View(this), LinearLayout.LayoutParams(1, 0, 1f))
        if (suren) {
            kok.addView(yazi(Bildirimler.metin("gos_ac"), 15f, 0xFF7FE3D0.toInt(), true).apply {
                setPadding(dp(16), dp(12), dp(16), dp(12))
                setOnClickListener { kilidiAc { anaEkran(null, null) } }
            }, LinearLayout.LayoutParams(-2, -2).apply { bottomMargin = dp(28) })
            kok.addView(LinearLayout(this).apply {
                addView(dugme(R.drawable.mikrofon, GRI, Bildirimler.metin("mikrofon")) { Kopru.bildir("sustur") }.also { mik = resim(it) }, LinearLayout.LayoutParams(0, -2, 1f))
                addView(dugme(R.drawable.telefon_kapat, 0xFFC53A49.toInt(), Bildirimler.metin("bitir")) { bitir() }, LinearLayout.LayoutParams(0, -2, 1f))
                addView(dugme(R.drawable.hoparlor, GRI, Bildirimler.metin("hoparlor")) { Ses.degistir() }.also { hop = resim(it) }, LinearLayout.LayoutParams(0, -2, 1f))
            }, LinearLayout.LayoutParams(-1, -2))
            return kok
        }
        val cagri = c.getString("cagri")
        kok.addView(LinearLayout(this).apply {
            addView(dugme(R.drawable.telefon_kapat, 0xFFC53A49.toInt(), Bildirimler.metin("reddet")) { Bildirimler.yanitla(cagri, false) }, LinearLayout.LayoutParams(0, -2, 1f))
            if (c.optBoolean("goruntulu")) {
                addView(dugme(R.drawable.telefon, 0xFF1F8F58.toInt(), Bildirimler.metin("kamerasiz")) { cevapla(cagri, false) }, LinearLayout.LayoutParams(0, -2, 1f))
                addView(dugme(R.drawable.kamera, 0xFF1F8F58.toInt(), Bildirimler.metin("kamerayla")) { cevapla(cagri, true) }, LinearLayout.LayoutParams(0, -2, 1f))
            } else addView(dugme(R.drawable.telefon, 0xFF1F8F58.toInt(), Bildirimler.metin("cevapla")) { cevapla(cagri, null) }, LinearLayout.LayoutParams(0, -2, 1f))
        }, LinearLayout.LayoutParams(-1, -2))
        return kok
    }

    private fun resim(d: LinearLayout) = d.getChildAt(0) as ImageButton

    private fun boya(b: ImageButton?, secili: Boolean, simge: Int) {
        b?.setImageResource(simge)
        b?.imageTintList = ColorStateList.valueOf(if (secili) 0xFF0C121E.toInt() else Color.WHITE)
        (b?.background as? GradientDrawable)?.setColor(if (secili) Color.WHITE else GRI)
    }

    private fun yenile(h: Hizmet.Hal) {
        if (!suren) return
        if (h.gorusme && !basladi) {
            basladi = true
            sure?.base = SystemClock.elapsedRealtime()
            sure?.start()
        } else if (!h.gorusme && basladi) return finish()
        boya(mik, h.sessiz, if (h.sessiz) R.drawable.mikrofon_kapali else R.drawable.mikrofon)
        boya(hop, Ses.hoparlorde, R.drawable.hoparlor)
    }

    private fun boslukla(ust: Int) = LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(ust) }

    private fun dugme(simge: Int, renk: Int, ad: String, f: () -> Unit) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        addView(ImageButton(context).apply {
            setImageResource(simge)
            imageTintList = ColorStateList.valueOf(Color.WHITE)
            background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(renk) }
            contentDescription = ad
            setOnClickListener { f() }
        }, FrameLayout.LayoutParams(dp(72), dp(72)))
        addView(TextView(context).apply { text = ad; textSize = 14f; setTextColor(0xFFE8F6FA.toInt()); gravity = Gravity.CENTER; setPadding(0, dp(10), 0, 0) })
    }

    /** Sayfadaki `i18n.basHarf` ile aynı sonucu verir. */
    private fun basHarfler(ad: String): String {
        val k = ad.trim().split(Regex("\\s+")).map { p -> p.trimStart { !it.isLetterOrDigit() } }.filter { it.isNotEmpty() }
        val s = if (k.size > 1) "${k.first().take(1)}${k.last().take(1)}" else k.firstOrNull()?.take(2) ?: "?"
        return s.uppercase(Locale.forLanguageTag(Bildirimler.metin("dil")))
    }

    /** `kamera`: görüntülü aramada kameramız açılsın mı */
    private fun cevapla(cagri: String, kamera: Boolean?) {
        val k = getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
        // Görüşmeyi ana ekrandaki sayfa kurar; ekran yoksa, kamera açılacaksa ya da mikrofon izni sorulacaksa önce kilit açılmalı.
        if (!k.isKeyguardLocked || kamera == true || Kopru.ana == null || !Kopru.mikrofonVar()) return kilidiAc { anaEkran(cagri, kamera) }
        suren = true
        vazgecis = 0
        setContentView(ekran())
        Bildirimler.yanitla(cagri, true)
        Kopru.arayuz.postDelayed({ if (!basladi) finish() }, 20_000)
    }

    /** Görüşmeye arkadaki sayfa girer. Daha girmediyse istek boşa gider, görüşme (ve mikrofon) sonradan açılırdı. */
    private fun bitir() {
        if (basladi) Kopru.bildir("bitir") else vazgecis = SystemClock.elapsedRealtime() + 20_000
        finish()
    }

    private fun anaEkran(cagri: String?, kamera: Boolean?) {
        startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP).apply {
            cagri?.let { putExtra("cagri", it) }
            kamera?.let { putExtra("kamera", it) }
        })
        finish()
    }

    /** Sohbet ve kişiler ancak kilit açılınca görünür. */
    private fun kilidiAc(devam: () -> Unit) {
        val k = getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
        if (!k.isKeyguardLocked) return devam()
        k.requestDismissKeyguard(this, object : KeyguardManager.KeyguardDismissCallback() {
            override fun onDismissSucceeded() = devam()
        })
    }

    companion object {
        private var acik: CagriActivity? = null
        private const val GRI = 0xFF2A3A4E.toInt()

        /** Yanıtlanan görüşme başlamadan "Bitir" dendi: bu ana dek başlarsa hemen kapatılır */
        private var vazgecis = 0L

        /** Çalan çağrı bitti; yanıtlanıp süren görüşmenin ekranı kalır. */
        fun kapat() = Kopru.arayuzde { acik?.let { if (!it.suren) it.finish() } }

        /** Arayüz iş parçacığında: görüşme başladı, bitti, susturuldu ya da ses yolu değişti */
        fun hal(h: Hizmet.Hal) {
            if (h.gorusme) {
                if (SystemClock.elapsedRealtime() < vazgecis) Kopru.bildir("bitir")
                vazgecis = 0
            }
            acik?.yenile(h)
        }
    }
}
