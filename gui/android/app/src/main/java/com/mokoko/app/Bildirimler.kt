package com.mokoko.app

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.Ringtone
import android.media.RingtoneManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.Person
import org.json.JSONObject

/** Bildirimler. Yazılar Rust'tan, uygulamanın seçili dilinde gelir. */
@SuppressLint("MissingPermission") // izin yoksa Android bildirimi göstermez, hata vermez
object Bildirimler {
    const val HIZMET = 1
    private const val CAGRI = 2
    private const val CEVAPSIZ = 3
    private const val EKRAN = 4

    private const val K_ARKA = "arka"
    /** 2.4.0'da "gorusme"ydi; Android kurulu kanalın önemini değiştirtmediğinden adı değişti. */
    private const val K_GORUSME = "suren"
    private const val K_CAGRI = "cagri"
    private const val K_CAGRI_SESSIZ = "cagri-sessiz"
    private const val K_MESAJ = "mesaj"
    private const val K_ANLIK = "anlik"

    /** Telefonun zil sesi: sessiz moda ve zil düzeyine uyar */
    private val ZIL: AudioAttributes = AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_NOTIFICATION_RINGTONE).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()

    private var m = JSONObject()
    /** Şu an çalan çağrı */
    @Volatile var calan: JSONObject? = null
        private set

    /** Bildirim gösterilemezken çalan zil (arayüz iş parçacığında) */
    private var zil: Ringtone? = null

    private val yon get() = NotificationManagerCompat.from(Kopru.uyg)
    fun metin(ad: String): String = m.optString(ad, ad)

    /** Gelen çağrı bildirimi gösterilebiliyor mu? Gösterilemiyorsa çağrı ancak GOS ekrandayken, sayfada görünür. */
    fun acik(): Boolean {
        val n = Kopru.uyg.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        return yon.areNotificationsEnabled() && n.getNotificationChannel(K_CAGRI)?.importance != NotificationManager.IMPORTANCE_NONE
    }

    private fun zilCal(ac: Boolean) = Kopru.arayuzde {
        zil?.stop()
        zil = if (!ac) null else RingtoneManager.getRingtone(Kopru.uyg, RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE))?.apply {
            audioAttributes = ZIL
            isLooping = true
            play()
        }
    }

    /** Dil değişince de çağrılır: kanal adları ve açık hizmet bildirimi yenilenir. */
    fun metinler(v: JSONObject) {
        m = v
        val n = Kopru.uyg.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        fun kanal(id: String, onem: Int, ad: String = id, f: NotificationChannel.() -> Unit = {}) =
            n.createNotificationChannel(NotificationChannel(id, metin("k_$ad"), onem).apply(f))
        kanal(K_ARKA, NotificationManager.IMPORTANCE_MIN) { setShowBadge(false) }
        n.deleteNotificationChannel("gorusme")
        // Sessiz ama "Sessiz" bölümünde değil: düğmeleri (ekran görüntüsü, durdur) panelde hemen görünsün
        kanal(K_GORUSME, NotificationManager.IMPORTANCE_DEFAULT, "gorusme") {
            setShowBadge(false)
            setSound(null, null)
        }
        kanal(K_MESAJ, NotificationManager.IMPORTANCE_HIGH)
        val titresim = longArrayOf(0, 900, 900, 900, 900)
        kanal(K_CAGRI, NotificationManager.IMPORTANCE_HIGH) {
            setSound(RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE), ZIL)
            enableVibration(true)
            vibrationPattern = titresim
        }
        kanal(K_ANLIK, NotificationManager.IMPORTANCE_HIGH) { setSound(null, null) }
        kanal(K_CAGRI_SESSIZ, NotificationManager.IMPORTANCE_HIGH) { setSound(null, null) }
        Hizmet.tazele()
    }

    /** Uygulamayı açar. Ek bilgisi olmayan niyet, açık görüntülü görüşmeye de döndürür (MainActivity `sade`). */
    private fun ekran(no: Int, f: Intent.() -> Unit = {}): PendingIntent = PendingIntent.getActivity(
        Kopru.uyg, no,
        Intent(Kopru.uyg, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP).apply(f),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )

    private val ana: Intent.() -> Unit = { putExtra("ana", true) }

    private fun is_(no: Int, ad: String, cagri: String? = null, anlik: Int = 0): PendingIntent = PendingIntent.getBroadcast(
        Kopru.uyg, no, Intent(Kopru.uyg, Alici::class.java).setAction(ad).putExtra("cagri", cagri).putExtra("no", anlik),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )

    /** Android 15, bildirimde rakamlı bir ad ("ali1995") ya da GOS numarası görünce onu tek kullanımlık kod sanıyor ve ekran kaydında,
     *  görüntüsünde ve paylaşımında GOS'un pencerelerini karartıyor. Rakamların iki yanına görünmez ayraç konur. */
    private fun ad(s: String) = if (Build.VERSION.SDK_INT >= 35) s.replace(Regex("[0-9]"), "\u2060$0\u2060") else s

    private fun kur(kanal: String) = NotificationCompat.Builder(Kopru.uyg, kanal)
        .setSmallIcon(R.drawable.bildirim).setColor(0xFF2DD4BF.toInt())

    /** Arka plan hizmetinin kalıcı bildirimi */
    fun hizmet(h: Hizmet.Hal): Notification = if (h.gorusme) {
        kur(K_GORUSME).setContentTitle(ad(h.baslik).ifEmpty { metin("gorusme") }).setContentText(metin(if (h.sessiz) "mikrofon_kapali" else "gorusme_suruyor"))
            .setContentIntent(ekran(10)).setOngoing(true).setCategory(NotificationCompat.CATEGORY_CALL).setOnlyAlertOnce(true)
            .setGroup("gorusme") // ayrı gruplar: yoksa Android ikisini tek satıra kapatıyor
            .setUsesChronometer(true).setWhen(h.bas).setShowWhen(true)
            .addAction(0, metin(if (h.sessiz) "mikrofonu_ac" else "mikrofonu_kapat"), is_(11, "sustur"))
            .addAction(0, metin("bitir"), is_(12, "bitir"))
            .addAction(0, metin("goruntu_al"), PendingIntent.getActivity(
                Kopru.uyg, 14, Intent(Kopru.uyg, YakalaActivity::class.java).setAction(YakalaActivity.GORUNTU).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_ANIMATION),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            ))
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE).build()
    } else {
        kur(K_ARKA).setContentTitle(metin("bagli")).setContentText(metin("bagli_alt"))
            .setContentIntent(ekran(10)).setOngoing(true).setShowWhen(false).setPriority(NotificationCompat.PRIORITY_MIN)
            .addAction(0, metin("cik"), is_(13, "cik")).build()
    }

    /** Ekran paylaşılırken ya da kaydedilirken duran bildirim: başka uygulamadayken buradan bitirilir. `kayit`: başladığı an (yoksa 0) */
    fun ekran(yayin: Boolean, kayit: Long) {
        if (!yayin && kayit == 0L) return yon.cancel(EKRAN)
        val b = kur(K_GORUSME).setContentTitle(metin(if (!yayin) "ekran_kayit" else if (kayit == 0L) "ekran_yayin" else "ekran_ikisi"))
            .setContentIntent(ekran(10)).setOngoing(true).setOnlyAlertOnce(true).setGroup("ekran")
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC) // Android 15, ekran paylaşılırken ötekilerin içeriğini ve düğmelerini gizler
        if (yayin) b.addAction(0, metin("yayini_durdur"), is_(15, "yayin_dur"))
        if (kayit != 0L) b.addAction(0, metin("kaydi_bitir"), is_(16, "kayit_dur")).setUsesChronometer(true).setWhen(kayit).setShowWhen(true)
        yon.notify(EKRAN, b.build())
    }

    /** Alınan görüntü ya da biten kayıt, GOS ekranda değilken: hemen gönderilebilsin */
    fun anlik(v: JSONObject) {
        val no = v.getInt("no")
        yon.notify(K_ANLIK, no, kur(K_ANLIK).setContentTitle(v.getString("baslik")).setContentText(v.getString("metin"))
            .setContentIntent(ekran(25, ana)).setAutoCancel(true).setPriority(NotificationCompat.PRIORITY_HIGH).setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .addAction(0, metin("anlik_gonder"), is_(1000 + 2 * no, "anlik_gonder", null, no))
            .addAction(0, metin("sil"), is_(1001 + 2 * no, "anlik_sil", null, no)).build())
    }

    fun anlikSil(no: Int) = yon.cancel(K_ANLIK, no)

    /** Gelen çağrı: çalan bildirim; ekran kilitliyse tam ekran açılır. */
    fun cagri(v: JSONObject) {
        calan = v
        yon.cancel(CEVAPSIZ)
        val c = v.getString("cagri")
        val tam = PendingIntent.getActivity(
            Kopru.uyg, 20, Intent(Kopru.uyg, CagriActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_USER_ACTION),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val kisi = Person.Builder().setName(ad(v.getString("ad")).ifEmpty { "?" }).setImportant(true).build()
        val goruntulu = v.optBoolean("goruntulu")
        val b = kur(if (v.optBoolean("sesli", true)) K_CAGRI else K_CAGRI_SESSIZ)
            .setContentText(v.optString("alt")).setCategory(NotificationCompat.CATEGORY_CALL).setPriority(NotificationCompat.PRIORITY_MAX)
            .setOngoing(true).setAutoCancel(false).setContentIntent(tam).setFullScreenIntent(tam, true)
            .setStyle(NotificationCompat.CallStyle.forIncomingCall(kisi, is_(21, "reddet", c), ekran(22) {
                putExtra("cagri", c)
                if (goruntulu) putExtra("kamera", true) else removeExtra("kamera")
            }).setIsVideo(goruntulu))
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
        if (goruntulu) b.addAction(R.drawable.telefon, metin("sesli"), ekran(26) { putExtra("cagri", c); putExtra("kamera", false) })
        val n = b.build()
        n.flags = n.flags or Notification.FLAG_INSISTENT // açılana kadar çalar
        yon.notify(CAGRI, n)
        if (v.optBoolean("ekranda") && v.optBoolean("sesli", true) && !acik()) zilCal(true)
    }

    fun cagriBitti(v: JSONObject) {
        calan = null
        zilCal(false)
        yon.cancel(CAGRI)
        CagriActivity.kapat()
        if (v.optBoolean("cevapsiz")) {
            yon.notify(CEVAPSIZ, kur(K_MESAJ).setContentTitle(ad(v.optString("ad"))).setContentText(metin("cevapsiz"))
                .setCategory(NotificationCompat.CATEGORY_MISSED_CALL).setContentIntent(ekran(23, ana)).setAutoCancel(true).build())
        }
    }

    /** Kullanıcı çağrıyı yanıtladı: gerisi Rust'ta. `kamera`: görüntülü aramada kameramız açılsın mı (null: yalnızca ses) */
    fun yanitla(cagri: String, ac: Boolean, kamera: Boolean? = null) {
        calan = null
        zilCal(false)
        yon.cancel(CAGRI)
        CagriActivity.kapat()
        Kopru.bildir("cagri", JSONObject().put("cagri", cagri).put("ac", ac).put("kamera", kamera))
    }

    /** Mesaj bildirimi. `yazisma` verilmişse dokununca o yazışma açılır. */
    fun goster(v: JSONObject) {
        val no = v.getInt("no")
        val y = v.optString("yazisma")
        val ac = if (y.isEmpty()) ekran(24, ana) else ekran(no) { putExtra("yazisma", y) }
        yon.notify(no, kur(K_MESAJ).setContentTitle(ad(v.getString("baslik"))).setContentText(ad(v.getString("metin")))
            .setCategory(NotificationCompat.CATEGORY_MESSAGE).setContentIntent(ac).setAutoCancel(true).setSilent(v.optBoolean("sessiz")).build())
    }

    fun sil(no: Int) {
        yon.cancel(no)
        if (no == 0) yon.cancel(CEVAPSIZ)
    }

    fun hepsiniSil() = yon.cancelAll()
}

/** Telefon açıldı (kilidi ilk kez çözüldü) ya da GOS güncellendi: ekran açılmadan çağrı beklemeye başlanır. */
class Acilis : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        val acilis = i.action == Intent.ACTION_BOOT_COMPLETED
        if (!acilis && i.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        val bekle = goAsync() // bitene kadar Android süreci yaşatır ve hizmeti başlatmaya izin verir
        Kopru.ekransizBasla(c, acilis) { bekle.finish() }
    }
}

/** Bildirimlerdeki düğmeler */
class Alici : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        when (i.action) {
            "reddet" -> i.getStringExtra("cagri")?.let { Bildirimler.yanitla(it, false) }
            "sustur", "bitir", "cik", "yayin_dur", "kayit_dur" -> Kopru.bildir(i.action!!)
            "anlik_gonder", "anlik_sil" -> Kopru.bildir(i.action!!, JSONObject().put("no", i.getIntExtra("no", -1)))
        }
    }
}
