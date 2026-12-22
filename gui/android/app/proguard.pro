# Rust, Kopru'yu adıyla bulur ve çağırır.
-keep class com.mokoko.app.Kopru {
  native <methods>;
  public static java.lang.String cagir(java.lang.String, java.lang.String);
}
# Tauri pencereleri ekran sınıfının adıyla açar.
-keep class com.mokoko.app.IzleActivity
-dontwarn java.beans.**
-dontwarn org.w3c.dom.bootstrap.**
