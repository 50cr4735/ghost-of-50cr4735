<p align="center">
<a href="guide.md"><img src="img/lang/en.webp" width="94" alt="English"></a>
<a href="guide.tr.md"><img src="img/lang/tr-on.webp" width="94" alt="Türkçe"></a>
<a href="guide.de.md"><img src="img/lang/de.webp" width="94" alt="Deutsch"></a>
<a href="guide.ru.md"><img src="img/lang/ru.webp" width="94" alt="Русский"></a>
<a href="guide.zh.md"><img src="img/lang/zh.webp" width="94" alt="中文"></a>
</p>

<p align="center">
<a href="../README.tr.md"><img src="img/logo.webp" width="104" alt="GOS"></a>
</p>

<h1 align="center">Kullanım kılavuzu</h1>

<p align="center">
Bütün özellikler adım adım, görsellerle.<br>Acelen mi var? GOS'u aç, adını yaz, <b>Normal</b>'i seç, arkadaşlarınla kararlaştırdığınız adı ve parolayı gir, <b>Buluşma noktasına gir</b>'e bas.
</p>

<p align="center">
<a href="../README.tr.md">Ana sayfa</a> &nbsp;·&nbsp;
<b>Kullanım kılavuzu</b> &nbsp;·&nbsp;
<a href="technical.tr.md">Teknik ayrıntılar</a>
</p>

---

<p align="center">
<a href="#install">Kurulum</a> &nbsp;·&nbsp;
<a href="#first">İlk açılış</a> &nbsp;·&nbsp;
<a href="#rooms">Buluşma Noktası ve odalar</a> &nbsp;·&nbsp;
<a href="#teams">Ekipler</a> &nbsp;·&nbsp;
<a href="#direct">Doğrudan aramalar</a> &nbsp;·&nbsp;
<a href="#video">Görüntülü arama</a> &nbsp;·&nbsp;
<a href="#chat">Sohbet</a> &nbsp;·&nbsp;
<a href="#screen">Ekran paylaşımı</a> &nbsp;·&nbsp;
<a href="#voices">Sesler</a> &nbsp;·&nbsp;
<a href="#ghost">Ghost modu</a> &nbsp;·&nbsp;
<a href="#data">Verilerin</a> &nbsp;·&nbsp;
<a href="#code">Sunucusuz bağlantı</a> &nbsp;·&nbsp;
<a href="#trouble">Bir sorun olursa</a>
</p>

## <a id="install"></a>Kurulum

### Windows 10 ve 11

**[GOS.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe)** tek bir dosyadır, kurulum gerektirmez. Kendi klasörlerinden birine (ör. `Belgeler\GOS`) koy ve çift tıkla. GOS verilerini hemen yanında tutar.

**[GOS-Setup.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe)** aynı uygulamayı yönetici izni istemeden Windows hesabına kurar. Başlat menüsüne eklenir, istersen masaüstüne kısayol koyar ve *Yüklü uygulamalar*'dan kaldırılabilir. Taşınabilir bir GOS bulursa onun verilerini kopyalamayı önerir. Kaldırırken sen istemedikçe verilerin silinmez.

- **"Windows bilgisayarınızı korudu":** GOS ücretli bir sertifikayla imzalı olmadığı için Windows ilk açılışta uyarabilir. **Ek bilgi → Yine de çalıştır**'a tıkla.
- **Güvenlik duvarı:** Windows sorarsa **İzin ver**'i seç; yoksa görüşmeler bağlanamaz.

### Linux (64 bit)

**[GOS-x86_64.AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage)** dosyasını indir, çalıştırılabilir yap ve başlat:

```bash
chmod +x GOS-x86_64.AppImage
./GOS-x86_64.AppImage
```

Windows sürümü gibi kendini günceller. Ubuntu, Debian ve Linux Mint'te bunun yerine [sürüm sayfasındaki](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest) `.deb` paketini kurabilirsin (`sudo apt install ./GOS_<sürüm>_amd64.deb`); onu güncellemek için yeni `.deb` dosyasını kurarsın. Tepsi simgesi AppIndicator desteği ister (GNOME'da "AppIndicator and KStatusNotifierItem Support" eklentisi). Ekran paylaşımındaki farklar [aşağıda](#linux).

### Android 9 ve üstü (64 bit ARM)

<p align="center">
<img src="img/tr/android.webp" width="100%" alt="Görüşmeyi, ses efektlerini, kişileri, Ghost modunu ve giriş ekranını gösteren beş telefon">
</p>

Proje sayfasını telefonunda aç, **[GOS.apk](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk)** dosyasını indir ve üzerine dokun. Chrome her APK için dosyanın zararlı olabileceğini söyleyip onay ister. Android de bir kez tarayıcının uygulama kurmasına izin verip vermediğini sorar. GOS Play Store'da olmadığı için Play Protect de uyarabilir.

Aramaların sana zamanında ulaşması için GOS'un ilk açılışta istediği izinleri ver:

- **Bildirimler.** Kapalıysa aramaları yalnızca GOS ekrandayken görürsün.
- **Kısıtlamasız pil kullanımı.** Aramalar zamanında gelir, üstelik telefon beklerken uyuyabildiği için GOS daha az pil harcar.
- **Otomatik başlatma,** bu ayarı olan telefonlarda (Honor ve Huawei'de adı *Uygulama başlatma*). GOS seni oraya götürür.

Bilgisayardan farklı olanlar:

- Sana ulaşılabilmesi için GOS arka planda bağlı kalır, Android de bunun için sessiz bir bildirim gösterir. Telefon yeniden başlarsa, kilidini açtığın anda GOS kendiliğinden bağlanır. İkisini de ayarlardan kapatabilirsin (*Arka planda bağlı kal*, *Telefon açılınca başla*).
- Telefonun ekranını her paylaştığında Android izin sorar. Android 10'dan itibaren telefonda çalan ses de gidebilir, ancak bazı müzik ve film uygulamaları buna izin vermez.
- *Ekranı kaydet* paylaş düğmesinin altındadır. Ekran görüntüsü için görüşme sırasında bildirim panelini aç, görüşme bildirimindeki *Ekran görüntüsü*'ne dokun.
- Sohbetten gelen dosyalar `Download/Ghost of 50cr4735` klasöründedir. Gönderdiğin ekran görüntüleri ve kayıtlar onun içindeki `Kayıtlar` klasöründe durur.
- [Görüntülü aramada](#video) kameran yalnızca GOS ekrandayken çalışır. Android kamera iznini ilk kullanışında sorar.
- RVC sesleri için bilgisayar gerekir. Diğer sesler telefonda da çalışır.
- Uygulamayı kaldırmak verilerini siler. Önce [dışa aktar](#data).

### Güncellemeler

GOS açılınca GitHub'a yeni bir sürüm olup olmadığını sorar ve varsa üstte haber verir. *Güncelle* indirip kurar, *Daha sonra* bildirimi bir sonraki açılışa kadar gizler. Görüşmedeysen yeniden başlatma görüşmenin bitmesini bekler. GOS yalnızca geliştiricinin imzasını taşıyan dosyaları kurar ([nasıl çalıştığı](technical.tr.md#releases)). Telefonda imzayı denetler ve indirmeyi tarayıcında açar; inen `GOS.apk`'ya dokunup güncellemeyi onaylarsın. Mesajların ve ayarların kalır.

Bu soru doğrudan GitHub'a gider, yani GitHub IP adresini görebilir. İstemiyorsan ayarlardan *Açılışta güncelleme denetimi*'ni kapat, canın istediğinde *Güncellemeleri denetle*'ye bas.

## <a id="first"></a>İlk açılış

<p align="center">
<img src="img/tr/w-start.webp" width="270" alt="Ad, görsel, dil ve Devam et düğmesiyle giriş ekranı">
<img src="img/tr/w-mode.webp" width="270" alt="Mod seçimi: solda yeşil Normal, sağda kırmızı Ghost">
<img src="img/tr/w-settings.webp" width="270" alt="Sesler, müzik, güncellemeler ve doğrudan aramalar için düğmeler ile F12 ve F10 kısayollarının olduğu ayarlar">
</p>

1. **Adını yaz.** Yanındaki daireye tıklarsan bir görsel seçebilirsin. İkisini de görüşmendekiler, ekibindekiler ve doğrudan yazdığın ya da aradığın kişiler görür. Görsel önce kendi cihazında küçültülür; fotoğrafın çekildiği yer gibi gizli bilgiler silinir.
2. **Dilini seç** ve **Devam et**'e bas.
3. **Modunu seç:** hız ve kalite için *Normal*, [gizlilik](#ghost) için *Ghost*. Buluşabilmek için herkesin aynı modu seçmesi gerekir. Üstteki mod logosuna tıklayınca o modun nasıl çalıştığını okursun; **← Geri** seni bu seçime döndürür.

Sol üstteki çark **ayarları** açar: sesler ve müzik, güncellemeler, doğrudan aramalar, kısayollar, [ekran görüntüsü ve kayıt](#shots), [kameran](#video), [sohbet geçmişi](#history) ve [verilerin](#data).

**Pencereyi kapatmak GOS'u kapatmaz.** Saatin yanında simge olarak kalır (Windows gizlediyse **^** okunun altında), arkadaşların sana ulaşmaya devam eder, süren görüşme de kesilmez. Pencereyi geri getirmek için simgeye tıkla. GOS'u kapatmak için simgeye sağ tıklayıp **Çıkış**'ı seç.

**GOS Windows'la birlikte başlar,** pencere açmaz; böylece ekibin seni çaldırabilir. İstemiyorsan ayarlardan *Windows ile başla*'yı kapat (Linux'ta: *Oturum açılınca başla*).

| Tuş | Ne yapar |
|---|---|
| **M** | mikrofonu kapatır ve açar |
| **+** ve **−** | ses düzeyi |
| **E**, **Shift+E** | sonraki ya da önceki ses efekti |
| **F12** | ekran görüntüsü |
| **F10** | ekran kaydını başlatır ve bitirir |

F12 ve F10 bir oyun öndeyken de çalışır. Ayarlardan başka tuşlar seçebilirsin.

## <a id="rooms"></a>Buluşma Noktası ve odalar

<p align="center">
<img src="img/tr/w-room.webp" width="400" alt="Ad, parola ve Buluşma noktasına gir düğmesiyle Buluşma Noktası sekmesi">
<img src="img/tr/w-create.webp" width="400" alt="Oda adı, oda parolası, Odayı kur ve Odaya katıl düğmeleriyle Oda Kur sekmesi">
</p>

Bir ad ve parolayla buluşmanın iki yolu vardır, ikisi de en fazla 8 kişiliktir:

| | Buluşma Noktası | Oda Kur |
|---|---|---|
| **Nasıl başlar** | herkes aynı adı ve parolayı yazar, **Buluşma noktasına gir**'e basar | bir kişi **Odayı kur**'a, diğerleri **Odaya katıl**'a basar |
| **Ne kadar sürer** | içinde biri olduğu sürece | kuran kişi içinde olduğu sürece |
| **Kim yönetir** | kimse, herkes eşittir | kuran kişi birini herkes için susturabilir, çıkarabilir ve odayı kilitleyebilir |
| **Eski sürümler** | eskisi gibi katılır; onlarda adı *Oda*'dır | herkeste 2.7.0 ya da daha yenisi gerekir |

1. **Buluşma Noktası**'nı ya da **Oda Kur**'u aç, bir ad ve parola yaz. Zar düğmesi uzun, rastgele bir ad ve parola üretir. **Davet metnini kopyala** ikisini birden kopyalar, arkadaşlarına göndermen yeter.
2. İçeri gir. Listede kimin bağlı olduğunu ve gecikmesini görürsün. Yeşil halka o an konuşanı gösterir.
3. Herkesin bir ses kaydırıcısı vardır. Yalnızca senin duyduğunu değiştirir ve GOS bıraktığın yeri hatırlar.

<p align="center">
<img src="img/tr/w-call.webp" width="400" alt="Bir buluşma noktasında beş kişilik görüşme: gecikmeler, ses kaydırıcıları ve izlenebilecek bir ekran paylaşımı">
<img src="img/tr/w-powers.webp" width="400" alt="Kuran kişinin gözünden bir oda: bir kişinin altında Herkes için sustur ve Odadan çıkar düğmeleri, listenin altında Odayı kilitle">
</p>

**Odayı sen kurduysan** her kişinin yanındaki oka basınca iki düğme açılır, üçüncüsü listenin altındadır:

- **Herkes için sustur:** **Sesini geri ver**'e basana kadar bu kişiyi kimse duymaz. Susturulduğu kendisine bildirilir.
- **Odadan çıkar:** görüşmesi hemen biter. Parolayı bildiği için geri dönebilir, bu yüzden GOS aynı anda odayı kilitlemeyi de önerir.
- **Odayı kilitle:** içeridekiler kalır, yeni gelenler **Kilidi aç**'a basana kadar kapıda bekler.

Sen çıkınca oda herkes için kapanır. Yeniden kurarsan diğerleri kendiliğinden bağlanır.

**Aynı ad ve parolayla kurulmuş bir oda zaten varsa** GOS ikincisini açmaz ve bunu sana söyler; içeri girmek için **Odaya katıl**'a basarsın. İki oda yine de aynı anda açılmışsa boş olan kendiliğinden kapanır. İkisinde de insan varsa ikisi de açık kalır.

Bilmekte fayda var:

- Farklı bir parola yazan kişi başka bir yere girer; birbirinizi hiç fark etmezsiniz. Ad ve parola aynı olsa bile bir buluşma noktası ile kurulan bir oda birbirinden ayrıdır.
- İki kişi doğrudan bağlanamıyorsa seslerini odadaki başka biri aktarır. Listede o zaman *Barış üzerinden* gibi bir yazı görünür.
- En temiz ses kulaklıkla olur. Biri hoparlör kullanıyorsa yankı engelleme, GOS'un hoparlörden çaldığını mikrofondan çıkarır.
- *Ses ayarları*'nda mikrofonu, kulaklığı, kaliteyi, gürültü bastırmayı, yankı engellemeyi ve otomatik ses yükseltmeyi görüşmenin ortasında bile değiştirebilirsin.
- **Güvenlik kodu:** bilgisayarda fareyi bir kişinin üzerine getir, telefonda kişiye dokun; 12 hane görürsün. Bunları birbirinize okuyun. Aynıysa aranıza giren kimse yoktur.

## <a id="teams"></a>Ekipler

<p align="center">
<img src="img/tr/w-team.webp" width="400" alt="Üyeleri, kimin çevrimiçi olduğu, Çaldır ve Herkesi çaldır düğmeleriyle bir ekip">
</p>

Ekip, oda adı ve parola olmadan birbirini çaldırabilen, en fazla 8 kişilik sabit bir gruptur.

1. Normal modda **Ekip**'i aç, *Yeni ekibin adı*'na bir ad yaz ve **Kur**'a bas.
2. **Davet kodunu kopyala**'ya bas ve kodu arkadaşlarına gönder. Onlar da kodu *Davet kodu*'na yapıştırıp **Katıl**'a basar. Bunu bir kez yapmaları yeterlidir. En fazla 5 ekipte olabilirsin.
3. Bir ekibe tıklayınca kimin çevrimiçi, başka bir görüşmede ya da çevrimdışı olduğunu görürsün. **Çaldır** tek kişiyi, **Herkesi çaldır** bütün ekibi arar. Sen hemen ekibin görüşmesine girer, orada beklersin.
4. Arkadaşlarında zil 30 saniye çalar ve köşede küçük bir pencere açılır; klavye oyunlarında kalır. **Cevapla** onları yanına getirir. Reddederlerse *Meşgul* yazar. Cevap gelmezse onlarda cevapsız arama görünür.

- *Rahatsız etme* açıkken hiçbir şey çalmaz, aramalar cevapsız olarak listelenir.
- Davet kodunu bilen herkes katılabilir ve üyeler çıkarılamaz. Kod yanlış ellere geçerse yeni bir ekip kur.
- Ghost modunda ekip yoktur; oradayken çevrimdışı görünürsün.

### <a id="teamchat"></a>Ekip sohbeti

<p align="center">
<img src="img/tr/w-teamchat.webp" width="400" alt="Tepkiler, sesli mesaj ve çıkartmayla ekip sohbeti">
</p>

Yazışmak için görüşmede olmanız gerekmez. Ekibe tıkla ve **Ekip sohbeti**'ni aç: yazdıklarını, görüşmede olsun olmasın ekipteki herkes görür. GOS'u o an kapalı olanlar, açınca okur.

- Yazı, emoji, [sesli mesaj, çıkartma ve tepki](#stickers) gönderebilirsin. **Dosyalar ve görseller** görüşme ister, yalnızca o görüşmedekilere gider.
- Ekip görüşmesindeki **Sohbet** sekmesi de aynı sohbettir.
- Yeni mesajda bildirim görürsün. Sohbetin üstündeki **zil** bu ekibin bildirimlerini susturur.
- **Ekibe sonradan katılan biri,** o katılmadan yazılmış son mesajları da görebilir.
- **2.8.0'dan eski sürümler** ekip sohbetini göstermez. Kimin güncellemesi gerektiği sohbetin üstünde yazar.
- Mesajlar buluşma sunucularından geçer, ama yalnızca ekibinizin açabileceği biçimde şifrelidir ([ayrıntılar](technical.tr.md#teamchat)).

## <a id="direct"></a>Doğrudan aramalar

<p align="center">
<img src="img/tr/w-direct.webp" width="400" alt="GOS kimliğin, aranacak kimlik alanı ve kişilerinle Doğrudan sekmesi">
<img src="img/tr/w-message.webp" width="400" alt="Bir kişiyle yazışma: yazı, tepki, iletilmiş bir sesli mesaj ve çıkartma">
</p>

<p align="center">
<img src="img/tr/w-ring.webp" width="330" alt="Biri arayınca açılan küçük pencere: Cevapla ve Reddet">
</p>

**GOS kimliğin** telefon numarası gibidir, örneğin `GH5T-2K7M-R4PX-9CVB`. GOS'u ilk açtığında kendi cihazında üretilir.

1. Normal modda **Doğrudan**'ı aç ve kimliğini kopyala. Yalnızca güvendiğin kişilere ver, çünkü onu bilen herkes seni arayabilir.
2. Karşındakinin kimliğini yaz ve **Ara**'ya ya da [**Görüntülü ara**](#video)'ya bas.
3. Onda adın ve görselinle birlikte zil çalar. Reddederse *Aramanı reddetti* yazar. 30 saniye cevap gelmezse onda cevapsız arama görünür.

- **Kişiler:** *+ Kişi ekle* bir kimliği istediğin adla kaydeder. O kişi seni aradığında da bu adı görürsün.
- **Mesajlar:** birine aramadan da yazabilir, [sesli mesaj ya da çıkartma](#stickers) gönderebilirsin. Mesaj, ikinizde de GOS açık olana kadar senin cihazında bekler; ulaşınca *✓ iletildi* yazar. Hiçbir sunucuda saklanmaz.
- **Son aramalar** son 30 aramayı listeler.
- **Ulaşılabilir olmak:** kimliğini kopyalayana ya da birini arayana kadar GOS, doğrudan aramalar için buluşma sunucularına hiç bağlanmaz. Ondan sonra zil çalabilsin diye bağlı kalır. İstemiyorsan ayarlardan *Doğrudan aramaları al*'ı kapat; sen yine arayabilirsin.

## <a id="video"></a>Görüntülü arama

<p align="center">
<img src="img/tr/w-video.webp" width="780" alt="Dört kişilik görüntülü görüşme penceresi: konuşanın çevresinde yeşil çerçeve; mikrofon, kamera, kamera değiştirme, tam ekran ve bitirme düğmeleri">
</p>

1. **Birini aramak için** *Doğrudan* bölümünde **Görüntülü ara**'ya bas. Karşındaki, aramanın görüntülü olduğunu görür ve **Kamerayla** ya da **Kamerasız** açar.
2. **Süren bir görüşmede** (buluşma noktası, oda, ekip ya da doğrudan arama) mikrofonun yanındaki kamera düğmesi kameranı açar. Diğerlerine haber gider; **Gör**'e basınca görüntüler açılır.
3. Görüntüler ayrı bir penceredir. Mikrofonunu ve kameranı oradan da açıp kapatır, kamerayı değiştirir, **F** ya da çift tıkla tam ekrana geçersin. İki kişiyken kendi görüntün köşede durur, kalabalıkta herkesin bir kutusu olur ve yeşil çerçeve konuşanı gösterir.

<p align="center">
<img src="img/tr/w-video-ring.webp" width="330" alt="Gelen görüntülü aramada açılan küçük pencere: Kamerayla, Kamerasız ve Reddet">
</p>

Bilmekte fayda var:

- **Kameran yalnızca sen açınca çalışır.** Pencereyi kapatınca kameran da kapanır, konuşma sürer.
- **Kalite:** kameranın, hattının ve ekran kartının yettiği kadar, en fazla 1080p 60 FPS. Arada sunucu olmadığı için görüntün her izleyene ayrı gider ve kalabalıkta küçülür. Yükleme bir izleyicide en çok 6 Mbps, iki kişide kişi başına 3 Mbps, üç kişide 1,8 Mbps, daha kalabalıkta 0,7–1 Mbps'dir. Daha azını istersen *Ayarlar → Görüntülü arama*'da *Kameramın en yüksek kalitesi*'ni düşür.
- **Önce sesin gelir:** hat daralınca görüntü küçülür, konuşma değil.
- **İki tarafta da 2.7.0 ya da daha yenisi gerekir.** Daha eski bir sürümde arama sesli olarak çalar ve görüntü görünmez. 1080p için ikinizde de 2.8.0 olmalı; 2.7 sürümlerine en fazla 720p 30 FPS gider.
- **Doğrudan bağlantı yoksa görüntü de yoktur;** ses yine gider.
- **Telefonda** başka uygulamaya geçince ya da ekran kilitlenince kameran durur, dönünce kendiliğinden açılır. Ses hiç kesilmez.
- **Ghost modunda** görüntü küçüktür ve kameran açılmadan önce sorulur ([nedeni](#ghost)).

## <a id="chat"></a>Sohbet ve dosyalar

<p align="center">
<img src="img/tr/w-chat.webp" width="400" alt="Görüşme sırasında sohbet: bir görsel, inmekte olan bir video ve mesaj alanı">
<img src="img/tr/w-history.webp" width="400" alt="Kayıtlı üç yazışmayla sohbet geçmişi">
</p>

- **Enter** gönderir, **Shift+Enter** yeni satıra geçer. Mesajın ulaşınca *✓ iletildi* yazar.
- **Kim yazdı:** mesajların yanında yazanın görseli durur, görseli yoksa adının baş harfleri. Ekip sohbetinde, doğrudan mesajlarda ve geçmişte de böyledir. Doğrudan mesajlarda bunun için iki tarafta da 2.9.0 ya da daha yenisi gerekir.
- **Dosya göndermek:** ataşa tıkla, dosyaları pencereye sürükle ya da bir görseli **Ctrl+V** ile yapıştır. Her dosya 8 GB'a kadar olabilir.
- **Dosya almak:** 25 MB'a kadar görseller kendiliğinden görünür. Geri kalanına *İndir*'e basarak sen karar verirsin. Dosyalar `İndirilenler\Ghost of 50cr4735` klasörüne kaydedilir.
- **Güvenlik:** bir dosya ancak bozulmadan ulaştıysa kaydedilir. Programlar (`.exe`, `.bat` vb.) sohbetten açılmaz, yalnızca klasörlerinde gösterilir.

### <a id="stickers"></a>Sesli mesajlar, emojiler ve çıkartmalar

<p align="center">
<img src="img/tr/w-stickers.webp" width="400" alt="Üstte kendi çıkartmaların, altta GOS çıkartmalarıyla çıkartma paneli">
<img src="img/tr/w-maker.webp" width="400" alt="Bir resimden çıkartma yapma: şekil, yakınlaştırma, yazı ve ses">
</p>

Bunlar görüşmedeki sohbette, ekip sohbetinde ve kişilerine yazarken aynı çalışır.

- **Sesli mesaj:** mesaj kutusu boşken sağdaki mikrofona bas, konuş, sonra gönder ya da önce dinle. Basılı tutarsan bırakınca gider, sola kaydırırsan silinir. Bir mesaj en çok 5 dakikadır. Gürültü bastırma ve seçtiğin ses efekti ona da uygulanır. Görüşmedeysen kayıt sırasında diğerleri seni duymaz.
- **Dinlemek:** çizgide bir yere tıklayarak oraya atlar, 1×, 1,5× ya da 2× hızda çalarsın.
- **Emojiler:** gülen yüz düğmesi hepsini açar; aramak için adını yaz.
- **Tepki bırakmak:** bilgisayarda fareyi mesajın üzerine getirip gülen yüze bas ya da mesaja sağ tıkla, telefonda mesaja basılı tut. Bir mesajda herkesin bir tepkisi olur; aynı emojiye yeniden basınca geri alınır.
- **Çıkartmalar:** GOS'un hayaletleri hazır gelir, kimisi ses de çıkarır. **Çıkartma yap** ile kendininkini hazırlarsın: bir resim, bir GIF ya da bir videonun en çok 6 saniyesi; kare, yuvarlak ya da olduğu gibi, istersen yazıyla ve sesle. Ses videodan, bir ses dosyasından ya da mikrofonundan gelebilir.
- **Beğendiğin bir çıkartmayı** mesajın menüsündeki *Çıkartmalarıma ekle* ile kendine alırsın.
- Karşındakinde de **2.8.0 ya da daha yenisi** olmalı. Daha eski sürümler sesli mesajları ve kendi yaptığın çıkartmaları düzgün göstermez.

### <a id="metadata"></a>Dosya bilgilerini silmek

Fotoğraflar, videolar ve belgeler çoğu zaman fark etmediğin bilgiler taşır: fotoğrafın nerede, ne zaman ve hangi telefonla çekildiği, belgeyi kimin yazdığı. Mesaj alanının üstündeki **Dosya bilgilerini sil** açıkken GOS bunları, dosya gönderilmeden önce senin cihazında ayıklar. Normal modda baştan kapalıdır ve seçimini hatırlar. Ghost modunda her açılışta açıktır.

- **Temizlenebilen türler:** resimler (JPG, PNG, GIF, WebP, HEIC, AVIF, BMP), video ve ses (MP4, MOV, MKV, WebM, AVI, MP3, M4A, FLAC, OGG, WAV), PDF, Word, Excel, PowerPoint ve OpenDocument belgeleri, düz yazı dosyaları.
- **Kalite değişmez:** görüntü ve ses yeniden sıkıştırılmaz. Sendeki dosya olduğu gibi kalır, yalnızca giden kopya temizlenir.
- **Dosyanın adı da değişir:** telefonlar fotoğraf ve videolara çekim anını ad olarak verir, bu yüzden giden kopya *image-3f9c.jpg* gibi genel bir ad alır. Belgelerin adı kalır.
- **Neyin silindiğini** gönderdiğin dosyanın altında görürsün.
- **Temizlenemeyen türlerde** (zip, program, eski Office belgeleri gibi) GOS önce sorar. Olduğu gibi göndermek ya da vazgeçmek sana kalır.
- **Dosyada görünen her şey kalır,** örneğin fotoğraftaki bir tabela ya da belgede yazan bir ad.

### <a id="history"></a>Sohbet geçmişi

**Sohbet geçmişin** kendi cihazında, şifreli durur. Baştan açıktır. Hangi sohbetlerin tutulacağını (oda, ekip, doğrudan arama, kodla bağlantı), dosyaların da saklanıp saklanmayacağını ve eski mesajların 7, 30 ya da 90 gün sonra silinip silinmeyeceğini ayarlardan seçersin. **Geçmişi aç** ile yazışmaları okur, dosyaları yeniden kaydeder, istediğini silersin.

Ghost sohbetleri asla kaydedilmez. Yalnız bunu herkes kendi için seçer: görüşmedeki başka biri sohbeti kendi cihazında tutabilir ve GOS bunu haber vermez.

## <a id="screen"></a>Ekran paylaşımı

<p align="center">
<img src="img/tr/w-viewer.webp" width="780" alt="Birinin 120 FPS paylaştığı yarış oyununu gösteren izleme penceresi">
</p>

1. Görüşme sırasında **Ekranını paylaş**'a bas. Bir ekran ya da tek bir pencere seç; ardından çözünürlüğü, kare hızını, sıkıştırmayı ve bilgisayarın sesinin de gidip gitmeyeceğini belirle. **Paylaşmaya başla** yayını açar.
2. Diğerleri bir bildirim ve **İzle** düğmesi görür; görüntü ayrı bir pencerede açılır. Çift tık ya da **F** tam ekran yapar, **M** yayının sesini kapatır, kaydırıcı ses düzeyini ayarlar.
3. **Yayınını gör** sana diğerlerinin ne gördüğünü gösterir.

<p align="center">
<img src="img/tr/w-share.webp" width="400" alt="Paylaşım seçenekleri: ne paylaşılacağı, çözünürlük, kare hızı, sıkıştırma ve bilgisayar sesi">
</p>

Tek bir izleyicinin istediği en yüksek yükleme hızı:

| | 30 FPS | 60 FPS | 120 FPS |
|---|---|---|---|
| **720p** | 3 Mbps | 4,5 Mbps | 7 Mbps |
| **1080p** | 6 Mbps | 9 Mbps | 14 Mbps |
| **2K** (1440p) | 10 Mbps | 16 Mbps | 25 Mbps |
| **4K** (2160p) | 18 Mbps | 28 Mbps | 45 Mbps |

- **İzleyiciler toplanır,** çünkü arada sunucu yoktur: 3 kişiye 1080p 60 FPS yaklaşık 27 Mbps ister. İnternetin yetmezse GOS kaliteyi kendiliğinden düşürür, sonra yeniden yükseltir. Sesin her zaman önce gelir.
- **Çözünürlük ve kare hızı** ekranınınkinden yüksek olamaz. 120 FPS'nin farkını yalnızca 120 Hz ve üstü ekranı olan izleyiciler görür.
- **Sıkıştırma:** H.264 her yerde çalışır. HEVC ve AV1 aynı görüntü için yaklaşık %25 daha az yükleme ister, ama ekran kartının bunları kodlayabilmesi gerekir (AV1 için: NVIDIA RTX 40, AMD RX 7000, Intel Arc ya da Core Ultra ve daha yenileri). HEVC'de izleyicilerin cihazları da bunu desteklemelidir.
- **Tek pencere:** diğerleri yalnızca bu pencereyi görür, yalnızca bu programı duyar. Masaüstün ve bildirimlerin sende kalır. Pencereyi simge durumuna küçültürsen görüntüsü donar.
- **Bilgisayarın sesi** oyunları, videoları ve müziği içerir; görüşmedeki sesler asla yayına girmez.
- **Doğrudan bağlantı yoksa görüntü de yoktur:** bir izleyici sana yalnızca başka biri üzerinden ulaşabiliyorsa ses ve sohbet çalışır, görüntü gitmez.

### <a id="shots"></a>Ekran görüntüsü ve kayıt

<p align="center">
<img src="img/tr/w-capture.webp" width="400" alt="Ekran görüntüsü, video kaydı ve kamera ayarları: çözünürlük, dosya türü, kare hızı ve kalite">
</p>

Görüşme sırasında **F12** ekran görüntüsü alır, **F10** kaydı başlatır ve bitirir: MP4, bilgisayarın sesiyle ama görüşmedeki sesler olmadan. Ardından köşede açılan küçük pencere sonucu sohbete gönderir ya da siler. Bir şey seçmezsen silinir.

Kaliteyi *Ayarlar*'dan seçersin. **Ekran görüntüsü** için çözünürlüğü (ekranınkinden 720p'ye kadar) ve dosya türünü: kayıpsız PNG ya da daha küçük JPEG. **Video kaydı** için çözünürlüğü (ekranınkinden 480p'ye kadar), 60 ya da 30 FPS'yi, kaliteyi ve sesin kaydedilip edilmeyeceğini. Baştan 1080p 60 FPS seçilidir; altında bir dakikalık kaydın en çok ne kadar yer tutacağı yazar.

Gönderdiklerin `GOS.exe`'nin yanındaki `Kayıtlar` klasöründe de durur. GOS oraya yazamıyorsa *Resimler* ya da *Videolar* klasöründedir. Ghost modunda görüşme bitince silinir.

### <a id="linux"></a>Linux'ta ekran paylaşımı

Paylaşmak, izlemek, ses, ekran görüntüsü ve kayıt Windows'taki gibidir; farklı sistemlerden birbirinizi izleyebilirsiniz. Farklar şunlar:

- **X11:** ekranı ya da pencereyi GOS'un içinden seçersin.
- **Wayland:** orada uygulamalar ekranlarını göremez, bu yüzden ne paylaşacağını masaüstün kendi penceresinde sorar. Bunun için PipeWire ile `xdg-desktop-portal` gerekir; GNOME, KDE Plasma ve wlroots masaüstlerinde vardır.
- **Göndermek:** GStreamer VA-API (Intel, AMD) ya da NVENC (NVIDIA) sunuyorsa işi ekran kartı, yoksa işlemci yapar. O zaman 1080p 60 FPS yaklaşık bir işlemci çekirdeğini doldurur; zayıf bilgisayarda daha düşük kalite seç. Yeni bir NVIDIA sürücün varsa `.deb` paketini tercih et, çünkü AppImage'ın içindeki GStreamer o sürücünün NVENC'i için eskidir.
- **İzlemek:** H.264, AppImage ile her zaman çalışır. `.deb` paketinde görüntü yoksa `gstreamer1.0-libav` paketini kur. AV1 için `vaav1dec` ya da `dav1ddec` çözücüsü gerekir.
- **Bilgisayarın sesi** PulseAudio ya da PipeWire ister. Yaygın masaüstlerinin hepsinde biri vardır.
- **F12 ve F10** X11'de her yerde çalışır. Wayland'da genel kısayolları destekleyen bir masaüstü gerekir (KDE Plasma, GNOME 48 ve üstü, Hyprland); yoksa yalnızca bir GOS penceresi öndeyken çalışırlar.
- **Kendi yayının:** bütün ekranı paylaşırken yayınını açarsan iç içe görüntü görürsün, çünkü Linux bir pencereyi yayının dışında bırakamaz.

## <a id="voices"></a>Sesler

<p align="center">
<img src="img/tr/w-effects.webp" width="400" alt="Ses efektleri listesi, altında AI sesleri">
<img src="img/tr/w-sound.webp" width="400" alt="Ses ayarları: mikrofon, kulaklık, kalite, gürültü bastırma, yankı engelleme ve otomatik ses yükseltme">
</p>

**Ses efekti**'ni aç ve bir sese tıkla; görüşmeden önce de olur, görüşme sırasında da. **Sesimi dene** sana sesini efektle birlikte dinletir (kulaklık tak). Görüşmede **E** bir sonrakine geçer. Efekt kendi cihazında uygulanır; arkadaşlarının duymak için özel bir şeye ihtiyacı yoktur.

| Ses | Nasıl duyulur |
|---|---|
| 🎙️ **Orijinal** | kendi sesin, olduğu gibi |
| 👩 **Kadın** | kim konuşursa konuşsun bir kadın sesi |
| 👨 **Erkek** | kim konuşursa konuşsun bir erkek sesi |
| 🐿️ **Sincap** | minicik ve tiz, çizgi filmden fırlamış |
| 🗿 **Dev** | kalın ve kocaman, geniş bir salonda |
| 😈 **İblis** | iki hırıltılı katman ve karanlık bir yankı |
| 🦾 **Cyborg** | sen ve bir makine aynı anda konuşuyor |
| 🤖 **Robot** | klasik konuşan robot |
| 👽 **Uzaylı** | tiz ve dalgalı, başka bir gezegenden |
| 👻 **Hayalet** | bir fısıltı ve titreyen gölgesi |
| 📻 **Telsiz** | cızırtılı telsiz, sonunda "kşşt" |
| 🏔️ **Mağara** | sözlerin kayalardan dönüyor |
| 👾 **8-bit** | dediklerini şarkı gibi söyleyen eski bir oyun konsolu |
| 🎛️ **Özel** | perdeyi ve tınıyı sen ayarlarsın |

**AI sesleri** sesini bir modelin sesine çevirir; sözlerin ve söyleyişin aynı kalır. GOS hiçbir modelle gelmez ve kendiliğinden model indirmez.

- **Beatrice 2** işlemcide çalışır, yaklaşık 30 ms gecikme ekler ve telefonda da kullanılır. *Project Beatrice* seni resmî ses Tsukuyomi-chan'a götürür: [resmî sayfada](https://prj-beatrice.com/2.0.0-rc.0-official-model-1-terms.html) koşulları kabul et, `.zip` dosyasını indir ve GOS'ta seç. *+ Model ekle* ile kendi modellerini de ekleyebilirsin (Beatrice 2 **2.0.0-rc**; `.zip` ya da `.toml`).
- **RVC v2** ekran kartında çalışır ve yaklaşık 150 ms, bazı kartlarda 300 ms'ye kadar gecikme ekler. *RVC desteğini kur* gereken ek dosyaları bir kez indirir (281 MB, Linux'ta 302 MB). Sonra perdeli bir model ekle (`.pth` ya da `.zip`). *AI LAB Türkiye* o topluluğun [model sayfasını](https://huggingface.co/ailabturkiye/models) açar. Linux'ta ayrıca bir Vulkan sürücüsü gerekir: NVIDIA sürücüsünde vardır, AMD ve Intel için `mesa-vulkan-drivers`.
- **Gerçek sesin kaçmaz:** ses yüklenirken ya da açılamazsa GOS sessizlik gönderir.
- **Her modelin kendi kullanım koşulları vardır,** bunlara uymak sana düşer. Gerçek bir kişinin sesini izinsiz kullanma.

## <a id="ghost"></a>Ghost modu

<p align="center">
<img src="img/tr/w-ghost-room.webp" width="400" alt="Odayı kur ve Odaya katıl düğmeleriyle Ghost ekranı">
<img src="img/tr/w-ghost-call.webp" width="400" alt="Bir Ghost odası: herkes Tor üzerinden bağlı, her kişinin yanında güvenlik kodu">
</p>

Ghost modunda her şey Tor ağından geçer. Konuştuğun kişiler IP adresini, internet sağlayıcın da kiminle konuştuğunu öğrenemez.

1. Herkes **Ghost**'u seçer ve aynı oda adını ve parolayı yazar. Bunları arkadaşlarına güvenli bir yoldan gönder.
2. **Tek bir kişi** **Odayı kur**'a, diğerleri **Odaya katıl**'a basar. Oda, kuran kişi çevrimiçi olduğu sürece vardır. Çıkıp geri dönerse diğerleri kendiliğinden yeniden bağlanır.
3. İlk bağlantı 10–60 saniye sürebilir. Oda kartı Tor'un hangi aşamada olduğunu gösterir.

Normal moddan farkları:

- **Yalnızca odalar:** ekip ve doğrudan arama yoktur. Ghost odaları ile normal odalar, ad ve parola aynı olsa bile birbirinden ayrıdır.
- **Hiçbir şey kaydedilmez:** ne oda adı, ne ses düzeyleri, ne sohbet. Gelen dosyalar geçici bir klasörde durur ve görüşme bitince silinir. Saklamak istediğini görüşme sırasında başka bir yere kopyala.
- **Odayı kuran kişi** birini susturabilir, çıkarabilir ve odayı kilitleyebilir, tıpkı [Normal moddaki kurulan odalarda](#rooms) olduğu gibi.
- **Daha çok gecikme, daha sade görüntü:** sesin gidip gelmesi yaklaşık 300–700 ms sürer, ekran en fazla 720p 30 FPS, kamera en fazla 360p 15 FPS ile gider.
- **Kameran açılmadan önce sorulur:** adresin gizli kalsa da yüzün ve bulunduğun yer görünür. Ses efekti görüntünü gizlemez.
- **[Dosya bilgilerini sil](#metadata)** burada her açılışta açıktır.
- **[Güvenlik kodu](#rooms)** herkesin hemen yanında görünür.
- **Hep aynı veri akışı:** GOS sürekli aynı miktarda veri gönderir, böylece dışarıdan kimse ne zaman konuştuğunu anlayamaz. Bu toplamda saatte yaklaşık 200 MB demektir; odayı kuran kişide katılan her kişi için bu kadar. Ekran, dosya ya da kamera görüntüsü gönderirken bu miktar yükselir. Mobil veride buna dikkat et.

### Ghost'un yapamadıkları

- **Sesin, yazdıkların, ekranın ve kameran yine de kim olduğunu ele verebilir.** Tor yalnızca ağ adresini gizler.
- **Odadakiler her şeyi duyar.** Yalnızca güvendiğin kişileri çağır.
- **Bazı ağlar Tor'u engeller,** örneğin okulda, iş yerinde ya da bazı ülkelerde. Köprü (bridge) desteği henüz yok.
- **Görüşmenin başı ve sonu görülebilir:** bağlantını izleyen biri bunu anlar, ama kiminle konuştuğunu anlamaz. İki tarafı aynı anda izleyebilen çok güçlü bir gözlemci zamanları eşleştirmeyi deneyebilir.
- **GOS'un dışında açılan dosyalar iz bırakır,** örneğin Windows'un son kullanılan dosyalar listesinde.
- **Ele geçirilmiş bir cihazı** (zararlı yazılım, ekranını kaydeden biri) hiçbir mod koruyamaz.
- **Sen mod seçmeden önce** GOS çoktan internete çıkmış olabilir: GitHub'a güncelleme sorar, bir ekipteysen ya da GOS kimliğini paylaştıysan buluşma sunucularına da bağlanır. Bunu kimsenin görmemesi gerekiyorsa *Açılışta güncelleme denetimi*'ni ve *Doğrudan aramaları al*'ı kapat, bu cihazda ekibe katılma.

Ghost modunun içeride nasıl çalıştığı [teknik ayrıntılarda](technical.tr.md#ghost).

## <a id="data"></a>Verilerin

<p align="center">
<img src="img/tr/w-export.webp" width="400" alt="Bilgilerini parolayla dışa aktarma">
<img src="img/tr/w-destroy.webp" width="400" alt="Nelerin silineceğini gösteren Varlığını Yok Et penceresi">
</p>

Adın, görselin, ayarların, ekiplerin, kişilerin ve anahtarların `GOS-data.gos` adlı tek bir şifreli dosyadadır. Dosya `GOS.exe` ile aynı klasörde durur; GOS oraya yazamıyorsa `%LOCALAPPDATA%\com.mokoko.app` klasöründe, Linux'ta `~/.local/share/com.mokoko.app` klasöründedir. Tam yerini *Ayarlar → Verilerin* gösterir.

Bu dosyayı başka bir bilgisayara kopyalamak yetmez, çünkü yalnızca bu cihazdaki hesabınla açılır. Bunun yerine şunları kullan:

- **Dışa aktar** her şeyi, istersen sohbet geçmişinle birlikte, parolalı tek bir dosyaya koyar. Bu dosya **senin kimliğindir**: dosyayı ve parolasını bilen biri senin yerine geçebilir. Parolayı unutursan dosyayı kimse açamaz.
- **İçe aktar** bu cihazdaki verilerin yerine o dosyanın içindekileri koyar ve GOS'u yeniden başlatır. Yanlış parola hiçbir şeyi değiştirmez. Aynı kimliği iki cihazda aynı anda kullanma.
- **Varlığını Yok Et** senden bir sözcük yazmanı ister, ekiplerinden ayrılır, ardından veri dosyasını, anahtarları ve sohbet geçmişini geri getirilemeyecek biçimde siler. İstersen AI sesleri ve sohbetten inen dosyalar da gider.

GOS erişemediği yerleri silemez: dışa aktardığın yedekleri, Windows'un ya da bir bulut hizmetinin yaptığı kopyaları ve arkadaşlarının kaydettiklerini. Ghost modunda hiçbir sunucuya da bağlanmaz, bu yüzden ekiplerin seni çevrimdışı olarak listelemeyi sürdürür. Ayrıldığını görmelerini istiyorsan önce Normal'e geç.

## <a id="code"></a>Sunucusuz bağlantı

İki kişi buluşma sunucuları olmadan da bağlanabilir, örneğin bir ağ onları engelliyorsa:

1. Normal modda **Doğrudan**'ı, ardından en alttaki **Sunucusuz bağlantı (IP koduyla)** bölümünü aç.
2. Bağlantı kodlarınızı birbirinize gönderin (**Kodu kopyala**). Kodun içinde IP adresin vardır, bu yüzden yalnızca güvendiğin kişilere ver.
3. İki taraf da arkadaşının kodunu ve aynı **ortak parolayı** yazıp **Bağlan**'a basar.

GOS'u yeniden başlatınca kodun değişebilir. O zaman yenisini gönder.

## <a id="trouble"></a>Bir sorun olursa

### Bağlanamıyorsunuz

| Ne görüyorsun | Ne işe yarar |
|---|---|
| Kimse görünmüyor | Herkesin aynı modu ve aynı sekmeyi (*Buluşma Noktası* ya da *Oda Kur*) seçtiğini, aynı adı ve parolayı yazdığını denetleyin. Tek bir farklı harf başka bir yer demektir. |
| *"Oda bulunamadı"* | Odayı kuran kişi henüz gelmemiş ya da çıkmış. O gelince kendiliğinden bağlanırsın. |
| Okulda, iş yerinde ya da otelde çalışmıyor | Bu ağlar çoğu zaman buluşma sunucularını engeller (TCP 1883). Başka bir ağ dene ya da [sunucusuz bağlan](#code). |
| Birbirinizi görüyorsunuz ama bağlantı kurulmuyor | Güvenlik duvarında GOS'a izin ver. Mobil ağlar doğrudan bağlantıyı sık sık engeller, Wi-Fi dene. Odadaki üçüncü bir kişi sesi aktarabilir. |
| *"Ağın zorlu (simetrik NAT)"* | Arkadaşının ağı uygunsa çoğu zaman yine de çalışır. Son çare port yönlendirmedir. |

**Port yönlendirme:** modeminin ayarlarında (genellikle `192.168.1.1`) UDP **5000** portunu bilgisayarına yönlendir. [Sunucusuz bağlanırken](#code) arkadaşın kodundaki IP adresini sonuna `:5000` ekleyerek yazar, örneğin `203.0.113.24:5000`. Sen onun kodunu her zamanki gibi yazarsın.

### Seste bir tuhaflık var

| Ne duyuyorsun | Ne işe yarar |
|---|---|
| Birinin sesi çok kısık | *Otomatik ses yükseltme* konuşan kişinin cihazında çalışır; onun bunu açması ve Windows'ta *Ayarlar → Sistem → Ses → Giriş*'ten mikrofonunu yükseltmesi gerekir. Sen de onun kaydırıcısını yükseltebilirsin. |
| Kendi sesini duyuyorsun | Karşı tarafın hoparlörü mikrofonuna giriyor. *Yankı engelleme*'yi açsın ya da kulaklık taksın. GOS yalnızca kendi çaldığı sesi çıkarır, oyunun sesini değil. |

### Aramalar çalmıyor

| Ne oluyor | Ne işe yarar |
|---|---|
| Arkadaşların seni çaldıramıyor | GOS'un çalışıyor olması gerekir, saatin yanındaki simge yeter. Telefonda bildirimlere ve kısıtlamasız pil kullanımına izin ver. |
| Zili duyuyorsun ama pencere yok | Tam ekranı tek başına kullanan bir oyun onu örtebilir. Oyunu kenarlıksız pencereye al. |
| Biri çevrimiçi görünüyor ama değil | Elektrik kesilince diğerlerinin bunu fark etmesi 2,5 dakikayı, arka planda bekleyen telefonda 9 dakikayı bulabilir. |

### Görüntülü aramada görüntü yok

| Ne oluyor | Ne işe yarar |
|---|---|
| *"Kamera şu an başka bir programda açık"* | Kamerayı kullanan programı ya da tarayıcı sekmesini kapat, sonra yeniden dene. |
| *"Windows kameraya izin vermiyor"* | Windows'ta *Ayarlar → Gizlilik ve güvenlik → Kamera*'yı aç, kamera erişimine ve masaüstü uygulamalarına izin ver. |
| Arkadaşının kamerası açık ama onu göremiyorsun | İkinizde de 2.7.0 ya da daha yenisi olmalı. Listede *Barış üzerinden* gibi bir yazı varsa doğrudan bağlantı yoktur ve yalnızca ses gider. |
| Linux'ta kameran bulunmuyor | GOS kameraları V4L2 ile (`/dev/video0` gibi) açar. Yalnızca libcamera ile çalışan bazı yeni dizüstü kameraları desteklenmiyor. |

### Ekran paylaşımı sorun çıkarıyor

| Ne oluyor | Ne işe yarar |
|---|---|
| Windows'ta paylaşım başlamıyor | H.264 kodlayabilen bir ekran kartı gerekir. Yaklaşık son 10 yılın Intel, NVIDIA ve AMD kartları bunu yapar. |
| Bir izleyici görüntü alamıyor | Sıkıştırmayı H.264 yap. HEVC için Windows, Microsoft Store'daki ücretsiz "HEVC Video Uzantıları"nı isteyebilir. |
| Görüntü 4K 120 FPS'de takılıyor | Her ekran kartı bu kadarını çözemez. 60 FPS seç. |

Hâlâ olmuyor mu? [Bir konu aç](https://github.com/50cr4735/ghost-of-50cr4735/issues) ve ne gördüğünü anlat.
