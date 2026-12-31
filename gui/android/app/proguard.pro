# Kaynak açık: adlar gizlenmez, virüs tarayıcıları da uygulamanın ne yaptığını görebilir.
-dontobfuscate
# Rust, Kopru'yu adıyla bulur ve çağırır.
-keep class com.mokoko.app.Kopru {
  native <methods>;
  public static java.lang.String cagir(java.lang.String, java.lang.String);
  public static void uyanik(long);
  public static int goruntuKare(java.nio.ByteBuffer, int, boolean, long, int, int, int);
}
# Tauri pencereleri ekran sınıfının adıyla açar.
-keep class com.mokoko.app.IzleActivity
-keep class com.mokoko.app.KameraActivity
-dontwarn java.beans.**
-dontwarn org.w3c.dom.bootstrap.**
