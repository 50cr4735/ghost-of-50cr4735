// Ghost of 50cr4735 — dil desteği (Türkçe, English, Deutsch, Русский, 中文).
//
// Kaynak metinler Türkçedir; sözlük Türkçe metni anahtar olarak kullanır: "Türkçe": [English, Deutsch, Русский, 中文].
// - Sayfadaki her yazı (yeni eklenen ya da değişen dahil) ekrana çıkarken çevrilir; arka uçtan (Rust) gelen
//   hata ve durum mesajları da böyle yakalanır.
// - {0}, {1} … içeren anahtarlar kalıptır: "Tor ağına bağlanılıyor… %45" → "Connecting to the Tor network… 45%".
// - Bulunamayan bileşik metinler " · ", " — " ve ": " yerlerinden bölünüp parça parça çevrilir.
// - translate="no" olan öğelerin içi (kişi adları, oda adı, sohbet mesajları) hiç çevrilmez.
// - data-i18n olan öğeler (içinde <b> gibi biçim olan cümleler) bütün olarak çevrilir.
"use strict";
(() => {
  const LANGS = ["tr", "en", "de", "ru", "zh"];
  const NAMES = { tr: "Türkçe", en: "English", de: "Deutsch", ru: "Русский", zh: "中文" };
  const LOCALE = { tr: "tr-TR", en: "en-US", de: "de-DE", ru: "ru-RU", zh: "zh-CN" };

  // ── Sözlük: "Türkçe": [English, Deutsch, Русский, 中文] ──────────────────────────────
  const D = {
    // ── Android ──
    "Arka planda bağlı kal": ["Stay connected in the background", "Im Hintergrund verbunden bleiben", "Оставаться на связи в фоне", "在后台保持连接"],
    "GOS ekranda değilken de aramalar ve ekip çağrıları gelir. Bunun için sessiz bir bildirim hep durur": ["Calls and team rings arrive even when GOS isn't on screen. A silent notification stays visible for this", "Anrufe und Team-Klingeln kommen auch an, wenn GOS nicht auf dem Bildschirm ist. Dafür bleibt eine stille Benachrichtigung sichtbar", "Звонки и вызовы команды приходят, даже когда GOS не на экране. Для этого всегда видно беззвучное уведомление", "即使 GOS 不在屏幕上，也能收到来电和团队呼叫。为此会一直显示一条静音通知"],
    "Telefon pil tasarrufu için GOS'u uykuya alabilir; o zaman çağrılar gecikir ya da gelmez. Kısıtlamayı kaldırınca GOS daha az pil de harcar: telefon, çağrı beklerken uyuyabilir.": ["To save battery, the phone may put GOS to sleep; calls would then be late or not arrive at all. Without the restriction GOS also uses less battery: the phone can sleep while it waits for calls.", "Um Akku zu sparen, kann das Telefon GOS schlafen legen; dann kommen Anrufe verspätet oder gar nicht an. Ohne die Beschränkung verbraucht GOS auch weniger Akku: Das Telefon kann schlafen, während es auf Anrufe wartet.", "Для экономии заряда телефон может усыпить GOS; тогда вызовы опаздывают или не приходят. Без ограничения GOS ещё и меньше расходует заряд: телефон может спать, ожидая вызовов.", "手机为了省电可能会让 GOS 休眠，这样来电会延迟或收不到。解除限制后 GOS 也更省电：手机在等待来电时可以休眠。"],
    "Pil kısıtlamasını kaldır": ["Remove battery restriction", "Akku-Beschränkung aufheben", "Снять ограничение батареи", "解除电池限制"],
    "Pil kısıtlaması açık kaldı, çağrılar gecikebilir. Giriş ekranındaki ayarlardan kaldırabilirsin.": ["The battery restriction is still on, so calls may arrive late. You can remove it in the settings on the start screen.", "Die Akku-Beschränkung bleibt aktiv, Anrufe können verspätet ankommen. Du kannst sie in den Einstellungen auf dem Startbildschirm aufheben.", "Ограничение батареи осталось, вызовы могут опаздывать. Снять его можно в настройках на начальном экране.", "电池限制仍然开启，来电可能会延迟。可以在开始界面的设置中解除。"],
    "Adın, görselin, ayarların, ekiplerin ve anahtarların telefonda, yalnızca GOS'un açabildiği şifreli bir dosyada durur. Uygulamayı kaldırırsan silinir; başka bir cihaza taşımak için dışa aktar.": ["Your name, picture, settings, teams and keys are kept on the phone in an encrypted file only GOS can open. Uninstalling the app deletes it; export it to move to another device.", "Dein Name, Bild, deine Einstellungen, Teams und Schlüssel liegen auf dem Telefon in einer verschlüsselten Datei, die nur GOS öffnen kann. Beim Deinstallieren wird sie gelöscht; exportiere sie, um auf ein anderes Gerät umzuziehen.", "Имя, изображение, настройки, команды и ключи хранятся на телефоне в зашифрованном файле, который открывает только GOS. При удалении приложения он стирается; чтобы перенести данные на другое устройство, сделай экспорт.", "你的名字、头像、设置、团队和密钥保存在手机上的加密文件中，只有 GOS 能打开。卸载应用会将其删除；要转移到其他设备，请先导出。"],
    "Geçici dosyalar, önbellek ve GOS'a verdiğin izinler": ["Temporary files, cache and the permissions you gave GOS", "Temporäre Dateien, Cache und die Berechtigungen, die du GOS gegeben hast", "Временные файлы, кэш и разрешения, выданные GOS", "临时文件、缓存以及你授予 GOS 的权限"],
    "Eklediğim AI seslerini de sil": ["Also delete the AI voices I added", "Auch die von mir hinzugefügten KI-Stimmen löschen", "Удалить и добавленные мной AI-голоса", "同时删除我添加的 AI 语音"],
    "Dışa aktardığın yedekler ve arkadaşlarının cihazlarındakiler silinmez.": ["Backups you exported and what is on your friends' devices aren't deleted.", "Exportierte Sicherungen und Daten auf den Geräten deiner Freunde werden nicht gelöscht.", "Экспортированные копии и данные на устройствах друзей не удаляются.", "你导出的备份以及朋友设备上的内容不会被删除。"],
    "Ekiptekiler kimin çevrimiçi olduğunu görür, görüşmede olmadan da yazışır ve birbirini çaldırır; oda adı ve parola yazılmaz. GOS arka plandayken de çalar. En fazla 8 kişi.": ["Team members see who is online, chat even when nobody is in a call, and ring each other; no room name or password needed. It rings while GOS is in the background too. Up to 8 people.", "Teammitglieder sehen, wer online ist, schreiben sich auch ohne Gespräch und rufen einander an; ohne Raumname und Passwort. Es klingelt auch, wenn GOS im Hintergrund ist. Bis zu 8 Personen.", "Участники видят, кто в сети, переписываются и без разговора и звонят друг другу без имени комнаты и пароля. Звонит, и когда GOS в фоне. До 8 человек.", "团队成员可以看到谁在线，不在通话中也能聊天，并能互相呼叫，无需输入房间名和密码。GOS 在后台时也会响铃。最多 8 人。"],
    "Mikrofonun çok kısık. Telefonu ağzına yaklaştır; mikrofon deliği kapalı olmasın.": ["Your microphone is very quiet. Hold the phone closer and don't cover the microphone hole.", "Dein Mikrofon ist sehr leise. Halte das Telefon näher an den Mund und verdecke die Mikrofonöffnung nicht.", "Микрофон очень тихий. Поднеси телефон ближе ко рту и не закрывай отверстие микрофона.", "你的麦克风音量很小。请把手机靠近嘴边，不要挡住麦克风孔。"],
    "Hoparlör açık": ["Speaker on", "Lautsprecher an", "Громкая связь включена", "扬声器已打开"],
    "Bildirim izni kapalı: GOS ekranda değilken gelen çağrıları ve mesajları duymazsın.": ["Notifications are off: you won't hear calls and messages when GOS isn't on screen.", "Benachrichtigungen sind aus: Anrufe und Nachrichten bemerkst du nicht, wenn GOS nicht auf dem Bildschirm ist.", "Уведомления выключены: если GOS не на экране, ты не услышишь звонки и сообщения.", "通知已关闭：GOS 不在屏幕上时，你听不到来电和消息。"],
    "Bildirim izni kapalı: GOS ekranda değilken gelen çağrıları duymazsın.": ["Notifications are off: you won't hear calls when GOS isn't on screen.", "Benachrichtigungen sind aus: Anrufe hörst du nicht, wenn GOS nicht auf dem Bildschirm ist.", "Уведомления выключены: если GOS не на экране, ты не услышишь звонки.", "通知已关闭：GOS 不在屏幕上时，你听不到来电。"],
    "Bildirim izni kapalı: GOS ekranda değilken gelen çağrıları duymazsın. İstersen ayarlardan açabilirsin.": ["Notifications are off: you won't hear calls when GOS isn't on screen. You can turn them on in the settings.", "Benachrichtigungen sind aus: Anrufe hörst du nicht, wenn GOS nicht auf dem Bildschirm ist. Du kannst sie in den Einstellungen einschalten.", "Уведомления выключены: если GOS не на экране, ты не услышишь звонки. Включить их можно в настройках.", "通知已关闭：GOS 不在屏幕上时，你听不到来电。可以在设置中开启。"],
    "Bildirimleri aç": ["Turn on notifications", "Benachrichtigungen einschalten", "Включить уведомления", "开启通知"],
    "Pil sorusu": ["Battery question", "Akku-Frage", "Вопрос о батарее", "电池询问"],
    "Telefon şimdi GOS'un pil ayarını soracak. “Yok say” ya da “İzin ver”e bas: kısıtlama kalkar, çağrılar gecikmeden gelir.": ["The phone will now ask about GOS's battery setting. Tap “Ignore” or “Allow”: this lifts the restriction, so calls arrive without delay.", "Das Telefon fragt jetzt nach der Akku-Einstellung für GOS. Tippe auf „Ignorieren“ oder „Zulassen“: Das hebt die Beschränkung auf, und Anrufe kommen ohne Verzögerung an.", "Сейчас телефон спросит о настройке батареи для GOS. Нажми «Игнорировать» или «Разрешить»: ограничение снимется, и звонки будут приходить без задержки.", "手机接下来会询问 GOS 的电池设置。请点“忽略”或“允许”：限制会被解除，来电不会延迟。"],
    "Bir ayar daha gerekiyor": ["One more setting", "Noch eine Einstellung", "Нужна ещё одна настройка", "还需要一项设置"],
    "Bu telefon, uygulamaların kendiliğinden başlamasını engeller: telefon yeniden başlayınca ya da GOS güncellenince sen GOS'u açana kadar çağrılar gelmez. Açılacak listede GOS'un anahtarını kapat, çıkan pencerede üç seçeneği de açık bırak.": ["This phone stops apps from starting on their own: after the phone restarts or GOS is updated, calls won't arrive until you open GOS. In the list that opens, turn off the switch next to GOS and leave all three options on in the window that appears.", "Dieses Telefon hindert Apps daran, von selbst zu starten: Nach einem Neustart des Telefons oder einem Update von GOS kommen keine Anrufe an, bis du GOS öffnest. Schalte in der Liste, die sich öffnet, den Schalter bei GOS aus und lass im folgenden Fenster alle drei Optionen an.", "Этот телефон не даёт приложениям запускаться самим: после перезагрузки телефона или обновления GOS звонки не приходят, пока ты не откроешь GOS. В открывшемся списке выключи переключатель у GOS, а в появившемся окне оставь включёнными все три пункта.", "这部手机会阻止应用自行启动：手机重启或 GOS 更新后，在你打开 GOS 之前不会收到来电。请在打开的列表中关闭 GOS 的开关，并在弹出的窗口中保持三个选项全部开启。"],
    "Uygulama başlatma ayarını aç": ["Open the app launch setting", "App-Start-Einstellung öffnen", "Открыть настройку запуска", "打开应用启动设置"],
    "Ayarı aç": ["Open the setting", "Einstellung öffnen", "Открыть настройку", "打开设置"],
    "Ayarları aç": ["Open settings", "Einstellungen öffnen", "Открыть настройки", "打开设置"],
    "Şimdi değil": ["Not now", "Nicht jetzt", "Не сейчас", "以后再说"],
    "Mikrofon izni kapalı": ["Microphone access is off", "Mikrofonzugriff ist aus", "Нет доступа к микрофону", "麦克风权限已关闭"],
    "GOS'un sesini iletebilmesi için mikrofon izni gerekiyor. Android artık sormuyor: açılacak sayfada İzinler bölümünden mikrofona izin ver, sonra yeniden dene.": ["GOS needs microphone access so others can hear you. Android no longer asks: on the page that opens, allow the microphone under Permissions, then try again.", "GOS braucht Zugriff auf das Mikrofon, damit andere dich hören. Android fragt nicht mehr: Erlaube auf der Seite, die sich öffnet, unter „Berechtigungen“ das Mikrofon und versuche es dann erneut.", "GOS нужен доступ к микрофону, чтобы тебя слышали. Android больше не спрашивает: на открывшейся странице разреши микрофон в разделе «Разрешения» и попробуй ещё раз.", "GOS 需要麦克风权限，别人才能听到你。Android 不会再询问：请在打开的页面的“权限”中允许使用麦克风，然后重试。"],
    "Hoparlör kapalı; telefonu kulağına tut": ["Speaker off; hold the phone to your ear", "Lautsprecher aus; halte das Telefon ans Ohr", "Громкая связь выключена; поднеси телефон к уху", "扬声器已关闭；请将手机贴近耳朵"],
    "Ses kulaklıktan geliyor": ["Audio is playing through your headphones", "Der Ton kommt aus den Kopfhörern", "Звук идёт через наушники", "声音正从耳机播放"],
    "Ses Bluetooth kulaklıktan geliyor": ["Audio is playing through your Bluetooth headset", "Der Ton kommt aus dem Bluetooth-Headset", "Звук идёт через Bluetooth-гарнитуру", "声音正从蓝牙耳机播放"],
    "Sende {0} yüklü. Güncellersen indirilir; kurmak için Android senden onay ister.": ["You have {0} installed. Updating downloads the new version; Android then asks you to confirm the installation.", "Installiert ist {0}. Beim Aktualisieren wird die neue Version geladen; danach bittet Android dich, die Installation zu bestätigen.", "Установлена версия {0}. Обновление загрузится, затем Android попросит подтвердить установку.", "你安装的是 {0}。更新会先下载新版本，然后由 Android 请你确认安装。"],
    "Güncelleme hazır; görüşme bitince kurulacak": ["Update ready; it will be installed when the call ends", "Update bereit; es wird nach dem Gespräch installiert", "Обновление готово; оно установится после разговора", "更新已就绪；通话结束后安装"],
    "Kurulumu aç": ["Open installer", "Installation öffnen", "Открыть установку", "打开安装窗口"],
    "İndirildi. Android'in açtığı pencerede güncellemeyi onayla.": ["Downloaded. Confirm the update in the window Android opened.", "Heruntergeladen. Bestätige das Update im Fenster, das Android geöffnet hat.", "Загружено. Подтверди обновление в окне Android.", "已下载。请在 Android 打开的窗口中确认更新。"],
    "Android'in uygulama kurucusu açılamadı": ["Couldn't open Android's installer", "Das Android-Installationsprogramm konnte nicht geöffnet werden", "Не удалось открыть установщик Android", "无法打开 Android 安装程序"],
    "Bu yayın {0} ile gönderiliyor ama telefonun bu biçimi çözemiyor. Yayıncı sıkıştırmayı H.264 yaparsa izlenebilir.": ["This stream uses {0}, but your phone can't decode that format. It can be watched if the streamer switches to H.264.", "Diese Übertragung nutzt {0}, aber dein Telefon kann dieses Format nicht dekodieren. Mit H.264 beim Übertragenden wird sie sichtbar.", "Эта трансляция идёт в {0}, но твой телефон не умеет декодировать этот формат. Её можно будет смотреть, если транслирующий выберет H.264.", "此共享使用 {0}，但你的手机无法解码该格式。共享者改用 H.264 后即可观看。"],
    "Yayının {0} ile gidiyor ama telefonun bu biçimi çözemiyor. {0} çözebilen izleyiciler yayını görüyor.": ["Your stream is being sent in {0}, but your phone can't decode that format. Viewers who can decode {0} see it.", "Deine Übertragung wird in {0} gesendet, aber dein Telefon kann dieses Format nicht dekodieren. Zuschauer, die {0} dekodieren können, sehen sie.", "Твоя трансляция идёт в {0}, но твой телефон не умеет декодировать этот формат. Зрители, у которых {0} поддерживается, её видят.", "你的共享以 {0} 发送，但你的手机无法解码该格式。能解码 {0} 的观众可以看到。"],
    "Telefonun video çözücüsü açılamadı. Video kullanan başka uygulamaları kapatıp yeniden dene.": ["Your phone's video decoder couldn't be opened. Close other apps that use video and try again.", "Der Videodecoder deines Telefons konnte nicht geöffnet werden. Schließ andere Apps, die Video nutzen, und versuch es erneut.", "Не удалось открыть видеодекодер телефона. Закрой другие приложения, использующие видео, и попробуй снова.", "无法打开手机的视频解码器。请关闭其他使用视频的应用后重试。"],
    "Mikrofon izni verilmedi. Android ayarlarında GOS'a mikrofon izni ver.": ["Microphone permission wasn't granted. Allow it for GOS in Android settings.", "Die Mikrofonberechtigung fehlt. Erlaube sie GOS in den Android-Einstellungen.", "Нет доступа к микрофону. Разреши его для GOS в настройках Android.", "未授予麦克风权限。请在 Android 设置中允许 GOS 使用麦克风。"],
    "Dosya kaydetme izni verilmedi.": ["Permission to save files wasn't granted.", "Die Berechtigung zum Speichern von Dateien fehlt.", "Нет разрешения на сохранение файлов.", "未授予保存文件的权限。"],
    "RVC sesleri telefonda çalışmaz. Beatrice 2 modeli ekle.": ["RVC voices don't run on phones. Add a Beatrice 2 model.", "RVC-Stimmen laufen nicht auf Telefonen. Füge ein Beatrice-2-Modell hinzu.", "Голоса RVC не работают на телефоне. Добавь модель Beatrice 2.", "RVC 语音无法在手机上运行。请添加 Beatrice 2 模型。"],
    "Bunu açabilecek bir uygulama bulunamadı": ["No app found that can open this", "Keine App gefunden, die das öffnen kann", "Не найдено приложение, которое может это открыть", "未找到可以打开它的应用"],
    // ── Ayarlar: ekran görüntüsü, video kaydı, görüntülü arama ──
    "Ekranınki": ["Same as the screen", "Wie der Bildschirm", "Как у экрана", "与屏幕相同"],
    "Kalite": ["Quality", "Qualität", "Качество", "质量"],
    "Kayıpsız (PNG)": ["Lossless (PNG)", "Verlustfrei (PNG)", "Без потерь (PNG)", "无损（PNG）"],
    "Yüksek (JPEG)": ["High (JPEG)", "Hoch (JPEG)", "Высокое (JPEG)", "高（JPEG）"],
    "Küçük dosya (JPEG)": ["Small file (JPEG)", "Kleine Datei (JPEG)", "Небольшой файл (JPEG)", "小文件（JPEG）"],
    "Video kaydı": ["Video recording", "Videoaufnahme", "Запись видео", "录制视频"],
    "En iyi": ["Best", "Beste", "Наилучшее", "最佳"],
    "Yüksek": ["High", "Hoch", "Высокое", "高"],
    "Küçük dosya": ["Small file", "Kleine Datei", "Небольшой файл", "小文件"],
    "Bu ayarlarla bir dakikalık kayıt en çok {0} MB kadar yer tutar.": ["With these settings, one minute of recording takes up to about {0} MB.", "Mit diesen Einstellungen belegt eine Minute Aufnahme höchstens etwa {0} MB.", "С этими настройками минута записи занимает примерно до {0} МБ.", "按这些设置，一分钟的录像最多约占 {0} MB。"],
    "Bilgisayarın sesini de kaydet": ["Also record the computer's sound", "Auch den Ton des Computers aufnehmen", "Записывать и звук компьютера", "同时录制电脑的声音"],
    "Telefonun sesini de kaydet": ["Also record the phone's sound", "Auch den Ton des Telefons aufnehmen", "Записывать и звук телефона", "同时录制手机的声音"],
    "Görüşmedekilerin sesi kayda hiçbir zaman girmez": ["The voices of people in the call are never recorded", "Die Stimmen der Teilnehmer werden nie mit aufgenommen", "Голоса участников разговора никогда не попадают в запись", "通话中其他人的声音绝不会被录进去"],
    "Görüntülü arama": ["Video calls", "Videoanrufe", "Видеозвонки", "视频通话"],
    "Kameramın en yüksek kalitesi": ["Highest quality of my camera", "Höchste Qualität meiner Kamera", "Наивысшее качество моей камеры", "我的摄像头的最高质量"],
    "Kameran, internetin ve karşıdakilerin penceresi ne kadarına yetiyorsa o kadarı gönderilir; kalabalıkta küçülür. Kamera açılırken geçerli olur.": ["As much is sent as your camera, your connection and the others' windows allow; less in larger calls. Applies the next time the camera is switched on.", "Gesendet wird so viel, wie deine Kamera, deine Verbindung und die Fenster der anderen zulassen; in großen Runden weniger. Gilt ab dem nächsten Einschalten der Kamera.", "Отправляется столько, сколько позволяют твоя камера, интернет и размер окон у собеседников; в больших разговорах — меньше. Действует со следующего включения камеры.", "实际发送的画质取决于你的摄像头、网络和对方窗口的大小；人多时会降低。下次打开摄像头时生效。"],
    "Sohbet geçmişini ve çıkartmalarımı da ekle": ["Include chat history and my stickers", "Chatverlauf und meine Sticker mit aufnehmen", "Добавить историю чата и мои стикеры", "包含聊天记录和我的贴纸"],
    // ── Sohbet: ekip sohbeti, emoji ve tepki, sesli mesaj, çıkartma ──
    "Ekip sohbeti": ["Team chat", "Team-Chat", "Чат команды", "团队聊天"],
    "Ekip sohbeti ({0} yeni)": ["Team chat ({0} new)", "Team-Chat ({0} neu)", "Чат команды (новых: {0})", "团队聊天（{0} 条新消息）"],
    "Uçtan uca şifreli. Yazdıklarını, görüşmede olsun olmasın ekipteki herkes görür; GOS'u kapalı olanlar açınca görür.": ["End-to-end encrypted. Everyone in the team sees what you write, in a call or not; anyone whose GOS is closed sees it when they open it.", "Ende-zu-Ende-verschlüsselt. Was du schreibst, sehen alle im Team, ob im Gespräch oder nicht; wer GOS geschlossen hat, sieht es beim Öffnen.", "Сквозное шифрование. Всё, что ты пишешь, видит вся команда, в разговоре или нет; у кого GOS закрыт, увидит, когда откроет.", "端到端加密。无论是否在通话中，团队里的每个人都能看到你写的内容；没有打开 GOS 的人会在打开后看到。"],
    "Henüz mesaj yok. Yazdıklarını, görüşmede olsun olmasın ekipteki herkes görür; dosyalar ve görseller yalnızca bu görüşmedekilere gider.": ["No messages yet. Everyone in the team sees what you write, in this call or not; files and pictures go only to the people in this call.", "Noch keine Nachrichten. Was du schreibst, sehen alle im Team, ob im Gespräch oder nicht; Dateien und Bilder gehen nur an die Teilnehmer dieses Gesprächs.", "Сообщений пока нет. Всё, что ты пишешь, видит вся команда, в разговоре или нет; файлы и изображения получают только участники этого разговора.", "还没有消息。无论是否在通话中，团队里的每个人都能看到你写的内容；文件和图片只发送给正在通话的人。"],
    "Bu sohbeti göremiyor, GOS'u güncellemesi gerek: {0}": ["Can't see this chat until GOS is updated: {0}", "Sieht diesen Chat erst nach einem GOS-Update: {0}", "Не увидит этот чат, пока не обновит GOS: {0}", "更新 GOS 后才能看到此聊天：{0}"],
    "Karşındaki eski bir GOS sürümü kullanıyor: sesli mesajların ve kendi yaptığın çıkartmalar onda açılmaz.": ["The other person uses an older version of GOS: your voice messages and the stickers you made won't open there.", "Dein Gegenüber nutzt eine ältere GOS-Version: Deine Sprachnachrichten und selbst erstellten Sticker lassen sich dort nicht öffnen.", "У собеседника старая версия GOS: твои голосовые сообщения и созданные тобой стикеры там не откроются.", "对方使用的是旧版 GOS：你的语音消息和自制贴纸在对方那里无法打开。"],
    "Bu mesaj daha yeni bir GOS sürümünden geldi. Görmek için GOS'u güncelle.": ["This message comes from a newer version of GOS. Update GOS to see it.", "Diese Nachricht stammt aus einer neueren GOS-Version. Aktualisiere GOS, um sie zu sehen.", "Это сообщение из более новой версии GOS. Обнови GOS, чтобы увидеть его.", "这条消息来自更新版本的 GOS。请更新 GOS 后查看。"],
    "Ekip sohbeti ve ekip görüşmelerindeki sohbet bu cihazdan silinir. Geri alınamaz; ekiptekilerin kayıtlarını etkilemez.": ["The team chat and the chat from team calls are deleted from this device. This can't be undone; the others' records aren't affected.", "Der Team-Chat und der Chat aus Team-Gesprächen werden von diesem Gerät gelöscht. Das lässt sich nicht rückgängig machen; die Aufzeichnungen der anderen bleiben unberührt.", "Чат команды и чат командных разговоров будут удалены с этого устройства. Это нельзя отменить; записи остальных не пострадают.", "团队聊天以及团队通话中的聊天将从此设备删除。此操作无法撤销，不影响其他成员的记录。"],
    "Bildirimleri sustur": ["Mute notifications", "Benachrichtigungen stummschalten", "Отключить уведомления", "关闭通知"],
    "Mesaj saklanamadı": ["The message couldn't be saved", "Die Nachricht konnte nicht gespeichert werden", "Не удалось сохранить сообщение", "无法保存消息"],
    "Mesajın içeriği saklanamadı": ["The message's content couldn't be saved", "Der Inhalt der Nachricht konnte nicht gespeichert werden", "Не удалось сохранить содержимое сообщения", "无法保存消息内容"],
    "Görüşmeye yollanamadı": ["Couldn't be sent to the call", "Konnte nicht ins Gespräch gesendet werden", "Не удалось отправить в разговор", "无法发送到通话"],
    "Bu mesajın içeriği artık yok": ["This message's content is no longer available", "Der Inhalt dieser Nachricht ist nicht mehr vorhanden", "Содержимое этого сообщения больше недоступно", "这条消息的内容已不存在"],
    "Bu gönderilemez: çok büyük ya da biçimi desteklenmiyor.": ["This can't be sent: it's too large or its format isn't supported.", "Das lässt sich nicht senden: zu groß oder das Format wird nicht unterstützt.", "Это нельзя отправить: слишком большой размер или неподдерживаемый формат.", "无法发送：太大或格式不受支持。"],
    "Kopyala": ["Copy", "Kopieren", "Копировать", "复制"],
    "Mesaj kopyalandı.": ["Message copied.", "Nachricht kopiert.", "Сообщение скопировано.", "消息已复制。"],
    "Emoji ve çıkartma": ["Emoji and stickers", "Emojis und Sticker", "Эмодзи и стикеры", "表情和贴纸"],
    "Emoji": ["Emoji", "Emoji", "Эмодзи", "表情"],
    "Emoji ara": ["Search emoji", "Emoji suchen", "Поиск эмодзи", "搜索表情"],
    "Emoji bulunamadı.": ["No emoji found.", "Kein Emoji gefunden.", "Эмодзи не найдены.", "没有找到表情。"],
    "Emoji listesi yüklenemedi.": ["The emoji list couldn't be loaded.", "Die Emoji-Liste konnte nicht geladen werden.", "Не удалось загрузить список эмодзи.", "无法加载表情列表。"],
    "Ten rengi": ["Skin tone", "Hautton", "Цвет кожи", "肤色"],
    "Son kullanılanlar": ["Recently used", "Zuletzt verwendet", "Недавние", "最近使用"],
    "Yüzler ve kişiler": ["Smileys and people", "Smileys und Personen", "Смайлы и люди", "表情与人物"],
    "Hayvanlar ve doğa": ["Animals and nature", "Tiere und Natur", "Животные и природа", "动物与自然"],
    "Yiyecek ve içecek": ["Food and drink", "Essen und Trinken", "Еда и напитки", "食物与饮料"],
    "Etkinlikler": ["Activities", "Aktivitäten", "Занятия", "活动"],
    "Seyahat ve yerler": ["Travel and places", "Reisen und Orte", "Путешествия и места", "旅行与地点"],
    "Nesneler": ["Objects", "Objekte", "Предметы", "物品"],
    "Simgeler": ["Symbols", "Symbole", "Символы", "符号"],
    "Bayraklar": ["Flags", "Flaggen", "Флаги", "旗帜"],
    "Tepki ver": ["React", "Reagieren", "Оставить реакцию", "回应"],
    "Başka bir emoji": ["Another emoji", "Anderes Emoji", "Другой эмодзи", "其他表情"],
    "Geri al": ["Remove", "Entfernen", "Убрать", "撤回"],
    "Tepki yalnızca bir emoji olabilir.": ["A reaction can only be an emoji.", "Eine Reaktion kann nur ein Emoji sein.", "Реакцией может быть только эмодзи.", "回应只能是一个表情。"],
    "Tepki saklanamadı": ["The reaction couldn't be saved", "Die Reaktion konnte nicht gespeichert werden", "Не удалось сохранить реакцию", "无法保存回应"],
    "Bu mesaj görüşmede gönderilmiş; tepki yalnızca görüşme sürerken bırakılabilir.": ["This message was sent in a call; you can only react to it while the call lasts.", "Diese Nachricht wurde in einem Gespräch gesendet; reagieren kannst du nur, solange es läuft.", "Это сообщение отправлено в разговоре; реакцию можно оставить, только пока он идёт.", "这条消息是在通话中发送的，只有通话进行时才能回应。"],
    "Sesli mesaj": ["Voice message", "Sprachnachricht", "Голосовое сообщение", "语音消息"],
    "Sesli mesaj (basılı tut ya da bir kez bas)": ["Voice message (hold, or press once)", "Sprachnachricht (gedrückt halten oder einmal drücken)", "Голосовое сообщение (удерживай или нажми один раз)", "语音消息（按住或点按一次）"],
    "Sesli mesaj en çok 5 dakika olabilir.": ["A voice message can be up to 5 minutes long.", "Eine Sprachnachricht kann höchstens 5 Minuten lang sein.", "Голосовое сообщение может длиться до 5 минут.", "语音消息最长 5 分钟。"],
    "Sesli mesaj için biraz daha uzun konuş.": ["Speak a little longer for a voice message.", "Sprich für eine Sprachnachricht etwas länger.", "Для голосового сообщения говори чуть дольше.", "语音消息需要说得再长一点。"],
    "Sesli mesaj çalınamadı": ["The voice message couldn't be played", "Die Sprachnachricht konnte nicht abgespielt werden", "Не удалось воспроизвести голосовое сообщение", "无法播放语音消息"],
    "Ses açılamadı: dosya bozuk.": ["The audio couldn't be opened: the file is damaged.", "Der Ton konnte nicht geöffnet werden: Die Datei ist beschädigt.", "Не удалось открыть звук: файл повреждён.", "无法打开声音：文件已损坏。"],
    "Kayıt bulunamadı": ["Recording not found", "Aufnahme nicht gefunden", "Запись не найдена", "找不到录音"],
    "Kaydı sil": ["Delete recording", "Aufnahme löschen", "Удалить запись", "删除录音"],
    "Durdur ve dinle": ["Stop and listen", "Stoppen und anhören", "Остановить и прослушать", "停止并试听"],
    "Bırakınca silinir": ["Release to delete", "Loslassen zum Löschen", "Отпусти, чтобы удалить", "松开即删除"],
    "‹ İptal için sola kaydır": ["‹ Slide left to cancel", "‹ Zum Abbrechen nach links", "‹ Влево — отмена", "‹ 向左滑动取消"],
    "Görüşmedekiler şu an seni duymuyor": ["People in the call can't hear you right now", "Im Gespräch hört dich gerade niemand", "Участники разговора сейчас тебя не слышат", "通话中的人现在听不到你"],
    "Çal": ["Play", "Abspielen", "Воспроизвести", "播放"],
    "Duraklat": ["Pause", "Pause", "Пауза", "暂停"],
    "Çalma hızı": ["Playback speed", "Abspielgeschwindigkeit", "Скорость воспроизведения", "播放速度"],
    "Çıkartma": ["Sticker", "Sticker", "Стикер", "贴纸"],
    "Çıkartmaların": ["Your stickers", "Deine Sticker", "Твои стикеры", "你的贴纸"],
    "GOS çıkartmaları": ["GOS stickers", "GOS-Sticker", "Стикеры GOS", "GOS 贴纸"],
    "Çıkartma yap": ["Make a sticker", "Sticker erstellen", "Создать стикер", "制作贴纸"],
    "Çıkartmalarıma ekle": ["Add to my stickers", "Zu meinen Stickern hinzufügen", "Добавить в мои стикеры", "添加到我的贴纸"],
    "Çıkartmalarına eklendi.": ["Added to your stickers.", "Zu deinen Stickern hinzugefügt.", "Добавлено в твои стикеры.", "已添加到你的贴纸。"],
    "Çıkartmayı sil": ["Delete sticker", "Sticker löschen", "Удалить стикер", "删除贴纸"],
    "Çıkartma silinsin mi?": ["Delete the sticker?", "Sticker löschen?", "Удалить стикер?", "要删除贴纸吗？"],
    "Çıkartma yalnızca senin çıkartmalarından kalkar; gönderdiğin sohbetlerde kalır.": ["It is only removed from your stickers; it stays in the chats you sent it to.", "Er verschwindet nur aus deinen Stickern; in den Chats, in die du ihn gesendet hast, bleibt er.", "Он исчезнет только из твоих стикеров; в чатах, куда он отправлен, он останется.", "它只会从你的贴纸中移除；已发送到聊天中的仍会保留。"],
    "Çok fazla çıkartman var; önce birkaçını sil.": ["You have too many stickers; delete a few first.", "Du hast zu viele Sticker; lösche zuerst ein paar.", "У тебя слишком много стикеров; сначала удали несколько.", "你的贴纸太多了，请先删除几个。"],
    "Çıkartma bulunamadı.": ["Sticker not found.", "Sticker nicht gefunden.", "Стикер не найден.", "找不到贴纸。"],
    "Bu çıkartma gösterilemiyor": ["This sticker can't be shown", "Dieser Sticker kann nicht angezeigt werden", "Этот стикер нельзя показать", "无法显示此贴纸"],
    "Çıkartma hazırlanamadı.": ["The sticker couldn't be made.", "Der Sticker konnte nicht erstellt werden.", "Не удалось создать стикер.", "无法制作贴纸。"],
    "Çıkartma çok büyük": ["The sticker is too large", "Der Sticker ist zu groß", "Стикер слишком большой", "贴纸太大"],
    "Resim ya da video seç": ["Choose a picture or video", "Bild oder Video wählen", "Выбери изображение или видео", "选择图片或视频"],
    "GIF de olur. Videonun en çok 6 saniyesi alınır.": ["GIFs work too. Up to 6 seconds of a video are used.", "GIFs gehen auch. Von einem Video werden höchstens 6 Sekunden verwendet.", "Можно и GIF. Из видео берётся не больше 6 секунд.", "也可以用 GIF。视频最多取 6 秒。"],
    "Kare": ["Square", "Quadrat", "Квадрат", "方形"],
    "Yuvarlak": ["Round", "Rund", "Круг", "圆形"],
    "Tamamı": ["Full", "Ganz", "Целиком", "完整"],
    "Yakınlaştır": ["Zoom", "Zoom", "Масштаб", "缩放"],
    "Başlangıç": ["Start", "Anfang", "Начало", "起点"],
    "Uzunluk": ["Length", "Länge", "Длина", "时长"],
    "Üstüne yazı (isteğe bağlı)": ["Text on it (optional)", "Text darauf (optional)", "Надпись (необязательно)", "添加文字（可选）"],
    "Ses": ["Sound", "Ton", "Звук", "声音"],
    "Sessiz": ["Silent", "Ohne Ton", "Без звука", "无声"],
    "Videonun sesi": ["The video's sound", "Ton des Videos", "Звук видео", "视频的声音"],
    "Ses dosyası…": ["Sound file…", "Tondatei…", "Звуковой файл…", "声音文件…"],
    "Mikrofonla kaydet": ["Record with microphone", "Mit Mikrofon aufnehmen", "Записать с микрофона", "用麦克风录制"],
    "Dinle": ["Listen", "Anhören", "Прослушать", "试听"],
    "Sesin başlangıcı": ["Start of the sound", "Anfang des Tons", "Начало звука", "声音的起点"],
    "Kaydediliyor": ["Recording", "Aufnahme läuft", "Идёт запись", "正在录音"],
    "Başka dosya": ["Another file", "Andere Datei", "Другой файл", "换个文件"],
    "Açılıyor…": ["Opening…", "Wird geöffnet…", "Открываю…", "正在打开…"],
    "Çıkartmayı kaydet": ["Save sticker", "Sticker speichern", "Сохранить стикер", "保存贴纸"],
    "{0} sn": ["{0} s", "{0} s", "{0} с", "{0} 秒"],
    "Hazırlanıyor… {0}": ["Preparing… {0}", "Wird erstellt… {0}", "Подготовка… {0}", "正在准备… {0}"],
    "Çıkartman hazır.": ["Your sticker is ready.", "Dein Sticker ist fertig.", "Твой стикер готов.", "你的贴纸已做好。"],
    "Dosya çok büyük (en fazla 150 MB)": ["File too large (up to 150 MB)", "Datei zu groß (höchstens 150 MB)", "Файл слишком большой (до 150 МБ)", "文件太大（最大 150 MB）"],
    "Bu dosya açılamadı. Başka bir resim ya da video dene.": ["This file couldn't be opened. Try another picture or video.", "Diese Datei konnte nicht geöffnet werden. Versuch ein anderes Bild oder Video.", "Не удалось открыть этот файл. Попробуй другое изображение или видео.", "无法打开此文件。请换一张图片或一个视频试试。"],
    "Bu dosyada ses bulunamadı.": ["No sound was found in this file.", "In dieser Datei wurde kein Ton gefunden.", "В этом файле нет звука.", "此文件中没有声音。"],
    "Bu videoda ses bulunamadı; \"Sessiz\"i seç.": ["No sound was found in this video; choose “Silent”.", "In diesem Video wurde kein Ton gefunden; wähle „Ohne Ton“.", "В этом видео нет звука; выбери «Без звука».", "此视频没有声音，请选择“无声”。"],
    "Ses alınamadı; biraz daha uzun kaydet.": ["No sound was captured; record a little longer.", "Es wurde kein Ton aufgenommen; nimm etwas länger auf.", "Звук не записался; запиши чуть дольше.", "没有录到声音，请录久一点。"],
    "Resim yazılamadı": ["The picture couldn't be written", "Das Bild konnte nicht geschrieben werden", "Не удалось записать изображение", "无法写入图片"],
    // ── Linux: ekran paylaşımı, kayıt ve kısayollar ──
    "Masaüstün genel kısayolları desteklemiyor: kısayollar yalnızca GOS'un bir penceresi öndeyken çalışır.": ["Your desktop doesn't support global shortcuts: they only work while a GOS window is focused.", "Dein Desktop unterstützt keine globalen Tastenkürzel: Sie funktionieren nur, wenn ein GOS-Fenster im Vordergrund ist.", "Твоя среда рабочего стола не поддерживает глобальные горячие клавиши: они работают, только когда окно GOS на переднем плане.", "你的桌面环境不支持全局快捷键：只有 GOS 窗口在前台时才有效。"],
    "Ekran kaydı başladı. Bitirmek için kısayola yeniden bas.": ["Screen recording started. Press the shortcut again to stop.", "Bildschirmaufnahme gestartet. Drücke das Kürzel erneut, um sie zu beenden.", "Запись экрана началась. Нажми сочетание ещё раз, чтобы остановить.", "屏幕录制已开始。再次按快捷键即可结束。"],
    "Neyin paylaşılacağını masaüstün kendi penceresinde sorar; orada tek bir pencere seçersen yalnızca o görünür.": ["Your desktop asks what to share in its own window; if you pick a single window there, only that window is visible.", "Dein Desktop fragt in einem eigenen Fenster, was geteilt werden soll; wählst du dort ein einzelnes Fenster, ist nur dieses zu sehen.", "Среда рабочего стола сама спросит, что показывать; если выбрать одно окно, будет видно только его.", "桌面环境会在自己的窗口中询问要共享什么；如果只选一个窗口，则只显示该窗口。"],
    "Ekran ya da pencere (masaüstün soracak)": ["Screen or window (your desktop will ask)", "Bildschirm oder Fenster (dein Desktop fragt nach)", "Экран или окно (спросит рабочий стол)", "屏幕或窗口（桌面会询问）"],
    "Bu yayın HEVC ile gönderiliyor ama bu bilgisayar HEVC'yi çözemiyor. GStreamer'ın libav eklentisi (gstreamer1.0-libav) kurulursa ya da yayıncı sıkıştırmayı H.264 yaparsa izlenebilir.": ["This stream uses HEVC, but this computer can't decode it. It can be watched if GStreamer's libav plugin (gstreamer1.0-libav) is installed or the streamer switches to H.264.", "Diese Übertragung nutzt HEVC, das dieser Computer nicht dekodieren kann. Installiere das libav-Plugin von GStreamer (gstreamer1.0-libav) oder bitte um H.264.", "Трансляция идёт в HEVC, но этот компьютер не может её декодировать. Установи плагин libav для GStreamer (gstreamer1.0-libav) или попроси перейти на H.264.", "此共享使用 HEVC，但这台电脑无法解码。安装 GStreamer 的 libav 插件（gstreamer1.0-libav）或请对方改用 H.264 即可观看。"],
    "Bu yayın AV1 ile gönderiliyor ama bu bilgisayar AV1'i çözemiyor. Yayıncı sıkıştırmayı H.264 yaparsa izlenebilir.": ["This stream uses AV1, but this computer can't decode it. It can be watched if the streamer switches to H.264.", "Diese Übertragung nutzt AV1, das dieser Computer nicht dekodieren kann. Mit H.264 wäre sie zu sehen.", "Трансляция идёт в AV1, но этот компьютер не может её декодировать. Её можно будет смотреть в H.264.", "此共享使用 AV1，但这台电脑无法解码。对方改用 H.264 后即可观看。"],
    "Bu bilgisayarda H.264 çözücü yok. GStreamer'ın libav eklentisini (gstreamer1.0-libav) kurup GOS'u yeniden aç.": ["This computer has no H.264 decoder. Install GStreamer's libav plugin (gstreamer1.0-libav) and restart GOS.", "Dieser Computer hat keinen H.264-Decoder. Installiere das libav-Plugin von GStreamer (gstreamer1.0-libav) und starte GOS neu.", "На этом компьютере нет декодера H.264. Установи плагин libav для GStreamer (gstreamer1.0-libav) и перезапусти GOS.", "这台电脑没有 H.264 解码器。请安装 GStreamer 的 libav 插件（gstreamer1.0-libav）并重新启动 GOS。"],
    "H.264 kodlayıcı bulunamadı (paket adı: gstreamer1.0-plugins-bad)": ["No H.264 encoder found (package: gstreamer1.0-plugins-bad)", "Kein H.264-Encoder gefunden (Paket: gstreamer1.0-plugins-bad)", "Кодировщик H.264 не найден (пакет: gstreamer1.0-plugins-bad)", "未找到 H.264 编码器（软件包：gstreamer1.0-plugins-bad）"],
    "Ekran kartın {0} kodlayamıyor": ["Your graphics card can't encode {0}", "Deine Grafikkarte kann {0} nicht kodieren", "Твоя видеокарта не кодирует {0}", "你的显卡不支持编码 {0}"],
    "GStreamer yüklenemedi: {0}": ["Couldn't load GStreamer: {0}", "GStreamer konnte nicht geladen werden: {0}", "Не удалось загрузить GStreamer: {0}", "无法加载 GStreamer：{0}"],
    "GStreamer başlatılamadı: {0}": ["Couldn't start GStreamer: {0}", "GStreamer konnte nicht gestartet werden: {0}", "Не удалось запустить GStreamer: {0}", "无法启动 GStreamer：{0}"],
    "İzleme penceresi hazırlanamadı": ["Couldn't set up the viewer window", "Das Fenster konnte nicht vorbereitet werden", "Не удалось подготовить окно просмотра", "无法准备观看窗口"],
    "Bellek yetmedi": ["Not enough memory", "Nicht genug Arbeitsspeicher", "Не хватило памяти", "内存不足"],
    "Görüntü hattı başlatılamadı": ["Couldn't start the video pipeline", "Videopipeline konnte nicht gestartet werden", "Не удалось запустить обработку видео", "无法启动视频处理"],
    "Görüntü hattı durdu": ["The video pipeline stopped", "Die Videopipeline wurde angehalten", "Обработка видео остановилась", "视频处理已停止"],
    "Dosya zamanında tamamlanamadı": ["The file couldn't be finished in time", "Die Datei konnte nicht rechtzeitig fertiggestellt werden", "Не удалось вовремя завершить файл", "文件未能及时完成"],
    "Kayıt dosyası açılamadı: {0}": ["Couldn't open the recording file: {0}", "Aufnahmedatei konnte nicht geöffnet werden: {0}", "Не удалось открыть файл записи: {0}", "无法打开录制文件：{0}"],
    "Kayıt dosyası tamamlanamadı: {0}": ["Couldn't finish the recording file: {0}", "Aufnahmedatei konnte nicht fertiggestellt werden: {0}", "Не удалось завершить файл записи: {0}", "无法完成录制文件：{0}"],
    "Resim kodlanamadı": ["Couldn't encode the image", "Bild konnte nicht kodiert werden", "Не удалось закодировать изображение", "无法编码图片"],
    "Resim yazılamadı: {0}": ["Couldn't write the image: {0}", "Bild konnte nicht gespeichert werden: {0}", "Не удалось записать изображение: {0}", "无法写入图片：{0}"],
    "Masaüstüne bağlanılamadı": ["Couldn't connect to the desktop", "Verbindung zum Desktop fehlgeschlagen", "Не удалось подключиться к рабочему столу", "无法连接到桌面环境"],
    "Masaüstüne bağlanılamadı: {0}": ["Couldn't connect to the desktop: {0}", "Verbindung zum Desktop fehlgeschlagen: {0}", "Не удалось подключиться к рабочему столу: {0}", "无法连接到桌面环境：{0}"],
    "Masaüstü oturum açmadı": ["The desktop didn't open a session", "Der Desktop hat keine Sitzung geöffnet", "Рабочий стол не открыл сеанс", "桌面环境未打开会话"],
    "Masaüstü yanıt vermedi": ["The desktop didn't respond", "Der Desktop hat nicht geantwortet", "Рабочий стол не ответил", "桌面环境没有响应"],
    "Masaüstünün ekran paylaşım hizmeti (xdg-desktop-portal) yanıt vermedi: {0}": ["The desktop's screen sharing service (xdg-desktop-portal) didn't respond: {0}", "Der Freigabedienst des Desktops (xdg-desktop-portal) hat nicht geantwortet: {0}", "Служба показа экрана (xdg-desktop-portal) не ответила: {0}", "桌面的屏幕共享服务（xdg-desktop-portal）没有响应：{0}"],
    "Paylaşımdan vazgeçildi": ["Sharing cancelled", "Freigabe abgebrochen", "Показ отменён", "已取消共享"],
    "Masaüstü ekran paylaşımına izin vermedi": ["The desktop didn't allow screen sharing", "Der Desktop hat die Bildschirmfreigabe nicht erlaubt", "Рабочий стол не разрешил показ экрана", "桌面环境不允许屏幕共享"],
    "Wayland'da ekran paylaşımı için PipeWire'ın GStreamer eklentisi gerekir (paket adı: gstreamer1.0-pipewire)": ["Screen sharing on Wayland needs PipeWire's GStreamer plugin (package: gstreamer1.0-pipewire)", "Bildschirmfreigabe unter Wayland braucht das GStreamer-Plugin von PipeWire (Paket: gstreamer1.0-pipewire)", "Для показа экрана в Wayland нужен плагин GStreamer для PipeWire (пакет: gstreamer1.0-pipewire)", "在 Wayland 上共享屏幕需要 PipeWire 的 GStreamer 插件（软件包：gstreamer1.0-pipewire）"],
    "Masaüstü görüntü akışı vermedi": ["The desktop provided no video stream", "Der Desktop hat keinen Videostream geliefert", "Рабочий стол не передал видеопоток", "桌面环境未提供视频流"],
    "Masaüstünden görüntü gelmedi": ["No video arrived from the desktop", "Vom Desktop kam kein Bild", "От рабочего стола не пришло изображение", "没有收到桌面画面"],
    "PipeWire bağlantısı alınamadı": ["Couldn't get the PipeWire connection", "PipeWire-Verbindung nicht erhalten", "Не удалось получить подключение PipeWire", "无法获取 PipeWire 连接"],
    "PipeWire bağlantısı alınamadı: {0}": ["Couldn't get the PipeWire connection: {0}", "PipeWire-Verbindung nicht erhalten: {0}", "Не удалось получить подключение PipeWire: {0}", "无法获取 PipeWire 连接：{0}"],
    "Masaüstü ekran paylaşımını kesti: {0}": ["The desktop stopped the screen share: {0}", "Der Desktop hat die Freigabe beendet: {0}", "Рабочий стол прервал показ экрана: {0}", "桌面环境中断了屏幕共享：{0}"],
    "Bilgisayar sesi için PulseAudio ya da PipeWire gerekir": ["Computer audio needs PulseAudio or PipeWire", "Computerton braucht PulseAudio oder PipeWire", "Для звука компьютера нужен PulseAudio или PipeWire", "电脑声音需要 PulseAudio 或 PipeWire"],
    "X11 kitaplıkları bulunamadı": ["X11 libraries not found", "X11-Bibliotheken nicht gefunden", "Библиотеки X11 не найдены", "未找到 X11 库"],
    "Ekrana bağlanılamadı": ["Couldn't connect to the display", "Verbindung zum Bildschirm fehlgeschlagen", "Не удалось подключиться к экрану", "无法连接到屏幕"],
    "Bu ekrandan görüntü alınamıyor (uzak masaüstü?)": ["Can't capture this screen (remote desktop?)", "Dieser Bildschirm kann nicht aufgenommen werden (Remotedesktop?)", "Не удаётся захватить этот экран (удалённый рабочий стол?)", "无法捕获此屏幕（远程桌面？）"],
    "Ekran görüntüsü için bellek ayrılamadı": ["Not enough memory to capture the screen", "Nicht genug Speicher für die Bildschirmaufnahme", "Не хватает памяти для захвата экрана", "内存不足，无法捕获屏幕"],
    "Ekran görüntüsü belleği paylaşılamadı": ["Couldn't share memory for screen capture", "Speicher für die Bildschirmaufnahme konnte nicht geteilt werden", "Не удалось выделить общую память для захвата экрана", "无法为屏幕捕获共享内存"],
    "Ekranın renk derinliği desteklenmiyor (24 bit gerekir)": ["The screen's color depth isn't supported (24-bit required)", "Die Farbtiefe des Bildschirms wird nicht unterstützt (24 Bit nötig)", "Глубина цвета экрана не поддерживается (нужно 24 бита)", "不支持此屏幕的颜色深度（需要 24 位）"],
    "Tek pencere paylaşılamıyor (XComposite yok); tüm ekranı paylaş": ["Can't share a single window (no XComposite); share the whole screen", "Ein einzelnes Fenster kann nicht geteilt werden (kein XComposite); teile den ganzen Bildschirm", "Нельзя показать одно окно (нет XComposite); покажи весь экран", "无法共享单个窗口（缺少 XComposite）；请共享整个屏幕"],
    "Ev klasörü bulunamadı": ["Home folder not found", "Home-Ordner nicht gefunden", "Домашняя папка не найдена", "未找到主文件夹"],
    // ── Ekran görüntüsü, ekran kaydı ve kısayollar ──
    "Kaydedildi: {0}": ["Saved: {0}", "Gespeichert: {0}", "Сохранено: {0}", "已保存：{0}"],
    "Dosya kalıcı klasöre taşınamadı ({0}); görüşme bitince silinecek.": ["Couldn't move the file to a permanent folder ({0}); it will be deleted when the call ends.", "Die Datei konnte nicht in einen dauerhaften Ordner verschoben werden ({0}); sie wird nach dem Gespräch gelöscht.", "Не удалось переместить файл в постоянную папку ({0}); он будет удалён после звонка.", "无法将文件移到永久文件夹（{0}）；通话结束后会被删除。"],
    "Kişiler": ["Contacts", "Kontakte", "Контакты", "联系人"],
    "+ Kişi ekle": ["+ Add contact", "+ Kontakt hinzufügen", "+ Добавить контакт", "+ 添加联系人"],
    "Kişilerini istediğin adla kaydet; tek tıkla ara ya da mesaj at.": ["Save your contacts under any name you like; call or message them with one click.", "Speichere Kontakte unter einem beliebigen Namen; ruf sie mit einem Klick an oder schreib ihnen.", "Сохраняй контакты под любым именем; звони или пиши им в один клик.", "用你喜欢的名字保存联系人；一键呼叫或发消息。"],
    "Kişi ekle": ["Add contact", "Kontakt hinzufügen", "Добавить контакт", "添加联系人"],
    "Kişiyi düzenle": ["Edit contact", "Kontakt bearbeiten", "Изменить контакт", "编辑联系人"],
    "Ad": ["Name", "Name", "Имя", "名字"],
    "Rehberde görünecek ad": ["Name shown in your contacts", "Name in deinen Kontakten", "Имя в твоих контактах", "在通讯录中显示的名字"],
    "GOS kimliği": ["GOS ID", "GOS-ID", "GOS ID", "GOS ID"],
    "Rehberden sil": ["Remove from contacts", "Aus Kontakten entfernen", "Удалить из контактов", "从通讯录删除"],
    "Rehbere kaydet": ["Save to contacts", "In Kontakten speichern", "Сохранить в контакты", "保存到通讯录"],
    "Düzenle": ["Edit", "Bearbeiten", "Изменить", "编辑"],
    "Mesaj gönder": ["Send message", "Nachricht senden", "Отправить сообщение", "发送消息"],
    "kayıtlı değil": ["not saved", "nicht gespeichert", "не сохранён", "未保存"],
    "Yeni mesaj": ["New message", "Neue Nachricht", "Новое сообщение", "新消息"],
    "{0} yeni mesaj": ["{0} new messages", "{0} neue Nachrichten", "Новых сообщений:\u00A0{0}", "{0} 条新消息"],
    "Son mesaj: {0}": ["Last message: {0}", "Letzte Nachricht: {0}", "Последнее сообщение: {0}", "最后一条消息：{0}"],
    "Kişi rehberden silinsin mi?": ["Remove this contact?", "Diesen Kontakt entfernen?", "Удалить этот контакт?", "删除此联系人？"],
    "{0} rehberden çıkar. Yazışmalarınız ve son aramalar silinmez.": ["{0} will be removed from your contacts. Your messages and recent calls are kept.", "{0} wird aus deinen Kontakten entfernt. Nachrichten und letzte Anrufe bleiben erhalten.", "{0} будет удалён из контактов. Переписка и последние звонки сохранятся.", "{0} 将从通讯录中删除。你们的消息和最近通话会保留。"],
    "Henüz mesaj yok. İlk mesajı sen yaz.": ["No messages yet. Write the first one.", "Noch keine Nachrichten. Schreib die erste.", "Сообщений пока нет. Напиши первое.", "还没有消息。写下第一条吧。"],
    "ulaşmadı · bekliyor": ["not delivered · waiting", "nicht zugestellt · wartet", "не доставлено · ожидает", "未送达 · 等待中"],
    "Yazışma silinsin mi?": ["Delete this conversation?", "Diesen Chat löschen?", "Удалить переписку?", "删除此对话？"],
    "Bu kişiyle yazışmalar ve görüşmelerdeki sohbet bu cihazdan silinir; henüz ulaşmamış mesajların gönderilmez. Geri alınamaz; karşındakinin kayıtlarını etkilemez.": ["Your messages with this person and the chat from your calls are deleted from this device; messages not yet delivered won't be sent. This can't be undone and doesn't affect the other person's copy.", "Nachrichten mit dieser Person und der Chat aus euren Anrufen werden von diesem Gerät gelöscht; noch nicht zugestellte Nachrichten werden nicht gesendet. Das kann nicht rückgängig gemacht werden und betrifft nicht die Kopie der anderen Person.", "Переписка с этим человеком и чат из звонков будут удалены с этого устройства; недоставленные сообщения не будут отправлены. Отменить нельзя; копию собеседника это не затрагивает.", "与此人的消息及通话中的聊天将从此设备删除；尚未送达的消息不会发送。此操作无法撤销，也不影响对方的记录。"],
    "Yazışmayı sil": ["Delete conversation", "Chat löschen", "Удалить переписку", "删除对话"],
    "Uçtan uca şifreli; sunucuda saklanmaz. Karşındaki GOS'u açınca ulaşır, o zamana kadar seninki açık kalmalı.": ["End-to-end encrypted; never stored on a server. It arrives when the other person opens GOS, so keep yours running until then.", "Ende-zu-Ende-verschlüsselt; nie auf einem Server gespeichert. Sie kommt an, wenn die andere Person GOS öffnet – lass deins bis dahin laufen.", "Сквозное шифрование; на сервере не хранится. Дойдёт, когда собеседник откроет GOS, — до тех пор держи свой GOS открытым.", "端到端加密；不会存储在服务器上。对方打开 GOS 时才会送达，在此之前请保持你的 GOS 运行。"],
    "Kaydedilecek sohbetler": ["Chats to save", "Zu speichernde Chats", "Какие чаты сохранять", "要保存的聊天"],
    "Kodla bağlantı": ["Code connection", "Verbindung per Code", "Подключение по коду", "代码连接"],
    "Yankı engelleme görüşmeden önce ayarlanır.": ["Echo cancellation is set before the call.", "Die Echounterdrückung wird vor dem Anruf eingestellt.", "Подавление эха настраивается до звонка.", "回声消除需在通话前设置。"],
    "Kişiye bir ad ver.": ["Give the contact a name.", "Gib dem Kontakt einen Namen.", "Дай контакту имя.", "给联系人起个名字。"],
    "Bu senin kendi kimliğin.": ["That's your own ID.", "Das ist deine eigene ID.", "Это твой собственный ID.", "这是你自己的 ID。"],
    "Bu kimlik rehberde zaten kayıtlı.": ["This ID is already in your contacts.", "Diese ID ist bereits in deinen Kontakten.", "Этот ID уже есть в контактах.", "此 ID 已在通讯录中。"],
    "Rehberde en çok {0} kişi olabilir.": ["You can have at most {0} contacts.", "Du kannst höchstens {0} Kontakte haben.", "В контактах может быть не больше {0} человек.", "通讯录最多可保存 {0} 人。"],
    "Bu bir GOS kimliği değil.": ["That's not a GOS ID.", "Das ist keine GOS-ID.", "Это не GOS ID.", "这不是 GOS ID。"],
    "Boş mesaj gönderilemez.": ["You can't send an empty message.", "Leere Nachrichten können nicht gesendet werden.", "Нельзя отправить пустое сообщение.", "不能发送空消息。"],
    "Doğrudan mesajlar Ghost modunda kullanılamaz.": ["Direct messages aren't available in Ghost mode.", "Direktnachrichten sind im Ghost-Modus nicht verfügbar.", "Личные сообщения недоступны в режиме Ghost.", "Ghost 模式下不能使用私信。"],
    "Kendine mesaj gönderemezsin.": ["You can't message yourself.", "Du kannst dir nicht selbst schreiben.", "Нельзя написать самому себе.", "不能给自己发消息。"],
    "Gönderilmeyi bekleyen çok fazla mesaj var. Karşı taraf GOS'u açınca gidecekler.": ["Too many messages are waiting to be sent. They'll go out when the other person opens GOS.", "Zu viele Nachrichten warten auf den Versand. Sie gehen raus, sobald die andere Person GOS öffnet.", "Слишком много сообщений ждут отправки. Они уйдут, когда собеседник откроет GOS.", "待发送的消息太多。对方打开 GOS 后它们就会发出。"],
    "Mikrofon açılamadı: {0}": ["Couldn't open the microphone: {0}", "Mikrofon konnte nicht geöffnet werden: {0}", "Не удалось открыть микрофон: {0}", "无法打开麦克风：{0}"],
    "Hoparlör açılamadı: {0}": ["Couldn't open the speakers: {0}", "Lautsprecher konnten nicht geöffnet werden: {0}", "Не удалось открыть динамики: {0}", "无法打开扬声器：{0}"],
    "Ekran görüntüsü": ["Screenshot", "Bildschirmfoto", "Снимок экрана", "截图"],
    "Ekran kaydı": ["Screen recording", "Bildschirmaufnahme", "Запись экрана", "屏幕录制"],
    "Paylaş": ["Share", "Teilen", "Поделиться", "分享"],
    "KAYIT": ["REC", "REC", "ЗАПИСЬ", "录制"],
    "Kısayollar": ["Shortcuts", "Tastenkürzel", "Горячие клавиши", "快捷键"],
    "Görüşmedeyken çalışır; GOS arka planda ya da oyun açıkken de. Görüntü ve kayıt, ekranın sağ altında çıkan pencereden sohbete paylaşılır; seçim yapmazsan silinir.": ["Works during a call, even with GOS in the background or a game open. Screenshots and recordings are shared to the chat from the window that appears in the bottom right of the screen; if you don't choose, they're deleted.", "Funktioniert während eines Gesprächs, auch wenn GOS im Hintergrund läuft oder ein Spiel offen ist. Bildschirmfotos und Aufnahmen teilst du über das Fenster unten rechts im Chat; wählst du nichts, werden sie gelöscht.", "Работает во время звонка, даже когда GOS в фоне или открыта игра. Снимки и записи отправляются в чат из окна, которое появляется в правом нижнем углу экрана; если ничего не выбрать, они удаляются.", "通话期间可用，即使 GOS 在后台或正在玩游戏。截图和录制可通过屏幕右下角出现的窗口分享到聊天；不做选择则会被删除。"],
    "Video kaydı (başlat / bitir)": ["Video recording (start / stop)", "Videoaufnahme (Start / Stopp)", "Запись видео (начать / закончить)", "录制视频（开始 / 结束）"],
    "Değiştirmek için tıkla ve yeni tuşa bas. Esc vazgeçer, Backspace kısayolu kapatır.": ["Click to change, then press the new key. Esc cancels, Backspace turns the shortcut off.", "Zum Ändern klicken und die neue Taste drücken. Esc bricht ab, Rücktaste schaltet das Kürzel aus.", "Чтобы изменить, нажми и затем нажми новую клавишу. Esc — отмена, Backspace отключает сочетание.", "点击后按下新按键即可更改。Esc 取消，Backspace 关闭该快捷键。"],
    "Bir tuşa bas…": ["Press a key…", "Taste drücken…", "Нажми клавишу…", "请按一个键…"],
    "Kapalı": ["Off", "Aus", "Выкл.", "关闭"],
    "Bu tuşu başka bir program kullanıyor; başka bir tuş seç.": ["Another program is using this key; choose a different one.", "Ein anderes Programm verwendet diese Taste; wähle eine andere.", "Эту клавишу использует другая программа; выбери другую.", "另一个程序正在使用此键；请选择其他键。"],
    "İki kısayol aynı tuş olamaz.": ["The two shortcuts can't use the same key.", "Beide Kürzel können nicht dieselbe Taste haben.", "Два сочетания не могут использовать одну клавишу.", "两个快捷键不能使用同一个键。"],
    "Harf, rakam ya da Enter tek başına kısayol olamaz; Ctrl, Alt ya da Shift ile birlikte bas.": ["A letter, digit or Enter can't be a shortcut on its own; press it together with Ctrl, Alt or Shift.", "Buchstaben, Ziffern oder Enter allein können kein Kürzel sein; drücke sie zusammen mit Strg, Alt oder Umschalt.", "Буква, цифра или Enter не могут быть сочетанием сами по себе; нажми их вместе с Ctrl, Alt или Shift.", "字母、数字或 Enter 不能单独作为快捷键；请与 Ctrl、Alt 或 Shift 一起按。"],
    "Ekran görüntüsü kısayolu başka bir program tarafından kullanılıyor; ayarlardan başka bir tuş seç.": ["Another program is using the screenshot shortcut; choose a different key in the settings.", "Ein anderes Programm verwendet das Kürzel für Bildschirmfotos; wähle in den Einstellungen eine andere Taste.", "Сочетание для снимка экрана занято другой программой; выбери другую клавишу в настройках.", "截图快捷键已被其他程序占用；请在设置中选择其他键。"],
    "Ekran kaydı kısayolu başka bir program tarafından kullanılıyor; ayarlardan başka bir tuş seç.": ["Another program is using the screen recording shortcut; choose a different key in the settings.", "Ein anderes Programm verwendet das Kürzel für Bildschirmaufnahmen; wähle in den Einstellungen eine andere Taste.", "Сочетание для записи экрана занято другой программой; выбери другую клавишу в настройках.", "屏幕录制快捷键已被其他程序占用；请在设置中选择其他键。"],
    "Kısayollar başlatılamadı": ["Shortcuts couldn't be started", "Tastenkürzel konnten nicht gestartet werden", "Не удалось запустить горячие клавиши", "无法启用快捷键"],
    "Ekran görüntüsü alınamadı: {0}": ["Couldn't take a screenshot: {0}", "Bildschirmfoto fehlgeschlagen: {0}", "Не удалось сделать снимок экрана: {0}", "无法截图：{0}"],
    "Ekran görüntüsü alınamadı": ["Couldn't take a screenshot", "Bildschirmfoto fehlgeschlagen", "Не удалось сделать снимок экрана", "无法截图"],
    "Kayıt başlatılamadı: {0}": ["Couldn't start recording: {0}", "Aufnahme konnte nicht gestartet werden: {0}", "Не удалось начать запись: {0}", "无法开始录制：{0}"],
    "Kayıt başlatılamadı": ["Couldn't start recording", "Aufnahme konnte nicht gestartet werden", "Не удалось начать запись", "无法开始录制"],
    "Ekranı kaydet": ["Record the screen", "Bildschirm aufnehmen", "Записать экран", "录制屏幕"],
    "Kaydı bitir": ["Stop recording", "Aufnahme beenden", "Остановить запись", "停止录制"],
    "Gönderilmeyi bekleyen: {0}": ["Waiting to be sent: {0}", "Wartet auf das Senden: {0}", "Ожидает отправки: {0}", "待发送：{0}"],
    "Sohbete gönder": ["Send to chat", "In den Chat senden", "Отправить в чат", "发送到聊天"],
    "Ghost modunda telefonda kalmaz: göndersen de göndermesen de görüşme bitince silinir.": ["In Ghost mode it does not stay on the phone: sent or not, it is deleted when the call ends.", "Im Ghost-Modus bleibt es nicht auf dem Handy: gesendet oder nicht, nach dem Gespräch wird es gelöscht.", "В режиме Ghost файл не остаётся на телефоне: отправлен он или нет, после разговора он удалится.", "Ghost 模式下不会保留在手机上：无论是否发送，通话结束后都会删除。"],
    "Gönderirsen telefonunda da kalır. Seçim yapmazsan görüşme bitince silinir.": ["If you send it, it also stays on your phone. If you choose nothing, it is deleted when the call ends.", "Wenn du es sendest, bleibt es auch auf deinem Handy. Wählst du nichts, wird es nach dem Gespräch gelöscht.", "Если отправить, файл останется и на телефоне. Если ничего не выбрать, он удалится после разговора.", "发送后也会保留在手机上。不作选择则通话结束后删除。"],
    "Kayda telefonda çalan ses de girer; görüşmedekilerin sesi girmez. Ekran görüntüsü almak için bildirim panelini aç ve görüşme bildirimindeki “Ekran görüntüsü”ne dokun: hangi uygulama açıksa onun görüntüsü alınır.": ["The recording includes sound playing on the phone, but not the voices in the call. To take a screenshot, open the notification panel and tap “Screenshot” in the call notification: it captures whichever app is open.", "Die Aufnahme enthält den Ton des Handys, aber nicht die Stimmen im Gespräch. Für ein Bildschirmfoto öffne die Benachrichtigungen und tippe in der Gesprächsbenachrichtigung auf „Bildschirmfoto“: Aufgenommen wird die gerade offene App.", "В запись попадает звук телефона, но не голоса собеседников. Чтобы сделать снимок, открой панель уведомлений и нажми «Снимок» в уведомлении о разговоре: снимется открытое приложение.", "录制包含手机播放的声音，但不含通话中的人声。要截图，请打开通知栏，点按通话通知中的“截图”：会截取当前打开的应用。"],
    "Telefonda çalan sesi de paylaş": ["Also share the phone's sound", "Auch den Ton des Handys teilen", "Передавать и звук телефона", "同时共享手机声音"],
    "Oyun, video, müzik… Görüşmedeki konuşmalar yayına girmez. Bazı müzik ve film uygulamaları sesini paylaştırmaz.": ["Games, videos, music… Voices in the call are not included. Some music and movie apps don't allow their sound to be shared.", "Spiele, Videos, Musik … Die Stimmen im Gespräch werden nicht übertragen. Manche Musik- und Film-Apps lassen ihren Ton nicht teilen.", "Игры, видео, музыка… Голоса собеседников не передаются. Некоторые приложения с музыкой и фильмами не разрешают передавать звук.", "游戏、视频、音乐……通话中的人声不会被共享。部分音乐和影视应用不允许共享声音。"],
    "bu telefon kodlayamıyor": ["this phone can't encode it", "dieses Handy kann es nicht kodieren", "этот телефон не поддерживает", "此手机不支持编码"],
    "Bu telefonda H.264 kodlayıcı bulunamadı.": ["No H.264 encoder was found on this phone.", "Auf diesem Handy wurde kein H.264-Encoder gefunden.", "На этом телефоне не найден кодировщик H.264.", "此手机上未找到 H.264 编码器。"],
    "Android izin sorar; bazı telefonlarda ekranın tamamı yerine tek bir uygulama da seçilebilir. O uygulama ekranda değilken görüntü gitmez. Paylaşırken gelen bildirimler de görünebilir. Mobil verideysen kotandan gider.": ["Android asks for permission; on some phones you can pick a single app instead of the whole screen; nothing is sent while that app isn't on screen. Notifications that arrive while sharing may be visible. On mobile data it uses your quota.", "Android fragt nach der Erlaubnis; auf manchen Handys kannst du statt des ganzen Bildschirms eine einzelne App wählen; ist sie nicht zu sehen, wird kein Bild gesendet. Eingehende Benachrichtigungen können sichtbar sein. Über mobile Daten zählt es zu deinem Datenvolumen.", "Android спросит разрешение; на некоторых телефонах можно выбрать одно приложение вместо всего экрана; пока его нет на экране, изображение не передаётся. Приходящие уведомления могут быть видны. В мобильной сети расходуется твой трафик.", "Android 会请求许可；部分手机可只选择单个应用而非整个屏幕；该应用不在屏幕上时不会发送画面。共享期间收到的通知可能会被看到。使用移动数据时会消耗流量。"],
    "Telefonun {0} FPS kodlayamıyor; {1} FPS ile paylaşılıyor.": ["Your phone can't encode {0} FPS; sharing at {1} FPS.", "Dein Handy kann {0} FPS nicht kodieren; geteilt wird mit {1} FPS.", "Телефон не может кодировать {0} FPS; показ идёт с {1} FPS.", "你的手机无法编码 {0} FPS，正在以 {1} FPS 共享。"],
    "Telefonun sesi paylaşılamıyor: {0}": ["Can't share the phone's sound: {0}", "Der Ton des Handys kann nicht geteilt werden: {0}", "Не удаётся передать звук телефона: {0}", "无法共享手机声音：{0}"],
    "Telefonun sesi Android 10 ve üstünde paylaşılabilir.": ["The phone's sound can be shared on Android 10 and later.", "Der Ton des Handys lässt sich ab Android 10 teilen.", "Звук телефона можно передавать на Android 10 и новее.", "Android 10 及以上版本才能共享手机声音。"],
    "Telefonun sesi yakalanamadı": ["The phone's sound couldn't be captured", "Der Ton des Handys konnte nicht aufgenommen werden", "Не удалось захватить звук телефона", "无法采集手机声音"],
    "Ekranı yakalama izni verilmedi.": ["Permission to capture the screen wasn't given.", "Die Erlaubnis zur Bildschirmaufnahme wurde nicht erteilt.", "Разрешение на захват экрана не дано.", "未授予屏幕采集权限。"],
    "Android ekranın yakalanmasına izin vermedi.": ["Android didn't allow the screen to be captured.", "Android hat die Bildschirmaufnahme nicht erlaubt.", "Android не разрешил захват экрана.", "Android 不允许采集屏幕。"],
    "Android ekran yakalamayı durdurdu (telefon kilitlenmiş ya da bildirim panelinden durdurulmuş olabilir).": ["Android stopped the screen capture (the phone may have been locked, or it was stopped from the notification panel).", "Android hat die Bildschirmaufnahme beendet (vielleicht wurde das Handy gesperrt oder sie wurde über die Benachrichtigungen gestoppt).", "Android остановил захват экрана (возможно, телефон заблокирован или захват остановлен из панели уведомлений).", "Android 停止了屏幕采集（可能是手机已锁屏，或在通知栏中被停止）。"],
    "Ekran yakalanamadı": ["The screen couldn't be captured", "Der Bildschirm konnte nicht aufgenommen werden", "Не удалось захватить экран", "无法采集屏幕"],
    "Görüntü yakalanamadı": ["No picture was captured", "Es wurde kein Bild aufgenommen", "Изображение не получено", "未采集到画面"],
    "Zaten kayıt yapılıyor": ["A recording is already running", "Es läuft bereits eine Aufnahme", "Запись уже идёт", "已在录制"],
    "Bu telefon bu biçimi kodlayamıyor. Sıkıştırmayı H.264 yap.": ["This phone can't encode this format. Set compression to H.264.", "Dieses Handy kann dieses Format nicht kodieren. Stelle die Komprimierung auf H.264.", "Этот телефон не поддерживает этот формат. Выбери сжатие H.264.", "此手机无法编码该格式。请将压缩设为 H.264。"],
    "Görüntü kodlayıcı açılamadı: {0}": ["The video encoder couldn't be opened: {0}", "Der Video-Encoder konnte nicht geöffnet werden: {0}", "Не удалось открыть видеокодировщик: {0}", "无法打开视频编码器：{0}"],
    "Görüntü kodlayıcı bu ekran boyutunu kabul etmiyor": ["The video encoder doesn't accept this screen size", "Der Video-Encoder akzeptiert diese Bildschirmgröße nicht", "Видеокодировщик не поддерживает этот размер экрана", "视频编码器不支持此屏幕尺寸"],
    "Telefonda yer kalmadığı için ekran kaydı durdu.": ["Screen recording stopped because the phone is running out of space.", "Die Bildschirmaufnahme wurde beendet, weil das Handy kaum noch Speicher hat.", "Запись экрана остановлена: на телефоне заканчивается место.", "手机存储空间不足，屏幕录制已停止。"],
    "Kaydedildi: İndirilenler/Ghost of 50cr4735/Kayıtlar": ["Saved: Downloads/Ghost of 50cr4735/Kayıtlar", "Gespeichert: Downloads/Ghost of 50cr4735/Kayıtlar", "Сохранено: Загрузки/Ghost of 50cr4735/Kayıtlar", "已保存：下载/Ghost of 50cr4735/Kayıtlar"],
    "Ekran kaydı durdu: {0}": ["Screen recording stopped: {0}", "Bildschirmaufnahme beendet: {0}", "Запись экрана остановлена: {0}", "屏幕录制已停止：{0}"],
    "Ekran kaydı dosya sınırına (8 GB) geldiği için durdu.": ["Screen recording stopped because it reached the file limit (8 GB).", "Die Bildschirmaufnahme wurde beendet, weil sie die Dateigrenze (8 GB) erreicht hat.", "Запись экрана остановлена: достигнут предел размера файла (8 ГБ).", "屏幕录制已达到文件大小上限（8 GB），已停止。"],
    "Ekran görüntüsü gelmedi; kayıt boş": ["No screen image arrived; the recording is empty", "Kein Bildschirmbild empfangen; die Aufnahme ist leer", "Изображение экрана не поступило; запись пуста", "没有收到屏幕画面；录制为空"],
    "Kayıt dosyası açılamadı": ["Couldn't open the recording file", "Aufnahmedatei konnte nicht geöffnet werden", "Не удалось открыть файл записи", "无法打开录制文件"],
    "Kayıt dosyası tamamlanamadı": ["Couldn't finish the recording file", "Aufnahmedatei konnte nicht abgeschlossen werden", "Не удалось завершить файл записи", "无法完成录制文件"],
    "Paylaşma penceresi açılamadı: {0}": ["Couldn't open the share window: {0}", "Teilen-Fenster konnte nicht geöffnet werden: {0}", "Не удалось открыть окно «Поделиться»: {0}", "无法打开分享窗口：{0}"],
    "Paylaşılamadı: {0}": ["Couldn't share: {0}", "Teilen fehlgeschlagen: {0}", "Не удалось поделиться: {0}", "无法分享：{0}"],
    // ── Doğrudan arama, sponsorlar ──
    "Doğrudan": ["Direct", "Direkt", "Напрямую", "直接"],
    "bire bir arama": ["one-to-one call", "Anruf zu zweit", "звонок один на один", "一对一通话"],
    "GOS kimliğin": ["Your GOS ID", "Deine GOS-ID", "Твой GOS ID", "你的 GOS ID"],
    "Kimliğini kopyala": ["Copy your ID", "ID kopieren", "Скопировать ID", "复制你的 ID"],
    "Telefon numarası gibidir: bu kimliği bilen herkes seni arayabilir. Yalnızca güvendiğin kişilere ver.": ["It works like a phone number: anyone who knows this ID can call you. Only give it to people you trust.", "Sie funktioniert wie eine Telefonnummer: Wer diese ID kennt, kann dich anrufen. Gib sie nur Menschen, denen du vertraust.", "Это как номер телефона: любой, кто знает этот ID, может тебе позвонить. Давай его только тем, кому доверяешь.", "它就像电话号码：知道这个 ID 的人都能呼叫你。只告诉你信任的人。"],
    "Arayacağın kişinin kimliği": ["ID of the person to call", "ID der Person, die du anrufen willst", "ID того, кому звонишь", "要呼叫的人的 ID"],
    "Ara": ["Call", "Anrufen", "Позвонить", "呼叫"],
    "Arayanlar sende çalmaz; cevapsız arama olarak görünür": ["Calls don't ring; they appear as missed calls", "Anrufe klingeln nicht, sie erscheinen als verpasst", "Звонки не звучат, а отображаются как пропущенные", "来电不响铃，只显示为未接来电"],
    "Son aramalar": ["Recent calls", "Letzte Anrufe", "Последние звонки", "最近通话"],
    "Listeyi temizle": ["Clear the list", "Liste leeren", "Очистить список", "清空列表"],
    "Sunucusuz bağlantı (IP koduyla)": ["Serverless connection (with IP code)", "Verbindung ohne Server (mit IP-Code)", "Подключение без сервера (по IP-коду)", "无服务器连接（使用 IP 码）"],
    "Buluşma sunucusu kullanılmaz: ikiniz de birbirinizin bağlantı kodunu (IP adresi ve port) girersiniz. Kod, program her açıldığında değişebilir.": ["No rendezvous server is used: you both enter each other's connection code (IP address and port). The code may change each time the program starts.", "Es wird kein Vermittlungsserver genutzt: Ihr gebt beide den Verbindungscode des anderen ein (IP-Adresse und Port). Der Code kann sich bei jedem Programmstart ändern.", "Сервер встречи не используется: вы оба вводите код подключения друг друга (IP-адрес и порт). Код может меняться при каждом запуске программы.", "不使用中转服务器：你们双方输入彼此的连接码（IP 地址和端口）。每次启动程序时连接码都可能变化。"],
    "Doğrudan aramaları al": ["Receive direct calls", "Direkte Anrufe empfangen", "Принимать прямые звонки", "接收直接呼叫"],
    "Kapalıyken GOS buluşma sunucularına yalnızca sen ararken bağlanır; seni kimse arayamaz": ["When off, GOS connects to the rendezvous servers only while you are calling; nobody can call you", "Wenn aus, verbindet sich GOS nur mit den Vermittlungsservern, während du anrufst; niemand kann dich anrufen", "Когда выключено, GOS подключается к серверам встречи только во время твоего звонка; тебе никто не сможет позвонить", "关闭后，GOS 只在你呼叫别人时连接中转服务器；没有人能呼叫你"],
    "Doğrudan arama: kişinin GOS kimliğini yazıp telefon gibi ararsın; rahatsız etme açıkken çalmaz. Buluşma sunucuları adları ve görüşme anahtarını göremez": ["Direct call: type someone's GOS ID and call them like a phone; it doesn't ring when do not disturb is on. The rendezvous servers can't see names or the call key", "Direkter Anruf: Gib die GOS-ID einer Person ein und ruf sie wie mit einem Telefon an; bei „Nicht stören“ klingelt es nicht. Die Vermittlungsserver sehen weder Namen noch den Gesprächsschlüssel", "Прямой звонок: введи GOS ID человека и звони как по телефону; в режиме «Не беспокоить» звонок не звучит. Серверы встречи не видят имён и ключа разговора", "直接呼叫：输入对方的 GOS ID，像打电话一样呼叫；开启勿扰时不会响铃。中转服务器看不到名字和通话密钥"],
    "Sunucusuz bağlantı: IP koduyla, buluşma sunucusu olmadan bire bir görüşme": ["Serverless connection: one-to-one call with an IP code, without a rendezvous server", "Verbindung ohne Server: Gespräch zu zweit per IP-Code, ohne Vermittlungsserver", "Подключение без сервера: звонок один на один по IP-коду, без сервера встречи", "无服务器连接：使用 IP 码进行一对一通话，无需中转服务器"],
    "Açtı, geliyor…": ["Answered, joining…", "Angenommen, kommt…", "Ответил(а), подключается…", "已接听，正在加入…"],
    "Aramanı reddetti": ["Declined your call", "Hat deinen Anruf abgelehnt", "Отклонил(а) твой звонок", "拒绝了你的呼叫"],
    "Ulaşılamıyor": ["Unreachable", "Nicht erreichbar", "Недоступен", "无法接通"],
    "Bağlantı kurulamadı": ["Couldn't connect", "Keine Verbindung möglich", "Не удалось соединиться", "无法建立连接"],
    "Giden arama": ["Outgoing call", "Ausgehender Anruf", "Исходящий", "呼出"],
    "Gelen arama": ["Incoming call", "Eingehender Anruf", "Входящий", "呼入"],
    "Cevapsız arama": ["Missed call", "Verpasster Anruf", "Пропущенный", "未接来电"],
    "Aramalar kapalı (Ayarlar): sen arayabilirsin, seni kimse arayamaz.": ["Calls are off (Settings): you can call others, but nobody can call you.", "Anrufe sind aus (Einstellungen): Du kannst anrufen, aber niemand kann dich anrufen.", "Звонки выключены (Настройки): ты можешь звонить, но тебе — никто.", "来电已关闭（设置）：你可以呼叫别人，但没有人能呼叫你。"],
    "Kimliğini birine verdiğinde aranabilir olursun.": ["You become callable once you give your ID to someone.", "Du wirst erreichbar, sobald du jemandem deine ID gibst.", "Тебе смогут звонить, когда ты дашь кому-нибудь свой ID.", "把 ID 告诉别人后，你就可以接听来电了。"],
    "Aranabilirsin": ["You can be called", "Du bist erreichbar", "Тебе можно позвонить", "你可以接听来电"],
    "Doğrudan arama": ["Direct call", "Direkter Anruf", "Прямой звонок", "直接呼叫"],
    "{0} aranıyor…": ["Calling {0}…", "{0} wird angerufen…", "Звоним: {0}…", "正在呼叫 {0}…"],
    "{0} ile görüşmedesin.": ["You're in a call with {0}.", "Du sprichst mit {0}.", "Ты в разговоре с {0}.", "你正在与 {0} 通话。"],
    "{0} görüşmeden ayrıldı.": ["{0} left the call.", "{0} hat das Gespräch verlassen.", "{0} покинул(а) разговор.", "{0} 离开了通话。"],
    "GOS'ta beni ara! Kimliğim: {0}\n(GOS'u aç → Normal → \"Doğrudan\" → kimliği yapıştır → \"Ara\")": ["Call me on GOS! My ID: {0}\n(Open GOS → Normal → \"Direct\" → paste the ID → \"Call\")", "Ruf mich in GOS an! Meine ID: {0}\n(GOS öffnen → Normal → „Direkt“ → ID einfügen → „Anrufen“)", "Позвони мне в GOS! Мой ID: {0}\n(Открой GOS → Обычный → «Напрямую» → вставь ID → «Позвонить»)", "在 GOS 上呼叫我！我的 ID：{0}\n（打开 GOS → 普通 → “直接” → 粘贴 ID → “呼叫”）"],
    "Kimliğin kopyalandı — yalnızca güvendiğin kişilere gönder.": ["Your ID was copied — only send it to people you trust.", "Deine ID wurde kopiert — schick sie nur Menschen, denen du vertraust.", "ID скопирован — отправляй его только тем, кому доверяешь.", "你的 ID 已复制——只发给你信任的人。"],
    "Bu bir GOS kimliği değil. 16 karakterlik kimliğin tamamını yapıştır.": ["This isn't a GOS ID. Paste the whole 16-character ID.", "Das ist keine GOS-ID. Füge die ganze 16-stellige ID ein.", "Это не GOS ID. Вставь весь ID из 16 символов.", "这不是 GOS ID。请粘贴完整的 16 位 ID。"],
    "Doğrudan arama Ghost modunda kullanılamaz.": ["Direct calls can't be used in Ghost mode.", "Direkte Anrufe sind im Ghost-Modus nicht möglich.", "Прямые звонки недоступны в режиме Ghost.", "Ghost 模式下不能使用直接呼叫。"],
    "Bu senin kendi kimliğin; arayacağın kişininkini yaz.": ["That's your own ID; enter the ID of the person you want to call.", "Das ist deine eigene ID; gib die der Person ein, die du anrufen willst.", "Это твой собственный ID; введи ID того, кому звонишь.", "这是你自己的 ID；请输入你要呼叫的人的 ID。"],
    "Çağrı bulunamadı": ["Call not found", "Anruf nicht gefunden", "Звонок не найден", "找不到该来电"],
    "Seni arıyor": ["Is calling you", "Ruft dich an", "Звонит тебе", "正在呼叫你"],
    "Sponsorlarımız": ["Our sponsors", "Unsere Sponsoren", "Наши спонсоры", "我们的赞助者"],
    "HAYALETİ ÖZGÜR BIRAKANLAR": ["THOSE WHO SET THE GHOST FREE", "DIE DEN GEIST BEFREIEN", "ОСВОБОДИВШИЕ ПРИЗРАКА", "让幽灵自由的人"],
    "Hayaleti Özgür Bırakanlar": ["Those Who Set the Ghost Free", "Die den Geist befreien", "Освободившие призрака", "让幽灵自由的人"],
    "GOS reklamsız, ücretsiz ve özgür kalsın diye destek olanlar": ["Those who support GOS so it stays ad-free, free of charge and free", "Sie unterstützen GOS, damit es werbefrei, kostenlos und frei bleibt", "Те, кто поддерживает GOS, чтобы он оставался без рекламы, бесплатным и свободным", "支持 GOS 保持无广告、免费与自由的人"],
    "Altın Sponsor": ["Gold Sponsor", "Gold-Sponsor", "Золотой спонсор", "金牌赞助"],
    "Gümüş Sponsor": ["Silver Sponsor", "Silber-Sponsor", "Серебряный спонсор", "银牌赞助"],
    "Bronz Sponsor": ["Bronze Sponsor", "Bronze-Sponsor", "Бронзовый спонсор", "铜牌赞助"],
    "Diğer sponsorlar": ["Other sponsors", "Weitere Sponsoren", "Другие спонсоры", "其他赞助者"],
    "İletişim": ["Contact", "Kontakt", "Связь", "联系"],
    "Sponsor olmak, bir öneride bulunmak ya da bir sorunu bildirmek için GitHub'dan yaz.": ["To become a sponsor, suggest something or report a problem, write to us on GitHub.", "Um Sponsor zu werden, etwas vorzuschlagen oder ein Problem zu melden, schreib uns auf GitHub.", "Чтобы стать спонсором, что-то предложить или сообщить о проблеме, напиши нам на GitHub.", "如需成为赞助者、提出建议或报告问题，请在 GitHub 上联系我们。"],
    "Bize yaz": ["Write to us", "Schreib uns", "Написать нам", "联系我们"],
    "Reklam yok · Ücret yok · Veri toplama yok": ["No ads · No fees · No data collection", "Keine Werbung · Keine Kosten · Keine Datensammlung", "Без рекламы · Бесплатно · Без сбора данных", "无广告 · 免费 · 不收集数据"],
    "Bağlantı açılamadı.": ["Couldn't open the link.", "Der Link konnte nicht geöffnet werden.", "Не удалось открыть ссылку.", "无法打开链接。"],
    "Bilinmeyen bağlantı": ["Unknown link", "Unbekannter Link", "Неизвестная ссылка", "未知链接"],
    // Üst çubuk, modlar
    "Buluşma Noktası: aynı ad ve parolayı yazan herkes buluşur (8 kişiye kadar); kuran biri yoktur, herkes istediği an girip çıkar": ["Meeting Point: everyone who enters the same name and password meets (up to 8 people); nobody owns it, so anyone can come and go at any time", "Treffpunkt: Wer denselben Namen und dasselbe Passwort eingibt, trifft sich (bis zu 8 Personen); er gehört niemandem, alle können jederzeit kommen und gehen", "Место встречи: встречаются все, кто ввёл одинаковые название и пароль (до 8 человек); хозяина нет, каждый может войти и выйти в любой момент", "集合点：输入相同名称和密码的人会相遇（最多 8 人）；没有创建者，任何人都可以随时进出"],
    "Oda Kur: bir kişi odayı kurar, diğerleri ad ve parolayla katılır. Kuran kişi birini herkes için susturabilir, odadan çıkarabilir ve odayı kilitleyebilir; o çıkınca oda kapanır": ["Create Room: one person creates the room, the others join with its name and password. The creator can mute someone for everyone, remove them and lock the room; it closes when the creator leaves", "Raum erstellen: Eine Person erstellt den Raum, die anderen treten mit Name und Passwort bei. Der Ersteller kann jemanden für alle stummschalten, entfernen und den Raum sperren; geht er, schließt sich der Raum", "Создать комнату: один человек создаёт комнату, остальные входят по названию и паролю. Создатель может выключить кому-то звук для всех, удалить его и запереть комнату; когда создатель выходит, она закрывается", "创建房间：由一个人创建房间，其他人用名称和密码加入。创建者可以将某人对所有人静音、移出房间，也可以锁定房间；创建者离开后房间关闭"],
    "Görüntülü görüşme: aramada ya da görüşme sürerken kameranı açabilirsin; görüntün de uçtan uca şifrelidir ve doğrudan karşı tarafa gider": ["Video calls: turn on your camera when calling or at any time during a call; your picture is end-to-end encrypted too and goes straight to the other side", "Videoanrufe: Kamera beim Anrufen oder jederzeit im Gespräch einschalten; auch dein Bild ist Ende-zu-Ende-verschlüsselt und geht direkt zur Gegenseite", "Видеозвонки: включи камеру при звонке или в любой момент разговора; изображение тоже защищено сквозным шифрованием и идёт напрямую собеседнику", "视频通话：呼叫时或通话中随时可以打开摄像头；画面同样端到端加密，直接传给对方"],
    "Görüntülü görüşme çalışır ama Tor yavaş olduğu için görüntü küçük ve gecikmelidir; kamera açılmadan önce sorulur": ["Video calls work, but because Tor is slow the picture is small and delayed; you're asked before the camera turns on", "Videoanrufe funktionieren, aber weil Tor langsam ist, bleibt das Bild klein und verzögert; vor dem Einschalten der Kamera wirst du gefragt", "Видеозвонки работают, но из-за медленного Tor изображение небольшое и с задержкой; перед включением камеры появится вопрос", "可以视频通话，但由于 Tor 较慢，画面较小且有延迟；打开摄像头前会先询问"],
    "Sohbette “Dosya bilgilerini sil”i açarsan konum, cihaz, tarih, yazar gibi gizli bilgiler dosya gönderilmeden silinir": ["Turn on “Remove file metadata” in the chat to remove hidden details such as location, device, date and author before a file is sent", "Mit „Datei-Metadaten entfernen“ im Chat werden versteckte Angaben wie Ort, Gerät, Datum und Autor vor dem Senden einer Datei gelöscht", "Включи в чате «Удалять метаданные файлов», и скрытые данные (место, устройство, дата, автор) будут удаляться перед отправкой файла", "在聊天中打开“清除文件元数据”，发送文件前会清除位置、设备、日期、作者等隐藏信息"],
    "Gönderdiğin dosyalardaki konum, cihaz, tarih, yazar gibi gizli bilgiler silinir; silinemeyen dosya türlerinde önce sorulur": ["Hidden details such as location, device, date and author are removed from files you send; for file types that can't be cleaned you're asked first", "Versteckte Angaben wie Ort, Gerät, Datum und Autor werden aus gesendeten Dateien gelöscht; bei Dateitypen, die sich nicht bereinigen lassen, wirst du vorher gefragt", "Скрытые данные (место, устройство, дата, автор) удаляются из отправляемых файлов; если тип файла нельзя очистить, сначала появится вопрос", "你发送的文件中的位置、设备、日期、作者等隐藏信息会被清除；无法清理的文件类型会先询问你"],
    "Oda, ekip ve görüntülü arama": ["Rooms, teams and video calls", "Räume, Teams und Videoanrufe", "Комнаты, команды и видеозвонки", "房间、团队和视频通话"],
    "Hazırlanıyor": ["Preparing", "Bereite vor", "Подготовка", "准备中"],
    "Hazır": ["Ready", "Bereit", "Готово", "就绪"],
    "Sınırlı": ["Limited", "Eingeschränkt", "Ограничено", "受限"],
    "Hata": ["Error", "Fehler", "Ошибка", "错误"],
    "Normal mod açık": ["Normal mode is on", "Normal-Modus ist an", "Обычный режим включён", "普通模式已开启"],
    "Ghost modu açık": ["Ghost mode is on", "Ghost-Modus ist an", "Режим Ghost включён", "Ghost 模式已开启"],
    "Dil": ["Language", "Sprache", "Язык", "语言"],
    "Bildirim sesleri": ["Notification sounds", "Benachrichtigungstöne", "Звуки уведомлений", "提示音"],
    // ── Ekip ──
    "Ekip": ["Team", "Team", "Команда", "团队"],
    "birbirini çaldır": ["ring each other", "einander anrufen", "звоните друг другу", "互相呼叫"],
    "Çağrı zili, katılma, ayrılma, mesaj, mikrofon ve mod sesleri": ["Ringtone, join, leave, message, microphone and mode sounds", "Klingelton sowie Töne für Beitreten, Verlassen, Nachrichten, Mikrofon und Modus", "Звонок, звуки входа, выхода, сообщений, микрофона и режима", "来电铃声，以及加入、离开、消息、麦克风和模式提示音"],
    "Windows ile başla": ["Start with Windows", "Mit Windows starten", "Запускать вместе с Windows", "随 Windows 启动"],
    "Bilgisayar açılınca GOS pencere açmadan, saatin yanındaki simgede başlar": ["When the PC turns on, GOS starts without a window, as an icon next to the clock", "Beim Einschalten des PCs startet GOS ohne Fenster als Symbol neben der Uhr", "При включении компьютера GOS запускается без окна, значком рядом с часами", "电脑开机后，GOS 不打开窗口，只在时钟旁显示图标"],
    "Telefon açılınca başla": ["Start when the phone starts", "Beim Einschalten des Telefons starten", "Запускать при включении телефона", "手机开机时启动"],
    "Telefonu yeniden başlatıp kilidini açınca GOS arka planda bağlanır; açman gerekmez": ["After you restart and unlock the phone, GOS connects in the background; you don't need to open it", "Nach dem Neustart und Entsperren des Telefons verbindet sich GOS im Hintergrund; du musst es nicht öffnen", "После перезагрузки и разблокировки телефона GOS подключается в фоне; открывать его не нужно", "手机重启并解锁后，GOS 会在后台连接，无需打开"],
    "Oturum açılınca başla": ["Start when I log in", "Beim Anmelden starten", "Запускать при входе в систему", "登录时启动"],
    "Oturum açılınca GOS pencere açmadan, sistem tepsisindeki simgede başlar": ["When you log in, GOS starts without a window, as an icon in the system tray", "Beim Anmelden startet GOS ohne Fenster als Symbol im Infobereich", "При входе в систему GOS запускается без окна, значком в системном трее", "登录后，GOS 不打开窗口，只在系统托盘中显示图标"],
    "Masaüstünün başlangıç uygulamaları ayarından kapatılmış; buradan yeniden açabilirsin": ["Turned off in your desktop's startup apps setting; you can turn it back on here", "In den Autostart-Einstellungen deiner Arbeitsumgebung deaktiviert; hier kannst du es wieder einschalten", "Отключено в настройках автозапуска рабочего стола; здесь можно включить снова", "已在桌面环境的启动应用设置中关闭；你可以在这里重新开启"],
    "Oturum açılınca başlama ayarı yazılamadı": ["Couldn't save the start-at-login setting", "Die Autostart-Einstellung konnte nicht gespeichert werden", "Не удалось сохранить настройку автозапуска", "无法保存登录时启动设置"],
    "Windows'un başlangıç uygulamaları ayarından kapatılmış; buradan yeniden açabilirsin": ["Turned off in the Windows startup apps setting; you can turn it back on here", "In den Autostart-Einstellungen von Windows deaktiviert; hier kannst du es wieder einschalten", "Отключено в настройках автозагрузки Windows; здесь можно включить снова", "已在 Windows 的启动应用设置中关闭；你可以在这里重新开启"],
    "GOS artık bilgisayar açılınca başlar. Giriş ekranındaki ayarlardan kapatabilirsin.": ["GOS now starts when the PC turns on. You can turn this off in the settings on the start screen.", "GOS startet jetzt beim Einschalten des PCs. In den Einstellungen auf dem Startbildschirm kannst du das ausschalten.", "Теперь GOS запускается при включении компьютера. Отключить это можно в настройках на начальном экране.", "GOS 现在会随电脑开机启动。你可以在开始界面的设置中关闭。"],
    "Rahatsız etme": ["Do not disturb", "Nicht stören", "Не беспокоить", "勿扰"],
    "Çaldıranlar sende çalmaz; cevapsız çağrı olarak görünür": ["Calls don't ring; they appear as missed calls", "Anrufe klingeln nicht, sie erscheinen als verpasst", "Вызовы не звонят, а отображаются как пропущенные", "别人呼叫你时不响铃，只显示为未接来电"],
    "Ekiptekiler kimin çevrimiçi olduğunu görür, görüşmede olmadan da yazışır ve birbirini çaldırır; oda adı ve parola yazılmaz. GOS saatin yanındaki simgede dururken de çalar. En fazla 8 kişi.": ["Team members see who is online, chat even when nobody is in a call, and ring each other; no room name or password needed. It rings even while GOS is just an icon next to the clock. Up to 8 people.", "Teammitglieder sehen, wer online ist, schreiben sich auch ohne Gespräch und rufen einander an; ohne Raumname und Passwort. Es klingelt auch, wenn GOS nur als Symbol neben der Uhr läuft. Bis zu 8 Personen.", "Участники видят, кто в сети, переписываются и без разговора и звонят друг другу без имени комнаты и пароля. Звонок слышен, даже когда GOS свёрнут в значок рядом с часами. До 8 человек.", "团队成员可以看到谁在线，不在通话中也能聊天，并能互相呼叫，无需输入房间名和密码。GOS 只在时钟旁显示图标时也会响铃。最多 8 人。"],
    "Yeni ekibin adı": ["New team's name", "Name des neuen Teams", "Название новой команды", "新团队名称"],
    "ör. Gece Kuşları": ["e.g. Night Owls", "z. B. Nachteulen", "напр. Ночные совы", "例如：夜猫子"],
    "Kur": ["Create", "Gründen", "Создать", "创建"],
    "Davet kodu": ["Invite code", "Einladungscode", "Код приглашения", "邀请码"],
    "Katıl": ["Join", "Beitreten", "Вступить", "加入"],
    "Ekipten çağır": ["Call from the team", "Aus dem Team rufen", "Позвать из команды", "从团队呼叫"],
    "Ekip: davet koduyla girilir; üyeler birbirinin çevrimiçi olduğunu görür ve çaldırır. Buluşma sunucuları ekip adını, üyeleri ve kimin kimi çaldırdığını göremez": ["Team: you join with an invite code; members see who is online and ring each other. The rendezvous servers can't see the team's name, its members or who rings whom", "Team: Beitritt mit Einladungscode; Mitglieder sehen, wer online ist, und rufen einander an. Die Vermittlungsserver sehen weder Teamname noch Mitglieder noch wer wen anruft", "Команда: вступление по коду приглашения; участники видят, кто в сети, и звонят друг другу. Серверы встречи не видят ни названия команды, ни участников, ни кто кому звонит", "团队：凭邀请码加入；成员可以看到彼此是否在线并互相呼叫。中转服务器看不到团队名称、成员以及谁在呼叫谁"],
    "Ekip bağlantısı Ghost'a geçince kesilir: çevrimdışı görünürsün ve kimse seni çaldıramaz": ["The team connection is cut when you switch to Ghost: you appear offline and nobody can ring you", "Die Teamverbindung wird beim Wechsel zu Ghost getrennt: Du erscheinst offline und niemand kann dich anrufen", "При переходе в Ghost связь с командой разрывается: ты не в сети, и никто не может тебе позвонить", "切换到 Ghost 后团队连接会断开：你显示为离线，没有人能呼叫你"],
    "Çevrimiçi": ["Online", "Online", "В сети", "在线"],
    "Çevrimdışı": ["Offline", "Offline", "Не в сети", "离线"],
    "Görüşmede": ["In a call", "Im Gespräch", "В разговоре", "通话中"],
    "Başka bir görüşmede": ["In another call", "In einem anderen Gespräch", "В другом разговоре", "在其他通话中"],
    "Ekip görüşmesinde": ["In the team call", "Im Teamgespräch", "В разговоре команды", "在团队通话中"],
    "Rahatsız etme açık": ["Do not disturb is on", "„Nicht stören“ ist an", "Режим «Не беспокоить»", "已开启勿扰"],
    "Aranıyor…": ["Calling…", "Rufe an…", "Вызов…", "正在呼叫…"],
    "Çalıyor…": ["Ringing…", "Klingelt…", "Звонит…", "正在响铃…"],
    "Geliyor…": ["Joining…", "Kommt…", "Подключается…", "正在加入…"],
    "Meşgul": ["Busy", "Beschäftigt", "Занят", "忙碌"],
    "Başka bir çağrıda": ["On another call", "In einem anderen Anruf", "Занят другим вызовом", "正在接听其他来电"],
    "Cevap vermedi": ["No answer", "Keine Antwort", "Нет ответа", "无人接听"],
    "Çaldır": ["Ring", "Anrufen", "Позвонить", "呼叫"],
    "Herkesi çaldır": ["Ring everyone", "Alle anrufen", "Позвонить всем", "呼叫所有人"],
    "Görüşmeye gir": ["Enter the call", "Ins Gespräch", "Войти в разговор", "进入通话"],
    "Görüşmeye katıl ({0})": ["Join the call ({0})", "Beitreten ({0})", "Присоединиться ({0})", "加入通话（{0}）"],
    "{0}/{1} çevrimiçi": ["{0}/{1} online", "{0}/{1} online", "{0}/{1} в сети", "{0}/{1} 在线"],
    "Cevapsız çağrı: {0}": ["Missed call: {0}", "Verpasster Anruf: {0}", "Пропущенный вызов: {0}", "未接来电：{0}"],
    "Cevapsız çağrı": ["Missed call", "Verpasster Anruf", "Пропущенный вызов", "未接来电"],
    "Cevapsız çağrıları temizle": ["Clear missed calls", "Verpasste Anrufe löschen", "Очистить пропущенные", "清除未接来电"],
    "Ekipte şimdilik yalnızsın. Davet kodunu arkadaşlarına gönder; kodu bir kez yapıştıran üye olur.": ["You're alone in the team for now. Send the invite code to your friends; anyone who pastes it once becomes a member.", "Du bist noch allein im Team. Schick deinen Freunden den Einladungscode; wer ihn einmal einfügt, ist Mitglied.", "Пока в команде только ты. Отправь друзьям код приглашения: кто вставит его один раз, станет участником.", "团队里暂时只有你一个人。把邀请码发给朋友；粘贴一次即可成为成员。"],
    "Davet kodunu kopyala": ["Copy invite code", "Einladungscode kopieren", "Копировать код", "复制邀请码"],
    "Ayrıl": ["Leave", "Verlassen", "Выйти", "退出"],
    "Emin misin? Ekipten ayrıl": ["Sure? Leave the team", "Sicher? Team verlassen", "Точно? Выйти из команды", "确定吗？退出团队"],
    "GOS'ta \"{0}\" ekibime katıl!\nDavet kodu:\n{1}\n(GOS'u aç → Normal → \"Ekip\" → \"Davet kodu\" kutusuna yapıştır → \"Katıl\". Kodu bilen herkes ekibe girebilir; yalnızca arkadaşlarına gönder.)": ["Join my team \"{0}\" on GOS!\nInvite code:\n{1}\n(Open GOS → Normal → \"Team\" → paste into \"Invite code\" → \"Join\". Anyone with the code can join the team; only send it to friends.)", "Komm in mein Team „{0}“ auf GOS!\nEinladungscode:\n{1}\n(GOS öffnen → Normal → „Team“ → bei „Einladungscode“ einfügen → „Beitreten“. Jeder mit dem Code kann dem Team beitreten; nur an Freunde schicken.)", "Вступай в мою команду «{0}» в GOS!\nКод приглашения:\n{1}\n(Открой GOS → Обычный → «Команда» → вставь в поле «Код приглашения» → «Вступить». Вступить может любой, у кого есть код; отправляй только друзьям.)", "来 GOS 加入我的团队“{0}”！\n邀请码：\n{1}\n（打开 GOS → 普通 → “团队” → 粘贴到“邀请码”框 → “加入”。知道邀请码的人都能加入团队，请只发给朋友。）"],
    "Davet kopyalandı — yalnızca ekibe alacağın kişilere gönder.": ["Invite copied — only send it to people you want in the team.", "Einladung kopiert — nur an Leute schicken, die ins Team sollen.", "Приглашение скопировано — отправляй только тем, кого хочешь видеть в команде.", "邀请已复制，请只发给你想加入团队的人。"],
    "Ekip kuruldu. Davet kodunu arkadaşlarına gönder.": ["Team created. Send the invite code to your friends.", "Team gegründet. Schick deinen Freunden den Einladungscode.", "Команда создана. Отправь друзьям код приглашения.", "团队已创建。把邀请码发给朋友吧。"],
    "Ekibe katıldın.": ["You joined the team.", "Du bist dem Team beigetreten.", "Ты теперь в команде.", "你已加入团队。"],
    "{0}, {1} ekibine katıldı": ["{0} joined the team {1}", "{0} ist dem Team {1} beigetreten", "{0} вступает в команду {1}", "{0} 加入了团队 {1}"],
    "{0}, {1} ekibinden ayrıldı": ["{0} left the team {1}", "{0} hat das Team {1} verlassen", "{0} выходит из команды {1}", "{0} 退出了团队 {1}"],
    "“{0}” ekibinin görüşmesindesin.": ["You're in the “{0}” team call.", "Du bist im Teamgespräch „{0}“.", "Ты в разговоре команды «{0}».", "你已进入团队“{0}”的通话。"],
    "Misafir": ["Guest", "Gast", "Гость", "访客"],
    "Seni çaldırıyor": ["is calling you", "ruft dich an", "звонит тебе", "正在呼叫你"],
    "Cevapla": ["Answer", "Annehmen", "Ответить", "接听"],
    "Yanıtla": ["Answer", "Annehmen", "Ответить", "接听"],
    "Reddet": ["Decline", "Ablehnen", "Отклонить", "拒绝"],
    "GOS'u aç": ["Open GOS", "GOS öffnen", "Открыть GOS", "打开 GOS"],
    "Ekibin adını yaz.": ["Enter the team's name.", "Gib den Namen des Teams ein.", "Введи название команды.", "请输入团队名称。"],
    "Ekip kurulamadı": ["Couldn't create the team", "Team konnte nicht gegründet werden", "Не удалось создать команду", "无法创建团队"],
    "Ekip bulunamadı": ["Team not found", "Team nicht gefunden", "Команда не найдена", "找不到团队"],
    "Ekipler açılamadı": ["Couldn't open the teams", "Teams konnten nicht geöffnet werden", "Не удалось открыть команды", "无法打开团队"],
    "Bu ekiptesin zaten.": ["You're already in this team.", "Du bist bereits in diesem Team.", "Ты уже в этой команде.", "你已经在这个团队里了。"],
    "En fazla {0} ekipte olabilirsin.": ["You can be in up to {0} teams.", "Du kannst in höchstens {0} Teams sein.", "Можно состоять не более чем в {0} командах.", "你最多可以加入 {0} 个团队。"],
    "Davet kodu geçersiz. Kodun tamamını yapıştırdığından emin ol.": ["Invalid invite code. Make sure you pasted the whole code.", "Ungültiger Einladungscode. Hast du den ganzen Code eingefügt?", "Неверный код приглашения. Убедись, что вставлен весь код.", "邀请码无效。请确认已粘贴完整的邀请码。"],
    "Ekip bağlantısı kapalı.": ["The team connection is off.", "Die Teamverbindung ist aus.", "Связь с командой отключена.", "团队连接已关闭。"],
    "Ekip sunucularına ulaşılamadı. İnternet bağlantını ya da güvenlik duvarını kontrol et (TCP 1883 portu açık olmalı).": ["Couldn't reach the team servers. Check your internet connection or firewall (TCP port 1883 must be open).", "Teamserver nicht erreichbar. Prüfe Internetverbindung oder Firewall (TCP-Port 1883 muss offen sein).", "Серверы команды недоступны. Проверь интернет или брандмауэр (нужен открытый TCP-порт 1883).", "无法连接团队服务器。请检查网络连接或防火墙（需要开放 TCP 1883 端口）。"],
    "Ekip dolu ({0}/{1} kişi).": ["The team is full ({0}/{1} people).", "Das Team ist voll ({0}/{1} Personen).", "Команда заполнена ({0}/{1}).", "团队已满（{0}/{1} 人）。"],
    "Ekip sunucularına bağlı değilsin.": ["You're not connected to the team servers.", "Du bist nicht mit den Teamservern verbunden.", "Нет связи с серверами команды.", "你未连接到团队服务器。"],
    "Bu kişi şu an çaldırılamıyor.": ["This person can't be rung right now.", "Diese Person kann gerade nicht angerufen werden.", "Сейчас этому человеку нельзя позвонить.", "现在无法呼叫此人。"],
    "Çaldırılacak çevrimiçi kimse yok.": ["Nobody is online to ring.", "Niemand ist online, den du anrufen kannst.", "Некому звонить: никого нет в сети.", "没有可呼叫的在线成员。"],
    "Ekipler Ghost modunda kullanılamaz.": ["Teams can't be used in Ghost mode.", "Teams können im Ghost-Modus nicht genutzt werden.", "Команды недоступны в режиме Ghost.", "Ghost 模式下无法使用团队。"],
    "Windows ile başlama ayarı yazılamadı ({0})": ["Couldn't save the start-with-Windows setting ({0})", "Autostart-Einstellung konnte nicht gespeichert werden ({0})", "Не удалось сохранить настройку автозагрузки ({0})", "无法保存随 Windows 启动的设置（{0}）"],
    "Görüşme sürerken giriş ekranına dönülemez": ["You can't go back to the start screen during a call", "Während eines Gesprächs geht es nicht zurück zum Startbildschirm", "Во время звонка нельзя вернуться на начальный экран", "通话期间无法返回开始界面"],
    "Önce bir kullanıcı adı yaz — odadakiler seni bu adla görür.": ["Enter a username first — others in the room see you by this name.", "Gib zuerst einen Benutzernamen ein — so sehen dich die anderen im Raum.", "Сначала введи имя пользователя — под ним тебя видят в комнате.", "请先输入用户名，房间里的人会看到这个名字。"],
    "Sürüm {0}": ["Version {0}", "Version {0}", "Версия {0}", "版本 {0}"],
    "Sürüm denetleniyor…": ["Checking version…", "Version wird geprüft…", "Проверка версии…", "正在检查版本…"],
    "Güncellemeleri denetle": ["Check for updates", "Nach Updates suchen", "Проверить обновления", "检查更新"],
    "Denetleniyor…": ["Checking…", "Wird geprüft…", "Проверка…", "正在检查…"],
    "En son sürümü kullanıyorsun ({0})": ["You're on the latest version ({0})", "Du nutzt die neueste Version ({0})", "У тебя последняя версия ({0})", "你使用的是最新版本（{0}）"],
    "Henüz yayımlanmış sürüm yok ({0})": ["No release published yet ({0})", "Noch keine Version veröffentlicht ({0})", "Опубликованных версий пока нет ({0})", "还没有发布任何版本（{0}）"],
    "Yeni sürüm var: {0}": ["New version available: {0}", "Neue Version verfügbar: {0}", "Доступна новая версия: {0}", "有新版本：{0}"],
    "Güncelle": ["Update", "Aktualisieren", "Обновить", "更新"],
    "Sayfayı aç": ["Open page", "Seite öffnen", "Открыть страницу", "打开页面"],
    "Tekrar dene": ["Try again", "Erneut versuchen", "Повторить", "重试"],
    "Yeniden denetle": ["Check again", "Erneut prüfen", "Проверить снова", "重新检查"],
    "İndiriliyor… {0}": ["Downloading… {0}", "Wird heruntergeladen… {0}", "Загрузка… {0}", "正在下载… {0}"],
    "Güncellendi, yeniden başlatılıyor…": ["Updated, restarting…", "Aktualisiert, wird neu gestartet…", "Обновлено, перезапуск…", "更新完成，正在重启…"],
    "Denetlenemedi: {0}": ["Couldn't check: {0}", "Prüfung fehlgeschlagen: {0}", "Не удалось проверить: {0}", "无法检查更新：{0}"],
    "Güncellenemedi: {0}": ["Couldn't update: {0}", "Aktualisierung fehlgeschlagen: {0}", "Не удалось обновить: {0}", "无法更新：{0}"],
    "GitHub'a bağlanılamadı": ["Couldn't connect to GitHub", "Keine Verbindung zu GitHub", "Не удалось подключиться к GitHub", "无法连接 GitHub"],
    "GitHub yanıtı: {0}": ["GitHub's response: {0}", "Antwort von GitHub: {0}", "Ответ GitHub: {0}", "GitHub 的响应：{0}"],
    "GitHub yanıtı okunamadı": ["Couldn't read GitHub's response", "Die Antwort von GitHub konnte nicht gelesen werden", "Не удалось прочитать ответ GitHub", "无法读取 GitHub 的响应"],
    "İndirilen dosya bozuk": ["The downloaded file is corrupt", "Die heruntergeladene Datei ist beschädigt", "Загруженный файл повреждён", "下载的文件已损坏"],
    "Bu sürüm henüz imzalanmadı. Biraz sonra yeniden dene.": ["This version hasn't been signed yet. Try again in a little while.", "Diese Version ist noch nicht signiert. Versuche es etwas später erneut.", "Эта версия ещё не подписана. Попробуй чуть позже.", "此版本尚未签名。请稍后再试。"],
    "Güncellemenin imzası geçersiz, kurulmadı": ["The update's signature is invalid, so it wasn't installed", "Die Signatur des Updates ist ungültig, es wurde nicht installiert", "Подпись обновления недействительна, оно не установлено", "更新的签名无效，未安装"],
    "Güncelleme indirilemedi": ["Couldn't download the update", "Update konnte nicht heruntergeladen werden", "Не удалось загрузить обновление", "无法下载更新"],
    "Uygulama dosyası değiştirilemedi (bu klasöre yazma izni yok)": ["Couldn't replace the app file (no write permission in this folder)", "Die App-Datei konnte nicht ersetzt werden (keine Schreibrechte in diesem Ordner)", "Не удалось заменить файл приложения (нет прав на запись в эту папку)", "无法替换程序文件（没有此文件夹的写入权限）"],
    "Görüşme sürerken güncellenemez": ["Can't update during a call", "Während eines Gesprächs kann nicht aktualisiert werden", "Во время звонка обновление невозможно", "通话期间无法更新"],
    "Önce güncellemeleri denetle": ["Check for updates first", "Zuerst nach Updates suchen", "Сначала проверь обновления", "请先检查更新"],
    "Geri": ["Back", "Zurück", "Назад", "返回"],
    "Giriş ekranı": ["Start screen", "Startbildschirm", "Начальный экран", "开始界面"],
    "Giriş ekranına dön": ["Back to the start screen", "Zurück zum Startbildschirm", "Вернуться на начальный экран", "返回开始界面"],
    "Görsel ekle (görüşmedekiler seni bununla görür)": ["Add a picture (people in the call see you with it)", "Bild hinzufügen (die Personen im Anruf sehen dich damit)", "Добавить картинку (участники звонка увидят тебя с ней)", "添加头像（通话中的人会看到）"],
    "Görseli değiştir": ["Change the picture", "Bild ändern", "Сменить картинку", "更换头像"],
    "Görseli kaldır": ["Remove the picture", "Bild entfernen", "Убрать картинку", "移除头像"],
    "Bu görsel açılamadı. PNG, JPG ya da WebP dene.": ["Couldn't open this picture. Try PNG, JPG or WebP.", "Dieses Bild konnte nicht geöffnet werden. Versuche PNG, JPG oder WebP.", "Не удалось открыть картинку. Попробуй PNG, JPG или WebP.", "无法打开这张图片。请试试 PNG、JPG 或 WebP。"],
    "Kullanıcı adın": ["Your username", "Dein Benutzername", "Твоё имя пользователя", "你的用户名"],
    "Devam et": ["Continue", "Weiter", "Продолжить", "继续"],
    "Kaynak kodunu GitHub'da aç": ["Open the source code on GitHub", "Quellcode auf GitHub öffnen", "Открыть исходный код на GitHub", "在 GitHub 上查看源代码"],
    "GitHub açılamadı": ["Couldn't open GitHub", "GitHub konnte nicht geöffnet werden", "Не удалось открыть GitHub", "无法打开 GitHub"],
    "Mod": ["Mode", "Modus", "Режим", "模式"],
    "Normal": ["Normal", "Normal", "Обычный", "普通"],
    "Mod seçimi": ["Mode selection", "Moduswahl", "Выбор режима", "模式选择"],
    "Modunu seç": ["Choose your mode", "Wähle deinen Modus", "Выбери режим", "选择模式"],
    "Seç": ["Select", "Wählen", "Выбрать", "选择"],
    "En düşük gecikme": ["Lowest delay", "Geringste Verzögerung", "Минимальная задержка", "延迟最低"],
    "Akıcı ekran paylaşımı": ["Smooth screen sharing", "Flüssige Bildschirmfreigabe", "Плавный показ экрана", "流畅的屏幕共享"],
    "Her şey Tor üzerinden": ["Everything goes through Tor", "Alles läuft über Tor", "Всё идёт через Tor", "全部流量经过 Tor"],
    "IP adresini kimse görmez": ["No one sees your IP address", "Niemand sieht deine IP-Adresse", "Никто не видит твой IP-адрес", "没有人能看到你的 IP 地址"],
    "Ses biraz gecikir": ["Audio is slightly delayed", "Ton ist leicht verzögert", "Звук немного запаздывает", "声音略有延迟"],
    "Mod seçimine dön": ["Back to mode selection", "Zurück zur Moduswahl", "Вернуться к выбору режима", "返回模式选择"],
    "Görüşme sürerken mod değiştirilemez": ["You can't change the mode during a call", "Während eines Gesprächs kann der Modus nicht geändert werden", "Во время звонка нельзя сменить режим", "通话期间无法切换模式"],
    "Bağlanırken geri dönülemez": ["You can't go back while connecting", "Während des Verbindens geht es nicht zurück", "Нельзя вернуться во время подключения", "连接过程中无法返回"],
    "Fon müziğini kapat": ["Mute the background music", "Hintergrundmusik stummschalten", "Выключить фоновую музыку", "关闭背景音乐"],
    "Fon müziğini aç": ["Play the background music", "Hintergrundmusik einschalten", "Включить фоновую музыку", "播放背景音乐"],
    "Fon müziği": ["Background music", "Hintergrundmusik", "Фоновая музыка", "背景音乐"],
    "Görüşme başlayana kadar çalar; her modun kendi müziği var": ["Plays until a call starts; each mode has its own music", "Läuft, bis ein Gespräch beginnt; jeder Modus hat eigene Musik", "Играет до начала звонка; у каждого режима своя музыка", "播放到通话开始为止；每种模式有自己的音乐"],
    "Açılışta güncelleme denetimi": ["Check for updates at startup", "Beim Start nach Updates suchen", "Проверять обновления при запуске", "启动时检查更新"],
    "Uygulama açılınca GitHub'a yeni sürüm sorulur (Tor'dan geçmez)": ["Asks GitHub for a new version when the app opens (doesn't go through Tor)", "Fragt GitHub beim Öffnen der App nach einer neuen Version (läuft nicht über Tor)", "При запуске спрашивает у GitHub новую версию (не через Tor)", "打开应用时向 GitHub 查询新版本（不经过 Tor）"],
    "Neler yeni?": ["What's new?", "Was ist neu?", "Что нового?", "更新内容"],
    "Daha sonra": ["Later", "Später", "Позже", "稍后"],
    "Sende {0} yüklü. Güncellersen indirilir ve uygulama yeniden başlar.": ["You have {0}. If you update, it's downloaded and the app restarts.", "Du hast {0}. Beim Aktualisieren wird es heruntergeladen und die App startet neu.", "У тебя {0}. При обновлении новая версия загрузится, и приложение перезапустится.", "你当前使用的是 {0}。选择更新后会下载新版本并重启应用。"],
    "Güncelleme hazır; görüşme bitince yeniden başlayacak": ["Update ready; it will restart when the call ends", "Update bereit; Neustart nach dem Gespräch", "Обновление готово; перезапуск после звонка", "更新已就绪；通话结束后将重启"],
    "Performans ve kalite": ["Performance and quality", "Leistung und Qualität", "Скорость и качество", "性能与画质"],
    "En üst düzey gizlilik": ["Maximum privacy", "Maximale Privatsphäre", "Максимальная приватность", "最高级别的隐私"],
    "Ayarlar": ["Settings", "Einstellungen", "Настройки", "设置"],
    "Kapat": ["Close", "Schließen", "Закрыть", "关闭"],
    "Bu mod nasıl çalışır?": ["How does this mode work?", "Wie funktioniert dieser Modus?", "Как работает этот режим?", "这个模式如何工作？"],
    "Normal mod": ["Normal mode", "Normal-Modus", "Обычный режим", "普通模式"],
    "Ses, görüntü ve mesajlar uçtan uca şifrelidir; doğrudan cihazlar arasında gider, sunucudan geçmez": ["Voice, video and messages are end-to-end encrypted; they go directly between devices, not through a server", "Ton, Bild und Nachrichten sind Ende-zu-Ende-verschlüsselt; sie gehen direkt von Gerät zu Gerät, nicht über einen Server", "Звук, видео и сообщения защищены сквозным шифрованием; они идут напрямую между устройствами, а не через сервер", "语音、画面和消息均为端到端加密，在设备之间直接传输，不经过服务器"],
    "En düşük gecikme ve en iyi ses kalitesi": ["Lowest delay and best audio quality", "Geringste Verzögerung und beste Tonqualität", "Минимальная задержка и лучшее качество звука", "延迟最低，音质最佳"],
    "4K 120 FPS'ye kadar ekran paylaşımı; yalnızca izleyenlere gönderilir": ["Screen sharing up to 4K 120 FPS; sent only to people who watch", "Bildschirmfreigabe bis 4K 120 FPS; wird nur an Zuschauer gesendet", "Показ экрана до 4K 120 FPS; отправляется только тем, кто смотрит", "最高 4K 120 FPS 的屏幕共享；只发送给正在观看的人"],
    "Buluşma sunucuları yalnızca küçük şifreli mesajlar görür; oda adını, parolayı ve konuşmayı göremez": ["Meeting servers see only small encrypted messages; they can't see the room name, the password or the conversation", "Vermittlungsserver sehen nur kleine verschlüsselte Nachrichten; Raumname, Passwort und Gespräch sehen sie nicht", "Серверы-посредники видят только небольшие зашифрованные сообщения; название комнаты, пароль и разговор им не видны", "中转服务器只能看到很小的加密消息，看不到房间名、密码和通话内容"],
    "Her görüşmeye özel anahtarlar, 30 dakikada bir yenilenir; güvenlik kodu kişinin üzerine gelince görünür": ["Per-call keys, renewed every 30 minutes; hover over a person to see the safety code", "Eigene Schlüssel für jeden Anruf, alle 30 Minuten erneuert; den Sicherheitscode siehst du, wenn du auf eine Person zeigst", "Отдельные ключи для каждого звонка, обновляются каждые 30 минут; код безопасности виден при наведении на участника", "每次通话使用独立密钥，每 30 分钟更换一次；将鼠标悬停在某人上可查看安全码"],
    "Her görüşmeye özel anahtarlar, 30 dakikada bir yenilenir; güvenlik kodu kişiye dokununca görünür": ["Per-call keys, renewed every 30 minutes; tap a person to see the safety code", "Eigene Schlüssel für jeden Anruf, alle 30 Minuten erneuert; den Sicherheitscode siehst du, wenn du auf eine Person tippst", "Отдельные ключи для каждого звонка, обновляются каждые 30 минут; коснись участника, чтобы увидеть код безопасности", "每次通话使用独立密钥，每 30 分钟更换一次；点按某人可查看安全码"],
    "IP adresini görüştüğün kişiler ve bağlantıya yardım eden sunucular görebilir": ["The people you talk to and the servers that help you connect can see your IP address", "Deine Gesprächspartner und die Server, die beim Verbinden helfen, können deine IP-Adresse sehen", "Твой IP-адрес видят собеседники и серверы, которые помогают установить соединение", "与你通话的人和协助建立连接的服务器可以看到你的 IP 地址"],
    "Ghost modu": ["Ghost mode", "Ghost-Modus", "Режим Ghost", "Ghost 模式"],
    "Parola Argon2id ile türetilir (256 MB, parola denemek çok pahalı)": [
      "The password is derived with Argon2id (256 MB, guessing passwords is very expensive)",
      "Das Passwort wird mit Argon2id abgeleitet (256 MB, Passwortraten ist sehr teuer)",
      "Пароль обрабатывается Argon2id (256 МБ, подбор паролей очень дорог)", "密码通过 Argon2id 派生（256 MB，猜测密码的代价极高）"],
    "Her görüşmeye özel anahtarlar; 2 dakikada bir yenilenir (görüşme bitince parola ele geçse bile kayıtlar çözülemez)": [
      "Per-call keys, renewed every 2 minutes (even if the password leaks after the call, recordings can't be decrypted)",
      "Eigene Schlüssel für jeden Anruf, alle 2 Minuten erneuert (selbst wenn das Passwort nach dem Anruf bekannt wird, lassen sich Mitschnitte nicht entschlüsseln)",
      "Отдельные ключи для каждого звонка, обновляются каждые 2 минуты (даже если пароль утечёт после звонка, записи не расшифровать)", "每次通话使用独立密钥，每 2 分钟更换一次（即使通话后密码泄露，录下的数据也无法解密）"],
    "Kişi listesinde güvenlik kodu: karşı tarafla sesli karşılaştırın, aynıysa araya giren yok": [
      "Safety code in the people list: compare it out loud with the other person; if it matches, nobody is in the middle",
      "Sicherheitscode in der Personenliste: Vergleicht ihn laut miteinander; stimmt er überein, sitzt niemand dazwischen",
      "Код безопасности в списке участников: сравните его вслух; если совпадает, посредника нет", "成员列表中的安全码：请与对方口头核对，一致则说明没有中间人"],
    "Gelen dosyalar ve yapıştırdığın görseller geçici klasörde durur, görüşme bitince silinir (saklamak istediğini görüşme sırasında başka yere kopyala)": [
      "Received files and images you paste stay in a temporary folder and are deleted when the call ends (copy anything you want to keep elsewhere during the call)",
      "Empfangene Dateien und eingefügte Bilder liegen in einem temporären Ordner und werden nach dem Anruf gelöscht (kopiere, was du behalten willst, noch während des Anrufs woandershin)",
      "Полученные файлы и вставленные изображения хранятся во временной папке и удаляются после звонка (то, что хочешь сохранить, скопируй во время звонка)", "收到的文件和粘贴的图片保存在临时文件夹中，通话结束后删除（想保留的请在通话期间复制到别处）"],
    "Sahte trafik: ses sabit boyutlu paketlerle gider ve Tor'a hep aynı hızda veri akar; konuşup konuşmadığın, yazıp yazmadığın trafikten anlaşılmaz": [
      "Cover traffic: audio goes in fixed-size packets and data flows into Tor at a constant rate; nobody can tell from the traffic whether you're talking or typing",
      "Tarnverkehr: Ton wird in Paketen fester Größe gesendet und Daten fließen mit konstanter Rate in Tor; am Verkehr ist nicht erkennbar, ob du sprichst oder schreibst",
      "Маскирующий трафик: звук идёт пакетами одного размера, а данные уходят в Tor с постоянной скоростью; по трафику не понять, говоришь ты или пишешь", "掩护流量：声音以固定大小的数据包发送，流入 Tor 的数据速率始终不变；从流量上无法判断你是否在说话或打字"],
    "Tüm trafik Tor ağından geçer: IP adresini odadakiler dahil kimse görmez; buluşma sunucusu kullanılmaz": [
      "All traffic goes through the Tor network: nobody, including people in the room, sees your IP address; no meeting server is used",
      "Der gesamte Verkehr läuft über das Tor-Netzwerk: Niemand, auch nicht die Leute im Raum, sieht deine IP-Adresse; es wird kein Vermittlungsserver verwendet",
      "Весь трафик идёт через сеть Tor: твой IP-адрес не видит никто, включая участников комнаты; сервер-посредник не используется", "所有流量都经过 Tor 网络：包括房间里的人在内，没有人能看到你的 IP 地址；不使用中转服务器"],
    "Konuşulmasa da veri akar: saatte yaklaşık 200 MB; odayı kuranda, katılan her kişi için bu kadar. Mobil veride kotana dikkat et": ["Data flows even when nobody talks: about 200 MB per hour, and that much per participant for whoever opens the room. Watch your data plan on mobile data", "Daten fließen auch, wenn niemand spricht: etwa 200 MB pro Stunde, beim Ersteller des Raums so viel je Teilnehmer. Achte bei mobilen Daten auf dein Volumen", "Данные идут, даже когда все молчат: около 200 МБ в час, а у создателя комнаты — столько на каждого участника. На мобильном интернете следи за трафиком", "即使没人说话也会消耗流量：每小时约 200 MB，创建房间的人按每位参与者计算。使用移动数据时请注意流量"],
    "Oda, ad ve paroladan türetilen gizli bir .onion adresidir; adres bilinmeden bulunamaz": [
      "The room is a hidden .onion address derived from its name and password; it can't be found without them",
      "Der Raum ist eine versteckte .onion-Adresse, abgeleitet aus Name und Passwort; ohne sie ist er nicht auffindbar",
      "Комната — скрытый .onion-адрес, полученный из названия и пароля; без них её не найти", "房间是由名称和密码派生出的隐藏 .onion 地址；不知道地址就无法找到"],

    // Kurulum: oda ve bağlantı kodu
    "Buluşma Noktası": ["Meeting Point", "Treffpunkt", "Место встречи", "集合点"],
    "herkes eşit": ["everyone is equal", "alle gleichberechtigt", "все равны", "人人平等"],
    "Oda Kur": ["Create Room", "Raum erstellen", "Создать комнату", "创建房间"],
    "kuran kişi yönetir": ["the creator is in charge", "der Ersteller leitet", "создатель управляет", "由创建者管理"],
    "Aynı adı ve parolayı yazan herkes burada buluşur. Kuran biri yoktur: kim ne zaman isterse girer, çıkar.": ["Everyone who enters the same name and password meets here. Nobody owns it: come and go whenever you like.", "Wer denselben Namen und dasselbe Passwort eingibt, trifft sich hier. Er gehört niemandem: Jeder kommt und geht, wann er will.", "Здесь встречаются все, кто ввёл одинаковые название и пароль. Хозяина нет: каждый приходит и уходит, когда хочет.", "输入相同名称和密码的人会在这里相遇。没有创建者：任何人都可以随时进出。"],
    "Bir kişi odayı kurar, diğerleri aynı ad ve parolayla katılır. Kuran kişi odadakileri susturabilir, çıkarabilir ve odayı kilitleyebilir; o çıkınca oda kapanır.": ["One person creates the room, the others join with the same name and password. The creator can mute or remove people and lock the room; it closes when they leave.", "Eine Person erstellt den Raum, die anderen treten mit demselben Namen und Passwort bei. Sie kann andere stummschalten oder entfernen und den Raum sperren; geht sie, schließt er sich.", "Один человек создаёт комнату, остальные входят с тем же названием и паролем. Создатель может выключать участникам звук, удалять их и запирать комнату; когда он выходит, она закрывается.", "由一个人创建房间，其他人用相同的名称和密码加入。创建者可以将成员静音或移出，也可以锁定房间；创建者离开后房间关闭。"],
    "Buluşma noktasının adı": ["Name of the meeting point", "Name des Treffpunkts", "Название места встречи", "集合点名称"],
    "Parola": ["Password", "Passwort", "Пароль", "密码"],
    "Buluşma noktasına gir": ["Go to the meeting point", "Zum Treffpunkt", "К месту встречи", "进入集合点"],
    "Herkes aynısını yazar": ["Everyone enters the same one", "Alle geben dasselbe ein", "Все вводят один и тот же", "所有人输入相同的密码"],
    "Tahmin edilemez ad ve parola üret": ["Generate an unguessable name and password", "Unerratbaren Namen und Passwort erzeugen", "Создать неугадываемые название и пароль", "生成无法猜测的名称和密码"],
    "Davet metnini kopyala (ad + parola)": ["Copy invite text (name + password)", "Einladungstext kopieren (Name + Passwort)", "Скопировать приглашение (название + пароль)", "复制邀请文字（名称 + 密码）"],
    "Önce bir ad yaz (ya da zarla rastgele üret).": ["Enter a name first (or roll the dice for a random one).", "Gib zuerst einen Namen ein (oder würfle einen zufälligen).", "Сначала введи название (или создай случайное кубиком).", "请先输入名称（或点骰子随机生成）。"],
    "Oda kuruluyor": ["Creating the room", "Raum wird erstellt", "Комната создаётся", "正在创建房间"],
    "Bağlanılıyor": ["Connecting", "Verbinde", "Подключение", "正在连接"],
    "Parola boş: adı bilen herkes katılabilir.": ["No password: anyone who knows the name can join.", "Kein Passwort: Jeder, der den Namen kennt, kann beitreten.", "Пароль пуст: войти может любой, кто знает название.", "密码为空：知道名称的人都能加入。"],
    "Görüşme türü": ["Call type", "Anrufart", "Тип звонка", "通话类型"],
    "Oda": ["Room", "Raum", "Комната", "房间"],
    "Bağlantı kodu": ["Connection code", "Verbindungscode", "Код подключения", "连接码"],
    "bire bir": ["one-to-one", "zu zweit", "один на один", "一对一"],
    "Adın": ["Your name", "Dein Name", "Твоё имя", "你的名字"],
    "Odadakiler seni bu adla görür": ["Others in the room see you by this name", "So sehen dich die anderen im Raum", "Под этим именем тебя видят в комнате", "房间里的人会看到这个名字"],
    "Oda adı": ["Room name", "Raumname", "Название комнаты", "房间名"],
    "ör. valheim-ekibi": ["e.g. valheim-crew", "z. B. valheim-crew", "напр. valheim-team", "例如：valheim-小队"],
    "Oda parolası": ["Room password", "Raumpasswort", "Пароль комнаты", "房间密码"],
    "Parolayı göster": ["Show password", "Passwort anzeigen", "Показать пароль", "显示密码"],
    "Parolayı gizle": ["Hide password", "Passwort verbergen", "Скрыть пароль", "隐藏密码"],
    "Odayı kur": ["Create room", "Raum erstellen", "Создать комнату", "创建房间"],
    "Odaya katıl": ["Join room", "Raum beitreten", "Войти в комнату", "加入房间"],
    "Davet metnini kopyala (oda adı + parola)": ["Copy invite text (room name + password)", "Einladungstext kopieren (Raumname + Passwort)", "Скопировать приглашение (название + пароль)", "复制邀请文字（房间名 + 密码）"],
    "Davet metnini kopyala": ["Copy invite text", "Einladungstext kopieren", "Скопировать приглашение", "复制邀请文字"],
    "Bağlantı kodun": ["Your connection code", "Dein Verbindungscode", "Твой код подключения", "你的连接码"],
    "Kodu kopyala": ["Copy code", "Code kopieren", "Скопировать код", "复制连接码"],
    "İnternet adresin bulunuyor…": ["Finding your internet address…", "Deine Internetadresse wird ermittelt…", "Определяем твой интернет-адрес…", "正在查找你的公网地址…"],
    "Arkadaşının kodu": ["Your friend's code", "Code deines Freundes", "Код друга", "朋友的连接码"],
    "Ortak parola": ["Shared password", "Gemeinsames Passwort", "Общий пароль", "共同密码"],
    "İkiniz de aynısını yazın": ["You both enter the same one", "Ihr beide gebt dasselbe ein", "Введите оба один и тот же", "双方输入相同的密码"],
    "Bağlan": ["Connect", "Verbinden", "Подключиться", "连接"],
    "Kod girmeden gelen bağlantıyı bekle": ["Wait for an incoming connection without a code", "Ohne Code auf eingehende Verbindung warten", "Ждать входящее подключение без кода", "不输入连接码，等待对方连接"],
    "Kod kopyalandı — arkadaşına gönder.": ["Code copied — send it to your friend.", "Code kopiert — schick ihn deinem Freund.", "Код скопирован — отправь его другу.", "连接码已复制，发给你的朋友吧。"],
    "bulunamadı": ["not found", "nicht gefunden", "не найден", "未找到"],
    "Ağın uygun — doğrudan bağlantı büyük ihtimalle kurulur.": [
      "Your network looks good — a direct connection will most likely work.",
      "Dein Netzwerk ist gut geeignet — eine direkte Verbindung klappt sehr wahrscheinlich.",
      "Сеть подходит — прямое соединение, скорее всего, установится.", "你的网络条件良好，很可能可以直接连接。"],
    "Ağın zorlu (simetrik NAT). Arkadaşının ağı uygunsa yine çalışabilir.": [
      "Your network is difficult (symmetric NAT). It may still work if your friend's network is suitable.",
      "Dein Netzwerk ist schwierig (symmetrisches NAT). Ist das Netzwerk deines Freundes geeignet, kann es trotzdem klappen.",
      "Сложная сеть (симметричный NAT). Может сработать, если у друга подходящая сеть.", "你的网络条件较差（对称型 NAT）。如果朋友的网络合适，仍有可能连接成功。"],
    "Ağ türü belirlenemedi.": ["Couldn't determine the network type.", "Netzwerktyp konnte nicht ermittelt werden.", "Не удалось определить тип сети.", "无法确定网络类型。"],
    "İnternet adresi bulunamadı. Aynı ağdaysanız yerel IP ile bağlanın.": [
      "Couldn't find your internet address. If you're on the same network, connect using the local IP.",
      "Internetadresse nicht gefunden. Seid ihr im selben Netzwerk, verbindet euch über die lokale IP.",
      "Интернет-адрес не найден. Если вы в одной сети, подключайтесь по локальному IP.", "找不到公网地址。如果你们在同一网络中，请使用本地 IP 连接。"],
    "Arkadaşının bağlantı kodunu yapıştır.": ["Paste your friend's connection code.", "Füge den Verbindungscode deines Freundes ein.", "Вставь код подключения друга.", "请粘贴朋友的连接码。"],
    "Bu senin kendi kodun; arkadaşınınkini gir.": ["That's your own code; enter your friend's.", "Das ist dein eigener Code; gib den deines Freundes ein.", "Это твой собственный код; введи код друга.", "这是你自己的连接码；请输入朋友的。"],
    "Panoya kopyalanamadı.": ["Couldn't copy to the clipboard.", "Konnte nicht in die Zwischenablage kopiert werden.", "Не удалось скопировать в буфер обмена.", "无法复制到剪贴板。"],
    "Davet kopyalandı — arkadaşlarına gönder.": ["Invite copied — send it to your friends.", "Einladung kopiert — schick sie deinen Freunden.", "Приглашение скопировано — отправь его друзьям.", "邀请已复制，发给你的朋友吧。"],
    "Varsayılan": ["Default", "Standard", "По умолчанию", "默认"],
    "Varsayılan ({0})": ["Default ({0})", "Standard ({0})", "По умолчанию ({0})", "默认（{0}）"],
    "Ses cihazları okunamadı: {0}": ["Couldn't read audio devices: {0}", "Audiogeräte konnten nicht gelesen werden: {0}", "Не удалось получить список аудиоустройств: {0}", "无法读取音频设备：{0}"],

    // Davet metinleri (arkadaşlara gönderilir)
    "Ghost of 50cr4735 odama gel!\nOda adı: {0}\nParola: {1}\n(Ghost of 50cr4735 uygulamasını aç → \"Normal\" → \"Oda Kur\" → bu oda adını ve parolayı yaz → \"Odaya katıl\")": ["Join my Ghost of 50cr4735 room!\nRoom name: {0}\nPassword: {1}\n(Open Ghost of 50cr4735 → \"Normal\" → \"Create Room\" → enter this room name and password → \"Join room\")", "Komm in meinen Ghost of 50cr4735-Raum!\nRaumname: {0}\nPasswort: {1}\n(Öffne Ghost of 50cr4735 → „Normal“ → „Raum erstellen“ → diesen Raumnamen und das Passwort eingeben → „Raum beitreten“)", "Заходи в мою комнату Ghost of 50cr4735!\nКомната: {0}\nПароль: {1}\n(Открой Ghost of 50cr4735 → «Обычный» → «Создать комнату» → введи это название и пароль → «Войти в комнату»)", "来我的 Ghost of 50cr4735 房间吧！\n房间名：{0}\n密码：{1}\n（打开 Ghost of 50cr4735 → “普通” → “创建房间” → 输入这个房间名和密码 → “加入房间”）"],
    "Ghost of 50cr4735'te buluşalım!\nBuluşma noktası: {0}\nParola: {1}\n(Ghost of 50cr4735 uygulamasını aç → \"Normal\" → \"Buluşma Noktası\" → bu adı ve parolayı yaz → \"Buluşma noktasına gir\")": ["Let's meet on Ghost of 50cr4735!\nMeeting point: {0}\nPassword: {1}\n(Open Ghost of 50cr4735 → \"Normal\" → \"Meeting Point\" → enter this name and password → \"Go to the meeting point\")", "Treffen wir uns in Ghost of 50cr4735!\nTreffpunkt: {0}\nPasswort: {1}\n(Öffne Ghost of 50cr4735 → „Normal“ → „Treffpunkt“ → diesen Namen und das Passwort eingeben → „Zum Treffpunkt“)", "Встретимся в Ghost of 50cr4735!\nМесто встречи: {0}\nПароль: {1}\n(Открой Ghost of 50cr4735 → «Обычный» → «Место встречи» → введи это название и пароль → «К месту встречи»)", "在 Ghost of 50cr4735 里碰头吧！\n集合点：{0}\n密码：{1}\n（打开 Ghost of 50cr4735 → “普通” → “集合点” → 输入这个名称和密码 → “进入集合点”）"],
    "Ghost of 50cr4735 — Ghost odama gel!\nOda adı: {0}\nParola: {1}\n(Uygulamayı aç → \"Ghost\" modunu seç → bu oda adını ve parolayı yaz → \"Odaya katıl\". Bağlantı Tor üzerinden olur, ilk seferde 10–60 sn sürebilir.)\nBu mesajı güvenli bir yoldan gönder ve okuduktan sonra sil.": [
      "Ghost of 50cr4735 — join my Ghost room!\nRoom name: {0}\nPassword: {1}\n(Open the app → choose \"Ghost\" mode → enter this room name and password → \"Join room\". The connection goes through Tor; the first time it can take 10–60 s.)\nSend this message over a secure channel and delete it after reading.",
      "Ghost of 50cr4735 — komm in meinen Ghost-Raum!\nRaumname: {0}\nPasswort: {1}\n(Öffne die App → den Modus „Ghost“ wählen → diesen Raumnamen und das Passwort eingeben → „Raum beitreten“. Die Verbindung läuft über Tor und kann beim ersten Mal 10–60 s dauern.)\nSchick diese Nachricht über einen sicheren Weg und lösche sie nach dem Lesen.",
      "Ghost of 50cr4735 — заходи в мою Ghost-комнату!\nКомната: {0}\nПароль: {1}\n(Открой приложение → выбери режим «Ghost» → введи это название и пароль → «Войти в комнату». Соединение идёт через Tor, в первый раз это может занять 10–60 с.)\nОтправь это сообщение по защищённому каналу и удали после прочтения.", "Ghost of 50cr4735 — 来我的 Ghost 房间吧！\n房间名：{0}\n密码：{1}\n（打开应用 → 选择“Ghost”模式 → 输入这个房间名和密码 → “加入房间”。连接经过 Tor，首次可能需要 10–60 秒。）\n请通过安全的渠道发送这条消息，并在阅读后删除。"],

    // Ses efekti ve ayarlar
    "Ses efekti": ["Voice effect", "Stimmeffekt", "Эффект голоса", "变声效果"],
    "Ses efekti: {0}": ["Voice effect: {0}", "Stimmeffekt: {0}", "Эффект голоса: {0}", "变声效果：{0}"],
    "Vazgeç": ["Cancel", "Abbrechen", "Отмена", "取消"],
    "Perde": ["Pitch", "Tonhöhe", "Высота", "音高"],
    "Tını": ["Timbre", "Klangfarbe", "Тембр", "音色"],
    "Sesimi dene": ["Test my voice", "Stimme testen", "Проверить голос", "试听我的声音"],
    "Denemeyi bitir": ["Stop test", "Test beenden", "Закончить проверку", "结束试听"],
    "Konuş: kendi sesini efektle birlikte duyacaksın (kulaklık tak).": ["Speak: you'll hear your own voice with the effect (wear headphones).", "Sprich: Du hörst deine eigene Stimme mit dem Effekt (setz Kopfhörer auf).", "Говори: ты услышишь свой голос с эффектом (надень наушники).", "请说话：你会听到带效果的自己的声音（请戴耳机）。"],
    "Ses ayarları": ["Audio settings", "Audioeinstellungen", "Настройки звука", "音频设置"],
    "Mikrofon": ["Microphone", "Mikrofon", "Микрофон", "麦克风"],
    "Hoparlör / kulaklık": ["Speakers / headphones", "Lautsprecher / Kopfhörer", "Динамики / наушники", "扬声器 / 耳机"],
    "Ses kalitesi": ["Audio quality", "Audioqualität", "Качество звука", "音质"],
    "Ekonomik": ["Economy", "Sparsam", "Эконом", "省流"],
    "İyi": ["Good", "Gut", "Хорошее", "良好"],
    "Çok iyi": ["Very good", "Sehr gut", "Очень хорошее", "很好"],
    "Stüdyo": ["Studio", "Studio", "Студийное", "录音室"],
    "Gürültü bastırma": ["Noise suppression", "Rauschunterdrückung", "Шумоподавление", "降噪"],
    "Fan, klavye, trafik sesini temizler": ["Removes fan, keyboard and traffic noise", "Entfernt Lüfter-, Tastatur- und Verkehrsgeräusche", "Убирает шум вентилятора, клавиатуры и улицы", "去除风扇、键盘和车流噪音"],
    "Otomatik ses yükseltme": ["Automatic gain", "Automatische Verstärkung", "Автоусиление", "自动增益"],
    "Kısık mikrofonu normal seviyeye çıkarır": ["Brings a quiet mic up to a normal level", "Hebt ein leises Mikrofon auf normale Lautstärke", "Поднимает тихий микрофон до нормального уровня", "把较轻的麦克风音量提升到正常水平"],
    "Efektler sese ~35 ms gecikme ekler. Görüşme sırasında da değiştirebilirsin.": ["Effects add ~35 ms of delay to your voice. You can change them during a call too.", "Effekte verzögern die Stimme um ~35 ms. Du kannst sie auch während eines Anrufs wechseln.", "Эффекты добавляют к голосу ~35 мс задержки. Менять их можно и во время звонка.", "变声效果会使声音增加约 35 毫秒延迟。通话中也可以更改。"],
    "Yankı engelleme": ["Echo cancellation", "Echounterdrückung", "Эхоподавление", "回声消除"],
    "Hoparlörle konuşurken karşı taraf kendini duymaz": ["Others don't hear themselves when you use speakers", "Andere hören sich nicht selbst, wenn du Lautsprecher nutzt", "Собеседники не слышат себя, когда ты говоришь через динамики", "使用扬声器时，对方不会听到自己的声音"],
    "En temiz ses kulaklıkla olur; hoparlörde yankı engelleme devreye girer.": ["Headphones sound cleanest; with speakers, echo cancellation kicks in.", "Mit Kopfhörern klingt es am saubersten; bei Lautsprechern greift die Echounterdrückung.", "Чище всего звук в наушниках; с динамиками включается эхоподавление.", "戴耳机时声音最清晰；使用扬声器时会启用回声消除。"],
    // AI sesleri
    "AI sesleri": ["AI voices", "KI-Stimmen", "ИИ-голоса", "AI 声音"],
    "+ Model ekle": ["+ Add model", "+ Modell hinzufügen", "+ Добавить модель", "+ 添加模型"],
    "Resmî ve ücretsiz Beatrice 2 modeli. Koşulları gereği uygulamayla gelmez: resmî sayfada koşulları onaylayıp indir, sonra inen .zip dosyasını seç.": ["The official, free Beatrice 2 model. Its terms don't allow shipping it with the app: accept the terms on the official page, download it, then choose the downloaded .zip file.", "Das offizielle, kostenlose Beatrice-2-Modell. Laut Bedingungen darf es nicht mit der App ausgeliefert werden: Stimme auf der offiziellen Seite den Bedingungen zu, lade es herunter und wähle dann die .zip-Datei aus.", "Официальная бесплатная модель Beatrice 2. По условиям её нельзя поставлять с приложением: прими условия на официальной странице, скачай модель и выбери загруженный .zip-файл.", "官方免费的 Beatrice 2 模型。按其条款不能随应用附带：请在官方页面接受条款并下载，然后选择下载的 .zip 文件。"],
    "1. Resmî sayfayı aç": ["1. Open official page", "1. Offizielle Seite öffnen", "1. Открыть официальную страницу", "1. 打开官方页面"],
    "2. İndirdiğim dosyayı seç": ["2. Choose downloaded file", "2. Heruntergeladene Datei wählen", "2. Выбрать загруженный файл", "2. 选择已下载的文件"],
    "Modeli sil": ["Delete model", "Modell löschen", "Удалить модель", "删除模型"],
    "Silmek için yeniden bas": ["Press again to delete", "Zum Löschen erneut drücken", "Нажми ещё раз, чтобы удалить", "再按一次以删除"],
    "Model indir": ["Download model", "Modell herunterladen", "Скачать модель", "下载模型"],
    "Seçili ses artık yok; kendi sesin kullanılacak.": ["The selected voice is no longer available; your own voice will be used.", "Die ausgewählte Stimme ist nicht mehr verfügbar; deine eigene Stimme wird verwendet.", "Выбранный голос больше недоступен; будет использоваться твой собственный голос.", "所选声音已不可用；将使用你自己的声音。"],
    "Ses yükleniyor… Bu sırada karşı taraf seni duymaz.": ["Loading the voice… Others can't hear you until it's ready.", "Stimme wird geladen… So lange hört dich niemand.", "Голос загружается… Пока тебя не слышно.", "正在加载声音… 在此期间对方听不到你。"],
    "Bu ses açılamadı. Karşı taraf seni duymuyor; başka bir ses seç.": ["This voice couldn't be opened. Others can't hear you; choose another voice.", "Diese Stimme konnte nicht geöffnet werden. Niemand hört dich; wähle eine andere Stimme.", "Не удалось открыть этот голос. Тебя не слышно; выбери другой голос.", "无法打开此声音。对方听不到你；请选择其他声音。"],
    "Cihazın bu sese yetişemiyor; sesin kesilebilir.": ["Your device can't keep up with this voice; your audio may cut out.", "Dein Gerät ist für diese Stimme zu langsam; dein Ton kann aussetzen.", "Устройство не справляется с этим голосом; звук может прерываться.", "你的设备跟不上这个声音；你的语音可能会断断续续。"],
    "Model eklendi ve seçildi.": ["Model added and selected.", "Modell hinzugefügt und ausgewählt.", "Модель добавлена и выбрана.", "模型已添加并选中。"],
    "Önce başka bir ses seç ya da görüşmeyi bitir.": ["Choose another voice first, or end the call.", "Wähle zuerst eine andere Stimme oder beende das Gespräch.", "Сначала выбери другой голос или заверши звонок.", "请先选择其他声音，或结束通话。"],
    "Model silindi; kendi sesin seçildi.": ["Model deleted; your own voice is selected.", "Modell gelöscht; deine eigene Stimme ist ausgewählt.", "Модель удалена; выбран твой собственный голос.", "模型已删除；已切换为你自己的声音。"],
    "Sayfa açılamadı": ["Couldn't open the page", "Seite konnte nicht geöffnet werden", "Не удалось открыть страницу", "无法打开页面"],
    "Bu dosya bir Beatrice 2 ya da RVC modeli değil": ["This file isn't a Beatrice 2 or RVC model", "Diese Datei ist kein Beatrice-2- oder RVC-Modell", "Этот файл не является моделью Beatrice 2 или RVC", "此文件不是 Beatrice 2 或 RVC 模型"],
    "Bu model Beatrice 2'nin desteklenmeyen bir sürümüyle yapılmış (2.0.0-rc modelleri kullanılabilir)": ["This model was made with an unsupported version of Beatrice 2 (2.0.0-rc models work)", "Dieses Modell wurde mit einer nicht unterstützten Version von Beatrice 2 erstellt (2.0.0-rc-Modelle funktionieren)", "Модель создана в неподдерживаемой версии Beatrice 2 (подходят модели 2.0.0-rc)", "此模型由不受支持的 Beatrice 2 版本制作（可使用 2.0.0-rc 模型）"],
    "Model dosyaları bozuk ya da desteklenmeyen bir sürümden": ["The model files are corrupt or from an unsupported version", "Die Modelldateien sind beschädigt oder stammen aus einer nicht unterstützten Version", "Файлы модели повреждены или созданы в неподдерживаемой версии", "模型文件已损坏或来自不受支持的版本"],
    "Model eksik: {0} yok": ["Incomplete model: {0} is missing", "Unvollständiges Modell: {0} fehlt", "Неполная модель: нет {0}", "模型不完整：缺少 {0}"],
    "Dosya açılamadı": ["Couldn't open the file", "Datei konnte nicht geöffnet werden", "Не удалось открыть файл", "无法打开文件"],
    "Model kaydedilemedi: {0}": ["Couldn't save the model: {0}", "Modell konnte nicht gespeichert werden: {0}", "Не удалось сохранить модель: {0}", "无法保存模型：{0}"],
    "Model kaydedilemedi": ["Couldn't save the model", "Modell konnte nicht gespeichert werden", "Не удалось сохранить модель", "无法保存模型"],
    "Model silinemedi: {0}": ["Couldn't delete the model: {0}", "Modell konnte nicht gelöscht werden: {0}", "Не удалось удалить модель: {0}", "无法删除模型：{0}"],
    "Model bulunamadı": ["Model not found", "Modell nicht gefunden", "Модель не найдена", "找不到模型"],
    "RVC sesleri ekran kartında çalışır ve sesine 150–300 ms gecikme ekler. Güçlü bir ekran kartı ister.": ["RVC voices run on the graphics card and add 150–300 ms of delay to your voice. They need a strong graphics card.", "RVC-Stimmen laufen auf der Grafikkarte und verzögern deine Stimme um 150–300 ms. Sie brauchen eine starke Grafikkarte.", "Голоса RVC работают на видеокарте и добавляют к голосу задержку 150–300 мс. Нужна мощная видеокарта.", "RVC 声音在显卡上运行，会使你的声音增加 150–300 毫秒延迟。需要性能较强的显卡。"],
    "RVC desteğini kur": ["Install RVC support", "RVC-Unterstützung installieren", "Установить поддержку RVC", "安装 RVC 支持"],
    "RVC desteğini kur ({0} MB)": ["Install RVC support ({0} MB)", "RVC-Unterstützung installieren ({0} MB)", "Установить поддержку RVC ({0} МБ)", "安装 RVC 支持（{0} MB）"],
    "Bu ses açılamadı ve karşı taraf seni duymuyor. Ekran kartının Vulkan sürücüsü eksik olabilir; başka bir ses seç.": ["This voice couldn't be opened and others can't hear you. Your graphics card's Vulkan driver may be missing; choose another voice.", "Diese Stimme konnte nicht geöffnet werden und niemand hört dich. Vielleicht fehlt der Vulkan-Treiber deiner Grafikkarte; wähle eine andere Stimme.", "Не удалось открыть этот голос, и тебя не слышно. Возможно, не установлен драйвер Vulkan для видеокарты; выбери другой голос.", "无法打开此声音，对方听不到你。可能缺少显卡的 Vulkan 驱动；请选择其他声音。"],
    "RVC desteğini kaldır": ["Remove RVC support", "RVC-Unterstützung entfernen", "Удалить поддержку RVC", "卸载 RVC 支持"],
    "İsteğe bağlıdır ve uygulamayla gelmez: ek dosyalar bir kez indirilir, bütün RVC sesleri bunları kullanır.": ["Optional and not included in the app: the extra files are downloaded once and shared by all RVC voices.", "Optional und nicht in der App enthalten: Die zusätzlichen Dateien werden einmal heruntergeladen und von allen RVC-Stimmen genutzt.", "Необязательно и не входит в приложение: дополнительные файлы скачиваются один раз и используются всеми голосами RVC.", "可选组件，不随应用附带：附加文件只需下载一次，所有 RVC 声音共用。"],
    "Hazır modeller AI LAB Türkiye'nin Hugging Face sayfasında: bir RVC v2 modelinin .zip dosyasını indir, sonra burada seç. Modelleri topluluk hazırlar; gerçek birinin sesini izinsiz kullanma.": ["Ready-made models are on AI LAB Türkiye's Hugging Face page: download the .zip of an RVC v2 model, then choose it here. The community makes these models; don't use a real person's voice without permission.", "Fertige Modelle gibt es auf der Hugging-Face-Seite von AI LAB Türkiye: Lade die .zip eines RVC-v2-Modells herunter und wähle sie dann hier aus. Die Modelle stammen aus der Community; verwende keine echte Stimme ohne Erlaubnis.", "Готовые модели есть на странице AI LAB Türkiye на Hugging Face: скачай .zip модели RVC v2, затем выбери его здесь. Модели создаёт сообщество; не используй голос реального человека без разрешения.", "现成的模型在 AI LAB Türkiye 的 Hugging Face 页面上：下载某个 RVC v2 模型的 .zip 文件，然后在这里选择。模型由社区制作；未经许可请勿使用真人的声音。"],
    "1. Model sayfasını aç": ["1. Open model page", "1. Modellseite öffnen", "1. Открыть страницу моделей", "1. 打开模型页面"],
    "Sesin inceliği": ["Voice pitch", "Stimmhöhe", "Высота голоса", "声音高低"],
    "Bu modelin iyi çalıştığı aralık: {0}–{1} Hz. Ses doğal gelmiyorsa sürgüyü biraz oynat.": ["This model works well between {0} and {1} Hz. If the voice sounds unnatural, move the slider a little.", "Dieses Modell funktioniert gut zwischen {0} und {1} Hz. Klingt die Stimme unnatürlich, verschiebe den Regler etwas.", "Эта модель хорошо работает в диапазоне {0}–{1} Гц. Если голос звучит неестественно, немного сдвинь ползунок.", "此模型适合的范围：{0}–{1} Hz。如果声音不自然，请稍微移动滑块。"],
    "Bu modelin hangi perdeleri öğrendiği dosyasından anlaşılamadı. Ses boğuk ya da pürüzlü çıkıyorsa sürgüyü oynat.": ["The file doesn't show which pitches this model has learned. If the voice sounds muffled or rough, move the slider.", "Aus der Datei geht nicht hervor, welche Tonhöhen dieses Modell gelernt hat. Klingt die Stimme dumpf oder rau, verschiebe den Regler.", "По файлу не удалось определить, какие высоты тона выучила эта модель. Если голос глухой или хриплый, сдвинь ползунок.", "从文件中无法得知此模型学过哪些音高。如果声音发闷或粗糙，请移动滑块。"],
    "Kuruluyor…": ["Installing…", "Wird installiert…", "Установка…", "正在安装…"],
    "RVC desteği kuruldu.": ["RVC support installed.", "RVC-Unterstützung installiert.", "Поддержка RVC установлена.", "RVC 支持已安装。"],
    "RVC desteği kaldırıldı.": ["RVC support removed.", "RVC-Unterstützung entfernt.", "Поддержка RVC удалена.", "RVC 支持已卸载。"],
    "RVC desteği kaldırılamadı": ["Couldn't remove RVC support", "RVC-Unterstützung konnte nicht entfernt werden", "Не удалось удалить поддержку RVC", "无法卸载 RVC 支持"],
    "Bu ses için önce RVC desteğini kur. Karşı taraf seni duymuyor.": ["Install RVC support first to use this voice. Others can't hear you.", "Installiere zuerst die RVC-Unterstützung für diese Stimme. Niemand hört dich.", "Для этого голоса сначала установи поддержку RVC. Тебя не слышно.", "使用此声音前请先安装 RVC 支持。对方听不到你。"],
    "Bu ses açılamadı ve karşı taraf seni duymuyor. Ekran kartın desteklenmiyor olabilir; başka bir ses seç.": ["This voice couldn't be opened and others can't hear you. Your graphics card may not be supported; choose another voice.", "Diese Stimme konnte nicht geöffnet werden und niemand hört dich. Deine Grafikkarte wird vielleicht nicht unterstützt; wähle eine andere Stimme.", "Не удалось открыть этот голос, и тебя не слышно. Возможно, видеокарта не поддерживается; выбери другой голос.", "无法打开此声音，对方听不到你。你的显卡可能不受支持；请选择其他声音。"],
    "Ekran kartın bu sese yetişemiyor; sesin kesilebilir.": ["Your graphics card can't keep up with this voice; your audio may cut out.", "Deine Grafikkarte ist für diese Stimme zu langsam; dein Ton kann aussetzen.", "Видеокарта не справляется с этим голосом; звук может прерываться.", "你的显卡跟不上这个声音；你的语音可能会断断续续。"],
    "RVC desteği indirilemedi. İnternetini denetleyip yeniden dene.": ["Couldn't download RVC support. Check your internet connection and try again.", "RVC-Unterstützung konnte nicht heruntergeladen werden. Prüfe deine Internetverbindung und versuche es erneut.", "Не удалось скачать поддержку RVC. Проверь интернет и попробуй ещё раз.", "无法下载 RVC 支持。请检查网络后重试。"],
    "Dosya bozuk ya da tanınmayan bir biçimde": ["The file is corrupt or in an unknown format", "Die Datei ist beschädigt oder hat ein unbekanntes Format", "Файл повреждён или имеет неизвестный формат", "文件已损坏或格式无法识别"],
    "Bu dosyada ses modeli dışında kod var; güvenlik için açılmadı": ["This file contains code besides the voice model; it wasn't opened for your safety", "Diese Datei enthält neben dem Stimmmodell auch Code; zur Sicherheit wurde sie nicht geöffnet", "В этом файле, кроме модели голоса, есть код; для безопасности он не был открыт", "此文件除声音模型外还含有代码；为安全起见未打开"],
    "Bu bir RVC modeli (.pth) değil": ["This isn't an RVC model (.pth)", "Das ist kein RVC-Modell (.pth)", "Это не модель RVC (.pth)", "这不是 RVC 模型（.pth）"],
    "Bu dosyada RVC ses modeli bulunamadı": ["No RVC voice model was found in this file", "In dieser Datei wurde kein RVC-Stimmmodell gefunden", "В этом файле не найдена модель голоса RVC", "在此文件中找不到 RVC 声音模型"],
    "Bu bir RVC v1 modeli; yalnızca RVC v2 modelleri çalışır": ["This is an RVC v1 model; only RVC v2 models work", "Das ist ein RVC-v1-Modell; nur RVC-v2-Modelle funktionieren", "Это модель RVC v1; работают только модели RVC v2", "这是 RVC v1 模型；仅支持 RVC v2 模型"],
    "Bu model perde bilgisi olmadan eğitilmiş; yalnızca perdeli (f0) RVC modelleri çalışır": ["This model was trained without pitch; only RVC models with pitch (f0) work", "Dieses Modell wurde ohne Tonhöhe trainiert; nur RVC-Modelle mit Tonhöhe (f0) funktionieren", "Эта модель обучена без высоты тона; работают только модели RVC с высотой тона (f0)", "此模型训练时未使用音高信息；仅支持带音高（f0）的 RVC 模型"],
    "Bu RVC modelinin yapısı desteklenmiyor": ["This RVC model's structure isn't supported", "Der Aufbau dieses RVC-Modells wird nicht unterstützt", "Структура этой модели RVC не поддерживается", "不支持此 RVC 模型的结构"],
    "Modelin içinde geçersiz sayılar var; dosya bozuk": ["The model contains invalid numbers; the file is corrupt", "Das Modell enthält ungültige Zahlen; die Datei ist beschädigt", "Модель содержит недопустимые числа; файл повреждён", "模型中含有无效数值；文件已损坏"],
    "Dosya kaydedilemedi: {0}": ["Couldn't save the file: {0}", "Datei konnte nicht gespeichert werden: {0}", "Не удалось сохранить файл: {0}", "无法保存文件：{0}"],
    // Efekt adları (arka uçtan)
    "Orijinal": ["Original", "Original", "Оригинал", "原声"],
    "Kadın": ["Woman", "Frau", "Женщина", "女声"],
    "Erkek": ["Man", "Mann", "Мужчина", "男声"],
    "Sincap": ["Chipmunk", "Streifen\u00ADhörnchen", "Бурундук", "花栗鼠"],
    "Dev": ["Giant", "Riese", "Великан", "巨人"],
    "İblis": ["Demon", "Dämon", "Демон", "恶魔"],
    "Cyborg": ["Cyborg", "Cyborg", "Киборг", "赛博格"],
    "Robot": ["Robot", "Roboter", "Робот", "机器人"],
    "Uzaylı": ["Alien", "Alien", "Пришелец", "外星人"],
    "Hayalet": ["Phantom", "Geist", "Призрак", "幽灵"],
    "Telsiz": ["Walkie-talkie", "Funkgerät", "Рация", "对讲机"],
    "Mağara": ["Cave", "Höhle", "Пещера", "洞穴"],
    "Özel": ["Custom", "Eigener", "Свой", "自定义"],

    // Görüşme ekranı
    "“{0}” odasını kurdun.": ["You created the room “{0}”.", "Du hast den Raum „{0}“ erstellt.", "Комната «{0}» создана.", "你创建了房间“{0}”。"],
    "“{0}” buluşma noktasındasın.": ["You're at the meeting point “{0}”.", "Du bist am Treffpunkt „{0}“.", "Ты в месте встречи «{0}».", "你在集合点“{0}”。"],
    "Bekleniyor": ["Waiting", "Warten", "Ожидание", "等待中"],
    "odayı kuran": ["room creator", "Ersteller", "создатель", "创建者"],
    "susturuldu": ["muted", "stumm", "без звука", "已静音"],
    "Susturuldun": ["You're muted", "Stummgeschaltet", "Твой звук выключен", "你已被静音"],
    "Odayı kuran kişi seni susturdu: sesin kimseye gitmiyor.": ["The room's creator muted you: nobody can hear you.", "Der Ersteller hat dich stummgeschaltet: Niemand hört dich.", "Создатель комнаты выключил твой звук: тебя никто не слышит.", "房间创建者已将你静音：没有人能听到你的声音。"],
    "{0} için seçenekler": ["Options for {0}", "Optionen für {0}", "Действия: {0}", "{0} 的选项"],
    "Herkes için sustur": ["Mute for everyone", "Für alle stumm", "Выключить звук", "对所有人静音"],
    "Sesini geri ver": ["Unmute", "Ton wieder an", "Вернуть звук", "恢复声音"],
    "Odadan çıkar": ["Remove", "Entfernen", "Удалить", "移出房间"],
    "{0} odadan çıkarılsın mı?": ["Remove {0} from the room?", "{0} aus dem Raum entfernen?", "Удалить {0} из комнаты?", "将 {0} 移出房间？"],
    "Görüşmesi hemen biter. Parolayı bildiği için oda kilitli değilse yeniden katılabilir.": ["Their call ends right away. They know the password, so they can join again unless the room is locked.", "Das Gespräch endet für diese Person sofort. Sie kennt das Passwort und kann wieder beitreten, solange der Raum nicht gesperrt ist.", "Разговор для этого участника сразу закончится. Он знает пароль и сможет войти снова, если комната не заперта.", "对方的通话会立即结束。对方知道密码，只要房间没有锁定，就能重新加入。"],
    "Odayı da kilitle": ["Lock the room too", "Raum auch sperren", "Заодно запереть комнату", "同时锁定房间"],
    "Kilidi açana dek yeni kimse giremez": ["Nobody new can join until you unlock it", "Niemand Neues kommt herein, bis du ihn entsperrst", "Никто новый не войдёт, пока ты не отопрёшь её", "在你解锁之前，新的人无法进入"],
    "Odayı kilitle": ["Lock room", "Raum sperren", "Запереть комнату", "锁定房间"],
    "Kilidi aç": ["Unlock room", "Raum entsperren", "Отпереть комнату", "解锁房间"],
    "Odayı kuran kişi seni odadan çıkardı.": ["The room's creator removed you from the room.", "Der Ersteller hat dich aus dem Raum entfernt.", "Создатель удалил тебя из комнаты.", "房间创建者已将你移出房间。"],
    "Bu odayı başka biri de kurmuş, onunki açık kaldı. Girmek için \"Odaya katıl\"a bas.": ["Someone else created this room too, and theirs stayed open. Press \"Join room\" to enter.", "Jemand anderes hat diesen Raum auch erstellt, und seiner blieb offen. Drücke „Raum beitreten“, um hineinzugehen.", "Кто-то ещё создал эту же комнату, и открытой осталась его. Чтобы войти, нажми «Войти в комнату».", "还有人创建了这个房间，保留的是对方的房间。点击“加入房间”即可进入。"],
    "Görüşme ekranı": ["Call screen", "Anrufansicht", "Экран звонка", "通话界面"],
    "Görüşme": ["Call", "Anruf", "Звонок", "通话"],
    "Sohbet": ["Chat", "Chat", "Чат", "聊天"],
    "Odadakiler": ["People in the room", "Personen im Raum", "Участники комнаты", "房间成员"],
    "Odadaki kişi sayısı": ["Number of people in the room", "Anzahl der Personen im Raum", "Число участников в комнате", "房间人数"],
    "Arkadaşın": ["Your friend", "Dein Freund", "Твой друг", "你的朋友"],
    "Sen": ["You", "Du", "Ты", "你"],
    "{0} (sen)": ["{0} (you)", "{0} (du)", "{0} (ты)", "{0}（你）"],
    "Mikrofonun kapalı": ["Your mic is muted", "Dein Mikrofon ist stumm", "Микрофон выключен", "你的麦克风已静音"],
    "Bağlanıyor…": ["Connecting…", "Verbinde…", "Подключение…", "正在连接…"],
    "Bağlanıyor": ["Connecting", "Verbinde", "Подключение", "正在连接"],
    "Bağlı": ["Connected", "Verbunden", "Подключено", "已连接"],
    "Bağlantı koptu": ["Disconnected", "Getrennt", "Нет связи", "连接已断开"],
    "Bağlantı kuruldu.": ["Connected.", "Verbindung hergestellt.", "Соединение установлено.", "连接已建立。"],
    "Bağlantı koptu, bekleniyor…": ["Connection lost, waiting…", "Verbindung unterbrochen, warte…", "Связь потеряна, ожидание…", "连接已断开，等待中…"],
    "Gelen bağlantı bekleniyor…": ["Waiting for an incoming connection…", "Warte auf eingehende Verbindung…", "Ожидание входящего подключения…", "正在等待对方连接…"],
    "{0} ms": ["{0} ms", "{0} ms", "{0} мс", "{0} 毫秒"],
    "kayıp %{0}": ["loss {0}%", "Verlust {0} %", "потери {0}%", "丢包 {0}%"],
    "{0} üzerinden": ["via {0}", "über {0}", "через {0}", "经由 {0}"],
    "başka üye": ["another member", "ein anderes Mitglied", "другого участника", "其他成员"],
    "Güvenlik kodu: {0}": ["Safety code: {0}", "Sicherheitscode: {0}", "Код безопасности: {0}", "安全码：{0}"],
    "{0} — karşı tarafta da aynı olmalı": ["{0} — it must be the same on the other side", "{0} — muss auf der anderen Seite gleich sein", "{0} — у собеседника должен быть такой же", "{0}，对方看到的应当相同"],
    "{0} ses düzeyi: %{1}": ["{0} volume: {1}%", "Lautstärke von {0}: {1} %", "Громкость {0}: {1}%", "{0} 的音量：{1}%"],
    "Odada": ["In the room", "Im Raum", "В комнате", "在房间中"],
    "Odada · {0} kişi": ["In the room · {0} people", "Im Raum · {0} Personen", "В комнате · {0} чел.", "在房间中 · {0} 人"],
    "{0} kişi": ["{0} people", "{0} Personen", "{0} чел.", "{0} 人"],
    "Yalnızsın": ["Alone", "Allein", "Только ты", "只有你"],
    "Odada yalnızsın": ["Alone in the room", "Allein im Raum", "Здесь только ты", "房间里只有你"],
    "Uçtan uca şifreli": ["End-to-end encrypted", "Ende-zu-Ende-verschlüsselt", "Сквозное шифрование", "端到端加密"],
    "Şifresiz": ["Not encrypted", "Unverschlüsselt", "Без шифрования", "未加密"],
    "Parola girmediğin için görüşme şifresiz.": ["The call isn't encrypted because you didn't enter a password.", "Der Anruf ist unverschlüsselt, weil du kein Passwort eingegeben hast.", "Звонок не зашифрован, потому что пароль не введён.", "由于没有输入密码，通话未加密。"],
    "{0} bağlandı.": ["{0} connected.", "{0} ist verbunden.", "{0} подключился.", "{0} 已连接。"],
    "{0} odadan ayrıldı.": ["{0} left the room.", "{0} hat den Raum verlassen.", "{0} покинул комнату.", "{0} 离开了房间。"],
    "Mikrofonu aç (M)": ["Unmute microphone (M)", "Mikrofon einschalten (M)", "Включить микрофон (M)", "打开麦克风 (M)"],
    "Mikrofonu sustur (M)": ["Mute microphone (M)", "Mikrofon stummschalten (M)", "Выключить микрофон (M)", "关闭麦克风 (M)"],
    "Ses düzeyi": ["Volume", "Lautstärke", "Громкость", "音量"],
    "Gecikme": ["Latency", "Latenz", "Задержка", "延迟"],
    "Kayıp": ["Loss", "Verlust", "Потери", "丢包"],
    "Kurtarılan": ["Recovered", "Wiederhergestellt", "Восстановлено", "已恢复"],
    "Bitir": ["End", "Beenden", "Завершить", "结束"],
    "Oda sunucularıyla bağlantı koptu; odadakilerle konuşmaya devam edebilirsin ama yeni gelenler seni şu an bulamaz. Yeniden bağlanılıyor…": [
      "Lost connection to the room servers; you can keep talking to people in the room, but newcomers can't find you right now. Reconnecting…",
      "Verbindung zu den Raumservern unterbrochen; du kannst weiter mit den Leuten im Raum sprechen, aber Neue finden dich gerade nicht. Verbinde neu…",
      "Связь с серверами комнат потеряна; с участниками можно продолжать говорить, но новые люди сейчас тебя не найдут. Переподключение…", "与房间服务器的连接已断开；你可以继续与房间里的人通话，但新来的人暂时找不到你。正在重新连接…"],
    "İkiniz de birbirinin kodunu girmelisiniz.": ["You both need to enter each other's code.", "Ihr müsst beide den Code des anderen eingeben.", "Вы оба должны ввести код друг друга.", "双方都必须输入对方的连接码。"],
    "Program kapanıp açıldıysa kodlar değişir; yeni kodları paylaşın.": ["Codes change when the app restarts; share the new codes.", "Nach einem Neustart des Programms ändern sich die Codes; teilt die neuen Codes.", "После перезапуска программы коды меняются; обменяйтесь новыми.", "重启应用后连接码会改变；请互相发送新的连接码。"],
    "Mobil veri (hotspot) yerine ev Wi-Fi'ı deneyin.": ["Try home Wi-Fi instead of mobile data (hotspot).", "Versucht Heim-WLAN statt mobiler Daten (Hotspot).", "Попробуйте домашний Wi-Fi вместо мобильного интернета (точки доступа).", "请尝试使用家庭 Wi-Fi，而不是移动数据（热点）。"],

    // Sohbet
    "Dosya bilgilerini sil": ["Remove file metadata", "Datei-Metadaten entfernen", "Удалять метаданные файлов", "清除文件元数据"],
    "Konum, cihaz, tarih, yazar gibi gizli bilgiler gönderilmeden silinir": ["Hidden details such as location, device, date and author are removed before sending", "Versteckte Angaben wie Ort, Gerät, Datum und Autor werden vor dem Senden gelöscht", "Скрытые данные (место, устройство, дата, автор) удаляются перед отправкой", "发送前清除位置、设备、日期、作者等隐藏信息"],
    "Silindi: {0}": ["Removed: {0}", "Entfernt: {0}", "Удалено: {0}", "已清除：{0}"],
    "Gizli bilgi yoktu": ["No hidden details", "Keine versteckten Angaben", "Скрытых данных не было", "没有隐藏信息"],
    "konum": ["location", "Ort", "место", "位置"],
    "cihaz ve program": ["device and software", "Gerät und Programm", "устройство и программа", "设备和软件"],
    "tarih": ["date", "Datum", "дата", "日期"],
    "yazar": ["author", "Autor", "автор", "作者"],
    "diğer bilgiler": ["other details", "weitere Angaben", "другие данные", "其他信息"],
    "Dosyanın bilgileri silinemiyor": ["This file can't be cleaned", "Diese Datei lässt sich nicht bereinigen", "Этот файл нельзя очистить", "无法清理此文件"],
    "İçindeki gizli bilgiler ayıklanamadı (türü tanınmıyor, parolalı, imzalı ya da bozuk olabilir): {0}. Olduğu gibi gönderirsen, varsa o bilgiler de gider.": ["Hidden details couldn't be removed (unsupported type, password-protected, signed or damaged): {0}. If you send it as it is, any such details go with it.", "Versteckte Angaben konnten nicht entfernt werden (Dateityp nicht unterstützt, passwortgeschützt, signiert oder beschädigt): {0}. Sendest du die Datei unverändert, gehen sie mit.", "Скрытые данные не удалены (тип не поддерживается, файл защищён паролем, подписан или повреждён): {0}. Если отправить как есть, они уйдут вместе с файлом.", "无法清除其中的隐藏信息（类型不受支持、有密码、已签名或已损坏）：{0}。如果原样发送，这些信息也会一起发出。"],
    "Yine de gönder": ["Send anyway", "Trotzdem senden", "Всё равно отправить", "仍然发送"],
    "Dosyanın bilgileri silinemedi, gönderilmedi.": ["The file's details couldn't be removed, so it wasn't sent.", "Die Angaben der Datei konnten nicht entfernt werden, sie wurde nicht gesendet.", "Не удалось удалить данные файла, поэтому он не отправлен.", "无法清除文件信息，文件未发送。"],
    "Henüz mesaj yok. Yazdıkların, gönderdiğin görseller ve dosyalar yalnızca bu görüşmedekilere gider; kimse kaydetmez.": [
      "No messages yet. What you write and the images and files you send go only to people in this call; nobody stores them.",
      "Noch keine Nachrichten. Was du schreibst und an Bildern und Dateien sendest, geht nur an die Personen in diesem Anruf; niemand speichert es.",
      "Сообщений пока нет. Текст, изображения и файлы получают только участники этого звонка; никто их не хранит.", "还没有消息。你写的内容以及发送的图片和文件只会发给本次通话中的人；没有人会保存。"],
    "Dosya ya da görsel gönder": ["Send a file or image", "Datei oder Bild senden", "Отправить файл или изображение", "发送文件或图片"],
    "Mesaj yaz…": ["Write a message…", "Nachricht schreiben…", "Напиши сообщение…", "输入消息…"],
    "Gönder (Enter)": ["Send (Enter)", "Senden (Enter)", "Отправить (Enter)", "发送 (Enter)"],
    "Enter gönderir, Shift+Enter alt satır. Dosyaları pencereye sürükleyebilir, görselleri yapıştırabilirsin (Ctrl+V).": [
      "Enter sends, Shift+Enter adds a new line. You can drag files into the window and paste images (Ctrl+V).",
      "Enter sendet, Shift+Enter fügt eine neue Zeile ein. Du kannst Dateien ins Fenster ziehen und Bilder einfügen (Strg+V).",
      "Enter — отправить, Shift+Enter — новая строка. Файлы можно перетащить в окно, изображения — вставить (Ctrl+V).", "Enter 发送，Shift+Enter 换行。你可以把文件拖进窗口，也可以粘贴图片 (Ctrl+V)。"],
    "Sohbete göndermek için bırak": ["Drop to send to the chat", "Zum Senden in den Chat loslassen", "Отпусти, чтобы отправить в чат", "松开以发送到聊天"],
    "gönderiliyor": ["sending", "wird gesendet", "отправляется", "正在发送"],
    "✓ iletildi": ["✓ delivered", "✓ zugestellt", "✓ доставлено", "✓ 已送达"],
    "bazılarına iletilemedi": ["not delivered to some", "an einige nicht zugestellt", "доставлено не всем", "未能送达部分成员"],
    "iletilemedi": ["not delivered", "nicht zugestellt", "не доставлено", "未送达"],
    "hazırlanıyor…": ["preparing…", "wird vorbereitet…", "подготовка…", "准备中…"],
    "gönderildi": ["sent", "gesendet", "отправлено", "已发送"],
    "iniyor": ["downloading", "wird geladen", "загружается", "正在下载"],
    "doğrulanıyor…": ["verifying…", "wird geprüft…", "проверка…", "正在校验…"],
    "indi": ["downloaded", "heruntergeladen", "загружено", "已下载"],
    "{0}/sn": ["{0}/s", "{0}/s", "{0}/с", "{0}/秒"],
    "Yeniden dene": ["Retry", "Erneut versuchen", "Повторить", "重试"],
    "İndir": ["Download", "Herunterladen", "Скачать", "下载"],
    "İndirmeyi iptal et": ["Cancel download", "Download abbrechen", "Отменить загрузку", "取消下载"],
    "Aç": ["Open", "Öffnen", "Открыть", "打开"],
    "Klasörde göster": ["Show in folder", "Im Ordner anzeigen", "Показать в папке", "在文件夹中显示"],
    "Büyük aç": ["Open full size", "Groß öffnen", "Открыть в полном размере", "查看大图"],

    // Görüntülü görüşme
    "Görüntülü ara": ["Video call", "Videoanruf", "Видеозвонок", "视频通话"],
    "Görüntülü görüşme": ["Video call", "Videoanruf", "Видеозвонок", "视频通话"],
    "Seni görüntülü arıyor": ["Is video calling you", "Ruft dich per Video an", "Звонит тебе по видео", "邀请你视频通话"],
    "Kamerayla": ["With camera", "Mit Kamera", "С камерой", "开摄像头"],
    "Kamerasız": ["Without camera", "Ohne Kamera", "Без камеры", "不开摄像头"],
    "Görüntülü görüş: kameranı aç": ["Video call: turn on your camera", "Videogespräch: Kamera einschalten", "Видеозвонок: включить камеру", "视频通话：打开摄像头"],
    "Kameranı kapat": ["Turn off your camera", "Kamera ausschalten", "Выключить камеру", "关闭摄像头"],
    "{0} kamerasını açtı": ["{0} turned on their camera", "{0} hat die Kamera eingeschaltet", "{0}: камера включена", "{0} 打开了摄像头"],
    "{0} kişinin kamerası açık": ["{0} people have their camera on", "Bei {0} Personen ist die Kamera an", "Камера включена у {0} чел.", "{0} 人打开了摄像头"],
    "Gör": ["View", "Ansehen", "Смотреть", "查看"],
    "Kamerayı aç (V)": ["Turn on camera (V)", "Kamera einschalten (V)", "Включить камеру (V)", "打开摄像头 (V)"],
    "Kamerayı kapat (V)": ["Turn off camera (V)", "Kamera ausschalten (V)", "Выключить камеру (V)", "关闭摄像头 (V)"],
    "Kamerayı değiştir": ["Switch camera", "Kamera wechseln", "Сменить камеру", "切换摄像头"],
    "Sohbete dön": ["Back to the chat", "Zurück zum Chat", "Вернуться в чат", "返回聊天"],
    "Görüşmeyi bitir": ["End call", "Anruf beenden", "Завершить звонок", "结束通话"],
    "Kamerayı aç": ["Turn on camera", "Kamera einschalten", "Включить камеру", "打开摄像头"],
    "Kameran açılsın mı?": ["Turn on your camera?", "Kamera einschalten?", "Включить камеру?", "打开摄像头吗？"],
    "Ghost modunda adresin gizli kalır ama kamera açılınca yüzün ve bulunduğun yer görünür. Ses değiştirici görüntüyü gizlemez.": ["In Ghost mode your address stays hidden, but with the camera on, your face and surroundings can be seen. The voice changer doesn't hide your picture.", "Im Ghost-Modus bleibt deine Adresse verborgen, aber mit eingeschalteter Kamera sieht man dein Gesicht und deine Umgebung. Der Stimmverzerrer verbirgt das Bild nicht.", "В режиме Ghost твой адрес скрыт, но при включённой камере видны твоё лицо и место, где ты находишься. Изменение голоса не скрывает изображение.", "在 Ghost 模式下你的地址仍然隐藏，但打开摄像头后，别人能看到你的脸和所在的地方。变声不会隐藏画面。"],
    "Kamerası kapalı": ["Camera off", "Kamera aus", "Камера выключена", "摄像头已关闭"],
    "Karşı taraf bekleniyor…": ["Waiting for the other side…", "Warten auf die Gegenseite…", "Ждём собеседника…", "正在等待对方…"],
    "Doğrudan bağlantı kurulamadığı için görüntüsü gelemiyor; sesi geliyor.": ["No direct connection, so their picture can't come through; you can still hear them.", "Ohne direkte Verbindung kommt kein Bild an; der Ton kommt.", "Нет прямого соединения, поэтому видео не приходит; звук есть.", "无法建立直接连接，所以看不到画面，但能听到声音。"],
    "Telefonundaki Android System WebView görüntü çözmeyi desteklemiyor. Play Store'dan güncelle.": ["Android System WebView on your phone can't decode video. Update it in the Play Store.", "Android System WebView auf deinem Telefon kann kein Video dekodieren. Aktualisiere es im Play Store.", "Android System WebView на твоём телефоне не умеет декодировать видео. Обнови его в Google Play.", "你手机上的 Android System WebView 不支持视频解码。请在 Play 商店中更新。"],
    "Kamera izni kapalı": ["Camera access is off", "Kamerazugriff ist aus", "Нет доступа к камере", "摄像头权限已关闭"],
    "Görüntülü konuşmak için kamera izni gerekiyor. Android artık sormuyor: açılacak sayfada İzinler bölümünden kameraya izin ver, sonra yeniden dene.": ["Video calls need camera access. Android no longer asks: on the page that opens, allow the camera under Permissions, then try again.", "Für Videoanrufe braucht GOS die Kamera. Android fragt nicht mehr: Erlaube auf der Seite, die sich öffnet, unter „Berechtigungen“ die Kamera und versuche es dann erneut.", "Для видеозвонка нужен доступ к камере. Android больше не спрашивает: на открывшейся странице разреши камеру в разделе «Разрешения» и попробуй ещё раз.", "视频通话需要摄像头权限。Android 不会再询问：请在打开的页面的“权限”中允许使用摄像头，然后重试。"],
    "Kamera izni verilmedi. Android ayarlarında GOS'a kamera izni ver.": ["Camera permission wasn't granted. Allow it for GOS in Android settings.", "Die Kameraberechtigung fehlt. Erlaube sie GOS in den Android-Einstellungen.", "Нет доступа к камере. Разреши его для GOS в настройках Android.", "未授予摄像头权限。请在 Android 设置中允许 GOS 使用摄像头。"],
    "Kamera açılamadı": ["Couldn't open the camera", "Kamera konnte nicht geöffnet werden", "Не удалось открыть камеру", "无法打开摄像头"],
    "Kamera bulunamadı": ["No camera found", "Keine Kamera gefunden", "Камера не найдена", "未找到摄像头"],
    "Kameradan görüntü gelmiyor": ["The camera isn't sending a picture", "Die Kamera liefert kein Bild", "Камера не передаёт изображение", "摄像头没有画面"],
    "Kameranın bağlantısı kesildi": ["The camera was disconnected", "Die Kamera wurde getrennt", "Камера отключена", "摄像头已断开"],
    "Kamera şu an başka bir programda açık. Onu kapatıp yeniden dene.": ["Another program is using the camera. Close it and try again.", "Ein anderes Programm verwendet gerade die Kamera. Schließe es und versuche es erneut.", "Камеру использует другая программа. Закрой её и попробуй снова.", "其他程序正在使用摄像头。请关闭后重试。"],
    "Kamerayı şu an başka bir uygulama kullanıyor.": ["Another app is using the camera right now.", "Eine andere App verwendet gerade die Kamera.", "Камеру сейчас использует другое приложение.", "其他应用正在使用摄像头。"],
    "Telefon kameranın açılmasına izin vermiyor (kamera erişimi kapatılmış olabilir).": ["Your phone won't let the camera open (camera access may be switched off).", "Dein Telefon lässt die Kamera nicht zu (vielleicht ist der Kamerazugriff ausgeschaltet).", "Телефон не разрешает включить камеру (возможно, доступ к камере отключён).", "手机不允许打开摄像头（摄像头访问可能已被关闭）。"],
    "Windows kameraya izin vermiyor. Ayarlar › Gizlilik ve güvenlik › Kamera bölümünde masaüstü uygulamalarına izin ver.": ["Windows is blocking the camera. Allow desktop apps under Settings › Privacy & security › Camera.", "Windows blockiert die Kamera. Erlaube Desktop-Apps unter Einstellungen › Datenschutz und Sicherheit › Kamera.", "Windows блокирует камеру. Разреши классические приложения: Параметры › Конфиденциальность и защита › Камера.", "Windows 阻止了摄像头。请在“设置 › 隐私和安全性 › 相机”中允许桌面应用。"],
    "Kameraya erişim izni yok. Kullanıcını \"video\" grubuna ekleyip oturumu yeniden aç.": ["No permission to use the camera. Add your user to the \"video\" group and log in again.", "Kein Zugriff auf die Kamera. Füge deinen Benutzer der Gruppe „video“ hinzu und melde dich neu an.", "Нет доступа к камере. Добавь своего пользователя в группу «video» и войди в систему заново.", "没有使用摄像头的权限。请将你的用户加入“video”组并重新登录。"],
    "H.264 kodlayıcı açılamadı": ["Couldn't open the H.264 encoder", "H.264-Encoder konnte nicht geöffnet werden", "Не удалось открыть кодировщик H.264", "无法打开 H.264 编码器"],
    "Görüşme penceresi hazırlanamadı": ["Couldn't prepare the call window", "Das Anruffenster konnte nicht vorbereitet werden", "Не удалось подготовить окно звонка", "无法准备通话窗口"],
    "Ön kamera": ["Front camera", "Frontkamera", "Фронтальная камера", "前置摄像头"],
    "Arka kamera": ["Rear camera", "Rückkamera", "Основная камера", "后置摄像头"],
    "Takılı kamera": ["Connected camera", "Angeschlossene Kamera", "Подключённая камера", "外接摄像头"],

    // Ekran paylaşımı
    "Ekran paylaşımı": ["Screen sharing", "Bildschirmfreigabe", "Показ экрана", "屏幕共享"],
    "Ekranını paylaşanlar": ["People sharing their screen", "Personen, die ihren Bildschirm teilen", "Кто показывает экран", "正在共享屏幕的人"],
    "Ekranını paylaş": ["Share your screen", "Bildschirm teilen", "Показать свой экран", "共享你的屏幕"],
    "Ekran": ["Screen", "Bildschirm", "Экран", "屏幕"],
    "Ne paylaşılsın": ["What to share", "Was teilen", "Что показывать", "共享内容"],
    "Listeyi yenile": ["Refresh the list", "Liste aktualisieren", "Обновить список", "刷新列表"],
    "Ekranlar": ["Screens", "Bildschirme", "Экраны", "屏幕"],
    "Pencereler": ["Windows", "Fenster", "Окна", "窗口"],
    "simge durumunda": ["minimized", "minimiert", "свёрнуто", "已最小化"],
    "Bu programın sesini de paylaş": ["Also share this program's audio", "Ton dieses Programms mitteilen", "Передавать и звук этой программы", "同时共享此程序的声音"],
    "Yalnızca seçtiğin programın sesi gider; diğer programlar ve bildirimler duyulmaz.": ["Only the chosen program's audio is sent; other programs and notifications aren't heard.", "Nur der Ton des gewählten Programms wird gesendet; andere Programme und Benachrichtigungen sind nicht zu hören.", "Передаётся только звук выбранной программы; другие программы и уведомления не слышны.", "只发送所选程序的声音；其他程序和通知不会被听到。"],
    "Yalnızca bu pencere görünür; masaüstün ve diğer pencerelerin görünmez. Pencereyi simge durumuna küçültürsen görüntü donar.": ["Only this window is visible; your desktop and other windows aren't. If you minimize the window, the picture freezes.", "Nur dieses Fenster ist sichtbar, dein Desktop und andere Fenster nicht. Minimierst du das Fenster, friert das Bild ein.", "Видно только это окно; рабочий стол и другие окна не видны. Если свернуть окно, изображение замрёт.", "只有这个窗口可见；你的桌面和其他窗口不可见。最小化该窗口后画面会停住。"],
    "Pencere paylaşılıyor. İzlemek isteyenler “İzle”ye basınca görüntü gider.": ["The window is being shared. Video is sent when someone presses “Watch”.", "Das Fenster wird geteilt. Das Bild wird gesendet, sobald jemand auf „Ansehen“ drückt.", "Окно показывается. Видео пойдёт, когда кто-то нажмёт «Смотреть».", "正在共享窗口。有人点击“观看”后才会发送画面。"],
    "Bir pencereni paylaşıyorsun": ["You're sharing a window", "Du teilst ein Fenster", "Ты показываешь окно", "你正在共享一个窗口"],
    "Pencere seçilemedi": ["Couldn't select the window", "Fenster konnte nicht ausgewählt werden", "Не удалось выбрать окно", "无法选择窗口"],
    "Pencere bulunamadı; listeyi yenile": ["Window not found; refresh the list", "Fenster nicht gefunden; aktualisiere die Liste", "Окно не найдено; обнови список", "找不到窗口；请刷新列表"],
    "Pencere simge durumunda; önce onu aç": ["The window is minimized; open it first", "Das Fenster ist minimiert; öffne es zuerst", "Окно свёрнуто; сначала открой его", "窗口已最小化；请先打开它"],
    "Paylaşılan pencere kapandı": ["The shared window was closed", "Das geteilte Fenster wurde geschlossen", "Показываемое окно закрыто", "共享的窗口已关闭"],
    "Bu programın sesi ayrı alınamıyor": ["This program's audio can't be captured separately", "Der Ton dieses Programms kann nicht einzeln aufgenommen werden", "Звук этой программы нельзя захватить отдельно", "无法单独获取此程序的声音"],
    "Çözünürlük": ["Resolution", "Auflösung", "Разрешение", "分辨率"],
    "Kare hızı": ["Frame rate", "Bildrate", "Частота кадров", "帧率"],
    "Sıkıştırma": ["Compression", "Komprimierung", "Сжатие", "压缩格式"],
    "Bilgisayar sesini de paylaş": ["Also share computer audio", "Computerton mitteilen", "Передавать и звук компьютера", "同时共享电脑声音"],
    "Oyun, video, müzik… Görüşmedeki konuşmalar yayına girmez.": ["Games, videos, music… Voices from the call aren't included.", "Spiele, Videos, Musik… Gespräche aus dem Anruf kommen nicht in die Übertragung.", "Игры, видео, музыка… Голоса из звонка в трансляцию не попадают.", "游戏、视频、音乐… 通话中的语音不会进入共享。"],
    "Paylaşmaya başla": ["Start sharing", "Freigabe starten", "Начать показ", "开始共享"],
    "Ekranını paylaşıyorsun": ["You're sharing your screen", "Du teilst deinen Bildschirm", "Ты показываешь экран", "你正在共享屏幕"],
    "Yayınını gör": ["View your stream", "Deine Übertragung ansehen", "Посмотреть свою трансляцию", "查看你的共享"],
    "Yayın pencereni öne getir": ["Bring your stream window to the front", "Übertragungsfenster nach vorn holen", "Показать окно своей трансляции", "将你的共享窗口置于最前"],
    "Şu an ekranını paylaşmıyorsun": ["You aren't sharing your screen right now", "Du teilst deinen Bildschirm gerade nicht", "Ты сейчас не показываешь экран", "你现在没有共享屏幕"],
    "{0} izleyici {1} çözemiyor; yayını göremez. Sıkıştırmayı H.264 yaparsan herkes görebilir.": ["{0} viewer(s) can't decode {1} and won't see the stream. Switch compression to H.264 and everyone can watch.", "{0} Zuschauer können {1} nicht dekodieren und sehen die Übertragung nicht. Stell die Komprimierung auf H.264, dann können alle zusehen.", "{0} зрител(ей) не могут декодировать {1} и не увидят трансляцию. Переключи сжатие на H.264 — тогда смогут смотреть все.", "{0} 位观众无法解码 {1}，看不到共享画面。把压缩格式改为 H.264，所有人都能观看。"],
    "Yayının {0} ile gidiyor ama bu bilgisayar bu biçimi çözemiyor. {0} çözebilen izleyiciler yayını görüyor.": ["Your stream is being sent in {0}, but this computer can't decode that format. Viewers who can decode {0} see it.", "Deine Übertragung wird in {0} gesendet, aber dieser Computer kann dieses Format nicht dekodieren. Zuschauer, die {0} dekodieren können, sehen sie.", "Твоя трансляция идёт в {0}, но этот компьютер не может декодировать этот формат. Зрители, которые могут декодировать {0}, её видят.", "你的共享以 {0} 发送，但这台电脑无法解码该格式。能解码 {0} 的观众可以看到。"],
    "Bu yayın HEVC ile gönderiliyor ama bu bilgisayar HEVC'yi çözemiyor. Microsoft Store'dan \"HEVC Video Uzantıları\" kurulursa ya da yayıncı sıkıştırmayı H.264 yaparsa izlenebilir.": ["This stream is sent in HEVC, but this computer can't decode HEVC. It becomes watchable if you install \"HEVC Video Extensions\" from the Microsoft Store or the streamer switches compression to H.264.", "Diese Übertragung wird in HEVC gesendet, aber dieser Computer kann HEVC nicht dekodieren. Mit den „HEVC-Videoerweiterungen“ aus dem Microsoft Store oder wenn die übertragende Person die Komprimierung auf H.264 stellt, lässt sie sich ansehen.", "Эта трансляция идёт в HEVC, но этот компьютер не может декодировать HEVC. Её можно будет смотреть, если установить «Расширения для видео HEVC» из Microsoft Store или если транслирующий переключит сжатие на H.264.", "此共享以 HEVC 发送，但这台电脑无法解码 HEVC。从 Microsoft Store 安装“HEVC 视频扩展”，或共享者把压缩格式改为 H.264 后即可观看。"],
    "Bu yayın AV1 ile gönderiliyor ama bu bilgisayar AV1'i çözemiyor. Microsoft Edge WebView2 güncellenirse ya da yayıncı sıkıştırmayı H.264 yaparsa izlenebilir.": ["This stream is sent in AV1, but this computer can't decode AV1. It becomes watchable if Microsoft Edge WebView2 is updated or the streamer switches compression to H.264.", "Diese Übertragung wird in AV1 gesendet, aber dieser Computer kann AV1 nicht dekodieren. Nach einem Update von Microsoft Edge WebView2 oder wenn die übertragende Person die Komprimierung auf H.264 stellt, lässt sie sich ansehen.", "Эта трансляция идёт в AV1, но этот компьютер не может декодировать AV1. Её можно будет смотреть после обновления Microsoft Edge WebView2 или если транслирующий переключит сжатие на H.264.", "此共享以 AV1 发送，但这台电脑无法解码 AV1。更新 Microsoft Edge WebView2，或共享者把压缩格式改为 H.264 后即可观看。"],
    "Ekran kartın HEVC kodlayamıyor. Sıkıştırmayı H.264 yap.": ["Your graphics card can't encode HEVC. Switch compression to H.264.", "Deine Grafikkarte kann kein HEVC kodieren. Stell die Komprimierung auf H.264.", "Твоя видеокарта не умеет кодировать HEVC. Переключи сжатие на H.264.", "你的显卡无法编码 HEVC。请把压缩格式改为 H.264。"],
    "Ekran kartın AV1 kodlayamıyor (AV1'i NVIDIA RTX 40, AMD RX 7000, Intel Arc ve Core Ultra gibi yeni kartlar kodlar). Sıkıştırmayı H.264 ya da HEVC yap.": ["Your graphics card can't encode AV1 (newer cards such as NVIDIA RTX 40, AMD RX 7000, Intel Arc and Core Ultra can). Switch compression to H.264 or HEVC.", "Deine Grafikkarte kann kein AV1 kodieren (das können neuere Karten wie NVIDIA RTX 40, AMD RX 7000, Intel Arc und Core Ultra). Stell die Komprimierung auf H.264 oder HEVC.", "Твоя видеокарта не умеет кодировать AV1 (это умеют новые карты: NVIDIA RTX 40, AMD RX 7000, Intel Arc и Core Ultra). Переключи сжатие на H.264 или HEVC.", "你的显卡无法编码 AV1（NVIDIA RTX 40、AMD RX 7000、Intel Arc 和 Core Ultra 等较新的显卡可以）。请把压缩格式改为 H.264 或 HEVC。"],
    "ekran kartın kodlayamıyor": ["your graphics card can't encode it", "deine Grafikkarte kann es nicht kodieren", "видеокарта не поддерживает", "显卡不支持编码"],
    "HEVC'yi izleyicilerin ekran kartı çözebilmeli (Windows'ta \"HEVC Video Uzantıları\" gerekir); çözemeyenler yayını göremez.": ["Viewers' graphics cards must be able to decode HEVC (Windows needs \"HEVC Video Extensions\"); those who can't won't see the stream.", "Die Grafikkarte der Zuschauer muss HEVC dekodieren können (Windows braucht die „HEVC-Videoerweiterungen“); wer das nicht kann, sieht die Übertragung nicht.", "Видеокарта зрителей должна уметь декодировать HEVC (в Windows нужны «Расширения для видео HEVC»); остальные трансляцию не увидят.", "观众的显卡必须能解码 HEVC（Windows 需要“HEVC 视频扩展”）；无法解码的观众看不到共享画面。"],
    "AV1 yayınını yalnızca bu sürümü ya da daha yenisini kullanan izleyiciler görebilir. Ekran kartı AV1 çözemeyen izleyicide görüntüyü işlemci çözer; yüksek çözünürlükte bilgisayarı yorabilir.": ["Only viewers on this version or newer can see an AV1 stream. If a viewer's graphics card can't decode AV1, the processor decodes it, which can strain the computer at high resolutions.", "Eine AV1-Übertragung sehen nur Zuschauer mit dieser oder einer neueren Version. Kann die Grafikkarte eines Zuschauers AV1 nicht dekodieren, übernimmt das der Prozessor; bei hoher Auflösung kann das den Computer belasten.", "AV1-трансляцию увидят только зрители с этой или более новой версией. Если видеокарта зрителя не декодирует AV1, это делает процессор — на высоком разрешении это может нагружать компьютер.", "只有使用此版本或更新版本的观众才能看到 AV1 共享。观众的显卡无法解码 AV1 时由处理器解码，高分辨率下可能使电脑负担较重。"],
    "Bilinmeyen sıkıştırma biçimi": ["Unknown compression format", "Unbekanntes Komprimierungsformat", "Неизвестный формат сжатия", "未知的压缩格式"],
    "Kodlayıcı görüntü üretmiyor": ["The encoder isn't producing video", "Der Encoder erzeugt kein Bild", "Кодировщик не выдаёт видео", "编码器没有输出画面"],
    "Paylaşımı durdur": ["Stop sharing", "Freigabe beenden", "Остановить показ", "停止共享"],
    "Paylaşılacak ekran bulunamadı.": ["No screen found to share.", "Kein Bildschirm zum Teilen gefunden.", "Не найден экран для показа.", "找不到可共享的屏幕。"],
    "Donanım H.264 kodlayıcı bulunamadı; ekran kartı sürücünü güncellemeyi dene.": ["No hardware H.264 encoder found; try updating your graphics driver.", "Kein Hardware-H.264-Encoder gefunden; aktualisiere deinen Grafiktreiber.", "Аппаратный кодировщик H.264 не найден; попробуй обновить драйвер видеокарты.", "找不到硬件 H.264 编码器；请尝试更新显卡驱动。"],
    "ekranın {0}p": ["your screen is {0}p", "dein Bildschirm hat {0}p", "у экрана {0}p", "你的屏幕是 {0}p"],
    "ekranın {0} Hz": ["your screen is {0} Hz", "dein Bildschirm hat {0} Hz", "у экрана {0} Гц", "你的屏幕是 {0} Hz"],
    "İzleyen her kişiye en fazla ~{0} Mbps gider (3 izleyici ≈ {1} Mbps yükleme). İnternetin yetmezse kalite kendiliğinden düşer; sesin bozulmasın diye hat asla doldurulmaz.": [
      "Each viewer gets up to ~{0} Mbps (3 viewers ≈ {1} Mbps upload). If your internet can't keep up, quality drops automatically; the line is never saturated, so your voice stays clear.",
      "Jeder Zuschauer erhält bis zu ~{0} Mbit/s (3 Zuschauer ≈ {1} Mbit/s Upload). Reicht dein Internet nicht, sinkt die Qualität automatisch; die Leitung wird nie ausgelastet, damit deine Stimme klar bleibt.",
      "Каждому зрителю уходит до ~{0} Мбит/с (3 зрителя ≈ {1} Мбит/с исходящего трафика). Если интернета не хватает, качество снижается само; канал никогда не забивается, чтобы голос не страдал.", "每位观看者最多占用约 {0} Mbps（3 位观看者 ≈ {1} Mbps 上传）。网速不足时画质会自动降低；线路绝不会被占满，以免影响你的语音。"],
    "120 FPS'nin farkını yalnızca 120 Hz ve üstü ekranı olan izleyiciler görür.": ["Only viewers with a 120 Hz or faster screen will see the difference at 120 FPS.", "Den Unterschied von 120 FPS sehen nur Zuschauer mit einem Bildschirm ab 120 Hz.", "Разницу 120 FPS увидят только зрители с экраном 120 Гц и выше.", "只有使用 120 Hz 及以上屏幕的观看者才能看出 120 FPS 的差别。"],
    "4K 120 FPS'yi her ekran kartı çözemez; izleyicide takılırsa 60 FPS seç.": ["Not every graphics card can decode 4K at 120 FPS; if it stutters for viewers, choose 60 FPS.", "Nicht jede Grafikkarte kann 4K mit 120 FPS dekodieren; ruckelt es beim Zuschauer, wähle 60 FPS.", "Не каждая видеокарта декодирует 4K 120 FPS; если у зрителя тормозит, выбери 60 FPS.", "并非所有显卡都能解码 4K 120 FPS；如果观看者感到卡顿，请选择 60 FPS。"],
    "Bu ekran {0}×{1}; 4K için 4K bir ekran gerekir.": ["This screen is {0}×{1}; 4K requires a 4K screen.", "Dieser Bildschirm hat {0}×{1}; für 4K ist ein 4K-Bildschirm nötig.", "Этот экран {0}×{1}; для 4K нужен 4K-экран.", "此屏幕为 {0}×{1}；4K 需要 4K 屏幕。"],
    "Çözünürlük ve kare hızı seç.": ["Choose a resolution and frame rate.", "Wähle Auflösung und Bildrate.", "Выбери разрешение и частоту кадров.", "请选择分辨率和帧率。"],
    "Ekran kartın {0} FPS kodlamayı desteklemiyor; {1} FPS ile paylaşılıyor.": ["Your graphics card can't encode {0} FPS; sharing at {1} FPS.", "Deine Grafikkarte kann keine {0} FPS kodieren; es wird mit {1} FPS geteilt.", "Видеокарта не поддерживает кодирование {0} FPS; показ идёт с {1} FPS.", "你的显卡不支持 {0} FPS 编码；将以 {1} FPS 共享。"],
    "Bilgisayar sesi paylaşılamıyor: {0}": ["Can't share computer audio: {0}", "Computerton kann nicht geteilt werden: {0}", "Не удаётся передать звук компьютера: {0}", "无法共享电脑声音：{0}"],
    "Ekranın paylaşılıyor. İzlemek isteyenler “İzle”ye basınca görüntü gider.": ["Your screen is being shared. Video is sent when someone presses “Watch”.", "Dein Bildschirm wird geteilt. Das Bild wird gesendet, sobald jemand auf „Ansehen“ drückt.", "Твой экран показывается. Видео пойдёт, когда кто-то нажмёт «Смотреть».", "正在共享你的屏幕。有人点击“观看”后才会发送画面。"],
    "İzle": ["Watch", "Ansehen", "Смотреть", "观看"],
    "{0} kişi izliyor": ["{0} watching", "{0} schauen zu", "Смотрят: {0}", "{0} 人正在观看"],
    "Henüz izleyen yok": ["No viewers yet", "Noch keine Zuschauer", "Пока никто не смотрит", "还没有人观看"],
    "izleyen olunca gönderilir": ["sent when someone watches", "wird gesendet, sobald jemand zuschaut", "отправится, когда кто-то начнёт смотреть", "有人观看时才会发送"],
    "Ekran paylaşımı durdu: {0}": ["Screen sharing stopped: {0}", "Bildschirmfreigabe beendet: {0}", "Показ экрана остановлен: {0}", "屏幕共享已停止：{0}"],
    "{0} ekranını paylaşıyor.": ["{0} is sharing their screen.", "{0} teilt den Bildschirm.", "{0} показывает экран.", "{0} 正在共享屏幕。"],
    "{0} ekranını paylaşıyor": ["{0} is sharing their screen", "{0} teilt den Bildschirm", "{0} показывает экран", "{0} 正在共享屏幕"],
    "sesli": ["with audio", "mit Ton", "со звуком", "有声音"],
    "doğrudan bağlantı yok, görüntü gelmeyebilir": ["no direct connection, video may not arrive", "keine direkte Verbindung, Bild kommt evtl. nicht an", "нет прямого соединения, видео может не прийти", "没有直接连接，画面可能无法到达"],
    "İzleme penceresini öne getir": ["Bring the viewer window to the front", "Zuschauerfenster nach vorne holen", "Показать окно просмотра", "将观看窗口置于最前"],
    "{0} adlı kişinin ekranını yeni pencerede izle": ["Watch {0}'s screen in a new window", "Bildschirm von {0} in neuem Fenster ansehen", "Смотреть экран {0} в новом окне", "在新窗口中观看 {0} 的屏幕"],
    "Biri": ["Someone", "Jemand", "Кто-то", "某人"],

    // İzleme penceresi
    "Paylaşılan ekran": ["Shared screen", "Geteilter Bildschirm", "Показываемый экран", "共享的屏幕"],
    "Yayına bağlanılıyor…": ["Connecting to the stream…", "Verbinde mit der Übertragung…", "Подключение к трансляции…", "正在连接共享…"],
    "CANLI": ["LIVE", "LIVE", "В ЭФИРЕ", "直播"],
    "Gelen kare hızı ve veri hızı": ["Incoming frame rate and data rate", "Eingehende Bild- und Datenrate", "Входящая частота кадров и скорость данных", "接收的帧率和数据速率"],
    "Yayın sesini kapat (M)": ["Mute stream audio (M)", "Ton der Übertragung aus (M)", "Выключить звук трансляции (M)", "关闭共享声音 (M)"],
    "Yayın sesini aç (M)": ["Unmute stream audio (M)", "Ton der Übertragung an (M)", "Включить звук трансляции (M)", "打开共享声音 (M)"],
    "Yayın ses düzeyi": ["Stream volume", "Lautstärke der Übertragung", "Громкость трансляции", "共享音量"],
    "Tam ekran (F ya da çift tıkla)": ["Full screen (F or double-click)", "Vollbild (F oder Doppelklick)", "Полный экран (F или двойной щелчок)", "全屏（F 或双击）"],
    "Tam ekrandan çık (Esc)": ["Exit full screen (Esc)", "Vollbild beenden (Esc)", "Выйти из полноэкранного режима (Esc)", "退出全屏 (Esc)"],
    "İzlemeyi bitir": ["Stop watching", "Zuschauen beenden", "Закончить просмотр", "停止观看"],
    "Görüşme bitti.": ["The call has ended.", "Der Anruf ist beendet.", "Звонок завершён.", "通话已结束。"],
    "Yayın sona erdi. Yeniden başlarsa burada görünecek.": ["The stream has ended. If it starts again, it will appear here.", "Die Übertragung ist beendet. Startet sie erneut, erscheint sie hier.", "Трансляция завершена. Если она начнётся снова, появится здесь.", "共享已结束。重新开始后会显示在这里。"],
    "Yayıncıyla doğrudan bağlantı kurulamadı. Görüntü, başka bir üyenin internetini doldurup onun sesini bozmasın diye aracı üzerinden gönderilmiyor. Sesli görüşme aracı üzerinden sürüyor; bağlantı kurulunca görüntü kendiliğinden gelir.": [
      "Couldn't connect directly to the streamer. Video isn't sent through a relay so it doesn't fill up another member's internet and ruin their audio. The voice call continues through the relay; video will arrive by itself once a direct connection is made.",
      "Keine direkte Verbindung zum Streamer möglich. Das Bild wird nicht über ein anderes Mitglied weitergeleitet, damit dessen Internet nicht überlastet und sein Ton nicht gestört wird. Der Sprachanruf läuft über die Weiterleitung weiter; sobald eine Verbindung steht, kommt das Bild von selbst.",
      "Не удалось подключиться к транслирующему напрямую. Видео не передаётся через посредника, чтобы не забивать интернет другого участника и не портить ему звук. Голосовой звонок идёт через посредника; когда соединение установится, видео появится само.", "无法与共享者直接连接。画面不会通过中继发送，以免占满其他成员的网络并影响其语音。语音通话仍通过中继进行；建立直接连接后画面会自动出现。"],
    "Görüntü bekleniyor…": ["Waiting for video…", "Warte auf Bild…", "Ожидание видео…", "正在等待画面…"],
    "Yayın bekleniyor…": ["Waiting for the stream…", "Warte auf die Übertragung…", "Ожидание трансляции…", "正在等待共享…"],
    "Bu bilgisayar bu yayını çözemiyor ({0}). Windows ve Microsoft Edge WebView2 güncel mi?": ["This computer can't decode this stream ({0}). Are Windows and Microsoft Edge WebView2 up to date?", "Dieser Computer kann diese Übertragung nicht dekodieren ({0}). Sind Windows und Microsoft Edge WebView2 aktuell?", "Этот компьютер не может декодировать трансляцию ({0}). Обновлены ли Windows и Microsoft Edge WebView2?", "这台电脑无法解码此共享（{0}）。Windows 和 Microsoft Edge WebView2 是最新版本吗？"],
    "Görüntü işlemciyle çözülüyor (ekran kartı bu biçimi çözemiyor). Yüksek çözünürlükte cihazı yorabilir; daha düşük kalite iste.": [
      "Video is decoded on the CPU (the graphics card can't decode this format). At high resolutions this can strain your device; ask for lower quality.",
      "Das Bild wird vom Prozessor dekodiert (die Grafikkarte unterstützt dieses Format nicht). Bei hoher Auflösung kann das dein Gerät belasten; bitte um geringere Qualität.",
      "Видео декодируется процессором (видеокарта не поддерживает этот формат). При высоком разрешении это может нагружать устройство; попроси качество пониже.", "画面正由处理器解码（显卡无法解码此格式）。高分辨率下可能加重设备负担；请让对方降低画质。"],
    "Gelen kare hızı ve veri hızı. Görüntü ekran kartıyla çözülüyor (Görev Yöneticisi'nde GPU → \"Video Decode\" grafiği).": [
      "Incoming frame rate and data rate. Video is decoded on the graphics card (Task Manager → GPU → \"Video Decode\" graph).",
      "Eingehende Bild- und Datenrate. Das Bild wird von der Grafikkarte dekodiert (Task-Manager → GPU → Diagramm „Video Decode“).",
      "Входящая частота кадров и скорость данных. Видео декодируется видеокартой (Диспетчер задач → GPU → график «Video Decode»).", "接收的帧率和数据速率。画面由显卡解码（任务管理器 → GPU → “Video Decode”图表）。"],
    "en fazla {0} FPS": ["up to {0} FPS", "bis zu {0} FPS", "до {0} FPS", "最高 {0} FPS"],
    "Bu bilgisayardaki WebView2 sürümü video çözmeyi desteklemiyor. Microsoft Edge WebView2'yi güncelle.": ["The WebView2 version on this computer doesn't support video decoding. Update Microsoft Edge WebView2.", "Die WebView2-Version auf diesem Computer unterstützt keine Videodekodierung. Aktualisiere Microsoft Edge WebView2.", "Версия WebView2 на этом компьютере не поддерживает декодирование видео. Обнови Microsoft Edge WebView2.", "这台电脑上的 WebView2 版本不支持视频解码。请更新 Microsoft Edge WebView2。"],
    "{0} — ekran paylaşımı · Ghost of 50cr4735": ["{0} — screen share · Ghost of 50cr4735", "{0} — Bildschirmfreigabe · Ghost of 50cr4735", "{0} — показ экрана · Ghost of 50cr4735", "{0} — 屏幕共享 · Ghost of 50cr4735"],
    "Yayın": ["Stream", "Übertragung", "Трансляция", "共享"],

    // ── Arka uçtan (Rust) gelen mesajlar ──
    "Bu ad ve parolayla kurulmuş bir oda zaten var. Girmek için \"Odaya katıl\"a bas.": ["A room with this name and password already exists. Press \"Join room\" to enter.", "Es gibt bereits einen Raum mit diesem Namen und Passwort. Drücke „Raum beitreten“, um hineinzugehen.", "Комната с таким названием и паролем уже есть. Чтобы войти, нажми «Войти в комнату».", "已有使用此名称和密码的房间。点击“加入房间”即可进入。"],
    "Bunu yalnızca odayı kuran kişi yapabilir.": ["Only the room's creator can do this.", "Das kann nur der Ersteller des Raums.", "Это может только создатель комнаты.", "只有房间创建者才能这样做。"],
    "Oda kilitli: yeni kimse giremez.": ["The room is locked: nobody new can join.", "Der Raum ist gesperrt: Niemand Neues kommt herein.", "Комната заперта: никто новый не войдёт.", "房间已锁定：新的人无法进入。"],
    "Oda açık. Arkadaşların aynı oda adı ve parolayla \"Odaya katıl\"a basınca gelir.": ["The room is open. Your friends come in by pressing \"Join room\" with the same room name and password.", "Der Raum ist offen. Deine Freunde kommen mit demselben Raumnamen und Passwort über „Raum beitreten“ herein.", "Комната открыта. Друзья войдут, если введут те же название и пароль и нажмут «Войти в комнату».", "房间已开启。朋友输入相同的房间名和密码并点击“加入房间”即可进来。"],
    "Odadasın. Odayı kuran kişi çıkınca oda kapanır.": ["You're in the room. It closes when its creator leaves.", "Du bist im Raum. Er schließt sich, wenn der Ersteller geht.", "Ты в комнате. Она закроется, когда выйдет создатель.", "你已进入房间。创建者离开后房间会关闭。"],
    "Oda kilitli: odayı kuran kişi yeni gelenleri almıyor. Kilidi açarsa kendiliğinden gireceksin.": ["The room is locked: its creator isn't letting anyone new in. You'll join automatically if they unlock it.", "Der Raum ist gesperrt: Der Ersteller lässt niemand Neues herein. Sobald er entsperrt wird, kommst du automatisch hinein.", "Комната заперта: создатель не впускает новых участников. Когда её отопрут, ты войдёшь автоматически.", "房间已锁定：创建者暂不接纳新的人。解锁后你会自动进入。"],
    "Oda dolu ({0}/{1} kişi). Biri çıkınca kendiliğinden gireceksin.": ["The room is full ({0}/{1} people). You'll join automatically when someone leaves.", "Der Raum ist voll ({0}/{1} Personen). Sobald jemand geht, kommst du automatisch hinein.", "Комната заполнена ({0}/{1} человек). Когда кто-то выйдет, ты войдёшь автоматически.", "房间已满（{0}/{1} 人）。有人离开后你会自动进入。"],
    "Odaya giriliyor…": ["Entering the room…", "Raum wird betreten…", "Вход в комнату…", "正在进入房间…"],
    "Odayı kuran kişi çıktı, oda kapandı. Yeniden açarsa kendiliğinden bağlanacaksın.": ["The creator left, so the room closed. You'll reconnect automatically if they open it again.", "Der Ersteller ist gegangen, der Raum ist geschlossen. Öffnet er ihn wieder, wirst du automatisch verbunden.", "Создатель вышел, комната закрылась. Если он откроет её снова, ты подключишься автоматически.", "创建者已离开，房间已关闭。如果重新开启，你会自动连接。"],
    "Odayı kuran kişiyle bağlantı koptu. Yeniden bağlanılıyor…": ["Lost connection to the room's creator. Reconnecting…", "Verbindung zum Ersteller des Raums unterbrochen. Verbinde erneut…", "Связь с создателем комнаты потеряна. Повторное подключение…", "与房间创建者的连接已断开。正在重新连接…"],
    "Oda aranıyor…": ["Looking for the room…", "Raum wird gesucht…", "Поиск комнаты…", "正在查找房间…"],
    "Oda bulunamadı: odayı kuran kişi henüz açmamış olabilir (ya da ad/parola farklı). Açılınca kendiliğinden bağlanacaksın.": ["Room not found: its creator may not have opened it yet (or the name/password differs). You'll connect automatically once it opens.", "Raum nicht gefunden: Der Ersteller hat ihn vielleicht noch nicht geöffnet (oder Name/Passwort weichen ab). Sobald er offen ist, wirst du automatisch verbunden.", "Комната не найдена: создатель, возможно, ещё не открыл её (или название/пароль отличаются). Когда она откроется, ты подключишься автоматически.", "找不到房间：创建者可能还没有开启（或名称/密码不同）。开启后你会自动连接。"],
    "Görüşme sürüyor": ["A call is in progress", "Ein Anruf läuft", "Идёт звонок", "正在通话"],
    "Görüşme zaten sürüyor": ["A call is already in progress", "Es läuft bereits ein Anruf", "Звонок уже идёт", "已经在通话中"],
    "Görüşme yok": ["No active call", "Kein aktiver Anruf", "Нет активного звонка", "没有进行中的通话"],
    "Görüşme bitti": ["The call has ended", "Der Anruf ist beendet", "Звонок завершён", "通话已结束"],
    "Kod anlaşılamadı. Şuna benzemeli: 85.102.33.4:51234": ["Couldn't read the code. It should look like: 85.102.33.4:51234", "Code nicht erkannt. Er sollte so aussehen: 85.102.33.4:51234", "Не удалось распознать код. Он должен выглядеть так: 85.102.33.4:51234", "无法识别连接码。它应类似于：85.102.33.4:51234"],
    "Oda adını yaz.": ["Enter the room name.", "Gib den Raumnamen ein.", "Введи название комнаты.", "请输入房间名。"],
    "Oda adı en fazla 64 karakter olabilir.": ["The room name can be at most 64 characters.", "Der Raumname darf höchstens 64 Zeichen lang sein.", "Название комнаты — не более 64 символов.", "房间名最多 64 个字符。"],
    "Oda dolu ({0}/{1} kişi).": ["The room is full ({0}/{1} people).", "Der Raum ist voll ({0}/{1} Personen).", "Комната заполнена ({0}/{1} человек).", "房间已满（{0}/{1} 人）。"],
    "Oda dolu ({0} kişi); yeni gelen kabul edilmedi.": ["The room is full ({0} people); the newcomer wasn't admitted.", "Der Raum ist voll ({0} Personen); der Neue wurde nicht aufgenommen.", "Комната заполнена ({0} человек); новый участник не принят.", "房间已满（{0} 人）；未接纳新来的人。"],
    "Geçersiz kimlik": ["Invalid ID", "Ungültige ID", "Неверный идентификатор", "无效的标识"],
    "Görsel verisi gelmedi": ["No image data received", "Keine Bilddaten empfangen", "Данные изображения не получены", "没有收到图片数据"],
    "Görsel çok büyük": ["Image is too large", "Bild ist zu groß", "Изображение слишком большое", "图片太大"],
    "Dosya henüz hazır değil": ["The file isn't ready yet", "Die Datei ist noch nicht bereit", "Файл ещё не готов", "文件尚未准备好"],
    "Görsel önizleme için çok büyük": ["Image is too large to preview", "Bild ist für die Vorschau zu groß", "Изображение слишком большое для предпросмотра", "图片太大，无法预览"],
    "Dosya henüz inmedi": ["The file hasn't downloaded yet", "Die Datei ist noch nicht heruntergeladen", "Файл ещё не загружен", "文件尚未下载完成"],
    "Görüşme sürerken deneme yapılamaz": ["You can't test during a call", "Während eines Anrufs ist kein Test möglich", "Во время звонка проверка недоступна", "通话期间无法试听"],
    "Zaten ekranını paylaşıyorsun": ["You're already sharing your screen", "Du teilst deinen Bildschirm bereits", "Ты уже показываешь экран", "你已经在共享屏幕"],
    "Bu pencere bir yayın penceresi değil": ["This window isn't a stream window", "Dieses Fenster ist kein Übertragungsfenster", "Это окно не является окном трансляции", "此窗口不是共享窗口"],
    "Varsayılan ses cihazı bulunamadı": ["Default audio device not found", "Standard-Audiogerät nicht gefunden", "Аудиоустройство по умолчанию не найдено", "找不到默认音频设备"],
    "'{0}' adında ses cihazı bulunamadı": ["No audio device named '{0}' found", "Kein Audiogerät namens „{0}“ gefunden", "Аудиоустройство «{0}» не найдено", "找不到名为“{0}”的音频设备"],
    "Ses cihazı açılamadı: {0}": ["Couldn't open the audio device: {0}", "Audiogerät konnte nicht geöffnet werden: {0}", "Не удалось открыть аудиоустройство: {0}", "无法打开音频设备：{0}"],
    "Ses cihazı kullanılamıyor: çıkarılmış ya da başka bir programda açık olabilir": ["The audio device isn't available: it may be unplugged or in use by another program", "Das Audiogerät ist nicht verfügbar: Es wurde vielleicht entfernt oder wird von einem anderen Programm benutzt", "Аудиоустройство недоступно: возможно, оно отключено или занято другой программой", "音频设备不可用：可能已拔出或正被其他程序占用"],
    "Ses cihazları açılamadı": ["Couldn't open audio devices", "Audiogeräte konnten nicht geöffnet werden", "Не удалось открыть аудиоустройства", "无法打开音频设备"],
    "Mesaj çok uzun (en fazla {0} karakter).": ["Message is too long (max {0} characters).", "Nachricht ist zu lang (höchstens {0} Zeichen).", "Сообщение слишком длинное (не более {0} символов).", "消息太长（最多 {0} 个字符）。"],
    "Dosya açılamadı: {0}": ["Couldn't open the file: {0}", "Datei konnte nicht geöffnet werden: {0}", "Не удалось открыть файл: {0}", "无法打开文件：{0}"],
    "Klasör gönderilemez; önce sıkıştır (zip).": ["Folders can't be sent; compress them first (zip).", "Ordner können nicht gesendet werden; zuerst komprimieren (zip).", "Папки отправлять нельзя; сначала заархивируй (zip).", "无法发送文件夹；请先压缩（zip）。"],
    "Dosya çok büyük (en fazla {0} GB).": ["File is too large (max {0} GB).", "Datei ist zu groß (höchstens {0} GB).", "Файл слишком большой (не более {0} ГБ).", "文件太大（最大 {0} GB）。"],
    "Dosya okunamadı: {0}": ["Couldn't read the file: {0}", "Datei konnte nicht gelesen werden: {0}", "Не удалось прочитать файл: {0}", "无法读取文件：{0}"],
    "Gönderen dosyayı artık paylaşmıyor.": ["The sender is no longer sharing the file.", "Der Absender teilt die Datei nicht mehr.", "Отправитель больше не делится файлом.", "发送者已不再共享此文件。"],
    "Dosya bulunamadı": ["File not found", "Datei nicht gefunden", "Файл не найден", "找不到文件"],
    "İndirme klasörü açılamadı: {0}": ["Couldn't open the download folder: {0}", "Download-Ordner konnte nicht geöffnet werden: {0}", "Не удалось открыть папку загрузок: {0}", "无法打开下载文件夹：{0}"],
    "Dosya oluşturulamadı: {0}": ["Couldn't create the file: {0}", "Datei konnte nicht erstellt werden: {0}", "Не удалось создать файл: {0}", "无法创建文件：{0}"],
    "Diskte yer yok: {0}": ["Not enough disk space: {0}", "Nicht genug Speicherplatz: {0}", "Недостаточно места на диске: {0}", "磁盘空间不足：{0}"],
    "Gönderen yanıt vermiyor (odadan ayrılmış olabilir).": ["The sender isn't responding (they may have left the room).", "Der Absender antwortet nicht (hat den Raum vielleicht verlassen).", "Отправитель не отвечает (возможно, покинул комнату).", "发送者没有响应（可能已离开房间）。"],
    "Dosya bozuk geldi (doğrulama tutmadı). Yeniden indirmeyi dene.": ["The file arrived corrupted (verification failed). Try downloading again.", "Die Datei kam beschädigt an (Prüfung fehlgeschlagen). Versuche es erneut.", "Файл пришёл повреждённым (проверка не прошла). Попробуй скачать снова.", "收到的文件已损坏（校验未通过）。请重新下载。"],
    "Kişi {0}": ["Person {0}", "Person {0}", "Участник {0}", "成员 {0}"],
    "Port {0} açılamadı: {1}": ["Couldn't open port {0}: {1}", "Port {0} konnte nicht geöffnet werden: {1}", "Не удалось открыть порт {0}: {1}", "无法打开端口 {0}：{1}"],
    "UDP portu açılamadı: {0}": ["Couldn't open a UDP port: {0}", "UDP-Port konnte nicht geöffnet werden: {0}", "Не удалось открыть UDP-порт: {0}", "无法打开 UDP 端口：{0}"],
    "Çözülemeyen paket geldi ({0}) — parolalar farklı olabilir.": ["Received a packet that couldn't be decrypted ({0}) — the passwords may differ.", "Ein Paket konnte nicht entschlüsselt werden ({0}) — die Passwörter unterscheiden sich vielleicht.", "Пришёл пакет, который не удалось расшифровать ({0}) — возможно, пароли разные.", "收到无法解密的数据包（{0}），双方密码可能不同。"],
    "{0}: şifreleme ayarı uyuşmuyor (iki tarafta da parola olmalı ya da hiçbirinde olmamalı).": ["{0}: encryption settings don't match (both sides need a password, or neither).", "{0}: Verschlüsselungseinstellungen passen nicht (beide Seiten brauchen ein Passwort oder keine).", "{0}: настройки шифрования не совпадают (пароль должен быть у обеих сторон или ни у одной).", "{0}：加密设置不一致（双方都要有密码，或都没有）。"],
    // Tor
    "Oda kilitli: odayı kuran kişi yeni gelenleri almıyor. 15 sn sonra yeniden denenecek…": ["The room is locked: its creator isn't letting anyone new in. Retrying in 15 s…", "Der Raum ist gesperrt: Der Ersteller lässt niemand Neues herein. Neuer Versuch in 15 s…", "Комната заперта: создатель не впускает новых участников. Повтор через 15 с…", "房间已锁定：创建者暂不接纳新的人。15 秒后重试…"],
    "Oda dolu ({0}/{1} kişi). 15 sn sonra yeniden denenecek…": ["The room is full ({0}/{1} people). Retrying in 15 s…", "Der Raum ist voll ({0}/{1} Personen). Neuer Versuch in 15 s…", "Комната заполнена ({0}/{1} человек). Повтор через 15 с…", "房间已满（{0}/{1} 人）。15 秒后重试…"],
    "Odaya girilemedi. 15 sn sonra yeniden denenecek…": ["Couldn't enter the room. Retrying in 15 s…", "Der Raum konnte nicht betreten werden. Neuer Versuch in 15 s…", "Не удалось войти в комнату. Повтор через 15 с…", "无法进入房间。15 秒后重试…"],
    "Geçici Tor klasörü: {0}": ["Temporary Tor folder: {0}", "Temporärer Tor-Ordner: {0}", "Временная папка Tor: {0}", "临时 Tor 文件夹：{0}"],
    "Tor iş parçacıkları: {0}": ["Tor threads: {0}", "Tor-Threads: {0}", "Потоки Tor: {0}", "Tor 线程：{0}"],
    "Tor ağına bağlanılıyor…": ["Connecting to the Tor network…", "Verbinde mit dem Tor-Netzwerk…", "Подключение к сети Tor…", "正在连接 Tor 网络…"],
    "Tor ağına bağlanılıyor… %{0}": ["Connecting to the Tor network… {0}%", "Verbinde mit dem Tor-Netzwerk… {0} %", "Подключение к сети Tor… {0}%", "正在连接 Tor 网络… {0}%"],
    "Tor hatası: {0}": ["Tor error: {0}", "Tor-Fehler: {0}", "Ошибка Tor: {0}", "Tor 错误：{0}"],
    "Tor ayarı: {0}": ["Tor settings: {0}", "Tor-Einstellungen: {0}", "Настройки Tor: {0}", "Tor 设置：{0}"],
    "Tor ağına bağlanılamadı ({0}). Bu ağda Tor engelli olabilir.": ["Couldn't connect to the Tor network ({0}). Tor may be blocked on this network.", "Keine Verbindung zum Tor-Netzwerk ({0}). Tor ist in diesem Netzwerk vielleicht gesperrt.", "Не удалось подключиться к сети Tor ({0}). Возможно, Tor заблокирован в этой сети.", "无法连接 Tor 网络（{0}）。此网络可能屏蔽了 Tor。"],
    "Bu ad ve parolayla açık bir oda var mı diye bakılıyor…": ["Checking whether a room with this name and password is already open…", "Es wird geprüft, ob schon ein Raum mit diesem Namen und Passwort offen ist…", "Проверяем, нет ли уже открытой комнаты с таким названием и паролем…", "正在检查是否已有使用此名称和密码的房间…"],
    "Oda Tor'da açılıyor (gizli adres yayınlanıyor)…": ["Opening the room on Tor (publishing the hidden address)…", "Raum wird in Tor geöffnet (versteckte Adresse wird veröffentlicht)…", "Комната открывается в Tor (публикуется скрытый адрес)…", "正在 Tor 上开启房间（正在发布隐藏地址）…"],
    "Oda Tor'da açılıyor…": ["Opening the room on Tor…", "Raum wird in Tor geöffnet…", "Комната открывается в Tor…", "正在 Tor 上开启房间…"],
    "Gizli hizmet ayarı: {0}": ["Hidden service settings: {0}", "Einstellungen des versteckten Dienstes: {0}", "Настройки скрытого сервиса: {0}", "隐藏服务设置：{0}"],
    "Gizli hizmet açılamadı: {0}": ["Couldn't start the hidden service: {0}", "Versteckter Dienst konnte nicht gestartet werden: {0}", "Не удалось запустить скрытый сервис: {0}", "无法启动隐藏服务：{0}"],
    "Gizli hizmet kapalı": ["Hidden service is off", "Versteckter Dienst ist aus", "Скрытый сервис выключен", "隐藏服务已关闭"],
    "Oda Tor'da açık. Arkadaşların aynı oda adı ve parolayla Ghost'ta katılabilir.": ["The room is open on Tor. Your friends can join in Ghost mode with the same room name and password.", "Der Raum ist in Tor geöffnet. Deine Freunde können im Ghost-Modus mit demselben Raumnamen und Passwort beitreten.", "Комната открыта в Tor. Друзья могут войти в режиме Ghost с тем же названием и паролем.", "房间已在 Tor 上开启。朋友可以用相同的房间名和密码在 Ghost 模式下加入。"],
    "Oda Tor'da açık (bağlantı zayıf).": ["The room is open on Tor (weak connection).", "Der Raum ist in Tor geöffnet (schwache Verbindung).", "Комната открыта в Tor (слабое соединение).", "房间已在 Tor 上开启（连接较弱）。"],
    "Tor bağlantısı toparlanıyor…": ["Tor connection is recovering…", "Tor-Verbindung wird wiederhergestellt…", "Соединение Tor восстанавливается…", "Tor 连接正在恢复…"],
    "Oda Tor'da açılamadı. İnternetini kontrol et.": ["Couldn't open the room on Tor. Check your internet.", "Raum konnte in Tor nicht geöffnet werden. Prüfe dein Internet.", "Не удалось открыть комнату в Tor. Проверь интернет.", "无法在 Tor 上开启房间。请检查网络。"],
    "Odaya yeniden bağlanılıyor (Tor)…": ["Reconnecting to the room (Tor)…", "Verbinde erneut mit dem Raum (Tor)…", "Повторное подключение к комнате (Tor)…", "正在重新连接房间 (Tor)…"],
    "Odaya Tor üzerinden bağlanılıyor…": ["Joining the room via Tor…", "Raum wird über Tor betreten…", "Подключение к комнате через Tor…", "正在通过 Tor 连接房间…"],
    "Odayı kuran kişiyle bağlantı koptu. Yeniden deneniyor…": ["Lost connection to the room's creator. Retrying…", "Verbindung zum Ersteller des Raums unterbrochen. Neuer Versuch…", "Связь с создателем комнаты потеряна. Повторная попытка…", "与房间创建者的连接已断开。正在重试…"],
    "Oda bulunamadı: odayı kuran kişi henüz açmamış olabilir (ya da ad/parola farklı). 15 sn sonra yeniden denenecek…": ["Room not found: its creator may not have opened it yet (or the name/password differs). Retrying in 15 s…", "Raum nicht gefunden: Der Ersteller hat ihn vielleicht noch nicht geöffnet (oder Name/Passwort weichen ab). Neuer Versuch in 15 s…", "Комната не найдена: создатель, возможно, ещё не открыл её (или название/пароль другие). Повтор через 15 с…", "找不到房间：创建者可能尚未开启（或名称/密码不同）。15 秒后重试…"],
    "Odaya Tor üzerinden bağlandın. IP adresin kimseye görünmüyor.": ["You joined the room via Tor. Your IP address is hidden from everyone.", "Du bist dem Raum über Tor beigetreten. Deine IP-Adresse sieht niemand.", "Ты в комнате через Tor. Твой IP-адрес никому не виден.", "你已通过 Tor 进入房间。没有人能看到你的 IP 地址。"],
    // Ekran yakalama / kodlayıcı
    "Bu Windows sürümü ekran yakalamayı desteklemiyor (Windows 10 1903 ya da üstü gerekir).": ["This Windows version doesn't support screen capture (Windows 10 1903 or later is required).", "Diese Windows-Version unterstützt keine Bildschirmaufnahme (Windows 10 1903 oder neuer nötig).", "Эта версия Windows не поддерживает захват экрана (нужна Windows 10 1903 или новее).", "此 Windows 版本不支持屏幕捕获（需要 Windows 10 1903 或更高版本）。"],
    "Ekran seçilemedi": ["Couldn't select the screen", "Bildschirm konnte nicht ausgewählt werden", "Не удалось выбрать экран", "无法选择屏幕"],
    "Yakalama başlatılamadı": ["Couldn't start capture", "Aufnahme konnte nicht gestartet werden", "Не удалось начать захват", "无法开始捕获"],
    "Bu bilgisayarda donanım H.264 kodlayıcı bulunamadı (ekran kartı sürücüsünü güncellemeyi dene).": ["No hardware H.264 encoder found on this computer (try updating the graphics driver).", "Auf diesem Computer wurde kein Hardware-H.264-Encoder gefunden (aktualisiere den Grafiktreiber).", "На этом компьютере не найден аппаратный кодировщик H.264 (попробуй обновить драйвер видеокарты).", "这台电脑上找不到硬件 H.264 编码器（请尝试更新显卡驱动）。"],
    "{0} için donanım {1} kodlayıcı yok": ["No hardware {1} encoder for {0}", "Kein Hardware-{1}-Encoder für {0}", "Нет аппаратного кодировщика {1} для {0}", "{0} 没有硬件 {1} 编码器"],
    "Kodlayıcı açılamadı": ["Couldn't open the encoder", "Encoder konnte nicht geöffnet werden", "Не удалось открыть кодировщик", "无法打开编码器"],
    "Kodlayıcıya ekran kartı bağlanamadı": ["Couldn't attach the graphics card to the encoder", "Grafikkarte konnte nicht an den Encoder gebunden werden", "Не удалось подключить видеокарту к кодировщику", "无法将显卡连接到编码器"],
    "Kodlayıcı {0}×{1} {2} FPS'yi desteklemiyor": ["The encoder doesn't support {0}×{1} at {2} FPS", "Der Encoder unterstützt {0}×{1} mit {2} FPS nicht", "Кодировщик не поддерживает {0}×{1} при {2} FPS", "编码器不支持 {0}×{1} {2} FPS"],
    "Kodlayıcı NV12 girdiyi kabul etmiyor": ["The encoder doesn't accept NV12 input", "Der Encoder akzeptiert keine NV12-Eingabe", "Кодировщик не принимает вход NV12", "编码器不接受 NV12 输入"],
    "Kodlayıcı başlatılamadı": ["Couldn't start the encoder", "Encoder konnte nicht gestartet werden", "Не удалось запустить кодировщик", "无法启动编码器"],
    "Kodlayıcı hatası ({0})": ["Encoder error ({0})", "Encoder-Fehler ({0})", "Ошибка кодировщика ({0})", "编码器错误（{0}）"],
    "Kodlayıcıya kare verilemedi": ["Couldn't pass a frame to the encoder", "Bild konnte nicht an den Encoder übergeben werden", "Не удалось передать кадр кодировщику", "无法向编码器传送画面"],
    "ekran kartı": ["graphics card", "Grafikkarte", "видеокарта", "显卡"],
    "işlemci": ["CPU", "Prozessor", "процессор", "处理器"],
    "Ekran kartı": ["Graphics card", "Grafikkarte", "Видеокарта", "显卡"],
    "Ekran kartı bulunamadı": ["Graphics card not found", "Grafikkarte nicht gefunden", "Видеокарта не найдена", "找不到显卡"],
    "Direct3D 11 aygıtı açılamadı": ["Couldn't open the Direct3D 11 device", "Direct3D-11-Gerät konnte nicht geöffnet werden", "Не удалось открыть устройство Direct3D 11", "无法打开 Direct3D 11 设备"],
    "Bilgisayar sesi yakalanamıyor (Windows 10 2004 ya da üstü gerekir)": ["Can't capture computer audio (Windows 10 2004 or later is required)", "Computerton kann nicht aufgenommen werden (Windows 10 2004 oder neuer nötig)", "Не удаётся захватить звук компьютера (нужна Windows 10 2004 или новее)", "无法捕获电脑声音（需要 Windows 10 2004 或更高版本）"],
    "Bilgisayar sesi: Windows yanıt vermedi": ["Computer audio: Windows didn't respond", "Computerton: Windows hat nicht geantwortet", "Звук компьютера: Windows не ответила", "电脑声音：Windows 没有响应"],
    "Bilgisayar sesi başlatılamadı": ["Couldn't start computer audio", "Computerton konnte nicht gestartet werden", "Не удалось запустить захват звука компьютера", "无法启动电脑声音"],
    "Ekran bulunamadı": ["Screen not found", "Bildschirm nicht gefunden", "Экран не найден", "找不到屏幕"],
    "Ekran yayını başlatılamadı": ["Couldn't start screen sharing", "Bildschirmübertragung konnte nicht gestartet werden", "Не удалось начать показ экрана", "无法开始屏幕共享"],
    // Sohbet geçmişi, veri dosyası, dışa/içe aktarma, yok etme
    "Buluşma Noktası ve Oda Kur": ["Meeting Point and Create Room", "Treffpunkt und Raum erstellen", "Место встречи и созданные комнаты", "集合点和创建的房间"],
    "Sohbet geçmişi": ["Chat history", "Chatverlauf", "История чата", "聊天记录"],
    "Sohbet geçmişini kaydet": ["Save chat history", "Chatverlauf speichern", "Сохранять историю чата", "保存聊天记录"],
    "Yalnızca bu cihazda, şifreli durur. Ghost sohbetleri hiçbir zaman kaydedilmez": ["Kept only on this device, encrypted. Ghost chats are never saved", "Bleibt nur auf diesem Gerät, verschlüsselt. Ghost-Chats werden nie gespeichert", "Хранится только на этом устройстве в зашифрованном виде. Чаты Ghost никогда не сохраняются", "仅加密保存在此设备上。Ghost 聊天永远不会保存"],
    "Dosya ve görselleri de sakla": ["Also keep files and images", "Auch Dateien und Bilder aufbewahren", "Хранить также файлы и изображения", "同时保存文件和图片"],
    "Geçmişe şifreli birer kopyası konur (200 MB'a kadar olanların)": ["An encrypted copy is added to the history (files up to 200 MB)", "Eine verschlüsselte Kopie kommt in den Verlauf (Dateien bis 200 MB)", "В историю кладётся зашифрованная копия (файлы до 200 МБ)", "在聊天记录中存入加密副本（不超过 200 MB 的文件）"],
    "Saklama süresi": ["Keep for", "Aufbewahren für", "Срок хранения", "保存时长"],
    "Süresiz": ["Forever", "Unbegrenzt", "Бессрочно", "永久"],
    "{0} gün": ["{0} days", "{0} Tage", "{0} дн.", "{0} 天"],
    "Geçmişi aç": ["Open history", "Verlauf öffnen", "Открыть историю", "打开聊天记录"],
    "Geçmişi aç ({0})": ["Open history ({0})", "Verlauf öffnen ({0})", "Открыть историю ({0})", "打开聊天记录（{0}）"],
    "Verilerin": ["Your data", "Deine Daten", "Твои данные", "你的数据"],
    "Adın, görselin, ayarların, ekiplerin ve anahtarların bu şifreli dosyada durur. Uygulamayı taşırsan dosyayı da yanında taşı:": ["Your name, picture, settings, teams and keys are kept in this encrypted file. If you move the app, move the file with it:", "Dein Name, Bild, deine Einstellungen, Teams und Schlüssel liegen in dieser verschlüsselten Datei. Verschiebst du die App, nimm die Datei mit:", "Имя, картинка, настройки, команды и ключи хранятся в этом зашифрованном файле. Если переносишь приложение, перенеси и файл:", "你的名字、头像、设置、团队和密钥都保存在这个加密文件中。移动应用时请一并移动此文件："],
    "Dışa aktar": ["Export", "Exportieren", "Экспорт", "导出"],
    "İçe aktar": ["Import", "Importieren", "Импорт", "导入"],
    "Varlığını Yok Et": ["Destroy Your Existence", "Deine Existenz auslöschen", "Уничтожить все следы", "抹除你的存在"],
    "Bütün bilgilerin parolayla şifrelenip tek bir dosyaya konur. Başka bir cihazda \"İçe aktar\" ile açılır.": ["All your data is encrypted with a password and put into a single file. Open it on another device with \"Import\".", "Alle deine Daten werden mit einem Passwort verschlüsselt und in einer einzigen Datei gespeichert. Auf einem anderen Gerät öffnest du sie mit \"Importieren\".", "Все твои данные шифруются паролем и сохраняются в один файл. На другом устройстве он открывается через \"Импорт\".", "你的所有数据会用密码加密后存入一个文件。在另一台设备上用“导入”打开。"],
    "Bu dosya senin GOS kimliğindir: dosyayı ve parolasını bilen biri ekiplerinde senin yerine geçebilir. Parolayı unutursan dosya açılamaz. AI ses modelleri dosyaya girmez.": ["This file is your GOS identity: anyone with the file and its password can act as you in your teams. If you forget the password, the file can't be opened. AI voice models aren't included.", "Diese Datei ist deine GOS-Identität: Wer die Datei und ihr Passwort hat, kann sich in deinen Teams als du ausgeben. Vergisst du das Passwort, lässt sich die Datei nicht öffnen. KI-Stimmmodelle sind nicht enthalten.", "Этот файл — твоя личность в GOS: тот, у кого есть файл и пароль, сможет выдавать себя за тебя в командах. Если забудешь пароль, файл не открыть. Модели ИИ-голосов в файл не входят.", "此文件就是你的 GOS 身份：拥有文件及其密码的人可以在团队中冒充你。忘记密码后文件将无法打开。文件不包含 AI 声音模型。"],
    "Yedek parolası (en az 8 karakter)": ["Backup password (at least 8 characters)", "Passwort der Sicherung (mindestens 8 Zeichen)", "Пароль копии (не менее 8 символов)", "备份密码（至少 8 个字符）"],
    "Parola, bir kez daha": ["Password, once more", "Passwort, noch einmal", "Пароль ещё раз", "再次输入密码"],
    "Kaydet": ["Save", "Speichern", "Сохранить", "保存"],
    "Yedekteki ad, ayar, ekip ve anahtarlar bu cihazdakilerin yerine geçer. Yedekte sohbet geçmişi varsa buradaki geçmiş silinip onunki gelir. GOS yeniden başlar.": ["The name, settings, teams and keys in the backup replace the ones on this device. If the backup includes chat history, the history here is deleted and replaced. GOS restarts.", "Name, Einstellungen, Teams und Schlüssel aus der Sicherung ersetzen die auf diesem Gerät. Enthält die Sicherung einen Chatverlauf, wird der hiesige gelöscht und ersetzt. GOS startet neu.", "Имя, настройки, команды и ключи из копии заменят те, что на этом устройстве. Если в копии есть история чата, здешняя будет удалена и заменена. GOS перезапустится.", "备份中的名字、设置、团队和密钥将替换此设备上的内容。如果备份包含聊天记录，这里的记录会被删除并替换。GOS 将重启。"],
    "Aynı kimliği iki cihazda aynı anda kullanma: ekiptekiler durumunu karışık görür ve çağrılar kaybolabilir.": ["Don't use the same identity on two devices at once: your team would see a mixed-up status and calls could get lost.", "Verwende dieselbe Identität nicht gleichzeitig auf zwei Geräten: Dein Team sähe einen widersprüchlichen Status und Anrufe könnten verloren gehen.", "Не используй одну личность на двух устройствах одновременно: команда увидит путаный статус, а вызовы могут теряться.", "请勿在两台设备上同时使用同一身份：团队成员会看到混乱的状态，来电也可能丢失。"],
    "Yedek parolası": ["Backup password", "Passwort der Sicherung", "Пароль копии", "备份密码"],
    "İçe aktar ve yeniden başlat": ["Import and restart", "Importieren und neu starten", "Импортировать и перезапустить", "导入并重启"],
    "Bu cihazdaki bütün GOS bilgilerin geri getirilemeyecek biçimde silinir ve GOS kapanır:": ["All your GOS data on this device is deleted beyond recovery and GOS closes:", "Alle deine GOS-Daten auf diesem Gerät werden unwiederbringlich gelöscht und GOS wird geschlossen:", "Все твои данные GOS на этом устройстве удаляются без возможности восстановления, и GOS закрывается:", "此设备上你的所有 GOS 数据将被不可恢复地删除，然后 GOS 会关闭："],
    "Adın, görselin, ayarların, kimliğin ve bütün anahtarların": ["Your name, picture, settings, identity and all your keys", "Dein Name, Bild, deine Einstellungen, deine Identität und alle Schlüssel", "Имя, картинка, настройки, личность и все ключи", "你的名字、头像、设置、身份和全部密钥"],
    "Sohbet geçmişi ve saklanan dosyalar": ["Chat history and kept files", "Chatverlauf und aufbewahrte Dateien", "История чата и сохранённые файлы", "聊天记录和已保存的文件"],
    "Ekiplerin: hepsinden ayrılırsın, geri dönmek için yeni davet gerekir": ["Your teams: you leave all of them and need a new invite to return", "Deine Teams: Du verlässt alle und brauchst zur Rückkehr eine neue Einladung", "Команды: ты выйдешь из всех, для возвращения понадобится новое приглашение", "你的团队：你会退出所有团队，返回需要新的邀请"],
    "Adın, görselin, ayarların, ekiplerin ve anahtarların bu şifreli dosyada durur:": ["Your name, picture, settings, teams and keys are kept in this encrypted file:", "Dein Name, Bild, deine Einstellungen, Teams und Schlüssel liegen in dieser verschlüsselten Datei:", "Имя, картинка, настройки, команды и ключи хранятся в этом зашифрованном файле:", "你的名字、头像、设置、团队和密钥都保存在这个加密文件中："],
    "Oturum açılınca başlama kaydı, geçici dosyalar ve önbellek": ["The start-at-login entry, temporary files and cache", "Der Autostart-Eintrag, temporäre Dateien und der Cache", "Запись автозапуска, временные файлы и кэш", "登录时启动的条目、临时文件和缓存"],
    "Dışa aktardığın yedekler, sistem yedeklerin ve arkadaşlarının cihazlarındakiler silinmez.": ["Backups you exported, your system backups and what is on your friends' devices aren't deleted.", "Exportierte Sicherungen, deine Systemsicherungen und Daten auf den Geräten deiner Freunde werden nicht gelöscht.", "Экспортированные копии, системные резервные копии и данные на устройствах друзей не удаляются.", "你导出的备份、系统备份以及朋友设备上的内容不会被删除。"],
    "Windows ile başlama kaydı, geçici dosyalar ve önbellek": ["The start-with-Windows entry, temporary files and cache", "Der Autostart-Eintrag, temporäre Dateien und der Cache", "Запись автозапуска, временные файлы и кэш", "随 Windows 启动的条目、临时文件和缓存"],
    "Ghost modundasın, sunuculara bağlanılmaz: ekiptekiler seni listede çevrimdışı görmeyi sürdürür. Ayrıldığını görmeleri için önce Normal moda geç.": ["You're in Ghost mode, so no servers are contacted: your teams will keep seeing you listed as offline. To let them see you left, switch to Normal mode first.", "Du bist im Ghost-Modus, es werden keine Server kontaktiert: Deine Teams sehen dich weiterhin als offline in der Liste. Damit sie sehen, dass du gegangen bist, wechsle zuerst in den Normal-Modus.", "Ты в режиме Ghost, к серверам подключения нет: в командах ты останешься в списке как не в сети. Чтобы там увидели твой выход, сначала перейди в обычный режим.", "你处于 Ghost 模式，不会连接服务器：团队成员仍会在列表中看到你处于离线状态。若想让他们看到你已退出，请先切换到普通模式。"],
    "Eklediğim AI seslerini ve RVC paketini de sil": ["Also delete the AI voices I added and the RVC pack", "Auch meine hinzugefügten KI-Stimmen und das RVC-Paket löschen", "Удалить также добавленные ИИ-голоса и пакет RVC", "同时删除我添加的 AI 声音和 RVC 组件"],
    "Sohbetten inen dosyaları da sil": ["Also delete files downloaded from chats", "Auch aus Chats heruntergeladene Dateien löschen", "Удалить также файлы, скачанные из чатов", "同时删除从聊天下载的文件"],
    "İndirilenler'deki \"Ghost of 50cr4735\" klasörü": ["The \"Ghost of 50cr4735\" folder in Downloads", "Der Ordner \"Ghost of 50cr4735\" in Downloads", "Папка \"Ghost of 50cr4735\" в Загрузках", "“下载”中的“Ghost of 50cr4735”文件夹"],
    "Dışa aktardığın yedekler, Windows'un kendi yedekleri ve arkadaşlarının cihazlarındakiler silinmez.": ["Backups you exported, Windows' own backups and what is on your friends' devices aren't deleted.", "Exportierte Sicherungen, Windows-eigene Sicherungen und Daten auf den Geräten deiner Freunde werden nicht gelöscht.", "Экспортированные копии, резервные копии самой Windows и данные на устройствах друзей не удаляются.", "你导出的备份、Windows 自身的备份以及朋友设备上的内容不会被删除。"],
    "Varlığımı yok et": ["Destroy my existence", "Meine Existenz auslöschen", "Уничтожить мои следы", "抹除我的存在"],
    "Yok ediliyor": ["Destroying", "Wird vernichtet", "Уничтожение", "正在抹除"],
    "YOK ET": ["DESTROY", "VERNICHTEN", "УНИЧТОЖИТЬ", "抹除"],
    "Onaylamak için {0} yaz": ["Type {0} to confirm", "Gib zur Bestätigung {0} ein", "Для подтверждения введи {0}", "输入“{0}”以确认"],
    "Kayıtlı sohbet yok.": ["No saved chats.", "Keine gespeicherten Chats.", "Сохранённых чатов нет.", "没有已保存的聊天。"],
    "Yalnızca dosyaları sil": ["Delete files only", "Nur Dateien löschen", "Удалить только файлы", "仅删除文件"],
    "Tümünü temizle": ["Clear all", "Alles löschen", "Очистить всё", "全部清除"],
    "Tümünü sil": ["Delete all", "Alles löschen", "Удалить всё", "全部删除"],
    "Bu sohbetin geçmişini sil": ["Delete this chat's history", "Verlauf dieses Chats löschen", "Удалить историю этого чата", "删除此聊天的记录"],
    "Adın, ayarların ve ekiplerin GOS'un yanındaki şifreli dosyaya, gelen dosyalar İndirilenler'e kaydedilir. Sohbet geçmişi yalnızca sen açarsan tutulur": ["Your name, settings and teams are saved in an encrypted file next to GOS, received files in Downloads. Chat history is kept only if you turn it on", "Dein Name, deine Einstellungen und Teams werden in einer verschlüsselten Datei neben GOS gespeichert, empfangene Dateien in Downloads. Ein Chatverlauf wird nur geführt, wenn du ihn einschaltest", "Имя, настройки и команды сохраняются в зашифрованном файле рядом с GOS, полученные файлы — в Загрузках. История чата ведётся, только если ты её включишь", "你的名字、设置和团队保存在 GOS 旁边的加密文件中，收到的文件保存在“下载”中。只有你开启后才会保存聊天记录"],
    "Oda adın, kişi ses ayarların ve sohbetin bu cihaza kaydedilmez (kullanıcı adın giriş ekranında kaydedilir)": ["Your room name, per-person volume settings and chat aren't saved on this device (your username is saved on the start screen)", "Raumname, Lautstärke pro Person und Chat werden auf diesem Gerät nicht gespeichert (dein Benutzername wird auf dem Startbildschirm gespeichert)", "Название комнаты, громкость участников и чат не сохраняются на этом устройстве (имя пользователя сохраняется на начальном экране)", "房间名、每个人的音量设置和聊天内容不会保存在此设备上（用户名会在开始界面保存）"],
    "Henüz mesaj yok. Yazdıkların, gönderdiğin görseller ve dosyalar yalnızca bu görüşmedekilere gider; sunucuda saklanmaz. Sohbet geçmişini açmış olanların kendi cihazında kalır.": ["No messages yet. What you write and the images and files you send go only to people in this call; nothing is stored on a server. People who turned on chat history keep them on their own devices.", "Noch keine Nachrichten. Was du schreibst, sowie gesendete Bilder und Dateien gehen nur an die Personen in diesem Gespräch; auf einem Server wird nichts gespeichert. Wer den Chatverlauf eingeschaltet hat, behält sie auf dem eigenen Gerät.", "Сообщений пока нет. Всё, что ты пишешь, а также изображения и файлы получают только участники этого звонка; на сервере ничего не хранится. У тех, кто включил историю чата, они остаются на их устройстве.", "还没有消息。你写的内容以及发送的图片和文件只会发给本次通话中的人，不会存储在服务器上。开启了聊天记录的人会在自己的设备上保留它们。"],
    "Ekiplerin": ["Your teams", "Deine Teams", "Твои команды", "你的团队"],
    "Bağlanılıyor…": ["Connecting…", "Wird verbunden…", "Подключение…", "正在连接…"],
    "{0} kişi görüşmede": ["{0} in a call", "{0} im Gespräch", "В звонке: {0}", "{0} 人正在通话"],
    "Bire bir": ["One-to-one", "Zu zweit", "Один на один", "一对一"],
    "Bağlantı kodu görüşmeleri": ["Connection code calls", "Gespräche per Verbindungscode", "Звонки по коду подключения", "连接码通话"],
    "{0} mesaj": ["{0} messages", "{0} Nachrichten", "Сообщений: {0}", "{0} 条消息"],
    "kopyası saklanmadı": ["no copy was kept", "keine Kopie aufbewahrt", "копия не сохранена", "未保存副本"],
    "Farklı kaydet": ["Save as", "Speichern unter", "Сохранить как", "另存为"],
    "Dosya kaydedildi.": ["File saved.", "Datei gespeichert.", "Файл сохранён.", "文件已保存。"],
    "Daha eski mesajlar": ["Older messages", "Ältere Nachrichten", "Более старые сообщения", "更早的消息"],
    "Sohbet bu cihaza kaydediliyor": ["This chat is being saved on this device", "Dieser Chat wird auf diesem Gerät gespeichert", "Чат сохраняется на этом устройстве", "此聊天正保存在此设备上"],
    "Önceki mesajlar gösteriliyor": ["Showing earlier messages", "Frühere Nachrichten werden angezeigt", "Показаны предыдущие сообщения", "正在显示之前的消息"],
    "Bu görüşme": ["This call", "Dieses Gespräch", "Этот звонок", "本次通话"],
    "Bu sohbetin geçmişi silinsin mi?": ["Delete this chat's history?", "Verlauf dieses Chats löschen?", "Удалить историю этого чата?", "删除此聊天的记录？"],
    "Bu konuşmanın bu cihazdaki kayıtlı mesajları ve dosya kopyaları silinir. Geri alınamaz; karşıdakilerin kayıtlarını etkilemez.": ["The saved messages and file copies of this conversation on this device are deleted. This can't be undone; it doesn't affect what others have saved.", "Die gespeicherten Nachrichten und Dateikopien dieser Unterhaltung auf diesem Gerät werden gelöscht. Das lässt sich nicht rückgängig machen; Gespeichertes bei anderen bleibt unberührt.", "Сохранённые на этом устройстве сообщения и копии файлов этой беседы будут удалены. Отменить нельзя; записи собеседников это не затронет.", "此对话在此设备上保存的消息和文件副本将被删除。此操作无法撤销，也不会影响对方保存的记录。"],
    "Sil": ["Delete", "Löschen", "Удалить", "删除"],
    "Tamam": ["OK", "OK", "ОК", "确定"],
    "Sohbet geçmişi silindi.": ["Chat history deleted.", "Chatverlauf gelöscht.", "История чата удалена.", "聊天记录已删除。"],
    "Eski mesajlar silinsin mi?": ["Delete old messages?", "Alte Nachrichten löschen?", "Удалить старые сообщения?", "删除旧消息？"],
    "{0} günden eski kayıtlı mesajlar ve dosyaları şimdi silinir. Geri alınamaz.": ["Saved messages older than {0} days and their files are deleted now. This can't be undone.", "Gespeicherte Nachrichten, die älter als {0} Tage sind, und ihre Dateien werden jetzt gelöscht. Das lässt sich nicht rückgängig machen.", "Сохранённые сообщения старше {0} дн. и их файлы будут удалены сейчас. Отменить нельзя.", "超过 {0} 天的已保存消息及其文件将立即删除。此操作无法撤销。"],
    "Saklanan dosyalar silinsin mi?": ["Delete the kept files?", "Aufbewahrte Dateien löschen?", "Удалить сохранённые файлы?", "删除已保存的文件？"],
    "Geçmişteki bütün dosya ve görsel kopyaları silinir, mesajlar kalır. İndirilenler klasöründeki dosyalara dokunulmaz.": ["All file and image copies in the history are deleted; messages stay. Files in the Downloads folder aren't touched.", "Alle Datei- und Bildkopien im Verlauf werden gelöscht, Nachrichten bleiben. Dateien im Ordner Downloads bleiben unberührt.", "Все копии файлов и изображений в истории удаляются, сообщения остаются. Файлы в папке «Загрузки» не затрагиваются.", "聊天记录中的所有文件和图片副本将被删除，消息会保留。“下载”文件夹中的文件不受影响。"],
    "Bütün sohbet geçmişi silinsin mi?": ["Delete all chat history?", "Gesamten Chatverlauf löschen?", "Удалить всю историю чата?", "删除全部聊天记录？"],
    "Bütün konuşmaların kayıtlı mesajları ve dosya kopyaları bu cihazdan silinir. Geri alınamaz.": ["The saved messages and file copies of all conversations are deleted from this device. This can't be undone.", "Die gespeicherten Nachrichten und Dateikopien aller Unterhaltungen werden von diesem Gerät gelöscht. Das lässt sich nicht rückgängig machen.", "Сохранённые сообщения и копии файлов всех бесед будут удалены с этого устройства. Отменить нельзя.", "所有对话已保存的消息和文件副本将从此设备上删除。此操作无法撤销。"],
    "Saklanan dosyalar silindi.": ["Kept files deleted.", "Aufbewahrte Dateien gelöscht.", "Сохранённые файлы удалены.", "已保存的文件已删除。"],
    "Parola en az {0} karakter olmalı": ["The password must be at least {0} characters", "Das Passwort muss mindestens {0} Zeichen haben", "Пароль должен быть не короче {0} символов", "密码至少需要 {0} 个字符"],
    "Parolalar aynı değil": ["The passwords don't match", "Die Passwörter stimmen nicht überein", "Пароли не совпадают", "两次输入的密码不一致"],
    "Yedek kaydedildi. Parolayı unutma: onsuz açılamaz.": ["Backup saved. Don't forget the password: it can't be opened without it.", "Sicherung gespeichert. Vergiss das Passwort nicht: Ohne es lässt sie sich nicht öffnen.", "Копия сохранена. Не забудь пароль: без него её не открыть.", "备份已保存。请牢记密码：没有密码无法打开。"],
    "Bilgilerin geldi, GOS yeniden başlıyor…": ["Your data is here, GOS is restarting…", "Deine Daten sind da, GOS startet neu…", "Данные загружены, GOS перезапускается…", "数据已导入，GOS 正在重启…"],
    "Parola yanlış ya da dosya bozuk": ["Wrong password, or the file is corrupt", "Falsches Passwort oder beschädigte Datei", "Неверный пароль или файл повреждён", "密码错误或文件已损坏"],
    "Bu bir GOS yedeği değil": ["This isn't a GOS backup", "Das ist keine GOS-Sicherung", "Это не копия GOS", "这不是 GOS 备份"],
    "Bu, GOS'un kendi veri dosyası; yalnızca oluşturulduğu Windows hesabında açılır. Öteki cihazda \"Dışa aktar\" ile bir yedek oluşturup onu seç.": ["This is GOS's own data file; it only opens in the Windows account that created it. Use \"Export\" on the other device to create a backup and choose that.", "Das ist die eigene Datendatei von GOS; sie öffnet sich nur in dem Windows-Konto, in dem sie erstellt wurde. Erstelle auf dem anderen Gerät mit \"Exportieren\" eine Sicherung und wähle diese.", "Это собственный файл данных GOS; он открывается только в той учётной записи Windows, где создан. Сделай на другом устройстве копию через \"Экспорт\" и выбери её.", "这是 GOS 自己的数据文件，只能在创建它的 Windows 账户中打开。请在另一台设备上用“导出”创建备份，然后选择该备份。"],
    "Bu yedek okunamadı (GOS'un daha yeni bir sürümüyle oluşturulmuş olabilir)": ["Couldn't read this backup (it may have been made with a newer version of GOS)", "Diese Sicherung konnte nicht gelesen werden (vielleicht stammt sie aus einer neueren GOS-Version)", "Не удалось прочитать копию (возможно, она создана более новой версией GOS)", "无法读取此备份（可能由更新版本的 GOS 创建）"],
    "Bu ad GOS'un kendi veri dosyasına ait; başka bir ad seç": ["This name belongs to GOS's own data file; choose another name", "Dieser Name gehört der Datendatei von GOS; wähle einen anderen", "Это имя занято файлом данных GOS; выбери другое", "此名称属于 GOS 自己的数据文件；请换一个名称"],
    "Önce bir yedek dosyası seç": ["Choose a backup file first", "Wähle zuerst eine Sicherungsdatei", "Сначала выбери файл копии", "请先选择备份文件"],
    "Önce görüşmeyi bitir": ["End the call first", "Beende zuerst das Gespräch", "Сначала заверши звонок", "请先结束通话"],
    "Sohbet geçmişi yerine konamadı: {0}": ["Couldn't put the chat history in place: {0}", "Der Chatverlauf konnte nicht übernommen werden: {0}", "Не удалось перенести историю чата: {0}", "无法还原聊天记录：{0}"],
    "GOS-data.gos bu kullanıcı hesabında açılamadı ve kenara alındı; GOS boş bir dosyayla başladı. Başka bir cihazdan taşımak için orada \"Dışa aktar\"ı kullan.": ["GOS-data.gos couldn't be opened in this user account and was set aside; GOS started with an empty file. To move from another device, use \"Export\" there.", "GOS-data.gos ließ sich in diesem Benutzerkonto nicht öffnen und wurde beiseitegelegt; GOS ist mit einer leeren Datei gestartet. Um von einem anderen Gerät umzuziehen, nutze dort \"Exportieren\".", "GOS-data.gos не удалось открыть в этой учётной записи, файл отложен; GOS начал с пустого. Чтобы перенести данные с другого устройства, используй там \"Экспорт\".", "无法在此用户账户中打开 GOS-data.gos，该文件已被移到一旁；GOS 以空文件启动。若要从另一台设备迁移，请在那台设备上使用“导出”。"],
    "GOS-data.gos bu Windows hesabında açılamadı ve kenara alındı; GOS boş bir dosyayla başladı. Başka bir cihazdan taşımak için orada \"Dışa aktar\"ı kullan.": ["GOS-data.gos couldn't be opened in this Windows account and was set aside; GOS started with an empty file. To move from another device, use \"Export\" there.", "GOS-data.gos ließ sich in diesem Windows-Konto nicht öffnen und wurde beiseitegelegt; GOS ist mit einer leeren Datei gestartet. Um von einem anderen Gerät umzuziehen, nutze dort \"Exportieren\".", "GOS-data.gos не удалось открыть в этой учётной записи Windows, файл отложен; GOS начал с пустого. Чтобы перенести данные с другого устройства, используй там \"Экспорт\".", "无法在此 Windows 账户中打开 GOS-data.gos，该文件已被移到一旁；GOS 以空文件启动。若要从另一台设备迁移，请在那台设备上使用“导出”。"],
    "Bilgilerin kaydedilemiyor: veri dosyası açılamadı": ["Your data can't be saved: couldn't open the data file", "Deine Daten können nicht gespeichert werden: Die Datendatei ließ sich nicht öffnen", "Данные не сохраняются: не удалось открыть файл данных", "无法保存你的数据：数据文件打不开"],
    "Veri dosyan açılamadı (GOS'un ikinci bir kopyası ya da başka bir program kullanıyor olabilir). Bilgilerin duruyor ama şimdi yapacağın değişiklikler kaydedilmez; GOS'u kapatıp yeniden aç.": ["Your data file couldn't be opened (a second copy of GOS or another program may be using it). Your data is still there, but changes you make now won't be saved; close GOS and open it again.", "Deine Datendatei ließ sich nicht öffnen (vielleicht verwendet sie eine zweite GOS-Kopie oder ein anderes Programm). Deine Daten sind noch da, aber jetzige Änderungen werden nicht gespeichert; schließe GOS und öffne es neu.", "Не удалось открыть файл данных (возможно, его использует вторая копия GOS или другая программа). Данные на месте, но сделанные сейчас изменения не сохранятся; закрой GOS и открой снова.", "无法打开你的数据文件（可能正被另一个 GOS 或其他程序使用）。你的数据仍在，但现在所做的更改不会保存；请关闭 GOS 后重新打开。"],
    "Konuşma bulunamadı": ["Conversation not found", "Unterhaltung nicht gefunden", "Беседа не найдена", "找不到对话"],
    "Bazı dosyalar silinemedi; GOS'u yeniden açıp tekrar dene": ["Some files couldn't be deleted; restart GOS and try again", "Einige Dateien konnten nicht gelöscht werden; starte GOS neu und versuche es noch einmal", "Некоторые файлы не удалось удалить; перезапусти GOS и попробуй снова", "部分文件无法删除；请重启 GOS 后重试"],
    "Dosyanın kopyası artık yok": ["The file's copy no longer exists", "Die Kopie der Datei gibt es nicht mehr", "Копии файла больше нет", "文件副本已不存在"],
    "Dosyanın kopyası bozuk": ["The file's copy is corrupt", "Die Kopie der Datei ist beschädigt", "Копия файла повреждена", "文件副本已损坏"],
  };

  // İçinde biçim (<b> vb.) olan cümleler: bütün olarak çevrilir (data-i18n).
  const H = {
    "IP adresini gizlemek istiyorsan <b>Ghost</b>'u seç. Normal odalar Ghost odalarından, Buluşma Noktası da kurulan odalardan ayrıdır: buluşmak için herkes aynı modu ve aynı sekmeyi seçmeli.": ["To hide your IP address, choose <b>Ghost</b>. Normal rooms are separate from Ghost rooms, and Meeting Point is separate from created rooms: to meet, everyone must choose the same mode and the same tab.", "Willst du deine IP-Adresse verbergen, wähle <b>Ghost</b>. Normale Räume sind von Ghost-Räumen getrennt, der Treffpunkt von erstellten Räumen: Um sich zu treffen, müssen alle denselben Modus und denselben Reiter wählen.", "Чтобы скрыть IP-адрес, выбери <b>Ghost</b>. Обычные комнаты отделены от Ghost-комнат, а место встречи — от созданных комнат: чтобы встретиться, все должны выбрать один режим и одну вкладку.", "如果想隐藏 IP 地址，请选择 <b>Ghost</b>。普通房间与 Ghost 房间是分开的，集合点与创建的房间也是分开的：要相遇，所有人必须选择同一模式和同一标签页。"],
    "Bir kişi <b>Odayı kur</b>'a basar, diğerleri aynı ad ve parolayla <b>Odaya katıl</b>'a. Oda, kuran kişi açık kaldıkça vardır; kuran kişi birini herkes için susturabilir, odadan çıkarabilir ve odayı kilitleyebilir. Tor yüzünden ses biraz gecikir (yaklaşık yarım saniye) ve ekran paylaşımı yavaştır. Ghost odaları normal odalardan ayrıdır.": ["One person presses <b>Create room</b>, the others press <b>Join room</b> with the same name and password. The room exists as long as its creator stays online; the creator can mute someone for everyone, remove them and lock the room. Because of Tor, audio is slightly delayed (about half a second) and screen sharing is slow. Ghost rooms are separate from normal rooms.", "Eine Person drückt <b>Raum erstellen</b>, die anderen drücken mit demselben Namen und Passwort <b>Raum beitreten</b>. Der Raum besteht, solange sein Ersteller online bleibt; der Ersteller kann jemanden für alle stummschalten, entfernen und den Raum sperren. Wegen Tor ist der Ton etwas verzögert (etwa eine halbe Sekunde) und die Bildschirmfreigabe langsam. Ghost-Räume sind von normalen Räumen getrennt.", "Один человек нажимает <b>Создать комнату</b>, остальные — <b>Войти в комнату</b> с тем же названием и паролем. Комната существует, пока её создатель в сети; создатель может выключить кому-то звук для всех, удалить его и запереть комнату. Из-за Tor звук немного запаздывает (примерно на полсекунды), а показ экрана работает медленно. Ghost-комнаты отделены от обычных.", "一个人点击<b>创建房间</b>，其他人用相同的名称和密码点击<b>加入房间</b>。只要创建者在线，房间就存在；创建者可以将某人对所有人静音、移出房间，也可以锁定房间。由于使用 Tor，声音会略有延迟（约半秒），屏幕共享较慢。Ghost 房间与普通房间是分开的。"],
    "Şimdilik yalnızsın. Arkadaşlarına <b>adı</b> ve <b>parolayı</b> gönder; aynısını yazan herkes buraya gelir.": ["You're alone for now. Send your friends the <b>name</b> and <b>password</b>; everyone who enters them comes here.", "Du bist vorerst allein. Schick deinen Freunden den <b>Namen</b> und das <b>Passwort</b>; wer beides eingibt, kommt hierher.", "Пока здесь только ты. Отправь друзьям <b>название</b> и <b>пароль</b>; каждый, кто их введёт, окажется здесь.", "暂时只有你一个人。把<b>名称</b>和<b>密码</b>发给朋友；输入相同内容的人都会来到这里。"],
    "Arkadaşının da <b>senin kodunu</b> girip bağlanması bekleniyor.": [
      "Waiting for your friend to enter <b>your code</b> and connect too.",
      "Warte, bis dein Freund ebenfalls <b>deinen Code</b> eingibt und sich verbindet.",
      "Ждём, пока друг тоже введёт <b>твой код</b> и подключится.", "正在等待朋友输入<b>你的连接码</b>并连接。"],
    "Arkadaşından ses gelmiyor. Programı kapatıp açtıysa <b>yeni kodunu</b> iste.": [
      "No audio from your friend. If they restarted the app, ask for their <b>new code</b>.",
      "Von deinem Freund kommt kein Ton. Hat er das Programm neu gestartet, frag nach seinem <b>neuen Code</b>.",
      "От друга нет звука. Если он перезапускал программу, попроси его <b>новый код</b>.", "听不到朋友的声音。如果对方重启过应用，请索要<b>新的连接码</b>。"],
    "Windows Güvenlik Duvarı sorduysa <b>İzin ver</b> deyin.": [
      "If Windows Firewall asks, choose <b>Allow</b>.",
      "Wenn die Windows-Firewall fragt, wählt <b>Zugriff zulassen</b>.",
      "Если брандмауэр Windows спросит, нажмите <b>Разрешить доступ</b>.", "如果 Windows 防火墙询问，请选择<b>允许访问</b>。"],
    "Mikrofonun çok kısık. Sistemin ses ayarlarında <b>giriş</b> seviyesini artır.": [
      "Your microphone is very quiet. Raise the <b>input</b> level in your system's sound settings.",
      "Dein Mikrofon ist sehr leise. Erhöhe den <b>Eingangspegel</b> in den Toneinstellungen deines Systems.",
      "Микрофон слишком тихий. Увеличь уровень <b>входа</b> в настройках звука системы.", "你的麦克风音量很低。请在系统的声音设置中调高<b>输入</b>音量。"],
    "Mikrofonun çok kısık. Windows'ta <b>Ayarlar → Ses → Giriş</b> seviyesini artır.": [
      "Your microphone is very quiet. Raise its level in Windows under <b>Settings → Sound → Input</b>.",
      "Dein Mikrofon ist sehr leise. Erhöhe den Pegel in Windows unter <b>Einstellungen → System → Sound → Eingabe</b>.",
      "Микрофон слишком тихий. Увеличь уровень в Windows: <b>Параметры → Звук → Ввод</b>.", "你的麦克风音量很低。请在 Windows 的<b>设置 → 声音 → 输入</b>中调高音量。"],
  };

  // ── Altyapı ─────────────────────────────────────────────────────────────
  const norm = (s) => s.replace(/[ \t\r\n]+/g, " ").trim(); // bölünmez boşluk olduğu gibi kalır ("31 ms", güvenlik kodu)
  const ND = new Map(), NH = new Map(), REV = new Map(), HREV = new Map();
  for (const [k, v] of Object.entries(D)) {
    ND.set(norm(k), v);
    for (const x of v) if (!/\{\d\}/.test(k)) REV.set(norm(x), k);
  }
  for (const [k, v] of Object.entries(H)) {
    NH.set(norm(k), v);
    for (const x of v) HREV.set(norm(x), k);
  }
  const esc = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const PAT = [];
  for (const k of ND.keys()) {
    if (!/\{\d\}/.test(k)) continue;
    const order = [];
    const re = k.split(/(\{\d\})/).map((p) => {
      const m = /^\{(\d)\}$/.exec(p);
      if (m) { order.push(Number(m[1])); return "(.+?)"; }
      return esc(p);
    }).join("");
    PAT.push({ re: new RegExp("^" + re + "$", "s"), order, key: k, lit: k.replace(/\{\d\}/g, "").length });
  }
  PAT.sort((a, b) => b.lit - a.lit); // en uzun sabit metni olan önce

  // Ana pencerede kayıtlı ayar; çalma ve izleme pencerelerine dili Rust söyler.
  const saved = window.GOS_DIL || window.ayar?.get("dil", null);
  const sys = (navigator.language || "en").slice(0, 2).toLowerCase();
  let lang = LANGS.includes(saved) ? saved : LANGS.includes(sys) ? sys : "en";
  const col = () => LANGS.indexOf(lang) - 1; // sözlükteki sütun (Türkçe = -1)
  const fill = (tpl, args) => tpl.replace(/\{(\d)\}/g, (m, i) => (args[i] !== undefined ? String(args[i]) : m));
  const look = (k) => { const v = ND.get(k); return v ? v[col()] : undefined; };

  // Tek parça çeviri: tam eşleşme → kalıp → " · ", " — ", ": " yerlerinden bölme. Bulunamazsa null.
  function translate(k, depth) {
    if (!k) return null;
    const v = look(k);
    if (v !== undefined) return v;
    if (depth > 3) return null;
    for (const p of PAT) {
      const m = p.re.exec(k);
      if (!m) continue;
      const tr = look(p.key);
      if (tr === undefined) continue;
      const args = [];
      p.order.forEach((n, j) => { const x = m[j + 1]; args[n] = translate(x, depth + 1) ?? x; });
      return fill(tr, args);
    }
    for (const sep of [" · ", " — "]) {
      if (!k.includes(sep)) continue;
      const parts = k.split(sep);
      const out = parts.map((x) => translate(x, depth + 1));
      if (out.some((x) => x !== null)) return parts.map((x, i) => out[i] ?? x).join(sep);
    }
    const c = k.indexOf(": ");
    if (c > 0) {
      const a = k.slice(0, c), b = k.slice(c + 2);
      const ta = translate(a, depth + 1), tb = translate(b, depth + 1);
      if (ta !== null || tb !== null) return (ta ?? a) + ": " + (tb ?? b);
    }
    return null;
  }

  const cache = new Map();
  /** Ekrana çıkacak herhangi bir Türkçe metni seçili dile çevirir (bulamazsa aynen bırakır). */
  function tx(s) {
    if (lang === "tr" || typeof s !== "string" || !/[A-Za-zÀ-ÿĞğİıŞş]/.test(s)) return s;
    const key = norm(s);
    let r = cache.get(key);
    if (r === undefined) {
      r = translate(key, 0);
      if (cache.size > 4000) cache.clear();
      cache.set(key, r);
    }
    if (r === null) return s;
    const lead = s.match(/^\s*/)[0], trail = s.match(/\s*$/)[0];
    return lead + r + trail;
  }
  /** Açık çeviri: t("{0} kişi izliyor", 3). Değişkenler çevrilmez (kişi adı vb. olduğu gibi kalır). */
  function t(k, ...args) {
    const tr = lang === "tr" ? undefined : look(norm(k));
    return fill(tr ?? k, args);
  }
  /** Bir metnin Türkçe kaynağı (dil değiştirilirken ekrandaki çeviriyi geri bulmak için). */
  const source = (s) => REV.get(norm(s)) ?? s;
  /** Türkçe metni öğeye seçili dilde yazar (yalnızca değiştiyse) ve kaynağını saklar: "New version available: 2.3.0" gibi
   *  değişken içeren bir çeviriden Türkçesi geri bulunamaz; saklanmazsa yazı, dil değişince eski dilde kalır. */
  function yaz(el, s) {
    const out = tx(s);
    if (el.textContent !== out) el.textContent = out;
    const n = el.firstChild;
    if (out !== s && n && n.nodeType === 3 && n.data === out && TSRC.get(n)?.[0] !== s) TSRC.set(n, [s, out]);
  }

  /** Adın baş harfleri. Büyük harf kuralı dile göre değişir: "mia" Türkçede "Mİ", ötekilerde "MI". */
  function basHarf(ad) {
    // Harfle başlamayan parçalar ("(iş)", "-") baş harf olmasın
    const w = ad.trim().split(/\s+/).map((x) => x.replace(/^[^\p{L}\p{N}]+/u, "")).filter(Boolean);
    const s = w.length > 1 ? w[0][0] + w[w.length - 1][0] : (w[0] || "?").slice(0, 2);
    return s.toLocaleUpperCase(LOCALE[lang]);
  }

  // ── Sayfadaki yazıları çevirme ─────────────────────────────────────────────
  const ATTRS = ["title", "placeholder", "aria-label", "alt"];
  const TSRC = new WeakMap(); // metin düğümü → [kaynak, gösterilen]
  const ASRC = new WeakMap(); // öğe → { öznitelik: [kaynak, gösterilen] }
  const HSRC = new WeakMap(); // data-i18n öğesi → [kaynak HTML, gösterilen HTML]
  const SKIP = new Set(["SCRIPT", "STYLE", "svg", "SVG"]);

  function blocked(el) {
    if (!el) return true;
    if (SKIP.has(el.tagName) || el.closest("svg")) return true;
    const t = el.closest("[translate]");
    return !!t && t.getAttribute("translate") === "no";
  }

  function doText(n) {
    const cur = n.data;
    if (!cur.trim()) return;
    const rec = TSRC.get(n);
    const src = rec && rec[1] === cur ? rec[0] : source(cur);
    const out = lang === "tr" ? src : tx(src);
    if (out !== cur) n.data = out;
    TSRC.set(n, [src, out]);
  }

  function doAttr(el, a) {
    const cur = el.getAttribute(a);
    if (cur === null || !cur.trim()) return;
    let m = ASRC.get(el);
    if (!m) ASRC.set(el, (m = {}));
    const rec = m[a];
    const src = rec && rec[1] === cur ? rec[0] : source(cur);
    const out = lang === "tr" ? src : tx(src);
    if (out !== cur) el.setAttribute(a, out);
    m[a] = [src, out];
  }

  function doHtml(el) {
    const cur = el.innerHTML;
    const rec = HSRC.get(el);
    const src = rec && rec[1] === cur ? rec[0] : HREV.get(norm(cur)) ?? cur;
    const v = NH.get(norm(src));
    const out = lang === "tr" || !v ? src : v[col()];
    if (out !== cur) el.innerHTML = out;
    HSRC.set(el, [src, el.innerHTML]);
  }

  function walk(node) {
    if (node.nodeType === 3) {
      const p = node.parentElement;
      if (p && p.tagName !== "TEXTAREA" && !blocked(p)) doText(node);
      return;
    }
    if (node.nodeType !== 1 || blocked(node)) return;
    if (node.hasAttribute("data-i18n")) { doHtml(node); return; }
    for (const a of ATTRS) if (node.hasAttribute(a)) doAttr(node, a);
    if (node.tagName === "TEXTAREA") return; // içindeki yazı kullanıcınındır
    for (const c of node.childNodes) walk(c);
  }

  const obs = new MutationObserver((list) => {
    for (const m of list) {
      const target = m.target.nodeType === 1 ? m.target : m.target.parentElement;
      if (!target) continue;
      const unit = target.closest("[data-i18n]");
      if (unit) { if (!blocked(unit)) doHtml(unit); continue; }
      if (m.type === "characterData") { if (target.tagName !== "TEXTAREA" && !blocked(target)) doText(m.target); }
      else if (m.type === "attributes") { if (!blocked(target)) doAttr(target, m.attributeName); }
      else for (const n of m.addedNodes) walk(n);
    }
  });

  function setLang(l, save = true) {
    if (!LANGS.includes(l)) return;
    lang = l;
    cache.clear();
    document.documentElement.lang = LOCALE[l];
    if (save) window.ayar?.set("dil", l);
    walk(document.body);
    syncMenu();
    try { window.__TAURI__.core.invoke("dil_ayarla", { dil: l }).catch(() => {}); } catch {}
    document.dispatchEvent(new CustomEvent("dil", { detail: l }));
  }

  // ── Dil seçimi (giriş ekranı) ────────────────────────────────────────────────
  function syncMenu() {
    for (const b of document.querySelectorAll("#g-diller [data-dil]")) b.setAttribute("aria-checked", String(b.dataset.dil === lang));
  }
  function initMenu() {
    // Giriş ekranındaki bayraklı dil düğmeleri
    const grid = document.getElementById("g-diller");
    if (grid) {
      for (const b of grid.querySelectorAll("[data-dil]")) b.setAttribute("translate", "no");
      grid.addEventListener("click", (e) => {
        const b = e.target.closest("[data-dil]");
        if (b) setLang(b.dataset.dil);
      });
    }
  }

  window.i18n = { t, tx, yaz, basHarf, setLang, get lang() { return lang; }, locale: () => LOCALE[lang], names: NAMES,
    pct: (v) => (lang === "tr" ? "%" + v : lang === "de" ? v + " %" : v + "%") };
  window.t = t;
  window.tx = tx;

  // Sayfanın geri kalanı (app.js) bu dosyadan sonra yüklenir; ilk çeviri DOM hazır olunca.
  const start = () => {
    initMenu();
    document.documentElement.lang = LOCALE[lang];
    walk(document.body);
    syncMenu();
    obs.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRS });
    try { window.__TAURI__.core.invoke("dil_ayarla", { dil: lang }).catch(() => {}); } catch {}
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start);
  else start();
})();
