package com.mokoko.app

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Build
import android.os.PowerManager
import android.os.SystemClock
import org.json.JSONObject

/**
 * Görüşmenin sesi nereden çıkar: kulaklık (kablolu, Bluetooth) takılıysa ona, değilse hoparlöre ya da (kullanıcı
 * seçerse) kulağa tutulan küçük hoparlöre. Kulaktayken yüze yaklaşınca ekran kapanır.
 */
object Ses {
    private val yon get() = Kopru.uyg.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    @Volatile private var gorusmede = false
    /** İstenen ses aygıtının numarası (Android 12+) */
    @Volatile private var aygit: Int? = null
    private var hoparlor = true
    private var odak: AudioFocusRequest? = null
    private var yakin: PowerManager.WakeLock? = null

    private val KABLOLU = setOf(AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_USB_HEADSET)
    private val BLUETOOTH = setOf(AudioDeviceInfo.TYPE_BLUETOOTH_SCO, AudioDeviceInfo.TYPE_BLE_HEADSET, AudioDeviceInfo.TYPE_HEARING_AID)

    private val izleyen = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(d: Array<out AudioDeviceInfo>) = uygula()
        override fun onAudioDevicesRemoved(d: Array<out AudioDeviceInfo>) = uygula()
    }

    /** Arayüz iş parçacığında */
    fun gorusme(acik: Boolean) {
        if (acik == gorusmede) return
        gorusmede = acik
        val a = yon
        if (acik) {
            hoparlor = true
            odak = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT).setAudioAttributes(
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()
            ).setOnAudioFocusChangeListener { }.build().also { a.requestAudioFocus(it) }
            a.mode = AudioManager.MODE_IN_COMMUNICATION
            a.registerAudioDeviceCallback(izleyen, Kopru.arayuz)
            uygula()
        } else {
            a.unregisterAudioDeviceCallback(izleyen)
            yakinlik(false)
            if (Build.VERSION.SDK_INT >= 31) a.clearCommunicationDevice()
            else {
                @Suppress("DEPRECATION")
                a.isSpeakerphoneOn = false
                @Suppress("DEPRECATION")
                a.stopBluetoothSco()
            }
            a.mode = AudioManager.MODE_NORMAL
            odak?.let { a.abandonAudioFocusRequest(it) }
            odak = null
        }
    }

    /**
     * Android ses yolunu sonradan, kendi iş parçacığında değiştirir; o sırada açık olan akış kopar ya da çatırdar. Yol
     * yerine oturana dek bekler (Bluetooth geç bağlanır: çok uzatılmaz). Arayüz iş parçacığından çağrılmaz.
     */
    fun otursun(gorusme: Boolean) {
        val a = yon
        val son = SystemClock.uptimeMillis() + 700
        fun oturdu() = gorusmede == gorusme && if (!gorusme) a.mode != AudioManager.MODE_IN_COMMUNICATION
            else a.mode == AudioManager.MODE_IN_COMMUNICATION && (Build.VERSION.SDK_INT < 31 || aygit == null || a.communicationDevice?.id == aygit)
        while (!oturdu() && SystemClock.uptimeMillis() < son) Thread.sleep(15)
        Thread.sleep(80)
    }

    /** Ses şu an hoparlörden mi çıkıyor */
    var hoparlorde = true
        private set

    fun degistir() = hoparlor(!hoparlorde)

    fun hoparlor(acik: Boolean) = Kopru.arayuzde {
        hoparlor = acik
        uygula()
    }

    /** Görüntülü görüşme ekranı açıldı, telefona bakılıyor: ses kulaktaysa hoparlöre geçer, yakınlıktan ekran kapanmaz. */
    fun goruntulu() {
        if (!hoparlor) hoparlor(true)
    }

    private fun uygula() {
        if (!gorusmede) return
        val a = yon
        val yol: String
        if (Build.VERSION.SDK_INT >= 31) {
            val d = a.availableCommunicationDevices
            val s = d.find { it.type in BLUETOOTH } ?: d.find { it.type in KABLOLU }
                ?: d.find { it.type == if (hoparlor) AudioDeviceInfo.TYPE_BUILTIN_SPEAKER else AudioDeviceInfo.TYPE_BUILTIN_EARPIECE }
                ?: d.find { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }
            aygit = s?.id
            if (s != null && a.communicationDevice?.id != s.id) a.setCommunicationDevice(s)
            yol = ad(s?.type)
        } else {
            val d = a.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
            val s = (d.find { it.type in BLUETOOTH } ?: d.find { it.type in KABLOLU })?.type
            @Suppress("DEPRECATION")
            if (s in BLUETOOTH) { a.startBluetoothSco(); a.isBluetoothScoOn = true } else a.stopBluetoothSco()
            @Suppress("DEPRECATION")
            a.isSpeakerphoneOn = s == null && hoparlor
            yol = if (s != null) ad(s) else if (hoparlor) "hoparlor" else "kulak"
        }
        yakinlik(yol == "kulak")
        hoparlorde = yol == "hoparlor"
        CagriActivity.hal(Hizmet.hal)
        Kopru.bildir("ses_yolu", JSONObject().put("yol", yol))
    }

    private fun ad(tur: Int?) = when (tur) {
        in BLUETOOTH -> "bluetooth"
        in KABLOLU -> "kulaklik"
        AudioDeviceInfo.TYPE_BUILTIN_EARPIECE -> "kulak"
        else -> "hoparlor"
    }

    @SuppressLint("WakelockTimeout") // görüşme bitince bırakılır
    private fun yakinlik(acik: Boolean) {
        if (!acik) {
            yakin?.release()
            yakin = null
        } else if (yakin == null) {
            val p = Kopru.uyg.getSystemService(Context.POWER_SERVICE) as PowerManager
            if (!p.isWakeLockLevelSupported(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK)) return
            yakin = p.newWakeLock(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK, "gos:kulak").apply {
                setReferenceCounted(false)
                acquire()
            }
        }
    }
}
