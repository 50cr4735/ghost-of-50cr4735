<p align="center">
<a href="README.md"><img src="docs/img/lang/en.webp" width="94" alt="English"></a>
<a href="README.tr.md"><img src="docs/img/lang/tr-on.webp" width="94" alt="Türkçe"></a>
<a href="README.de.md"><img src="docs/img/lang/de.webp" width="94" alt="Deutsch"></a>
<a href="README.ru.md"><img src="docs/img/lang/ru.webp" width="94" alt="Русский"></a>
<a href="README.zh.md"><img src="docs/img/lang/zh.webp" width="94" alt="中文"></a>
</p>

<p align="center">
<a href="#download"><picture>
<source media="(prefers-reduced-motion: reduce)" srcset="docs/img/hero-still.webp">
<img src="docs/img/hero.webp" width="100%" alt="Canlandırma: taş bir büst Ghost of 50cr4735 hayaletine dönüşürken resmin içinden bir ses dalgası geçiyor">
</picture></a>
</p>

<h1 align="center">Konuş. Yazış. Paylaş.<br>Aranızda kalsın.</h1>

<p align="center">
<b>GOS</b> (Ghost of 50cr4735) sesli ve görüntülü görüşme, yazışma ve ekran paylaşımı için ücretsiz, açık kaynaklı bir uygulamadır.<br>Sesin, görüntün, dosyaların ve ekranın uçtan uca şifreli olarak doğrudan cihazdan cihaza gider.<br><b>Hesap yok. Reklam yok. Kendi sunucumuz yok.</b>
</p>

<p align="center">
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe"><img src="docs/img/btn-windows.webp" width="200" alt="Windows 10 ve 11 için indir (GOS.exe, kurulum gerekmez)"></a>
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe"><img src="docs/img/btn-setup.webp" width="200" alt="Windows kurulum dosyasını indir (GOS-Setup.exe)"></a>
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage"><img src="docs/img/btn-linux.webp" width="200" alt="Linux için indir (AppImage)"></a>
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk"><img src="docs/img/btn-android.webp" width="200" alt="Android 9 ve üstü için indir (GOS.apk)"></a>
</p>

<p align="center">
<sub>Ücretsiz ve açık kaynak (MIT) &nbsp;·&nbsp; <a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest">.deb paketi ve tüm sürümler</a> &nbsp;·&nbsp; <a href="#download">ilk açılışta neler sorulur?</a></sub>
</p>

<p align="center">
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest"><img src="https://img.shields.io/github/v/release/50cr4735/ghost-of-50cr4735?style=flat-square&label=s%C3%BCr%C3%BCm&labelColor=0b1f1c&color=12b8a6" alt="sürüm"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/lisans-MIT-2f8f6b?style=flat-square&labelColor=0b1f1c" alt="lisans: MIT"></a>
<a href="#how"><img src="https://img.shields.io/badge/%C5%9Fifreleme-u%C3%A7tan%20uca-1c7ed6?style=flat-square&labelColor=0b1f1c" alt="şifreleme: uçtan uca"></a>
<a href="docs/technical.tr.md#architecture"><img src="https://img.shields.io/badge/yap%C4%B1ld%C4%B1%C4%9F%C4%B1%20dil-Rust-b7410e?style=flat-square&labelColor=0b1f1c&logo=rust" alt="yapıldığı dil: Rust"></a>
<a href="#faq"><img src="https://img.shields.io/badge/hesap%20%C2%B7%20reklam-yok-c92a2a?style=flat-square&labelColor=0b1f1c" alt="hesap · reklam: yok"></a>
</p>

<p align="center">
<a href="#rooms">Odalar</a> ·
<a href="#calls">Aramalar</a> ·
<a href="#video">Görüntülü arama</a> ·
<a href="#screen">Ekran paylaşımı</a> ·
<a href="#chat">Sohbet</a> ·
<a href="#voices">Sesler</a> ·
<a href="#ghost">Ghost modu</a> ·
<a href="#android">Android</a> ·
<a href="#data">Verilerin</a> ·
<a href="#download">İndir</a> ·
<a href="#faq">Sorular</a>
</p>

<p align="center">
<a href="docs/img/tr/showcase.webp"><picture>
<source media="(prefers-reduced-motion: reduce)" srcset="docs/img/tr/showcase-still.webp">
<img src="docs/img/tr/showcase.webp" width="100%" alt="GOS kullanımda: beş kişilik oda görüşmesi, paylaşılan ekranda bir yarış oyunu, telefonda sohbet ve gelen bir çağrı">
</picture></a>
</p>

<p align="center">
<img src="docs/img/tr/numbers.webp" width="100%" alt="Sayılarla GOS: odada 8 kişi, 4K 120 FPS'ye kadar ekran paylaşımı, 8 GB'a kadar dosya, 14 ses efekti, Ghost modunda 6 Tor düğümü, 0 hesap ve reklam">
</p>

<h2 align="center"><a id="start"></a>Bir dakikada hazır</h2>

<p align="center">
Üyelik yok, telefon numarası yok, e-posta adresi yok. GOS'u aç, adını yaz, modunu seç. Sonra arkadaşlarınla kararlaştırdığınız ad ve parolayla buluşun.
</p>

<p align="center">
<img src="docs/img/tr/steps.webp" width="100%" alt="Üç adım: adını yaz, modunu seç, arkadaşlarınla buluş">
</p>

<h2 align="center"><a id="rooms"></a>Buluşma Noktası, odalar ve ekipler</h2>

<p align="center">
Bir ad ve parolayla <b>8 kişiye kadar</b> bir araya gelin. <b>Buluşma Noktası</b>'nda herkes eşittir, <b>Oda Kur</b> ile açtığın odayı ise sen yönetirsin. Ya da bir <b>ekip</b> kur: davet kodunu bir kez paylaşırsın; sonrasında kimin çevrimiçi olduğunu görür, birbirinizi tek tıkla çaldırırsınız.
</p>

<p align="center">
<img src="docs/img/tr/rooms.webp" width="100%" alt="Ekip listesi ve yanında kuran kişinin yönettiği bir oda: Herkes için sustur ve Odadan çıkar düğmeleri; önde çaldıran bir ekip arkadaşı">
</p>

- **Kurduğun oda senin elinde:** birini herkes için susturabilir, odadan çıkarabilir ya da odayı kilitleyebilirsin.
- **Bütün ekibi bir kerede çaldır.** GOS yalnızca simge alanında dururken de çalar.
- **Ekip sohbeti hep açık:** görüşmede olsun olmasın herkes yazar. GOS'u kapalı olanlar, açınca okur.
- **Herkesin ses kaydırıcısı ayrıdır,** GOS bıraktığın yeri hatırlar.
- **İki kişi doğrudan bağlanamıyor mu?** Sesi odadaki başka biri kendiliğinden aktarır.

<h2 align="center"><a id="calls"></a>Doğrudan aramalar</h2>

<p align="center">
Herkesin telefon numarası gibi çalışan bir <b>GOS kimliği</b> vardır. Kendininkini güvendiğin kişilere ver, onlarınkini istediğin adla kaydet; sonra tek tıkla ara ya da yaz.
</p>

<p align="center">
<img src="docs/img/tr/calls.webp" width="100%" alt="GOS kimliğin ve kişilerin, telefonda gelen arama ve bir kişiyle yazışma">
</p>

- **Telefon gibi çalar.** Bilgisayarda köşede küçük bir pencere açılır ve klavyeyi oyununa bırakır. Android'de arama kilit ekranında bile görünür.
- **Mesajlar seni bekler.** Yazı, sesli mesaj ya da çıkartma, ikinizde de GOS açık olduğu anda ulaşır.
- **Rahatsız etme** açıkken hiçbir şey çalmaz, cevapsız aramalar listelenir.

<h2 align="center"><a id="video"></a>Görüntülü arama</h2>

<p align="center">
Kameranı aç, arkadaşların seni görsün: doğrudan aramada, odada ya da ekipte, konuşmanın tam ortasında bile. Görüntün de sesin gibi doğrudan ve uçtan uca şifreli gider.
</p>

<p align="center">
<img src="docs/img/tr/video.webp" width="100%" alt="Dört kişilik görüntülü görüşme penceresi, yanında telefonda bire bir görüntülü arama">
</p>

- **Kamerayla ya da kamerasız aç:** görüntülü arama geldiğinde seçim senin. Sen istemeden kameran açılmaz.
- **1080p 60 FPS'ye kadar.** Hat daralınca ya da kalabalık artınca görüntü kendiliğinden küçülür, konuşman etkilenmez.
- **Bilgisayarda da telefonda da:** ön ve arka kamera arasında tek dokunuşla geç, görüntüyü tam ekran yap.

<h2 align="center"><a id="screen"></a>Ekran paylaşımı</h2>

<p align="center">
Bütün ekranını ya da tek bir pencereyi <b>4K 120 FPS</b>'ye kadar, bilgisayarın sesiyle birlikte paylaş. İşi ekran kartının video kodlayıcısı yapar, işlemci oyuna kalır.
</p>

<p align="center">
<img src="docs/img/tr/screen.webp" width="100%" alt="İzleme penceresinde paylaşılan bir ekran ve yanında paylaşım seçenekleri">
</p>

- **H.264, HEVC ya da AV1:** seçim senin; bit hızı bağlantına kendiliğinden uyar.
- **Önce sesin gelir.** Hat daralınca görüntü kısılır, konuşma değil.
- **F12 ekran görüntüsü alır, F10 ekranı kaydeder;** oyunun ortasında bile. Çözünürlüğü ve kaliteyi sen seçer, sonucu tek tıkla sohbete gönderirsin.

<h2 align="center"><a id="chat"></a>Sohbet ve dosyalar</h2>

<p align="center">
Yaz, <b>sesli mesaj</b> bırak, çıkartma gönder, mesajlara emojiyle tepki ver. Görseller ve <b>8 GB'a kadar</b> dosyalar önce bir yere yüklenmeden doğrudan arkadaşlarına gider.
</p>

<p align="center">
<img src="docs/img/tr/chat.webp" width="100%" alt="Bilgisayarda ve telefonda sohbet, bir görsel ve inmekte olan bir video dosyası">
</p>

<p align="center">
<img src="docs/img/tr/stickers.webp" width="100%" alt="Sesli mesajlı ekip sohbeti, telefonda çıkartma paneli ve çıkartma yapma penceresi">
</p>

- **Kendi çıkartmanı yap:** bir resimden, GIF'ten ya da videodan; istersen üstüne yazı ve ses ekle.
- **Gizli bilgiler sende kalsın.** İstersen GOS konum, cihaz ve tarih gibi bilgileri dosyadan gönderilmeden önce siler. Ghost modunda bu baştan açıktır.
- **Görseller sohbette hemen görünür.** Ctrl+V ile yapıştır ya da dosyaları pencereye sürükle.
- **Ne gönderildiyse o ulaşır:** her dosya SHA-256 ile doğrulanır.
- **Sohbet geçmişin kendi cihazında,** şifreli durur. Neyin ne kadar saklanacağına sen karar verirsin; istersen kapatırsın.

<h2 align="center"><a id="voices"></a>Ses efektleri ve AI sesleri</h2>

<p align="center">
İblis mi, robot mu, hayalet mi? <b>14 sesten</b> birini seç, görüşmenin ortasında değiştir. Efekt senin cihazında uygulanır; arkadaşların yalnızca değişmiş sesi duyar.
</p>

<p align="center">
<img src="docs/img/tr/voices.webp" width="100%" alt="Hayalet, robot, iblis gibi efektlerin ve AI seslerinin olduğu ses efekti listesi">
</p>

- **Önce kendin dinle:** kimse duymadan sesini efektle birlikte dene.
- **Kendi AI seslerini ekle:** Beatrice 2 modelleri işlemcide yaklaşık 30 ms gecikmeyle çalışır; uygun ekran kartı olan bilgisayarlar RVC v2 modellerini de kullanabilir.
- GOS hiçbir AI sesiyle gelmez ve kendiliğinden ses indirmez.

<h2 align="center"><a id="sound"></a>Tertemiz ses</h2>

<p align="center">
Klavye tıkırtısı, vantilatör, dışarıdaki trafik: gürültü bastırma (<b>DeepFilterNet3</b>) bunları siler, geriye sesin kalır. Hoparlör kullanıyorsan yankı engelleme, hoparlörden çıkanı öğrenip mikrofonundan çıkarır.
</p>

<p align="center">
<img src="docs/img/tr/sound.webp" width="100%" alt="Gürültü giriyor, temiz ses çıkıyor; yanında ses ayarları">
</p>

- İyi bir bağlantıda **ağızdan kulağa yaklaşık 60–100 ms.**
- **Kaybolan paketler** yedek kopyadan geri getirilir, kısık mikrofon normal seviyeye yükseltilir.
- **Her şeyi görüşme sırasında değiştir:** mikrofon, kulaklık, kalite, gürültü bastırma.

<h2 align="center"><a id="ghost"></a>Ghost modu</h2>

<p align="center">
Kimin kiminle konuştuğunu kimsenin bilmemesi gerektiğinde. Ghost modunda <b>her şey Tor ağından geçer</b>; IP adresini kimse göremez, konuştuğun kişiler bile. Tor uygulamanın içindedir, ayrıca bir şey kurman gerekmez.
</p>

<p align="center">
<img src="docs/img/tr/ghost.webp" width="100%" alt="Solda Normal, sağda Ghost olan mod seçimi ve bir Ghost odası">
</p>

| &nbsp; | Normal | Ghost |
|---|---|---|
| **Önceliği** | hız ve kalite | her şeyden önce gizlilik |
| **Bağlantı** | cihazlarınız arasında doğrudan | 6 Tor aktarıcısı üzerinden |
| **IP adresini kim görür** | görüşmedekiler ve buluşma sunucuları | **kimse** |
| **Ses gecikmesi (gidiş dönüş)** | yaklaşık 20–80 ms | yaklaşık 300–700 ms |
| **Ekran paylaşımı** | 4K 120 FPS'ye kadar | 720p 30 FPS |
| **Görüntülü arama** | 1080p 60 FPS'ye kadar | 360p 15 FPS'ye kadar |
| **Dışarıdan ne anlaşılır** | az ya da çok veri gönderdiğin | konuşsan da sussan da aynı düzenli akış |
| **Sohbet geçmişi** | istersen kendi cihazında | asla kaydedilmez |

Ghost'un yapamadıkları: seni sesinden, kameranı açarsan yüzünden de tanıyabilirler ve sesli bir görüşme saatte yaklaşık 200 MB harcar. [Kılavuz](docs/guide.tr.md#ghost) bütün sınırları açıkça anlatır.

<h2 align="center"><a id="how"></a>Nasıl çalışıyor?</h2>

<p align="center">
GOS'un kendi sunucusu yoktur. Normal modda herkese açık buluşma sunucuları cihazlarınızın birbirini bulmasını sağlar, görüşme dışında yazdıklarınızı da şifreli olarak taşır; adları, mesajları ve sesi okuyamaz. Görüşmede cihazlarınız birbiriyle doğrudan konuşur.
</p>

<p align="center">
<img src="docs/img/tr/how.webp" width="100%" alt="Çizim: Normal modda iki cihaz doğrudan konuşur, Ghost modunda görüşme altı Tor düğümünden geçer">
</p>

- **Her görüşmeye yeni anahtarlar** (X25519, ChaCha20-Poly1305); 30 dakikada bir, Ghost modunda 2 dakikada bir yenilenir.
- **Güvenlik kodu:** 12 haneyi birbirinize sesli okuyun. Aynıysa aranıza giren kimse yoktur.
- **İmzalı güncellemeler:** GOS yeni bir sürümü ancak geliştiricinin imzası varsa kurar.

<h2 align="center"><a id="android"></a>Telefonunda</h2>

<p align="center">
Aynı uygulama, aynı odalar, <b>Android 9 ve üstünde</b>. Görüntülü konuş, ekran kapalıyken konuşmayı sürdür, kilit ekranından cevapla, arkadaşlarının paylaştığını izle ve kendi ekranını paylaş.
</p>

<p align="center">
<img src="docs/img/tr/android.webp" width="100%" alt="Görüşmeyi, ses efektlerini, kişileri, Ghost modunu ve giriş ekranını gösteren beş telefon">
</p>

- **Neredeyse her şey var:** odalar, ekipler, doğrudan ve görüntülü aramalar, sohbet, dosyalar, Ghost modu, ses efektleri ve Beatrice 2 sesleri. Yalnızca RVC sesleri için bilgisayar gerekir.
- **Ekranı kaydet ya da ekran görüntüsü al,** görüşme sürerken doğrudan sohbete gönder.
- **Hep ulaşılabilirsin:** GOS arka planda sessizce bekler, arada telefonun uyumasına izin verir.

<h2 align="center"><a id="data"></a>Verilerin</h2>

<p align="center">
Adın, görselin, ekiplerin, kişilerin ve anahtarların kendi cihazındaki <b>tek bir şifreli dosyada</b> durur. Hesap olmadığı için bizde bir kopyası da yoktur.
</p>

<p align="center">
<img src="docs/img/tr/data.webp" width="100%" alt="Bilgilerini dışa aktarma, ayarlar ve Varlığını Yok Et penceresi">
</p>

- **Yeni bilgisayar mı?** Her şeyi parolayla korunan bir dosyaya aktar, orada içe aktar.
- **Varlığını Yok Et:** bir onaydan sonra GOS ekiplerinden ayrılır; bilgilerini, anahtarlarını ve sohbet geçmişini cihazdan siler.

<h2 align="center"><a id="download"></a>İndir</h2>

<p align="center">
Her sürüm bu depodaki koddan GitHub Actions ile derlenir; sürüm notlarında her dosyanın SHA-256 özeti yazar.
</p>

| Sistem | Dosya | Bilmen gereken |
|---|---|---|
| **Windows 10/11** | [GOS.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe) | Tek dosya, kurulum yok. Çift tıkla ve başla. |
| **Windows 10/11** | [GOS-Setup.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe) | GOS'u normal bir program gibi kurar (Başlat menüsü, kaldırma); yönetici izni istemez. |
| **Linux** (64 bit) | [GOS-x86_64.AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage) | Güncel dağıtımların çoğunda çalışır, kendini günceller. |
| **Ubuntu, Debian, Mint** | [.deb paketi](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest) | `sudo apt install ./GOS_<sürüm>_amd64.deb` |
| **Android 9+** (ARM64) | [GOS.apk](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk) | Bu sayfayı telefonunda aç ve dosyaya dokun. |

<details>
<summary><b>Windows: "Windows bilgisayarınızı korudu"</b></summary>

GOS ücretli bir sertifikayla imzalı olmadığı için Windows ilk açılışta uyarabilir. **Ek bilgi → Yine de çalıştır**'a tıkla. Güvenlik duvarı sorarsa **İzin ver**'i seç; yoksa görüşmeler bağlanamaz.

Kendini güncelleyebilmesi için `GOS.exe`'yi kendi klasörlerinden birine koy (ör. `Belgeler\GOS`).

</details>

<details>
<summary><b>Linux: AppImage'ı çalıştırılabilir yapmak</b></summary>

```bash
chmod +x GOS-x86_64.AppImage
./GOS-x86_64.AppImage
```

Tepsi simgesi için AppIndicator desteği gerekir (GNOME'da "AppIndicator and KStatusNotifierItem Support" eklentisi). Ekran paylaşımının X11 ve Wayland'daki farkları [kılavuzda](docs/guide.tr.md#linux).

</details>

<details>
<summary><b>Android: Play Store olmadan kurmak</b></summary>

Android bir kez tarayıcının uygulama kurmasına izin verip vermediğini sorar. GOS Play Store'da olmadığı için Play Protect de uyarabilir. Play Protect ya da banka uygulaman 2.8.0 veya daha eski bir sürüm için uyardıysa yeni dosyayı bu sayfadan indirip eskisinin üzerine kur; mesajların kalır. Kurduktan sonra bildirimlere ve kısıtlamasız pil kullanımına izin ver; yoksa aramalar geç gelebilir ya da hiç gelmeyebilir.

</details>

<h2 align="center"><a id="faq"></a>Sorular</h2>

<details>
<summary><b>Gerçekten ücretsiz mi?</b></summary>

Evet. Reklam, abonelik ve ücretli ek özellik yok. GOS, MIT lisanslı açık kaynak bir uygulamadır ve [sponsorlarıyla](#sponsors) yaşar.

</details>

<details>
<summary><b>Buluşma Noktası ile Oda Kur arasındaki fark ne?</b></summary>

Buluşma Noktası'nda kimse yönetici değildir: aynı adı ve parolayı yazan herkes girebilir, içinde biri olduğu sürece sürer. Oda Kur'da odayı bir kişi açar. Diğerlerini susturabilir, çıkarabilir ve odayı kilitleyebilir; o çıkınca oda kapanır. Ayrıntılar [kılavuzda](docs/guide.tr.md#rooms).

</details>

<details>
<summary><b>Sunucu yoksa birbirimizi nasıl buluyoruz?</b></summary>

Normal modda herkese açık buluşma sunucuları (MQTT) üzerinden. Cihazlarınız orada birbirine adreslerini içeren şifreli bir not bırakır, sonra doğrudan bağlanır. Ghost modunda oda, Tor ağında gizli bir adrestir; oda adı ve paroladan hesaplanır.

</details>

<details>
<summary><b>Biri bizi dinleyebilir mi?</b></summary>

Ses, görüntü, yazışma, dosyalar ve ekran uçtan uca şifrelidir. Ancak parolayı bilen herkes girebilir; iyi bir parola seç ya da zar düğmesiyle GOS'a ürettir. Araya kimsenin girmediğinden emin olmak için güvenlik kodunu karşılaştırın.

</details>

<details>
<summary><b>Oyunumu yavaşlatır mı?</b></summary>

Neredeyse hiç. 4 çekirdekli bir dizüstünde görüşme yaklaşık 90 MB bellek ve işlemcinin %1'i kadarını kullandı. Pencere kapalıyken GOS beklerken yaklaşık 14 MB'a iner.

</details>

<details>
<summary><b>Bağlanamıyoruz, ne yapalım?</b></summary>

Bazı okul, iş ve mobil ağlar doğrudan bağlantıyı engeller. Kılavuzda [neler deneyebileceğin](docs/guide.tr.md#trouble) yazıyor.

</details>

<details>
<summary><b>iPhone ya da Mac sürümü var mı?</b></summary>

Hayır. GOS Windows, Linux ve Android'de çalışır.

</details>

<h2 align="center"><a id="more"></a>Daha fazlası</h2>

- **[Kullanım kılavuzu](docs/guide.tr.md)**: bütün özellikler adım adım, görsellerle
- **[Teknik ayrıntılar](docs/technical.tr.md)**: şifreleme, mimari, kendin derlemek, komut satırı
- **[Sorunlar](https://github.com/50cr4735/ghost-of-50cr4735/issues)**: bir hata bildir ya da öneride bulun
- **[Sürümler](https://github.com/50cr4735/ghost-of-50cr4735/releases)**: her sürümde neler değişti

<h2 align="center"><a id="sponsors"></a>Sponsorlar: Hayaleti Özgür Bırakanlar</h2>

<p align="center">Reklam yok, ücret yok, hesap yok: bunun böyle kalmasına yardım edenler. Teşekkürler!</p>

<!--SPONSORLAR-->
<table align="center"><tr>
<td align="center" width="33%"><a href="https://www.instagram.com/gul.hali/"><img src="sponsorlar/readme/altin-43bfbc1a6d.png" width="120" alt="Gül Halı Perde"></a><br><b>Gül Halı Perde</b><br><sub>ALTIN SPONSOR</sub></td>
<td align="center" width="33%"><a href="https://steamcommunity.com/profiles/76561198594984961"><img src="sponsorlar/readme/gumus-6d75b771c4.png" width="100" alt="Loop Guy"></a><br><b>Loop Guy</b><br><sub>GÜMÜŞ SPONSOR</sub></td>
<td align="center" width="33%"><a href="https://github.com/50cr4735"><img src="sponsorlar/readme/bronz-e15757278e.png" width="84" alt="50cr4735"></a><br><b>50cr4735</b><br><sub>BRONZ SPONSOR</sub></td>
</tr></table>
<!--/SPONSORLAR-->

<p align="center">
<a href="https://github.com/50cr4735/ghost-of-50cr4735/issues/new?title=Sponsorship"><img src="docs/img/tr/sponsor.webp" width="100%" alt="Üzerinde &quot;Senin adın&quot; yazan altın, gümüş ve bronz sponsor kartları"></a>
</p>

<p align="center">Burada ve uygulamadaki altın parşömende senin de adın olsun mu? <a href="https://github.com/50cr4735/ghost-of-50cr4735/issues/new?title=Sponsorship"><b>Bir konu aç</b></a> &nbsp;·&nbsp; <a href="SPONSORS.md">Bütün sponsorlar</a></p>

<h2 align="center"><a id="license"></a>Lisans</h2>

<p align="center">
GOS <a href="LICENSE">MIT lisansıyla</a> dağıtılır: telif ve lisans metnini koruduğun sürece ticari işler dahil kullanabilir, değiştirebilir ve paylaşabilirsin. Hiçbir garanti verilmez. Üçüncü taraf parçaların lisansları <a href="lisanslar"><code>lisanslar/</code></a> klasöründedir.
</p>
