package com.mokoko.app

import android.content.Intent
import android.content.pm.ApplicationInfo
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import org.json.JSONObject

/** Sayfa, sistem çubuklarının ve klavyenin altında kalmasın. */
fun kenarBoslugu(v: View) {
    ViewCompat.setOnApplyWindowInsetsListener(v) { k, i ->
        val b = i.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime())
        k.setPadding(b.left, b.top, b.right, b.bottom)
        WindowInsetsCompat.CONSUMED
    }
}

/** wry kapanan ekranın sayfasını yok etmez: arka plan hizmeti yaşadıkça tarayıcı süreciyle birlikte bellekte kalırdı. */
fun sayfayiYokEt(s: WebView) {
    (s.parent as? ViewGroup)?.removeView(s)
    s.destroy()
}

/** Android'in izin sorusunu açabilen ekran */
abstract class IzinliActivity : TauriActivity() {
    private lateinit var izinler: ActivityResultLauncher<String>

    override fun onCreate(savedInstanceState: Bundle?) {
        izinler = registerForActivityResult(ActivityResultContracts.RequestPermission()) { v -> bekleyen.also { bekleyen = null }?.invoke(v) }
        super.onCreate(savedInstanceState)
    }

    fun izinIste(izin: String, son: (Boolean?) -> Unit) {
        bekleyen?.invoke(null)
        bekleyen = son
        izinler.launch(izin)
    }

    private companion object {
        // Ekran, soru açıkken yeniden kurulursa yanıt yine bekleyene ulaşsın
        var bekleyen: ((Boolean?) -> Unit)? = null
    }
}

class MainActivity : IzinliActivity() {
    private lateinit var secici: ActivityResultLauncher<Intent>
    private var sayfa: WebView? = null
    private var onde = false
    /** Bu dönüş yalnızca uygulamaya dönmek için (simge, görüşme bildirimi), bir mesaja ya da çağrıya değil */
    private var sade = false
    private var donecek = false

    override fun onCreate(savedInstanceState: Bundle?) {
        if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) WebView.setWebContentsDebuggingEnabled(true)
        Kopru.hazirla(this)
        Kopru.ekranAcildi = true
        Kopru.cagriyla(intent.hasExtra("cagri"))
        niyet(intent) // yanıt, sayfanın yüklenmesini beklemeden gitsin
        secici = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
            bekleyenSonuc.also { bekleyenSonuc = null }?.invoke(if (r.resultCode == RESULT_OK) r.data else null)
        }
        super.onCreate(savedInstanceState)
        Kopru.ana = this
        kenarBoslugu(findViewById(android.R.id.content))
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() = geri()
        })
    }

    override fun onWebViewCreate(webView: WebView) {
        super.onWebViewCreate(webView)
        sayfa = webView
        webView.overScrollMode = View.OVER_SCROLL_NEVER
        webView.isVerticalScrollBarEnabled = false
        // Telefon, GOS kimliği kutularında kayıtlı e-posta adreslerini öneriyordu
        webView.importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS
    }

    /** Geri: önce sayfa (açık pencere, alt ekran); sayfanın yapacağı bir şey yoksa uygulama arkaya geçer. */
    private fun geri() {
        val s = sayfa ?: return arkaya()
        s.evaluateJavascript("!!(window.GOS_GERI&&window.GOS_GERI())") { if (it != "true") arkaya() }
    }

    private fun arkaya() {
        moveTaskToBack(true)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        sade = intent.extras?.isEmpty != false
        niyet(intent)
    }

    /** Uygulamaya simgesinden dönünce Android, bu ekranın üstündeki görüşme ekranını kapatır (`singleTask`): yeniden açılır. */
    fun goruntuSilindi() {
        donecek = true
        goruntuyeDon()
    }

    private fun goruntuyeDon() {
        if (!donecek || !onde) return
        donecek = false
        if (sade) Kopru.bildir("kamera_don", JSONObject())
    }

    override fun onResume() {
        super.onResume()
        onde = true
        goruntuyeDon()
    }

    override fun onPause() {
        super.onPause()
        onde = false
        sade = false
    }

    private fun niyet(i: Intent) {
        i.getStringExtra("yazisma")?.let {
            i.removeExtra("yazisma")
            Kopru.bildir("yazisma_ac", JSONObject().put("yazisma", it))
        }
        val c = i.getStringExtra("cagri") ?: return
        i.removeExtra("cagri")
        Bildirimler.yanitla(c, true, if (i.hasExtra("kamera")) i.getBooleanExtra("kamera", false) else null)
    }

    override fun onStart() {
        super.onStart()
        Hizmet.ekranAcildi()
        Kopru.bildir("gorunur", JSONObject().put("acik", true))
    }

    override fun onStop() {
        super.onStop()
        // Yerine yenisi açıldıysa görünen odur
        if (!isChangingConfigurations && Kopru.ana === this) Kopru.bildir("gorunur", JSONObject().put("acik", false))
    }

    override fun onDestroy() {
        if (Kopru.ana === this) Kopru.ana = null
        super.onDestroy()
        sayfa?.let(::sayfayiYokEt)
        sayfa = null
    }

    fun sonucIcin(i: Intent, son: (Intent?) -> Unit) {
        bekleyenSonuc?.invoke(null)
        bekleyenSonuc = son
        secici.launch(i)
    }

    private companion object {
        // Ekran, seçici açıkken yeniden kurulursa yanıt yine bekleyene ulaşsın
        var bekleyenSonuc: ((Intent?) -> Unit)? = null
    }
}
