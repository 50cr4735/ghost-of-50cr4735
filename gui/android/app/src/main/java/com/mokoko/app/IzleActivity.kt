package com.mokoko.app

import android.os.Bundle
import android.view.MotionEvent
import android.view.WindowManager
import android.webkit.WebView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

/** Paylaşılan bir ekranı izleme: tam ekran, telefon yan çevrilebilir, görüntü (Goruntu.kt) iki parmakla yakınlaştırılır. */
class IzleActivity : TauriActivity() {
    private var sayfa: WebView? = null
    @Volatile var goruntu: Goruntu? = null
        private set
    /** Süren dokunuş görüntüye ait, sayfaya gitmiyor */
    private var bizim = false

    override fun onCreate(savedInstanceState: Bundle?) {
        YenidenActivity.yetim(this)
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) return super.finish() // Android ekranı kendi başına yeniden kurdu: penceresi yok
        Kopru.izle = this
        Kopru.izleGidiyor = false
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            hide(WindowInsetsCompat.Type.systemBars())
        }
    }

    override fun onWebViewCreate(webView: WebView) {
        super.onWebViewCreate(webView)
        sayfa = webView
        webView.settings.setSupportZoom(false)
        // Sayfayı ekrana wry bundan sonra koyar.
        webView.post { if (!isDestroyed) goruntu = Goruntu(this, webView) }
    }

    override fun dispatchTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_DOWN) bizim = false
        if (goruntu?.dokun(e) == true && !bizim) {
            bizim = true
            val i = MotionEvent.obtain(e).apply { action = MotionEvent.ACTION_CANCEL }
            super.dispatchTouchEvent(i)
            i.recycle()
        }
        return bizim || super.dispatchTouchEvent(e)
    }

    override fun finish() {
        gidiyor()
        super.finish()
    }

    private fun gidiyor() {
        if (Kopru.izle === this) Kopru.izleGidiyor = true
    }

    override fun onDestroy() {
        gidiyor()
        if (Kopru.izle === this) Kopru.izle = null
        goruntu?.kapat()
        super.onDestroy()
        sayfa?.let(::sayfayiYokEt)
        sayfa = null
    }
}
