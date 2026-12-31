<p align="center">
<a href="technical.md"><img src="img/lang/en.webp" width="94" alt="English"></a>
<a href="technical.tr.md"><img src="img/lang/tr.webp" width="94" alt="Türkçe"></a>
<a href="technical.de.md"><img src="img/lang/de-on.webp" width="94" alt="Deutsch"></a>
<a href="technical.ru.md"><img src="img/lang/ru.webp" width="94" alt="Русский"></a>
<a href="technical.zh.md"><img src="img/lang/zh.webp" width="94" alt="中文"></a>
</p>

<p align="center">
<a href="../README.de.md"><img src="img/logo.webp" width="104" alt="GOS"></a>
</p>

<h1 align="center">Technische Details</h1>

<p align="center">
Was in GOS steckt, wie es Gespräche privat hält und wie du es selbst baust.<br>Du möchtest wissen, wie man die App benutzt? Das steht in der <a href="guide.de.md">Anleitung</a>.
</p>

<p align="center">
<a href="../README.de.md">Übersicht</a> &nbsp;·&nbsp;
<a href="guide.de.md">Anleitung</a> &nbsp;·&nbsp;
<b>Technische Details</b>
</p>

---

<p align="center">
<a href="#features">Auf einen Blick</a> &nbsp;·&nbsp;
<a href="#encryption">Verschlüsselung</a> &nbsp;·&nbsp;
<a href="#ghost">Ghost-Modus</a> &nbsp;·&nbsp;
<a href="#rooms">Räume und Anrufe</a> &nbsp;·&nbsp;
<a href="#chat">Chat</a> &nbsp;·&nbsp;
<a href="#screen">Bildschirmfreigabe</a> &nbsp;·&nbsp;
<a href="#video">Videoanrufe</a> &nbsp;·&nbsp;
<a href="#voices">Stimmeffekte</a> &nbsp;·&nbsp;
<a href="#data">Datendatei</a> &nbsp;·&nbsp;
<a href="#resources">Ressourcen</a> &nbsp;·&nbsp;
<a href="#build">Bauen</a> &nbsp;·&nbsp;
<a href="#releases">Versionen</a> &nbsp;·&nbsp;
<a href="#cli">Kommandozeile</a> &nbsp;·&nbsp;
<a href="#architecture">Architektur</a> &nbsp;·&nbsp;
<a href="#licenses">Lizenzen</a>
</p>

## <a id="features"></a>Auf einen Blick

GOS ist in Rust geschrieben. Die App (Tauri 2, Oberfläche in schlichtem HTML, CSS und JavaScript) und eine kleine Kommandozeilenversion nutzen dieselbe Anruf-Engine. Diese Bausteine bestimmen, wie ein Gespräch klingt und was es nach außen verrät:

| Funktion | Was sie tut |
|---|---|
| **Opus** (48 kHz, Vollband, 20 ms, VBR, Komplexität 10) | Weit besser als Telefonqualität bei geringer Bandbreite (~40 kbit/s Sprache, ~80 kbit/s mit Redundanz bei Verlust) |
| **DeepFilterNet3-Rauschunterdrückung** (CPU, 10 ms Latenz) | Entfernt Hintergrundgeräusche wie Lüfter, Verkehr, Brummen, Tastatur- und Mausklicks, ohne die Sprache anzutasten |
| **Echounterdrückung** | Du kannst über Lautsprecher sprechen: Was sie abspielen, wird gelernt und aus dem Mikrofon entfernt, sodass andere sich nicht selbst hören. Mit Kopfhörern bleibt der Ton unverändert. Fügt 2,7 ms hinzu |
| **Automatische Verstärkungsregelung (AGC) + Limiter** | Hebt leise Mikrofone auf einen Standardpegel (~-18 dBFS). Passt sich nur beim Sprechen an, pumpt kein Rauschen hoch und übersteuert nie |
| **Einstellungen im Gespräch** | Mikrofon, Lautsprecher, Tonqualität, Rauschunterdrückung und automatische Verstärkung lassen sich auch während des Gesprächs ändern; nur das geänderte Gerät wird neu geöffnet, das Gespräch läuft weiter |
| **Adaptiver Jitter-Puffer** | Sortiert verspätete oder vertauschte Pakete. Die Verzögerung folgt dem Netz auf die Millisekunde: Sie wächst genau so weit, wie Pakete sich verspäten; überflüssige Verzögerung wird durch unmerklich schnelleres Sprechen (gleiche Tonhöhe) abgebaut, statt Ton wegzulassen |
| **Paketredundanz** | Solange Pakete verloren gehen, trägt jedes Paket zusätzlich eine Kopie des vorherigen Frames, so werden einzelne Verluste in **voller Qualität** wiederhergestellt. Nach 30 s ohne Verlust entfällt die Kopie, das spart Upload. Ghost-Räume senden sie immer, damit die Paketgröße nichts verrät |
| **Eigene PLC** (Tonhöhenwiederholung) | Bei aufeinanderfolgenden Verlusten wird die letzte Grundperiode wiederholt und sanft ausgeblendet, danach weich in echtes Audio übergeblendet. Kein Klicken oder Knacken |
| **Taktdrift-Korrektur** | Die Latenz wächst nicht mit der Zeit, wenn zwei Soundkarten mit leicht unterschiedlichem Takt laufen |
| **Stimmverzerrer** (14 Effekte) | Frau, Roboter, Cyborg, Dämon, Funkgerät, Höhle… Sofort umschaltbar während des Anrufs; die Gegenseite hört die veränderte Stimme |
| **Treffpunkt und Raum erstellen** (bis zu 8 Personen) | An einem Treffpunkt landen alle, die denselben Namen und dasselbe Passwort eingeben, im selben Anruf. Ein erstellter Raum liegt in der Hand seines Erstellers: Er kann stummschalten, entfernen und sperren. Jeder hört jeden direkt; können sich zwei nicht direkt verbinden, wird ihr Audio automatisch über ein anderes Mitglied weitergeleitet |
| **Direkte Anrufe** | Jeder hat eine **GOS-ID** (`XXXX-XXXX-XXXX-XXXX`). Gib die ID einer Person ein und ruf sie an wie mit einem Telefon: Bei ihr klingelt es, sie nimmt an oder lehnt ab. Mit *Nicht stören* klingelt nichts, der Anruf erscheint als verpasst. Speichere Personen unter einem beliebigen Namen in deinen **Kontakten** und ruf sie mit einem Klick an oder **schreib** ihnen |
| **Teams** | Einmal mit einem Einladungscode beitreten, dann sehen, wer online ist, und **einander anrufen** wie bei Discord. Es klingelt auch, wenn die App nur als Symbol im Infobereich läuft |
| **Chat** | Textnachrichten, Bilder (mit Vorschau im Chat) und Dateien bis 8 GB, von Person zu Person, Ende-zu-Ende-verschlüsselt und mit SHA-256 geprüft |
| **Datei-Metadaten entfernen** | Löscht Ort, Gerät, Datum und Autor aus Bildern, Videos, Tondateien und Dokumenten, bevor sie verschickt werden, ohne sie neu zu komprimieren |
| **Videoanrufe** (bis 720p mit 30 FPS) | Das Kamerabild geht direkt und Ende-zu-Ende-verschlüsselt an alle, die zusehen. Es lässt sich in jedem Gespräch einschalten |
| **Bildschirmfreigabe** (720p mit 30 FPS bis 4K mit 120 FPS) | GPU-Aufnahme + Hardware-Kodierung in der gewählten Komprimierung: H.264 (Standard), HEVC oder AV1 (Intel Quick Sync / NVIDIA NVENC / AMD AMF), Hardware-Dekodierung bei den Zuschauern. Kann Computer-Audio einschließen |
| **Bildschirmfotos und Bildschirmaufnahme** | Während eines Gesprächs macht F12 ein Bildschirmfoto, F10 startet und beendet eine Bildschirmaufnahme (H.264-MP4 bis 1080p60 mit Computer-Audio; Gesprächsstimmen werden nicht aufgenommen). Ein kleines Fenster unten rechts teilt sie im Chat (sie bleiben im Ordner `Kayıtlar` neben `GOS.exe`, ist er nicht beschreibbar, in Bilder bzw. Videos\Ghost of 50cr4735; im Ghost-Modus werden sie nach dem Gespräch gelöscht) oder löscht sie; ohne Auswahl wird gelöscht. Funktioniert im Hintergrund und in Spielen; die Tasten lassen sich in den Einstellungen ändern |
| **ChaCha20-Poly1305 + Forward Secrecy** | Das Passwort wird mit Argon2id zu einem Schlüssel. Sprache, Chat, Dateien und Video werden mit anrufbezogenen Schlüsseln verschlüsselt, die regelmäßig erneuert werden. Ein Sicherheitscode zeigt, ob jemand dazwischensitzt |
| **Deine Daten in einer Datei** | Name, Einstellungen, Teams und Schlüssel liegen in einer einzigen verschlüsselten Datei neben der App. Mit Passwort exportieren, auf einem anderen Computer importieren oder alles auf einmal vernichten |
| **Chatverlauf** | Bei Neuinstallation an. Nachrichten und Dateien bleiben verschlüsselt nur auf deinem Computer; du wählst, welche Gespräche gespeichert werden (Räume, Teams, direkte Anrufe, Verbindungen per Code). Im Ghost-Modus nie |
| **5 Sprachen** | Die Oberfläche gibt es auf Türkisch, Englisch, Deutsch, Russisch und Chinesisch (Auswahl auf dem Startbildschirm). Standard ist die Sprache deines Systems |
| **Ping/RTT- und Verluststatistik** | Verbindungsstatus alle 5 Sekunden |
| **Reines Rust** | Kein CMake und kein C-Compiler nötig (für Opus wird `unsafe-libopus` verwendet) |

In einem verlustfreien Netz liegt die Mund-zu-Ohr-Latenz bei etwa **60–100 ms**.

## <a id="encryption"></a>Verschlüsselung

- **Passwort → Raumschlüssel:** Argon2id (speicherintensiv), damit Milliarden Passwortversuche pro Sekunde auf Grafikkarten nicht möglich sind. Der Raumname dient als Salz, und auch der Modus fließt in den Schlüssel ein.
- **Der Raumschlüssel schützt nur den Handshake** (Ping/Pong/Verlassen) und die Treffpunkt-Ankündigungen.
- **Forward Secrecy:** Zu Beginn eines Anrufs erzeugt jede Person ein zufälliges X25519-Schlüsselpaar (wird nie auf die Festplatte geschrieben). Sprache, Chat, Dateien und Video werden mit dem zufälligen **Senderschlüssel** jeder Person verschlüsselt (ChaCha20-Poly1305). Der Senderschlüssel geht an jeden Gesprächspartner, verpackt in einem Schlüssel, der per HKDF aus dem gemeinsamen X25519-Geheimnis der beiden abgeleitet ist, und wird regelmäßig erneuert; alte Schlüssel werden aus dem Speicher gelöscht. Selbst wer den gesamten Verkehr aufzeichnet und nach dem Anruf das Passwort erfährt, **kann** die Aufnahmen **nicht entschlüsseln**. Inhaltspakete, die unter dem Raumschlüssel ankommen, werden abgelehnt.
- **Sicherheitscode:** ein 12-stelliger Code aus den temporären öffentlichen Schlüsseln beider Personen (z. B. `791 457 178 341`). Vergleicht ihn laut miteinander: Stimmt er überein, sitzt niemand, der das Passwort kennt, in der Mitte (Man-in-the-Middle). Weicht er ab, beendet den Anruf.
- Details: `src/keyring.rs`, `src/crypto.rs`.

### Normal und Ghost im Vergleich

| | Normal | Ghost |
|---|---|---|
| Passwort → Schlüssel (Argon2id) | 64 MB, ~0,1 s | 256 MB, ~0,6 s |
| Erneuerung der anrufbezogenen Schlüssel | Alle 30 Minuten | Alle 2 Minuten |
| Sicherheitscode | Am Computer beim Überfahren einer Person, auf dem Handy beim Antippen | In der Personenliste angezeigt |
| Raumname, Lautstärke pro Person | Auf dem Computer gespeichert | Nicht gespeichert |
| Chatverlauf | Standardmäßig an, abschaltbar | Nie gespeichert |
| Verbindung | Direkt (UDP), bei Bedarf über ein Raummitglied weitergeleitet | **Tor-Netzwerk** (versteckte .onion-Adresse) |
| Wer deine IP-Adresse sieht | Raummitglieder, der Treffpunkt-Server | **Niemand** |
| Treffpunkt-Server (MQTT), STUN | Genutzt | **Nicht genutzt** |
| Sprachlatenz (Hin und zurück) | ~20–80 ms | ~300–700 ms |
| Bildschirmfreigabe | Bis 4K 120 FPS | 720p 30 FPS, ~0,5–1,5 Mbit/s |
| Videoanrufe | Bis 720p 30 FPS | Bis 360p 15 FPS; vor dem Einschalten der Kamera wird gefragt |
| Sprachpakete | Variable Größe (beste Qualität) | **Feste Größe** (bis 48 kbit/s) |
| Deckverkehr (Auffüllen mit konstanter Rate) | — | **Ja**: Sprechen und Stille sind am Verkehr nicht zu unterscheiden |
| Empfangene Dateien, eingefügte Bilder | Im Ordner „Downloads“ gespeichert | In einem temporären Ordner gehalten und am Ende des Anrufs **gelöscht** |
| Metadaten in gesendeten Dateien | Werden entfernt, wenn du es einschaltest | Werden entfernt, außer du schaltest es ab |

## <a id="ghost"></a>Der Ghost-Modus von innen

<p align="center">
<img src="img/de/how.webp" width="100%" alt="Schaubild: Im Normal-Modus sprechen zwei Geräte direkt miteinander, im Ghost-Modus läuft das Gespräch über sechs Tor-Relays">
</p>

Aus Raumname + Passwort wird ein Schlüssel abgeleitet (Argon2id), und aus diesem Schlüssel die versteckte **.onion-Adresse** des Raums. Der Ersteller öffnet an dieser Adresse einen Tor-Onion-Dienst mit **Arti**, der offiziellen Rust-Implementierung des Tor-Projekts, die in die App eingebaut ist (Tor Browser wird nicht gebraucht). Die Beitretenden verbinden sich über Tor mit dieser Adresse. Jede Verbindung läuft über 6 Tor-Relays: Der Ersteller erfährt die IP-Adressen der Beitretenden **nie**, und die Beitretenden erfahren die des Erstellers nie; dein Internetanbieter sieht nur, dass du Tor nutzt, nicht mit wem du sprichst. Der Ersteller leitet die Pakete der anderen untereinander weiter. Die eigene Verschlüsselung der Anruf-Engine (siehe unten) bleibt innerhalb der Tor-Verschlüsselung erhalten. Die Engine ist nur an den lokalen Rechner gebunden (127.0.0.1), kann also kein einziges Paket an Tor vorbei ins Internet schicken. Die temporären Dateien von Tor werden beim Schließen des Raums gelöscht, Schlüssel werden nur im Arbeitsspeicher gehalten. Stürzt die App ab oder schaltet sich der Computer aus, werden übrig gebliebene temporäre Ordner beim nächsten Start der App gelöscht.

### Den Datenverkehr verbergen

- Jedes Paket, das Tor ins Netz gibt, ist ohnehin **gleich groß** (eine 514-Byte-Zelle). In Ghost wird auch das Audio mit konstanter Bitrate (CBR) kodiert, sodass jedes Sprachpaket gleich groß ist; variable Größen könnten verraten, wann jemand spricht (und sogar grob was).
- Jede Tor-Verbindung sendet mit **konstanter Rate**: Alle 20 ms geht genau dieselbe Zahl an Zellen hinaus, und gibt es wenig echte Daten, ist der Rest **Auffüllung** (Deckverkehr). Gemessen im echten Tor-Netz: Sowohl beim Sprechen als auch in der Stille wurden genau 50 Zellen (24.400 Byte) pro Sekunde gesendet. Sprechen, Stille und Tippen sind am Verkehr nicht zu unterscheiden.
- Die Rate steigt nur für große Aufgaben wie Bildschirmfreigabe oder Dateiübertragungen **in Stufen** (1, 2, 4 … 32 Zellen) und bleibt dann mindestens 10 Sekunden dort. Ein Beobachter kann erkennen, dass „etwas Großes gesendet wird“, aber nicht was, und er sieht keine kurzen Ereignisse (eine Nachricht, ein Bild). Der Preis: ~200 kbit/s in jede Richtung, zusammen etwa 200 MB pro Stunde, für den ganzen Anruf. Bei der Person, die den Raum erstellt hat, fällt das für jeden an, der beigetreten ist.

## <a id="rooms"></a>Räume und Anrufe

### Wie ein Treffpunkt funktioniert

- **Treffen:** Die Raummitglieder erfahren ihre Adressen über öffentliche MQTT-Server (broker.emqx.io, broker.hivemq.com, test.mosquitto.org; TCP 1883). Alle 5 Sekunden veröffentlicht jede Person ihre Adressen (Internet, lokales Netz) **mit dem Raumschlüssel verschlüsselt**. Auch der Topic-Name ist ein Hash aus Raumname und Passwort. Die Server sehen weder Raumnamen noch Passwort, noch wer wer ist, noch die Adressen; sie sehen nur kleine verschlüsselte Nachrichten hin und her gehen. **Audio läuft nie über diese Server.** Einer von drei funktionierenden Servern reicht.
- **Audio:** Jeder kodiert seine Stimme einmal und sendet sie direkt per UDP an alle im Raum (UDP-Hole-Punching, wie bei Einzelgesprächen). ~50–70 kbit/s pro Person bei sauberer Leitung, ~80–110 kbit/s bei Paketverlust; in einem vollen Raum mit 8 Personen beträgt der Upload ~0,5–0,8 Mbit/s. Jede Person hat ihren eigenen Jitter-Puffer und Decoder; die Stimmen werden gemischt und durch einen Limiter geführt.
- **Weiterleitung:** Können sich zwei Personen nicht direkt verbinden (z. B. beide hinter symmetrischem NAT), leitet ein anderes Mitglied, das mit beiden verbunden ist, ihre Pakete weiter. Die Liste zeigt *„über …“*. Weil die weiterleitende Person ein Raummitglied ist, kann sie das weitergeleitete Audio entschlüsseln (im Raum hört ohnehin jeder jeden); Außenstehende (Server, Router) nicht. Dasselbe geschieht, wenn der direkte Weg nur in eine Richtung funktioniert. Kommt eine Stimme trotzdem gestört an, geht eine zweite Kopie über ein anderes Mitglied, bis es wieder sauber ist (nicht in Ghost-Räumen).
- **Verlassen:** *Beenden* teilt allen „Ich bin weg“ mit und entfernt die Ankündigung. Stürzt die App ab, entfernen die anderen diese Person nach ~20 s aus der Liste.

### Wie ein erstellter Raum funktioniert

**Raum erstellen** bringt die Leute auf demselben Weg zusammen, aber ein signierter **Raumzustand** bestimmt, wer dazugehört. Darin stehen die Mitglieder, wer stummgeschaltet oder entfernt wurde und ob der Raum gesperrt ist. Das Gerät des Erstellers signiert ihn mit einem Ed25519-Schlüssel, den es nur für diesen Raum erzeugt, und verschickt ihn alle 2 Sekunden und nach jeder Änderung. Die anderen bleiben beim ersten Erstellerschlüssel, den sie sehen, und ein Zähler, der nur wächst, verhindert, dass jemand einen alten Zustand wieder einspielt.

- **Die Tür:** Geräte nehmen nur Pakete von Leuten an, die auf der signierten Liste stehen. Wer das Passwort kennt, aber nicht eingelassen wurde, hört nichts und wird nicht gehört. Jedes Mitglied steht dort mit seinem temporären Schlüssel für dieses Gespräch, deshalb kommt eine entfernte Person nicht unter fremder ID wieder herein.
- **Das Stummschalten** hängt nicht vom guten Willen der Person ab. Alle anderen lassen diese Stimme aus der Mischung, und ihr eigenes GOS sendet stattdessen Stille.
- **Fällt der Ersteller aus,** läuft das Gespräch bis zu 45 Sekunden weiter. Danach gilt der Raum als geschlossen, und alle warten vor der Tür, bis er wieder erstellt wird.
- **Bevor ein zweiter Raum mit demselben Namen und Passwort** aufgeht, schaut GOS nach, ob dort schon jemand einen leitet: im Normal-Modus an dessen Ankündigungen, im Ghost-Modus an der Tor-Adresse des Raums. Entstehen trotzdem zwei, etwa weil jemand in dem Moment offline war, sehen die Ersteller den signierten Zustand des jeweils anderen, und der leere Raum schließt sich; sind beide leer, einer von ihnen. Ein Raum, der seit 20 Sekunden offen ist und in dem noch jemand ist, schließt sich so nie. Niemand, der das Passwort kennt, kann ihn auf diesem Weg beenden.
- **Im Ghost-Modus** laufen ohnehin alle Pakete über das Gerät des Erstellers, deshalb schließt es die Verbindung einer entfernten Person. Den Schlüssel bekommen alle über Tor direkt von ihm.
- **Die Grenze:** Solange der Raum nicht gesperrt ist, kann eine entfernte Person als jemand Neues zurückkommen, denn sie kennt das Passwort. Sperre den Raum oder trefft euch unter einem anderen Passwort, wenn sie draußen bleiben soll.
- Details: `src/yonet.rs`.

### Teams

Teamnachrichten laufen über dieselben öffentlichen MQTT-Server wie Räume. Der Einladungscode enthält einen zufälligen 256-Bit-Schlüssel; daraus werden Topic-Name, Nachrichtenschlüssel und die Schlüssel des Teamgesprächs abgeleitet. Jede Nachricht ist verschlüsselt und zusätzlich mit dem eigenen Ed25519-Schlüssel des Absenders signiert; auch ein Mitglied kann also nicht im Namen eines anderen anrufen. Die Server können weder Teamname noch Mitglieder lesen noch wer wen anruft, sehen aber deine IP-Adresse und wann du verbunden bist. Die Schlüssel liegen nur auf deinem Computer, in deiner [Datendatei](#data). Ohne Team und ohne geteilte GOS-ID (siehe [Direkte Anrufe](guide.de.md#direct)) verbindet sich GOS außerhalb von Anrufen nicht mit diesen Servern.

### <a id="teamchat"></a>Team-Chat

Der Team-Chat läuft über dieselben öffentlichen MQTT-Server. Wer eine Nachricht schreibt, signiert sie; danach wird sie mit dem Schlüssel des Teams verschlüsselt.

- **Wer offline ist:** Jedes Mitglied hinterlässt seine letzten Nachrichten (bis zu 8 KB, 14 Tage) als verschlüsselte Liste auf dem Server, und wer sich später verbindet, holt sie ab. Jede Nachricht trägt die Zeit der vorigen Nachricht derselben Person. Fehlt dazwischen etwas, merkt GOS das und fragt die Mitglieder, die online sind. Weil Nachrichten signiert sind, ist es egal, wer sie weitergibt.
- **Sprachnachrichten und Sticker** gehen in verschlüsselten Stücken von 16 KB und werden mit SHA-256 geprüft. Bei direkten Nachrichten ist es genauso.
- **Die Server** können weder Texte noch Namen lesen. Was sie sehen: deine IP-Adresse, wann du etwas sendest und wie viel.
- Einzelheiten: `src/ekip/sohbet.rs`, `src/parca.rs`.

### Direkte Anrufe

Anrufe nutzen dieselben öffentlichen MQTT-Server wie Räume und Teams. Jede ID hat ein eigenes Topic, das per SHA-256 aus der ID abgeleitet wird; dort wartet dein öffentlicher Schlüssel (X25519) auf Anrufer. Die Klingelnachricht ist mit einem Schlüssel verschlüsselt, den nur ihr beide berechnen könnt (X25519 + XChaCha20-Poly1305), und enthält deinen Namen, dein Bild und einen zufälligen 256-Bit-Schlüssel für das Gespräch. Die Stimme fließt danach wie gewohnt verschlüsselt direkt zwischen den beiden Computern. Die Server können Namen, Bilder und den Gesprächsschlüssel nicht lesen, sehen aber deine IP-Adresse, wann du online bist und dass jemand in dein Topic geschrieben hat.

**Dein Bild** geht nur an Personen, denen du direkt schreibst, die du anrufst oder deren Anruf du annimmst, verschlüsselt in genau dieser Nachricht. Die Gegenseite nennt die Prüfsumme des Bildes, das sie schon hat; dasselbe Bild wird nie zweimal gesendet.

### Ganz ohne Server

Zwei Personen können sich auch über einen Code verbinden, der eine IP-Adresse und einen Port enthält. GOS erfährt beides von öffentlichen STUN-Servern (Google, Cloudflare, Nextcloud). Sie teilen einem Gerät nur seine eigene Adresse mit, Ton läuft nie über sie. Sind beide Codes eingegeben, schicken sich die zwei Apps gleichzeitig Pakete. So hält jeder der beiden Router die Verbindung für eine, die von innen begonnen wurde, und lässt sie durch (**UDP-Hole-Punching**). Das klappt nicht, wenn beide Seiten hinter einem symmetrischen NAT sitzen, denn das verwendet für jedes Ziel einen anderen Port.

## <a id="chat"></a>Chat und Dateien

Nachrichten reisen über denselben verschlüsselten UDP-Weg wie das Audio. Jede Nachricht wird bestätigt; ohne Bestätigung wird sie alle 600 ms erneut gesendet (bis zu 30 s), und Duplikate werden herausgefiltert. Bei Dateien **zieht der Empfänger**: Teile (1150 Byte) werden innerhalb eines Fensters angefordert, verlorene Teile erneut angefordert. Das Fenster wächst und schrumpft wie bei TCP und bremst, sobald die Latenz zu steigen beginnt (ähnlich LEDBAT), damit Gespräche auch beim Laden einer großen Datei nicht stocken. In einem Testnetz mit 10 % Verlust kommt eine 3-MB-Datei in ~3 Sekunden an. Der Sender liest die Datei von der Festplatte und lädt sie nicht in den Arbeitsspeicher.

### Sprachnachrichten, Sticker und Emojis

- **Eine Sprachnachricht** wird auf demselben Weg aufgenommen wie deine Stimme im Gespräch, samt Geräuschunterdrückung und Stimmeffekt. Heraus kommt eine gewöhnliche Ogg/Opus-Datei mit 24 kbps; eine Minute braucht etwa 180 KB. Abgespielt wird sie über den Lautsprecherweg des Gesprächs, deshalb schickt die Echounterdrückung sie nicht an die anderen zurück. Schneller abgespielt klingt die Stimme nicht höher.
- **Ein Sticker** ist ein WebP mit höchstens 512 Pixeln an der längeren Seite; bewegte zeigen 12 Bilder pro Sekunde. Der Ton steckt in derselben Datei in einem eigenen Abschnitt (`GOSs`), den andere Programme überspringen; sie zeigen nur das Bild. GOS' eigene Sticker und ihre Töne sind vom Code erzeugt.
- **Emojis** zeichnet die Schriftart des Systems, deshalb sehen sie überall etwas anders aus; in der von Windows fehlen die Länderflaggen. GOS bringt die Liste und die Namen in fünf Sprachen mit (Unicode CLDR).

### Datei-Metadaten entfernen

`src/temiz/` weiß, wie jeder Dateityp aufgebaut ist. Es komprimiert nichts neu und schreibt auch keine temporäre Kopie. Es merkt sich nur, welche Teile der Datei bleiben und was an die Stelle der übrigen kommt, und der Chat liest die Datei beim Senden nach diesen Notizen.

- **Bilder:** Nur was zum Zeichnen nötig ist, bleibt. EXIF, XMP, Kommentare, das Vorschaubild, das Video hinter einem bewegten Foto und alles nach dem Ende des Bildes verschwinden. Ausrichtung und Farbprofil bleiben, weil das Foto sonst anders aussähe; Gerätenamen und Datumsangaben im Profil werden gelöscht.
- **Video und Ton:** Tags, Titelbilder, das schreibende Programm, Erstellungszeiten und die Spuren für Ort und Bewegung werden geleert. Bild und Ton bleiben unberührt, also auch das, was der Kodierer selbst in den Videostrom geschrieben hat.
- **Dokumente:** Autor, Programm und Datumsangaben verschwinden, in Office- und OpenDocument-Dateien auch die Namen an Kommentaren und Änderungen und die Ordnernamen von deinem Computer. Fotos, Videos, Tabellen und andere Dateien im Dokument werden ebenfalls bereinigt. Was im Dokument steht, bleibt, auch die Kommentare selbst.
- **Im Zweifel fragt GOS:** Ist der Typ unbekannt oder die Datei anders aufgebaut als erwartet, gilt sie nicht als bereinigt. Dasselbe gilt für Dokumente, die signiert oder verschlüsselt sind oder Makros enthalten.

## <a id="screen"></a>Bildschirmfreigabe

So kommt ein Bild von einem Bildschirm auf den anderen:

1. **Aufnehmen:** Windows Graphics Capture legt den Bildschirm samt Mauszeiger im Grafikspeicher ab. Von dort bis zum Encoder berührt das Bild den Prozessor nicht.
2. **Umwandeln:** Der Direct3D-11-Videoprozessor skaliert es und wandelt es in NV12 um.
3. **Kodieren:** Ein Hardware-Encoder macht daraus über Media Foundation H.264, HEVC oder AV1, mit geringer Verzögerung und ohne B-Frames. HEVC und AV1 bekommen für dasselbe Bild 25 % weniger Bitrate. Auf Intel-Karten ist die Bitrate variabel mit fester Obergrenze, weil Quick Sync im konstanten Modus Änderungen ignoriert. GOS wechselt die Komprimierung nie von selbst: Kann die Karte sie nicht kodieren, startet die Freigabe nicht.
4. **Senden:** Jeder Frame wird in Teile zu 1120 Byte zerlegt, die in gleichmäßigen Abständen mit dem 1,25-Fachen der Bitrate auf die Reise gehen. Jedes Teil trägt seinen Sendezeitpunkt.
5. **Anpassen:** Alle 250 ms melden die Zuschauer Verluste und wie viel länger der Weg dauert als im besten Fall. GOS richtet sich nach dem schwächsten Zuschauer: Hält sich eine Warteschlange von mehr als 50 ms, sinkt die Bitrate; ist sie abgebaut, steigt sie schrittweise wieder.
6. **Reparieren:** Fehlende Teile werden erneut angefordert (NACK). Reicht das nicht, bittet der Zuschauer um einen Keyframe; kaputte Bilder werden nie gezeigt. Regelmäßige Keyframes gibt es nicht, deshalb wird das Bild nicht alle paar Sekunden unscharf.
7. **Anzeigen:** Das Zuschauerfenster holt die Frames aus gemeinsamem Speicher, dekodiert sie mit WebCodecs auf der Grafikkarte und zeigt sie in einem Videoelement, ohne die 3D-Einheit der Karte zu benutzen.

Unter Linux liefert X11 oder PipeWire das Bild, GStreamer kodiert und dekodiert es, und GOS zeichnet es selbst, ohne 3D-Grafik. Unter Android übernehmen das MediaProjection und MediaCodec.

- **Stimmen bleiben klar.** Heimrouter sammeln Daten für Hunderte von Millisekunden, bevor sie ein Paket verwerfen, und eine Stimme auf derselben Leitung müsste in dieser Schlange mitwarten. GOS bemerkt die Schlange, während sie entsteht, und senkt die Bitrate rechtzeitig. In einem Test mit einer 12-Mbit/s-Leitung, einem Router mit 1 Sekunde Puffer und einem 4K-Stream mit 60 FPS blieb die Umlaufzeit der Stimme bei etwa 20 ms.
- **Schnelle Spiele frieren das Bild nicht ein.** Produziert der Encoder mehr, als die Leitung schafft, wartet GOS, statt den nächsten Frame zu kodieren. Nur die Bildrate sinkt.
- **Kein Zuschauer, keine Arbeit:** Ohne Zuschauer nimmt GOS nichts auf, kodiert nichts und sendet nichts.
- **Bilder werden nicht über andere weitergeleitet,** denn der Umweg würde deren Leitung und deren Ton belasten. Aus demselben Grund sind Dateien, die einen Umweg nehmen, auf etwa 1,5 Mbit/s begrenzt.
- **Der Computerton** wird mit WASAPI Process Loopback aufgenommen, ohne die eigenen Prozesse von GOS, und geht als Stereo-Opus an die Zuschauer (128 kbit/s, in Ghost-Räumen 96 kbit/s). Dafür ist Windows 10 ab Version 2004 nötig.
- **Im Hintergrund und beim Spielen** läuft der Ton in der Audioklasse von Windows (MMCSS), GOS nimmt sich von der Effizienzdrosselung aus, und die Freigabe bekommt eine hohe GPU-Priorität. Unter Linux gibt RealtimeKit (`rtkit`) diesen Threads Vorrang.
- **Der Task-Manager zeigt 0 % GPU?** Sein Diagramm beginnt mit der 3D-Einheit. Wähle **Video Encode** oder **Video Decode** (auf Intel-Karten erscheint auch das Kodieren unter „Video Decode“). Beim Zuschauen gehört das Dekodieren zum Prozess **Microsoft Edge WebView2**.
- **Die Verzögerung** liegt in einem guten Netz bei etwa 100–200 ms.

Gemessen auf einem Laptop mit Intel Iris Xe: 1920×1080 mit 120 FPS kommt vollständig an (355 von 355 Frames), und ein Stream startet in etwa 0,6 s. Dieselbe Karte nimmt auch 2560×1440 und 3840×2160 mit 120 FPS an.

## <a id="video"></a>Videoanrufe

Die Kamera hat neben der Bildschirmfreigabe einen eigenen Kanal und wird genauso verschickt: in kleinen Teilen in gleichmäßigen Abständen, mit Verlustmeldungen und erneutem Anfordern, und immer erst nach der Stimme.

1. **Aufnehmen:** Media Foundation unter Windows, V4L2 über GStreamer unter Linux und Camera2 auf Android, mit bis zu 60 FPS, in Ghost-Räumen mit 15. Die meisten USB-Kameras liefern MJPG; GOS dekodiert nur die Bilder, die es auch sendet.
2. **Kodieren:** immer H.264, weil jedes Gerät es dekodieren kann. Die Grafikkarte oder der Videochip des Handys übernimmt die Arbeit. Gibt es keinen passenden, macht es der Prozessor, dann mit höchstens 720p und 30 FPS.
3. **Anpassen:** Jeder Zuschauer bekommt eine eigene Kopie, deshalb hängt die Grenze pro Kopie von ihrer Zahl ab: 6 Mbps bei einer Person, 3 Mbps bei zwei, 1,8 Mbps bei drei, 1 Mbps bei 4 oder 5 und 700 kbps bei mehr. In Ghost-Räumen sind es 400 kbps bei einer Person und 250 bei mehr. Die Bildgröße richtet sich nach der Rate: 1080p mit 60 FPS ab 3,8 Mbps, 1080p mit 30 FPS ab 2 Mbps, 720p ab 900 kbps, 480p ab 420, 360p ab 200 und darunter 240p. Zuschauer melden die Größe ihres Fensters und ob sie mitkommen, und bekommen nie mehr, als sie brauchen. Kam einer nicht mit, wird die nächstgrößere Stufe nach einer Weile wieder versucht.
4. **Anzeigen:** Das Videofenster dekodiert alle Bilder mit WebCodecs. Unter Linux dekodiert GStreamer, und GOS zeichnet sie selbst.

- **Das Bild bekommt nur, wer hinsieht:** Es geht nur an Leute, deren Videofenster offen ist. Braucht es niemand, wird es nicht einmal kodiert.
- **In der Klingelnachricht** eines direkten Anrufs steht, dass es ein Videoanruf ist. Ältere Versionen übergehen das und klingeln wie immer.
- **Schließt du das Fenster, geht deine Kamera aus.** Auf Android stoppt sie auch, solange GOS nicht auf dem Bildschirm ist, weil das System sie Apps im Hintergrund nicht überlässt.

Gemessen zwischen zwei Kopien auf einem Computer, mit einer Testaufnahme anstelle der Kamera: Das Fenster öffnet sich in etwa 0,4 s, das erste Bild kommt etwa 1,5 s nach *Ansehen*, und nach etwa 6 s sind 1080p mit 60 FPS erreicht.

## <a id="voices"></a>Stimmeffekte

Der Effekt läuft auf dem Gerät der Person, die spricht. Die anderen brauchen dafür keine bestimmte Version.

| Effekt | Was er tut |
|---|---|
| 🎙️ Original | Keine Änderung, keine zusätzliche Latenz |
| 👩 Frau | ~205 Hz, Klangfarbe eines weiblichen Vokaltrakts |
| 👨 Mann | ~108 Hz, Klangfarbe eines männlichen Vokaltrakts |
| 🐿️ Streifenhörnchen | ~520 Hz, Zeichentrickstimme |
| 🗿 Riese | ~66 Hz, großer Vokaltrakt, leichtes Knurren, weiter Raum |
| 😈 Dämon | ~55 Hz Unteroktav-Knurren + eine zweite tiefe Schicht, Verzerrung, dunkler Hall |
| 🦾 Cyborg | Deine eigene Stimme + eine synthetische (Vocoder-)Stimme, die deiner Tonhöhe folgt, metallische Klangfarbe |
| 🤖 Roboter | Klassischer sprechender Roboter: deine Mundformen bleiben, die Quelle ist ein fester 105-Hz-Synthesizerton |
| 👽 Alien | Schwankende hohe Tonhöhe, Ringmodulation, Chorus |
| 👻 Geist | Flüstern (echtes Atemrauschen) + eine zitternde tiefe Schicht, kalter langer Hall |
| 📻 Funkgerät | Schmalband, Verzerrung, Rauschen beim Sprechen, ein „kssht“-Squelch am Ende |
| 🏔️ Höhle | Felsreflexionen + langer Höhlenhall |
| 👾 8-bit | Rechteck-Synthesizer, der deine Tonhöhe auf Noten rastet, niedrige Auflösung |
| 🎛️ Eigene | Tonhöhe (−12..+12) und Klangfarbe (−8..+8 Halbtöne) selbst einstellen |

- **Menschliche Stimmen** (Frau, Mann, Streifenhörnchen, Riese, Dämon) verschieben nicht um eine feste Anzahl Halbtöne. Sie lernen in wenigen Sekunden die durchschnittliche Tonhöhe des Sprechers und bewegen die Stimme zu einer **Zieltonhöhe**; auch die Klangfarbe wird an die Vokaltraktlänge des Sprechers angepasst. So erreichen eine tiefe Männerstimme und eine hohe Frauenstimme dasselbe Ziel.
- Die Tonhöhenverschiebung nutzt TD-PSOLA, wobei die Grains **an den Stimmlippenimpulsen ausgerichtet** sind. Diese Effekte fügen **~43 ms** Latenz hinzu.
- Roboter, 8-bit, Cyborg und die Flüsterschichten nutzen einen LPC-Vocoder: Die Mundform wird alle 10 ms bestimmt und die Quelle durch eine synthetische ersetzt; Laute wie „s“ und „sch“ werden mit Rauschen erzeugt.
- Die Hallräume sind FDN-Hallräume mit 8 Leitungen (kein metallisches Klingeln). Alle Effekte sind in der Lautheit an das Original angeglichen.
- Jeder Effekt braucht 0,1–0,8 % eines Kerns.

### KI-Stimmen

- **Beatrice 2** läuft mit der GOS-eigenen Umsetzung des Netzes allein auf dem Prozessor und fügt etwa 30 ms Verzögerung hinzu.
- **RVC v2** läuft über ONNX Runtime: unter Windows mit DirectML, unter Linux mit WebGPU auf Vulkan. Die Zusatzdateien werden einmal heruntergeladen und gegen eingebaute SHA-256-Werte geprüft. Nutzungsdaten, die ONNX Runtime an Microsoft senden würde, sind abgeschaltet. Auf einem Laptop mit RTX 3050 Ti belegt Sprechen 25–50 % der Grafikkarte, Stille fast nichts.
- **Tonumfang:** GOS liest aus einer RVC-Datei, welche Tonhöhen das Modell gelernt hat, und begrenzt den Regler darauf. Bei Modellen, die nicht auf dem offiziellen 40k- oder 48k-Modell von RVC beruhen, geht das nicht.
- **Modelle sind Daten, keine Programme.** GOS liest aus den Dateien nur Zahlen und führt niemals Code daraus aus.

## <a id="data"></a>Datendatei

- `GOS-data.gos` ist mit einem zufälligen Schlüssel verschlüsselt (XChaCha20-Poly1305). Dieser Schlüssel ist an dein Windows-Konto gebunden (DPAPI), die Datei allein lässt sich auf einem anderen Computer also nicht öffnen.
- Unter Linux ist er mit einem zweiten Schlüssel in `~/.config/com.mokoko.app/hesap.anahtar` gesichert, den nur dein Benutzer lesen kann. Unter Android liegt die Datei im privaten Speicher der App.
- **Exportierte Dateien** schützt ein Passwort deiner Wahl: Argon2id mit 256 MB, dann XChaCha20-Poly1305.
- **Deine Existenz auslöschen** überschreibt und löscht zuerst den Schlüssel. Ohne ihn sind verschlüsselte Reste auf dem Datenträger wertlos. Dateien, die nie verschlüsselt waren, etwa im Ordner „Downloads“, werden ebenfalls überschrieben, aber eine SSD kann alte Blöcke noch eine Weile behalten.

## <a id="resources"></a>Ressourcen

Gemessen unter Windows (Laptop mit 4 Kernen und 8 Threads, Speicher laut Task-Manager, App + alle WebView2-Prozesse):

| Zustand | Speicher | CPU (aller Kerne) |
|---|---|---|
| Startbildschirm, Leerlauf | ~80 MB | ~0,1 % |
| Im Anruf, Fenster offen | ~90 MB | ~0,5–1,2 % (mehr, während gesprochen wird) |
| Im Anruf, minimiert | ~65 MB | ~0,6–0,7 % (fast alles Audioverarbeitung) |
| Beim Teilen eines bewegten Bildes (720p60) | ~85–130 MB | ~2–3 % |
| Beim Zuschauen, bewegtes Bild (720p60) | ~220 MB | ~5–8 % |

**Im Infobereich (Tray)** wird WebView2 angehalten und Windows holt sich den Speicher zurück: **~14 MB** nach 1 Minute (~70 MB ohne Anhalten). Anrufe, Töne und Streams laufen normal weiter.

Ein Anruf braucht ~10 MB mehr, und der Speicher bleibt auch bei langen Anrufen konstant. Das Fenster öffnet sich in ~0,3 s, der Verbindungscode ist in ~1 s bereit.

So bleibt GOS klein:

- Die Oberfläche ist schlichtes HTML/CSS/JS ohne Framework, mit der Systemschrift und eingebetteten SVG-Symbolen. Es wird nichts heruntergeladen.
- Der Status wird nur während eines Anrufs abgefragt (5-mal pro Sekunde verbunden, 2-mal beim Warten). Ist das Fenster minimiert oder ausgeblendet, **stoppt** die Abfrage komplett. Nur geänderte Werte werden in die Seite geschrieben (schon das erneute Schreiben desselben Textes zwingt den Browser zu unnötiger Stil- und Zeichenarbeit).
- Animationen nutzen nur `transform`/`opacity` (die Seite muss dafür nicht neu angeordnet werden), Unschärfeeffekte gibt es keine.
- WebView2 startet in einem leichten Modus: GPU-Beschleunigung, Netzwerkverkehr im Hintergrund und Browserfunktionen wie Übersetzung, SmartScreen und Erweiterungen sind aus, und die JavaScript-Engine läuft im `lite-mode`. GPU- und Netzwerkdienst laufen im WebView2-Hauptprozess statt in eigenen Prozessen (zwei Prozesse und ~20 MB weniger; der separate GPU-Prozess verbrauchte selbst im Leerlauf CPU).
- Stimmeffekte brauchen 0,1–0,8 % eines Kerns (die Tonhöhensuche ist SIMD-freundlich geschrieben, Fensterfunktionen kommen aus einer Tabelle, geschichtete Effekte teilen sich eine Tonhöhensuche, und Verlangsamungen durch „denormale“ Zahlen sind in der Stille abgeschaltet).

## <a id="build"></a>Bauen

Du brauchst [Rust](https://rustup.rs). CMake, ein C-Compiler oder Node.js sind nicht nötig.

**Die App:**

```powershell
cargo build --release -p mokoko-gui
```

Das erzeugt `target\release\GOS.exe` mit der gesamten Oberfläche darin. Sie nutzt WebView2, das bei Windows 10 und 11 dabei ist.

**Die Kommandozeilenversion:**

```powershell
cargo build --release
```

Das erzeugt `target\release\mokoko-cli.exe`, eine einzelne Datei von etwa 3 MB, für die nichts weiter installiert sein muss.

`.\paketle.ps1` baut beides und stellt Programme und Lizenzen im Ordner `dagitim\GOS\` zusammen. Welche Pakete ein Linux-Build braucht, steht in [`release.yml`](../.github/workflows/release.yml).

**Android:**

```bash
ANDROID_HOME=… JAVA_HOME=… bash gui/android/derle.sh
```

Das erzeugt `gui/android/app/build/outputs/apk/release/app-release.apk`. Du brauchst das Android SDK (Platform 36, Build Tools 35 und die in `gui/android/ortam.sh` genannte NDK-Version), Java 17 und `rustup target add aarch64-linux-android`. Unter Windows führst du es in Git Bash aus. Ohne Schlüssel (`GOS_ANAHTAR_DOSYA`, `GOS_ANAHTAR_PAROLA`) wird die APK mit deinem lokalen Debug-Schlüssel signiert: Sie lässt sich installieren, kann aber kein veröffentlichtes GOS aktualisieren, weil Android nur Updates mit derselben Signatur annimmt.

## <a id="releases"></a>Updates und Versionen

**So aktualisiert sich GOS:** Es fragt GitHub nach der neuesten Version, lädt die Datei für dein System über HTTPS und nur aus diesem Repository und prüft Größe, Typ und die **Ed25519-Signatur** des Entwicklers. Danach ersetzt es sich selbst und startet neu. Ohne gültige Signatur wird nichts installiert. **Auf Android** installiert GOS selbst nichts und verlangt auch keine Berechtigung dafür: Es prüft die Signatur anhand der SHA-256-Prüfsumme, die GitHub für die Datei angibt, und öffnet den Download im Browser. Android bittet dich dann, die Installation zu bestätigen.

Der Signaturschlüssel liegt nur auf dem Computer des Entwicklers, nicht auf GitHub. Selbst wer das GitHub-Konto übernimmt, kann kein Update einschleusen. Die Signatur umfasst auch die Versionsnummer, eine alte Datei kann also nicht als neue durchgehen. Nur den allerersten Download deckt diese Prüfung nicht ab. Vergleiche dafür die SHA-256-Prüfsumme in den Versionshinweisen.

**Eine Version veröffentlichen** (für den Maintainer):

1. `version` in `Cargo.toml`, `gui/Cargo.toml` und `gui/tauri.conf.json` erhöhen, committen und ein Tag mit derselben Nummer pushen (`git tag v1.2.0`, `git push origin v1.2.0`). Ein Tag, das nicht passt, lehnt der Workflow ab.
2. GitHub Actions baut `GOS.exe`, `GOS-Setup.exe` (aus `kurulum/gos.nsi` mit NSIS), das AppImage, das `.deb` und die APK und veröffentlicht die Version. Die APK wird dabei mit dem Android-Schlüssel aus den Repository-Secrets signiert.
3. Die veröffentlichten Dateien herunterladen und auf dem eigenen Computer signieren:

   ```powershell
   cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS.exe
   cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS-x86_64.AppImage linux
   cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS.apk android
   ```

4. Die neuen Dateien in `imzalar/` nach `main` pushen. Bis dahin meldet GOS, dass die Version noch nicht signiert ist.

Der Schlüssel liegt in `%USERPROFILE%\.ghost50-imza`. Sichere ihn und halte ihn aus dem Repository heraus. Wenn du das Projekt forkst, erzeuge mit `-- anahtar` einen eigenen.

## <a id="cli"></a>Kommandozeile

`mokoko-cli.exe` führt Anrufe ohne Fenster. Meldungen und Optionsnamen sind auf Türkisch.

```powershell
# Zu einem Treffpunkt gehen (bis zu 8 Personen)
mokoko-cli.exe --oda valheim-gruppe --sifre "passwort" --ad Mia

# Eine Person über ihren Code anrufen, ohne Server
mokoko-cli.exe --hedef 198.51.100.7:51234 --sifre "gemeinsames-passwort"

# Ohne Angaben zeigt es deinen eigenen Code und fragt nach allem anderen
mokoko-cli.exe
```

Tippe während des Gesprächs eines davon ein und drücke Enter:

| Eingabe | Was sie tut |
|---|---|
| *(nur Enter)* | Mikrofon aus und an |
| `+`, `-` | lauter, leiser (`+++` für drei Schritte) |
| `e` | nächster Stimmeffekt; der Name eines Effekts, etwa `robot`, wählt ihn direkt |
| `q` | beenden |

| Option | Standard | Beschreibung |
|---|---|---|
| `-o, --oda` | — | Raumname (bis zu 8 Personen). Passwort mit `--sifre` |
| `-a, --ad` | — | Dein Name, wie andere im Raum ihn sehen |
| `-p, --port` | 5000 (zufällig, falls belegt) | Lokaler UDP-Port |
| `-k, --hedef` | — | `IP:PORT` der Gegenseite. Ohne Angabe interaktiver Modus |
| `-s, --sifre` | — | Gemeinsames Passwort (im interaktiven Modus wird danach gefragt) |
| `-b, --bitrate` | 40 | kbit/s. 24 ist gut, 32–48 sehr gut, 64+ für Musik |
| `-g, --gecikme` | 60 | Anfänglicher Jitter-Puffer (ms). Passt sich selbst an |
| `--gurultu-kapali` | — | Schaltet die Rauschunterdrückung (DeepFilterNet3) aus, z. B. beim Musizieren |
| `--yanki-kapali` | — | Schaltet die Echounterdrückung aus |
| `--agc-kapali` | — | Schaltet die automatische Mikrofonverstärkung aus |
| `--ses` | 100 | Lautsprecherlautstärke (%), 0–800 |
| `--giris`, `--cikis` | Standard | Teil des Ein-/Ausgabegerätenamens, z. B. `--giris "USB"` |
| `--cihazlar` | — | Listet die Audiogeräte auf |
| `-e, --efekt` | orijinal | Stimmeffekt: `orijinal, kadin, erkek, sincap, dev, iblis, cyborg, robot, uzayli, hayalet, telsiz, magara, retro, ozel` |
| `--perde`, `--tini` | 0 | Tonhöhe (−12..12) und Klangfarbe (−8..8) für den Effekt `ozel` (eigene), in Halbtönen |
| `--test` | — | Echotest (mit dir selbst sprechen) |
| `--kayip` | 0 | Künstlicher Paketverlust in Prozent, zum Testen |

**Selbsttest:** `mokoko-cli.exe --test --sifre test --kayip 15` kodiert und verschlüsselt deine Stimme, schickt sie durch die Netzwerkschicht und spielt sie dir wieder vor. `--kayip 15` verwirft absichtlich 15 % der Pakete.

### Die Statuszeile

Die Kommandozeilenversion gibt alle 5 Sekunden eine Statuszeile aus (auf Türkisch):

```
📶 RTT 32 ms | kayıp %3.1 (yedekten kurtarılan 41, tahmin edilen 2) | geç 0 | tampon 60 ms (hedef 60 ms) | boşalma 0
   🎤 mikrofonun -34 dB | otomatik kazanç +16 dB | 🔊 hoparlör %100
```

- **kayıp** (Verlust): Anteil verlorener Pakete
- **yedekten kurtarılan** (aus Redundanz wiederhergestellt): verlorene Frames, die verlustfrei aus der Kopie im nächsten Paket wiederhergestellt wurden
- **tahmin edilen** (verschleiert): Frames, die von der PLC aufgefüllt wurden, weil mehrere hintereinander verloren gingen
- **geç** (verspätet): Pakete, die zu spät für den Jitter-Puffer kamen. Steigt der Wert ständig, wächst der Puffer von selbst
- **tampon / hedef** (Puffer / Ziel): aktuelle und angestrebte Größe des Jitter-Puffers
- **boşalma** (Unterläufe): wie oft Audio nicht rechtzeitig den Lautsprecher erreichte. Steigt der Wert ständig, ist der Computer überlastet
- **mikrofonun … dB** (dein Mikrofon): der Rohpegel deines Mikrofons beim Sprechen. Liegt er unter -45 dB, erhöhe den Mikrofonpegel in Windows unter *Einstellungen → System → Sound → Eingabe*. AGC kann höchstens +30 dB hinzufügen.
- **otomatik kazanç** (automatische Verstärkung): die Anhebung, die AGC gerade anwendet

## <a id="architecture"></a>Architektur

```
Mikro ─► Ringpuffer ─► auf 48 kHz umtasten ─► Echounterdrückung ─► DeepFilterNet3 ─► AGC ─► Stimmeffekt ─► Opus kodieren ─► [verschlüsseln] ─► UDP an alle im Raum ──┐
                                                                                                                                                  │
Lautsprecher ◄─ Ringpuffer ◄─ auf Geräterate umtasten ◄─ mischen ◄─ pro Person: Opus dekodieren / PLC ◄─ Jitter ◄─ [entschlüsseln] ◄─────────────┘
```

Jedes Paket ist verschlüsselt und sieht innen so aus: `[Typ:1][Absender-ID:8][…]`. Die Typen: 1 Audio, 2 Ping (mit Name und erreichbaren Personen), 3 Pong, 4 und 5 weitergeleitete Pakete, 6 verlassen; 7 Nachricht, 8 Bestätigung, 9 bis 11 Dateien; 21 bis 26 Bildschirmfreigabe; 27 Zweitkopie des Tons ein oder aus; 28 Bilder der Personen; 29 Zustand eines erstellten Raums; 30 bis 34 Kamera. Ältere Versionen ignorieren Typen, die sie nicht kennen.

Die Audio-Callbacks arbeiten mit sperrfreien Ringpuffern. So stockt der Ton nicht, selbst wenn Netz oder Encoder langsamer werden.

### Anruf-Engine: `src/`

| Datei | Was sie tut |
|---|---|
| `engine.rs` | das Herz eines Gesprächs: wer da ist, Senden an alle, Weiterleiten, Mischen, Statistik |
| `room.rs`, `signal.rs` | Räume und wie man sich findet, mit einem kleinen MQTT-Client, der drei Server gleichzeitig nutzt |
| `yonet.rs` | erstellte Räume: signierter Zustand, Tür, Stummschalten, Entfernen und Sperren |
| `ekip.rs`, `hat.rs` | Teams und direkte Anrufe: Einladungscodes, GOS-IDs, verschlüsseltes Klingeln |
| `ekip/sohbet.rs`, `parca.rs` | der Team-Chat; Sprachnachrichten und Sticker stückweise ohne Gespräch senden |
| `chat.rs`, `gecmis.rs` | Nachrichten, Dateiübertragung und der verschlüsselte Chatverlauf |
| `sesli.rs`, `cikartma.rs` | Sprachnachrichten und Sticker-Dateien |
| `temiz/` | entfernt die Metadaten aus Bildern, Videos, Tondateien und Dokumenten |
| `crypto.rs`, `keyring.rs` | vom Passwort zum Schlüssel, Schlüssel für jedes Gespräch, Sicherheitscode |
| `kasa.rs` | die verschlüsselte Datendatei: Export, Import, Löschen durch Überschreiben |
| `tor.rs` | Ghost-Modus: Tor (Arti), versteckte Adresse, Verkehr mit konstanter Rate |
| `stun.rs` | findet die öffentliche Adresse und die Art des NAT |
| `audio*.rs`, `pulse.rs` | Mikrofon und Lautsprecher unter Windows, Linux und Android |
| `jitter.rs`, `esnek.rs`, `plc.rs` | ordnet verspätete Pakete, dehnt Sprache ohne andere Tonhöhe, füllt Lücken |
| `dfn.rs`, `denoise.rs` | Rauschunterdrückung (DeepFilterNet3) mit eigenem Code und 8-Bit-Gewichten: dieselbe Qualität (höchstens 0,2 dB Unterschied) in einem Viertel der CPU-Zeit |
| `yanki.rs`, `agc.rs` | Echounterdrückung (Kalman-Filter im Frequenzbereich) und automatische Verstärkung |
| `codec.rs`, `resample.rs` | Opus und Umrechnung zwischen Abtastraten |
| `cue.rs`, `fon.rs` | Töne der App und Hintergrundmusik, alles per Code erzeugt |
| `portre.rs` | die Bilder der Personen im Gespräch |
| `oncelik.rs`, `saat.rs` | Vorrang für zeitkritische Threads; eine Uhr, die auch im Ruhezustand des Geräts weiterläuft |
| `main.rs` | die Kommandozeilenversion |

**Die eingebaute PLC und FEC von `unsafe-libopus`** (eine automatische C-nach-Rust-Übersetzung von libopus) **sind fehlerhaft**: Bei einem verlorenen Frame trieben sie das Signal auf Vollaussteuerung und verursachten Knacken im Lautsprecher (gemessen). Daher sind beide abgeschaltet; stattdessen werden Paketredundanz auf Anwendungsebene und unsere eigene Verschleierung in `src/plc.rs` genutzt.

### Stimmen: `src/voice/`, `src/rvc/`

| Datei | Was sie tut |
|---|---|
| `voice/` | die Stimmeffekte: Tonhöhenerkennung, Tonhöhenverschiebung (TD-PSOLA), LPC-Vocoder, Hall und mehr |
| `ai.rs`, `aimodel.rs` | KI-Stimmen ausführen; Modelle öffnen, prüfen und auflisten |
| `beatrice.rs` | Beatrice 2 auf dem Prozessor |
| `rvc/` | RVC v2 auf der Grafikkarte |

### Bildschirmfreigabe: `src/video/`

| Datei | Was sie tut |
|---|---|
| `capture.rs`, `gpu.rs`, `encoder.rs`, `pipeline.rs` | Aufnehmen, Umwandeln und Kodieren unter Windows |
| `transport.rs` | Teile, gleichmäßiges Senden, erneutes Anfordern, Steuerung der Bitrate |
| `loopback.rs`, `ses_win.rs` | Computerton ohne GOS selbst |
| `anlik.rs`, `kayit.rs`, `pencere.rs` | Bildschirmfotos, Aufnahmen, Fenster, die sich freigeben lassen |
| `linux/` | dasselbe für Linux: GStreamer, X11, Wayland-Portal, PipeWire |
| `kamera.rs`, `kamera_win.rs`, `linux/kamera.rs` | die Kamera für Videoanrufe: öffnen, Größe wählen, kodieren |
| `android.rs` | Bildschirm und Kamera des Handys |

### Die App: `gui/`

| Datei | Was sie tut |
|---|---|
| `ui/` | die Oberfläche; `i18n.js` enthält die Übersetzungen, `sohbet.js` die Chats, `cikartma*.js` die Sticker, `emoji/` die Emojis, `izle.*` ist das Zuschauerfenster, `kamera.*` der Videoanruf |
| `src/lib.rs` | Fenster, Infobereich und die Befehle für die Oberfläche |
| `src/veri.rs`, `src/gecmis.rs` | Datendatei und Chatverlauf |
| `src/ekip.rs`, `src/yazisma.rs` | Klingelfenster, Kontakte, Nachrichten, Sprachnachrichten und Sticker |
| `src/yayin.rs`, `src/halka.rs`, `src/sahne.rs` | Bildschirmfreigabe; reicht Frames an das Zuschauerfenster weiter (Windows) oder zeichnet sie (Linux) |
| `src/kamera.rs`, `src/duvar.rs` | Videoanrufe: deine Kamera und die Bilder aller; unter Linux zeichnet `duvar.rs` sie |
| `src/anlik.rs`, `src/anlik_ayar.rs`, `src/kisayol_*.rs` | Bildschirmfotos und Aufnahmen mit ihren Einstellungen und Tastenkürzeln |
| `src/guncelle.rs`, `src/imza.rs`, `src/sponsor.rs` | Updates, Signaturprüfung, signierte Sponsorenliste |
| `src/aises.rs`, `src/destek.rs` | KI-Stimmen und die Zusatzdateien für RVC |
| `src/otobaslat.rs`, `src/uyku.rs`, `src/cizim.rs` | Start mit dem System, Anhalten im Infobereich, Zeichnen unter Linux ohne OpenGL |
| `src/kurulum.rs`, `kurulum/gos.nsi` | die installierte Fassung und ihr Installationsprogramm |

### Android: `gui/android/`

| Datei | Was sie tut |
|---|---|
| `Kopru.kt`, `gui/src/android.rs` | die Brücke zwischen Kotlin und Rust |
| `Hizmet.kt`, `Nabiz.kt` | Hintergrunddienst und der Puls, der das Handy beim Warten schlafen lässt |
| `CagriActivity.kt`, `Bildirimler.kt` | Bildschirm für eingehende Anrufe und Benachrichtigungen |
| `Ekran.kt`, `EkranSes.kt`, `Kayit.kt` | Bildschirm und Ton aufnehmen, Aufzeichnung |
| `Goruntu.kt`, `IzleActivity.kt` | einen geteilten Bildschirm ansehen |
| `Kamera.kt`, `KameraActivity.kt` | die Handykamera und der Bildschirm für Videoanrufe |
| `Ses.kt` | wo der Ton herauskommt: Lautsprecher, Hörmuschel, Headset |
| `derle.sh` | baut die APK |

### Werkzeuge: `araclar/`

| Datei | Was sie tut |
|---|---|
| `fon_muzigi.py` | komponiert die Hintergrundmusik |
| `gurultu_modeli.py` | wandelt das Modell der Rauschunterdrückung in das GOS-eigene Format um (`src/dfn3ll.bin`) |
| `rvc*.py`, `rmvpenet.py` | bereiten die Netze für RVC vor |
| `emoji_listesi.py` | erstellt die Emoji-Liste und ihre Namen aus den Daten von Unicode |

`yamalar/rdrand` ersetzt eine kleine Bibliothek, die Arti verwendet. Das Original ließ GOS auf Handys mit altem Linux-Kernel abstürzen, wenn jemand einen Ghost-Raum erstellte.

## <a id="sponsors"></a>Die Sponsorenliste

Die App lädt die Sponsorenliste aus dem Ordner `sponsorlar/` dieses Repositorys, wenn du das Pergament öffnest (höchstens alle 6 Stunden, nie im Ghost-Modus); so können Sponsoren ohne neue Version wechseln. Die Liste ist mit demselben Schlüssel signiert wie Updates, und die App zeigt nichts Unsigniertes; beim Abrufen sieht GitHub deine IP-Adresse. **Für den Maintainer:** `sponsorlar\liste.txt` bearbeiten, Bilder in `sponsorlar\kaynak\` legen und `.\sponsor.ps1` ausführen. Das Skript verkleinert die Bilder, signiert die Liste, aktualisiert die Tabelle auf der Startseite und `SPONSORS.md` und pusht nach einer Rückfrage.

## <a id="licenses"></a>Lizenzen

GOS selbst steht unter der [MIT-Lizenz](../LICENSE).

Komponenten Dritter haben ihre eigenen Lizenzen; die Lizenzen der eingebetteten DeepFilterNet3-Rauschunterdrückung liegen im Ordner [`lisanslar/`](../lisanslar). Die KI-Stimmen-Engine ist eine eigene Umsetzung der Netze aus dem MIT-lizenzierten Trainer von Project Beatrice (`lisanslar/Beatrice-Trainer-LICENSE-MIT.txt`). Das RVC-Netz ist eine Neufassung des Netzes aus dem MIT-lizenzierten RVC-Projekt; die optionale RVC-Unterstützung enthält ONNX Runtime und ContentVec (MIT), RMVPE (Apache-2.0) sowie Microsoft DirectML, unter Linux stattdessen das WebGPU-Plugin von ONNX Runtime (MIT) (Lizenzen in `lisanslar/` und im Download).

Die Emoji-Liste und die Namen stammen aus den Daten von Unicode; deren Lizenz liegt in [`gui/ui/emoji/LICENSE.txt`](../gui/ui/emoji/LICENSE.txt).
