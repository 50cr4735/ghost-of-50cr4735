package com.mokoko.app

import android.os.Bundle
import android.view.View
import android.view.WindowManager
import android.webkit.WebView
import org.json.JSONObject

/**
 * Görüntülü görüşme: ekran kararmaz, telefon yan çevrilebilir. Başka uygulamaya geçilince ya da ekran kilitlenince kamera
 * kapanır, dönünce yeniden açılır (gui/src/kamera.rs, `gorunur`); ses hep sürer.
 */
class KameraActivity : IzinliActivity() {
    private var sayfa: WebView? = null
    /** Kapanmasını biz istedik */
    private var istendi = false

    override fun onCreate(savedInstanceState: Bundle?) {
        YenidenActivity.yetim(this)
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) return super.finish() // Android ekranı kendi başına yeniden kurdu: penceresi yok
        Kopru.kamera = this
        Kopru.kameraGidiyor = false
        Ses.goruntulu()
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        kenarBoslugu(findViewById(android.R.id.content))
    }

    override fun onWebViewCreate(webView: WebView) {
        super.onWebViewCreate(webView)
        sayfa = webView
        webView.settings.setSupportZoom(false)
        webView.overScrollMode = View.OVER_SCROLL_NEVER
    }

    override fun onStart() {
        super.onStart()
        Kopru.bildir("kamera_gorunur", JSONObject().put("acik", true))
    }

    override fun onStop() {
        super.onStop()
        if (!isChangingConfigurations) Kopru.bildir("kamera_gorunur", JSONObject().put("acik", false))
    }

    override fun finish() {
        istendi = true
        gidiyor()
        super.finish()
    }

    private fun gidiyor() {
        if (Kopru.kamera === this) Kopru.kameraGidiyor = true
    }

    override fun onDestroy() {
        gidiyor()
        if (Kopru.kamera === this) Kopru.kamera = null
        super.onDestroy()
        sayfa?.let(::sayfayiYokEt)
        sayfa = null
        if (isFinishing && !istendi) Kopru.ana?.goruntuSilindi()
    }
}
