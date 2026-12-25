<p align="center">
<img src="../gui/ui/img/bayrak/en.svg" width="18" alt="">&nbsp;<a href="guide.md">English</a> &nbsp;·&nbsp;
<img src="../gui/ui/img/bayrak/tr.svg" width="18" alt="">&nbsp;<a href="guide.tr.md">Türkçe</a> &nbsp;·&nbsp;
<img src="../gui/ui/img/bayrak/de.svg" width="18" alt="">&nbsp;<b>Deutsch</b> &nbsp;·&nbsp;
<img src="../gui/ui/img/bayrak/ru.svg" width="18" alt="">&nbsp;<a href="guide.ru.md">Русский</a> &nbsp;·&nbsp;
<img src="../gui/ui/img/bayrak/zh.svg" width="18" alt="">&nbsp;<a href="guide.zh.md">中文</a>
</p>

<p align="center">
<a href="../README.de.md"><img src="img/logo.webp" width="104" alt="GOS"></a>
</p>

<h1 align="center">Anleitung</h1>

<p align="center">
Alle Funktionen Schritt für Schritt, mit Bildern.<br>Keine Zeit? Öffne GOS, gib deinen Namen ein, wähle <b>Normal</b>, trage den Raumnamen und das Passwort ein, die ihr ausgemacht habt, und klicke auf <b>Raum beitreten</b>.
</p>

<p align="center">
<a href="../README.de.md">Übersicht</a> &nbsp;·&nbsp;
<b>Anleitung</b> &nbsp;·&nbsp;
<a href="technical.de.md">Technische Details</a>
</p>

---

<p align="center">
<a href="#install">Installation</a> &nbsp;·&nbsp;
<a href="#first">Der erste Start</a> &nbsp;·&nbsp;
<a href="#rooms">Räume</a> &nbsp;·&nbsp;
<a href="#teams">Teams</a> &nbsp;·&nbsp;
<a href="#direct">Direkte Anrufe</a> &nbsp;·&nbsp;
<a href="#chat">Chat</a> &nbsp;·&nbsp;
<a href="#screen">Bildschirmfreigabe</a> &nbsp;·&nbsp;
<a href="#voices">Stimmen</a> &nbsp;·&nbsp;
<a href="#ghost">Ghost-Modus</a> &nbsp;·&nbsp;
<a href="#data">Deine Daten</a> &nbsp;·&nbsp;
<a href="#code">Ganz ohne Server</a> &nbsp;·&nbsp;
<a href="#trouble">Wenn etwas nicht klappt</a>
</p>

## <a id="install"></a>Installation

### Windows 10 und 11

**[GOS.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe)** ist eine einzelne Datei und braucht keine Installation. Lege sie in einen eigenen Ordner, zum Beispiel `Dokumente\GOS`, und doppelklicke sie. GOS bewahrt seine Daten direkt daneben auf.

**[GOS-Setup.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe)** installiert dieselbe App für dein Windows-Konto, ohne Administratorrechte. Du bekommst einen Eintrag im Startmenü, auf Wunsch eine Verknüpfung auf dem Desktop und einen Eintrag unter *Installierte Apps*, über den du GOS wieder entfernst. Findet das Setup ein portables GOS, bietet es an, dessen Daten zu übernehmen. Beim Deinstallieren bleiben deine Daten erhalten, solange du nichts anderes wählst.

- **„Der Computer wurde durch Windows geschützt“:** GOS ist nicht mit einem kostenpflichtigen Zertifikat signiert, deshalb kann Windows beim ersten Mal warnen. Klicke auf **Weitere Informationen → Trotzdem ausführen**.
- **Firewall:** Wähle **Zulassen**, wenn Windows fragt. Sonst kommt kein Gespräch zustande.

### Linux (64 Bit)

Lade **[GOS-x86_64.AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage)** herunter, mach es ausführbar und starte es:

```bash
chmod +x GOS-x86_64.AppImage
./GOS-x86_64.AppImage
```

Es aktualisiert sich selbst, genau wie die Windows-Version. Unter Ubuntu, Debian und Linux Mint kannst du stattdessen das `.deb` von der [Versionsseite](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest) installieren (`sudo apt install ./GOS_<Version>_amd64.deb`); zum Aktualisieren installierst du das neuere `.deb`. Das Symbol im Infobereich braucht AppIndicator-Unterstützung, unter GNOME die Erweiterung „AppIndicator and KStatusNotifierItem Support“. Was bei der Bildschirmfreigabe anders ist, steht [weiter unten](#linux).

### Android 9 oder neuer (ARM, 64 Bit)

<p align="center">
<img src="img/de/android.webp" width="100%" alt="Fünf Handys mit Anruf, Stimmeffekten, Kontakten, Ghost-Modus und Startbildschirm">
</p>

Öffne die Projektseite auf dem Handy, lade **[GOS.apk](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk)** herunter und tippe auf die Datei. Android fragt einmal, ob dein Browser Apps installieren darf. Weil GOS nicht im Play Store ist, kann auch Play Protect warnen.

Erlaube beim ersten Start, worum GOS dich bittet, damit Anrufe rechtzeitig ankommen:

- **Benachrichtigungen.** Ohne sie siehst du Anrufe nur, solange GOS auf dem Bildschirm ist.
- **Uneingeschränkte Akkunutzung.** Anrufe kommen pünktlich an, und GOS braucht sogar weniger Akku, weil das Handy beim Warten schlafen kann.
- **Autostart,** auf Handys mit dieser Einstellung (bei Honor und Huawei heißt sie *App-Start*). GOS bringt dich dorthin.

Einiges ist anders als am Computer:

- Damit du erreichbar bist, bleibt GOS im Hintergrund verbunden, und Android zeigt dafür eine stille Benachrichtigung. Nach einem Neustart verbindet sich GOS von selbst, sobald du das Handy entsperrst. Beides lässt sich in den Einstellungen abschalten (*Im Hintergrund verbunden bleiben*, *Beim Einschalten des Telefons starten*).
- Android fragt jedes Mal nach, wenn du den Handybildschirm teilst. Ab Android 10 kann auch der Ton des Handys mitgehen, manche Musik- und Film-Apps erlauben das aber nicht.
- *Bildschirm aufnehmen* findest du unter der Schaltfläche zum Teilen. Für ein Bildschirmfoto öffnest du im Gespräch die Benachrichtigungen und tippst in der Anrufbenachrichtigung auf *Bildschirmfoto*.
- Dateien aus Chats liegen in `Download/Ghost of 50cr4735`. Verschickte Bildschirmfotos und Aufnahmen landen dort im Unterordner `Kayıtlar`.
- RVC-Stimmen brauchen einen Computer. Die anderen Stimmen funktionieren auch auf dem Handy.
- Beim Deinstallieren werden deine Daten gelöscht. [Exportiere sie](#data) vorher.

### Updates

Beim Öffnen fragt GOS bei GitHub nach einer neueren Version und zeigt oben einen Hinweis. *Aktualisieren* lädt sie herunter und installiert sie, *Später* blendet den Hinweis bis zum nächsten Start aus. Bist du gerade im Gespräch, wartet der Neustart bis zum Ende. GOS installiert nur Dateien mit der Signatur des Entwicklers ([so funktioniert das](technical.de.md#releases)).

Diese Anfrage geht direkt an GitHub, GitHub kann also deine IP-Adresse sehen. Möchtest du das nicht, schalte in den Einstellungen *Beim Start nach Updates suchen* aus und klicke auf *Nach Updates suchen*, wann es dir passt.

## <a id="first"></a>Der erste Start

<p align="center">
<img src="img/de/w-start.webp" width="270" alt="Der Startbildschirm mit Name, Bild, Sprache und der Schaltfläche Weiter">
<img src="img/de/w-mode.webp" width="270" alt="Die Moduswahl: links Normal in Grün, rechts Ghost in Rot">
<img src="img/de/w-settings.webp" width="270" alt="Die Einstellungen mit Schaltern für Töne, Musik, Updates und direkte Anrufe sowie den Tastenkürzeln F12 und F10">
</p>

1. **Gib deinen Namen ein.** Mit einem Klick auf den Kreis daneben wählst du ein Bild. Beides sehen die Leute in deinen Gesprächen. Dein Gerät verkleinert das Bild vorher und entfernt versteckte Angaben, etwa wo ein Foto aufgenommen wurde.
2. **Wähle deine Sprache** und klicke auf **Weiter**.
3. **Wähle deinen Modus:** *Normal* für Tempo und Qualität, *Ghost* für [Privatsphäre](#ghost). Um euch zu treffen, müssen alle denselben Modus wählen. Ein Klick auf das Logo oben erklärt, wie der Modus funktioniert; mit **← Zurück** kommst du wieder zu dieser Auswahl.

Das Zahnrad oben links öffnet die **Einstellungen**: Töne und Musik, Updates, direkte Anrufe, Tastenkürzel, [Chatverlauf](#chat) und [deine Daten](#data).

**Das Fenster zu schließen beendet GOS nicht.** Es bleibt als Symbol neben der Uhr (unter dem Pfeil **^**, falls Windows es versteckt), du bist weiter erreichbar, und ein laufendes Gespräch geht einfach weiter. Ein Klick auf das Symbol holt das Fenster zurück. Zum Beenden klickst du es mit der rechten Maustaste an und wählst **Beenden**.

**GOS startet zusammen mit Windows,** ohne Fenster, damit dein Team dich anrufen kann. Möchtest du das nicht, schalte in den Einstellungen *Mit Windows starten* aus (unter Linux: *Beim Anmelden starten*).

| Taste | Was sie tut |
|---|---|
| **M** | Mikrofon aus und an |
| **+** und **−** | Lautstärke |
| **E**, **Umschalt+E** | nächster oder vorheriger Stimmeffekt |
| **F12** | Bildschirmfoto |
| **F10** | Bildschirmaufnahme starten und beenden |

F12 und F10 funktionieren auch, während ein Spiel im Vordergrund läuft. In den Einstellungen kannst du andere Tasten wählen.

## <a id="rooms"></a>Räume

<p align="center">
<img src="img/de/w-room.webp" width="400" alt="Der Reiter Raum mit Raumname, Raumpasswort und der Schaltfläche Raum beitreten">
<img src="img/de/w-call.webp" width="400" alt="Ein Raumanruf mit fünf Personen, ihren Verzögerungen und Lautstärkereglern und einer Bildschirmfreigabe zum Ansehen">
</p>

1. Gib einen **Raumnamen** und ein **Raumpasswort** ein und klicke auf **Raum beitreten**. Wer dieselben beiden eingibt, ist im selben Gespräch, bis zu 8 Personen.
2. Der Würfel denkt sich einen langen, zufälligen Namen und ein Passwort aus. **Einladungstext kopieren** kopiert beides, fertig zum Verschicken.
3. In der Liste siehst du, wer verbunden ist und mit welcher Verzögerung. Ein grüner Ring zeigt, wer gerade spricht. Jede Person hat einen Lautstärkeregler, und GOS merkt sich deine Einstellung.

Gut zu wissen:

- Wer ein anderes Passwort eingibt, landet in einem anderen Raum, und ihr bemerkt voneinander nichts.
- Können sich zwei Personen nicht direkt verbinden, leitet jemand anderes im Raum ihren Ton weiter. In der Liste steht dann *über* und der Name dieser Person.
- Mit Kopfhörern klingt es am saubersten. Nutzt jemand Lautsprecher, entfernt die Echounterdrückung, was GOS darüber abspielt.
- In den *Audioeinstellungen* änderst du Mikrofon, Kopfhörer, Qualität, Rauschunterdrückung, Echounterdrückung und automatische Verstärkung, auch mitten im Gespräch.
- **Sicherheitscode:** Fahre am Computer mit der Maus über eine Person, dann siehst du 12 Ziffern. Lest sie euch gegenseitig vor. Stimmen sie überein, sitzt niemand zwischen euch.

## <a id="teams"></a>Teams

<p align="center">
<img src="img/de/w-team.webp" width="400" alt="Ein Team mit seinen Mitgliedern, wer online ist und den Schaltflächen Anrufen und Alle anrufen">
</p>

Ein Team ist eine feste Gruppe von bis zu 8 Personen, die sich ohne Raumnamen und Passwort gegenseitig anrufen.

1. Öffne im Normal-Modus **Team**, gib unter *Name des neuen Teams* einen Namen ein und klicke auf **Gründen**.
2. Klicke auf **Einladungscode kopieren** und schick den Code deinen Freunden. Sie fügen ihn unter *Einladungscode* ein und klicken auf **Beitreten**. Das ist nur einmal nötig. Du kannst in bis zu 5 Teams sein.
3. Klicke ein Team an, um zu sehen, wer online, in einem anderen Gespräch oder offline ist. **Anrufen** ruft eine Person an, **Alle anrufen** das ganze Team. Du kommst sofort in das Gespräch des Teams und wartest dort.
4. Bei deinen Freunden klingelt es 30 Sekunden lang, und in der Ecke erscheint ein kleines Fenster, das ihrem Spiel die Tastatur lässt. **Annehmen** bringt sie zu dir. Lehnen sie ab, siehst du *Beschäftigt*. Geht niemand ran, sehen sie einen verpassten Anruf.

- Mit *Nicht stören* klingelt nichts, Anrufe erscheinen als verpasst.
- Wer den Einladungscode kennt, kann beitreten, und Mitglieder lassen sich nicht entfernen. Gerät der Code in falsche Hände, gründe ein neues Team.
- Im Ghost-Modus gibt es keine Teams. Du erscheinst dort als offline.

## <a id="direct"></a>Direkte Anrufe

<p align="center">
<img src="img/de/w-direct.webp" width="400" alt="Der Reiter Direkt mit deiner GOS-ID, dem Feld für die anzurufende ID und deinen Kontakten">
<img src="img/de/w-message.webp" width="400" alt="Eine Unterhaltung mit einem Kontakt, die letzte Nachricht ist zugestellt">
</p>

<p align="center">
<img src="img/de/w-ring.webp" width="330" alt="Das kleine Fenster bei einem Anruf mit Annehmen und Ablehnen">
</p>

Deine **GOS-ID** funktioniert wie eine Telefonnummer, zum Beispiel `GH5T-2K7M-R4PX-9CVB`. Dein Gerät erzeugt sie, wenn du GOS zum ersten Mal öffnest.

1. Öffne im Normal-Modus **Direkt** und kopiere deine ID. Gib sie nur Leuten, denen du vertraust, denn wer sie kennt, kann dich anrufen.
2. Gib die ID der anderen Person ein und klicke auf **Anrufen**.
3. Bei ihr klingelt es, mit deinem Namen und Bild. Lehnt sie ab, siehst du *Hat deinen Anruf abgelehnt*. Nach 30 Sekunden ohne Antwort sieht sie einen verpassten Anruf.

- **Kontakte:** *+ Kontakt hinzufügen* speichert eine ID unter einem Namen deiner Wahl. Diesen Namen siehst du auch, wenn die Person dich anruft.
- **Nachrichten:** Du kannst jemandem schreiben, ohne anzurufen. Die Nachricht wartet auf deinem Gerät, bis ihr beide GOS geöffnet habt; dann steht dort *✓ zugestellt*. Sie wird nie auf einem Server gespeichert.
- **Letzte Anrufe** zeigt die letzten 30 Anrufe.
- **Erreichbar sein:** Bis du deine ID kopierst oder zum ersten Mal jemanden anrufst, verbindet sich GOS für direkte Anrufe gar nicht mit den Treffpunkt-Servern. Danach bleibt es verbunden, damit es klingeln kann. Möchtest du das nicht, schalte in den Einstellungen *Direkte Anrufe empfangen* aus. Andere anrufen kannst du trotzdem.

## <a id="chat"></a>Chat und Dateien

<p align="center">
<img src="img/de/w-chat.webp" width="400" alt="Der Chat im Gespräch mit einem Bild, einem Video beim Herunterladen und dem Nachrichtenfeld">
<img src="img/de/w-history.webp" width="400" alt="Der Chatverlauf mit drei gespeicherten Unterhaltungen">
</p>

- **Enter** sendet, **Umschalt+Enter** beginnt eine neue Zeile. Sobald deine Nachricht angekommen ist, siehst du *✓ zugestellt*.
- **Dateien senden:** mit der Büroklammer, durch Ziehen in das Fenster oder bei Bildern mit **Strg+V**. Jede Datei darf bis zu 8 GB groß sein.
- **Dateien empfangen:** Bilder bis 25 MB erscheinen von selbst. Bei allem anderen entscheidest du mit *Herunterladen*. Gespeichert wird in `Downloads\Ghost of 50cr4735`.
- **Sicherheit:** Eine Datei wird nur gespeichert, wenn sie unbeschädigt angekommen ist. Programme (`.exe`, `.bat` usw.) öffnet der Chat nicht, er zeigt sie nur in ihrem Ordner.

**Dein Chatverlauf** bleibt verschlüsselt auf deinem Gerät. Er ist von Anfang an eingeschaltet. In den Einstellungen bestimmst du, welche Chats bleiben (Räume, Teams, direkte Anrufe, Verbindungen per Code), ob auch Dateien aufbewahrt werden und ob alte Nachrichten nach 7, 30 oder 90 Tagen verschwinden. Mit **Verlauf öffnen** liest du Unterhaltungen, speicherst Dateien noch einmal und löschst, was du möchtest.

Ghost-Chats werden nie gespeichert. Das entscheidet aber jeder für sich: Andere im Gespräch können den Chat auf ihrem Gerät behalten, und GOS weist nicht darauf hin.

## <a id="screen"></a>Bildschirmfreigabe

<p align="center">
<img src="img/de/w-viewer.webp" width="780" alt="Das Zuschauerfenster mit einem Rennspiel, das jemand mit 120 FPS teilt">
</p>

1. Klicke im Gespräch auf **Bildschirm teilen**. Wähle einen Bildschirm oder ein einzelnes Fenster, dann Auflösung, Bildrate und Komprimierung und ob der Computerton mitgeht. Mit **Freigabe starten** geht es los.
2. Die anderen sehen einen Hinweis mit der Schaltfläche **Ansehen**; das Bild öffnet sich in einem eigenen Fenster. Ein Doppelklick oder **F** macht es bildschirmfüllend, **M** schaltet den Ton der Übertragung stumm, ein Regler ändert ihre Lautstärke.
3. **Deine Übertragung ansehen** zeigt dir, was die anderen sehen.

<p align="center">
<img src="img/de/w-share.webp" width="400" alt="Die Freigabeoptionen: was geteilt wird, Auflösung, Bildrate, Komprimierung und Computerton">
</p>

So viel Upload braucht ein Zuschauer höchstens:

| | 30 FPS | 60 FPS | 120 FPS |
|---|---|---|---|
| **720p** | 3 Mbit/s | 4,5 Mbit/s | 7 Mbit/s |
| **1080p** | 6 Mbit/s | 9 Mbit/s | 14 Mbit/s |
| **2K** (1440p) | 10 Mbit/s | 16 Mbit/s | 25 Mbit/s |
| **4K** (2160p) | 18 Mbit/s | 28 Mbit/s | 45 Mbit/s |

- **Mehrere Zuschauer summieren sich,** weil kein Server dazwischensteht: 1080p mit 60 FPS für 3 Personen braucht etwa 27 Mbit/s. Reicht deine Leitung nicht, senkt GOS die Qualität von selbst und hebt sie später wieder an. Deine Stimme hat immer Vorrang.
- **Auflösung und Bildrate** können nicht höher sein als die deines Bildschirms. Den Unterschied bei 120 FPS sehen nur Zuschauer mit einem Bildschirm ab 120 Hz.
- **Komprimierung:** H.264 funktioniert überall. HEVC und AV1 brauchen für dasselbe Bild etwa 25 % weniger Upload, deine Grafikkarte muss sie aber kodieren können (AV1: NVIDIA RTX 40, AMD RX 7000, Intel Arc oder Core Ultra und neuer). HEVC müssen auch die Geräte der Zuschauer unterstützen.
- **Ein einzelnes Fenster:** Die anderen sehen nur dieses Fenster und hören nur dieses Programm. Desktop und Benachrichtigungen bleiben privat. Minimierst du das Fenster, friert sein Bild ein.
- **Der Computerton** umfasst Spiele, Videos und Musik, aber nie die Stimmen aus dem Gespräch.
- **Ohne direkte Verbindung kein Bild:** Erreicht dich ein Zuschauer nur über eine andere Person im Raum, funktionieren Ton und Chat, das Bild aber nicht.

### <a id="shots"></a>Bildschirmfotos und Aufnahmen

Im Gespräch macht **F12** ein Bildschirmfoto, und **F10** startet und beendet eine Aufnahme: MP4, bis 1080p mit 60 FPS, mit dem Computerton, aber ohne die Stimmen aus dem Gespräch. Ein kleines Fenster in der Ecke schickt das Ergebnis dann in den Chat oder löscht es. Wählst du nichts, wird es gelöscht.

Was du verschickst, bleibt auch im Ordner `Kayıtlar` neben `GOS.exe` liegen. Kann GOS dort nicht schreiben, findest du es unter *Bilder* oder *Videos*. Im Ghost-Modus wird es nach dem Gespräch gelöscht.

### <a id="linux"></a>Bildschirmfreigabe unter Linux

Teilen, Zuschauen, Ton, Bildschirmfotos und Aufnahmen funktionieren wie unter Windows, und ihr könnt euch gegenseitig über Systemgrenzen hinweg zusehen. Das sind die Unterschiede:

- **X11:** Bildschirm oder Fenster wählst du in GOS selbst.
- **Wayland:** Apps können deine Bildschirme dort nicht sehen, deshalb fragt der Desktop in einem eigenen Fenster, was geteilt werden soll. Dafür braucht er `xdg-desktop-portal` mit PipeWire; GNOME, KDE Plasma und wlroots-Desktops haben das.
- **Senden:** Die Arbeit macht die Grafikkarte, wenn GStreamer VA-API (Intel, AMD) oder NVENC (NVIDIA) anbietet, sonst der Prozessor. 1080p mit 60 FPS lastet dann etwa einen Prozessorkern aus, wähle auf schwächeren Computern also eine niedrigere Qualität. Mit einem aktuellen NVIDIA-Treiber nimm besser das `.deb`, denn das GStreamer im AppImage ist für dessen NVENC zu alt.
- **Zuschauen:** H.264 funktioniert mit dem AppImage immer. Zeigt das `.deb` kein Bild, installiere `gstreamer1.0-libav`. AV1 braucht den Decoder `vaav1dec` oder `dav1ddec`.
- **Der Computerton** braucht PulseAudio oder PipeWire. Eines davon hat jeder gängige Desktop.
- **F12 und F10** funktionieren unter X11 überall. Unter Wayland muss der Desktop globale Tastenkürzel unterstützen (KDE Plasma, GNOME ab 48, Hyprland), sonst wirken sie nur, solange ein GOS-Fenster vorne ist.
- **Deine eigene Übertragung:** Siehst du sie dir an, während du den ganzen Bildschirm teilst, entsteht ein Bild im Bild, denn Linux kann ein Fenster nicht aussparen.

## <a id="voices"></a>Stimmen

<p align="center">
<img src="img/de/w-effects.webp" width="400" alt="Die Liste der Stimmeffekte, darunter die KI-Stimmen">
<img src="img/de/w-sound.webp" width="400" alt="Die Audioeinstellungen: Mikrofon, Kopfhörer, Qualität, Rausch- und Echounterdrückung und automatische Verstärkung">
</p>

Öffne **Stimmeffekt** und klicke eine Stimme an, vor oder während eines Gesprächs. **Stimme testen** spielt dir deine Stimme mit dem Effekt vor (setz dafür Kopfhörer auf). Im Gespräch wechselt **E** zur nächsten. Der Effekt entsteht auf deinem eigenen Gerät, deine Freunde brauchen also nichts Besonderes, um ihn zu hören.

| Stimme | So klingt sie |
|---|---|
| 🎙️ **Original** | deine eigene Stimme, unverändert |
| 👩 **Frau** | eine Frauenstimme, egal wer spricht |
| 👨 **Mann** | eine Männerstimme, egal wer spricht |
| 🐿️ **Streifenhörnchen** | winzig und hoch, wie aus einem Zeichentrickfilm |
| 🗿 **Riese** | tief und gewaltig, in einer weiten Halle |
| 😈 **Dämon** | zwei knurrende Schichten mit dunklem Hall |
| 🦾 **Cyborg** | du und eine Maschine im Gleichklang |
| 🤖 **Roboter** | der klassische sprechende Roboter |
| 👽 **Alien** | hoch und wabernd, von einem anderen Planeten |
| 👻 **Geist** | ein Flüstern mit zitterndem Schatten |
| 📻 **Funkgerät** | knisternder Funk mit einem „Kschht“ am Ende |
| 🏔️ **Höhle** | deine Worte hallen von den Felsen zurück |
| 👾 **8-bit** | eine alte Spielkonsole singt, was du sagst |
| 🎛️ **Eigener** | Tonhöhe und Klangfarbe stellst du selbst ein |

**KI-Stimmen** machen aus deiner Stimme die eines Modells; deine Worte und deine Betonung bleiben. GOS bringt kein Modell mit und lädt nie von selbst eines herunter.

- **Beatrice 2** läuft auf dem Prozessor, verzögert um etwa 30 ms und funktioniert auch auf dem Handy. *Project Beatrice* führt dich zur offiziellen Stimme Tsukuyomi-chan: Stimme den Bedingungen auf der [offiziellen Seite](https://prj-beatrice.com/2.0.0-rc.0-official-model-1-terms.html) zu, lade die `.zip` herunter und wähle sie in GOS aus. Mit *+ Modell hinzufügen* kannst du auch eigene Modelle nutzen (Beatrice 2 **2.0.0-rc**, als `.zip` oder `.toml`).
- **RVC v2** läuft auf der Grafikkarte und verzögert um etwa 150 ms, auf manchen Karten bis 300 ms. *RVC-Unterstützung installieren* lädt die nötigen Zusatzdateien einmal herunter (281 MB, unter Linux 302 MB). Danach fügst du ein Modell mit Tonhöhe hinzu (`.pth` oder `.zip`). *AI LAB Türkiye* öffnet die [Modellseite](https://huggingface.co/ailabturkiye/models) dieser Community. Unter Linux brauchst du außerdem einen Vulkan-Treiber: Im NVIDIA-Treiber ist er enthalten, für AMD und Intel heißt er `mesa-vulkan-drivers`.
- **Deine echte Stimme rutscht nicht durch:** Während eine Stimme lädt oder wenn sie sich nicht öffnen lässt, sendet GOS Stille.
- **Jedes Modell hat eigene Nutzungsbedingungen,** und für ihre Einhaltung bist du verantwortlich. Nutze die Stimme einer echten Person nicht ohne deren Erlaubnis.

## <a id="ghost"></a>Ghost-Modus

<p align="center">
<img src="img/de/w-ghost-room.webp" width="400" alt="Der Ghost-Bildschirm mit den Schaltflächen Raum erstellen und Raum beitreten">
<img src="img/de/w-ghost-call.webp" width="400" alt="Ein Ghost-Raum: Alle sind über Tor verbunden, neben jeder Person steht der Sicherheitscode">
</p>

Im Ghost-Modus läuft alles über das Tor-Netzwerk. Deine Gesprächspartner erfahren deine IP-Adresse nicht, und dein Internetanbieter erfährt nicht, mit wem du sprichst.

1. Alle wählen **Ghost** und geben denselben Raumnamen und dasselbe Passwort ein. Schick beides deinen Freunden auf einem sicheren Weg.
2. **Eine Person** klickt auf **Raum erstellen**, die anderen auf **Raum beitreten**. Den Raum gibt es, solange diese Person online bleibt. Geht sie und kommt zurück, verbinden sich die anderen von selbst wieder.
3. Die erste Verbindung kann 10 bis 60 Sekunden dauern. Die Raumkarte zeigt, wie weit Tor ist.

Das ist anders als im Normal-Modus:

- **Nur Räume:** Teams und direkte Anrufe gibt es nicht. Ghost-Räume und normale Räume sind getrennt, auch bei gleichem Namen und Passwort.
- **Nichts wird gespeichert:** kein Raumname, keine Lautstärken, kein Chat. Empfangene Dateien liegen in einem temporären Ordner und werden nach dem Gespräch gelöscht. Möchtest du eine behalten, kopiere sie während des Gesprächs an einen anderen Ort.
- **Mehr Verzögerung, weniger Bild:** Der Ton braucht hin und zurück etwa 300–700 ms, Bildschirme gehen mit höchstens 720p und 30 FPS über die Leitung.
- **Der [Sicherheitscode](#rooms)** steht direkt neben jeder Person.
- **Gleichmäßiger Datenverbrauch:** GOS sendet die ganze Zeit gleich viele Daten, damit niemand von außen erkennt, wann du sprichst. Das sind zusammen etwa 200 MB pro Stunde, bei der Person, die den Raum erstellt hat, so viel für jeden, der beigetreten ist. Behalte das bei mobilen Daten im Blick.

### Was Ghost nicht kann

- **Deine Stimme, was du schreibst und der Bildschirm, den du teilst, können dich trotzdem verraten.** Tor verbirgt nur deine Netzwerkadresse.
- **Die Leute im Raum hören alles.** Lade nur ein, wem du vertraust.
- **Manche Netze sperren Tor,** zum Beispiel in der Schule, bei der Arbeit oder in manchen Ländern. Bridges werden noch nicht unterstützt.
- **Anfang und Ende eines Gesprächs sind erkennbar,** wenn jemand deine Verbindung beobachtet, aber nicht, mit wem du sprichst. Ein sehr mächtiger Beobachter, der beide Seiten zugleich sieht, könnte versuchen, die Zeiten abzugleichen.
- **Dateien, die du außerhalb von GOS öffnest, hinterlassen Spuren,** etwa in der Liste zuletzt verwendeter Dateien von Windows.
- **Ein kompromittiertes Gerät** (Schadsoftware, jemand nimmt deinen Bildschirm auf) kann kein Modus schützen.
- **Bevor du einen Modus wählst,** war GOS vielleicht schon online: Es fragt GitHub nach Updates, und wenn du in einem Team bist oder deine GOS-ID weitergegeben hast, verbindet es sich mit den Treffpunkt-Servern. Soll das niemand sehen, schalte *Beim Start nach Updates suchen* und *Direkte Anrufe empfangen* aus und tritt auf diesem Gerät keinem Team bei.

Wie der Ghost-Modus innen arbeitet, steht in den [technischen Details](technical.de.md#ghost).

## <a id="data"></a>Deine Daten

<p align="center">
<img src="img/de/w-export.webp" width="400" alt="Deine Daten mit einem Passwort exportieren">
<img src="img/de/w-destroy.webp" width="400" alt="Das Fenster Deine Existenz auslöschen mit der Liste dessen, was gelöscht wird">
</p>

Name, Bild, Einstellungen, Teams, Kontakte und Schlüssel liegen in einer einzigen verschlüsselten Datei namens `GOS-data.gos`. Sie befindet sich im selben Ordner wie `GOS.exe` oder in `%LOCALAPPDATA%\com.mokoko.app`, wenn GOS dort nicht schreiben kann. Unter Linux liegt sie in `~/.local/share/com.mokoko.app`. Den genauen Ort zeigt *Einstellungen → Deine Daten*.

Die Datei auf einen anderen Computer zu kopieren genügt nicht, denn sie lässt sich nur mit deinem Konto auf diesem Gerät öffnen. Nutze stattdessen:

- **Exportieren** packt alles, auf Wunsch samt Chatverlauf, in eine Datei mit Passwort. Diese Datei **ist deine Identität**: Wer sie und das Passwort hat, kann als du auftreten. Vergisst du das Passwort, kann niemand sie öffnen.
- **Importieren** ersetzt die Daten auf diesem Gerät durch den Inhalt einer solchen Datei und startet GOS neu. Ein falsches Passwort ändert nichts. Nutze dieselbe Identität nicht auf zwei Geräten gleichzeitig.
- **Deine Existenz auslöschen** lässt dich ein Wort eintippen, verlässt deine Teams und löscht dann die Datendatei, die Schlüssel und den Chatverlauf unwiederbringlich. Auf Wunsch verschwinden auch die KI-Stimmen und die Dateien aus Chats.

Was außerhalb seiner Reichweite liegt, kann GOS nicht löschen: exportierte Sicherungen, Kopien von Windows oder einem Cloud-Dienst und alles, was deine Freunde gespeichert haben. Im Ghost-Modus nimmt es außerdem zu keinem Server Kontakt auf, deine Teams führen dich also weiter als offline. Wechsle vorher zu Normal, wenn sie sehen sollen, dass du gegangen bist.

## <a id="code"></a>Ganz ohne Server

Zwei Personen können sich auch ohne die Treffpunkt-Server verbinden, zum Beispiel wenn ein Netz sie sperrt:

1. Öffne im Normal-Modus **Direkt** und dann ganz unten **Verbindung ohne Server (mit IP-Code)**.
2. Schickt euch gegenseitig eure Verbindungscodes (**Code kopieren**). Ein Code enthält eine IP-Adresse, gib deinen also nur Leuten, denen du vertraust.
3. Tragt auf beiden Seiten den Code des anderen und dasselbe **gemeinsame Passwort** ein und klickt auf **Verbinden**.

Nach einem Neustart von GOS kann sich dein Code ändern. Schick dann den neuen.

## <a id="trouble"></a>Wenn etwas nicht klappt

### Ihr kommt nicht zusammen

| Was du siehst | Was hilft |
|---|---|
| Im Raum erscheint niemand | Prüft, ob alle denselben Modus gewählt und denselben Raumnamen und dasselbe Passwort eingegeben haben. Schon ein anderer Buchstabe ergibt einen anderen Raum. |
| In der Schule, bei der Arbeit oder im Hotel geht es nicht | Solche Netze sperren oft die Treffpunkt-Server (TCP-Port 1883). Versuch ein anderes Netz oder die [Verbindung ohne Server](#code). |
| Ihr seht euch, aber die Verbindung kommt nicht zustande | Erlaube GOS in der Firewall. Mobilfunknetze blockieren direkte Verbindungen oft, versuch es mit WLAN. Eine dritte Person im Raum kann den Ton weiterleiten. |
| *„Dein Netzwerk ist schwierig (symmetrisches NAT)“* | Oft klappt es trotzdem, wenn das Netz deines Freundes geeignet ist. Der letzte Ausweg ist eine Portweiterleitung. |

**Portweiterleitung:** Leite in den Einstellungen deines Routers (meist unter `192.168.1.1`) den UDP-Port **5000** an deinen Computer weiter. Bei der [Verbindung ohne Server](#code) gibt dein Freund dann die IP-Adresse aus deinem Code mit `:5000` am Ende ein, zum Beispiel `203.0.113.24:5000`. Du trägst seinen Code wie gewohnt ein.

### Etwas klingt falsch

| Was du hörst | Was hilft |
|---|---|
| Jemand ist zu leise | *Automatische Verstärkung* arbeitet auf dem Gerät der sprechenden Person. Sie sollte sie einschalten und ihr Mikrofon in Windows unter *Einstellungen → System → Sound → Eingabe* lauter stellen. Du kannst auch ihren Regler höher ziehen. |
| Du hörst dich selbst | Die Lautsprecher der anderen Person erreichen ihr Mikrofon. Sie sollte *Echounterdrückung* einschalten oder Kopfhörer tragen. GOS entfernt nur den eigenen Ton, nicht den eines Spiels. |

### Anrufe klingeln nicht

| Was passiert | Was hilft |
|---|---|
| Deine Freunde können dich nicht anrufen | GOS muss laufen, das Symbol neben der Uhr genügt. Erlaube auf dem Handy Benachrichtigungen und die uneingeschränkte Akkunutzung. |
| Es klingelt, aber du siehst kein Fenster | Ein Spiel im exklusiven Vollbild kann es verdecken. Stell das Spiel auf randloses Fenster um. |
| Jemand erscheint online, ist es aber nicht | Nach einem Stromausfall dauert es bis zu 2,5 Minuten, bis andere es bemerken, bei einem im Hintergrund wartenden Handy bis zu 9 Minuten. |

### Die Bildschirmfreigabe macht Ärger

| Was passiert | Was hilft |
|---|---|
| Die Freigabe startet unter Windows nicht | Sie braucht eine Grafikkarte, die H.264 kodieren kann. Karten von Intel, NVIDIA und AMD aus etwa den letzten 10 Jahren können das. |
| Ein Zuschauer sieht kein Bild | Wähle H.264 als Komprimierung. Für HEVC braucht Windows unter Umständen die kostenlosen „HEVC-Videoerweiterungen“ aus dem Microsoft Store. |
| Das Bild ruckelt bei 4K und 120 FPS | Nicht jede Grafikkarte kann so viel dekodieren. Wähle 60 FPS. |

Klappt es immer noch nicht? [Eröffne ein Issue](https://github.com/50cr4735/ghost-of-50cr4735/issues) und beschreibe, was du siehst.
