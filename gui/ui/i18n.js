// Ghost of 50cr4735 — dil desteği (Türkçe, English, Deutsch, Русский).
//
// Kaynak metinler Türkçedir; sözlük Türkçe metni anahtar olarak kullanır: "Türkçe": [English, Deutsch, Русский].
// - Sayfadaki her yazı (yeni eklenen ya da değişen dahil) ekrana çıkarken çevrilir; arka uçtan (Rust) gelen
//   hata ve durum mesajları da böyle yakalanır.
// - {0}, {1} … içeren anahtarlar kalıptır: "Tor ağına bağlanılıyor… %45" → "Connecting to the Tor network… 45%".
// - Bulunamayan bileşik metinler " · ", " — " ve ": " yerlerinden bölünüp parça parça çevrilir.
// - translate="no" olan öğelerin içi (kişi adları, oda adı, sohbet mesajları) hiç çevrilmez.
// - data-i18n olan öğeler (içinde <b> gibi biçim olan cümleler) bütün olarak çevrilir.
"use strict";
(() => {
  const LANGS = ["tr", "en", "de", "ru"];
  const NAMES = { tr: "Türkçe", en: "English", de: "Deutsch", ru: "Русский" };
  const LOCALE = { tr: "tr-TR", en: "en-US", de: "de-DE", ru: "ru-RU" };

  // ── Sözlük: "Türkçe": [English, Deutsch, Русский] ──────────────────────────────
  const D = {
    // Üst çubuk, modlar
    "Hazırlanıyor": ["Preparing", "Wird vorbereitet", "Подготовка"],
    "Hazır": ["Ready", "Bereit", "Готово"],
    "Sınırlı": ["Limited", "Eingeschränkt", "Ограничено"],
    "Hata": ["Error", "Fehler", "Ошибка"],
    "Normal mod açık": ["Normal mode is on", "Normal-Modus ist an", "Обычный режим включён"],
    "Ghost modu açık": ["Ghost mode is on", "Ghost-Modus ist an", "Режим Ghost включён"],
    "Dil": ["Language", "Sprache", "Язык"],
    "Bildirim sesleri": ["Notification sounds", "Benachrichtigungstöne", "Звуки уведомлений"],
    // ── Ekip ──
    "Ekip": ["Team", "Team", "Команда"],
    "birbirini çaldır": ["ring each other", "einander anrufen", "звоните друг другу"],
    "Çağrı zili, katılma, ayrılma, mesaj, mikrofon ve mod sesleri": ["Ringtone, join, leave, message, microphone and mode sounds", "Klingelton sowie Töne für Beitreten, Verlassen, Nachrichten, Mikrofon und Modus", "Звонок, звуки входа, выхода, сообщений, микрофона и режима"],
    "Windows ile başla": ["Start with Windows", "Mit Windows starten", "Запускать вместе с Windows"],
    "Bilgisayar açılınca GOS pencere açmadan, saatin yanındaki simgede başlar": ["When the PC turns on, GOS starts without a window, as an icon next to the clock", "Beim Einschalten des PCs startet GOS ohne Fenster als Symbol neben der Uhr", "При включении компьютера GOS запускается без окна, значком рядом с часами"],
    "Windows'un başlangıç uygulamaları ayarından kapatılmış; buradan yeniden açabilirsin": ["Turned off in the Windows startup apps setting; you can turn it back on here", "In den Autostart-Einstellungen von Windows deaktiviert; hier kannst du es wieder einschalten", "Отключено в настройках автозагрузки Windows; здесь можно включить снова"],
    "GOS artık bilgisayar açılınca başlar. Giriş ekranındaki ayarlardan kapatabilirsin.": ["GOS now starts when the PC turns on. You can turn this off in the settings on the start screen.", "GOS startet jetzt beim Einschalten des PCs. In den Einstellungen auf dem Startbildschirm kannst du das ausschalten.", "Теперь GOS запускается при включении компьютера. Отключить это можно в настройках на начальном экране."],
    "Rahatsız etme": ["Do not disturb", "Nicht stören", "Не беспокоить"],
    "Çaldıranlar sende çalmaz; cevapsız çağrı olarak görünür": ["Calls don't ring; they appear as missed calls", "Anrufe klingeln nicht, sie erscheinen als verpasst", "Вызовы не звонят, а отображаются как пропущенные"],
    "Ekip kur ya da katıl": ["Create or join a team", "Team gründen oder beitreten", "Создать команду или вступить"],
    "Ekiptekiler birbirinin çevrimiçi olduğunu görür ve birbirini çaldırır; oda adı ve parola yazılmaz. GOS saatin yanındaki simgede dururken de çalar. En fazla 8 kişi.": ["Team members see who is online and ring each other; no room name or password needed. It rings even while GOS is just an icon next to the clock. Up to 8 people.", "Teammitglieder sehen, wer online ist, und rufen einander an; ohne Raumname und Passwort. Es klingelt auch, wenn GOS nur als Symbol neben der Uhr läuft. Bis zu 8 Personen.", "Участники видят, кто в сети, и звонят друг другу без имени комнаты и пароля. Звонок слышен, даже когда GOS свёрнут в значок рядом с часами. До 8 человек."],
    "Yeni ekibin adı": ["New team's name", "Name des neuen Teams", "Название новой команды"],
    "ör. Gece Kuşları": ["e.g. Night Owls", "z. B. Nachteulen", "напр. Ночные совы"],
    "Kur": ["Create", "Gründen", "Создать"],
    "Davet kodu": ["Invite code", "Einladungscode", "Код приглашения"],
    "Katıl": ["Join", "Beitreten", "Вступить"],
    "Ekipten çağır": ["Call from the team", "Aus dem Team rufen", "Позвать из команды"],
    "Ekip: davet koduyla girilir; üyeler birbirinin çevrimiçi olduğunu görür ve çaldırır. Buluşma sunucuları ekip adını, üyeleri ve kimin kimi çaldırdığını göremez": ["Team: you join with an invite code; members see who is online and ring each other. The rendezvous servers can't see the team's name, its members or who rings whom", "Team: Beitritt mit Einladungscode; Mitglieder sehen, wer online ist, und rufen einander an. Die Vermittlungsserver sehen weder Teamname noch Mitglieder noch wer wen anruft", "Команда: вступление по коду приглашения; участники видят, кто в сети, и звонят друг другу. Серверы встречи не видят ни названия команды, ни участников, ни кто кому звонит"],
    "Ekip bağlantısı Ghost'a geçince kesilir: çevrimdışı görünürsün ve kimse seni çaldıramaz": ["The team connection is cut when you switch to Ghost: you appear offline and nobody can ring you", "Die Teamverbindung wird beim Wechsel zu Ghost getrennt: Du erscheinst offline und niemand kann dich anrufen", "При переходе в Ghost связь с командой разрывается: вы не в сети, и никто не может вам позвонить"],
    "Çevrimiçi": ["Online", "Online", "В сети"],
    "Çevrimdışı": ["Offline", "Offline", "Не в сети"],
    "Görüşmede": ["In a call", "Im Gespräch", "В разговоре"],
    "Başka bir görüşmede": ["In another call", "In einem anderen Gespräch", "В другом разговоре"],
    "Ekip görüşmesinde": ["In the team call", "Im Teamgespräch", "В разговоре команды"],
    "Rahatsız etme açık": ["Do not disturb is on", "„Nicht stören“ ist an", "Режим «Не беспокоить»"],
    "Aranıyor…": ["Calling…", "Wird angerufen…", "Вызов…"],
    "Çalıyor…": ["Ringing…", "Klingelt…", "Звонит…"],
    "Geliyor…": ["Joining…", "Kommt…", "Подключается…"],
    "Meşgul": ["Busy", "Beschäftigt", "Занят"],
    "Başka bir çağrıda": ["On another call", "In einem anderen Anruf", "Занят другим вызовом"],
    "Cevap vermedi": ["No answer", "Keine Antwort", "Нет ответа"],
    "Çaldır": ["Ring", "Anrufen", "Позвонить"],
    "Herkesi çaldır": ["Ring everyone", "Alle anrufen", "Позвонить всем"],
    "Görüşmeye gir": ["Enter the call", "Ins Gespräch", "Войти в разговор"],
    "Görüşmeye katıl ({0})": ["Join the call ({0})", "Beitreten ({0})", "Присоединиться ({0})"],
    "{0}/{1} çevrimiçi": ["{0}/{1} online", "{0}/{1} online", "{0}/{1} в сети"],
    "Ekip sunucularına bağlanılıyor…": ["Connecting to the team servers…", "Verbindung zu den Teamservern…", "Подключение к серверам команды…"],
    "Cevapsız çağrı: {0}": ["Missed call: {0}", "Verpasster Anruf: {0}", "Пропущенный вызов: {0}"],
    "Cevapsız çağrı": ["Missed call", "Verpasster Anruf", "Пропущенный вызов"],
    "Cevapsız çağrıları temizle": ["Clear missed calls", "Verpasste Anrufe löschen", "Очистить пропущенные"],
    "Ekipte şimdilik yalnızsın. Davet kodunu arkadaşlarına gönder; kodu bir kez yapıştıran üye olur.": ["You're alone in the team for now. Send the invite code to your friends; anyone who pastes it once becomes a member.", "Du bist noch allein im Team. Schick deinen Freunden den Einladungscode; wer ihn einmal einfügt, ist Mitglied.", "Пока вы одни в команде. Отправьте друзьям код приглашения: кто вставит его один раз, станет участником."],
    "Davet kodunu kopyala": ["Copy invite code", "Einladungscode kopieren", "Копировать код"],
    "Ayrıl": ["Leave", "Verlassen", "Выйти"],
    "Emin misin? Ekipten ayrıl": ["Sure? Leave the team", "Sicher? Team verlassen", "Точно? Выйти из команды"],
    "GOS'ta \"{0}\" ekibime katıl!\nDavet kodu:\n{1}\n(GOS'u aç → Normal → \"Ekip\" → \"Davet kodu\" kutusuna yapıştır → \"Katıl\". Kodu bilen herkes ekibe girebilir; yalnızca arkadaşlarına gönder.)": ["Join my team \"{0}\" on GOS!\nInvite code:\n{1}\n(Open GOS → Normal → \"Team\" → paste into \"Invite code\" → \"Join\". Anyone with the code can join the team; only send it to friends.)", "Komm in mein Team „{0}“ auf GOS!\nEinladungscode:\n{1}\n(GOS öffnen → Normal → „Team“ → bei „Einladungscode“ einfügen → „Beitreten“. Jeder mit dem Code kann dem Team beitreten; nur an Freunde schicken.)", "Вступай в мою команду «{0}» в GOS!\nКод приглашения:\n{1}\n(Открой GOS → Normal → «Команда» → вставь в поле «Код приглашения» → «Вступить». Вступить может любой, у кого есть код; отправляй только друзьям.)"],
    "Davet kopyalandı — yalnızca ekibe alacağın kişilere gönder.": ["Invite copied — only send it to people you want in the team.", "Einladung kopiert — nur an Leute schicken, die ins Team sollen.", "Приглашение скопировано — отправляйте только тем, кого хотите видеть в команде."],
    "Ekip kuruldu. Davet kodunu arkadaşlarına gönder.": ["Team created. Send the invite code to your friends.", "Team gegründet. Schick deinen Freunden den Einladungscode.", "Команда создана. Отправьте друзьям код приглашения."],
    "Ekibe katıldın.": ["You joined the team.", "Du bist dem Team beigetreten.", "Вы вступили в команду."],
    "{0}, {1} ekibine katıldı": ["{0} joined the team {1}", "{0} ist dem Team {1} beigetreten", "{0} вступает в команду {1}"],
    "{0}, {1} ekibinden ayrıldı": ["{0} left the team {1}", "{0} hat das Team {1} verlassen", "{0} выходит из команды {1}"],
    "“{0}” ekibinin görüşmesindesin.": ["You're in the “{0}” team call.", "Du bist im Teamgespräch „{0}“.", "Вы в разговоре команды «{0}»."],
    "Misafir": ["Guest", "Gast", "Гость"],
    "Seni çaldırıyor": ["is calling you", "ruft dich an", "звонит вам"],
    "Cevapla": ["Answer", "Annehmen", "Ответить"],
    "Reddet": ["Decline", "Ablehnen", "Отклонить"],
    "GOS'u aç": ["Open GOS", "GOS öffnen", "Открыть GOS"],
    "Ekibin adını yaz.": ["Enter the team's name.", "Gib den Namen des Teams ein.", "Введите название команды."],
    "Ekip kurulamadı": ["Couldn't create the team", "Team konnte nicht gegründet werden", "Не удалось создать команду"],
    "Ekip bulunamadı": ["Team not found", "Team nicht gefunden", "Команда не найдена"],
    "Ekipler açılamadı": ["Couldn't open the teams", "Teams konnten nicht geöffnet werden", "Не удалось открыть команды"],
    "Bu ekiptesin zaten.": ["You're already in this team.", "Du bist bereits in diesem Team.", "Вы уже в этой команде."],
    "En fazla {0} ekipte olabilirsin.": ["You can be in up to {0} teams.", "Du kannst in höchstens {0} Teams sein.", "Можно состоять не более чем в {0} командах."],
    "Davet kodu geçersiz. Kodun tamamını yapıştırdığından emin ol.": ["Invalid invite code. Make sure you pasted the whole code.", "Ungültiger Einladungscode. Hast du den ganzen Code eingefügt?", "Неверный код приглашения. Убедитесь, что вставлен весь код."],
    "Ekip bağlantısı kapalı.": ["The team connection is off.", "Die Teamverbindung ist aus.", "Связь с командой отключена."],
    "Ekip sunucularına ulaşılamadı. İnternet bağlantını ya da güvenlik duvarını kontrol et (TCP 1883 portu açık olmalı).": ["Couldn't reach the team servers. Check your internet connection or firewall (TCP port 1883 must be open).", "Teamserver nicht erreichbar. Prüfe Internetverbindung oder Firewall (TCP-Port 1883 muss offen sein).", "Серверы команды недоступны. Проверьте интернет или брандмауэр (нужен открытый TCP-порт 1883)."],
    "Ekip dolu ({0}/{1} kişi).": ["The team is full ({0}/{1} people).", "Das Team ist voll ({0}/{1} Personen).", "Команда заполнена ({0}/{1})."],
    "Ekip sunucularına bağlı değilsin.": ["You're not connected to the team servers.", "Du bist nicht mit den Teamservern verbunden.", "Нет связи с серверами команды."],
    "Bu kişi şu an çaldırılamıyor.": ["This person can't be rung right now.", "Diese Person kann gerade nicht angerufen werden.", "Сейчас этому человеку нельзя позвонить."],
    "Çaldırılacak çevrimiçi kimse yok.": ["Nobody is online to ring.", "Niemand ist online, den du anrufen kannst.", "Некому звонить: никого нет в сети."],
    "Ekipler Ghost modunda kullanılamaz.": ["Teams can't be used in Ghost mode.", "Teams können im Ghost-Modus nicht genutzt werden.", "Команды недоступны в режиме Ghost."],
    "Windows ile başlama ayarı yazılamadı ({0})": ["Couldn't save the start-with-Windows setting ({0})", "Autostart-Einstellung konnte nicht gespeichert werden ({0})", "Не удалось сохранить настройку автозагрузки ({0})"],
    "Görüşme sürerken giriş ekranına dönülemez": ["You can't go back to the start screen during a call", "Während eines Gesprächs geht es nicht zurück zum Startbildschirm", "Во время звонка нельзя вернуться на начальный экран"],
    "Önce bir kullanıcı adı yaz — odadakiler seni bu adla görür.": ["Enter a username first — others in the room see you by this name.", "Gib zuerst einen Benutzernamen ein — so sehen dich die anderen im Raum.", "Сначала введи имя пользователя — под ним тебя видят в комнате."],
    "Sürüm {0}": ["Version {0}", "Version {0}", "Версия {0}"],
    "Sürüm denetleniyor…": ["Checking version…", "Version wird geprüft…", "Проверка версии…"],
    "Güncellemeleri denetle": ["Check for updates", "Nach Updates suchen", "Проверить обновления"],
    "Denetleniyor…": ["Checking…", "Wird geprüft…", "Проверка…"],
    "En son sürümü kullanıyorsun ({0})": ["You're on the latest version ({0})", "Du nutzt die neueste Version ({0})", "У тебя последняя версия ({0})"],
    "Henüz yayımlanmış sürüm yok ({0})": ["No release published yet ({0})", "Noch keine Version veröffentlicht ({0})", "Опубликованных версий пока нет ({0})"],
    "Yeni sürüm var: {0}": ["New version available: {0}", "Neue Version verfügbar: {0}", "Доступна новая версия: {0}"],
    "Güncelle": ["Update", "Aktualisieren", "Обновить"],
    "Sayfayı aç": ["Open page", "Seite öffnen", "Открыть страницу"],
    "Tekrar dene": ["Try again", "Erneut versuchen", "Повторить"],
    "İndiriliyor… {0}": ["Downloading… {0}", "Wird heruntergeladen… {0}", "Загрузка… {0}"],
    "Güncellendi, yeniden başlatılıyor…": ["Updated, restarting…", "Aktualisiert, wird neu gestartet…", "Обновлено, перезапуск…"],
    "Denetlenemedi: {0}": ["Couldn't check: {0}", "Prüfung fehlgeschlagen: {0}", "Не удалось проверить: {0}"],
    "Güncellenemedi: {0}": ["Couldn't update: {0}", "Aktualisierung fehlgeschlagen: {0}", "Не удалось обновить: {0}"],
    "GitHub'a bağlanılamadı": ["Couldn't connect to GitHub", "Keine Verbindung zu GitHub", "Не удалось подключиться к GitHub"],
    "İndirilen dosya bozuk": ["The downloaded file is corrupt", "Die heruntergeladene Datei ist beschädigt", "Загруженный файл повреждён"],
    "Bu sürüm henüz imzalanmadı. Biraz sonra yeniden dene.": ["This version hasn't been signed yet. Try again in a little while.", "Diese Version ist noch nicht signiert. Versuche es etwas später erneut.", "Эта версия ещё не подписана. Попробуй чуть позже."],
    "Güncellemenin imzası geçersiz, kurulmadı": ["The update's signature is invalid, so it wasn't installed", "Die Signatur des Updates ist ungültig, es wurde nicht installiert", "Подпись обновления недействительна, оно не установлено"],
    "Güncelleme indirilemedi": ["Couldn't download the update", "Update konnte nicht heruntergeladen werden", "Не удалось загрузить обновление"],
    "Uygulama dosyası değiştirilemedi (bu klasöre yazma izni yok)": ["Couldn't replace the app file (no write permission in this folder)", "Die App-Datei konnte nicht ersetzt werden (keine Schreibrechte in diesem Ordner)", "Не удалось заменить файл приложения (нет прав на запись в эту папку)"],
    "Görüşme sürerken güncellenemez": ["Can't update during a call", "Während eines Gesprächs kann nicht aktualisiert werden", "Во время звонка обновление невозможно"],
    "Önce güncellemeleri denetle": ["Check for updates first", "Zuerst nach Updates suchen", "Сначала проверь обновления"],
    "Geri": ["Back", "Zurück", "Назад"],
    "Giriş ekranı": ["Start screen", "Startbildschirm", "Начальный экран"],
    "Giriş ekranına dön": ["Back to the start screen", "Zurück zum Startbildschirm", "Вернуться на начальный экран"],
    "Görsel ekle (görüşmedekiler seni bununla görür)": ["Add a picture (people in the call see you with it)", "Bild hinzufügen (die Personen im Anruf sehen dich damit)", "Добавить картинку (участники звонка увидят тебя с ней)"],
    "Görseli değiştir": ["Change the picture", "Bild ändern", "Сменить картинку"],
    "Görseli kaldır": ["Remove the picture", "Bild entfernen", "Убрать картинку"],
    "Bu görsel açılamadı. PNG, JPG ya da WebP dene.": ["Couldn't open this picture. Try PNG, JPG or WebP.", "Dieses Bild konnte nicht geöffnet werden. Versuche PNG, JPG oder WebP.", "Не удалось открыть картинку. Попробуй PNG, JPG или WebP."],
    "Kullanıcı adın": ["Your username", "Dein Benutzername", "Твоё имя пользователя"],
    "Devam et": ["Continue", "Weiter", "Продолжить"],
    "Kaynak kodunu GitHub'da aç": ["Open the source code on GitHub", "Quellcode auf GitHub öffnen", "Открыть исходный код на GitHub"],
    "GitHub açılamadı": ["Couldn't open GitHub", "GitHub konnte nicht geöffnet werden", "Не удалось открыть GitHub"],
    "Mod": ["Mode", "Modus", "Режим"],
    "Normal": ["Normal", "Normal", "Обычный"],
    "Mod seçimi": ["Mode selection", "Moduswahl", "Выбор режима"],
    "Modunu seç": ["Choose your mode", "Wähle deinen Modus", "Выбери режим"],
    "Seç": ["Select", "Wählen", "Выбрать"],
    "En düşük gecikme": ["Lowest delay", "Geringste Verzögerung", "Минимальная задержка"],
    "Akıcı ekran paylaşımı": ["Smooth screen sharing", "Flüssige Bildschirmfreigabe", "Плавный показ экрана"],
    "Oda ya da bağlantı kodu": ["Room or connection code", "Raum oder Verbindungscode", "Комната или код связи"],
    "Her şey Tor üzerinden": ["Everything goes through Tor", "Alles läuft über Tor", "Всё идёт через Tor"],
    "IP adresini kimse görmez": ["No one sees your IP address", "Niemand sieht deine IP-Adresse", "Никто не видит твой IP-адрес"],
    "Ses biraz gecikir": ["Audio is slightly delayed", "Ton ist leicht verzögert", "Звук немного запаздывает"],
    "Mod seçimine dön": ["Back to mode selection", "Zurück zur Moduswahl", "Вернуться к выбору режима"],
    "Görüşme sürerken mod değiştirilemez": ["You can't change the mode during a call", "Während eines Gesprächs kann der Modus nicht geändert werden", "Во время звонка нельзя сменить режим"],
    "Bağlanırken geri dönülemez": ["You can't go back while connecting", "Während des Verbindens geht es nicht zurück", "Нельзя вернуться во время подключения"],
    "Fon müziğini kapat": ["Mute the background music", "Hintergrundmusik stummschalten", "Выключить фоновую музыку"],
    "Fon müziğini aç": ["Play the background music", "Hintergrundmusik einschalten", "Включить фоновую музыку"],
    "Fon müziği": ["Background music", "Hintergrundmusik", "Фоновая музыка"],
    "Görüşme başlayana kadar çalar; her modun kendi müziği var": ["Plays until a call starts; each mode has its own music", "Läuft, bis ein Gespräch beginnt; jeder Modus hat eigene Musik", "Играет до начала звонка; у каждого режима своя музыка"],
    "Açılışta güncelleme denetimi": ["Check for updates at startup", "Beim Start nach Updates suchen", "Проверять обновления при запуске"],
    "Uygulama açılınca GitHub'a yeni sürüm sorulur (Tor'dan geçmez)": ["Asks GitHub for a new version when the app opens (doesn't go through Tor)", "Fragt GitHub beim Öffnen der App nach einer neuen Version (läuft nicht über Tor)", "При запуске спрашивает у GitHub новую версию (не через Tor)"],
    "Neler yeni?": ["What's new?", "Was ist neu?", "Что нового?"],
    "Daha sonra": ["Later", "Später", "Позже"],
    "Sende {0} yüklü. Güncellersen indirilir ve uygulama yeniden başlar.": ["You have {0}. If you update, it's downloaded and the app restarts.", "Du hast {0}. Beim Aktualisieren wird es heruntergeladen und die App startet neu.", "У тебя {0}. При обновлении новая версия загрузится, и приложение перезапустится."],
    "Güncelleme hazır; görüşme bitince yeniden başlayacak": ["Update ready; it will restart when the call ends", "Update bereit; Neustart nach dem Gespräch", "Обновление готово; перезапуск после звонка"],
    "Performans ve kalite": ["Performance and quality", "Leistung und Qualität", "Скорость и качество"],
    "En üst düzey gizlilik": ["Maximum privacy", "Maximale Privatsphäre", "Максимальная приватность"],
    "Ayarlar": ["Settings", "Einstellungen", "Настройки"],
    "Kapat": ["Close", "Schließen", "Закрыть"],
    "Bu mod nasıl çalışır?": ["How does this mode work?", "Wie funktioniert dieser Modus?", "Как работает этот режим?"],
    "Normal mod": ["Normal mode", "Normal-Modus", "Обычный режим"],
    "Ses, görüntü ve mesajlar uçtan uca şifrelidir; doğrudan bilgisayarlar arasında gider, sunucudan geçmez": ["Voice, video and messages are end-to-end encrypted; they go directly between computers, not through a server", "Ton, Bild und Nachrichten sind Ende-zu-Ende-verschlüsselt; sie gehen direkt von Computer zu Computer, nicht über einen Server", "Звук, видео и сообщения защищены сквозным шифрованием; они идут напрямую между компьютерами, а не через сервер"],
    "En düşük gecikme ve en iyi ses kalitesi": ["Lowest delay and best audio quality", "Geringste Verzögerung und beste Tonqualität", "Минимальная задержка и лучшее качество звука"],
    "4K 120 FPS'ye kadar ekran paylaşımı; yalnızca izleyenlere gönderilir": ["Screen sharing up to 4K 120 FPS; sent only to people who watch", "Bildschirmfreigabe bis 4K 120 FPS; wird nur an Zuschauer gesendet", "Показ экрана до 4K 120 FPS; отправляется только тем, кто смотрит"],
    "Oda: aynı ad ve parolayı yazan herkes buluşur (8 kişiye kadar); odayı kuran biri yoktur, herkes istediği an girip çıkar": ["Room: everyone who enters the same name and password meets (up to 8 people); nobody hosts it, so anyone can come and go at any time", "Raum: Wer denselben Namen und dasselbe Passwort eingibt, trifft sich (bis zu 8 Personen); niemand ist Gastgeber, alle können jederzeit kommen und gehen", "Комната: встречаются все, кто ввёл одинаковые название и пароль (до 8 человек); хозяина у неё нет, каждый может войти и выйти в любой момент"],
    "Bağlantı kodu: buluşma sunucusu olmadan bire bir görüşme": ["Connection code: one-to-one call without a meeting server", "Verbindungscode: Gespräch zu zweit ohne Vermittlungsserver", "Код подключения: звонок один на один без сервера-посредника"],
    "Buluşma sunucuları yalnızca küçük şifreli mesajlar görür; oda adını, parolayı ve konuşmayı göremez": ["Meeting servers see only small encrypted messages; they can't see the room name, the password or the conversation", "Vermittlungsserver sehen nur kleine verschlüsselte Nachrichten; Raumname, Passwort und Gespräch sehen sie nicht", "Серверы-посредники видят только небольшие зашифрованные сообщения; название комнаты, пароль и разговор им не видны"],
    "Her görüşmeye özel anahtarlar, 30 dakikada bir yenilenir; güvenlik kodu kişinin üzerine gelince görünür": ["Per-call keys, renewed every 30 minutes; hover over a person to see the safety code", "Eigene Schlüssel für jeden Anruf, alle 30 Minuten erneuert; den Sicherheitscode siehst du, wenn du auf eine Person zeigst", "Отдельные ключи для каждого звонка, обновляются каждые 30 минут; код безопасности виден при наведении на участника"],
    "IP adresini görüştüğün kişiler ve bağlantıya yardım eden sunucular görebilir": ["The people you talk to and the servers that help you connect can see your IP address", "Deine Gesprächspartner und die Server, die beim Verbinden helfen, können deine IP-Adresse sehen", "Твой IP-адрес видят собеседники и серверы, которые помогают установить соединение"],
    "Oda adın ve kişi ses ayarların bu bilgisayara, gelen dosyalar İndirilenler'e kaydedilir": ["Your room name and per-person volume settings are saved on this computer, received files in Downloads", "Raumname und Lautstärke pro Person werden auf diesem Computer gespeichert, empfangene Dateien unter „Downloads“", "Название комнаты и громкость участников сохраняются на этом компьютере, полученные файлы — в «Загрузках»"],
    "Ghost modu": ["Ghost mode", "Ghost-Modus", "Режим Ghost"],
    "Parola Argon2id ile türetilir (256 MB, parola denemek çok pahalı)": [
      "The password is derived with Argon2id (256 MB, guessing passwords is very expensive)",
      "Das Passwort wird mit Argon2id abgeleitet (256 MB, Passwortraten ist sehr teuer)",
      "Пароль обрабатывается Argon2id (256 МБ, подбор паролей очень дорог)"],
    "Her görüşmeye özel anahtarlar; 2 dakikada bir yenilenir (görüşme bitince parola ele geçse bile kayıtlar çözülemez)": [
      "Per-call keys, renewed every 2 minutes (even if the password leaks after the call, recordings can't be decrypted)",
      "Eigene Schlüssel für jeden Anruf, alle 2 Minuten erneuert (selbst wenn das Passwort nach dem Anruf bekannt wird, lassen sich Mitschnitte nicht entschlüsseln)",
      "Отдельные ключи для каждого звонка, обновляются каждые 2 минуты (даже если пароль утечёт после звонка, записи не расшифровать)"],
    "Kişi listesinde güvenlik kodu: karşı tarafla sesli karşılaştırın, aynıysa araya giren yok": [
      "Safety code in the people list: compare it out loud with the other person; if it matches, nobody is in the middle",
      "Sicherheitscode in der Personenliste: Vergleicht ihn laut miteinander; stimmt er überein, sitzt niemand dazwischen",
      "Код безопасности в списке участников: сравните его вслух; если совпадает, посредника нет"],
    "Oda adın ve kişi ses ayarları bu bilgisayara kaydedilmez (kullanıcı adın giriş ekranında kaydedilir)": [
      "Your room name and per-person volume settings aren't saved on this computer (your username is saved on the start screen)",
      "Raumname und Lautstärke pro Person werden nicht auf diesem Computer gespeichert (dein Benutzername wird auf dem Startbildschirm gespeichert)",
      "Название комнаты и громкость участников не сохраняются на этом компьютере (имя пользователя сохраняется на начальном экране)"],
    "Gelen dosyalar ve yapıştırdığın görseller geçici klasörde durur, görüşme bitince silinir (saklamak istediğini görüşme sırasında başka yere kopyala)": [
      "Received files and images you paste stay in a temporary folder and are deleted when the call ends (copy anything you want to keep elsewhere during the call)",
      "Empfangene Dateien und eingefügte Bilder liegen in einem temporären Ordner und werden nach dem Anruf gelöscht (kopiere, was du behalten willst, noch während des Anrufs woandershin)",
      "Полученные файлы и вставленные изображения хранятся во временной папке и удаляются после звонка (то, что хочешь сохранить, скопируй во время звонка)"],
    "Sahte trafik: ses sabit boyutlu paketlerle gider ve Tor'a hep aynı hızda veri akar; konuşup konuşmadığın, yazıp yazmadığın trafikten anlaşılmaz": [
      "Cover traffic: audio goes in fixed-size packets and data flows into Tor at a constant rate; nobody can tell from the traffic whether you're talking or typing",
      "Tarnverkehr: Ton wird in Paketen fester Größe gesendet und Daten fließen mit konstanter Rate in Tor; am Verkehr ist nicht erkennbar, ob du sprichst oder schreibst",
      "Маскирующий трафик: звук идёт пакетами одного размера, а данные уходят в Tor с постоянной скоростью; по трафику не понять, говоришь ты или пишешь"],
    "Tüm trafik Tor ağından geçer: IP adresini odadakiler dahil kimse görmez; buluşma sunucusu kullanılmaz": [
      "All traffic goes through the Tor network: nobody, including people in the room, sees your IP address; no meeting server is used",
      "Der gesamte Verkehr läuft über das Tor-Netzwerk: Niemand, auch nicht die Leute im Raum, sieht deine IP-Adresse; es wird kein Vermittlungsserver verwendet",
      "Весь трафик идёт через сеть Tor: твой IP-адрес не видит никто, включая участников комнаты; сервер-посредник не используется"],
    "Oda, ad ve paroladan türetilen gizli bir .onion adresidir; adres bilinmeden bulunamaz": [
      "The room is a hidden .onion address derived from its name and password; it can't be found without them",
      "Der Raum ist eine versteckte .onion-Adresse, abgeleitet aus Name und Passwort; ohne sie ist er nicht auffindbar",
      "Комната — скрытый .onion-адрес, полученный из названия и пароля; без них её не найти"],

    // Kurulum: oda ve bağlantı kodu
    "Görüşme türü": ["Call type", "Anrufart", "Тип звонка"],
    "Oda": ["Room", "Raum", "Комната"],
    "8 kişiye kadar": ["up to 8 people", "bis zu 8 Personen", "до 8 человек"],
    "Bağlantı kodu": ["Connection code", "Verbindungscode", "Код подключения"],
    "bire bir": ["one-to-one", "zu zweit", "один на один"],
    "Adın": ["Your name", "Dein Name", "Твоё имя"],
    "Odadakiler seni bu adla görür": ["Others in the room see you by this name", "So sehen dich die anderen im Raum", "Под этим именем тебя видят в комнате"],
    "Oda adı": ["Room name", "Raumname", "Название комнаты"],
    "ör. valheim-ekibi": ["e.g. valheim-crew", "z. B. valheim-crew", "напр. valheim-team"],
    "Rastgele oda adı üret": ["Generate a random room name", "Zufälligen Raumnamen erzeugen", "Придумать случайное название"],
    "Oda parolası": ["Room password", "Raumpasswort", "Пароль комнаты"],
    "Odadaki herkes aynısını yazar": ["Everyone in the room enters the same one", "Alle im Raum geben dasselbe ein", "Все в комнате вводят один и тот же"],
    "Parolayı göster": ["Show password", "Passwort anzeigen", "Показать пароль"],
    "Parolayı gizle": ["Hide password", "Passwort verbergen", "Скрыть пароль"],
    "Odayı kur": ["Create room", "Raum erstellen", "Создать комнату"],
    "Odaya katıl": ["Join room", "Raum beitreten", "Войти в комнату"],
    "Davet metnini kopyala (oda adı + parola)": ["Copy invite text (room name + password)", "Einladungstext kopieren (Raumname + Passwort)", "Скопировать приглашение (название + пароль)"],
    "Davet metnini kopyala": ["Copy invite text", "Einladungstext kopieren", "Скопировать приглашение"],
    "Bağlantı kodun": ["Your connection code", "Dein Verbindungscode", "Твой код подключения"],
    "Kodu kopyala": ["Copy code", "Code kopieren", "Скопировать код"],
    "İnternet adresin bulunuyor…": ["Finding your internet address…", "Deine Internetadresse wird ermittelt…", "Определяем твой интернет-адрес…"],
    "Arkadaşının kodu": ["Your friend's code", "Code deines Freundes", "Код друга"],
    "Ortak parola": ["Shared password", "Gemeinsames Passwort", "Общий пароль"],
    "İkiniz de aynısını yazın": ["You both enter the same one", "Ihr beide gebt dasselbe ein", "Введите оба один и тот же"],
    "Bağlan": ["Connect", "Verbinden", "Подключиться"],
    "Kod girmeden gelen bağlantıyı bekle": ["Wait for an incoming connection without a code", "Ohne Code auf eingehende Verbindung warten", "Ждать входящее подключение без кода"],
    "Kod kopyalandı — arkadaşına gönder.": ["Code copied — send it to your friend.", "Code kopiert — schick ihn deinem Freund.", "Код скопирован — отправь его другу."],
    "bulunamadı": ["not found", "nicht gefunden", "не найден"],
    "Ağın uygun — doğrudan bağlantı büyük ihtimalle kurulur.": [
      "Your network looks good — a direct connection will most likely work.",
      "Dein Netzwerk ist gut geeignet — eine direkte Verbindung klappt sehr wahrscheinlich.",
      "Сеть подходит — прямое соединение, скорее всего, установится."],
    "Ağın zorlu (simetrik NAT). Arkadaşının ağı uygunsa yine çalışabilir.": [
      "Your network is difficult (symmetric NAT). It may still work if your friend's network is suitable.",
      "Dein Netzwerk ist schwierig (symmetrisches NAT). Ist das Netzwerk deines Freundes geeignet, kann es trotzdem klappen.",
      "Сложная сеть (симметричный NAT). Может сработать, если у друга подходящая сеть."],
    "Ağ türü belirlenemedi.": ["Couldn't determine the network type.", "Netzwerktyp konnte nicht ermittelt werden.", "Не удалось определить тип сети."],
    "İnternet adresi bulunamadı. Aynı ağdaysanız yerel IP ile bağlanın.": [
      "Couldn't find your internet address. If you're on the same network, connect using the local IP.",
      "Internetadresse nicht gefunden. Seid ihr im selben Netzwerk, verbindet euch über die lokale IP.",
      "Интернет-адрес не найден. Если вы в одной сети, подключайтесь по локальному IP."],
    "Arkadaşının bağlantı kodunu yapıştır.": ["Paste your friend's connection code.", "Füge den Verbindungscode deines Freundes ein.", "Вставь код подключения друга."],
    "Bu senin kendi kodun; arkadaşınınkini gir.": ["That's your own code; enter your friend's.", "Das ist dein eigener Code; gib den deines Freundes ein.", "Это твой собственный код; введи код друга."],
    "Panoya kopyalanamadı.": ["Couldn't copy to the clipboard.", "Konnte nicht in die Zwischenablage kopiert werden.", "Не удалось скопировать в буфер обмена."],
    "Önce bir oda adı yaz (ya da 🎲 ile üret).": ["Enter a room name first (or generate one with 🎲).", "Gib zuerst einen Raumnamen ein (oder erzeuge einen mit 🎲).", "Сначала введи название комнаты (или создай его кнопкой 🎲)."],
    "Davet kopyalandı — arkadaşlarına gönder.": ["Invite copied — send it to your friends.", "Einladung kopiert — schick sie deinen Freunden.", "Приглашение скопировано — отправь его друзьям."],
    "Adını yaz — odadakiler seni bu adla görecek.": ["Enter your name — others in the room will see you by it.", "Gib deinen Namen ein — die anderen im Raum sehen dich unter diesem Namen.", "Введи своё имя — под ним тебя увидят в комнате."],
    "Oda adını yaz (ya da 🎲 ile rastgele üret).": ["Enter the room name (or generate a random one with 🎲).", "Gib den Raumnamen ein (oder erzeuge einen zufälligen mit 🎲).", "Введи название комнаты (или создай случайное кнопкой 🎲)."],
    "Odaya bağlanılıyor": ["Joining the room", "Raum wird betreten", "Подключение к комнате"],
    "Parola boş: oda adını bilen herkes katılabilir.": ["No password: anyone who knows the room name can join.", "Kein Passwort: Jeder, der den Raumnamen kennt, kann beitreten.", "Пароль пуст: войти может любой, кто знает название комнаты."],
    "Varsayılan": ["Default", "Standard", "По умолчанию"],
    "Varsayılan ({0})": ["Default ({0})", "Standard ({0})", "По умолчанию ({0})"],
    "Ses cihazları okunamadı: {0}": ["Couldn't read audio devices: {0}", "Audiogeräte konnten nicht gelesen werden: {0}", "Не удалось получить список аудиоустройств: {0}"],

    // Davet metinleri (arkadaşlara gönderilir)
    "Ghost of 50cr4735 odama gel!\nOda adı: {0}\nParola: {1}\n(Ghost of 50cr4735 uygulamasını aç → \"Oda\" → bu oda adını ve parolayı yaz → \"Odaya katıl\")": [
      "Join my Ghost of 50cr4735 room!\nRoom name: {0}\nPassword: {1}\n(Open Ghost of 50cr4735 → \"Room\" → enter this room name and password → \"Join room\")",
      "Komm in meinen Ghost of 50cr4735-Raum!\nRaumname: {0}\nPasswort: {1}\n(Öffne Ghost of 50cr4735 → „Raum“ → diesen Raumnamen und das Passwort eingeben → „Raum beitreten“)",
      "Заходи в мою комнату Ghost of 50cr4735!\nКомната: {0}\nПароль: {1}\n(Открой Ghost of 50cr4735 → «Комната» → введи это название и пароль → «Войти в комнату»)"],
    "Ghost of 50cr4735 — Ghost odama gel!\nOda adı: {0}\nParola: {1}\n(Uygulamayı aç → \"Ghost\" modunu seç → bu oda adını ve parolayı yaz → \"Odaya katıl\". Bağlantı Tor üzerinden olur, ilk seferde 10–60 sn sürebilir.)\nBu mesajı güvenli bir yoldan gönder ve okuduktan sonra sil.": [
      "Ghost of 50cr4735 — join my Ghost room!\nRoom name: {0}\nPassword: {1}\n(Open the app → choose \"Ghost\" mode → enter this room name and password → \"Join room\". The connection goes through Tor; the first time it can take 10–60 s.)\nSend this message over a secure channel and delete it after reading.",
      "Ghost of 50cr4735 — komm in meinen Ghost-Raum!\nRaumname: {0}\nPasswort: {1}\n(Öffne die App → den Modus „Ghost“ wählen → diesen Raumnamen und das Passwort eingeben → „Raum beitreten“. Die Verbindung läuft über Tor und kann beim ersten Mal 10–60 s dauern.)\nSchick diese Nachricht über einen sicheren Weg und lösche sie nach dem Lesen.",
      "Ghost of 50cr4735 — заходи в мою Ghost-комнату!\nКомната: {0}\nПароль: {1}\n(Открой приложение → выбери режим «Ghost» → введи это название и пароль → «Войти в комнату». Соединение идёт через Tor, в первый раз это может занять 10–60 с.)\nОтправь это сообщение по защищённому каналу и удали после прочтения."],

    // Ses efekti ve ayarlar
    "Ses efekti": ["Voice effect", "Stimmeffekt", "Эффект голоса"],
    "Ses efekti: {0}": ["Voice effect: {0}", "Stimmeffekt: {0}", "Эффект голоса: {0}"],
    "Vazgeç": ["Cancel", "Abbrechen", "Отмена"],
    "Perde": ["Pitch", "Tonhöhe", "Высота"],
    "Tını": ["Timbre", "Klangfarbe", "Тембр"],
    "Sesimi dene": ["Test my voice", "Stimme testen", "Проверить голос"],
    "Denemeyi bitir": ["Stop test", "Test beenden", "Закончить проверку"],
    "Konuş: kendi sesini efektle birlikte duyacaksın (kulaklık tak).": ["Speak: you'll hear your own voice with the effect (wear headphones).", "Sprich: Du hörst deine eigene Stimme mit dem Effekt (setz Kopfhörer auf).", "Говори: ты услышишь свой голос с эффектом (надень наушники)."],
    "Ses ayarları": ["Audio settings", "Audioeinstellungen", "Настройки звука"],
    "Mikrofon": ["Microphone", "Mikrofon", "Микрофон"],
    "Hoparlör / kulaklık": ["Speakers / headphones", "Lautsprecher / Kopfhörer", "Динамики / наушники"],
    "Ses kalitesi": ["Audio quality", "Audioqualität", "Качество звука"],
    "Ekonomik": ["Economy", "Sparsam", "Эконом"],
    "İyi": ["Good", "Gut", "Хорошее"],
    "Çok iyi": ["Very good", "Sehr gut", "Очень хорошее"],
    "Stüdyo": ["Studio", "Studio", "Студийное"],
    "Gürültü bastırma": ["Noise suppression", "Rauschunterdrückung", "Шумоподавление"],
    "Fan, klavye, trafik sesini temizler": ["Removes fan, keyboard and traffic noise", "Entfernt Lüfter-, Tastatur- und Verkehrsgeräusche", "Убирает шум вентилятора, клавиатуры и улицы"],
    "Otomatik ses yükseltme": ["Automatic gain", "Automatische Verstärkung", "Автоусиление"],
    "Kısık mikrofonu normal seviyeye çıkarır": ["Brings a quiet mic up to a normal level", "Hebt ein leises Mikrofon auf normale Lautstärke", "Поднимает тихий микрофон до нормального уровня"],
    "Efektler sese ~35 ms gecikme ekler. Görüşme sırasında da değiştirebilirsin.": ["Effects add ~35 ms of delay to your voice. You can change them during a call too.", "Effekte verzögern die Stimme um ~35 ms. Du kannst sie auch während eines Anrufs wechseln.", "Эффекты добавляют к голосу ~35 мс задержки. Менять их можно и во время звонка."],
    "Yankı engelleme": ["Echo cancellation", "Echounterdrückung", "Эхоподавление"],
    "Hoparlörle konuşurken karşı taraf kendini duymaz": ["Others don't hear themselves when you use speakers", "Andere hören sich nicht selbst, wenn du Lautsprecher nutzt", "Собеседники не слышат себя, когда ты говоришь через динамики"],
    "En temiz ses kulaklıkla olur; hoparlörde yankı engelleme devreye girer.": ["Headphones sound cleanest; with speakers, echo cancellation kicks in.", "Mit Kopfhörern klingt es am saubersten; bei Lautsprechern greift die Echounterdrückung.", "Чище всего звук в наушниках; с динамиками включается эхоподавление."],
    // AI sesleri
    "AI sesleri": ["AI voices", "KI-Stimmen", "ИИ-голоса"],
    "+ Model ekle": ["+ Add model", "+ Modell hinzufügen", "+ Добавить модель"],
    "Resmî ve ücretsiz Beatrice 2 modeli. Koşulları gereği uygulamayla gelmez: resmî sayfada koşulları onaylayıp indir, sonra inen .zip dosyasını seç.": ["The official, free Beatrice 2 model. Its terms don't allow shipping it with the app: accept the terms on the official page, download it, then choose the downloaded .zip file.", "Das offizielle, kostenlose Beatrice-2-Modell. Laut Bedingungen darf es nicht mit der App ausgeliefert werden: Stimme auf der offiziellen Seite den Bedingungen zu, lade es herunter und wähle dann die .zip-Datei aus.", "Официальная бесплатная модель Beatrice 2. По условиям её нельзя поставлять с приложением: прими условия на официальной странице, скачай модель и выбери загруженный .zip-файл."],
    "1. Resmî sayfayı aç": ["1. Open official page", "1. Offizielle Seite öffnen", "1. Открыть официальную страницу"],
    "2. İndirdiğim dosyayı seç": ["2. Choose downloaded file", "2. Heruntergeladene Datei wählen", "2. Выбрать загруженный файл"],
    "Modeli sil": ["Delete model", "Modell löschen", "Удалить модель"],
    "Silmek için yeniden bas": ["Press again to delete", "Zum Löschen erneut drücken", "Нажми ещё раз, чтобы удалить"],
    "Model indir": ["Download model", "Modell herunterladen", "Скачать модель"],
    "Seçili ses artık yok; kendi sesin kullanılacak.": ["The selected voice is no longer available; your own voice will be used.", "Die ausgewählte Stimme ist nicht mehr verfügbar; deine eigene Stimme wird verwendet.", "Выбранный голос больше недоступен; будет использоваться твой собственный голос."],
    "Ses yükleniyor… Bu sırada karşı taraf seni duymaz.": ["Loading the voice… Others can't hear you until it's ready.", "Stimme wird geladen… So lange hört dich niemand.", "Голос загружается… Пока тебя не слышно."],
    "Bu ses açılamadı. Karşı taraf seni duymuyor; başka bir ses seç.": ["This voice couldn't be opened. Others can't hear you; choose another voice.", "Diese Stimme konnte nicht geöffnet werden. Niemand hört dich; wähle eine andere Stimme.", "Не удалось открыть этот голос. Тебя не слышно; выбери другой голос."],
    "Bilgisayarın bu sese yetişemiyor; sesin kesilebilir.": ["Your computer can't keep up with this voice; your audio may cut out.", "Dein Computer ist für diese Stimme zu langsam; dein Ton kann aussetzen.", "Компьютер не справляется с этим голосом; звук может прерываться."],
    "Model eklendi ve seçildi.": ["Model added and selected.", "Modell hinzugefügt und ausgewählt.", "Модель добавлена и выбрана."],
    "Önce başka bir ses seç ya da görüşmeyi bitir.": ["Choose another voice first, or end the call.", "Wähle zuerst eine andere Stimme oder beende das Gespräch.", "Сначала выбери другой голос или заверши звонок."],
    "Model silindi; kendi sesin seçildi.": ["Model deleted; your own voice is selected.", "Modell gelöscht; deine eigene Stimme ist ausgewählt.", "Модель удалена; выбран твой собственный голос."],
    "Sayfa açılamadı": ["Couldn't open the page", "Seite konnte nicht geöffnet werden", "Не удалось открыть страницу"],
    "Bu dosya bir Beatrice 2 ya da RVC modeli değil": ["This file isn't a Beatrice 2 or RVC model", "Diese Datei ist kein Beatrice-2- oder RVC-Modell", "Этот файл не является моделью Beatrice 2 или RVC"],
    "Bu model Beatrice 2'nin desteklenmeyen bir sürümüyle yapılmış (2.0.0-rc modelleri kullanılabilir)": ["This model was made with an unsupported version of Beatrice 2 (2.0.0-rc models work)", "Dieses Modell wurde mit einer nicht unterstützten Version von Beatrice 2 erstellt (2.0.0-rc-Modelle funktionieren)", "Модель создана в неподдерживаемой версии Beatrice 2 (подходят модели 2.0.0-rc)"],
    "Model dosyaları bozuk ya da desteklenmeyen bir sürümden": ["The model files are corrupt or from an unsupported version", "Die Modelldateien sind beschädigt oder stammen aus einer nicht unterstützten Version", "Файлы модели повреждены или созданы в неподдерживаемой версии"],
    "Model eksik: {0} yok": ["Incomplete model: {0} is missing", "Unvollständiges Modell: {0} fehlt", "Неполная модель: нет {0}"],
    "Dosya açılamadı": ["Couldn't open the file", "Datei konnte nicht geöffnet werden", "Не удалось открыть файл"],
    "Model kaydedilemedi: {0}": ["Couldn't save the model: {0}", "Modell konnte nicht gespeichert werden: {0}", "Не удалось сохранить модель: {0}"],
    "Model kaydedilemedi": ["Couldn't save the model", "Modell konnte nicht gespeichert werden", "Не удалось сохранить модель"],
    "Model silinemedi: {0}": ["Couldn't delete the model: {0}", "Modell konnte nicht gelöscht werden: {0}", "Не удалось удалить модель: {0}"],
    "Model bulunamadı": ["Model not found", "Modell nicht gefunden", "Модель не найдена"],
    "RVC sesleri ekran kartında çalışır ve sesine ~150 ms gecikme ekler. Güçlü bir ekran kartı ister.": ["RVC voices run on the graphics card and add ~150 ms of delay to your voice. They need a strong graphics card.", "RVC-Stimmen laufen auf der Grafikkarte und verzögern deine Stimme um ~150 ms. Sie brauchen eine starke Grafikkarte.", "Голоса RVC работают на видеокарте и добавляют к голосу задержку ~150 мс. Нужна мощная видеокарта."],
    "RVC desteğini kur (281 MB)": ["Install RVC support (281 MB)", "RVC-Unterstützung installieren (281 MB)", "Установить поддержку RVC (281 МБ)"],
    "RVC desteğini kaldır": ["Remove RVC support", "RVC-Unterstützung entfernen", "Удалить поддержку RVC"],
    "İsteğe bağlıdır ve uygulamayla gelmez: ek dosyalar bir kez indirilir, bütün RVC sesleri bunları kullanır.": ["Optional and not included in the app: the extra files are downloaded once and shared by all RVC voices.", "Optional und nicht in der App enthalten: Die zusätzlichen Dateien werden einmal heruntergeladen und von allen RVC-Stimmen genutzt.", "Необязательно и не входит в приложение: дополнительные файлы скачиваются один раз и используются всеми голосами RVC."],
    "Hazır modeller AI LAB Türkiye'nin Hugging Face sayfasında: bir RVC v2 modelinin .zip dosyasını indir, sonra burada seç. Modelleri topluluk hazırlar; gerçek birinin sesini izinsiz kullanma.": ["Ready-made models are on AI LAB Türkiye's Hugging Face page: download the .zip of an RVC v2 model, then choose it here. The community makes these models; don't use a real person's voice without permission.", "Fertige Modelle gibt es auf der Hugging-Face-Seite von AI LAB Türkiye: Lade die .zip eines RVC-v2-Modells herunter und wähle sie dann hier aus. Die Modelle stammen aus der Community; verwende keine echte Stimme ohne Erlaubnis.", "Готовые модели есть на странице AI LAB Türkiye на Hugging Face: скачай .zip модели RVC v2, затем выбери его здесь. Модели создаёт сообщество; не используй голос реального человека без разрешения."],
    "1. Model sayfasını aç": ["1. Open model page", "1. Modellseite öffnen", "1. Открыть страницу моделей"],
    "Sesin inceliği": ["Voice pitch", "Stimmhöhe", "Высота голоса"],
    "Bu modelin iyi çalıştığı aralık: {0}–{1} Hz. Ses doğal gelmiyorsa sürgüyü biraz oynat.": ["This model works well between {0} and {1} Hz. If the voice sounds unnatural, move the slider a little.", "Dieses Modell funktioniert gut zwischen {0} und {1} Hz. Klingt die Stimme unnatürlich, verschiebe den Regler etwas.", "Эта модель хорошо работает в диапазоне {0}–{1} Гц. Если голос звучит неестественно, немного сдвинь ползунок."],
    "Bu modelin hangi perdeleri öğrendiği dosyasından anlaşılamadı. Ses boğuk ya da pürüzlü çıkıyorsa sürgüyü oynat.": ["The file doesn't show which pitches this model has learned. If the voice sounds muffled or rough, move the slider.", "Aus der Datei geht nicht hervor, welche Tonhöhen dieses Modell gelernt hat. Klingt die Stimme dumpf oder rau, verschiebe den Regler.", "По файлу не удалось определить, какие высоты тона выучила эта модель. Если голос глухой или хриплый, сдвинь ползунок."],
    "Kuruluyor…": ["Installing…", "Wird installiert…", "Установка…"],
    "RVC desteği kuruldu.": ["RVC support installed.", "RVC-Unterstützung installiert.", "Поддержка RVC установлена."],
    "RVC desteği kaldırıldı.": ["RVC support removed.", "RVC-Unterstützung entfernt.", "Поддержка RVC удалена."],
    "RVC desteği kaldırılamadı": ["Couldn't remove RVC support", "RVC-Unterstützung konnte nicht entfernt werden", "Не удалось удалить поддержку RVC"],
    "Bu ses için önce RVC desteğini kur. Karşı taraf seni duymuyor.": ["Install RVC support first to use this voice. Others can't hear you.", "Installiere zuerst die RVC-Unterstützung für diese Stimme. Niemand hört dich.", "Для этого голоса сначала установи поддержку RVC. Тебя не слышно."],
    "Bu ses açılamadı ve karşı taraf seni duymuyor. Ekran kartın desteklenmiyor olabilir; başka bir ses seç.": ["This voice couldn't be opened and others can't hear you. Your graphics card may not be supported; choose another voice.", "Diese Stimme konnte nicht geöffnet werden und niemand hört dich. Deine Grafikkarte wird vielleicht nicht unterstützt; wähle eine andere Stimme.", "Не удалось открыть этот голос, и тебя не слышно. Возможно, видеокарта не поддерживается; выбери другой голос."],
    "Ekran kartın bu sese yetişemiyor; sesin kesilebilir.": ["Your graphics card can't keep up with this voice; your audio may cut out.", "Deine Grafikkarte ist für diese Stimme zu langsam; dein Ton kann aussetzen.", "Видеокарта не справляется с этим голосом; звук может прерываться."],
    "RVC desteği indirilemedi. İnternetini denetleyip yeniden dene.": ["Couldn't download RVC support. Check your internet connection and try again.", "RVC-Unterstützung konnte nicht heruntergeladen werden. Prüfe deine Internetverbindung und versuche es erneut.", "Не удалось скачать поддержку RVC. Проверь интернет и попробуй ещё раз."],
    "Dosya bozuk ya da tanınmayan bir biçimde": ["The file is corrupt or in an unknown format", "Die Datei ist beschädigt oder hat ein unbekanntes Format", "Файл повреждён или имеет неизвестный формат"],
    "Bu dosyada ses modeli dışında kod var; güvenlik için açılmadı": ["This file contains code besides the voice model; it wasn't opened for your safety", "Diese Datei enthält neben dem Stimmmodell auch Code; zur Sicherheit wurde sie nicht geöffnet", "В этом файле, кроме модели голоса, есть код; для безопасности он не был открыт"],
    "Bu bir RVC modeli (.pth) değil": ["This isn't an RVC model (.pth)", "Das ist kein RVC-Modell (.pth)", "Это не модель RVC (.pth)"],
    "Bu dosyada RVC ses modeli bulunamadı": ["No RVC voice model was found in this file", "In dieser Datei wurde kein RVC-Stimmmodell gefunden", "В этом файле не найдена модель голоса RVC"],
    "Bu bir RVC v1 modeli; yalnızca RVC v2 modelleri çalışır": ["This is an RVC v1 model; only RVC v2 models work", "Das ist ein RVC-v1-Modell; nur RVC-v2-Modelle funktionieren", "Это модель RVC v1; работают только модели RVC v2"],
    "Bu model perde bilgisi olmadan eğitilmiş; yalnızca perdeli (f0) RVC modelleri çalışır": ["This model was trained without pitch; only RVC models with pitch (f0) work", "Dieses Modell wurde ohne Tonhöhe trainiert; nur RVC-Modelle mit Tonhöhe (f0) funktionieren", "Эта модель обучена без высоты тона; работают только модели RVC с высотой тона (f0)"],
    "Bu RVC modelinin yapısı desteklenmiyor": ["This RVC model's structure isn't supported", "Der Aufbau dieses RVC-Modells wird nicht unterstützt", "Структура этой модели RVC не поддерживается"],
    "Modelin içinde geçersiz sayılar var; dosya bozuk": ["The model contains invalid numbers; the file is corrupt", "Das Modell enthält ungültige Zahlen; die Datei ist beschädigt", "Модель содержит недопустимые числа; файл повреждён"],
    "Dosya kaydedilemedi: {0}": ["Couldn't save the file: {0}", "Datei konnte nicht gespeichert werden: {0}", "Не удалось сохранить файл: {0}"],
    // Efekt adları (arka uçtan)
    "Orijinal": ["Original", "Original", "Оригинал"],
    "Kadın": ["Woman", "Frau", "Женщина"],
    "Erkek": ["Man", "Mann", "Мужчина"],
    "Sincap": ["Chipmunk", "Streifenhörnchen", "Бурундук"],
    "Dev": ["Giant", "Riese", "Великан"],
    "İblis": ["Demon", "Dämon", "Демон"],
    "Cyborg": ["Cyborg", "Cyborg", "Киборг"],
    "Robot": ["Robot", "Roboter", "Робот"],
    "Uzaylı": ["Alien", "Alien", "Пришелец"],
    "Hayalet": ["Phantom", "Geist", "Призрак"],
    "Telsiz": ["Walkie-talkie", "Funkgerät", "Рация"],
    "Mağara": ["Cave", "Höhle", "Пещера"],
    "Özel": ["Custom", "Eigener", "Свой"],

    // Görüşme ekranı
    "Görüşme ekranı": ["Call screen", "Anrufansicht", "Экран звонка"],
    "Görüşme": ["Call", "Anruf", "Звонок"],
    "Sohbet": ["Chat", "Chat", "Чат"],
    "Odadakiler": ["People in the room", "Personen im Raum", "Участники комнаты"],
    "Odadaki kişi sayısı": ["Number of people in the room", "Anzahl der Personen im Raum", "Число участников в комнате"],
    "Arkadaşın": ["Your friend", "Dein Freund", "Твой друг"],
    "Sen": ["You", "Du", "Ты"],
    "{0} (sen)": ["{0} (you)", "{0} (du)", "{0} (ты)"],
    "Mikrofonun kapalı": ["Your mic is muted", "Dein Mikrofon ist stumm", "Микрофон выключен"],
    "Bağlanıyor…": ["Connecting…", "Verbinde…", "Подключение…"],
    "Bağlanıyor": ["Connecting", "Verbinde", "Подключение"],
    "Bağlı": ["Connected", "Verbunden", "Подключено"],
    "Bağlantı koptu": ["Connection lost", "Verbindung unterbrochen", "Связь потеряна"],
    "Bağlantı kuruldu.": ["Connected.", "Verbindung hergestellt.", "Соединение установлено."],
    "Bağlantı koptu, bekleniyor…": ["Connection lost, waiting…", "Verbindung unterbrochen, warte…", "Связь потеряна, ожидание…"],
    "Gelen bağlantı bekleniyor…": ["Waiting for an incoming connection…", "Warte auf eingehende Verbindung…", "Ожидание входящего подключения…"],
    "{0} ms": ["{0} ms", "{0} ms", "{0} мс"],
    "kayıp %{0}": ["loss {0}%", "Verlust {0} %", "потери {0}%"],
    "{0} üzerinden": ["via {0}", "über {0}", "через {0}"],
    "başka üye": ["another member", "ein anderes Mitglied", "другого участника"],
    "Güvenlik kodu: {0}": ["Safety code: {0}", "Sicherheitscode: {0}", "Код безопасности: {0}"],
    "{0} — karşı tarafta da aynı olmalı": ["{0} — it must be the same on the other side", "{0} — muss auf der anderen Seite gleich sein", "{0} — у собеседника он должен быть таким же"],
    "{0} ses düzeyi: %{1}": ["{0} volume: {1}%", "Lautstärke von {0}: {1} %", "Громкость {0}: {1}%"],
    "Odada": ["In the room", "Im Raum", "В комнате"],
    "Odada · {0} kişi": ["In the room · {0} people", "Im Raum · {0} Personen", "В комнате · участников: {0}"],
    "Odada yalnızsın": ["You're alone in the room", "Du bist allein im Raum", "Ты один в комнате"],
    "Uçtan uca şifreli": ["End-to-end encrypted", "Ende-zu-Ende-verschlüsselt", "Сквозное шифрование"],
    "Şifresiz": ["Not encrypted", "Unverschlüsselt", "Без шифрования"],
    "Parola girmediğin için görüşme şifresiz.": ["The call isn't encrypted because you didn't enter a password.", "Der Anruf ist unverschlüsselt, weil du kein Passwort eingegeben hast.", "Звонок не зашифрован, потому что пароль не введён."],
    "“{0}” odasına katıldın.": ["You joined the room “{0}”.", "Du bist dem Raum „{0}“ beigetreten.", "Ты вошёл в комнату «{0}»."],
    "{0} bağlandı.": ["{0} connected.", "{0} ist verbunden.", "{0} подключился."],
    "{0} odadan ayrıldı.": ["{0} left the room.", "{0} hat den Raum verlassen.", "{0} покинул комнату."],
    "Mikrofonu aç (M)": ["Unmute microphone (M)", "Mikrofon einschalten (M)", "Включить микрофон (M)"],
    "Mikrofonu sustur (M)": ["Mute microphone (M)", "Mikrofon stummschalten (M)", "Выключить микрофон (M)"],
    "Ses düzeyi": ["Volume", "Lautstärke", "Громкость"],
    "Gecikme": ["Latency", "Latenz", "Задержка"],
    "Kayıp": ["Loss", "Verlust", "Потери"],
    "Kurtarılan": ["Recovered", "Wiederhergestellt", "Восстановлено"],
    "Bitir": ["End", "Beenden", "Завершить"],
    "Oda sunucularıyla bağlantı koptu; odadakilerle konuşmaya devam edebilirsin ama yeni gelenler seni şu an bulamaz. Yeniden bağlanılıyor…": [
      "Lost connection to the room servers; you can keep talking to people in the room, but newcomers can't find you right now. Reconnecting…",
      "Verbindung zu den Raumservern unterbrochen; du kannst weiter mit den Leuten im Raum sprechen, aber Neue finden dich gerade nicht. Verbinde neu…",
      "Связь с серверами комнат потеряна; с участниками можно продолжать говорить, но новые люди сейчас тебя не найдут. Переподключение…"],
    "İkiniz de birbirinin kodunu girmelisiniz.": ["You both need to enter each other's code.", "Ihr müsst beide den Code des anderen eingeben.", "Вы оба должны ввести код друг друга."],
    "Program kapanıp açıldıysa kodlar değişir; yeni kodları paylaşın.": ["Codes change when the app restarts; share the new codes.", "Nach einem Neustart des Programms ändern sich die Codes; teilt die neuen Codes.", "После перезапуска программы коды меняются; обменяйтесь новыми."],
    "Mobil veri (hotspot) yerine ev Wi-Fi'ı deneyin.": ["Try home Wi-Fi instead of mobile data (hotspot).", "Versucht Heim-WLAN statt mobiler Daten (Hotspot).", "Попробуйте домашний Wi-Fi вместо мобильного интернета (точки доступа)."],

    // Sohbet
    "Henüz mesaj yok. Yazdıkların, gönderdiğin görseller ve dosyalar yalnızca bu görüşmedekilere gider; kimse kaydetmez.": [
      "No messages yet. What you write and the images and files you send go only to people in this call; nobody stores them.",
      "Noch keine Nachrichten. Was du schreibst und an Bildern und Dateien sendest, geht nur an die Personen in diesem Anruf; niemand speichert es.",
      "Сообщений пока нет. Текст, изображения и файлы получают только участники этого звонка; никто их не хранит."],
    "Dosya ya da görsel gönder": ["Send a file or image", "Datei oder Bild senden", "Отправить файл или изображение"],
    "Mesaj yaz…": ["Write a message…", "Nachricht schreiben…", "Напиши сообщение…"],
    "Gönder (Enter)": ["Send (Enter)", "Senden (Enter)", "Отправить (Enter)"],
    "Enter gönderir, Shift+Enter alt satır. Dosyaları pencereye sürükleyebilir, görselleri yapıştırabilirsin (Ctrl+V).": [
      "Enter sends, Shift+Enter adds a new line. You can drag files into the window and paste images (Ctrl+V).",
      "Enter sendet, Shift+Enter fügt eine neue Zeile ein. Du kannst Dateien ins Fenster ziehen und Bilder einfügen (Strg+V).",
      "Enter — отправить, Shift+Enter — новая строка. Файлы можно перетащить в окно, изображения — вставить (Ctrl+V)."],
    "Sohbete göndermek için bırak": ["Drop to send to the chat", "Zum Senden in den Chat loslassen", "Отпусти, чтобы отправить в чат"],
    "gönderiliyor": ["sending", "wird gesendet", "отправляется"],
    "✓ iletildi": ["✓ delivered", "✓ zugestellt", "✓ доставлено"],
    "bazılarına iletilemedi": ["not delivered to some", "an einige nicht zugestellt", "доставлено не всем"],
    "iletilemedi": ["not delivered", "nicht zugestellt", "не доставлено"],
    "hazırlanıyor…": ["preparing…", "wird vorbereitet…", "подготовка…"],
    "gönderildi": ["sent", "gesendet", "отправлено"],
    "iniyor": ["downloading", "wird geladen", "загружается"],
    "doğrulanıyor…": ["verifying…", "wird geprüft…", "проверка…"],
    "indi": ["downloaded", "heruntergeladen", "загружено"],
    "{0}/sn": ["{0}/s", "{0}/s", "{0}/с"],
    "Yeniden dene": ["Retry", "Erneut versuchen", "Повторить"],
    "İndir": ["Download", "Herunterladen", "Скачать"],
    "İndirmeyi iptal et": ["Cancel download", "Download abbrechen", "Отменить загрузку"],
    "Aç": ["Open", "Öffnen", "Открыть"],
    "Klasörde göster": ["Show in folder", "Im Ordner anzeigen", "Показать в папке"],
    "Büyük aç": ["Open full size", "Groß öffnen", "Открыть в полном размере"],

    // Ekran paylaşımı
    "Ekran paylaşımı": ["Screen sharing", "Bildschirmfreigabe", "Показ экрана"],
    "Ekranını paylaşanlar": ["People sharing their screen", "Personen, die ihren Bildschirm teilen", "Кто показывает экран"],
    "Ekranını paylaş": ["Share your screen", "Bildschirm teilen", "Показать свой экран"],
    "Ekran": ["Screen", "Bildschirm", "Экран"],
    "Ne paylaşılsın": ["What to share", "Was teilen", "Что показывать"],
    "Listeyi yenile": ["Refresh the list", "Liste aktualisieren", "Обновить список"],
    "Ekranlar": ["Screens", "Bildschirme", "Экраны"],
    "Pencereler": ["Windows", "Fenster", "Окна"],
    "simge durumunda": ["minimized", "minimiert", "свёрнуто"],
    "Bu programın sesini de paylaş": ["Also share this program's audio", "Ton dieses Programms mitteilen", "Передавать и звук этой программы"],
    "Yalnızca seçtiğin programın sesi gider; diğer programlar ve bildirimler duyulmaz.": ["Only the chosen program's audio is sent; other programs and notifications aren't heard.", "Nur der Ton des gewählten Programms wird gesendet; andere Programme und Benachrichtigungen sind nicht zu hören.", "Передаётся только звук выбранной программы; другие программы и уведомления не слышны."],
    "Yalnızca bu pencere görünür; masaüstün ve diğer pencerelerin görünmez. Pencereyi simge durumuna küçültürsen görüntü donar.": ["Only this window is visible; your desktop and other windows aren't. If you minimize the window, the picture freezes.", "Nur dieses Fenster ist sichtbar, dein Desktop und andere Fenster nicht. Minimierst du das Fenster, friert das Bild ein.", "Видно только это окно; рабочий стол и другие окна не видны. Если свернуть окно, изображение замрёт."],
    "Pencere paylaşılıyor. İzlemek isteyenler “İzle”ye basınca görüntü gider.": ["The window is being shared. Video is sent when someone presses “Watch”.", "Das Fenster wird geteilt. Das Bild wird gesendet, sobald jemand auf „Ansehen“ drückt.", "Окно показывается. Видео пойдёт, когда кто-то нажмёт «Смотреть»."],
    "Bir pencereni paylaşıyorsun": ["You're sharing a window", "Du teilst ein Fenster", "Ты показываешь окно"],
    "Pencere seçilemedi": ["Couldn't select the window", "Fenster konnte nicht ausgewählt werden", "Не удалось выбрать окно"],
    "Pencere bulunamadı; listeyi yenile": ["Window not found; refresh the list", "Fenster nicht gefunden; aktualisiere die Liste", "Окно не найдено; обнови список"],
    "Pencere simge durumunda; önce onu aç": ["The window is minimized; open it first", "Das Fenster ist minimiert; öffne es zuerst", "Окно свёрнуто; сначала открой его"],
    "Paylaşılan pencere kapandı": ["The shared window was closed", "Das geteilte Fenster wurde geschlossen", "Показываемое окно закрыто"],
    "Bu programın sesi ayrı alınamıyor": ["This program's audio can't be captured separately", "Der Ton dieses Programms kann nicht einzeln aufgenommen werden", "Звук этой программы нельзя захватить отдельно"],
    "Çözünürlük": ["Resolution", "Auflösung", "Разрешение"],
    "Kare hızı": ["Frame rate", "Bildrate", "Частота кадров"],
    "Bilgisayar sesini de paylaş": ["Also share computer audio", "Computerton mitteilen", "Передавать и звук компьютера"],
    "Oyun, video, müzik… Görüşmedeki konuşmalar yayına girmez.": ["Games, videos, music… Voices from the call aren't included.", "Spiele, Videos, Musik… Gespräche aus dem Anruf kommen nicht in die Übertragung.", "Игры, видео, музыка… Голоса из звонка в трансляцию не попадают."],
    "Paylaşmaya başla": ["Start sharing", "Freigabe starten", "Начать показ"],
    "Ekranını paylaşıyorsun": ["You're sharing your screen", "Du teilst deinen Bildschirm", "Ты показываешь экран"],
    "Yayınını gör": ["View your stream", "Deine Übertragung ansehen", "Посмотреть свою трансляцию"],
    "Yayın pencereni öne getir": ["Bring your stream window to the front", "Übertragungsfenster nach vorn holen", "Показать окно своей трансляции"],
    "Şu an ekranını paylaşmıyorsun": ["You aren't sharing your screen right now", "Du teilst deinen Bildschirm gerade nicht", "Ты сейчас не показываешь экран"],
    "HEVC kullanılamadı: izleyenlerden biri çözemiyor ya da ekran kartın bu biçimde kodlayamıyor.": ["HEVC couldn't be used: one of the viewers can't decode it, or your graphics card can't encode it.", "HEVC konnte nicht verwendet werden: Jemand, der zuschaut, kann es nicht dekodieren, oder deine Grafikkarte kann es nicht kodieren.", "HEVC использовать не удалось: кто-то из зрителей не может его декодировать или твоя видеокарта не умеет его кодировать."],
    "Yayının HEVC ile gidiyor ama bu bilgisayar HEVC'yi çözemiyor. İzleyenler yayını görüyor.": ["Your stream is being sent in HEVC, but this computer can't decode HEVC. Viewers can see it.", "Deine Übertragung wird in HEVC gesendet, aber dieser Computer kann HEVC nicht dekodieren. Die anderen sehen sie.", "Трансляция идёт в HEVC, но этот компьютер не может его декодировать. Зрители её видят."],
    "Paylaşımı durdur": ["Stop sharing", "Freigabe beenden", "Остановить показ"],
    "Paylaşılacak ekran bulunamadı.": ["No screen found to share.", "Kein Bildschirm zum Teilen gefunden.", "Не найден экран для показа."],
    "Donanım H.264 kodlayıcı bulunamadı; ekran kartı sürücünü güncellemeyi dene.": ["No hardware H.264 encoder found; try updating your graphics driver.", "Kein Hardware-H.264-Encoder gefunden; aktualisiere deinen Grafiktreiber.", "Аппаратный кодировщик H.264 не найден; попробуй обновить драйвер видеокарты."],
    "ekranın {0}p": ["your screen is {0}p", "dein Bildschirm hat {0}p", "у экрана {0}p"],
    "ekranın {0} Hz": ["your screen is {0} Hz", "dein Bildschirm hat {0} Hz", "у экрана {0} Гц"],
    "İzleyen her kişiye en fazla ~{0} Mbps gider (3 izleyici ≈ {1} Mbps yükleme). İnternetin yetmezse kalite kendiliğinden düşer; sesin bozulmasın diye hat asla doldurulmaz.": [
      "Each viewer gets up to ~{0} Mbps (3 viewers ≈ {1} Mbps upload). If your internet can't keep up, quality drops automatically; the line is never saturated, so your voice stays clear.",
      "Jeder Zuschauer erhält bis zu ~{0} Mbit/s (3 Zuschauer ≈ {1} Mbit/s Upload). Reicht dein Internet nicht, sinkt die Qualität automatisch; die Leitung wird nie ausgelastet, damit deine Stimme klar bleibt.",
      "Каждому зрителю уходит до ~{0} Мбит/с (3 зрителя ≈ {1} Мбит/с исходящего трафика). Если интернета не хватает, качество снижается само; канал никогда не забивается, чтобы голос не страдал."],
    "120 FPS'nin farkını yalnızca 120 Hz ve üstü ekranı olan izleyiciler görür.": ["Only viewers with a 120 Hz or faster screen will see the difference at 120 FPS.", "Den Unterschied von 120 FPS sehen nur Zuschauer mit einem Bildschirm ab 120 Hz.", "Разницу 120 FPS увидят только зрители с экраном 120 Гц и выше."],
    "4K 120 FPS'yi her ekran kartı çözemez; izleyicide takılırsa 60 FPS seç.": ["Not every graphics card can decode 4K at 120 FPS; if it stutters for viewers, choose 60 FPS.", "Nicht jede Grafikkarte kann 4K mit 120 FPS dekodieren; ruckelt es beim Zuschauer, wähle 60 FPS.", "Не каждая видеокарта декодирует 4K 120 FPS; если у зрителя тормозит, выбери 60 FPS."],
    "Bu ekran {0}×{1}; 4K için 4K bir ekran gerekir.": ["This screen is {0}×{1}; 4K requires a 4K screen.", "Dieser Bildschirm hat {0}×{1}; für 4K ist ein 4K-Bildschirm nötig.", "Этот экран {0}×{1}; для 4K нужен 4K-экран."],
    "Çözünürlük ve kare hızı seç.": ["Choose a resolution and frame rate.", "Wähle Auflösung und Bildrate.", "Выбери разрешение и частоту кадров."],
    "Ekran kartın {0} FPS kodlamayı desteklemiyor; {1} FPS ile paylaşılıyor.": ["Your graphics card can't encode {0} FPS; sharing at {1} FPS.", "Deine Grafikkarte kann keine {0} FPS kodieren; es wird mit {1} FPS geteilt.", "Видеокарта не поддерживает кодирование {0} FPS; показ идёт с {1} FPS."],
    "Bilgisayar sesi paylaşılamıyor: {0}": ["Can't share computer audio: {0}", "Computerton kann nicht geteilt werden: {0}", "Не удаётся передать звук компьютера: {0}"],
    "Ekranın paylaşılıyor. İzlemek isteyenler “İzle”ye basınca görüntü gider.": ["Your screen is being shared. Video is sent when someone presses “Watch”.", "Dein Bildschirm wird geteilt. Das Bild wird gesendet, sobald jemand auf „Ansehen“ drückt.", "Твой экран показывается. Видео пойдёт, когда кто-то нажмёт «Смотреть»."],
    "İzle": ["Watch", "Ansehen", "Смотреть"],
    "{0} kişi izliyor": ["{0} watching", "{0} schauen zu", "Смотрят: {0}"],
    "Henüz izleyen yok": ["No viewers yet", "Noch keine Zuschauer", "Пока никто не смотрит"],
    "izleyen olunca gönderilir": ["sent when someone watches", "wird gesendet, sobald jemand zuschaut", "отправится, когда кто-то начнёт смотреть"],
    "Ekran paylaşımı durdu: {0}": ["Screen sharing stopped: {0}", "Bildschirmfreigabe beendet: {0}", "Показ экрана остановлен: {0}"],
    "{0} ekranını paylaşıyor.": ["{0} is sharing their screen.", "{0} teilt den Bildschirm.", "{0} показывает экран."],
    "{0} ekranını paylaşıyor": ["{0} is sharing their screen", "{0} teilt den Bildschirm", "{0} показывает экран"],
    "sesli": ["with audio", "mit Ton", "со звуком"],
    "doğrudan bağlantı yok, görüntü gelmeyebilir": ["no direct connection, video may not arrive", "keine direkte Verbindung, Bild kommt evtl. nicht an", "нет прямого соединения, видео может не прийти"],
    "İzleme penceresini öne getir": ["Bring the viewer window to the front", "Zuschauerfenster nach vorne holen", "Показать окно просмотра"],
    "{0} adlı kişinin ekranını yeni pencerede izle": ["Watch {0}'s screen in a new window", "Bildschirm von {0} in neuem Fenster ansehen", "Смотреть экран {0} в новом окне"],
    "Biri": ["Someone", "Jemand", "Кто-то"],

    // İzleme penceresi
    "Paylaşılan ekran": ["Shared screen", "Geteilter Bildschirm", "Показываемый экран"],
    "Yayına bağlanılıyor…": ["Connecting to the stream…", "Verbinde mit der Übertragung…", "Подключение к трансляции…"],
    "CANLI": ["LIVE", "LIVE", "В ЭФИРЕ"],
    "Gelen kare hızı ve veri hızı": ["Incoming frame rate and data rate", "Eingehende Bild- und Datenrate", "Входящая частота кадров и скорость данных"],
    "Yayın sesini kapat (M)": ["Mute stream audio (M)", "Ton der Übertragung aus (M)", "Выключить звук трансляции (M)"],
    "Yayın sesini aç (M)": ["Unmute stream audio (M)", "Ton der Übertragung an (M)", "Включить звук трансляции (M)"],
    "Yayın ses düzeyi": ["Stream volume", "Lautstärke der Übertragung", "Громкость трансляции"],
    "Tam ekran (F ya da çift tıkla)": ["Full screen (F or double-click)", "Vollbild (F oder Doppelklick)", "Полный экран (F или двойной щелчок)"],
    "Tam ekrandan çık (Esc)": ["Exit full screen (Esc)", "Vollbild beenden (Esc)", "Выйти из полноэкранного режима (Esc)"],
    "İzlemeyi bitir": ["Stop watching", "Zuschauen beenden", "Закончить просмотр"],
    "Görüşme bitti.": ["The call has ended.", "Der Anruf ist beendet.", "Звонок завершён."],
    "Yayın sona erdi. Yeniden başlarsa burada görünecek.": ["The stream has ended. If it starts again, it will appear here.", "Die Übertragung ist beendet. Startet sie erneut, erscheint sie hier.", "Трансляция завершена. Если она начнётся снова, появится здесь."],
    "Yayıncıyla doğrudan bağlantı kurulamadı. Görüntü, başka bir üyenin internetini doldurup onun sesini bozmasın diye aracı üzerinden gönderilmiyor. Sesli görüşme aracı üzerinden sürüyor; bağlantı kurulunca görüntü kendiliğinden gelir.": [
      "Couldn't connect directly to the streamer. Video isn't sent through a relay so it doesn't fill up another member's internet and ruin their audio. The voice call continues through the relay; video will arrive by itself once a direct connection is made.",
      "Keine direkte Verbindung zum Streamer möglich. Das Bild wird nicht über ein anderes Mitglied weitergeleitet, damit dessen Internet nicht überlastet und sein Ton nicht gestört wird. Der Sprachanruf läuft über die Weiterleitung weiter; sobald eine Verbindung steht, kommt das Bild von selbst.",
      "Не удалось подключиться к транслирующему напрямую. Видео не передаётся через посредника, чтобы не забивать интернет другого участника и не портить ему звук. Голосовой звонок идёт через посредника; когда соединение установится, видео появится само."],
    "Görüntü bekleniyor…": ["Waiting for video…", "Warte auf Bild…", "Ожидание видео…"],
    "Yayın bekleniyor…": ["Waiting for the stream…", "Warte auf die Übertragung…", "Ожидание трансляции…"],
    "Bu bilgisayar bu yayını çözemiyor ({0}). Windows ve Microsoft Edge WebView2 güncel mi?": ["This computer can't decode this stream ({0}). Are Windows and Microsoft Edge WebView2 up to date?", "Dieser Computer kann diese Übertragung nicht dekodieren ({0}). Sind Windows und Microsoft Edge WebView2 aktuell?", "Этот компьютер не может декодировать трансляцию ({0}). Обновлены ли Windows и Microsoft Edge WebView2?"],
    "Görüntü işlemciyle çözülüyor (ekran kartı bu biçimi çözemiyor). Yüksek çözünürlükte bilgisayarı yorabilir; daha düşük kalite iste.": [
      "Video is decoded on the CPU (the graphics card can't decode this format). At high resolutions this can strain your computer; ask for lower quality.",
      "Das Bild wird vom Prozessor dekodiert (die Grafikkarte unterstützt dieses Format nicht). Bei hoher Auflösung kann das den Computer belasten; bitte um geringere Qualität.",
      "Видео декодируется процессором (видеокарта не поддерживает этот формат). При высоком разрешении это может нагружать компьютер; попроси качество пониже."],
    "Gelen kare hızı ve veri hızı. Görüntü ekran kartıyla çözülüyor (Görev Yöneticisi'nde GPU → \"Video Decode\" grafiği).": [
      "Incoming frame rate and data rate. Video is decoded on the graphics card (Task Manager → GPU → \"Video Decode\" graph).",
      "Eingehende Bild- und Datenrate. Das Bild wird von der Grafikkarte dekodiert (Task-Manager → GPU → Diagramm „Video Decode“).",
      "Входящая частота кадров и скорость данных. Видео декодируется видеокартой (Диспетчер задач → GPU → график «Video Decode»)."],
    "en fazla {0} FPS": ["up to {0} FPS", "bis zu {0} FPS", "до {0} FPS"],
    "Bu bilgisayardaki WebView2 sürümü video çözmeyi desteklemiyor. Microsoft Edge WebView2'yi güncelle.": ["The WebView2 version on this computer doesn't support video decoding. Update Microsoft Edge WebView2.", "Die WebView2-Version auf diesem Computer unterstützt keine Videodekodierung. Aktualisiere Microsoft Edge WebView2.", "Версия WebView2 на этом компьютере не поддерживает декодирование видео. Обнови Microsoft Edge WebView2."],
    "{0} — ekran paylaşımı · Ghost of 50cr4735": ["{0} — screen share · Ghost of 50cr4735", "{0} — Bildschirmfreigabe · Ghost of 50cr4735", "{0} — показ экрана · Ghost of 50cr4735"],
    "Yayın": ["Stream", "Übertragung", "Трансляция"],

    // ── Arka uçtan (Rust) gelen mesajlar ──
    "Görüşme sürüyor": ["A call is in progress", "Ein Anruf läuft", "Идёт звонок"],
    "Görüşme zaten sürüyor": ["A call is already in progress", "Es läuft bereits ein Anruf", "Звонок уже идёт"],
    "Görüşme yok": ["No active call", "Kein aktiver Anruf", "Нет активного звонка"],
    "Görüşme bitti": ["The call has ended", "Der Anruf ist beendet", "Звонок завершён"],
    "Kod anlaşılamadı. Şuna benzemeli: 85.102.33.4:51234": ["Couldn't read the code. It should look like: 85.102.33.4:51234", "Code nicht erkannt. Er sollte so aussehen: 85.102.33.4:51234", "Не удалось распознать код. Он должен выглядеть так: 85.102.33.4:51234"],
    "Oda adını yaz.": ["Enter the room name.", "Gib den Raumnamen ein.", "Введи название комнаты."],
    "Oda adı en fazla 64 karakter olabilir.": ["The room name can be at most 64 characters.", "Der Raumname darf höchstens 64 Zeichen lang sein.", "Название комнаты — не более 64 символов."],
    "Oda dolu ({0}/{1} kişi).": ["The room is full ({0}/{1} people).", "Der Raum ist voll ({0}/{1} Personen).", "Комната заполнена ({0}/{1} человек)."],
    "Oda dolu ({0} kişi); yeni gelen kabul edilmedi.": ["The room is full ({0} people); the newcomer wasn't admitted.", "Der Raum ist voll ({0} Personen); der Neue wurde nicht aufgenommen.", "Комната заполнена ({0} человек); новый участник не принят."],
    "Geçersiz kimlik": ["Invalid ID", "Ungültige ID", "Неверный идентификатор"],
    "Görsel verisi gelmedi": ["No image data received", "Keine Bilddaten empfangen", "Данные изображения не получены"],
    "Görsel çok büyük": ["Image is too large", "Bild ist zu groß", "Изображение слишком большое"],
    "Dosya henüz hazır değil": ["The file isn't ready yet", "Die Datei ist noch nicht bereit", "Файл ещё не готов"],
    "Görsel önizleme için çok büyük": ["Image is too large to preview", "Bild ist für die Vorschau zu groß", "Изображение слишком большое для предпросмотра"],
    "Dosya henüz inmedi": ["The file hasn't downloaded yet", "Die Datei ist noch nicht heruntergeladen", "Файл ещё не загружен"],
    "Görüşme sürerken deneme yapılamaz": ["You can't test during a call", "Während eines Anrufs ist kein Test möglich", "Во время звонка проверка недоступна"],
    "Zaten ekranını paylaşıyorsun": ["You're already sharing your screen", "Du teilst deinen Bildschirm bereits", "Ты уже показываешь экран"],
    "Bu pencere bir yayın penceresi değil": ["This window isn't a stream window", "Dieses Fenster ist kein Übertragungsfenster", "Это окно не является окном трансляции"],
    "Varsayılan ses cihazı bulunamadı": ["Default audio device not found", "Standard-Audiogerät nicht gefunden", "Аудиоустройство по умолчанию не найдено"],
    "'{0}' adında ses cihazı bulunamadı": ["No audio device named '{0}' found", "Kein Audiogerät namens „{0}“ gefunden", "Аудиоустройство «{0}» не найдено"],
    "Ses cihazları açılamadı": ["Couldn't open audio devices", "Audiogeräte konnten nicht geöffnet werden", "Не удалось открыть аудиоустройства"],
    "Mesaj çok uzun (en fazla {0} karakter).": ["Message is too long (max {0} characters).", "Nachricht ist zu lang (höchstens {0} Zeichen).", "Сообщение слишком длинное (не более {0} символов)."],
    "Dosya açılamadı: {0}": ["Couldn't open the file: {0}", "Datei konnte nicht geöffnet werden: {0}", "Не удалось открыть файл: {0}"],
    "Klasör gönderilemez; önce sıkıştır (zip).": ["Folders can't be sent; compress them first (zip).", "Ordner können nicht gesendet werden; zuerst komprimieren (zip).", "Папки отправлять нельзя; сначала заархивируй (zip)."],
    "Dosya çok büyük (en fazla {0} GB).": ["File is too large (max {0} GB).", "Datei ist zu groß (höchstens {0} GB).", "Файл слишком большой (не более {0} ГБ)."],
    "Dosya okunamadı: {0}": ["Couldn't read the file: {0}", "Datei konnte nicht gelesen werden: {0}", "Не удалось прочитать файл: {0}"],
    "Gönderen dosyayı artık paylaşmıyor.": ["The sender is no longer sharing the file.", "Der Absender teilt die Datei nicht mehr.", "Отправитель больше не делится файлом."],
    "Dosya bulunamadı": ["File not found", "Datei nicht gefunden", "Файл не найден"],
    "İndirme klasörü açılamadı: {0}": ["Couldn't open the download folder: {0}", "Download-Ordner konnte nicht geöffnet werden: {0}", "Не удалось открыть папку загрузок: {0}"],
    "Dosya oluşturulamadı: {0}": ["Couldn't create the file: {0}", "Datei konnte nicht erstellt werden: {0}", "Не удалось создать файл: {0}"],
    "Diskte yer yok: {0}": ["Not enough disk space: {0}", "Nicht genug Speicherplatz: {0}", "Недостаточно места на диске: {0}"],
    "Gönderen yanıt vermiyor (odadan ayrılmış olabilir).": ["The sender isn't responding (they may have left the room).", "Der Absender antwortet nicht (hat den Raum vielleicht verlassen).", "Отправитель не отвечает (возможно, покинул комнату)."],
    "Dosya bozuk geldi (doğrulama tutmadı). Yeniden indirmeyi dene.": ["The file arrived corrupted (verification failed). Try downloading again.", "Die Datei kam beschädigt an (Prüfung fehlgeschlagen). Versuche es erneut.", "Файл пришёл повреждённым (проверка не прошла). Попробуй скачать снова."],
    "Kişi {0}": ["Person {0}", "Person {0}", "Участник {0}"],
    "Port {0} açılamadı: {1}": ["Couldn't open port {0}: {1}", "Port {0} konnte nicht geöffnet werden: {1}", "Не удалось открыть порт {0}: {1}"],
    "UDP portu açılamadı: {0}": ["Couldn't open a UDP port: {0}", "UDP-Port konnte nicht geöffnet werden: {0}", "Не удалось открыть UDP-порт: {0}"],
    "{0}; daha basit gürültü bastırma kullanılıyor": ["{0}; using simpler noise suppression", "{0}; einfachere Rauschunterdrückung wird verwendet", "{0}; используется упрощённое шумоподавление"],
    "Çözülemeyen paket geldi ({0}) — parolalar farklı olabilir.": ["Received a packet that couldn't be decrypted ({0}) — the passwords may differ.", "Ein Paket konnte nicht entschlüsselt werden ({0}) — die Passwörter unterscheiden sich vielleicht.", "Пришёл пакет, который не удалось расшифровать ({0}) — возможно, пароли разные."],
    "{0}: şifreleme ayarı uyuşmuyor (iki tarafta da parola olmalı ya da hiçbirinde olmamalı).": ["{0}: encryption settings don't match (both sides need a password, or neither).", "{0}: Verschlüsselungseinstellungen passen nicht (beide Seiten brauchen ein Passwort oder keine).", "{0}: настройки шифрования не совпадают (пароль должен быть у обеих сторон или ни у одной)."],
    // Tor
    "Geçici Tor klasörü: {0}": ["Temporary Tor folder: {0}", "Temporärer Tor-Ordner: {0}", "Временная папка Tor: {0}"],
    "Tor iş parçacıkları: {0}": ["Tor threads: {0}", "Tor-Threads: {0}", "Потоки Tor: {0}"],
    "Tor ağına bağlanılıyor…": ["Connecting to the Tor network…", "Verbinde mit dem Tor-Netzwerk…", "Подключение к сети Tor…"],
    "Tor ağına bağlanılıyor… %{0}": ["Connecting to the Tor network… {0}%", "Verbinde mit dem Tor-Netzwerk… {0} %", "Подключение к сети Tor… {0}%"],
    "Tor hatası: {0}": ["Tor error: {0}", "Tor-Fehler: {0}", "Ошибка Tor: {0}"],
    "Tor ayarı: {0}": ["Tor settings: {0}", "Tor-Einstellungen: {0}", "Настройки Tor: {0}"],
    "Tor ağına bağlanılamadı ({0}). Bu ağda Tor engelli olabilir.": ["Couldn't connect to the Tor network ({0}). Tor may be blocked on this network.", "Keine Verbindung zum Tor-Netzwerk ({0}). Tor ist in diesem Netzwerk vielleicht gesperrt.", "Не удалось подключиться к сети Tor ({0}). Возможно, Tor заблокирован в этой сети."],
    "Oda Tor'da açılıyor (gizli adres yayınlanıyor)…": ["Opening the room on Tor (publishing the hidden address)…", "Raum wird in Tor geöffnet (versteckte Adresse wird veröffentlicht)…", "Комната открывается в Tor (публикуется скрытый адрес)…"],
    "Oda Tor'da açılıyor…": ["Opening the room on Tor…", "Raum wird in Tor geöffnet…", "Комната открывается в Tor…"],
    "Gizli hizmet ayarı: {0}": ["Hidden service settings: {0}", "Einstellungen des versteckten Dienstes: {0}", "Настройки скрытого сервиса: {0}"],
    "Gizli hizmet açılamadı: {0}": ["Couldn't start the hidden service: {0}", "Versteckter Dienst konnte nicht gestartet werden: {0}", "Не удалось запустить скрытый сервис: {0}"],
    "Gizli hizmet kapalı": ["Hidden service is off", "Versteckter Dienst ist aus", "Скрытый сервис выключен"],
    "Oda Tor'da açık. Arkadaşların aynı oda adı ve parolayla Ghost'ta katılabilir.": ["The room is open on Tor. Your friends can join in Ghost mode with the same room name and password.", "Der Raum ist in Tor geöffnet. Deine Freunde können im Ghost-Modus mit demselben Raumnamen und Passwort beitreten.", "Комната открыта в Tor. Друзья могут войти в режиме Ghost с тем же названием и паролем."],
    "Oda Tor'da açık (bağlantı zayıf).": ["The room is open on Tor (weak connection).", "Der Raum ist in Tor geöffnet (schwache Verbindung).", "Комната открыта в Tor (слабое соединение)."],
    "Tor bağlantısı toparlanıyor…": ["Tor connection is recovering…", "Tor-Verbindung wird wiederhergestellt…", "Соединение Tor восстанавливается…"],
    "Oda Tor'da açılamadı. İnternetini kontrol et.": ["Couldn't open the room on Tor. Check your internet.", "Raum konnte in Tor nicht geöffnet werden. Prüfe dein Internet.", "Не удалось открыть комнату в Tor. Проверь интернет."],
    "Odaya yeniden bağlanılıyor (Tor)…": ["Reconnecting to the room (Tor)…", "Verbinde erneut mit dem Raum (Tor)…", "Повторное подключение к комнате (Tor)…"],
    "Odaya Tor üzerinden bağlanılıyor…": ["Joining the room via Tor…", "Raum wird über Tor betreten…", "Подключение к комнате через Tor…"],
    "Odayı kuran kişiyle bağlantı koptu. Yeniden deneniyor…": ["Lost connection to the room's creator. Retrying…", "Verbindung zum Ersteller des Raums unterbrochen. Neuer Versuch…", "Связь с создателем комнаты потеряна. Повторная попытка…"],
    "Oda bulunamadı: odayı kuran kişi henüz açmamış olabilir (ya da ad/parola farklı). 15 sn sonra yeniden denenecek…": ["Room not found: its creator may not have opened it yet (or the name/password differs). Retrying in 15 s…", "Raum nicht gefunden: Der Ersteller hat ihn vielleicht noch nicht geöffnet (oder Name/Passwort weichen ab). Neuer Versuch in 15 s…", "Комната не найдена: создатель, возможно, ещё не открыл её (или название/пароль другие). Повтор через 15 с…"],
    "Odaya Tor üzerinden bağlandın. IP adresin kimseye görünmüyor.": ["You joined the room via Tor. Your IP address is hidden from everyone.", "Du bist dem Raum über Tor beigetreten. Deine IP-Adresse sieht niemand.", "Ты вошёл в комнату через Tor. Твой IP-адрес никому не виден."],
    // Ekran yakalama / kodlayıcı
    "Bu Windows sürümü ekran yakalamayı desteklemiyor (Windows 10 1903 ya da üstü gerekir).": ["This Windows version doesn't support screen capture (Windows 10 1903 or later is required).", "Diese Windows-Version unterstützt keine Bildschirmaufnahme (Windows 10 1903 oder neuer nötig).", "Эта версия Windows не поддерживает захват экрана (нужна Windows 10 1903 или новее)."],
    "Ekran seçilemedi": ["Couldn't select the screen", "Bildschirm konnte nicht ausgewählt werden", "Не удалось выбрать экран"],
    "Yakalama başlatılamadı": ["Couldn't start capture", "Aufnahme konnte nicht gestartet werden", "Не удалось начать захват"],
    "Bu bilgisayarda donanım H.264 kodlayıcı bulunamadı (ekran kartı sürücüsünü güncellemeyi dene).": ["No hardware H.264 encoder found on this computer (try updating the graphics driver).", "Auf diesem Computer wurde kein Hardware-H.264-Encoder gefunden (aktualisiere den Grafiktreiber).", "На этом компьютере не найден аппаратный кодировщик H.264 (попробуй обновить драйвер видеокарты)."],
    "{0} için donanım H.264 kodlayıcı yok": ["No hardware H.264 encoder for {0}", "Kein Hardware-H.264-Encoder für {0}", "Нет аппаратного кодировщика H.264 для {0}"],
    "Kodlayıcı açılamadı": ["Couldn't open the encoder", "Encoder konnte nicht geöffnet werden", "Не удалось открыть кодировщик"],
    "Kodlayıcıya ekran kartı bağlanamadı": ["Couldn't attach the graphics card to the encoder", "Grafikkarte konnte nicht an den Encoder gebunden werden", "Не удалось подключить видеокарту к кодировщику"],
    "Kodlayıcı {0}×{1} {2} FPS'yi desteklemiyor": ["The encoder doesn't support {0}×{1} at {2} FPS", "Der Encoder unterstützt {0}×{1} mit {2} FPS nicht", "Кодировщик не поддерживает {0}×{1} при {2} FPS"],
    "Kodlayıcı NV12 girdiyi kabul etmiyor": ["The encoder doesn't accept NV12 input", "Der Encoder akzeptiert keine NV12-Eingabe", "Кодировщик не принимает вход NV12"],
    "Kodlayıcı başlatılamadı": ["Couldn't start the encoder", "Encoder konnte nicht gestartet werden", "Не удалось запустить кодировщик"],
    "Kodlayıcı hatası ({0})": ["Encoder error ({0})", "Encoder-Fehler ({0})", "Ошибка кодировщика ({0})"],
    "Kodlayıcıya kare verilemedi": ["Couldn't pass a frame to the encoder", "Bild konnte nicht an den Encoder übergeben werden", "Не удалось передать кадр кодировщику"],
    "ekran kartı": ["graphics card", "Grafikkarte", "видеокарта"],
    "işlemci": ["CPU", "Prozessor", "процессор"],
    "Ekran kartı": ["Graphics card", "Grafikkarte", "Видеокарта"],
    "Ekran kartı bulunamadı": ["Graphics card not found", "Grafikkarte nicht gefunden", "Видеокарта не найдена"],
    "Direct3D 11 aygıtı açılamadı": ["Couldn't open the Direct3D 11 device", "Direct3D-11-Gerät konnte nicht geöffnet werden", "Не удалось открыть устройство Direct3D 11"],
    "Bilgisayar sesi yakalanamıyor (Windows 10 2004 ya da üstü gerekir)": ["Can't capture computer audio (Windows 10 2004 or later is required)", "Computerton kann nicht aufgenommen werden (Windows 10 2004 oder neuer nötig)", "Не удаётся захватить звук компьютера (нужна Windows 10 2004 или новее)"],
    "Bilgisayar sesi: Windows yanıt vermedi": ["Computer audio: Windows didn't respond", "Computerton: Windows hat nicht geantwortet", "Звук компьютера: Windows не ответила"],
    "Bilgisayar sesi başlatılamadı": ["Couldn't start computer audio", "Computerton konnte nicht gestartet werden", "Не удалось запустить захват звука компьютера"],
    "Ekran bulunamadı": ["Screen not found", "Bildschirm nicht gefunden", "Экран не найден"],
    "Ekran yayını başlatılamadı": ["Couldn't start screen sharing", "Bildschirmübertragung konnte nicht gestartet werden", "Не удалось начать показ экрана"],
  };

  // İçinde biçim (<b> vb.) olan cümleler: bütün olarak çevrilir (data-i18n).
  const H = {
    "IP adresini gizlemek istiyorsan <b>Ghost</b>'u seç. Normal odalar Ghost odalarından ayrıdır: buluşmak için herkes aynı modu seçmeli.": ["To hide your IP address, choose <b>Ghost</b>. Normal rooms are separate from Ghost rooms: everyone must choose the same mode to meet.", "Willst du deine IP-Adresse verbergen, wähle <b>Ghost</b>. Normale Räume sind von Ghost-Räumen getrennt: Um sich zu treffen, müssen alle denselben Modus wählen.", "Чтобы скрыть IP-адрес, выбери <b>Ghost</b>. Обычные комнаты отделены от Ghost-комнат: чтобы встретиться, все должны выбрать один режим."],
    "Bir kişi <b>Odayı kur</b>'a basar, diğerleri aynı ad ve parolayla <b>Odaya katıl</b>'a. Oda, kuran kişi açık kaldıkça vardır. Tor yüzünden ses biraz gecikir (yaklaşık yarım saniye) ve ekran paylaşımı yavaştır. Ghost odaları normal odalardan ayrıdır.": [
      "One person presses <b>Create room</b>, the others press <b>Join room</b> with the same name and password. The room exists as long as its creator stays online. Because of Tor, audio is slightly delayed (about half a second) and screen sharing is slow. Ghost rooms are separate from normal rooms.",
      "Eine Person drückt <b>Raum erstellen</b>, die anderen drücken mit demselben Namen und Passwort <b>Raum beitreten</b>. Der Raum besteht, solange sein Ersteller online bleibt. Wegen Tor ist der Ton etwas verzögert (etwa eine halbe Sekunde) und die Bildschirmfreigabe langsam. Ghost-Räume sind von normalen Räumen getrennt.",
      "Один человек нажимает <b>Создать комнату</b>, остальные — <b>Войти в комнату</b> с тем же названием и паролем. Комната существует, пока её создатель в сети. Из-за Tor звук немного запаздывает (примерно на полсекунды), а показ экрана работает медленно. Ghost-комнаты отделены от обычных."],
    "Odada şimdilik yalnızsın. Arkadaşlarına <b>oda adını</b> ve <b>parolayı</b> gönder; aynısını yazan herkes buraya katılır.": [
      "You're alone in the room for now. Send your friends the <b>room name</b> and <b>password</b>; everyone who enters them joins here.",
      "Du bist vorerst allein im Raum. Schick deinen Freunden den <b>Raumnamen</b> und das <b>Passwort</b>; wer beides eingibt, kommt hierher.",
      "Пока ты в комнате один. Отправь друзьям <b>название комнаты</b> и <b>пароль</b>; каждый, кто их введёт, окажется здесь."],
    "Arkadaşının da <b>senin kodunu</b> girip bağlanması bekleniyor.": [
      "Waiting for your friend to enter <b>your code</b> and connect too.",
      "Warte, bis dein Freund ebenfalls <b>deinen Code</b> eingibt und sich verbindet.",
      "Ждём, пока друг тоже введёт <b>твой код</b> и подключится."],
    "Arkadaşından ses gelmiyor. Programı kapatıp açtıysa <b>yeni kodunu</b> iste.": [
      "No audio from your friend. If they restarted the app, ask for their <b>new code</b>.",
      "Von deinem Freund kommt kein Ton. Hat er das Programm neu gestartet, frag nach seinem <b>neuen Code</b>.",
      "От друга нет звука. Если он перезапускал программу, попроси его <b>новый код</b>."],
    "Windows Güvenlik Duvarı sorduysa <b>İzin ver</b> deyin.": [
      "If Windows Firewall asks, choose <b>Allow</b>.",
      "Wenn die Windows-Firewall fragt, wählt <b>Zugriff zulassen</b>.",
      "Если брандмауэр Windows спросит, нажмите <b>Разрешить доступ</b>."],
    "Mikrofonun çok kısık. Windows'ta <b>Ayarlar → Ses → Giriş</b> seviyesini artır.": [
      "Your microphone is very quiet. Raise its level in Windows under <b>Settings → Sound → Input</b>.",
      "Dein Mikrofon ist sehr leise. Erhöhe den Pegel in Windows unter <b>Einstellungen → System → Sound → Eingabe</b>.",
      "Микрофон слишком тихий. Увеличь уровень в Windows: <b>Параметры → Звук → Ввод</b>."],
  };

  // ── Altyapı ─────────────────────────────────────────────────────────────
  const norm = (s) => s.replace(/\s+/g, " ").trim();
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

  const saved = (() => { try { return JSON.parse(localStorage.getItem("mokoko.dil")); } catch { return null; } })();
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
    document.documentElement.lang = l;
    if (save) { try { localStorage.setItem("mokoko.dil", JSON.stringify(l)); } catch {} }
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

  // Başka pencerede (izleme penceresi) dil değişince buna da uygula.
  window.addEventListener("storage", (e) => {
    if (e.key !== "mokoko.dil") return;
    try { setLang(JSON.parse(e.newValue), false); } catch {}
  });

  window.i18n = { t, tx, setLang, get lang() { return lang; }, locale: () => LOCALE[lang], names: NAMES,
    pct: (v) => (lang === "tr" ? "%" + v : lang === "de" ? v + " %" : v + "%") };
  window.t = t;
  window.tx = tx;

  // Sayfanın geri kalanı (app.js) bu dosyadan sonra yüklenir; ilk çeviri DOM hazır olunca.
  const start = () => {
    initMenu();
    document.documentElement.lang = lang;
    walk(document.body);
    syncMenu();
    obs.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRS });
    try { window.__TAURI__.core.invoke("dil_ayarla", { dil: lang }).catch(() => {}); } catch {}
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start);
  else start();
})();
