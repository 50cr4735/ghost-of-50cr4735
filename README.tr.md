# Ghost of 50cr4735 — Rust ile P2P sesli görüşme

[English](README.md) | **Türkçe** | [Deutsch](README.de.md) | [Русский](README.ru.md) | [中文](README.zh.md)

<div align="center">

<img src="docs/img/banner-tr.webp" alt="GOS: verilerin sende kalsın. Reklam yok, ücret yok, hesap yok." width="100%">

### [⬇ GOS.exe'yi indir](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe)
Windows 10/11 ([kurulum](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe)) · Linux ([AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage)) · [Android](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk) · ücretsiz ve açık kaynak (MIT)

<table><tr>
<td valign="top" width="33%"><h3 align="center">VERİLERİN SENDE KALSIN</h3><p align="center">Hesap yok, kendi sunucumuz yok. Ses, yazışma ve dosyalar uçtan uca şifreli olarak doğrudan bilgisayardan bilgisayara gider.</p></td>
<td valign="top" width="33%"><h3 align="center">REKLAM YOK · ÜCRET YOK</h3><p align="center">Reklam yok, abonelik yok, takip yok. GOS açık kaynaktır ve sponsorlarıyla yaşar.</p></td>
<td valign="top" width="33%"><h3 align="center">GHOST MODU</h3><p align="center">Gizlilik her şeyden önemliyse her şey Tor'dan geçer: IP adresini kimse göremez, konuştuğun kişiler bile.</p></td>
</tr></table>

<table><tr>
<td align="center" width="25%"><img src="docs/img/tr/oda.webp" width="190" alt="Odalar"><br><b>Odalar</b><br><sub>8 kişiye kadar</sub></td>
<td align="center" width="25%"><img src="docs/img/tr/dogrudan.webp" width="190" alt="Doğrudan arama"><br><b>Doğrudan arama</b><br><sub>GOS kimliğiyle</sub></td>
<td align="center" width="25%"><img src="docs/img/tr/mod.webp" width="190" alt="Normal ya da Ghost"><br><b>Normal ya da Ghost</b><br><sub>Ghost, Tor üzerinden</sub></td>
<td align="center" width="25%"><img src="docs/img/tr/parsomen.webp" width="190" alt="Sponsorlar"><br><b>Sponsorlar</b><br><sub>reklam yerine</sub></td>
</tr></table>

</div>

## İndir

**[⬇ GOS.exe'yi indir](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe)** (Windows 10/11, 64 bit) ·
[tüm sürümler](https://github.com/50cr4735/ghost-of-50cr4735/releases)

Kurulum ya da derleme gerekmez: exe'yi indir, çift tıkla, bu kadar. Tek bir dosyadır; gereken her şey içindedir,
WebView2 de Windows 10/11 ile zaten gelir. Yerleşik güncellemenin dosyayı değiştirebilmesi için Program Files yerine
kendi klasörlerinden birine koy (ör. `Belgeler\GOS`).

**Normal kurulum mu istersin?** [GOS-Setup.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe) aynı uygulamayı Windows hesabına kurar (`%LOCALAPPDATA%\Programs\GOS`
klasörüne, yönetici izni istemeden): Başlat menüsüne eklenir, istersen masaüstüne kısayol koyar, *Yüklü uygulamalar*'dan kaldırılır.
Taşınabilir bir GOS bulursa (kurulum dosyasının yanında ya da Windows ile başlayan kopya) bilgilerini kopyalamayı önerir; WebView2 eksikse kurar.
İki sürüm de kendini aynı biçimde günceller. Kaldırırken sen istemedikçe bilgilerin silinmez.

- **"Windows bilgisayarınızı korudu" (SmartScreen):** exe ücretli bir sertifikayla imzalı olmadığı için Windows ilk
  açılışta uyarabilir. **Ek bilgi → Yine de çalıştır**'a tıkla.
- **Güvenlik duvarı:** Windows sorarsa **İzin ver**'i seç; yoksa görüşme bağlanamaz.
- **Güncelleme:** yeni sürüm çıkınca uygulama açılışta haber verir; istersen *Güncelle*'ye basarsın.
- Her sürüm bu deponun kaynak kodundan GitHub Actions ile derlenir (bkz. `.github/workflows/release.yml`); sürüm
  notlarında her dosyanın SHA-256 özeti yazar.

**Linux (64 bit):** **[GOS-x86_64.AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage)** dosyasını indir, çalıştırılabilir yap (`chmod +x GOS-x86_64.AppImage`
ya da *Özellikler → Program olarak çalıştırmaya izin ver*) ve çalıştır. Windows sürümü gibi kendini günceller. Ubuntu,
Debian ya da Linux Mint'te bunun yerine [sürüm sayfasındaki](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest) `.deb` paketini kurabilirsin
(`sudo apt install ./GOS_<sürüm>_amd64.deb`); o, yeni `.deb` kurularak güncellenir. Windows sürümündeki
her şey çalışır; ekran paylaşımındaki birkaç fark İngilizce README'de ([Screen sharing on Linux](README.md#screen-sharing-on-linux)). Tepsi simgesi için AppIndicator desteği gerekir (GNOME'da "AppIndicator and KStatusNotifierItem
Support" eklentisi).

**Android 9 ve üstü (64 bit ARM):** bu sayfayı telefonda aç, **[GOS.apk](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk)** dosyasını indir ve dokun. Android bir kez tarayıcının uygulama
kurmasına izin verip vermediğini sorar; uygulama Play Store'dan gelmediği için Play Protect de uyarabilir. Odalar, ekipler, doğrudan arama, sohbet, dosyalar, Ghost modu, ses efektleri ve
Beatrice 2 sesleri çalışır; bilgisayarların paylaştığı ekranları izleyebilirsin. Görüşme ekran kapalıyken sürer, aramaları kilidi açmadan yanıtlayabilirsin. Farkları:

- Telefon görüşmede kendi ekranını, üzerinde çalan sesle birlikte paylaşabilir (ses Android 10 ve üstünde; bazı müzik ve film uygulamaları sesinin yakalanmasına izin vermez). Android her seferinde izin sorar.
- *Ekranı kaydet* paylaşma düğmesinin altındadır. Ekran görüntüsü için görüşme sırasında bildirim panelini açıp görüşme bildirimindeki *Ekran görüntüsü*ne dokun. GOS sonra sohbete gönderilsin mi diye sorar; gönderdiklerin `Download/Ghost of 50cr4735/Kayıtlar` klasöründe de kalır (Ghost modunda kalmaz).
- Telefonda RVC sesleri yoktur.
- Aranabilmen için GOS arka planda bağlı kalır, Android bunun için sessiz bir bildirim gösterir (*⚙ Ayarlar* → *Arka planda bağlı kal*). Bildirim iznini de ver: izin yoksa çağrıları yalnızca GOS ekrandayken görürsün. Telefon yeniden başlayınca
  kilidini açtığında GOS kendiliğinden bağlanır (*Telefon açılınca başla*); bazı telefonlarda Android ayarlarından GOS'a *Otomatik başlatma* izni vermek de gerekir. Honor ve Huawei'de bu, *Uygulama başlatma* ayarıdır; GOS bir kez sorar ve seni oraya götürür. GOS ilk girişte Android'in pil kısıtlamasını kaldırmak için onayını ister. İzin ver: aramalar gecikmez, telefon beklerken uyuyabildiği için GOS daha az pil harcar. (Bunu sonradan ayarlardaki *Pil kısıtlamasını kaldır* düğmesiyle de yapabilirsin.)
- Gelen dosyalar `Download/Ghost of 50cr4735` klasöründedir. Güncellemeler bilgisayardaki gibi geliştiricinin imzasıyla denetlenir, sonra Android kurulumu onaylamanı ister.
- Uygulamayı kaldırmak bilgilerini siler; önce dışa aktar (*⚙ Ayarlar* → *Dışa aktar*).

## Nedir?

*Stream • Voice • Ghost Mode.* (Önceki adı: Mokoko.)

Sunucusuz, bilgisayarlar arasında doğrudan (UDP) çalışan bir görüşme programı:
**8 kişiye kadar oda**, birbirini çaldıran **ekipler** ve telefon numarası gibi GOS kimliğiyle **doğrudan arama**; görüşme içinde **yazışma** (görsel ve dosya
paylaşımı dahil) ve **4K 120 FPS'ye kadar ekran paylaşımı**. İki mod vardır: **Normal** (performans ve kalite)
ve **Ghost** (en üst düzey gizlilik: her şey Tor ağından geçer; aşağıya bakın).
Basit tutuldu, ama kaliteyi belirleyen parçalar gerçekten var:

| Özellik | Ne işe yarar |
|---|---|
| **Opus** (48 kHz, tam bant, 20 ms, VBR, karmaşıklık 10) | Telefon kalitesinin çok üstünde, düşük bant genişliği (~40 kbps ses, kayıp varken yedekle birlikte ~80 kbps) |
| **DeepFilterNet3 gürültü bastırma** (işlemcide, 10 ms gecikme) | Klavye ve fare tıkırtıları dahil fan, trafik, uğultu gibi tüm arka plan seslerini siler; konuşmaya dokunmaz |
| **Yankı engelleme** | Hoparlörle konuşabilirsiniz: hoparlörün çaldığı ses öğrenilip mikrofondan çıkarılır, karşı taraf kendini duymaz. Kulaklıkta sese dokunulmaz. 2,7 ms gecikme ekler |
| **Otomatik kazanç (AGC) + sınırlayıcı** | Kısık mikrofonlarda konuşmayı standart seviyeye (~-18 dBFS) yükseltir. Yalnızca konuşurken uyarlanır, gürültüyü şişirmez, asla kırpmaz |
| **Görüşmede ses ayarları** | Mikrofon, hoparlör, ses kalitesi, gürültü bastırma ve otomatik ses yükseltme görüşme sırasında da değiştirilebilir; yalnızca değişen cihaz yeniden açılır, görüşme sürer |
| **Uyarlanabilir jitter tamponu** | Sırası karışan/gecikmeli paketleri düzene sokar. Gecikme ağı milisaniye düzeyinde izler: paket ne kadar geciktiyse o kadar artar, fazlası ses atılarak değil konuşma hissettirmeden hızlandırılarak (perde aynı kalır) eritilir |
| **Paket yedekleme** | Hatta kayıp varken her paket bir önceki karenin kopyasını da taşır: tek paket kayıpları **tam kaliteyle** kurtarılır. 30 sn kayıp olmazsa kopya gönderilmez, yükleme azalır. Ghost odalarında hep gönderilir, paket boyu bir şey ele vermez |
| **Kendi PLC'miz** (perde tekrarı) | Ardışık kayıplarda son sesin perde periyodu tekrarlanıp yumuşakça kısılır, gerçek sese geçişte yumuşak geçiş (crossfade) yapılır. Tık/patlama olmaz |
| **Saat kayması düzeltmesi** | İki ses kartının saatleri farklıysa gecikme zamanla birikmez |
| **Ses değiştirici** (14 efekt) | Kadın, robot, cyborg, iblis, telsiz, mağara… Görüşme sırasında anında değiştirilebilir; değişmiş sesi karşı taraf duyar |
| **Odalar (8 kişiye kadar)** | Aynı oda adını ve parolayı yazan herkes aynı görüşmede. Herkes herkesi doğrudan duyar; doğrudan bağlanamayan iki kişinin sesi odadaki başka bir üye üzerinden otomatik aktarılır |
| **Doğrudan arama** | Herkesin bir **GOS kimliği** vardır (`XXXX-XXXX-XXXX-XXXX`). Birinin kimliğini yaz ve telefon gibi ara: karşıda çalar, açar ya da reddeder. *Rahatsız etme* açıkken çalmaz, cevapsız arama olarak görünür. Kişileri istediğin adla **rehbere** kaydet; tek tıkla ara ya da **mesaj** at |
| **Ekipler** | Davet koduyla bir kez katıl; sonra kimin çevrimiçi olduğunu gör ve Discord'daki gibi **birbirinizi çaldırın**. Uygulama yalnızca simge alanında dururken de çalar |
| **Sohbet** | Yazılı mesajlar, görseller (sohbette önizlemeli) ve 8 GB'a kadar dosyalar; doğrudan kişiden kişiye, uçtan uca şifreli, SHA-256 ile doğrulanarak |
| **Ekran paylaşımı** (720p30 – 4K60) | Ekran kartında yakalama + seçtiğin sıkıştırmayla donanımda kodlama: H.264 (varsayılan), HEVC ya da AV1 (Intel Quick Sync / NVIDIA NVENC / AMD AMF), izleyicide donanımda çözme. İstersen bilgisayar sesiyle birlikte |
| **Ekran görüntüsü ve ekran kaydı** | Görüşmedeyken F12 ekran görüntüsü alır, F10 ekran kaydını başlatıp bitirir (bilgisayar sesiyle 1080p60'a kadar H.264 MP4; görüşmedeki sesler kayda girmez). Ekranın sağ altındaki küçük pencereden sohbete paylaşılır (`GOS.exe`'nin yanındaki `Kayıtlar` klasöründe kalır, oraya yazılamazsa Resimler ya da Videolar\Ghost of 50cr4735 klasöründe; Ghost modunda görüşme bitince silinir) ya da silinir; seçim yapılmazsa silinir. Arka planda ve oyundayken de çalışır; tuşlar ayarlardan değiştirilebilir |
| **ChaCha20-Poly1305 + ileri gizlilik** | Parola Argon2id ile anahtara çevrilir; ses, sohbet, dosya ve görüntü her görüşmeye özel, düzenli yenilenen anahtarlarla şifrelenir; güvenlik koduyla araya giren olup olmadığı görülür |
| **Bilgilerin tek dosyada** | Ad, ayarlar, ekipler ve anahtarlar uygulamanın yanındaki tek bir şifreli dosyada durur. Parolayla dışa aktar, başka bilgisayarda içe aktar ya da hepsini bir kerede yok et |
| **Sohbet geçmişi** | Yeni kurulumda açık. Mesajlar ve dosyalar yalnızca senin bilgisayarında, şifreli saklanır; hangi görüşmelerin kaydedileceğini sen seçersin (oda, ekip, doğrudan arama, kodla bağlantı). Ghost modunda asla |
| **5 dil** | Arayüz Türkçe, İngilizce, Almanca, Rusça ve Çince kullanılabilir (giriş ekranında seçilir). İlk açılışta Windows'un dilini seçer |
| **Ping/RTT, kayıp istatistiği** | 5 saniyede bir bağlantı durumu |
| **Saf Rust** | CMake veya C derleyicisi gerekmez (Opus için `unsafe-libopus` kullanıldı) |

Kayıp olmayan bir ağda ağızdan kulağa gecikme yaklaşık **60–100 ms** olur.

## Derleme

```powershell
cargo build --release
```

Çıktı: `target\release\mokoko-cli.exe` (komut satırı sürümü). Tek dosya (~3 MB), **kurulum gerektirmez**. C çalışma zamanı içine
gömülü olduğundan karşı tarafta Visual C++ vb. bir şey kurulu olması gerekmez. Bu dosyayı arkadaşınıza gönderin.

### Grafik arayüz (Tauri)

```powershell
cargo build --release -p mokoko-gui
```

Çıktı: `target\release\GOS.exe` (komut satırı sürümü `mokoko-cli.exe` ayrı kalır). Koyu temalı pencere uygulamasıdır; bağlantı kodunu gösterir, kopyalama
düğmesi, ses seviyesi göstergeleri, susturma, ses düzeyi kaydırıcısı ve bağlantı istatistikleri vardır.
Arayüz dosyaları exe'nin içine gömülüdür; tek dosya olarak gönderilebilir. Windows 10/11'de hazır bulunan
WebView2'yi kullanır (Chromium'u paketlemez, bu yüzden küçük ve hafiftir). Node.js gerekmez.

**Giriş ekranı:** her açılışta kısa bir açılış animasyonu (taş büstün hayalete dönüşmesi, sonunda
"GHOST OF 50cr4735" yazısı), kullanıcı adın, bayraklı dil seçimi, güncelleme denetimi ve bu GitHub sayfasının
bağlantısı gelir. Ad ve dil yalnızca burada sorulur. Üstteki **Hayaleti Özgür Bırakanlar** düğmesi GOS'un sponsorlarını gösteren bir parşömen açar (bkz. [Sponsorlar](#sponsorlar-hayaleti-özgür-bırakanlar)).

**Görselin:** adının yanındaki yuvarlağa basıp bir görsel seç. Üstteki *GHOST OF …* yazısının solunda uygulama simgesinin
yerini alır ve görüşmedekiler seni bu görselle görür. Görsel bilgisayarında ortasından kare kesilip 256×256'ya
küçültülür ve yeniden kodlanır (fotoğraftaki konum gibi gizli bilgiler gitmez), yalnızca görüşmedekilere şifreli olarak
doğrudan gönderilir. Eski sürüm kullananlar yerine adının baş harflerini görür.

**Mod seçimi:** *Devam et*'ten sonra ekran ikiye bölünür: solda koyu yeşil **Normal**, sağda koyu kırmızı **Ghost**.
Seçtiğin tarafın renkleri ve manzarası uygulamanın teması olur. Görüşme dışında üstteki **← Geri** bu ekrana,
oradaki geri düğmesi de giriş ekranına döner. Üstteki mod logosuna tıklayınca o modun nasıl çalıştığı görünür.

**Sesler:** giriş ve mod seçimi ekranlarında önce açılışın müziği, sonra onu yumuşakça devralan 96 saniyelik sakin bir parça çalar. Mod seçince o modun fon müziği başlar (Normal'de
huzurlu, Ghost'ta karanlık ve gizemli) ve bir odaya ya da görüşmeye girene kadar kesintisiz döner; görüşme bitince geri
gelir, pencere gizliyken durur. Üç parça da bu proje için kodla üretildi (`araclar/fon_muzigi.py`). Katılma ve ayrılma, yeni mesaj, mikrofonu kapatıp açma ve mod değiştirme kısa seslerle
duyulur (Ghost'unki Normal'in sesinin daha kalın ve karanlık hali). Sesler kodla üretilir, görüşmede seçili kulaklıktan çıkar ve
pencere tepsideyken de duyulur. Sohbet önündeyken mesaj sesi çalmaz. Üstteki 🔊 düğmesi müziği kapatır;
giriş ekranının sol üstündeki **⚙ Ayarlar**'da ikisi için de anahtar var.

**Güncelleme:** uygulama açılınca GitHub'daki son sürümü sorar; daha yenisi varsa üstte bir bildirim çıkar. Kurmak senin
kararın: *Daha sonra* dersen bir sonraki açılışa kadar sormaz. *Güncelle* yeni exe'yi indirir (HTTPS, yalnızca bu deponun sürümlerinden; boyut ve dosya
türü denetlenir; geliştiricinin **Ed25519 imzası** yoksa ya da uymuyorsa kurulmaz), çalışan exe'nin yerine koyar ve uygulamayı yeniden başlatır. İndirme sürerken görüşmeye girersen yeniden başlatma görüşmenin bitmesini bekler.

Açılıştaki denetim GitHub'a doğrudan (Tor'dan geçmeden) yapılır; yani GitHub, IP adresini ve uygulamayı açtığını
görebilir. Bunu istemiyorsan giriş ekranındaki *⚙ Ayarlar* → *Açılışta güncelleme denetimi*'ni kapat: o zaman GitHub'a yalnızca giriş
ekranındaki *Güncellemeleri denetle* düğmesine basınca gidilir. Uygulama yazma izni olmayan bir klasördeyse (ör. Program Files) bunu söyler.

İmza anahtarı yalnızca geliştiricinin bilgisayarındadır, GitHub'da yoktur: GitHub hesabı ele geçirilse bile uygulama
imzasız bir exe'yi kurmaz. İmza sürüm numarasını da kapsar; eski bir exe yeni sürüm diye sunulamaz. (İlk indirmeyi ve
1.1.1 ile öncesinin yaptığı güncellemeyi bu denetim kapsamaz.)

Yeni sürüm yayımlamak için: `gui/Cargo.toml` ve `gui/tauri.conf.json`'daki `version`'ı artır, kaydet (commit), sonra
aynı sürümle bir etiket gönder (`git tag v0.2.0`, `git push origin v0.2.0`). GitHub Actions exe'yi Windows'ta derler
ve `GOS.exe` ekli sürümü (Release) oluşturur (~20–30 dakika). Etiket `gui/Cargo.toml`'daki sürümle
uyuşmazsa iş akışı reddeder.

Sürüm oluşunca exe'yi indirip imzala: `cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS.exe`; AppImage'ı da: `cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS-x86_64.AppImage linux` (`imzalar/v1.2.0-linux.sig` yazılır).
Oluşan `imzalar/v1.2.0.sig` dosyasını `main` dalına gönder; gönderilene kadar uygulama "henüz imzalanmadı" der.
Anahtar `%USERPROFILE%\.ghost50-imza` klasöründedir: yedekle, depoya koyma. Çatallıyorsan (fork) `-- anahtar` ile kendininkini üret.

**Arka planda çalışmaya devam eder:** pencereyi kapatmak uygulamayı kapatmaz; uygulama sağ alttaki simge alanında
(Windows simgeyi gizlerse **^** okunun altında) çalışmaya devam eder, süren görüşme kesilmez. Simgeye tıklayınca
pencere geri gelir; tamamen kapatmak için simgeye sağ tıklayıp **Çıkış**'ı seç. Aynı anda tek kopya çalışır:
uygulamayı yeniden açınca mevcut pencere öne gelir (`--coklu` ile ikinci kopya açılabilir, ör. aynı bilgisayarda deneme için;
veri dosyasını tek kopya kullanabildiğinden ikincisini ayrı bir klasöre koy).

**Windows ile başlar:** GOS, Windows oturumunu açınca pencere göstermeden simge alanında başlar; böylece ekibin seni
çaldırabilir. Varsayılan olarak açıktır; giriş ekranındaki *⚙ Ayarlar* → *Windows ile başla*'dan kapatılır. Hesabının başlangıç
listesine yazılan sıradan bir kayıttır (`HKCU\…\CurrentVersion\Run`), yönetici izni istemez. GOS'u Görev Yöneticisi'nin
başlangıç listesinden kapatırsan uygulama buna uyar. Exe'yi silmeden önce bu ayarı kapat.

`.\paketle.ps1` derleyip `dagitim\GOS\` klasörünü (exe'ler + `lisanslar\`) hazırlar; klasörü zip'leyip gönder.
Yalnızca `GOS.exe` gönderilmesi de yeterlidir.

Kaynak kullanımına dikkat edilen noktalar:
- Arayüz framework'süz düz HTML/CSS/JS, sistem fontu, satır içi SVG simgeler: hiçbir şey indirilmez.
- Durum yalnızca görüşmedeyken sorgulanır (bağlıyken 5, beklerken 2 kez/sn). Pencere simge durumuna
  küçültülünce veya gizlenince sorgulama **tamamen durur**. Sayfaya yalnızca değişen değerler yazılır
  (aynı metni yeniden yazmak bile tarayıcıya gereksiz stil/boyama işi yaptırır).
- Animasyonlar yalnızca `transform`/`opacity` ile yapılır (sayfa bunlar için yeniden yerleştirilmez), bulanıklık efekti yoktur.
- WebView2 hafif modda açılır: GPU hızlandırma, arka plan ağ trafiği, çeviri/SmartScreen/eklenti gibi tarayıcı
  özellikleri kapalıdır, JavaScript motoru `lite-mode`'dadır. GPU ve ağ servisleri ayrı süreç yerine ana
  WebView2 sürecinde çalışır (iki süreç ve ~20 MB daha az; ayrı GPU süreci boştayken bile CPU harcıyordu).
- Windows'ta ölçülen (4 çekirdekli, 8 iş parçacıklı dizüstü; Görev Yöneticisi'nin gösterdiği bellek; uygulama + tüm
  WebView2 süreçleri):

  | Durum | Bellek | CPU (tüm çekirdeklerin) |
  |---|---|---|
  | Açılış ekranı, boşta | ~80 MB | ~%0.1 |
  | Görüşmede, pencere açık | ~90 MB | ~%0.5–1.2 (konuşulurken daha çok) |
  | Görüşmede, simge durumunda | ~65 MB | ~%0.6–0.7 (neredeyse tamamı ses işleme) |
  | Hareketli görüntü paylaşırken (720p60) | ~85–130 MB | ~%2–3 |
  | Hareketli görüntü izlerken (720p60) | ~220 MB | ~%5–8 |

  **Tepside** WebView2 uyutulur ve Windows belleğini geri alır: 1 dakika sonra **~14 MB** (uyutmadan ~70 MB). Görüşme,
  sesler ve yayın uykudan etkilenmez; pencere açılınca kaldığı yerden sürer.

  Görüşme ~10 MB ekler ve bellek uzun görüşmede sabit kalır. Pencere ~0.3 sn'de açılır, bağlantı kodu ~1 sn'de hazır olur.
- Klavye: **M** sustur, **+ / -** ses düzeyi, **E** sıradaki ses efekti (**Shift+E** öncekine).
- Ses efektleri bir çekirdeğin %0.1–0.8'ini kullanır (perde araması SIMD'e uygun yazıldı, pencere fonksiyonu
  tablodan okunur, çok katmanlı efektlerde perde bir kez aranıp paylaşılır, sessizlikte "denormal" sayı
  yavaşlaması kapatılır).


## Ses efektleri

Sesini görüşmede değiştirebilirsin; efekt kendi bilgisayarında uygulanır, arkadaşın yalnızca değişmiş sesi duyar.
Arkadaşının da aynı sürümü kullanması **gerekmez** (gelen ses normal ses gibi çözülür).

**Arayüzde:** *Ses efekti* kartından bir efekte tıkla. Görüşmeden önce **Sesimi dene** ile kendi sesini
efektle birlikte geri dinleyebilirsin (kulaklık tak). Görüşmede kart kontrollerin altında durur; **E** tuşu sıradaki efekte geçer.

| Efekt | Ne yapar |
|---|---|
| 🎙️ Orijinal | Hiçbir değişiklik yok, ek gecikme yok |
| 👩 Kadın | ~205 Hz, kadın ses yolu tınısı |
| 👨 Erkek | ~108 Hz, erkek ses yolu tınısı |
| 🐿️ Sincap | ~520 Hz, çizgi film sesi |
| 🗿 Dev | ~66 Hz, büyük ses yolu, hafif hırıltı, geniş oda |
| 😈 İblis | ~55 Hz alt oktav hırlaması + ikinci kalın katman, bozulma, karanlık yankı |
| 🦾 Cyborg | Kendi sesin + perdeni izleyen sentez (vocoder) sesi, metalik tını |
| 🤖 Robot | Klasik konuşan robot: ağız şeklin korunur, ses kaynağı 105 Hz sabit sentez sesi |
| 👽 Uzaylı | Titreşen ince perde, halka modülasyonu, koro |
| 👻 Hayalet | Fısıltı (gerçek nefes sesi) + titreyen pes katman, soğuk uzun yankı |
| 📻 Telsiz | Dar bant, bozulma, konuşurken parazit, bitince "kşşt" susturucu sesi |
| 🏔️ Mağara | Kaya yansıması + uzun mağara yankısı |
| 👾 8-bit | Perdeni notaya yuvarlayan kare dalga sentez, düşük çözünürlük |
| 🎛️ Özel | Perde (−12..+12) ve tınıyı (−8..+8 yarım ton) kendin ayarla |

- **İnsan sesleri** (kadın, erkek, sincap, dev, iblis) sabit yarım ton kaydırmaz: konuşanın
  kendi ortalama perdesini birkaç saniyede öğrenir ve sesi **hedef perdeye** taşır; tını da konuşanın ses yolu
  boyuna göre ayarlanır. Böylece kalın bir erkek sesi de, ince bir kadın sesi de aynı hedefe ulaşır.
- Perde kaydırma TD-PSOLA ile yapılır ve taneler **gırtlak darbelerine hizalanır** (eskiden rastgele konumdan
  kesiliyordu, bu da sesi pürüzlü/boğuk yapıyordu). Bu efektler sese **~43 ms** gecikme ekler.
- Robot, 8-bit, cyborg ve fısıltı katmanları LPC ses kodlayıcıyla (vocoder) yapılır: ağız şekli her 10 ms'de
  çıkarılır, ses kaynağı yapay bir kaynakla değiştirilir; "s", "ş" gibi sesler gürültüyle seslendirilir.
- Yankılar 8 hatlı FDN yankısıdır (metalik çınlama yok). Tüm efektlerin ses yüksekliği orijinale eşitlenmiştir.
- Her efekt bir çekirdeğin %0.1–0.8'ini kullanır.

**Komut satırında:** `--efekt kadin` (ya da `-e robot`), özel ayar için `--efekt ozel --perde 5 --tini 2`.
Görüşme sırasında **e + Enter** sıradaki efekte geçer, efekt adını yazıp Enter'a basmak (ör. `iblis`) doğrudan seçer.

### AI sesleri (Beatrice 2 ve RVC)

*Ses efekti* kartında bir de **AI sesleri** bölümü vardır; iki başlığı var: **Beatrice 2** ve **RVC** (isteğe bağlı, oradan kurulur). [Beatrice 2](https://prj-beatrice.com/) ses modellerini çalıştırır:
sözlerin ve tonlaman kalır, ses modelin sesi olur. **Uygulama hiçbir modelle gelmez ve kendiliğinden model indirmez.**

- **Tsukuyomi-chan:** **Project Beatrice** düğmesine tıkla, [resmî sayfada](https://prj-beatrice.com/2.0.0-rc.0-official-model-1-terms.html) koşulları onaylayıp .zip dosyasını indir, sonra uygulamada
  o dosyayı seç. Koşulları modelin dağıtılmasına izin vermediği için uygulamaya konamaz ve buradan indirtilemez.
- **Kendi modellerin:** **+ Model ekle**, Beatrice 2 **2.0.0-rc** ile yapılmış bir `.zip` dosyasını ya da açılmış model klasöründeki
  `.toml` dosyasını kabul eder (başka sürümler reddedilir). Her modelin kendi kullanım koşulları vardır; bunlara uymak sana aittir.
- **RVC sesleri:** RVC başlığındaki **AI LAB Türkiye**, bu topluluğun [model sayfasına](https://huggingface.co/ailabturkiye/models) götürür. **+ Model ekle**, perdeli RVC **v2** modellerini de kabul eder (`.pth` ya da içinde `.pth` olan `.zip`). Ekran kartında (Windows'ta DirectML, Linux'ta Vulkan) çalışır ve
  yaklaşık 150 ms gecikme ekler (kart daha uzun blok isterse 300 ms'ye kadar; Linux'ta genelde böyledir); bu yüzden mümkünse Beatrice 2'yi seç. RTX 3050 Ti'li bir dizüstünde ölçülen yük: konuşurken %25–50, sessizlikte
  neredeyse sıfır; daha zayıf kartlar yetişemeyebilir. RVC'nin ek dosyaları uygulamayla gelmez: **RVC desteğini kur** bunları bu deponun sürümlerinden bir kez
  indirir (281 MB; Linux'ta 302 MB) ve uygulamaya gömülü SHA-256 özetiyle doğrular. Linux'ta ONNX Runtime ve WebGPU eklentisi Microsoft'un kendi
  yayınlarından (GitHub ve PyPI) gelir; uygulama, bunların Microsoft'a kullanım verisi göndermesini kapatır. Kartının Vulkan sürücüsü de gerekir (NVIDIA sürücüsünde vardır, AMD ve Intel'de paketin adı `mesa-vulkan-drivers`). Uygulama modelin hangi perdeleri
  öğrendiğini dosyasından okur ve perde sürgüsünü bununla sınırlar; RVC'nin resmî 40k/48k tabanından eğitilmemiş modellerde bu olmaz, perdeyi kulağınla ayarla.
- Beatrice 2 yalnızca işlemcide çalışır, yaklaşık 30 ms gecikme ekler. Ses yüklenirken ya da açılamazsa **sessizlik** gönderilir; gerçek sesin gitmez.
- Modeller uygulamanın veri klasöründe durur, aynı karttan silinebilir. Yalnızca veri olarak okunurlar; içlerinden kod çalıştırılmaz.

## Modlar: Normal ve Ghost

Mod, giriş ekranından sonraki ikiye bölünmüş ekranda seçilir. **Normal** bugüne kadarki gibi en iyi hızı ve kaliteyi hedefler.
**Ghost** her kararda gizliliği seçer (gecikme ve kalite kaybını kabul ederek). Seçim kaydedilmez; her açılışta yeniden sorulur. **Ghost odaları normal odalardan ayrıdır:** aynı ad ve parolayla bile buluşmak için herkes
Ghost'u seçmeli. Ghost'ta yalnızca oda vardır (bağlantı kodu IP adresini içerdiği için kapalıdır).

| | Normal | Ghost |
|---|---|---|
| Parola → anahtar (Argon2id) | 64 MB, ~0,1 sn | 256 MB, ~0,6 sn |
| Görüşmeye özel anahtarların yenilenmesi | 30 dakikada bir | 2 dakikada bir |
| Güvenlik kodu | Kişinin üzerine gelince | Kişi listesinde görünür |
| Oda adı, kişi ses ayarları | Bilgisayara kaydedilir | Kaydedilmez |
| Sohbet geçmişi | Varsayılan açık, kapatılabilir | Asla kaydedilmez |
| Bağlantı | Doğrudan (UDP), gerekirse odadaki biri aktarır | **Tor ağı** (gizli .onion adresi) |
| IP adresin kimde görünür | Odadakiler, buluşma sunucusu | **Kimsede** |
| Buluşma sunucusu (MQTT), STUN | Kullanılır | **Kullanılmaz** |
| Ses gecikmesi (gidiş-dönüş) | ~20–80 ms | ~300–700 ms |
| Ekran paylaşımı | 4K 120 FPS'ye kadar | 720p 30 FPS, ~0,5–1,5 Mbps |
| Ses paketleri | Değişken boyut (en iyi kalite) | **Sabit boyut** (48 kbps'ye kadar) |
| Sahte trafik (sabit hızlı dolgu) | — | **Var**: konuşma/sessizlik trafikten okunmaz |
| Gelen dosyalar, yapıştırılan görseller | İndirilenler'e kaydedilir | Geçici klasörde; görüşme bitince **silinir** |

Kullanıcı adın iki modda da giriş ekranında kaydedilir.

### Ghost odası nasıl kurulur

1. Herkes mod seçiminde **Ghost**'u seçer, oda adını ve parolayı yazar. Davet metnini güvenli bir yoldan gönderin.
2. **Bir kişi "Odayı kur"a basar.** Diğerleri **"Odaya katıl"**a basar. Oda, kuran kişi açık kaldıkça vardır;
   kuran ayrılırsa diğerleri bekler ve oda yeniden kurulunca kendiliğinden bağlanır.
3. İlk bağlantı Tor yüzünden 10–60 saniye sürebilir. Odanın kartında Tor durumu yazar.

**Nasıl çalışıyor:** Oda adı + paroladan (Argon2id) bir anahtar, ondan da odanın gizli **.onion adresi** türetilir.
Kuran kişi bu adreste bir Tor gizli hizmeti açar (Tor Projesi'nin resmî Rust uygulaması **Arti** ile, programın
içinde; ayrıca Tor Browser gerekmez). Katılanlar Tor üzerinden bu adrese bağlanır. Her bağlantı 6 Tor düğümünden
geçer: kuran kişi katılanların, katılanlar kuranın IP adresini **hiç öğrenmez**; internet sağlayıcın yalnızca
Tor kullandığını görür, kiminle konuştuğunu göremez. Kuran kişi diğerlerinin paketlerini birbirine iletir.
Görüşme motorunun kendi şifrelemesi (aşağıda) Tor şifrelemesinin içinde aynen durur. Motor yalnızca
bilgisayarın içine (127.0.0.1) bağlıdır: Tor'u atlayıp internete tek paket bile gönderemez. Tor'un geçici
dosyaları oda kapanınca silinir, anahtarlar yalnızca bellekte tutulur. Program çöker ya da bilgisayar kapanırsa
kalan geçici klasörler programın bir sonraki açılışında silinir.

**Trafik gizleme (sahte trafik ve sabit boyutlu paketler):**
- Tor'un ağa çıkan her paketi zaten **aynı boyuttadır** (514 baytlık hücre). Ghost'ta ses de sabit bit hızıyla
  (CBR) kodlanır: her ses paketi aynı boyuttadır; değişken boyut, konuşmanın ne zaman (hatta kabaca ne)
  olduğunu ele verebilirdi.
- Her Tor bağlantısı **sabit hızda** gönderir: her 20 ms'de tam olarak aynı sayıda hücre gider; gerçek veri
  azsa geri kalanı **dolgudur** (sahte trafik). Gerçek Tor ağında ölçüldü: konuşurken de susarken de saniyede
  tam 50 hücre (24 400 bayt) gitti. Konuşma, sessizlik, mesaj yazma trafikten ayırt edilemez.
- Hız yalnızca ekran paylaşımı ya da dosya gönderimi gibi büyük işlerde **basamaklarla** (1, 2, 4 … 32 hücre)
  artar ve en az 10 saniye öyle kalır. Yani gözlemci "büyük bir şey gönderiliyor" diyebilir, ama ne olduğunu ve
  kısa olayları (bir mesaj, bir görsel) göremez. Bedeli: görüşme boyunca kişi başına en az ~200 kbit/s
  (saatte ~90 MB) trafik.

**Sınırlar (dürüstçe):**
- **Odadakiler birbirine güvenmeli.** Parolayı bilen herkes görüşmeyi duyar; IP adresini göremez ama sesini tanır.
- **Sesin, yazdıkların ve paylaştığın ekran seni ele verebilir.** Tor yalnızca ağ adresini gizler.
- **Tor'un engellendiği ağlarda** (bazı ülkelerde, okul/iş ağlarında) bağlantı kurulamayabilir. Köprü (bridge)
  desteği henüz yok.
- **Bağlantı anı ve süresi:** Sabit hızlı trafik konuşmayı gizler, ama görüşmenin ne zaman başlayıp bittiği
  gizlenemez. Hem senin hem karşı tarafın internet bağlantısını aynı anda izleyebilen çok güçlü bir gözlemci,
  başlama/bitme anlarını ve ekran paylaşımı gibi büyük işlerin başladığı anı eşleştirmeyi deneyebilir.
- **Dosyayı dışarıda açmak iz bırakır:** Gelen bir dosyayı ya da görseli Windows'ta (Fotoğraflar, Gezgin) açarsan
  Windows "son kullanılanlar" listesine ve kendi önbelleğine kaydedebilir. Sohbetteki görsel önizlemesi ise
  yalnızca bellekte tutulur.
- Bilgisayarın kendisi ele geçirilmişse (virüs, ekran kaydı) hiçbir mod korumaz.

### Şifreleme nasıl çalışıyor (iki modda da)

- **Parola → oda anahtarı:** Argon2id (bellek-zor). Ekran kartlarıyla saniyede milyarlarca parola denemek mümkün
  olmaz. Oda adı tuz olarak kullanılır; mod da anahtara katılır.
- **Oda anahtarı yalnızca el sıkışmayı korur** (ping/pong/ayrılma) ve buluşma duyurularını.
- **İleri gizlilik:** Her kişi görüşme başında rastgele bir X25519 anahtar çifti üretir (diske yazılmaz).
  Ses, sohbet, dosya ve görüntü her kişinin rastgele **gönderici anahtarıyla** (ChaCha20-Poly1305) şifrelenir.
  Gönderici anahtarı her karşı tarafa, iki kişinin X25519 ortak sırrından HKDF ile türetilen anahtarla sarılarak
  iletilir ve düzenli yenilenir; eskileri bellekten silinir. Biri bütün trafiği kaydetse ve görüşmeden sonra
  parolayı öğrense bile kayıtları **çözemez**. Oda anahtarıyla gelen içerik paketleri reddedilir.
- **Güvenlik kodu:** İki kişinin geçici açık anahtarlarından hesaplanan 12 haneli kod (ör. `791 457 178 341`).
  Arkadaşınla sesli karşılaştır: aynıysa aranızda parolayı bilip araya giren (ortadaki adam) yok.
  Farklıysa görüşmeyi bitirin.
- Ayrıntılar: `src/keyring.rs`, `src/crypto.rs`.

## Odada görüşme (8 kişiye kadar)

1. Herkes **kulaklık taksın** ve `GOS.exe`'yi açsın. Kullanıcı adını bir kez giriş ekranında yazarsın, sonra modu seçersin. **Oda** sekmesi açık gelir.
2. Biriniz **Oda adı** ve **Oda parolası** alanlarını doldursun. 🎲 düğmesi sistemin güvenli rastgele
   sayı üreticisiyle uzun, rastgele bir oda adı (24 harf ve rakam, ör. `j321cSD2…`; ~124 bit, oda adında büyük/küçük harf fark etmez) ve 32 karakterlik bir parola (~190 bit) üretir. *Davet metnini kopyala* ile oda adını ve parolayı WhatsApp vb. ile gönderin.
3. Herkes **aynı oda adını ve aynı parolayı** yazıp **Odaya katıl**'a bassın. Kod alışverişi yok.
4. Odadakiler listede görünür: kim bağlı, gecikmesi, kim konuşuyor (yeşil halka). Her kişinin sesini
   kendi kaydırıcısıyla ayrı ayarlayabilirsin; ayar o kişinin adıyla hatırlanır.

Komut satırında: `mokoko-cli.exe --oda valheim-ekibi --sifre "parola" --ad Ayşe` (ya da hiçbir şey vermeden
açın, oda adını, parolayı ve adınızı sorar).

Oda doluysa (8/8) katılmaya çalışan kişi *"Oda dolu"* uyarısı alır. Aynı adı yazan ama parolası farklı olan
biri **başka bir odaya** düşer (parola oda anahtarının parçasıdır). Odadakiler onu hiç görmez.

### Oda nasıl çalışıyor?

- **Buluşma:** Odadakiler birbirinin adresini herkese açık MQTT sunucuları (broker.emqx.io, broker.hivemq.com,
  test.mosquitto.org; TCP 1883) üzerinden öğrenir. Her kişi 5 saniyede bir adreslerini (internet, yerel ağ)
  **oda anahtarıyla şifreleyip** yayınlar. Konu adı da oda adı ve paroladan türetilmiş bir özettir.
  Sunucular oda adını, parolayı, kimin kim olduğunu ya da adresleri göremez; yalnızca şifreli küçük
  mesajların gidip geldiğini görür. **Ses bu sunuculardan geçmez.** Üç sunucudan biri çalışıyorsa yeterli.
- **Ses:** Herkes sesini bir kez kodlar ve odadaki herkese doğrudan UDP ile gönderir (UDP hole punching,
  bire bir görüşmedekiyle aynı). Kişi başı temiz hatta ~50–70, kayıp varken
  ~80–110 kbps; 8 kişilik dolu odada yükleme ~0,5–0,8 Mbps.
  Her kişinin kendi jitter tamponu ve çözücüsü vardır; sesler karıştırılıp sınırlayıcıdan geçer.
- **Aktarma:** İki kişi arasında doğrudan yol kurulamazsa (ör. ikisi de simetrik NAT), ikisine de bağlı başka
  bir üye paketlerini aktarır. Listede *"… üzerinden"* yazar. Aktaran kişi odanın üyesi olduğu için aktardığı
  sesi çözebilir (zaten odadaki herkes herkesin sesini duyar); oda dışındakiler (sunucular, modemler) çözemez.
  Doğrudan yol yalnızca tek yönde çalışıyorsa da aynısı yapılır. Birinin sesi yine de bozuk ulaşıyorsa düzelene kadar
  ikinci bir kopya başka bir üye üzerinden de gider (Ghost odalarında değil).
- **Ayrılma:** *Bitir* herkese "ayrıldım" der ve duyuruyu siler. Program çökerse odadakiler ~20 sn sonra
  o kişiyi listeden düşürür.

## Ekipler (birbirini çaldırma)

Ekip, oda adı ve parola alışverişi olmadan birbirini arayabilen en fazla 8 kişilik sabit bir gruptur.

1. Normal modda **Ekip** sekmesini aç, *Yeni ekibin adı* kutusuna bir ad yazıp **Kur**'a bas.
2. **Davet kodunu kopyala**'ya basıp arkadaşlarına gönder. Onlar kodu *Davet kodu* kutusuna bir kez yapıştırıp **Katıl**'a
   basar; artık üyedirler. En fazla 5 ekipte olabilirsin.
3. Ekiplerin tek bir listede durur; ekibe tıklayınca üyeleri açılır. Herkesin durumu görünür: çevrimiçi, başka bir görüşmede, rahatsız etme açık, çevrimdışı. Kişinin yanındaki
   **Çaldır**'a ya da **Herkesi çaldır**'a bas. Hemen ekibin görüşmesine girer ve orada beklersin.
4. Karşı tarafta sağ altta küçük bir pencere açılır ve zil çalar; GOS yalnızca simge alanında dursa bile. Pencere oyunun
   klavye odağını almaz. **Cevapla** görüşmeye sokar; **Reddet**'e basılırsa sen *Meşgul* görürsün. 30 saniye cevap
   verilmezse çalma durur ve karşı taraf cevapsız çağrı görür.

**Rahatsız etme** açıkken hiçbir şey çalmaz, çağrılar cevapsız olarak listelenir. Zil, *Bildirim sesleri* ayarına uyar.

**Nasıl çalışır:** ekip mesajları odalarla aynı herkese açık MQTT sunucularını kullanır. Davet kodunda rastgele 256 bitlik bir
anahtar vardır; konu adı, mesaj anahtarı ve ekip görüşmesinin anahtarları ondan türetilir. Her mesaj şifrelenir ve gönderenin
kendi Ed25519 anahtarıyla imzalanır; bir üye bile başkasının adına çaldıramaz. Sunucular ekip adını, üyeleri ve kimin kimi
çaldırdığını okuyamaz; ama IP adresini ve bağlı olduğun zamanları görür. Anahtarlar yalnızca bilgisayarında,
[veri dosyanda](#verilerin) durur. Ekibin yoksa ve GOS kimliğini kimseyle
paylaşmadıysan ([Doğrudan arama](#doğrudan-arama-gos-kimliği)) GOS görüşmeler dışında bu sunuculara bağlanmaz.

**Ghost:** Ghost modunda ekip yoktur. Ghost'u seçince ekip sunucularıyla bağlantı kesilir; Normal'e dönene kadar çevrimdışı
görünürsün ve çaldırılamazsın. Ancak bir ekipteysen (ya da kimliğini paylaşmışsan ve *Doğrudan aramaları al* açıksa) GOS açılır
açılmaz, **mod seçilmeden önce** bağlanır. Çevrimiçi olduğunu kimsenin görmemesi gerekiyorsa o bilgisayarda ekibe katılma ve
*Doğrudan aramaları al*'ı kapat.

## Doğrudan arama (GOS kimliği)

<p align="center"><img src="docs/img/tr/zil.webp" width="340" alt="Çalma penceresi"></p>

Telefon numarası gibi: herkesin 16 karakterlik bir **GOS kimliği** vardır, ör. `3C36-42RJ-JTTK-6HEU`. GOS'u ilk açtığında
bilgisayarında üretilir ve [veri dosyanda](#verilerin) durur; veri dosyasını dışa/içe aktarınca kimlik de taşınır.

1. Normal modda **Doğrudan** sekmesini aç. Kimliğin en üsttedir; kopyalama düğmesi onu kısa bir tarifle birlikte kopyalar.
   Yalnızca güvendiğin kişilere ver: bilen herkes seni arayabilir.
2. Karşı tarafın kimliğini *Arayacağın kişinin kimliği* alanına yapıştır ve **Ara**'ya bas. Hemen görüşmeye girersin ve
   *Çalıyor…* yazısını görürsün.
3. Karşı tarafta sağ altta küçük çalma penceresi senin adın ve görselinle açılır; GOS yalnızca simge alanında dururken de.
   **Cevapla** sizi bağlar; **Reddet** sana *Aramanı reddetti* olarak görünür. 30 saniye içinde açılmazsa ya da sen önce
   kapatırsan karşı taraf **cevapsız arama** görür: sekmede kırmızı bir rozet çıkar.
4. **Rahatsız etme** (aynı sekmede): aramalar çalmaz, cevapsız olarak listelenir; arayan *Rahatsız etme açık* görür. Kişi
   zaten başka bir görüşmedeyse arayan *Başka bir çağrıda* görür. *Son aramalar* son 30 aramayı **Ara** düğmesiyle listeler.

**Rehber ve mesajlar:** *Kişiler* kartındaki **+ Kişi ekle** birinin kimliğini istediğin adla kaydeder; çalma penceresi ve
*Son aramalar* da o adı gösterir. Her kişinin **Mesaj** ve **Ara** düğmesi vardır; kayıtlı olmadan sana yazanlar da
*Rehbere kaydet* düğmesiyle listede görünür. Mesaj, çalma mesajıyla aynı şekilde şifrelenir ve aynı sunuculardan geçer;
orada saklanmaz. İki GOS da açıkken ulaşır: o zamana kadar senin bilgisayarında bekler (*ulaşmadı · bekliyor*) ve önce
birkaç saniyede bir, sonra iki dakikada bir yeniden gönderilir; GOS kapanıp açılsa da. Ulaşınca *✓ iletildi* görünür.
Mesajlar sohbet geçmişinde, o kişiyle yapılan görüşmelerin sohbetiyle aynı konuşmada saklanır; doğrudan arama geçmişi
kapalıysa yalnızca GOS kapanana kadar durur.

**Gizlilik:** aramalar odalar ve ekiplerle aynı herkese açık MQTT sunucularını kullanır. Her kimliğin, kimlikten SHA-256 ile
türetilen kendi konusu vardır; açık anahtarın (X25519) arayanlar için orada bekler. Çalma mesajı yalnızca ikinizin
hesaplayabildiği bir anahtarla şifrelenir (X25519 + XChaCha20-Poly1305) ve adını, görselini ve görüşme için rastgele 256 bitlik
bir anahtarı taşır. Ses sonra her zamanki şifrelemeyle doğrudan iki bilgisayar arasında akar. Sunucular adları, görselleri ve
görüşme anahtarını okuyamaz; ama IP adresini, ne zaman çevrimiçi olduğunu ve konuna birinin yazdığını görür.

Kimliğini paylaşmadan seni kimse arayamaz; bu yüzden kimliğini kopyalayana ya da birini arayana kadar GOS doğrudan arama için
bu sunuculara hiç bağlanmaz. Sonrasında çalabilmek için Normal modda bağlı kalır. İstemiyorsan *⚙ Ayarlar*'dan **Doğrudan
aramaları al**'ı kapat: GOS o zaman yalnızca sen birini ararken bağlanır ve seni kimse arayamaz. Ghost modunda doğrudan arama
yoktur.

**Hiç sunucu olmadan:** sekmenin altındaki *Sunucusuz bağlantı (IP koduyla)* bölümünde eski
[bağlantı kodu](#bire-bir-görüşme-bağlantı-koduyla-eski-usul) yöntemi hâlâ çalışır.

## Verilerin

GOS'un senin hakkında bildiği her şey (kullanıcı adın, görselin, ayarların, ekiplerin, kimliğin ve anahtarların) uygulamanın
çalıştırıldığı klasördeki tek bir dosyada, **`GOS-data.gos`**'ta durur. O klasöre yazılamıyorsa (ör. Program Files) dosya
`%LOCALAPPDATA%\com.mokoko.app` klasörüne konur; yerini *⚙ Ayarlar* → *Verilerin* gösterir. 1.9.0 ve öncesinin bilgileri yeni
sürümü ilk açışında buraya taşınır. AI ses modelleri ve RVC paketi büyük olduğu için o LocalAppData klasöründe kalır.

Dosya rastgele bir anahtarla, o anahtar da Windows hesabınla (DPAPI) şifrelenir: dosyayı doğrudan başka bir bilgisayara
kopyalamak işe yaramaz. Linux'ta dosya `~/.local/share/com.mokoko.app` klasöründedir; anahtarı, yalnızca senin kullanıcının
okuyabildiği ayrı bir anahtar dosyasıyla (`~/.config/com.mokoko.app/hesap.anahtar`) sarılır, yani veri klasörünü tek başına
kopyalamak da işe yaramaz. Taşımak için:

- **Dışa aktar:** bilgilerini ve istersen sohbet geçmişini, seçtiğin bir parolayla şifrelenmiş tek bir dosyaya koyar (Argon2id,
  256 MB + XChaCha20-Poly1305). Bu dosya **senin kimliğindir**: dosyayı ve parolasını bilen biri ekiplerinde senin yerine
  geçebilir. Parolayı unutursan dosyayı kimse açamaz.
- **İçe aktar:** parolayı sorar, bu bilgisayardaki bilgilerin yerine dosyadakileri koyar ve yeniden başlar. Yanlış parola hiçbir
  şeyi değiştirmez. Aynı kimliği iki bilgisayarda aynı anda kullanma.
- **Varlığını Yok Et:** onay sözcüğünü yazdıktan sonra GOS ekiplerinden ayrılır; veri dosyasının, anahtarın ve sohbet geçmişinin
  üstüne yazıp siler; Windows ile başlama kaydını, geçici dosyaları ve tarayıcı önbelleğini kaldırır ve kapanır. İstersen
  eklediğin AI sesleri ve sohbetten inen dosyalar da silinir. Geriye yalnızca `GOS.exe` kalır; GOS-Setup.exe ile kurduysan onu da kaldırmayı önerir.

Geri döndürülemez olmasını sağlayan, anahtarın yok edilmesidir: anahtar olmadan diskte kalan şifreli parçalar okunamaz.
Sınırları: GOS dışa aktardığın yedeklere, Windows'un ya da bulut hizmetlerinin aldığı kopyalara (Dosya Geçmişi, geri yükleme
noktaları, OneDrive), Windows'un uygulamanın çalıştığına dair tuttuğu kayıtlara ve arkadaşlarının bilgisayarındaki mesajlara
ulaşamaz. İndirilenler'deki gibi hiç şifrelenmemiş dosyaların üstüne yazılır ama bir SSD eski blokları bir süre tutabilir.
Ghost modundaysan hiçbir sunucuya bağlanılmaz ve ekiptekiler seni çevrimdışı görmeyi sürdürür; ayrıldığını görsünler
istiyorsan önce Normal'e geç.

## Sohbet (yazışma, görsel ve dosya)

Görüşme ekranının üstündeki **Sohbet** sekmesi. Odadaysan herkese, bire bir görüşmedeysen karşı tarafa gider.

- **Enter** gönderir, **Shift+Enter** alt satır. Gönderdiğin mesajın altında “gönderiliyor” → “✓ iletildi” yazar.
- **Dosya/görsel:** 📎 düğmesi, dosyaları pencereye **sürükleyip bırakmak** ya da görseli **Ctrl+V** ile yapıştırmak.
  Dosya başına en fazla 8 GB.
- **Görseller** (25 MB'a kadar) kendiliğinden iner ve sohbette görünür; tıklayınca açılır. Diğer dosyalar için
  **İndir** düğmesine basılır, böylece kimse istemediği büyük bir dosyayı indirmek zorunda kalmaz.
- İnenler `İndirilenler\Ghost of 50cr4735` klasörüne kaydedilir. Her dosya SHA-256 ile doğrulanır; bozuk inen dosya kaydedilmez.
- Güvenlik: program dosyaları (`.exe`, `.bat`, `.ps1`, `.msi`…) uygulamadan **açılmaz**, yalnızca klasörde gösterilir.
- Mesajlar hiçbir sunucuda saklanmaz. Sohbet geçmişini açmadıysan görüşme bitince ekrandan da silinir.

**Sohbet geçmişi (isteğe bağlı):** giriş ekranında *⚙ Ayarlar* → *Sohbet geçmişini kaydet*; yeni kurulumda açıktır (önceki seçimin korunur). Altında hangi görüşmelerin kaydedileceğini seçersin: *Oda*, *Ekip*, *Doğrudan arama*, *Kodla bağlantı*.
Açarsan mesajlar ve istersen dosya ve görsellerin kopyaları (her biri en fazla 200 MB) uygulamanın yanındaki `GOS-history`
klasöründe şifreli saklanır. Aynı ekibe ya da odaya bir daha girdiğinde önceki mesajlar yenilerin üstünde görünür. *Geçmişi
aç* penceresinde bütün konuşmaları okuyabilir, dosyaları yeniden kaydedebilir, tek bir konuşmayı, yalnızca dosyaları ya da
hepsini silebilirsin; mesajların 7, 30 ya da 90 gün sonra kendiliğinden silinmesini de seçebilirsin. Ghost sohbetleri asla
kaydedilmez. Buna herkes kendisi karar verir: görüşmedeki biri geçmişi açtıysa yazdıkların **onun** bilgisayarında kalır ve
uygulama bunu haber vermez.

**Nasıl çalışıyor?** Mesajlar ses paketleriyle aynı şifreli UDP yolundan gider. Her mesaj onaylanır, onay gelmezse
600 ms'de bir yeniden gönderilir (30 sn'ye kadar), çift gelenler ayıklanır. Dosyayı **alan taraf ister**: parçalar
(1150 bayt) bir pencere içinde istenir, kayıplar yeniden istenir. Pencere TCP gibi büyüyüp küçülür ve gecikme artmaya
başlayınca (LEDBAT benzeri) yavaşlar. Böylece büyük bir dosya inerken bile konuşmalar takılmaz. %10 kayıplı test
ağında 3 MB ~3 saniyede iner. Gönderen dosyayı diskten okur, belleğe almaz.

## Ekran paylaşımı (4K 120 FPS'ye kadar)

Görüşme ekranında **Ekran paylaşımı → Ekranını paylaş**: ekranı, çözünürlüğü ve kare hızını (30/60/120 FPS) seç, istersen **bilgisayar sesini de
paylaş**'ı aç ve **Paylaşmaya başla**'ya bas. Diğerlerinin listesinde *“… ekranını paylaşıyor”* ve **İzle** düğmesi
çıkar. İzle'ye basan kişide yayın **ayrı bir pencerede** açılır: çift tıkla ya da **F** ile tam ekran, **M** ile yayın
sesini kapat, kaydırıcıyla yayın sesini ayarla.

**Kendi yayının:** paylaşırken **Yayınını gör** düğmesi, kodlanmış yayınını ayrı bir pencerede gösterir (ağ kullanmaz ve
izleyici sayılmaz). Tüm ekranı paylaşıyorsan bu pencere yayında ve ekran görüntülerinde görünmez; yoksa iç içe sonsuz
görüntü oluşurdu.

**Tek pencere:** *Ne paylaşılsın* listesinde ekranların altında açık pencereler de vardır. Pencere seçersen masaüstün,
bildirimlerin ve diğer pencerelerin görünmez; ses de yalnızca o programdan gelir. Pencere boyutunu değiştirebilirsin,
pencere kapanınca paylaşım da biter. Simge durumuna küçültülen pencerenin görüntüsü donar. Tarayıcıda ses bütün
sekmelerden gelir. Dosya Gezgini gibi başka programları başlatan programların sesi paylaşılmaz.

İzleyici başına en fazla:

| Çözünürlük | 30 FPS | 60 FPS | 120 FPS |
|---|---|---|---|
| 720p | 3 Mbps | 4,5 Mbps | 7 Mbps |
| 1080p | 6 Mbps | 9 Mbps | 14 Mbps |
| 2K (1440p) | 10 Mbps | 16 Mbps | 25 Mbps |
| 4K (2160p) | 18 Mbps | 28 Mbps | 45 Mbps |

- **Kare hızı ekranın yenileme hızını geçemez** (60 Hz ekranda 120 FPS seçilemez). 120 FPS'nin farkını yalnızca
  120 Hz ve üstü ekranı olan izleyiciler görür. Ekran kartı 120 FPS kodlayamıyorsa yayın 60 FPS ile başlar ve
  uygulama bunu söyler. 4K 120 FPS'yi her izleyicinin ekran kartı çözemeyebilir; takılırsa 60 FPS seçin.

- **Görüntü ekranın kendi çözünürlüğünden büyük olamaz.** 1080p bir ekranla 1440p/4K seçilemez (liste bunu
  gösterir). 4K yayın için 4K bir ekran gerekir. Daha küçük kalite seçilirse görüntü ekran kartında küçültülür.
- **Yükleme hızı:** Sunucu olmadığı için yayıncı her izleyiciye ayrı gönderir. 1080p60 yayını 3 kişi izliyorsa
  ~27 Mbps, 4K60'ı 3 kişi izliyorsa ~84 Mbps yükleme gerekir. Yayın 8 Mbps ile başlar, ağ elverdikçe yükselir;
  internet yetmezse kalite (bit hızı) kendiliğinden düşer, bağlantı düzelince geri çıkar.
- **Yayın sesi bozmaz:** Bit hızı yalnızca kayba değil **gecikmeye** de bakılarak ayarlanır. Ev modemleri hat
  dolunca paketleri atmadan önce yüzlerce ms biriktirir; o zaman aynı hattan giden **konuşma sesi** de bu
  kuyrukta bekler ve “ping yüksekmiş gibi” takılır. Artık yol üzerinde kuyruk birikmeye başlar başlamaz yayın
  hızı düşürülür, hat dolmaz. (Test: 12 Mbps hat + 1 sn tamponlu modem, 4K60 yayın: konuşmanın gidiş-dönüş
  süresi ortanca ~20 ms kaldı.)
- **Oyun yayını donmaz:** Hızlı değişen oyun görüntüsünde kodlayıcı istenen bit hızının birkaç katını üretebilir.
  Eskiden gönderim kuyruğu taşınca kuyruk boşaltılıp anahtar kare isteniyordu; anahtar kare en büyük kare olduğu
  için kuyruk yine taşıyor, bit hızı en alta iniyor ve yayın 0 FPS'ye kilitleniyordu. Artık kuyruk doluyken yeni
  kare kodlanmaz, bekletilir: hat yetmezse yalnızca kare hızı düşer. (Test: tam ekran oyun benzetimi, 1080p120:
  izleyiciye önce 0 kare/sn ulaşıyordu, şimdi 60.)
- **Tepside ve oyundayken:** Windows görünmeyen ya da arka plandaki uygulamaları yavaşlatabiliyor. Ses iş
  parçacıkları Windows'un ses sınıfında (MMCSS) çalışır, uygulama verimlilik kısıtlamasından muaftır, yayın ekran
  kartında yüksek önceliklidir. Linux'ta ses ve yayın iş parçacıkları, yaygın masaüstlerinde ses sunucusuyla birlikte
  kurulan RealtimeKit'ten (`rtkit`) daha yüksek işlemci önceliği alır; bu hizmet yoksa normal öncelikle çalışırlar.
- **Görüntü başka bir üye üzerinden aktarılmaz.** İzleyici yayıncıya doğrudan bağlanamıyorsa (bazı modemler),
  görüntü gelmez ve pencere bunu söyler; ses/sohbet aracı üzerinden sürer. Eskiden görüntü aracı üyenin
  internetinden geçiyordu ve onun sesini bozuyordu. Dosya aktarımı da aracı başına ~1,5 Mbps ile sınırlı. Yalnızca **İzle**'ye basmış kişilere gönderilir; kimse izlemiyorsa
  hiç kodlama yapılmaz (ekran kartı boşta kalır).
- **Bilgisayar sesi:** Bilgisayarda çalan her şey (oyun, video, müzik) yayına girer, **görüşmedeki konuşmalar
  hariç** (uygulamanın kendi sesi yakalanmaz, yankı olmaz). Windows 10 2004 ya da üstü gerekir.
  İzleyicide yayın sesi konuşmalarla karışır; pencerede ayrıca ayarlanır.
- **Görev Yöneticisi'nde GPU %0 görünüyorsa:** Görev Yöneticisi ekran kartı grafiğinde varsayılan olarak “3D”
  motorunu gösterir. Görüntü kodlama/çözme ayrı motorlarda yapılır: grafik başlığına tıklayıp **Video Encode**
  ya da **Video Decode** seçin (Intel kartlarda kodlama da “Video Decode” grafiğinde görünür). İzleyicideki
  çözme bu uygulamada değil **Microsoft Edge WebView2** işleminde görünür. İzleme penceresinin üst çubuğu çözmenin
  nerede yapıldığını yazar (“ekran kartı” ya da “işlemci”). Bu bilgisayarda 1080p120 kodlarken ölçülen:
  Video Decode motoru ~%35, Video Processing ~%16, 3D yalnızca ~%4.
- Yayın izlerken ekran kendiliğinden kapanmaz (Linux'ta masaüstünün buna izin vermesi gerekir: GNOME ve KDE Plasma verir).
- Gecikme iyi bir ağda yaklaşık 100–200 ms. Kayıp olursa eksik parçalar yeniden istenir; kurtarılamazsa izleyici
  bir anahtar kare ister ve görüntü kısa bir duraklamayla toparlanır (bozuk/yeşil görüntü gösterilmez).

**Nasıl çalışıyor?** Windows Graphics Capture ekranı (fare imleci dahil) ekran kartı belleğine yakalar →
Direct3D 11 video işlemcisi görüntüyü NV12'ye çevirip ölçekler → Media Foundation üzerinden **donanım H.264, HEVC ya
da AV1** kodlayıcı (sıkıştırmayı yayıncı çözünürlük ve kare hızının yanından seçer, varsayılanı H.264'tür ve her
çözünürlükte o kullanılır; HEVC ve AV1 aynı görüntü için %25 daha az veri harcar. Seçilen biçimi çözemeyen izleyici
yayını göremez ve yayıncıya söylenir; ekran kartı o biçimi kodlayamıyorsa yayın başlamaz, kendiliğinden başka biçime
geçilmez; düşük gecikme, B karesiz; Intel'de tepe sınırlı değişken bit hızı, çünkü Quick Sync sabit bit hızı
kipinde hız değişikliğini uygulamıyor) → kare 1120 baytlık parçalara bölünür ve bit hızının 1,25 katıyla
düzgün aralıklarla (pacing, en fazla ~5 ms'lik yığın) gönderilir. Görüntü hiç işlemciye inmez. Her parçada
gönderim anı vardır; izleyici yolun en kısa gecikmesine göre ne kadar fazladan beklendiğini (kuyruk gecikmesi)
ve kaybı 250 ms'de bir bildirir; yayıncı en kötü izleyiciye göre bit hızını ayarlar (kuyruk 60 ms'yi geçerse
düşür, 35 ms'nin altında ve kayıp yoksa yavaşça artır). Eksik parçalar NACK ile istenir.
İzleme penceresi kareleri paylaşılan bellekten alır, WebView2'nin **WebCodecs** çözücüsüyle ekran kartında çözer ve bir
video öğesinde gösterir; böylece görüntü ekrana kartın 3D motoru kullanılmadan gelir. Bu pencere, ana pencereden
farklı olarak ekran kartı açık ayrı bir WebView2 ortamında çalışır. Bilgisayar sesi WASAPI *process loopback*
(uygulamanın işlem ağacı hariç) ile alınır, Opus ile stereo (128 kbps; Ghost odalarında 96 kbps) kodlanıp yalnızca izleyenlere gider. Kimse izlemezken ekran hiç
yakalanmaz ve kodlanmaz. Düzenli anahtar kare yoktur, yalnızca izleyiciye gerektiğinde gönderilir; böylece görüntü
birkaç saniyede bir bulanıklaşmaz.

Bu bilgisayarda ölçülen: Intel Iris Xe (Quick Sync) ile 1920×1080 60 ve 120 FPS kodlama (120 FPS'de 355/355
kare iletildi), yayına başlama ~0,6 sn; Quick Sync 2560×1440 ve 3840×2160 120 FPS'yi de kabul ediyor.

## Bire bir görüşme (bağlantı koduyla, eski usul)

Arayüzde: **Doğrudan** sekmesi → *Sunucusuz bağlantı (IP koduyla)*. Buluşma sunucusu kullanmaz, yalnızca STUN.

1. İkiniz de **kulaklık takın** ve `GOS.exe`'ye **çift tıklayın**. (Aşağıdaki adımlar komut satırı sürümü
   `mokoko-cli.exe` için yazıldı; arayüzde aynısını düğmelerle yaparsınız: kodu kopyala, arkadaşının kodunu ve parolayı yaz, *Bağlan*.)
   (Windows "tanınmayan uygulama" derse: *Ek bilgi → Yine de çalıştır*.)
2. Program internet adresinizi bulur ve size bir **bağlantı kodu** gösterir:
   ```
     ┌────────────────────────────────────────────────┐
     │  SENİN BAĞLANTI KODUN:  188.132.140.189:30636  │
     └────────────────────────────────────────────────┘
     (Panoya kopyalandı — arkadaşına yapıştırıp gönder.)
   ```
3. Kodlarınızı birbirinize gönderin (WhatsApp, SMS…). Kod zaten panoda, sadece yapıştırın.
4. Programa **arkadaşınızın** kodunu yapıştırıp Enter'a basın.
5. Bir **ortak parola** yazın. İkiniz de aynı parolayı yazmalısınız. Ses bununla uçtan uca şifrelenir.
6. Birkaç saniye içinde `✅ Bağlantı kuruldu` yazar. Konuşabilirsiniz.

Windows Güvenlik Duvarı izin isterse **İzin ver** deyin.

Görüşme sırasında:
- **Enter**: mikrofonu sustur / aç
- **+ ve Enter**: hoparlör sesini artır (`+++` üç kademe), **- ve Enter**: azalt
- **e + Enter**: sıradaki ses efekti (ya da efekt adı + Enter, ör. `robot`)
- **q + Enter**: çıkış

**Önemli:**
- Program açık kalırken kodunuz değişmez. **Programı kapatıp açarsanız kod değişebilir**, o zaman yeniden paylaşın.
- Program her iki kodu da girmenizi bekler. İkiniz de birbirinin kodunu girene kadar bağlantı kurulmaz. Bu normaldir.

### Nasıl çalışıyor?

Program açılışta herkese açık STUN sunucularına (Google, Cloudflare) sorarak modeminizin sizi internete
hangi adres:port ile çıkardığını öğrenir. Bu sunucular yalnızca adresinizi söyler, **ses onlardan geçmez**.
Kodları girdikten sonra iki program aynı anda birbirine paket gönderir. Böylece iki modem de bu trafiği
"içeriden başlatılmış" sayıp geçirir (**UDP hole punching**). Ses doğrudan iki bilgisayar arasında akar.

Program açılışta ağınızın buna uygun olup olmadığını da söyler:
- `✅ Uygun`: doğrudan bağlantı büyük ihtimalle kurulur (çoğu ev interneti).
- `⚠ simetrik NAT`: modeminiz ya da operatörünüz her hedefe farklı port veriyor. Arkadaşınızın ağı
  uygunsa yine çalışabilir. İkinizde de böyleyse doğrudan bağlantı kurulamaz.

### Bağlanamazsanız

| Durum | Çözüm |
|---|---|
| İkiniz de kodu girdiniz ama 20–30 sn'de bağlanmadı | İkiniz de programı kapatıp açın ve **yeni** kodları paylaşın |
| Biriniz telefonun mobil verisine (hotspot) bağlı | Mobil operatörler genelde simetrik NAT/CGNAT kullanır. Ev Wi-Fi'ından deneyin |
| Açılışta `⚠ simetrik NAT` çıkıyor | O kişinin modeminde UDP portunu yönlendirin (aşağıda) |

**Port yönlendirme (son çare):** Modem arayüzünden (genelde `192.168.1.1`) UDP **5000** portunu kendi
bilgisayarınıza yönlendirin. Arkadaşınız sizin kodunuzdaki IP'yi `:5000` ile girer
(ör. `188.132.140.189:5000`). Siz de onun kodunu normal şekilde girersiniz.

## Kendi kendine test

```powershell
.\target\release\mokoko-cli.exe --test --sifre deneme --kayip 15
```

Sesiniz kodlanır, şifrelenir, ağdan geçip size geri çalınır. `--kayip 15` paketlerin %15'ini bilerek düşürür.

## Komut satırı kullanımı (isteğe bağlı)

Kod ve parolayı komut satırından da verebilirsiniz:

```powershell
mokoko-cli.exe --hedef 85.102.33.4:51234 --sifre "ortak-parola"
```

### Tüm seçenekler

| Seçenek | Varsayılan | Açıklama |
|---|---|---|
| `-o, --oda` | — | Oda adı (8 kişiye kadar). Parola `--sifre` ile |
| `-a, --ad` | — | Odada diğerlerine görünen adın |
| `-p, --port` | 5000 (doluysa rastgele) | Yerel UDP portu |
| `-k, --hedef` | — | Karşı taraf `IP:PORT`. Verilmezse etkileşimli mod açılır |
| `-s, --sifre` | — | Ortak parola (verilmezse etkileşimli modda sorulur) |
| `-b, --bitrate` | 40 | kbps. 24 iyi, 32–48 çok iyi, 64+ müzik için |
| `-g, --gecikme` | 60 | Başlangıç jitter tamponu (ms). Kendini ayarlar |
| `--gurultu-kapali` | — | Gürültü bastırmayı (DeepFilterNet3) kapatır (ör. müzik çalarken) |
| `--yanki-kapali` | — | Yankı engellemeyi kapatır |
| `--agc-kapali` | — | Otomatik mikrofon kazancını kapatır |
| `--ses` | 100 | Hoparlör ses düzeyi (%), 0–800 |
| `--giris`, `--cikis` | varsayılan | Cihaz adının bir parçası, ör. `--giris "USB"` |
| `--cihazlar` | — | Ses cihazlarını listeler |
| `-e, --efekt` | orijinal | Ses efekti: `orijinal, kadin, erkek, sincap, dev, iblis, cyborg, robot, uzayli, hayalet, telsiz, magara, retro, ozel` |
| `--perde`, `--tini` | 0 | `ozel` efektinde perde (−12..12) ve tını (−8..8), yarım ton |
| `--test` | — | Yankı testi (kendi kendine) |
| `--kayip` | 0 | Test için yapay paket kaybı yüzdesi |

## Mimari

```
Mikrofon ─► halka tampon ─► 48 kHz'e dönüştür ─► yankı engelleme ─► DeepFilterNet3 ─► AGC ─► ses efekti ─► Opus kodla ─► [şifrele] ─► UDP, odadaki herkese ──┐
                                                                                                                                          │
Hoparlör ◄─ halka tampon ◄─ cihaz hızına dönüştür ◄─ karıştır ◄─ kişi başına: Opus çöz / PLC ◄─ jitter ◄─ [çöz] ◄─────────────────────────┘
```

Paketler (şifrelemenin içinde) `[tür:1][gönderen kimliği:8][…]` biçimindedir. Türler: 1 ses, 2 ping
(adı ve doğrudan ulaşabildiği kişileri taşır), 3 pong, 4 aktar, 5 aktarıldı, 6 ayrıldım; sohbet: 7 mesaj,
8 mesaj onayı, 9 dosya parçası isteği, 10 dosya parçası, 11 dosya artık yok; ekran paylaşımı: 21 yayının bilgisayar
sesi, 22 yayın bilgisi, 23 izliyorum/bıraktım, 24 görüntü parçası (gönderim anıyla), 25 eksik parça isteği
(NACK), 26 kayıp + kuyruk gecikmesi bildirimi / anahtar kare isteği; 27 "sesin yedek kopyasını da yolla" evet/hayır; 28 kullanıcı görselleri. (16–20 önceki yayın biçimiydi; artık
kullanılmıyor, eski sürümlerle yayın paylaşılamaz.) Eski sürümler bilmedikleri türleri yok sayar.

- `src/engine.rs`: ses motoru (kişi tablosu, mesh gönderim, aktarma, kişi başı jitter/çözücü, karıştırma, istatistikler). CLI ve arayüz bunu kullanır
- `src/portre.rs`: görüşmedekilerin kullanıcı görselleri (duyuru, parçaların istenmesi, denetim)
- `src/room.rs`: oda — anahtar türetme, buluşma, "oda dolu" denetimi, adres duyurusu
- `src/signal.rs`: elle yazılmış küçük MQTT 3.1.1 istemcisi (buluşma; üç sunucuya birden bağlanır)
- `src/saat.rs`: beklerken kullanılan saat; cihaz uyurken de işler
- `src/ekip.rs`: ekipler — davet kodu, imzalı üye listesi ve çevrimiçi durumu, çaldırma
- `src/hat.rs`: doğrudan arama — GOS kimliği, şifreli çalma mesajları, arama geçmişi
- `src/kasa.rs`: şifreli veri dosyası, dışa ve içe aktarma, üstüne yazarak silme
- `src/gecmis.rs`: diskteki şifreli sohbet geçmişi
- `src/chat.rs`: sohbet — güvenilir mesajlar (onay/yeniden gönderme), alıcı güdümlü dosya aktarımı, SHA-256 doğrulama
- `src/tor.rs`: Ghost modu — Tor (Arti) gizli hizmeti ve istemcisi, yerel UDP köprüsü, sabit hızlı dolgu
- `src/video/`: ekran paylaşımı — `transport.rs` (parçalama, hızlı gönderim, NACK, bit hızı denetimi, sıralı teslim),
  `gpu.rs` (ekranlar, Direct3D 11, NV12 dönüşümü), `capture.rs` (Windows Graphics Capture), `encoder.rs`
  (Media Foundation donanım H.264 / HEVC / AV1), `pipeline.rs` (yakala → dönüştür → kodla → gönder), `loopback.rs` (bilgisayar sesi), `anlik.rs` (ekran görüntüsü), `kayit.rs` (MP4'e ekran kaydı),
  `pencere.rs` (paylaşılabilecek pencereler),
  `mod.rs` (`VideoHub`: kim yayında, kim izliyor)
- `src/main.rs`: komut satırı sürümü
- `gui/`: Tauri arayüzü (`src/lib.rs` komutlar, `src/guncelle.rs` güncelleme, `src/sponsor.rs` imzalı sponsor listesi, `src/imza.rs` güncelleme imzası, `src/uyku.rs` tepside uyutma, `src/ekip.rs` çalma penceresi, `src/veri.rs` kullanıcının veri dosyası, `src/gecmis.rs` sohbet geçmişinin yazılması, `src/otobaslat.rs` Windows ile başlama, `src/yayin.rs` ekran paylaşımı komutları, `src/anlik.rs` ekran görüntüsü ve kayıt kısayolları, `ui/` HTML/CSS/JS;
  `ui/izle.*` yayın izleme penceresi, `ui/i18n.js` çeviriler)
- `gui/android/`: Android projesi: Kotlin tarafı (`Kopru.kt` Rust ile köprü, arka plan hizmeti, bildirimler, gelen çağrı ekranı, ses yolu, ekran yakalama ve kayıt, yayın izleyicisi `Goruntu.kt`, beklerken telefonun uyumasını sağlayan nabız `Nabiz.kt`); öbür ucu `gui/src/android.rs` (izleyicininki `gui/src/sahne_android.rs`); APK'yı `derle.sh` derler
- `src/audio.rs`: mikrofon/hoparlör (cpal, WASAPI), mono mikrofon, stereo çıkış
- `src/codec.rs`: Opus kodlayıcı/çözücü ayarları
- `src/jitter.rs`: uyarlanabilir jitter tamponu, yedekten kurtarma
- `src/esnek.rs`: sesi perdesini değiştirmeden kısaltma/uzatma (gecikme ayarı)
- `src/plc.rs`: paket kaybı gizleme (perde tekrarı + yumuşak geçişler)
- `src/agc.rs`: otomatik kazanç kontrolü ve yumuşak sınırlayıcı
- `src/cue.rs`: uygulama sesleri (kodla üretilen bildirim sesleri; görüşmenin hoparlör karışımına eklenir)
- `src/fon.rs`: fon müziğinin hoparlör çıkışı (müziği `gui/src/muzik.rs` çözer ve karıştırır)
- `src/voice/`: ses değiştirici — `psola.rs` (darbe hizalı, hedef perdeli TD-PSOLA), `pitch.rs` (perde bulucu),
  `vocoder.rs` (LPC ses kodlayıcı: robot, 8-bit, fısıltı), `fx.rs` (filtre, FDN yankı, telsiz susturucusu…), `mod.rs` (efekt tarifleri)
- `src/yanki.rs`: yankı engelleme: mikrofon ve hoparlör saatlerini eşitleme, frekans bölgesinde parçalı blok Kalman
  süzgeci, kalan yankı bastırıcı
- `src/dfn.rs`, `src/denoise.rs`: DeepFilterNet3 gürültü bastırma (lisansı `lisanslar/` klasöründe). Ağı, 8 bitlik
  ağırlıklarla çalışan kendi kodumuz yürütür: konuşma kalitesi asılla aynı (0,2 dB içinde), işlemci yükü yaklaşık
  dörtte biri. Oda gürültüsünün üstünde ses yokken uyur. `src/dfn3ll.bin`, yayımlanmış modelden
  `araclar/gurultu_modeli.py` ile üretilir
- `paketle.ps1`: derleyip gönderilecek klasörü hazırlar
- `src/resample.rs`: pencerelenmiş sinc örnekleme hızı dönüştürücü (bozulma −70 dB'nin altında)
- `src/crypto.rs`: parola → anahtar, oda adı + parola → ses / buluşma anahtarı ve konu, ChaCha20-Poly1305
- `src/keyring.rs`: görüşmeye özel anahtarlar (X25519 + HKDF, gönderici anahtarları, yenileme), güvenlik kodu
- `src/stun.rs`: dış adres bulma (STUN) ve NAT türü tespiti

Ses geri çağırmaları kilitsiz halka tamponlarla çalışır. Bu sayede ağ veya kodlama yavaşlasa da ses takılmaz.

## Bilinen sınırlamalar

- Yankı engelleme yalnızca uygulamanın çaldığı sesi siler, başka programlarınkini (oyun, müzik) silmez. Hoparlör çok
  yüksekken iki taraf aynı anda konuşursa biraz yankı kalabilir. En temiz ses her zaman kulaklıkla olur.
- Parolasız modda paketler şifrelenmez. İnternet üzerinden her zaman `--sifre` kullanın.
  Parola Argon2id ile türetilir (deneme başına 64 MB / Ghost'ta 256 MB bellek), yine de kısa ve tahmin
  edilebilir parolalar seçmeyin: parolayı bilen herkes odaya girebilir.
- Oda en fazla 8 kişidir. Herkes herkese ayrı gönderdiği için (mesh) yükleme hızı kişi sayısıyla artar
  (8 kişide en çok ~0,8 Mbps, ev interneti için sorun değil).
- Ekran paylaşımında da yayıncı her izleyiciye ayrı gönderir: yüksek kalitede birden çok izleyici, yüksek
  yükleme hızı ister (yukarıdaki tablo). Windows'ta paylaşım, donanım H.264 kodlayıcısı olan bir
  ekran kartı ister (son ~10 yılın Intel/NVIDIA/AMD kartları); Linux işlemciyle de kodlayabilir. HEVC sıkıştırma için donanım HEVC
  kodlayıcısı, izleyicide de HEVC çözme gerekir (Windows'ta yoksa Microsoft Store'daki ücretsiz "HEVC Video
  Uzantıları"). AV1 sıkıştırma için AV1 kodlayabilen yeni bir kart gerekir (NVIDIA RTX 40, AMD RX 7000, Intel Arc ya
  da Core Ultra); ekran kartı AV1 çözemeyen izleyicide görüntüyü işlemci çözer
  (Linux'taki farklar: [Screen sharing on Linux](README.md#screen-sharing-on-linux)).
- Odada buluşma için TCP 1883 (MQTT) dışarı açık olmalı. Bazı kurum/okul ağları bunu engeller; o zaman
  *Sunucusuz bağlantı (IP koduyla)* çalışır. Buluşma sunucuları ücretsiz, herkese açık hizmetlerdir; kapanırlarsa
  yalnızca oda modu etkilenir.
- Ekipler için de TCP 1883 gerekir. Çaldırılabilmen için GOS çalışıyor olmalı (simge alanında durması yeter). Davet kodunu bilen
  herkes ekibe girebilir ve üye çıkarma henüz yok: kod sızarsa yeni ekip kur. Bilgisayarın elektriği ya da bağlantısı
  kesilirse 2,5 dakikaya kadar (arkada bekleyen bir telefon 9 dakikaya kadar) çevrimiçi görünmeye devam eder. Özel (exclusive) tam ekran oyunlar çalma penceresini
  örtebilir; zil yine duyulur.
- `unsafe-libopus`'un (libopus'un C'den Rust'a otomatik çevirisi) **yerleşik PLC ve FEC'i hatalıdır**:
  kayıp karede sinyali tam ölçeğe fırlatıp hoparlörde patlamaya yol açıyordu (ölçüldü). Bu yüzden bu iki
  özellik kapalı. Yerine uygulama düzeyinde yedekleme ve `src/plc.rs`'deki kendi gizleyicimiz kullanılıyor.

## Durum satırı

```
📶 RTT 32 ms | kayıp %3.1 (yedekten kurtarılan 41, tahmin edilen 2) | geç 0 | tampon 60 ms (hedef 60 ms) | boşalma 0
   🎤 mikrofonun -34 dB | otomatik kazanç +16 dB | 🔊 hoparlör %100
```

- **yedekten kurtarılan**: kaybolan ama bir sonraki paketteki kopyadan kayıpsız geri getirilen kareler
- **tahmin edilen**: art arda kaybolduğu için PLC ile doldurulan kareler
- **geç**: jitter tamponuna yetişemeyen paketler. Artıyorsa tampon kendini büyütür
- **boşalma**: hoparlöre zamanında ses yetişmediği an sayısı. Sürekli artıyorsa bilgisayar fazla yükte demektir
- **mikrofonun … dB**: konuşurken mikrofonunuzun ham seviyesi. -45 dB'nin altındaysa Windows'ta
  *Ayarlar → Sistem → Ses → Giriş* altından mikrofon seviyesini artırın. AGC en fazla +30 dB yükseltebilir.
- **otomatik kazanç**: AGC'nin şu an uyguladığı yükseltme

### Ses az geliyorsa

- **Karşı tarafın sesi kısıksa:** AGC karşı tarafın programında çalışır. Yani **arkadaşınızın da güncel
  `mokoko-cli.exe` ya da `GOS.exe` kullanması gerekir**. Hemen ek ses için kendi tarafınızda `+` ve Enter'a basın.
- Arkadaşınızın durum satırında mikrofon seviyesi -45 dB'nin altındaysa Windows mikrofon seviyesini artırmalı.

## Sponsorlar: Hayaleti Özgür Bırakanlar

GOS'ta reklam yok, ücret yok, hesap yok. Bunu böyle tutmaya yardım eden sponsorlarımız:

<!--SPONSORLAR-->
<table align="center"><tr>
<td align="center" width="33%"><a href="https://www.instagram.com/gul.hali/"><img src="sponsorlar/readme/altin-43bfbc1a6d.png" width="120" alt="Gül Halı Perde"></a><br><b>Gül Halı Perde</b><br><sub>ALTIN SPONSOR</sub></td>
<td align="center" width="33%"><a href="https://steamcommunity.com/profiles/76561198594984961"><img src="sponsorlar/readme/gumus-6d75b771c4.png" width="100" alt="Loop Guy"></a><br><b>Loop Guy</b><br><sub>GÜMÜŞ SPONSOR</sub></td>
<td align="center" width="33%"><a href="https://github.com/50cr4735"><img src="sponsorlar/readme/bronz-e15757278e.png" width="84" alt="50cr4735"></a><br><b>50cr4735</b><br><sub>BRONZ SPONSOR</sub></td>
</tr></table>
<!--/SPONSORLAR-->

Bütün sponsorlar [SPONSORS.md](SPONSORS.md) sayfasında. Uygulamada giriş ekranının üstündeki **Hayaleti Özgür Bırakanlar**'a
bas. GOS'a sponsor olmak mı istiyorsun? [Bir konu aç](https://github.com/50cr4735/ghost-of-50cr4735/issues/new?title=Sponsorship).

Uygulama sponsor listesini parşömen açılınca bu deponun `sponsorlar/` klasöründen alır (en fazla 6 saatte bir, Ghost
modunda asla); böylece sponsorlar yeni sürüm çıkmadan değişebilir. Liste güncellemelerle aynı anahtarla imzalıdır ve
uygulama imzasız hiçbir şeyi göstermez; liste alınırken GitHub IP adresini görür.
**Geliştirici için:** `sponsorlar\liste.txt` dosyasını düzenle, görselleri `sponsorlar\kaynak\` klasörüne koy ve
`.\sponsor.ps1` çalıştır. Betik görselleri küçültür, listeyi imzalar, bu tabloyu ve `SPONSORS.md`'yi günceller, sorduktan
sonra gönderir.

## Lisans

Bu proje **MIT lisansı** ile dağıtılır (ayrıntılar `LICENSE` dosyasında): kodu kullanabilir, değiştirebilir,
dağıtabilir ve ticari işlerde kullanabilirsin; tek koşul telif ve lisans metnini korumaktır. Yazılım "olduğu gibi"
verilir, hiçbir garanti yoktur.

Kullanılan üçüncü taraf bileşenlerin kendi lisansları vardır; gürültü bastırma için gömülü DeepFilterNet3'ün
lisansları `lisanslar/` klasöründedir. AI ses motoru, Project Beatrice'in MIT lisanslı eğitim aracındaki ağların sıfırdan
yazılmış hâlidir (`lisanslar/Beatrice-Trainer-LICENSE-MIT.txt`). RVC ağı, MIT lisanslı RVC projesindekinin yeniden yazımıdır; isteğe bağlı RVC desteğinde
ONNX Runtime ve ContentVec (MIT), RMVPE (Apache-2.0) ile Microsoft DirectML, Linux'ta onun yerine ONNX Runtime'ın WebGPU eklentisi (MIT) bulunur (lisansları `lisanslar/` klasöründe ve indirilen pakettedir).
