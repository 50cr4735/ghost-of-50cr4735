package com.mokoko.app

import android.graphics.Bitmap
import android.graphics.SurfaceTexture
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLContext
import android.opengl.EGLDisplay
import android.opengl.EGLExt
import android.opengl.EGLSurface
import android.opengl.GLES11Ext
import android.opengl.GLES20
import android.view.Surface
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.min
import kotlin.math.roundToInt

/** Yakalanan ekranı ya da kamerayı (ekran kartındaki doku) kodlayıcıların yüzeylerine ve resme çizer. Tek iş parçacığından kullanılır. */
class Cizer {
    private val ekran: EGLDisplay = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY)
    private val ayar: EGLConfig
    private val baglam: EGLContext
    private val bos: EGLSurface
    private var simdiki: EGLSurface
    private var kapali = false
    private val program: Int
    private val konum: Int
    private val matrisYeri: Int
    private val doku: Int
    private val matris = FloatArray(16)

    /** Yakalanan görüntünün yazıldığı yer */
    val kaynak: SurfaceTexture

    init {
        check(EGL14.eglInitialize(ekran, IntArray(1), 0, IntArray(1), 0)) { "Ekran kartı açılamadı" }
        val secilen = arrayOfNulls<EGLConfig>(1)
        val n = IntArray(1)
        val istenen = intArrayOf(
            EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_ALPHA_SIZE, 8,
            EGL14.EGL_RENDERABLE_TYPE, EGL14.EGL_OPENGL_ES2_BIT, EGL14.EGL_SURFACE_TYPE, EGL14.EGL_WINDOW_BIT or EGL14.EGL_PBUFFER_BIT,
            EGLExt.EGL_RECORDABLE_ANDROID, 1, EGL14.EGL_NONE
        )
        check(EGL14.eglChooseConfig(ekran, istenen, 0, secilen, 0, 1, n, 0) && n[0] > 0) { "Ekran kartı kayda uygun değil" }
        ayar = secilen[0]!!
        baglam = EGL14.eglCreateContext(ekran, ayar, EGL14.EGL_NO_CONTEXT, intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, 2, EGL14.EGL_NONE), 0)
        bos = EGL14.eglCreatePbufferSurface(ekran, ayar, intArrayOf(EGL14.EGL_WIDTH, 1, EGL14.EGL_HEIGHT, 1, EGL14.EGL_NONE), 0)
        simdiki = bos
        check(EGL14.eglMakeCurrent(ekran, bos, bos, baglam)) { "Ekran kartı açılamadı" }
        program = GLES20.glCreateProgram()
        for ((tur, kod) in listOf(GLES20.GL_VERTEX_SHADER to KOSE, GLES20.GL_FRAGMENT_SHADER to NOKTA)) {
            val g = GLES20.glCreateShader(tur)
            GLES20.glShaderSource(g, kod)
            GLES20.glCompileShader(g)
            GLES20.glAttachShader(program, g)
        }
        GLES20.glLinkProgram(program)
        val oldu = IntArray(1)
        GLES20.glGetProgramiv(program, GLES20.GL_LINK_STATUS, oldu, 0)
        check(oldu[0] != 0) { "Ekran kartı programı kurulamadı" }
        konum = GLES20.glGetAttribLocation(program, "k")
        matrisYeri = GLES20.glGetUniformLocation(program, "m")
        val d = IntArray(1)
        GLES20.glGenTextures(1, d, 0)
        doku = d[0]
        GLES20.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, doku)
        for ((ad, v) in listOf(
            GLES20.GL_TEXTURE_MIN_FILTER to GLES20.GL_LINEAR, GLES20.GL_TEXTURE_MAG_FILTER to GLES20.GL_LINEAR,
            GLES20.GL_TEXTURE_WRAP_S to GLES20.GL_CLAMP_TO_EDGE, GLES20.GL_TEXTURE_WRAP_T to GLES20.GL_CLAMP_TO_EDGE
        )) GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, ad, v)
        kaynak = SurfaceTexture(doku)
    }

    /** Bekleyen `n` kareden en yenisine geçer. */
    fun yenile(n: Int) = repeat(n) { kaynak.updateTexImage() }

    fun yuzey(s: Surface): EGLSurface {
        val y = EGL14.eglCreateWindowSurface(ekran, ayar, s, intArrayOf(EGL14.EGL_NONE), 0)
        check(y != null && y != EGL14.EGL_NO_SURFACE) { "Kodlayıcının yüzeyi açılamadı" }
        return y
    }

    fun birak(y: EGLSurface) {
        if (simdiki == y && !kapali) gec(bos)
        EGL14.eglDestroySurface(ekran, y)
    }

    private fun gec(y: EGLSurface) {
        if (simdiki == y) return
        check(EGL14.eglMakeCurrent(ekran, y, y, baglam)) { "Kodlayıcının yüzeyi kapandı" }
        simdiki = y
        if (y != bos) EGL14.eglSwapInterval(ekran, 0)
    }

    /** `en`×`boy` kaynağı oranını bozmadan `hen`×`hboy` yüzeye çizer (artan yer siyah). `kose`: bkz. `donuk` */
    fun ciz(y: EGLSurface, hen: Int, hboy: Int, en: Int, boy: Int, zamanNs: Long, kose: ByteBuffer) {
        gec(y)
        GLES20.glBindFramebuffer(GLES20.GL_FRAMEBUFFER, 0)
        val k = min(hen.toDouble() / en, hboy.toDouble() / boy)
        // Yuvarlamadan doğan tek noktalık çizgi kenar sayılmaz
        val w = (en * k).roundToInt().let { if (hen - it <= 8) hen else it }
        val h = (boy * k).roundToInt().let { if (hboy - it <= 8) hboy else it }
        if (w != hen || h != hboy) {
            GLES20.glClearColor(0f, 0f, 0f, 1f)
            GLES20.glClear(GLES20.GL_COLOR_BUFFER_BIT)
        }
        GLES20.glViewport((hen - w) / 2, (hboy - h) / 2, w, h)
        dortgen(kose)
        EGLExt.eglPresentationTimeANDROID(ekran, y, zamanNs)
        check(EGL14.eglSwapBuffers(ekran, y)) { "Kodlayıcı kareyi almadı" }
    }

    private fun dortgen(koseler: ByteBuffer) {
        GLES20.glUseProgram(program)
        kaynak.getTransformMatrix(matris)
        GLES20.glUniformMatrix4fv(matrisYeri, 1, false, matris, 0)
        GLES20.glActiveTexture(GLES20.GL_TEXTURE0)
        GLES20.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, doku)
        GLES20.glEnableVertexAttribArray(konum)
        GLES20.glVertexAttribPointer(konum, 4, GLES20.GL_FLOAT, false, 16, koseler)
        GLES20.glDrawArrays(GLES20.GL_TRIANGLE_STRIP, 0, 4)
    }

    /** Son karenin `w`×`h` resmi */
    fun resim(w: Int, h: Int): Bitmap {
        gec(bos)
        val (t, f) = IntArray(1) to IntArray(1)
        GLES20.glGenTextures(1, t, 0)
        GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, t[0])
        GLES20.glTexImage2D(GLES20.GL_TEXTURE_2D, 0, GLES20.GL_RGBA, w, h, 0, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, null)
        GLES20.glGenFramebuffers(1, f, 0)
        GLES20.glBindFramebuffer(GLES20.GL_FRAMEBUFFER, f[0])
        GLES20.glFramebufferTexture2D(GLES20.GL_FRAMEBUFFER, GLES20.GL_COLOR_ATTACHMENT0, GLES20.GL_TEXTURE_2D, t[0], 0)
        try {
            GLES20.glViewport(0, 0, w, h)
            dortgen(TERS) // glReadPixels alttan okur
            val b = ByteBuffer.allocateDirect(w * h * 4).order(ByteOrder.nativeOrder())
            GLES20.glPixelStorei(GLES20.GL_PACK_ALIGNMENT, 1)
            GLES20.glReadPixels(0, 0, w, h, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, b)
            return Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).apply { copyPixelsFromBuffer(b) }
        } finally {
            GLES20.glBindFramebuffer(GLES20.GL_FRAMEBUFFER, 0)
            GLES20.glDeleteFramebuffers(1, f, 0)
            GLES20.glDeleteTextures(1, t, 0)
        }
    }

    fun kapat() {
        kapali = true
        kaynak.release()
        EGL14.eglMakeCurrent(ekran, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT)
        EGL14.eglDestroySurface(ekran, bos)
        EGL14.eglDestroyContext(ekran, baglam)
        EGL14.eglReleaseThread()
        // eglTerminate yok: ekran bağlantısı süreçte ortaktır (arayüz de kullanır)
    }

    companion object {
        private const val KOSE = "attribute vec4 k; uniform mat4 m; varying vec2 d; void main() { gl_Position = vec4(k.xy, 0.0, 1.0); d = (m * vec4(k.zw, 0.0, 1.0)).xy; }"
        private const val NOKTA = "#extension GL_OES_EGL_image_external : require\nprecision mediump float; varying highp vec2 d; uniform samplerExternalOES r; void main() { gl_FragColor = vec4(texture2D(r, d).rgb, 1.0); }"

        /** Dört köşenin yeri ve dokudaki karşılığı */
        private fun koseler(y: Float = 1f, doku: (Float, Float) -> Pair<Float, Float> = ::Pair): ByteBuffer = ByteBuffer.allocateDirect(64).order(ByteOrder.nativeOrder()).apply {
            for ((u, v) in listOf(0f to 0f, 1f to 0f, 0f to 1f, 1f to 1f)) {
                val (s, t) = doku(u, v)
                listOf(u * 2 - 1, (v * 2 - 1) * y, s, t).forEach(::putFloat)
            }
            flip()
        }
        val DUZ = koseler()
        private val TERS = koseler(-1f)

        /**
         * Kameranın köşeleri. Android kareyi telefon dik tutuluyormuş gibi, ön kamerada ayna görüntüsü olarak verir:
         * ekran `derece` dönmüşse görüntü ters yöne döndürülür, ayna düzeltilir.
         */
        fun donuk(derece: Int, ayna: Boolean) = koseler { u, v ->
            val x = if (ayna) 1 - u else u
            when (derece) {
                90 -> v to 1 - x
                180 -> 1 - x to 1 - v
                270 -> 1 - v to x
                else -> x to v
            }
        }
    }
}
