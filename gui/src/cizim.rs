//! Linux: pencerelerin nasıl çizileceği. WebKitGTK pencereyi OpenGL ile birleştirir; yanıp sönen imleçte bile bütün
//! pencere yeniden çizilir, sürücüler sayfa başına 100-400 MB bellek tutar. Ekran kartı olmayan bilgisayarda (sanal
//! makine) bu iş işlemciye biner. Uygulamanın pencereleri bu yüzden Windows'taki gibi ekran kartı olmadan çizilir
//! (ölçüldü, boştaki giriş ekranı: bir çekirdeğin %56'sı yerine %4,5'i, 406 MB yerine 124 MB). İzleme penceresinin
//! görüntüsünü sayfa değil `sahne` çizer.
//!
//! Ayar, pencere oluşurken verilir: sonradan değiştirilince WebKitGTK'nın sayfa süreci çöküyor. Tauri o anda ayar
//! nesnesine erişim vermediğinden nesnenin kurucusu değiştirilir.

use std::sync::OnceLock;
use webkit2gtk::ffi;
use webkit2gtk::glib::gobject_ffi::{g_type_class_ref, GObject, GObjectClass};

static KURUCU: OnceLock<unsafe extern "C" fn(*mut GObject)> = OnceLock::new();

/// Yeni pencereler ekran kartı olmadan çizilir. İlk pencereden önce, bir kez çağrılır.
pub fn kur() {
    unsafe extern "C" fn olustu(ayar: *mut GObject) {
        if let Some(f) = KURUCU.get() {
            f(ayar);
        }
        ffi::webkit_settings_set_hardware_acceleration_policy(ayar.cast(), ffi::WEBKIT_HARDWARE_ACCELERATION_POLICY_NEVER);
    }
    unsafe {
        let sinif = g_type_class_ref(ffi::webkit_settings_get_type()) as *mut GObjectClass;
        if let Some(f) = (*sinif).constructed.replace(olustu) {
            let _ = KURUCU.set(f);
        }
    }
}

