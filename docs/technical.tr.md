<p align="center">
<a href="technical.md"><img src="img/lang/en.webp" width="94" alt="English"></a>
<a href="technical.tr.md"><img src="img/lang/tr-on.webp" width="94" alt="Türkçe"></a>
<a href="technical.de.md"><img src="img/lang/de.webp" width="94" alt="Deutsch"></a>
<a href="technical.ru.md"><img src="img/lang/ru.webp" width="94" alt="Русский"></a>
<a href="technical.zh.md"><img src="img/lang/zh.webp" width="94" alt="中文"></a>
</p>

<p align="center">
<a href="../README.tr.md"><img src="img/logo.webp" width="104" alt="GOS"></a>
</p>

<h1 align="center">Teknik ayrıntılar</h1>

<p align="center">
GOS'un içinde ne var, görüşmeleri nasıl gizli tutuyor ve onu kendin nasıl derlersin.<br>Uygulamanın nasıl kullanıldığını mı arıyorsun? O <a href="guide.tr.md">kullanım kılavuzunda</a>.
</p>

<p align="center">
<a href="../README.tr.md">Ana sayfa</a> &nbsp;·&nbsp;
<a href="guide.tr.md">Kullanım kılavuzu</a> &nbsp;·&nbsp;
<b>Teknik ayrıntılar</b>
</p>

---

<p align="center">
<a href="#features">Bir bakışta</a> &nbsp;·&nbsp;
<a href="#encryption">Şifreleme</a> &nbsp;·&nbsp;
<a href="#ghost">Ghost modu</a> &nbsp;·&nbsp;
<a href="#rooms">Odalar ve aramalar</a> &nbsp;·&nbsp;
<a href="#chat">Sohbet</a> &nbsp;·&nbsp;
<a href="#screen">Ekran paylaşımı</a> &nbsp;·&nbsp;
<a href="#video">Görüntülü arama</a> &nbsp;·&nbsp;
<a href="#voices">Ses efektleri</a> &nbsp;·&nbsp;
<a href="#data">Veri dosyası</a> &nbsp;·&nbsp;
<a href="#resources">Kaynak kullanımı</a> &nbsp;·&nbsp;
<a href="#build">Derleme</a> &nbsp;·&nbsp;
<a href="#releases">Sürümler</a> &nbsp;·&nbsp;
<a href="#cli">Komut satırı</a> &nbsp;·&nbsp;
<a href="#architecture">Mimari</a> &nbsp;·&nbsp;
<a href="#licenses">Lisanslar</a>
</p>

## <a id="features"></a>Bir bakışta

GOS, Rust ile yazıldı. Uygulama (Tauri 2; arayüzü düz HTML, CSS ve JavaScript) ile küçük komut satırı sürümü aynı görüşme motorunu kullanır. Bir görüşmenin nasıl duyulacağını ve dışarıya ne sızdıracağını şu parçalar belirler:

| Özellik | Ne işe yarar |
|---|---|
| **Opus** (48 kHz, tam bant, 20 ms, VBR, karmaşıklık 10) | Telefon kalitesinin çok üstünde, düşük bant genişliği (~40 kbps ses, kayıp varken yedekle birlikte ~80 kbps) |
| **DeepFilterNet3 gürültü bastırma** (işlemcide, 10 ms gecikme) | Klavye ve fare tıkırtıları dahil fan, trafik, uğultu gibi tüm arka plan seslerini siler; konuşmaya dokunmaz |
| **Yankı engelleme** | Hoparlörle konuşabilirsin: hoparlörün çaldığı ses öğrenilip mikrofondan çıkarılır, karşı taraf kendini duymaz. Kulaklıkta sese dokunulmaz. 2,7 ms gecikme ekler |
| **Otomatik kazanç (AGC) + sınırlayıcı** | Kısık mikrofonlarda konuşmayı standart seviyeye (~-18 dBFS) yükseltir. Yalnızca konuşurken uyarlanır, gürültüyü şişirmez, asla kırpmaz |
| **Görüşmede ses ayarları** | Mikrofon, hoparlör, ses kalitesi, gürültü bastırma ve otomatik ses yükseltme görüşme sırasında da değiştirilebilir; yalnızca değişen cihaz yeniden açılır, görüşme sürer |
| **Uyarlanabilir jitter tamponu** | Sırası karışan/gecikmeli paketleri düzene sokar. Gecikme ağı milisaniye düzeyinde izler: paket ne kadar geciktiyse o kadar artar, fazlası ses atılarak değil konuşma hissettirmeden hızlandırılarak (perde aynı kalır) eritilir |
| **Paket yedekleme** | Hatta kayıp varken her paket bir önceki karenin kopyasını da taşır: tek paket kayıpları **tam kaliteyle** kurtarılır. 30 sn kayıp olmazsa kopya gönderilmez, yükleme azalır. Ghost odalarında hep gönderilir, paket boyu bir şey ele vermez |
| **Kendi PLC'miz** (perde tekrarı) | Ardışık kayıplarda son sesin perde periyodu tekrarlanıp yumuşakça kısılır, gerçek sese geçişte yumuşak geçiş (crossfade) yapılır. Tık/patlama olmaz |
| **Saat kayması düzeltmesi** | İki ses kartının saatleri farklıysa gecikme zamanla birikmez |
| **Ses değiştirici** (14 efekt) | Kadın, robot, cyborg, iblis, telsiz, mağara… Görüşme sırasında anında değiştirilebilir; değişmiş sesi karşı taraf duyar |
| **Buluşma Noktası ve Oda Kur** (8 kişiye kadar) | Buluşma noktasında aynı adı ve parolayı yazan herkes aynı görüşmededir. Kurulan oda onu kuranın elindedir: birini susturabilir, çıkarabilir, odayı kilitleyebilir. Herkes herkesi doğrudan duyar; doğrudan bağlanamayan iki kişinin sesi odadaki başka bir üye üzerinden otomatik aktarılır |
| **Doğrudan arama** | Herkesin bir **GOS kimliği** vardır (`XXXX-XXXX-XXXX-XXXX`). Birinin kimliğini yaz ve telefon gibi ara: karşıda çalar, açar ya da reddeder. *Rahatsız etme* açıkken çalmaz, cevapsız arama olarak görünür. Kişileri istediğin adla **rehbere** kaydet; tek tıkla ara ya da **mesaj** at |
| **Ekipler** | Davet koduyla bir kez katıl; sonra kimin çevrimiçi olduğunu gör ve Discord'daki gibi **birbirinizi çaldırın**. Uygulama yalnızca simge alanında dururken de çalar |
| **Sohbet** | Yazılı mesajlar, görseller (sohbette önizlemeli) ve 8 GB'a kadar dosyalar; doğrudan kişiden kişiye, uçtan uca şifreli, SHA-256 ile doğrulanarak |
| **Dosya bilgilerini silme** | Resim, video, ses ve belgelerdeki konum, cihaz, tarih ve yazar bilgilerini gönderilmeden önce, dosyayı yeniden sıkıştırmadan ayıklar |
| **Görüntülü arama** (720p 30 FPS'ye kadar) | Kamera görüntüsü izleyen herkese doğrudan, uçtan uca şifreli gider. Her görüşmenin ortasında açılabilir |
| **Ekran paylaşımı** (30 FPS'de 720p'den 120 FPS'de 4K'ya) | Ekran kartında yakalama + seçtiğin sıkıştırmayla donanımda kodlama: H.264 (varsayılan), HEVC ya da AV1 (Intel Quick Sync / NVIDIA NVENC / AMD AMF), izleyicide donanımda çözme. İstersen bilgisayar sesiyle birlikte |
| **Ekran görüntüsü ve ekran kaydı** | Görüşmedeyken F12 ekran görüntüsü alır, F10 ekran kaydını başlatıp bitirir (bilgisayar sesiyle 1080p60'a kadar H.264 MP4; görüşmedeki sesler kayda girmez). Ekranın sağ altındaki küçük pencereden sohbete paylaşılır (`GOS.exe`'nin yanındaki `Kayıtlar` klasöründe kalır, oraya yazılamazsa Resimler ya da Videolar\Ghost of 50cr4735 klasöründe; Ghost modunda görüşme bitince silinir) ya da silinir; seçim yapılmazsa silinir. Arka planda ve oyundayken de çalışır; tuşlar ayarlardan değiştirilebilir |
| **ChaCha20-Poly1305 + ileri gizlilik** | Parola Argon2id ile anahtara çevrilir; ses, sohbet, dosya ve görüntü her görüşmeye özel, düzenli yenilenen anahtarlarla şifrelenir; güvenlik koduyla araya giren olup olmadığı görülür |
| **Bilgilerin tek dosyada** | Ad, ayarlar, ekipler ve anahtarlar uygulamanın yanındaki tek bir şifreli dosyada durur. Parolayla dışa aktar, başka bilgisayarda içe aktar ya da hepsini bir kerede yok et |
| **Sohbet geçmişi** | Yeni kurulumda açık. Mesajlar ve dosyalar yalnızca senin bilgisayarında, şifreli saklanır; hangi görüşmelerin kaydedileceğini sen seçersin (oda, ekip, doğrudan arama, kodla bağlantı). Ghost modunda asla |
| **5 dil** | Arayüz Türkçe, İngilizce, Almanca, Rusça ve Çince kullanılabilir (giriş ekranında seçilir). İlk açılışta sisteminin dilini seçer |
| **Ping/RTT, kayıp istatistiği** | 5 saniyede bir bağlantı durumu |
| **Saf Rust** | CMake veya C derleyicisi gerekmez (Opus için `unsafe-libopus` kullanıldı) |

Kayıp olmayan bir ağda ağızdan kulağa gecikme yaklaşık **60–100 ms** olur.

## <a id="encryption"></a>Şifreleme

- **Parola → oda anahtarı:** Argon2id (bellek-zor). Ekran kartlarıyla saniyede milyarlarca parola denemek mümkün olmaz. Oda adı tuz olarak kullanılır; mod da anahtara katılır.
- **Oda anahtarı yalnızca el sıkışmayı korur** (ping/pong/ayrılma) ve buluşma duyurularını.
- **İleri gizlilik:** Her kişi görüşme başında rastgele bir X25519 anahtar çifti üretir (diske yazılmaz). Ses, sohbet, dosya ve görüntü her kişinin rastgele **gönderici anahtarıyla** (ChaCha20-Poly1305) şifrelenir. Gönderici anahtarı her karşı tarafa, iki kişinin X25519 ortak sırrından HKDF ile türetilen anahtarla sarılarak iletilir ve düzenli yenilenir; eskileri bellekten silinir. Biri bütün trafiği kaydetse ve görüşmeden sonra parolayı öğrense bile kayıtları **çözemez**. Oda anahtarıyla gelen içerik paketleri reddedilir.
- **Güvenlik kodu:** İki kişinin geçici açık anahtarlarından hesaplanan 12 haneli kod (ör. `791 457 178 341`). Arkadaşınla sesli karşılaştır: aynıysa aranızda parolayı bilip araya giren (ortadaki adam) yok. Farklıysa görüşmeyi bitir.
- Ayrıntılar: `src/keyring.rs`, `src/crypto.rs`.

### Normal ve Ghost yan yana

| | Normal | Ghost |
|---|---|---|
| Parola → anahtar (Argon2id) | 64 MB, ~0,1 sn | 256 MB, ~0,6 sn |
| Görüşmeye özel anahtarların yenilenmesi | 30 dakikada bir | 2 dakikada bir |
| Güvenlik kodu | Bilgisayarda kişinin üzerine gelince, telefonda kişiye dokununca | Kişi listesinde görünür |
| Oda adı, kişi ses ayarları | Bilgisayara kaydedilir | Kaydedilmez |
| Sohbet geçmişi | Varsayılan açık, kapatılabilir | Asla kaydedilmez |
| Bağlantı | Doğrudan (UDP), gerekirse odadaki biri aktarır | **Tor ağı** (gizli .onion adresi) |
| IP adresin kimde görünür | Odadakiler, buluşma sunucusu | **Kimsede** |
| Buluşma sunucusu (MQTT), STUN | Kullanılır | **Kullanılmaz** |
| Ses gecikmesi (gidiş-dönüş) | ~20–80 ms | ~300–700 ms |
| Ekran paylaşımı | 4K 120 FPS'ye kadar | 720p 30 FPS, ~0,5–1,5 Mbps |
| Görüntülü arama | 720p 30 FPS'ye kadar | 360p 15 FPS'ye kadar; kamera açılmadan önce sorulur |
| Ses paketleri | Değişken boyut (en iyi kalite) | **Sabit boyut** (48 kbps'ye kadar) |
| Sahte trafik (sabit hızlı dolgu) | — | **Var**: konuşma/sessizlik trafikten okunmaz |
| Gelen dosyalar, yapıştırılan görseller | İndirilenler'e kaydedilir | Geçici klasörde; görüşme bitince **silinir** |
| Gönderdiğin dosyalardaki gizli bilgiler | Açarsan silinir | Kapatmazsan silinir |

## <a id="ghost"></a>Ghost modunun içi

<p align="center">
<img src="img/tr/how.webp" width="100%" alt="Çizim: Normal modda iki cihaz doğrudan konuşur, Ghost modunda görüşme altı Tor düğümünden geçer">
</p>

Oda adı + paroladan (Argon2id) bir anahtar, ondan da odanın gizli **.onion adresi** türetilir. Kuran kişi bu adreste bir Tor gizli hizmeti açar (Tor Projesi'nin resmî Rust uygulaması **Arti** ile, programın içinde; ayrıca Tor Browser gerekmez). Katılanlar Tor üzerinden bu adrese bağlanır. Her bağlantı 6 Tor düğümünden geçer: kuran kişi katılanların, katılanlar kuranın IP adresini **hiç öğrenmez**; internet sağlayıcın yalnızca Tor kullandığını görür, kiminle konuştuğunu göremez. Kuran kişi diğerlerinin paketlerini birbirine iletir. Görüşme motorunun kendi şifrelemesi (aşağıda) Tor şifrelemesinin içinde aynen durur. Motor yalnızca bilgisayarın içine (127.0.0.1) bağlıdır: Tor'u atlayıp internete tek paket bile gönderemez. Tor'un geçici dosyaları oda kapanınca silinir, anahtarlar yalnızca bellekte tutulur. Program çöker ya da bilgisayar kapanırsa kalan geçici klasörler programın bir sonraki açılışında silinir.

### Trafiği gizlemek

- Tor'un ağa çıkan her paketi zaten **aynı boyuttadır** (514 baytlık hücre). Ghost'ta ses de sabit bit hızıyla (CBR) kodlanır: her ses paketi aynı boyuttadır; değişken boyut, konuşmanın ne zaman (hatta kabaca ne) olduğunu ele verebilirdi.
- Her Tor bağlantısı **sabit hızda** gönderir: her 20 ms'de tam olarak aynı sayıda hücre gider; gerçek veri azsa geri kalanı **dolgudur** (sahte trafik). Gerçek Tor ağında ölçüldü: konuşurken de susarken de saniyede tam 50 hücre (24 400 bayt) gitti. Konuşma, sessizlik, mesaj yazma trafikten ayırt edilemez.
- Hız yalnızca ekran paylaşımı ya da dosya gönderimi gibi büyük işlerde **basamaklarla** (1, 2, 4 … 32 hücre) artar ve en az 10 saniye öyle kalır. Yani gözlemci "büyük bir şey gönderiliyor" diyebilir, ama ne olduğunu ve kısa olayları (bir mesaj, bir görsel) göremez. Bedeli: görüşme boyunca her yönde ~200 kbit/s, ikisi birlikte saatte yaklaşık 200 MB. Odayı kuran kişide katılan herkes için ayrı ayrı bu kadar olur.

## <a id="rooms"></a>Odalar ve aramalar

### Buluşma noktası nasıl çalışır

- **Buluşma:** Odadakiler birbirinin adresini herkese açık MQTT sunucuları (broker.emqx.io, broker.hivemq.com, test.mosquitto.org; TCP 1883) üzerinden öğrenir. Her kişi 5 saniyede bir adreslerini (internet, yerel ağ) **oda anahtarıyla şifreleyip** yayınlar. Konu adı da oda adı ve paroladan türetilmiş bir özettir. Sunucular oda adını, parolayı, kimin kim olduğunu ya da adresleri göremez; yalnızca şifreli küçük mesajların gidip geldiğini görür. **Ses bu sunuculardan geçmez.** Üç sunucudan biri çalışıyorsa yeterli.
- **Ses:** Herkes sesini bir kez kodlar ve odadaki herkese doğrudan UDP ile gönderir (UDP hole punching, bire bir görüşmedekiyle aynı). Kişi başı temiz hatta ~50–70, kayıp varken ~80–110 kbps; 8 kişilik dolu odada yükleme ~0,5–0,8 Mbps. Her kişinin kendi jitter tamponu ve çözücüsü vardır; sesler karıştırılıp sınırlayıcıdan geçer.
- **Aktarma:** İki kişi arasında doğrudan yol kurulamazsa (ör. ikisi de simetrik NAT), ikisine de bağlı başka bir üye paketlerini aktarır. Listede *"… üzerinden"* yazar. Aktaran kişi odanın üyesi olduğu için aktardığı sesi çözebilir (zaten odadaki herkes herkesin sesini duyar); oda dışındakiler (sunucular, modemler) çözemez. Doğrudan yol yalnızca tek yönde çalışıyorsa da aynısı yapılır. Birinin sesi yine de bozuk ulaşıyorsa düzelene kadar ikinci bir kopya başka bir üye üzerinden de gider (Ghost odalarında değil).
- **Ayrılma:** *Bitir* herkese "ayrıldım" der ve duyuruyu siler. Program çökerse odadakiler ~20 sn sonra o kişiyi listeden düşürür.

### Kurulan oda nasıl çalışır

**Oda Kur** insanları aynı yoldan bir araya getirir ama odada kimin olduğuna imzalı bir **oda durumu** karar verir. Üyeler, susturulanlar, çıkarılanlar ve odanın kilitli olup olmadığı burada yazar. Odayı kuranın cihazı bu durumu yalnızca bu oda için üretilen bir Ed25519 anahtarıyla imzalar; 2 saniyede bir ve her değişiklikte gönderir. Diğerleri ilk gördükleri kuranın anahtarına bağlı kalır. Yalnızca büyüyen bir sayaç, eski bir durumun yeniden yollanıp geçerli kılınmasını önler.

- **Kapı:** cihazlar yalnızca imzalı listedekilerin paketlerini kabul eder. Parolayı bilen ama içeri alınmamış biri kimseyi duyamaz, kimse de onu duymaz. Her üye bu görüşmeye özel geçici anahtarıyla birlikte yazılır; çıkarılan kişi başka birinin kimliğiyle geri giremez.
- **Susturma,** susturulanın iyi niyetine bağlı değildir. Diğerlerinin hepsi o sesi karışıma katmaz, susturulanın kendi GOS'u da onun yerine sessizlik gönderir.
- **Kuran kişinin bağlantısı koparsa** konuşma 45 saniyeye kadar sürer. Sonra oda kapanmış sayılır ve yeniden kurulana kadar herkes kapıda bekler.
- **Aynı ad ve parolayla ikinci bir oda** açılmadan önce GOS, orada bir kuran var mı diye bakar: Normal modda onun duyurularına, Ghost modunda odanın Tor adresine. İki oda yine de doğarsa, örneğin birinin interneti o sırada kopuksa, kuranlar birbirinin imzalı durumunu görür ve boş olan oda kapanır; ikisi de boşsa biri. Kurulalı 20 saniye olmuş ve içinde başkası olan bir oda hiç kapanmaz; parolayı bilen biri onu bu yolla kapattıramaz.
- **Ghost modunda** paketlerin hepsi zaten kuran kişinin cihazından geçer, bu yüzden çıkarılan kişinin bağlantısını o kapatır. Kuranın anahtarını herkes Tor üzerinden doğrudan ondan alır.
- **Sınırı:** çıkarılan kişi parolayı bildiği için, oda kilitli değilse yeni biri gibi geri gelebilir. Bunu istemiyorsan odayı kilitle ya da başka bir parolayla buluşun.
- Ayrıntılar: `src/yonet.rs`.

### Ekipler

Ekip mesajları odalarla aynı herkese açık MQTT sunucularını kullanır. Davet kodunda rastgele 256 bitlik bir anahtar vardır; konu adı, mesaj anahtarı ve ekip görüşmesinin anahtarları ondan türetilir. Her mesaj şifrelenir ve gönderenin kendi Ed25519 anahtarıyla imzalanır; bir üye bile başkasının adına çaldıramaz. Sunucular ekip adını, üyeleri ve kimin kimi çaldırdığını okuyamaz; ama IP adresini ve bağlı olduğun zamanları görür. Anahtarlar yalnızca bilgisayarında, [veri dosyanda](#data) durur. Ekibin yoksa ve GOS kimliğini kimseyle paylaşmadıysan ([Doğrudan aramalar](guide.tr.md#direct)) GOS görüşmeler dışında bu sunuculara bağlanmaz.

### <a id="teamchat"></a>Ekip sohbeti

Ekip sohbeti de aynı herkese açık MQTT sunucularından geçer. Her mesajı yazan imzalar, sonra mesaj ekip anahtarıyla şifrelenir.

- **Çevrimdışı olanlar:** her üye son mesajlarını (en çok 8 KB, 14 gün) sunucuda şifreli bir liste olarak bırakır; sonradan bağlanan bunları alır. Her mesaj, yazanının bir önceki mesajının zamanını taşır. Arada eksik kaldıysa GOS bunu anlar ve çevrimiçi üyelerden ister. Mesaj imzalı olduğu için onu kimin ilettiği önemsizdir.
- **Sesli mesajlar ve çıkartmalar** 16 KB'lık şifreli parçalarla gider ve SHA-256 ile denetlenir. Doğrudan mesajlarda da böyledir.
- **Sunucular** ne yazıları ne adları okuyabilir. Gördükleri: IP adresin, ne zaman ve ne kadar veri gönderdiğin.
- Ayrıntılar: `src/ekip/sohbet.rs`, `src/parca.rs`.

### Doğrudan aramalar

Aramalar odalar ve ekiplerle aynı herkese açık MQTT sunucularını kullanır. Her kimliğin, kimlikten SHA-256 ile türetilen kendi konusu vardır; açık anahtarın (X25519) arayanlar için orada bekler. Çalma mesajı yalnızca ikinizin hesaplayabildiği bir anahtarla şifrelenir (X25519 + XChaCha20-Poly1305) ve adını, görselini ve görüşme için rastgele 256 bitlik bir anahtarı taşır. Ses sonra her zamanki şifrelemeyle doğrudan iki bilgisayar arasında akar. Sunucular adları, görselleri ve görüşme anahtarını okuyamaz; ama IP adresini, ne zaman çevrimiçi olduğunu ve konuna birinin yazdığını görür.

**Görselin** yalnızca doğrudan yazdığın, aradığın ya da çağrısını açtığın kişiye, o mesajın içinde şifreli gider. Karşı taraf elindeki görselin özetini söyler, bu yüzden aynısı ikinci kez gönderilmez.

### Sunucusuz bağlantı

İki kişi, içinde IP adresi ve port olan bir kodla da bağlanabilir. GOS ikisini de herkese açık STUN sunucularından (Google, Cloudflare, Nextcloud) öğrenir. Bu sunucular bir cihaza yalnızca kendi adresini söyler, ses onlardan hiç geçmez. İki kod da girilince iki uygulama aynı anda birbirine paket gönderir; böylece iki modem de bağlantıyı içeriden başlamış sayar ve geçirir (**UDP hole punching**). İki taraf da simetrik NAT arkasındaysa bu yöntem işe yaramaz, çünkü simetrik NAT her hedef için ayrı bir port kullanır.

## <a id="chat"></a>Sohbet ve dosyalar

Mesajlar ses paketleriyle aynı şifreli UDP yolundan gider. Her mesaj onaylanır, onay gelmezse 600 ms'de bir yeniden gönderilir (30 sn'ye kadar), çift gelenler ayıklanır. Dosyayı **alan taraf ister**: parçalar (1150 bayt) bir pencere içinde istenir, kayıplar yeniden istenir. Pencere TCP gibi büyüyüp küçülür ve gecikme artmaya başlayınca (LEDBAT benzeri) yavaşlar. Böylece büyük bir dosya inerken bile konuşmalar takılmaz. %10 kayıplı test ağında 3 MB ~3 saniyede iner. Gönderen dosyayı diskten okur, belleğe almaz.

### Sesli mesajlar, çıkartmalar ve emojiler

- **Sesli mesaj**, görüşmedeki sesinle aynı yoldan kaydedilir; gürültü bastırma ve ses efekti de buna dahildir. Sonuç, 24 kbps'lik sıradan bir Ogg/Opus dosyasıdır; bir dakikası yaklaşık 180 KB tutar. Çalarken görüşmenin hoparlör yolundan geçer, bu yüzden yankı engelleme onu karşıya geri yollamaz. Hızlı çalınca ses incelmez.
- **Çıkartma**, en uzun kenarı 512 piksel olan bir WebP'dir; hareketliyse saniyede 12 kare gösterir. Sesi aynı dosyada, ayrı bir parçada (`GOSs`) durur; başka programlar bunu atlayıp yalnızca resmi gösterir. GOS'un kendi çıkartmaları ve sesleri kodla üretilmiştir.
- **Emojileri** sistemin yazı tipi çizer, bu yüzden her sistemde biraz farklı görünürler; Windows'un yazı tipinde ülke bayrakları yoktur. GOS listeyi ve beş dildeki adlarını taşır (Unicode CLDR).

### Dosya bilgilerini silmek

`src/temiz/` her dosya türünün nasıl kurulduğunu bilir. Hiçbir şeyi yeniden sıkıştırmaz, geçici kopya da yazmaz. Yalnızca dosyanın hangi bölümlerinin kalacağını ve kalanın yerine ne konacağını not eder; sohbet dosyayı gönderirken bu notlara göre okur.

- **Resimler:** yalnızca görüntüyü çizmek için gerekenler kalır. EXIF, XMP, açıklamalar, küçük resim, hareketli fotoğrafın arkasındaki video ve resim bittikten sonra gelen her şey gider. Görüntünün yönü ve renk profili kalır, yoksa fotoğraf farklı görünürdü; profilin içindeki cihaz adları ve tarihler silinir.
- **Video ve ses:** etiketler, kapak resimleri, kaydeden program, oluşturulma zamanları, konum ve hareket izleri boşaltılır. Görüntüye ve sese dokunulmaz; bu yüzden kodlayıcının doğrudan video akışına yazdığı imza kalır.
- **Belgeler:** yazar, program ve tarihler gider; Office ve OpenDocument dosyalarında yorumların ve değişikliklerin sahiplerinin adları ile bilgisayarındaki klasör adları da. Belgenin içindeki fotoğraf, video, tablo ve öbür dosyalar da temizlenir. Belgede yazanlar ve yorumların kendisi kalır.
- **Kuşku varsa GOS sorar:** türü tanınmayan ya da beklendiği gibi kurulmamış bir dosya temizlenmiş sayılmaz. İmzalı, şifreli ya da makro içeren belgeler de böyledir.

## <a id="screen"></a>Ekran paylaşımı

Görüntü bir ekrandan ötekine şöyle ulaşır:

1. **Yakalama:** Windows Graphics Capture ekranı, fare imleciyle birlikte, ekran kartının belleğine alır. Görüntü oradan kodlayıcıya kadar işlemciye hiç uğramaz.
2. **Dönüştürme:** Direct3D 11 video işlemcisi görüntüyü ölçekler ve NV12'ye çevirir.
3. **Kodlama:** Ekran kartındaki kodlayıcı, Media Foundation üzerinden H.264, HEVC ya da AV1 üretir; gecikme düşüktür, B karesi kullanılmaz. HEVC ve AV1 aynı görüntü için %25 daha az bit hızı alır. Intel kartlarda bit hızı değişkendir ve sabit bir tavanı vardır, çünkü Quick Sync sabit hızlı kipte hız değişikliklerini dikkate almaz. GOS sıkıştırmayı kendiliğinden asla değiştirmez: kart onu kodlayamıyorsa paylaşım başlamaz.
4. **Gönderme:** Her kare 1120 baytlık parçalara bölünür. Parçalar eşit aralıklarla, bit hızının 1,25 katı hızda yola çıkar ve her biri gönderildiği anı taşır.
5. **Ayarlama:** İzleyiciler 250 ms'de bir kaybı ve yolun en hızlı hâline göre ne kadar uzadığını bildirir. GOS en zayıf izleyiciye uyar: yolda 50 ms'den uzun bir kuyruk sürerse bit hızını düşürür, kuyruk eriyince adım adım yeniden yükseltir.
6. **Onarma:** Eksik parçalar yeniden istenir (NACK). Bu yetmezse izleyici anahtar kare ister; bozuk görüntü hiç gösterilmez. Düzenli aralıklarla anahtar kare gönderilmez, bu yüzden görüntü birkaç saniyede bir bulanıklaşmaz.
7. **Gösterme:** İzleme penceresi kareleri paylaşılan bellekten alır, WebCodecs ile ekran kartında çözer ve kartın 3D motorunu kullanmadan bir video öğesinde gösterir.

Linux'ta görüntüyü X11 ya da PipeWire verir, GStreamer kodlar ve çözer, GOS da 3D grafik kullanmadan kendisi çizer. Android'de bu işi MediaProjection ve MediaCodec yapar.

- **Sesler net kalır.** Ev modemleri bir paketi atmadan önce yüzlerce milisaniyelik veri biriktirir; aynı hattaki ses de o kuyrukta beklerdi. GOS kuyruğu daha oluşurken fark eder ve bit hızını zamanında düşürür. 12 Mbps'lik hat, 1 saniyelik tamponu olan bir modem ve 60 FPS'de 4K yayınla yapılan testte sesin gidiş-dönüş süresi 20 ms dolayında kaldı.
- **Hızlı oyunlar görüntüyü dondurmaz.** Kodlayıcı hattın kaldırabileceğinden fazlasını üretirse GOS sıradaki kareyi kodlamak yerine bekler. Yalnızca kare hızı düşer.
- **İzleyen yoksa iş de yok:** izleyici yokken GOS hiçbir şey yakalamaz, kodlamaz ve göndermez.
- **Görüntü başkasının üzerinden aktarılmaz,** çünkü dolaylı yol o kişinin bağlantısına ve sesine yük olurdu. Aynı nedenle dolaylı giden dosyalar yaklaşık 1,5 Mbps ile sınırlıdır.
- **Bilgisayarın sesi** WASAPI'nin işlem geri döngüsüyle (process loopback) yakalanır; GOS'un kendi sesleri buna girmez. İzleyicilere stereo Opus olarak gider (128 kbps, Ghost odalarında 96 kbps). Windows 10 sürüm 2004 ya da üstü gerekir.
- **Arka planda ve oyun oynarken** ses, Windows'un ses sınıfında (MMCSS) çalışır. GOS verimlilik kısıtlamasını kendisi için kapatır ve paylaşım ekran kartında yüksek öncelik alır. Linux'ta bu iş parçacıklarına önceliği RealtimeKit (`rtkit`) verir.
- **Görev Yöneticisi %0 GPU mu gösteriyor?** Grafiği 3D motoruyla başlar. **Video Encode** ya da **Video Decode**'u seç (Intel kartlarda kodlama da "Video Decode" altında görünür). İzleyen tarafta çözme işi **Microsoft Edge WebView2** sürecine aittir.
- **Gecikme** iyi bir ağda yaklaşık 100–200 ms'dir.

Intel Iris Xe grafikli bir dizüstünde ölçüldü: 120 FPS'de 1920×1080 eksiksiz ulaşıyor (355 karenin 355'i) ve yayın yaklaşık 0,6 saniyede başlıyor. Aynı kart 120 FPS'de 2560×1440 ve 3840×2160 çözünürlüklerini de kabul ediyor.

## <a id="video"></a>Görüntülü arama

Kameranın ekran paylaşımının yanında kendi kanalı vardır ve aynı yoldan gider: eşit aralıklarla gönderilen küçük parçalar, kayıp bildirimleri, yeniden isteme. Ses her zaman önce gelir.

1. **Yakalama:** Windows'ta Media Foundation, Linux'ta GStreamer üzerinden V4L2, Android'de Camera2; 60 FPS'ye kadar, Ghost odalarında 15. Çoğu USB kamera görüntüyü MJPG olarak verir; GOS yalnızca göndereceği kareleri çözer.
2. **Kodlama:** her cihaz çözebildiği için hep H.264. İşi ekran kartı ya da telefonun video çipi yapar. Uygunu yoksa işlemci yapar ve görüntü en fazla 720p 30 FPS olur.
3. **Uyarlama:** izleyen herkese ayrı bir kopya gider, bu yüzden kopya başına sınır izleyen sayısına bağlıdır: bir kişide 6 Mbps, iki kişide 3 Mbps, üç kişide 1,8 Mbps, 4–5 kişide 1 Mbps, daha kalabalıkta 700 kbps. Ghost odalarında bir kişide 400, daha fazlasında 250 kbps. Görüntünün boyu hızı izler: 3,8 Mbps'den itibaren 1080p 60 FPS, 2 Mbps'den itibaren 1080p 30 FPS, 900 kbps'den itibaren 720p, 420'den itibaren 480p, 200'den itibaren 360p, altında 240p. İzleyen, penceresinin boyunu ve yetişemediğini bildirir; ona gerekenden büyüğü gönderilmez. Yetişemediyse bir süre sonra bir üst boy yeniden denenir.
4. **Gösterme:** görüntülü görüşme penceresi hepsini WebCodecs ile çözer. Linux'ta GStreamer çözer, GOS kendisi çizer.

- **Görüntü yalnızca bakana gider:** görüntülü görüşme penceresi açık olanlara gönderilir. Kimseye gerekmiyorsa kodlanmaz bile.
- **Doğrudan aramanın çalma mesajında** aramanın görüntülü olduğu yazar. Eski sürümler bunu yok sayar ve her zamanki gibi çalar.
- **Pencereyi kapatınca kameran kapanır.** Android'de GOS ekranda değilken de durur, çünkü sistem kamerayı arkadaki uygulamalara bırakmaz.

Aynı bilgisayardaki iki kopya arasında, kamera yerine bir deneme kaydıyla ölçüldü: pencere yaklaşık 0,4 saniyede açılır, ilk görüntü *Gör*'e bastıktan yaklaşık 1,5 saniye sonra gelir, 1080p 60 FPS'ye yaklaşık 6 saniyede çıkılır.

## <a id="voices"></a>Ses efektleri

Efekt konuşan kişinin cihazında uygulanır, bu yüzden diğerlerinin belirli bir sürüme ihtiyacı yoktur.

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

- **İnsan sesleri** (kadın, erkek, sincap, dev, iblis) sabit yarım ton kaydırmaz: konuşanın kendi ortalama perdesini birkaç saniyede öğrenir ve sesi **hedef perdeye** taşır; tını da konuşanın ses yolu boyuna göre ayarlanır. Böylece kalın bir erkek sesi de, ince bir kadın sesi de aynı hedefe ulaşır.
- Perde kaydırma TD-PSOLA ile yapılır ve taneler **gırtlak darbelerine hizalanır**. Bu efektler sese **~43 ms** gecikme ekler.
- Robot, 8-bit, cyborg ve fısıltı katmanları LPC ses kodlayıcıyla (vocoder) yapılır: ağız şekli her 10 ms'de çıkarılır, ses kaynağı yapay bir kaynakla değiştirilir; "s", "ş" gibi sesler gürültüyle seslendirilir.
- Yankılar 8 hatlı FDN yankısıdır (metalik çınlama yok). Tüm efektlerin ses yüksekliği orijinale eşitlenmiştir.
- Her efekt bir çekirdeğin %0,1–0,8'ini kullanır.

### AI sesleri

- **Beatrice 2**, ağın GOS için baştan yazılmış hâliyle ve yalnızca işlemcide çalışır; yaklaşık 30 ms gecikme ekler.
- **RVC v2**, ONNX Runtime ile çalışır: Windows'ta DirectML, Linux'ta Vulkan üzerinde WebGPU. Ek dosyalar bir kez indirilir ve programın içindeki SHA-256 değerleriyle denetlenir. ONNX Runtime'ın Microsoft'a göndereceği kullanım verileri kapalıdır. RTX 3050 Ti'lı bir dizüstünde konuşurken ekran kartının %25–50'si kullanılır, susarken neredeyse hiçbiri.
- **Perde aralığı:** GOS, modelin hangi perdeleri öğrendiğini RVC dosyasından okur ve kaydırıcıyı bunlarla sınırlar. RVC'nin resmî 40k ya da 48k modelinden eğitilmemiş modellerde bu mümkün değildir.
- **Modeller program değil, veridir.** GOS dosyalardan yalnızca sayıları okur, içlerindeki hiçbir kodu çalıştırmaz.

## <a id="data"></a>Veri dosyası

- `GOS-data.gos` rastgele bir anahtarla şifrelidir (XChaCha20-Poly1305). Bu anahtar Windows hesabınla kilitlenir (DPAPI); yani dosya tek başına başka bir bilgisayarda açılamaz.
- Linux'ta anahtarı, `~/.config/com.mokoko.app/hesap.anahtar` dosyasındaki ikinci bir anahtar kilitler; onu yalnızca senin kullanıcın okuyabilir. Android'de dosya uygulamanın özel alanında durur.
- **Dışa aktarılan dosyalar** senin seçtiğin parolayla korunur: 256 MB'lık Argon2id, ardından XChaCha20-Poly1305.
- **Varlığını Yok Et** önce anahtarın üzerine yazar ve onu siler. Anahtar olmadan diskte kalan şifreli artıklar işe yaramaz. İndirilenler'dekiler gibi hiç şifrelenmemiş dosyaların da üzerine yazılır, ama bir SSD eski blokları bir süre saklayabilir.

## <a id="resources"></a>Kaynak kullanımı

Windows'ta ölçülen (4 çekirdekli, 8 iş parçacıklı dizüstü; Görev Yöneticisi'nin gösterdiği bellek; uygulama + tüm WebView2 süreçleri):

| Durum | Bellek | CPU (tüm çekirdeklerin) |
|---|---|---|
| Açılış ekranı, boşta | ~80 MB | ~%0,1 |
| Görüşmede, pencere açık | ~90 MB | ~%0,5–1,2 (konuşulurken daha çok) |
| Görüşmede, simge durumunda | ~65 MB | ~%0,6–0,7 (neredeyse tamamı ses işleme) |
| Hareketli görüntü paylaşırken (720p60) | ~85–130 MB | ~%2–3 |
| Hareketli görüntü izlerken (720p60) | ~220 MB | ~%5–8 |

**Tepside** WebView2 uyutulur ve Windows belleğini geri alır: 1 dakika sonra **~14 MB** (uyutmadan ~70 MB). Görüşme, sesler ve yayın uykudan etkilenmez; pencere açılınca kaldığı yerden sürer.

Görüşme ~10 MB ekler ve bellek uzun görüşmede sabit kalır. Pencere ~0,3 sn'de açılır, bağlantı kodu ~1 sn'de hazır olur.

GOS nasıl küçük kalıyor:

- Arayüz framework'süz düz HTML/CSS/JS, sistem fontu, satır içi SVG simgeler: hiçbir şey indirilmez.
- Durum yalnızca görüşmedeyken sorgulanır (bağlıyken 5, beklerken 2 kez/sn). Pencere simge durumuna küçültülünce veya gizlenince sorgulama **tamamen durur**. Sayfaya yalnızca değişen değerler yazılır (aynı metni yeniden yazmak bile tarayıcıya gereksiz stil/boyama işi yaptırır).
- Animasyonlar yalnızca `transform`/`opacity` ile yapılır (sayfa bunlar için yeniden yerleştirilmez), bulanıklık efekti yoktur.
- WebView2 hafif modda açılır: GPU hızlandırma, arka plan ağ trafiği, çeviri/SmartScreen/eklenti gibi tarayıcı özellikleri kapalıdır, JavaScript motoru `lite-mode`'dadır. GPU ve ağ servisleri ayrı süreç yerine ana WebView2 sürecinde çalışır (iki süreç ve ~20 MB daha az; ayrı GPU süreci boştayken bile CPU harcıyordu).
- Ses efektleri bir çekirdeğin %0,1–0,8'ini kullanır (perde araması SIMD'e uygun yazıldı, pencere fonksiyonu tablodan okunur, çok katmanlı efektlerde perde bir kez aranıp paylaşılır, sessizlikte "denormal" sayı yavaşlaması kapatılır).

## <a id="build"></a>Derleme

[Rust](https://rustup.rs) gerekir. CMake, C derleyicisi ya da Node.js gerekmez.

**Uygulama:**

```powershell
cargo build --release -p mokoko-gui
```

Bu komut, bütün arayüzü içinde taşıyan `target\release\GOS.exe` dosyasını üretir. Windows 10 ve 11 ile gelen WebView2'yi kullanır.

**Komut satırı sürümü:**

```powershell
cargo build --release
```

Bu komut `target\release\mokoko-cli.exe` dosyasını üretir: yaklaşık 3 MB'lık tek dosya, başka hiçbir şeyin kurulu olması gerekmez.

`.\paketle.ps1` ikisini de derler; programları ve lisansları `dagitim\GOS\` klasöründe toplar. Linux'ta derlemek için gereken paketler [`release.yml`](../.github/workflows/release.yml) dosyasında yazar.

**Android:**

```bash
ANDROID_HOME=… JAVA_HOME=… bash gui/android/derle.sh
```

Bu komut `gui/android/app/build/outputs/apk/release/app-release.apk` dosyasını üretir. Android SDK (platform 36, build tools 35 ve `gui/android/ortam.sh` içinde yazan NDK sürümü), Java 17 ve `rustup target add aarch64-linux-android` gerekir. Windows'ta Git Bash içinde çalıştır. Anahtar verilmezse (`GOS_ANAHTAR_DOSYA`, `GOS_ANAHTAR_PAROLA`) APK, bilgisayarındaki hata ayıklama anahtarıyla imzalanır: kurulabilir ama yayımlanmış bir GOS'u güncelleyemez, çünkü Android yalnızca aynı imzayı taşıyan güncellemeleri kabul eder.

## <a id="releases"></a>Güncellemeler ve sürümler

**GOS kendini nasıl günceller:** GitHub'a son sürümü sorar, sistemine uygun dosyayı HTTPS ile ve yalnızca bu depodan indirir; boyutunu, türünü ve geliştiricinin **Ed25519 imzasını** denetler. Sonra kendini yeni dosyayla değiştirip yeniden başlar. Geçerli bir imza yoksa hiçbir şey kurulmaz. **Android'de** GOS'un kendisi hiçbir şey kurmaz, bunun için izin de istemez: imzayı, GitHub'ın dosya için bildirdiği SHA-256 özetiyle denetler ve indirmeyi tarayıcıda açar. Kurulumu sana Android sorar.

İmza anahtarı yalnızca geliştiricinin bilgisayarındadır, GitHub'da değil. GitHub hesabını ele geçiren biri bile bir güncelleme kurduramaz. İmza sürüm numarasını da kapsar; eski bir dosya yeni sürüm gibi gösterilemez. Bu denetim yalnızca ilk indirmeyi kapsamaz. Onun için sürüm notlarındaki SHA-256 özetini karşılaştır.

**Sürüm yayımlamak** (geliştirici için):

1. `Cargo.toml`, `gui/Cargo.toml` ve `gui/tauri.conf.json` içindeki `version` değerini artır, commit et ve aynı numaralı bir etiket gönder (`git tag v1.2.0`, `git push origin v1.2.0`). İş akışı uyuşmayan etiketi kabul etmez.
2. GitHub Actions `GOS.exe`, `GOS-Setup.exe` (`kurulum/gos.nsi` dosyasından, NSIS ile), AppImage, `.deb` ve APK dosyalarını derleyip sürümü yayımlar. APK bu sırada depo sırlarındaki Android anahtarıyla imzalanır.
3. Yayımlanan dosyaları indir ve kendi bilgisayarında imzala:

   ```powershell
   cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS.exe
   cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS-x86_64.AppImage linux
   cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS.apk android
   ```

4. `imzalar/` klasöründeki yeni dosyaları `main` dalına gönder. O zamana kadar GOS, sürümün henüz imzalanmadığını söyler.

Anahtar `%USERPROFILE%\.ghost50-imza` klasöründedir. Yedeğini al ve depoya asla koyma. Projeyi çatallarsan `-- anahtar` ile kendi anahtarını oluştur.

## <a id="cli"></a>Komut satırı

`mokoko-cli.exe` penceresiz görüşme yapar. Yazıları ve seçenek adları Türkçedir.

```powershell
# Buluşma noktasına gir (en fazla 8 kişi)
mokoko-cli.exe --oda valheim-ekibi --sifre "parola" --ad Ayla

# Birini koduyla, sunucusuz ara
mokoko-cli.exe --hedef 198.51.100.7:51234 --sifre "ortak-parola"

# Seçenek verilmezse kendi kodunu gösterir, gerisini sorar
mokoko-cli.exe
```

Görüşme sırasında şunlardan birini yazıp Enter'a bas:

| Girdi | Ne yapar |
|---|---|
| *(yalnızca Enter)* | mikrofonu kapatır ve açar |
| `+`, `-` | sesi artırır, azaltır (üç adım için `+++`) |
| `e` | sonraki ses efekti; `robot` gibi bir efekt adı yazarsan doğrudan o seçilir |
| `q` | çıkar |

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

**Kendi kendine test:** `mokoko-cli.exe --test --sifre test --kayip 15` sesini kodlar, şifreler, ağ katmanından geçirir ve sana geri çalar. `--kayip 15` paketlerin %15'ini bilerek düşürür.

### Durum satırı

Komut satırı sürümü 5 saniyede bir durum satırı yazar:

```
📶 RTT 32 ms | kayıp %3.1 (yedekten kurtarılan 41, tahmin edilen 2) | geç 0 | tampon 60 ms (hedef 60 ms) | boşalma 0
   🎤 mikrofonun -34 dB | otomatik kazanç +16 dB | 🔊 hoparlör %100
```

- **yedekten kurtarılan**: kaybolan ama bir sonraki paketteki kopyadan kayıpsız geri getirilen kareler
- **tahmin edilen**: art arda kaybolduğu için PLC ile doldurulan kareler
- **geç**: jitter tamponuna yetişemeyen paketler. Artıyorsa tampon kendini büyütür
- **boşalma**: hoparlöre zamanında ses yetişmediği an sayısı. Sürekli artıyorsa bilgisayar fazla yükte demektir
- **mikrofonun … dB**: konuşurken mikrofonunun ham seviyesi. -45 dB'nin altındaysa Windows'ta *Ayarlar → Sistem → Ses → Giriş* altından mikrofon seviyesini artır. AGC en fazla +30 dB yükseltebilir.
- **otomatik kazanç**: AGC'nin şu an uyguladığı yükseltme

## <a id="architecture"></a>Mimari

```
Mikrofon ─► halka tampon ─► 48 kHz'e dönüştür ─► yankı engelleme ─► DeepFilterNet3 ─► AGC ─► ses efekti ─► Opus kodla ─► [şifrele] ─► UDP, odadaki herkese ──┐
                                                                                                                                          │
Hoparlör ◄─ halka tampon ◄─ cihaz hızına dönüştür ◄─ karıştır ◄─ kişi başına: Opus çöz / PLC ◄─ jitter ◄─ [çöz] ◄─────────────────────────┘
```

Her paket şifrelidir ve içi `[tür:1][gönderen kimliği:8][…]` biçimindedir. Türler: 1 ses, 2 ping (ad ve ulaşılabilen kişilerle), 3 pong, 4 ve 5 aktarılan paketler, 6 ayrıldı; 7 mesaj, 8 onay, 9–11 dosyalar; 21–26 ekran paylaşımı; 27 sesin yedek kopyası açık ya da kapalı; 28 kişilerin görselleri; 29 kurulan odanın durumu; 30–34 kamera. Eski sürümler bilmedikleri türleri yok sayar.

Ses geri çağrıları kilitsiz halka tamponlar kullanır; ağ ya da kodlayıcı yavaşlasa bile ses takılmaz.

### Görüşme motoru: `src/`

| Dosya | Ne yapar |
|---|---|
| `engine.rs` | görüşmenin kalbi: kim var, herkese gönderme, aktarma, karıştırma, istatistikler |
| `room.rs`, `signal.rs` | odalar ve birbirini bulma; üç sunucuyu aynı anda kullanan küçük bir MQTT istemcisi |
| `yonet.rs` | kurulan odalar: imzalı durum, kapı, susturma, çıkarma ve kilitleme |
| `ekip.rs`, `hat.rs` | ekipler ve doğrudan aramalar: davet kodları, GOS kimlikleri, şifreli çaldırma |
| `ekip/sohbet.rs`, `parca.rs` | ekip sohbeti; sesli mesajları ve çıkartmaları görüşme olmadan parça parça gönderme |
| `chat.rs`, `gecmis.rs` | mesajlar, dosya aktarımı ve şifreli sohbet geçmişi |
| `sesli.rs`, `cikartma.rs` | sesli mesajlar ve çıkartma dosyaları |
| `temiz/` | resim, video, ses ve belgelerdeki gizli bilgileri ayıklar |
| `crypto.rs`, `keyring.rs` | paroladan anahtara, görüşmeye özel anahtarlar, güvenlik kodu |
| `kasa.rs` | şifreli veri dosyası: dışa ve içe aktarma, üzerine yazarak silme |
| `tor.rs` | Ghost modu: Tor (Arti), gizli adres, sabit hızlı trafik |
| `stun.rs` | internetteki adresi ve NAT türünü bulur |
| `audio*.rs`, `pulse.rs` | Windows, Linux ve Android'de mikrofon ve hoparlör |
| `jitter.rs`, `esnek.rs`, `plc.rs` | geciken paketleri sıralar, perdeyi değiştirmeden konuşmayı uzatıp kısaltır, boşlukları doldurur |
| `dfn.rs`, `denoise.rs` | kendi çıkarım kodumuz ve 8 bitlik ağırlıklarla gürültü bastırma (DeepFilterNet3): 0,2 dB farkla aynı kalite, işlemci süresinin dörtte biri |
| `yanki.rs`, `agc.rs` | yankı engelleme (frekans alanında Kalman süzgeci) ve otomatik kazanç |
| `codec.rs`, `resample.rs` | Opus ve örnekleme hızı dönüşümü |
| `cue.rs`, `fon.rs` | uygulama sesleri ve fon müziği; hepsi kodla üretilmiştir |
| `portre.rs` | görüşmedeki kişilerin görselleri |
| `oncelik.rs`, `saat.rs` | zamanı kritik iş parçacıklarına öncelik; cihaz uyurken de ilerleyen saat |
| `main.rs` | komut satırı sürümü |

`unsafe-libopus`'un (libopus'un C'den Rust'a otomatik çevirisi) **yerleşik PLC ve FEC'i hatalıdır**: kayıp karede sinyali tam ölçeğe fırlatıp hoparlörde patlamaya yol açıyordu (ölçüldü). Bu yüzden bu iki özellik kapalı. Yerine uygulama düzeyinde yedekleme ve `src/plc.rs`'deki kendi gizleyicimiz kullanılıyor.

### Sesler: `src/voice/`, `src/rvc/`

| Dosya | Ne yapar |
|---|---|
| `voice/` | ses efektleri: perde bulucu, perde kaydırıcı (TD-PSOLA), LPC vocoder, yankı ve diğerleri |
| `ai.rs`, `aimodel.rs` | AI seslerini çalıştırma; modelleri açma, denetleme ve listeleme |
| `beatrice.rs` | işlemcide Beatrice 2 |
| `rvc/` | ekran kartında RVC v2 |

### Ekran paylaşımı: `src/video/`

| Dosya | Ne yapar |
|---|---|
| `capture.rs`, `gpu.rs`, `encoder.rs`, `pipeline.rs` | Windows'ta yakalama, dönüştürme ve kodlama |
| `transport.rs` | parçalar, eşit aralıklı gönderme, yeniden isteme, bit hızı denetimi |
| `loopback.rs`, `ses_win.rs` | GOS'un kendisi hariç bilgisayar sesi |
| `anlik.rs`, `kayit.rs`, `pencere.rs` | ekran görüntüsü, kayıt, paylaşılabilecek pencereler |
| `linux/` | aynısının Linux karşılığı: GStreamer, X11, Wayland portalı, PipeWire |
| `kamera.rs`, `kamera_win.rs`, `linux/kamera.rs` | görüntülü aramanın kamerası: açma, boyu seçme, kodlama |
| `android.rs` | telefonun ekranı ve kamerası |

### Uygulama: `gui/`

| Dosya | Ne yapar |
|---|---|
| `ui/` | arayüz; çeviriler `i18n.js` içinde, sohbetler `sohbet.js`, çıkartmalar `cikartma*.js`, emojiler `emoji/`, izleme penceresi `izle.*`, görüntülü görüşme `kamera.*` |
| `src/lib.rs` | pencereler, bildirim alanı ve arayüz komutları |
| `src/veri.rs`, `src/gecmis.rs` | kullanıcının veri dosyası ve sohbet geçmişi |
| `src/ekip.rs`, `src/yazisma.rs` | çalma penceresi, kişiler, mesajlar, sesli mesajlar ve çıkartmalar |
| `src/yayin.rs`, `src/halka.rs`, `src/sahne.rs` | ekran paylaşımı; kareleri izleme penceresine verir (Windows) ya da çizer (Linux) |
| `src/kamera.rs`, `src/duvar.rs` | görüntülü arama: kendi kameran ve herkesin görüntüsü; Linux'ta `duvar.rs` çizer |
| `src/anlik.rs`, `src/anlik_ayar.rs`, `src/kisayol_*.rs` | ekran görüntüsü ve kayıt, ayarları ve kısayollarıyla |
| `src/guncelle.rs`, `src/imza.rs`, `src/sponsor.rs` | güncellemeler, imza denetimi, imzalı sponsor listesi |
| `src/aises.rs`, `src/destek.rs` | AI sesleri ve RVC'nin ek dosyaları |
| `src/otobaslat.rs`, `src/uyku.rs`, `src/cizim.rs` | sistemle başlama, bildirim alanındayken uyutma, Linux'ta OpenGL'siz çizim |
| `src/kurulum.rs`, `kurulum/gos.nsi` | kurulmuş kopya ve kurulum programı |

### Android: `gui/android/`

| Dosya | Ne yapar |
|---|---|
| `Kopru.kt`, `gui/src/android.rs` | Kotlin ile Rust arasındaki köprü |
| `Hizmet.kt`, `Nabiz.kt` | arka plan hizmeti; beklerken telefonun uyuyabilmesini sağlayan nabız |
| `CagriActivity.kt`, `Bildirimler.kt` | gelen arama ekranı ve bildirimler |
| `Ekran.kt`, `EkranSes.kt`, `Kayit.kt` | ekranı ve sesini yakalama, kayıt |
| `Goruntu.kt`, `IzleActivity.kt` | paylaşılan ekranı izleme |
| `Kamera.kt`, `KameraActivity.kt` | telefonun kamerası ve görüntülü görüşme ekranı |
| `Ses.kt` | sesin nereden çıkacağı: hoparlör, ahize, kulaklık |
| `derle.sh` | APK'yı derler |

### Araçlar: `araclar/`

| Dosya | Ne yapar |
|---|---|
| `fon_muzigi.py` | fon müziğini besteler |
| `gurultu_modeli.py` | gürültü bastırma modelini GOS'un kendi biçimine çevirir (`src/dfn3ll.bin`) |
| `rvc*.py`, `rmvpenet.py` | RVC'nin ağlarını hazırlar |
| `emoji_listesi.py` | emoji listesini ve adlarını Unicode'un verisinden hazırlar |

`yamalar/rdrand`, Arti'nin kullandığı küçük bir kitaplığın yerine geçer. Aslı, Linux çekirdeği eski olan telefonlarda Ghost odası kurulurken GOS'u kapatıyordu.

## <a id="sponsors"></a>Sponsor listesi

Uygulama sponsor listesini parşömen açılınca bu deponun `sponsorlar/` klasöründen alır (en fazla 6 saatte bir, Ghost modunda asla); böylece sponsorlar yeni sürüm çıkmadan değişebilir. Liste güncellemelerle aynı anahtarla imzalıdır ve uygulama imzasız hiçbir şeyi göstermez; liste alınırken GitHub IP adresini görür. **Geliştirici için:** `sponsorlar\liste.txt` dosyasını düzenle, görselleri `sponsorlar\kaynak\` klasörüne koy ve `.\sponsor.ps1` çalıştır. Betik görselleri küçültür, listeyi imzalar, ana sayfadaki tabloyu ve `SPONSORS.md`'yi günceller, sorduktan sonra gönderir.

## <a id="licenses"></a>Lisanslar

GOS'un kendisi [MIT lisansıyla](../LICENSE) yayımlanır.

Kullanılan üçüncü taraf bileşenlerin kendi lisansları vardır; gürültü bastırma için gömülü DeepFilterNet3'ün lisansları [`lisanslar/`](../lisanslar) klasöründedir. AI ses motoru, Project Beatrice'in MIT lisanslı eğitim aracındaki ağların sıfırdan yazılmış hâlidir (`lisanslar/Beatrice-Trainer-LICENSE-MIT.txt`). RVC ağı, MIT lisanslı RVC projesindekinin yeniden yazımıdır; isteğe bağlı RVC desteğinde ONNX Runtime ve ContentVec (MIT), RMVPE (Apache-2.0) ile Microsoft DirectML, Linux'ta onun yerine ONNX Runtime'ın WebGPU eklentisi (MIT) bulunur (lisansları `lisanslar/` klasöründe ve indirilen pakettedir).

Emoji listesi ve adları Unicode'un verisinden gelir; lisansı [`gui/ui/emoji/LICENSE.txt`](../gui/ui/emoji/LICENSE.txt) dosyasındadır.
