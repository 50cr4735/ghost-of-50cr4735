# Ghost of 50cr4735: Peer-to-Peer-Sprachanrufe in Rust

[English](README.md) | [Türkçe](README.tr.md) | **Deutsch** | [Русский](README.ru.md) | [中文](README.zh.md)

<div align="center">

<img src="docs/img/banner-de.webp" alt="GOS: Deine Daten bleiben bei dir. Keine Werbung, keine Kosten, kein Konto." width="100%">

### [⬇ GOS.exe herunterladen](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe)
Windows 10/11 ([Setup](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe)) · Linux ([AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage)) · [Android](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk) · kostenlos und Open Source (MIT)

<table><tr>
<td valign="top" width="33%"><h3 align="center">DEINE DATEN BLEIBEN BEI DIR</h3><p align="center">Kein Konto und kein eigener Server. Stimme, Chat und Dateien gehen Ende-zu-Ende-verschlüsselt direkt von Computer zu Computer.</p></td>
<td valign="top" width="33%"><h3 align="center">KEINE WERBUNG · KEINE KOSTEN</h3><p align="center">Keine Werbung, kein Abo, kein Tracking. GOS ist Open Source und lebt von seinen Sponsoren.</p></td>
<td valign="top" width="33%"><h3 align="center">GHOST-MODUS</h3><p align="center">Wenn Privatsphäre am wichtigsten ist, läuft alles über Tor: Niemand sieht deine IP-Adresse, nicht einmal deine Gesprächspartner.</p></td>
</tr></table>

<table><tr>
<td align="center" width="25%"><img src="docs/img/de/oda.webp" width="190" alt="Räume"><br><b>Räume</b><br><sub>bis zu 8 Personen</sub></td>
<td align="center" width="25%"><img src="docs/img/de/dogrudan.webp" width="190" alt="Direkte Anrufe"><br><b>Direkte Anrufe</b><br><sub>mit einer GOS-ID</sub></td>
<td align="center" width="25%"><img src="docs/img/de/mod.webp" width="190" alt="Normal oder Ghost"><br><b>Normal oder Ghost</b><br><sub>Ghost läuft über Tor</sub></td>
<td align="center" width="25%"><img src="docs/img/de/parsomen.webp" width="190" alt="Sponsoren"><br><b>Sponsoren</b><br><sub>statt Werbung</sub></td>
</tr></table>

</div>

## Download

**[⬇ GOS.exe herunterladen](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe)**
(Windows 10/11, 64 Bit) · [alle Versionen](https://github.com/50cr4735/ghost-of-50cr4735/releases)

Keine Installation, kein Kompilieren: exe herunterladen, doppelklicken, fertig. Es ist eine einzige Datei; alles
Nötige steckt darin, und WebView2 ist in Windows 10/11 bereits enthalten. Lege sie in einen eigenen Ordner (z. B.
`Dokumente\GOS`) statt nach „Programme“, damit die eingebaute Aktualisierung sie ersetzen kann.

**Lieber eine normale Installation?** [GOS-Setup.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe) installiert dieselbe App für dein Windows-Konto (nach
`%LOCALAPPDATA%\Programs\GOS`, ohne Administratorrechte), mit Eintrag im Startmenü, auf Wunsch einer Desktop-Verknüpfung und einem
Eintrag unter *Installierte Apps* zum Deinstallieren. Findet es ein portables GOS (neben der Setup-Datei oder die mit Windows startende
Kopie), bietet es an, dessen Daten zu kopieren; fehlt WebView2, installiert es das. Beide Varianten aktualisieren sich gleich. Beim Deinstallieren bleiben deine Daten erhalten, wenn du nichts anderes wählst.

- **„Der Computer wurde durch Windows geschützt“ (SmartScreen):** Die exe ist nicht mit einem kostenpflichtigen
  Zertifikat signiert, daher warnt Windows beim ersten Start eventuell. Klicke auf **Weitere Informationen →
  Trotzdem ausführen**.
- **Firewall:** Wenn Windows fragt, wähle **Zulassen**; sonst können Anrufe keine Verbindung aufbauen.
- **Updates:** Die App meldet beim Start, wenn es eine neue Version gibt; wenn du willst, drückst du *Aktualisieren*.
- Jede Version wird von GitHub Actions aus dem Quellcode dieses Repositorys gebaut (siehe
  `.github/workflows/release.yml`), und die Versionshinweise nennen die SHA-256-Prüfsumme jeder Datei.

**Linux (64 Bit):** Lade **[GOS-x86_64.AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage)** herunter, mach sie ausführbar (`chmod +x GOS-x86_64.AppImage`
oder *Eigenschaften → Als Programm ausführen erlauben*) und starte sie. Sie aktualisiert sich selbst wie die
Windows-Version. Unter Ubuntu, Debian oder Linux Mint kannst du stattdessen das `.deb` von der [Versionsseite](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest)
installieren (`sudo apt install ./GOS_<Version>_amd64.deb`); es wird durch Installieren des neuen `.deb` aktualisiert.
Alles aus der Windows-Version funktioniert; die wenigen Unterschiede bei der Bildschirmfreigabe stehen im englischen README
([Screen sharing on Linux](README.md#screen-sharing-on-linux)). Das Tray-Symbol braucht AppIndicator-Unterstützung
(unter GNOME die Erweiterung „AppIndicator and KStatusNotifierItem Support“).

**Android 9 oder neuer (64-Bit-ARM):** Öffne diese Seite auf dem Handy, lade **[GOS.apk](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk)** herunter und tippe darauf. Android fragt einmal, ob dein
Browser Apps installieren darf, und Play Protect warnt eventuell, weil die App nicht aus dem Play Store kommt. Räume, Teams, direkte Anrufe, Chat, Dateien, Ghost-Modus, Stimmeffekte und
Beatrice-2-Stimmen funktionieren, und du kannst Bildschirme ansehen, die Computer freigeben. Anrufe laufen bei ausgeschaltetem Bildschirm weiter und lassen sich annehmen, ohne das Handy zu entsperren. Unterschiede:

- Das Handy kann im Gespräch seinen eigenen Bildschirm teilen, samt dem Ton, der darauf läuft (ab Android 10; manche Musik- und Film-Apps lassen ihren Ton nicht aufnehmen). Android fragt jedes Mal nach der Erlaubnis.
- *Bildschirm aufnehmen* steht unter dem Teilen-Knopf. Für ein Bildschirmfoto öffne im Gespräch die Benachrichtigungen und tippe in der Gesprächsbenachrichtigung auf *Bildschirmfoto*. GOS fragt dann, ob es in den Chat gesendet werden soll; Gesendetes bleibt auch in `Download/Ghost of 50cr4735/Kayıtlar` (nicht im Ghost-Modus).
- RVC-Stimmen gibt es auf dem Handy nicht.
- Damit du erreichbar bist, bleibt GOS im Hintergrund verbunden; Android zeigt dafür eine stumme Benachrichtigung (abschaltbar in *⚙ Einstellungen*). Erlaube auch Benachrichtigungen: Ohne sie siehst du Anrufe nur, solange GOS auf dem Bildschirm ist. Nach einem Neustart des Handys
  verbindet sich GOS von selbst, sobald du es entsperrst (*Beim Einschalten des Telefons starten*); manche Handys verlangen dafür zusätzlich die Erlaubnis *Autostart* in den Android-Einstellungen. Auf Honor- und Huawei-Handys ist das die Einstellung *App-Start*; GOS fragt einmal und bringt dich dorthin. Beim ersten Öffnen bittet GOS dich, die Akku-Beschränkung von Android aufzuheben. Erlaube es: Anrufe kommen dann pünktlich an, und GOS braucht weniger Akku, weil das Handy beim Warten schlafen kann. (Später geht das auch in den Einstellungen mit *Akku-Beschränkung aufheben*.)
- Empfangene Dateien liegen in `Download/Ghost of 50cr4735`. Updates werden wie am Computer anhand der Signatur des Entwicklers geprüft, danach bittet Android dich, die Installation zu bestätigen.
- Beim Deinstallieren werden deine Daten gelöscht; exportiere sie vorher in *⚙ Einstellungen*.

## Was ist das?

*Stream • Voice • Ghost Mode.* (Früher Mokoko.)

Eine serverlose Anruf-App, die Computer direkt über UDP verbindet. Es gibt **Räume für bis zu 8 Personen**,
**Teams**, die einander anrufen, und **direkte Anrufe** an die GOS-ID einer Person, wie eine Telefonnummer. Während eines Anrufs kannst du **chatten** (auch Bilder und Dateien) und
**deinen Bildschirm mit bis zu 4K 120 FPS teilen**. Es gibt zwei Modi: **Normal** für Leistung und Qualität und
**Ghost** für maximale Privatsphäre, bei dem alles über das Tor-Netzwerk läuft (siehe unten).
Die App ist bewusst einfach gehalten, aber alles, was über die Gesprächsqualität entscheidet, ist da:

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
| **Stimmverzerrer** (14 Effekte) | Frau, Roboter, Cyborg, Dämon, Walkie-Talkie, Höhle… Sofort umschaltbar während des Anrufs; die Gegenseite hört die veränderte Stimme |
| **Räume (bis zu 8 Personen)** | Alle, die denselben Raumnamen und dasselbe Passwort eingeben, landen im selben Anruf. Jeder hört jeden direkt; können sich zwei nicht direkt verbinden, wird ihr Audio automatisch über ein anderes Mitglied weitergeleitet |
| **Direkte Anrufe** | Jeder hat eine **GOS-ID** (`XXXX-XXXX-XXXX-XXXX`). Gib die ID einer Person ein und ruf sie an wie mit einem Telefon: Bei ihr klingelt es, sie nimmt an oder lehnt ab. Mit *Nicht stören* klingelt nichts, der Anruf erscheint als verpasst. Speichere Personen unter einem beliebigen Namen in deinen **Kontakten** und ruf sie mit einem Klick an oder **schreib** ihnen |
| **Teams** | Einmal mit einem Einladungscode beitreten, dann sehen, wer online ist, und **einander anrufen** wie bei Discord. Es klingelt auch, wenn die App nur als Symbol im Infobereich läuft |
| **Chat** | Textnachrichten, Bilder (mit Vorschau im Chat) und Dateien bis 8 GB, von Person zu Person, Ende-zu-Ende-verschlüsselt und mit SHA-256 geprüft |
| **Bildschirmfreigabe** (720p30 bis 4K60) | GPU-Aufnahme + Hardware-Kodierung in der gewählten Komprimierung: H.264 (Standard), HEVC oder AV1 (Intel Quick Sync / NVIDIA NVENC / AMD AMF), Hardware-Dekodierung bei den Zuschauern. Kann Computer-Audio einschließen |
| **Bildschirmfotos und Bildschirmaufnahme** | Während eines Gesprächs macht F12 ein Bildschirmfoto, F10 startet und beendet eine Bildschirmaufnahme (H.264-MP4 bis 1080p60 mit Computer-Audio; Gesprächsstimmen werden nicht aufgenommen). Ein kleines Fenster unten rechts teilt sie im Chat (sie bleiben im Ordner `Kayıtlar` neben `GOS.exe`, ist er nicht beschreibbar, in Bilder bzw. Videos\Ghost of 50cr4735; im Ghost-Modus werden sie nach dem Gespräch gelöscht) oder löscht sie; ohne Auswahl wird gelöscht. Funktioniert im Hintergrund und in Spielen; die Tasten lassen sich in den Einstellungen ändern |
| **ChaCha20-Poly1305 + Forward Secrecy** | Das Passwort wird mit Argon2id zu einem Schlüssel. Sprache, Chat, Dateien und Video werden mit anrufbezogenen Schlüsseln verschlüsselt, die regelmäßig erneuert werden. Ein Sicherheitscode zeigt, ob jemand dazwischensitzt |
| **Deine Daten in einer Datei** | Name, Einstellungen, Teams und Schlüssel liegen in einer einzigen verschlüsselten Datei neben der App. Mit Passwort exportieren, auf einem anderen Computer importieren oder alles auf einmal vernichten |
| **Chatverlauf** | Bei Neuinstallation an. Nachrichten und Dateien bleiben verschlüsselt nur auf deinem Computer; du wählst, welche Gespräche gespeichert werden (Räume, Teams, direkte Anrufe, Verbindungen per Code). Im Ghost-Modus nie |
| **5 Sprachen** | Die Oberfläche gibt es auf Türkisch, Englisch, Deutsch, Russisch und Chinesisch (Auswahl auf dem Startbildschirm). Standard ist die Windows-Sprache |
| **Ping/RTT- und Verluststatistik** | Verbindungsstatus alle 5 Sekunden |
| **Reines Rust** | Kein CMake und kein C-Compiler nötig (für Opus wird `unsafe-libopus` verwendet) |

In einem verlustfreien Netz liegt die Mund-zu-Ohr-Latenz bei etwa **60–100 ms**.

## Kompilieren

```powershell
cargo build --release
```

Ergebnis: `target\release\mokoko-cli.exe`, die Kommandozeilenversion. Eine einzige Datei (~3 MB), die **keine
Installation braucht**. Die C-Laufzeit ist eingebunden, die Gegenseite muss also weder Visual C++ noch sonst etwas
installieren. Schick diese Datei deinem Freund.

### Grafische Oberfläche (Tauri)

```powershell
cargo build --release -p mokoko-gui
```

Ergebnis: `target\release\GOS.exe` (die Kommandozeilenversion `mokoko-cli.exe` bleibt getrennt). Eine
Fenster-App im dunklen Design mit Verbindungscode, Kopierknopf, Pegelanzeigen, Stummschaltung, Lautstärkeregler
und Verbindungsstatistik. Die Oberflächendateien sind in die exe eingebettet, sie kann also als einzelne Datei
verschickt werden. Sie nutzt WebView2, das mit Windows 10/11 kommt (Chromium wird nicht mitgeliefert, das hält sie
klein und leicht). Node.js wird nicht gebraucht.

**Startbildschirm:** Jeder Start beginnt mit einer kurzen Intro-Animation (die Steinbüste verwandelt sich in den
Geist und endet auf dem Titel „GHOST OF 50cr4735“), deinem Benutzernamen, der Sprachauswahl mit Flaggen, einer
Update-Prüfung und einem Link zu dieser GitHub-Seite. Name und Sprache werden nur hier abgefragt. Der Knopf **Die den Geist befreien** oben entrollt ein Pergament mit den Sponsoren von GOS (siehe [Sponsoren](#sponsoren-die-den-geist-befreien)).

**Dein Bild:** Klicke auf den Kreis neben deinem Namen und wähle ein Bild. Es ersetzt oben links neben *GHOST OF …* das
Logo der App, und die Personen im Anruf sehen dich damit. Das Bild wird auf deinem Computer quadratisch zugeschnitten,
auf 256×256 verkleinert und neu kodiert (versteckte Angaben wie der Aufnahmeort werden nicht mitgeschickt) und
verschlüsselt nur an die Personen im Anruf gesendet. Wer eine ältere Version nutzt, sieht stattdessen deine Initialen.

**Moduswahl:** Nach *Weiter* teilt sich der Bildschirm: links das dunkelgrüne **Normal**, rechts das dunkelrote
**Ghost**. Farben und Landschaft der gewählten Seite werden zum Design der App. Außerhalb eines Anrufs führt **← Zurück**
oben hierher und der Zurück-Knopf hier zum Startbildschirm. Klicke oben auf das Logo des Modus, um zu sehen, wie er
funktioniert.

**Töne:** Auf dem Startbildschirm und bei der Moduswahl läuft zuerst die Musik des Intros und geht dann sanft in ein ruhiges, 96 Sekunden langes Stück über. Nach der Wahl übernimmt die
Hintergrundmusik des Modus (friedlich in Normal, dunkel und geheimnisvoll in Ghost) und läuft nahtlos in Schleife, bis du
einen Raum oder ein Gespräch betrittst; danach kehrt sie zurück, bei ausgeblendetem Fenster pausiert sie. Alle drei Stücke wurden für dieses Projekt im Code erzeugt (`araclar/fon_muzigi.py`). Kurze Töne begleiten Beitreten und Verlassen, neue
Nachrichten, Stummschalten und Modiwechsel (der von Ghost ist eine tiefere, dunklere Version des Normal-Tons). Sie werden im Code erzeugt,
laufen im Anruf über die gewählten Kopfhörer und sind auch zu hören, wenn das Fenster im Infobereich ist. Ist der
Chat vor dir, bleibt der Nachrichtenton aus. Der 🔊-Knopf oben schaltet die Musik stumm; unter
**⚙ Einstellungen** oben links auf dem Startbildschirm gibt es Schalter für beides.

**Updates:** Beim Öffnen fragt die App GitHub nach der neuesten Version; gibt es eine neuere, erscheint oben ein Hinweis.
Ob du sie installierst, entscheidest du: *Später* blendet ihn bis zum nächsten Start aus. *Aktualisieren* lädt die neue exe
herunter (HTTPS, nur aus den Releases dieses
Repositorys; Größe und Dateityp werden geprüft, ohne gültige **Ed25519-Signatur** des Entwicklers
wird nichts installiert), setzt sie an die Stelle der laufenden exe und startet die App neu.
Betrittst du während des Downloads ein Gespräch, wartet der Neustart, bis es endet.

Die Prüfung beim Start geht direkt an GitHub (nicht über Tor); GitHub kann also deine IP-Adresse sehen und dass du die App
geöffnet hast. Wenn du das nicht willst, schalte auf dem Startbildschirm *⚙ Einstellungen* → *Beim Start nach Updates suchen* aus: Dann wird
GitHub nur kontaktiert, wenn du auf dem Startbildschirm *Nach Updates suchen* drückst. Liegt die App in einem Ordner ohne
Schreibrecht (z. B. „Programme“), sagt sie das.

Der Signaturschlüssel liegt nur auf dem Computer des Entwicklers, nicht auf GitHub: Selbst wenn das GitHub-Konto
übernommen wird, installiert die App keine unsignierte exe. Die Signatur umfasst auch die Versionsnummer, eine alte exe
lässt sich also nicht als neue Version ausgeben. (Der erste Download und Updates durch 1.1.1 und älter sind davon nicht
abgedeckt.)

Eine neue Version veröffentlichen: `version` in `gui/Cargo.toml` und `gui/tauri.conf.json` erhöhen, committen, dann
ein Tag mit derselben Version pushen (`git tag v0.2.0`, `git push origin v0.2.0`). GitHub Actions baut die exe unter
Windows und erstellt das Release mit angehängter `GOS.exe` (~20–30 Minuten). Der Workflow lehnt ein Tag
ab, das nicht zur Version in `gui/Cargo.toml` passt.

Sobald das Release existiert, die exe herunterladen und signieren: `cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS.exe`; ebenso die AppImage: `cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS-x86_64.AppImage linux` (schreibt `imzalar/v1.2.0-linux.sig`).
Die erzeugte `imzalar/v1.2.0.sig` nach `main` pushen; bis dahin meldet die App, dass die Version noch nicht signiert ist.
Der Schlüssel liegt in `%USERPROFILE%\.ghost50-imza`: sichern und nicht ins Repository legen. Für einen Fork mit
`-- anahtar` einen eigenen erzeugen.

**Läuft im Hintergrund weiter:** Das Schließen des Fensters beendet die App nicht; sie läuft im Infobereich weiter
(unten rechts, unter dem Pfeil **^**, wenn Windows das Symbol ausblendet), und ein laufender Anruf geht weiter. Ein
Klick auf das Symbol holt das Fenster zurück; zum Beenden Rechtsklick und **Beenden** wählen. Es läuft immer nur
eine Kopie: Ein erneutes Öffnen holt das vorhandene Fenster zurück (`--coklu` erlaubt eine zweite Kopie, z. B. zum
Testen auf einem Computer; lege sie in
einen eigenen Ordner, denn nur eine Kopie kann eine Datendatei verwenden).

**Startet mit Windows:** GOS startet bei der Windows-Anmeldung ohne Fenster als Symbol im Infobereich, damit dein Team dich
anrufen kann. Das ist standardmäßig an; ausschalten kannst du es auf dem Startbildschirm unter *⚙ Einstellungen* → *Mit Windows
starten*. Es ist ein gewöhnlicher Eintrag in der Autostart-Liste deines Kontos (`HKCU\…\CurrentVersion\Run`) und braucht
keine Administratorrechte. Deaktivierst du GOS im Autostart des Task-Managers, hält sich die App daran. Schalte die
Einstellung aus, bevor du die exe löschst.

`.\paketle.ps1` baut alles und bereitet den Ordner `dagitim\GOS\` vor (exes + `lisanslar\`); den Ordner
zippen und verschicken. Nur `GOS.exe` zu schicken reicht ebenfalls.

Ressourcenverbrauch war ein Designziel:
- Die Oberfläche ist schlichtes HTML/CSS/JS ohne Framework, mit der Systemschrift und eingebetteten SVG-Symbolen.
  Es wird nichts heruntergeladen.
- Der Status wird nur während eines Anrufs abgefragt (5-mal pro Sekunde verbunden, 2-mal beim Warten). Ist das
  Fenster minimiert oder ausgeblendet, **stoppt** die Abfrage komplett. Nur geänderte Werte werden in die Seite
  geschrieben (schon das erneute Schreiben desselben Textes zwingt den Browser zu unnötiger Stil- und Zeichenarbeit).
- Animationen nutzen nur `transform`/`opacity` (die Seite muss dafür nicht neu angeordnet werden), Unschärfe-
  Effekte gibt es keine.
- WebView2 startet in einem leichten Modus: GPU-Beschleunigung, Netzwerkverkehr im Hintergrund und Browserfunktionen
  wie Übersetzung, SmartScreen und Erweiterungen sind aus, und die JavaScript-Engine läuft im `lite-mode`. GPU- und
  Netzwerkdienst laufen im WebView2-Hauptprozess statt in eigenen Prozessen (zwei Prozesse und ~20 MB weniger; der
  separate GPU-Prozess verbrauchte selbst im Leerlauf CPU).
- Gemessen unter Windows (Laptop mit 4 Kernen und 8 Threads, Speicher laut Task-Manager, App + alle WebView2-Prozesse):

  | Zustand | Speicher | CPU (aller Kerne) |
  |---|---|---|
  | Startbildschirm, Leerlauf | ~80 MB | ~0,1 % |
  | Im Anruf, Fenster offen | ~90 MB | ~0,5–1,2 % (mehr, während gesprochen wird) |
  | Im Anruf, minimiert | ~65 MB | ~0,6–0,7 % (fast alles Audioverarbeitung) |
  | Beim Teilen eines bewegten Bildes (720p60) | ~85–130 MB | ~2–3 % |
  | Beim Zuschauen, bewegtes Bild (720p60) | ~220 MB | ~5–8 % |

  **Im Infobereich (Tray)** wird WebView2 angehalten und Windows holt sich den Speicher zurück: **~14 MB** nach 1 Minute
  (~70 MB ohne Anhalten). Anrufe, Töne und Streams laufen normal weiter.

  Ein Anruf braucht ~10 MB mehr, und der Speicher bleibt auch bei langen Anrufen konstant. Das Fenster öffnet sich in
  ~0,3 s, der Verbindungscode ist in ~1 s bereit.
- Tastatur: **M** stumm, **+ / -** Lautstärke, **E** nächster Stimmeffekt (**Umschalt+E** vorheriger).
- Stimmeffekte brauchen 0,1–0,8 % eines Kerns (die Tonhöhensuche ist SIMD-freundlich geschrieben, Fensterfunktionen
  kommen aus einer Tabelle, geschichtete Effekte teilen sich eine Tonhöhensuche, und Verlangsamungen durch
  „denormale“ Zahlen sind in der Stille abgeschaltet).


## Stimmeffekte

Du kannst deine Stimme während eines Anrufs verändern. Der Effekt wird auf deinem eigenen Computer angewendet, dein
Freund hört also nur die veränderte Stimme. Dein Freund braucht **nicht** dieselbe Version (eingehendes Audio wird
wie normales Audio dekodiert).

**In der App:** Klicke in der Karte *Stimmeffekt* auf einen Effekt. Vor einem Anruf spielt **Stimme testen**
deine eigene Stimme mit dem Effekt ab (Kopfhörer aufsetzen). Während eines Anrufs liegt die Karte unter den
Bedienelementen, und **E** schaltet zum nächsten Effekt.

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
| 👽 Außerirdischer | Schwankende hohe Tonhöhe, Ringmodulation, Chorus |
| 👻 Phantom | Flüstern (echtes Atemrauschen) + eine zitternde tiefe Schicht, kalter langer Hall |
| 📻 Walkie-Talkie | Schmalband, Verzerrung, Rauschen beim Sprechen, ein „kssht“-Squelch am Ende |
| 🏔️ Höhle | Felsreflexionen + langer Höhlenhall |
| 👾 8-Bit | Rechteck-Synthesizer, der deine Tonhöhe auf Noten rastet, niedrige Auflösung |
| 🎛️ Eigene | Tonhöhe (−12..+12) und Klangfarbe (−8..+8 Halbtöne) selbst einstellen |

- **Menschliche Stimmen** (Frau, Mann, Streifenhörnchen, Riese, Dämon) verschieben nicht um eine
  feste Anzahl Halbtöne. Sie lernen in wenigen Sekunden die durchschnittliche Tonhöhe des Sprechers und bewegen die
  Stimme zu einer **Zieltonhöhe**; auch die Klangfarbe wird an die Vokaltraktlänge des Sprechers angepasst. So
  erreichen eine tiefe Männerstimme und eine hohe Frauenstimme dasselbe Ziel.
- Die Tonhöhenverschiebung nutzt TD-PSOLA, wobei die Grains **an den Stimmlippenimpulsen ausgerichtet** sind (früher
  wurden sie an zufälligen Stellen geschnitten, was die Stimme rau und dumpf machte). Diese Effekte fügen **~43 ms**
  Latenz hinzu.
- Roboter, 8-Bit, Cyborg und die Flüsterschichten nutzen einen LPC-Vocoder: Die Mundform wird alle 10 ms bestimmt und
  die Quelle durch eine synthetische ersetzt; Laute wie „s“ und „sch“ werden mit Rauschen erzeugt.
- Die Hallräume sind FDN-Hallräume mit 8 Leitungen (kein metallisches Klingeln). Alle Effekte sind in der Lautheit an
  das Original angeglichen.
- Jeder Effekt braucht 0,1–0,8 % eines Kerns.

**Auf der Kommandozeile:** `--efekt kadin` (oder `-e robot`); für eigene Einstellungen `--efekt ozel --perde 5 --tini 2`.
Während eines Anrufs schaltet **e + Enter** zum nächsten Effekt, und ein Effektname + Enter (z. B. `iblis`) wählt
ihn direkt.

### KI-Stimmen (Beatrice 2 und RVC)

Die Karte *Stimmeffekt* hat auch den Bereich **KI-Stimmen** mit zwei Überschriften: **Beatrice 2** und **RVC** (optional, wird dort installiert). Er nutzt Stimmmodelle für [Beatrice 2](https://prj-beatrice.com/):
Deine Worte und Betonung bleiben, die Stimme wird die des Modells. **Die App enthält kein Modell und lädt von sich aus keines herunter.**

- **Tsukuyomi-chan:** Klicke auf **Project Beatrice**, stimme auf der [offiziellen Seite](https://prj-beatrice.com/2.0.0-rc.0-official-model-1-terms.html) den Bedingungen zu, lade die .zip
  herunter und wähle sie in der App aus. Die Bedingungen erlauben keine Weitergabe des Modells, deshalb liegt es hier nicht bei.
- **Eigene Modelle:** **+ Modell hinzufügen** nimmt eine `.zip` oder die `.toml` eines entpackten Modellordners an, erstellt mit
  Beatrice 2 **2.0.0-rc** (andere Versionen werden abgelehnt). Jedes Modell hat eigene Nutzungsbedingungen; du bist dafür verantwortlich, sie einzuhalten.
- **RVC-Stimmen:** **AI LAB Türkiye** unter der Überschrift RVC führt zur [Modellseite](https://huggingface.co/ailabturkiye/models) dieser Community. **+ Modell hinzufügen** nimmt auch RVC-**v2**-Modelle mit Tonhöhe an (`.pth` oder eine `.zip` mit einer solchen Datei). Sie laufen auf der
  Grafikkarte (unter Windows mit DirectML, unter Linux mit Vulkan) und fügen etwa 150 ms Verzögerung hinzu (bis etwa 300 ms, wenn die Karte längere Blöcke braucht, was unter Linux üblich ist); nimm daher möglichst Beatrice 2. Gemessen auf einem Laptop mit RTX 3050 Ti: 25–50 %
  GPU-Last beim Sprechen, fast keine bei Stille; schwächere Karten kommen eventuell nicht mit. Die nötigen Zusatzdateien liegen der App nicht bei:
  **RVC-Unterstützung installieren** lädt sie einmalig (281 MB; unter Linux 302 MB) aus den Releases dieses Repositorys und prüft sie mit einer eingebauten SHA-256-Summe. Unter Linux kommen
  ONNX Runtime und das WebGPU-Plugin aus Microsofts eigenen Veröffentlichungen (GitHub und PyPI); die App schaltet die Nutzungsdaten ab, die sie sonst an Microsoft senden würden. Außerdem ist ein Vulkan-Treiber nötig (im NVIDIA-Treiber enthalten, für AMD und Intel `mesa-vulkan-drivers`). Die App liest aus der
  Datei, welche Tonhöhen das Modell gelernt hat, und begrenzt den Regler darauf; bei Modellen, die nicht auf der offiziellen 40k-/48k-Basis von RVC beruhen, geht das nicht, stelle ihn dort nach Gehör ein.
- Beatrice 2 läuft nur auf der CPU, mit etwa 30 ms zusätzlicher Verzögerung. Während eine Stimme lädt oder falls sie sich nicht öffnen lässt, wird
  **Stille** gesendet, damit deine echte Stimme nicht durchrutscht.
- Modelle liegen im Datenordner der App und lassen sich in derselben Karte löschen. Sie werden nur als Daten gelesen; Code daraus wird nicht ausgeführt.

## Modi: Normal und Ghost

Der Modus wird auf dem geteilten Bildschirm nach dem Startbildschirm gewählt. **Normal** zielt wie bisher auf beste Geschwindigkeit
und Qualität. **Ghost** entscheidet sich bei jeder Frage für die Privatsphäre und nimmt dafür mehr Latenz und
geringere Qualität in Kauf. Die Wahl wird nicht gespeichert; die App fragt bei jedem Start. **Ghost-Räume sind von
normalen Räumen getrennt:** Alle müssen Ghost wählen, um sich zu treffen, selbst mit demselben Namen und Passwort.
Ghost kennt nur Räume (der Verbindungscode ist deaktiviert, weil er deine IP-Adresse enthält).

| | Normal | Ghost |
|---|---|---|
| Passwort → Schlüssel (Argon2id) | 64 MB, ~0,1 s | 256 MB, ~0,6 s |
| Erneuerung der anrufbezogenen Schlüssel | Alle 30 Minuten | Alle 2 Minuten |
| Sicherheitscode | Beim Überfahren einer Person | In der Personenliste angezeigt |
| Raumname, Lautstärke pro Person | Auf dem Computer gespeichert | Nicht gespeichert |
| Chatverlauf | Standardmäßig an, abschaltbar | Nie gespeichert |
| Verbindung | Direkt (UDP), bei Bedarf über ein Raummitglied weitergeleitet | **Tor-Netzwerk** (versteckte .onion-Adresse) |
| Wer deine IP-Adresse sieht | Raummitglieder, der Treffpunkt-Server | **Niemand** |
| Treffpunkt-Server (MQTT), STUN | Genutzt | **Nicht genutzt** |
| Sprachlatenz (Hin und zurück) | ~20–80 ms | ~300–700 ms |
| Bildschirmfreigabe | Bis 4K 120 FPS | 720p 30 FPS, ~0,5–1,5 Mbit/s |
| Sprachpakete | Variable Größe (beste Qualität) | **Feste Größe** (bis 48 kbit/s) |
| Deckverkehr (Auffüllen mit konstanter Rate) | — | **Ja**: Sprechen und Stille sind am Verkehr nicht zu unterscheiden |
| Empfangene Dateien, eingefügte Bilder | Im Ordner „Downloads“ gespeichert | In einem temporären Ordner gehalten und am Ende des Anrufs **gelöscht** |

Dein Benutzername wird in beiden Modi auf dem Startbildschirm gespeichert.

### Einen Ghost-Raum einrichten

1. Alle wählen bei der Moduswahl **Ghost** und geben Raumnamen und Passwort ein. Schick den Einladungstext über einen sicheren
   Kanal.
2. **Eine Person drückt „Raum erstellen“.** Die anderen drücken **„Raum beitreten“**. Der Raum besteht, solange sein
   Ersteller online ist; geht der Ersteller, warten die anderen und verbinden sich automatisch neu, sobald der Raum
   wieder erstellt wird.
3. Wegen Tor kann die erste Verbindung 10–60 Sekunden dauern. Die Raumkarte zeigt den Tor-Status.

**So funktioniert es:** Aus Raumname + Passwort wird ein Schlüssel abgeleitet (Argon2id), und aus diesem Schlüssel
die versteckte **.onion-Adresse** des Raums. Der Ersteller öffnet an dieser Adresse einen Tor-Onion-Dienst mit
**Arti**, der offiziellen Rust-Implementierung des Tor-Projekts, die in die App eingebaut ist (Tor Browser wird nicht
gebraucht). Die Beitretenden verbinden sich über Tor mit dieser Adresse. Jede Verbindung läuft über 6 Tor-Relays:
Der Ersteller erfährt die IP-Adressen der Beitretenden **nie**, und die Beitretenden erfahren die des Erstellers
nie; dein Internetanbieter sieht nur, dass du Tor nutzt, nicht mit wem du sprichst. Der Ersteller leitet die Pakete
der anderen untereinander weiter. Die eigene Verschlüsselung der Anruf-Engine (siehe unten) bleibt innerhalb der
Tor-Verschlüsselung erhalten. Die Engine ist nur an den lokalen Rechner gebunden (127.0.0.1), kann also kein einziges
Paket an Tor vorbei ins Internet schicken. Die temporären Dateien von Tor werden beim Schließen des Raums gelöscht,
Schlüssel werden nur im Arbeitsspeicher gehalten. Stürzt die App ab oder schaltet sich der Computer aus, werden
übrig gebliebene temporäre Ordner beim nächsten Start der App gelöscht.

**Verkehr verbergen (Deckverkehr und Pakete fester Größe):**
- Jedes Paket, das Tor ins Netz gibt, ist ohnehin **gleich groß** (eine 514-Byte-Zelle). In Ghost wird auch das
  Audio mit konstanter Bitrate (CBR) kodiert, sodass jedes Sprachpaket gleich groß ist; variable Größen könnten
  verraten, wann jemand spricht (und sogar grob was).
- Jede Tor-Verbindung sendet mit **konstanter Rate**: Alle 20 ms geht genau dieselbe Zahl an Zellen hinaus, und gibt
  es wenig echte Daten, ist der Rest **Auffüllung** (Deckverkehr). Gemessen im echten Tor-Netz: Sowohl beim Sprechen
  als auch in der Stille wurden genau 50 Zellen (24.400 Byte) pro Sekunde gesendet. Sprechen, Stille und Tippen sind
  am Verkehr nicht zu unterscheiden.
- Die Rate steigt nur für große Aufgaben wie Bildschirmfreigabe oder Dateiübertragungen **in Stufen** (1, 2, 4 … 32
  Zellen) und bleibt dann mindestens 10 Sekunden dort. Ein Beobachter kann erkennen, dass „etwas Großes gesendet
  wird“, aber nicht was, und er sieht keine kurzen Ereignisse (eine Nachricht, ein Bild). Der Preis: mindestens
  ~200 kbit/s pro Person (~90 MB pro Stunde) für den ganzen Anruf.

**Grenzen (ehrlich gesagt):**
- **Raummitglieder müssen einander vertrauen.** Wer das Passwort kennt, hört den Anruf; er sieht deine IP-Adresse
  nicht, kann aber deine Stimme erkennen.
- **Deine Stimme, was du schreibst und der Bildschirm, den du teilst, können dich identifizieren.** Tor verbirgt nur
  deine Netzwerkadresse.
- **In Netzen, die Tor sperren** (in manchen Ländern, Schul- oder Firmennetzen), kann die Verbindung scheitern.
  Bridges werden noch nicht unterstützt.
- **Zeitpunkt und Dauer der Verbindung:** Verkehr mit konstanter Rate verbirgt das Gespräch, aber nicht, wann der
  Anruf beginnt und endet. Ein sehr mächtiger Beobachter, der deine Verbindung und die der Gegenseite gleichzeitig
  sieht, könnte versuchen, Start-/Endzeiten und den Beginn einer großen Aufgabe wie einer Bildschirmfreigabe
  abzugleichen.
- **Eine Datei außerhalb der App zu öffnen hinterlässt Spuren:** Öffnest du eine empfangene Datei oder ein Bild in
  Windows (Fotos, Explorer), kann Windows es in seiner Liste „Zuletzt verwendet“ und seinem eigenen Cache vermerken.
  Die Bildvorschau im Chat wird nur im Arbeitsspeicher gehalten.
- Ist der Computer selbst kompromittiert (Schadsoftware, Bildschirmaufnahme), kann kein Modus dich schützen.

### So funktioniert die Verschlüsselung (in beiden Modi)

- **Passwort → Raumschlüssel:** Argon2id (speicherintensiv), damit Milliarden Passwortversuche pro Sekunde auf
  Grafikkarten nicht möglich sind. Der Raumname dient als Salz, und auch der Modus fließt in den Schlüssel ein.
- **Der Raumschlüssel schützt nur den Handshake** (Ping/Pong/Verlassen) und die Treffpunkt-Ankündigungen.
- **Forward Secrecy:** Zu Beginn eines Anrufs erzeugt jede Person ein zufälliges X25519-Schlüsselpaar (wird nie auf
  die Festplatte geschrieben). Sprache, Chat, Dateien und Video werden mit dem zufälligen **Senderschlüssel** jeder
  Person verschlüsselt (ChaCha20-Poly1305). Der Senderschlüssel geht an jeden Gesprächspartner, verpackt in einem
  Schlüssel, der per HKDF aus dem gemeinsamen X25519-Geheimnis der beiden abgeleitet ist, und wird regelmäßig
  erneuert; alte Schlüssel werden aus dem Speicher gelöscht. Selbst wer den gesamten Verkehr aufzeichnet und nach dem
  Anruf das Passwort erfährt, **kann** die Aufnahmen **nicht entschlüsseln**. Inhaltspakete, die unter dem
  Raumschlüssel ankommen, werden abgelehnt.
- **Sicherheitscode:** ein 12-stelliger Code aus den temporären öffentlichen Schlüsseln beider Personen (z. B.
  `791 457 178 341`). Vergleicht ihn laut miteinander: Stimmt er überein, sitzt niemand, der das Passwort kennt, in
  der Mitte (Man-in-the-Middle). Weicht er ab, beendet den Anruf.
- Details: `src/keyring.rs`, `src/crypto.rs`.

## Raumanrufe (bis zu 8 Personen)

1. Alle **setzen Kopfhörer auf** und öffnen `GOS.exe`. Auf dem Startbildschirm gibst du einmal deinen Benutzernamen ein, dann wählst du den Modus. Der Reiter **Raum** ist standardmäßig offen.
2. Einer von euch füllt **Raumname** und **Raumpasswort** aus. Der 🎲-Knopf erzeugt mit dem sicheren Zufallsgenerator
   des Systems einen langen zufälligen Raumnamen (24 Buchstaben und Ziffern, z. B. `j321cSD2…`; ~124 Bit, Groß-/Kleinschreibung zählt beim Raumnamen nicht) und ein 32-stelliges Passwort (~190 Bit). Mit *Einladungstext kopieren* schickst du Raumnamen und Passwort über WhatsApp o. Ä.
3. Alle geben **denselben Raumnamen und dasselbe Passwort** ein und drücken **Raum beitreten**. Kein Austausch von
   Codes.
4. Die Raummitglieder erscheinen in der Liste: wer verbunden ist, ihre Latenz, wer spricht (grüner Ring). Die
   Lautstärke jeder Person lässt sich mit ihrem eigenen Regler einstellen; die Einstellung wird unter dem Namen dieser
   Person gemerkt.

Auf der Kommandozeile: `mokoko-cli.exe --oda valheim-crew --sifre "passwort" --ad Alice` (oder ohne Argumente
starten, dann fragt sie nach Raumname, Passwort und deinem Namen).

Ist der Raum voll (8/8), bekommt die Person, die beitreten will, die Warnung *„Der Raum ist voll“*. Wer denselben
Namen, aber ein anderes Passwort eingibt, landet in **einem anderen Raum** (das Passwort ist Teil des
Raumschlüssels). Die Raummitglieder sehen ihn nie.

### Wie funktioniert ein Raum?

- **Treffen:** Die Raummitglieder erfahren ihre Adressen über öffentliche MQTT-Server (broker.emqx.io,
  broker.hivemq.com, test.mosquitto.org; TCP 1883). Alle 5 Sekunden veröffentlicht jede Person ihre Adressen
  (Internet, lokales Netz) **mit dem Raumschlüssel verschlüsselt**. Auch der Themenname ist ein Hash aus Raumname und
  Passwort. Die Server sehen weder Raumnamen noch Passwort, noch wer wer ist, noch die Adressen; sie sehen nur kleine
  verschlüsselte Nachrichten hin und her gehen. **Audio läuft nie über diese Server.** Einer von drei
  funktionierenden Servern reicht.
- **Audio:** Jeder kodiert seine Stimme einmal und sendet sie direkt per UDP an alle im Raum (UDP-Hole-Punching, wie
  bei Einzelgesprächen). ~50–70 kbit/s pro Person bei sauberer Leitung, ~80–110 kbit/s bei Paketverlust; in einem
  vollen Raum mit 8 Personen beträgt der Upload ~0,5–0,8 Mbit/s. Jede Person hat ihren eigenen Jitter-Puffer und Decoder; die Stimmen werden gemischt und durch einen
  Limiter geführt.
- **Weiterleitung:** Können sich zwei Personen nicht direkt verbinden (z. B. beide hinter symmetrischem NAT), leitet
  ein anderes Mitglied, das mit beiden verbunden ist, ihre Pakete weiter. Die Liste zeigt *„über …“*. Weil die
  weiterleitende Person ein Raummitglied ist, kann sie das weitergeleitete Audio entschlüsseln (im Raum hört ohnehin
  jeder jeden); Außenstehende (Server, Router) nicht. Dasselbe geschieht, wenn der direkte Weg nur in eine Richtung
  funktioniert. Kommt eine Stimme trotzdem gestört an, geht eine zweite Kopie über ein anderes Mitglied, bis es
  wieder sauber ist (nicht in Ghost-Räumen).
- **Verlassen:** *Beenden* teilt allen „Ich bin weg“ mit und entfernt die Ankündigung. Stürzt die App ab, entfernen
  die anderen diese Person nach ~20 s aus der Liste.

## Teams (einander anrufen)

Ein Team ist eine feste Gruppe von bis zu 8 Personen, die einander ohne Austausch von Raumnamen und Passwörtern anrufen.

1. Öffne im Normal-Modus den Tab **Team**, gib bei *Name des neuen Teams* einen Namen ein und drücke **Gründen**.
2. Drücke **Einladungscode kopieren** und schicke den Code deinen Freunden. Sie fügen ihn einmal bei *Einladungscode* ein und
   drücken **Beitreten**; danach sind sie Mitglied. Du kannst in bis zu 5 Teams sein.
3. Deine Teams stehen in einer Liste; ein Klick auf ein Team zeigt die Mitglieder. Du siehst den Status aller: online, in einem anderen Gespräch, nicht stören, offline. Drücke **Anrufen** neben einer
   Person oder **Alle anrufen**. Du betrittst sofort das Teamgespräch und wartest dort.
4. Auf der anderen Seite erscheint unten rechts ein kleines Fenster und es klingelt, auch wenn GOS nur als Symbol im
   Infobereich läuft. Das Fenster nimmt einem Spiel nicht den Tastaturfokus. **Annehmen** führt ins Gespräch; nach
   **Ablehnen** siehst du *Beschäftigt*. Nach 30 Sekunden ohne Antwort hört es auf und die Person sieht einen verpassten Anruf.

Bei **Nicht stören** klingelt nichts; Anrufe erscheinen als verpasst. Der Klingelton richtet sich nach *Benachrichtigungstöne*.

**So funktioniert es:** Teamnachrichten laufen über dieselben öffentlichen MQTT-Server wie Räume. Der Einladungscode enthält
einen zufälligen 256-Bit-Schlüssel; daraus werden Topic-Name, Nachrichtenschlüssel und die Schlüssel des Teamgesprächs
abgeleitet. Jede Nachricht ist verschlüsselt und zusätzlich mit dem eigenen Ed25519-Schlüssel des Absenders signiert; auch ein
Mitglied kann also nicht im Namen eines anderen anrufen. Die Server können weder Teamname noch Mitglieder lesen noch wer wen
anruft, sehen aber deine IP-Adresse und wann du verbunden bist. Die Schlüssel liegen nur auf deinem Computer, in deiner
[Datendatei](#deine-daten). Ohne Team und ohne geteilte GOS-ID
(siehe [Direkte Anrufe](#direkte-anrufe-gos-id)) verbindet sich GOS außerhalb von Anrufen nicht mit diesen Servern.

**Ghost:** Im Ghost-Modus gibt es keine Teams. Mit der Wahl von Ghost wird die Verbindung zu den Teamservern getrennt; bis du zu
Normal zurückkehrst, erscheinst du offline und kannst nicht angerufen werden. Bist du in einem Team (oder hast du deine GOS-ID
geteilt und *Direkte Anrufe empfangen* ist an), verbindet sich GOS allerdings sofort beim Start, **bevor** du einen Modus wählst.
Wenn niemand sehen soll, dass du online bist, tritt auf diesem Computer keinem Team bei und schalte *Direkte Anrufe empfangen* aus.

## Direkte Anrufe (GOS-ID)

<p align="center"><img src="docs/img/de/zil.webp" width="340" alt="Das Klingelfenster"></p>

Wie eine Telefonnummer: Jeder hat eine **GOS-ID** aus 16 Zeichen, z. B. `3C36-42RJ-JTTK-6HEU`. Sie entsteht beim ersten Start
auf deinem Computer und liegt in deiner [Datendatei](#deine-daten); beim Exportieren und Importieren zieht sie mit um.

1. Öffne im Normal-Modus den Reiter **Direkt**. Oben steht deine ID; der Kopierknopf kopiert sie mit einer kurzen Anleitung.
   Gib sie nur Menschen, denen du vertraust: Wer sie kennt, kann dich anrufen.
2. Füge die ID der anderen Person bei *ID der Person, die du anrufen willst* ein und drücke **Anrufen**. Du bist sofort im
   Gespräch und siehst *Klingelt…*.
3. Bei ihr erscheint unten rechts das kleine Klingelfenster mit deinem Namen und Bild, auch wenn GOS nur als Symbol im
   Infobereich läuft. **Annehmen** verbindet euch; nach **Ablehnen** siehst du *Hat deinen Anruf abgelehnt*. Nach 30 Sekunden
   ohne Antwort, oder wenn du vorher auflegst, sieht sie einen **verpassten Anruf**: Der Reiter zeigt ein rotes Abzeichen.
4. **Nicht stören** (im selben Reiter): Anrufe klingeln nicht und werden als verpasst aufgelistet; der Anrufer sieht
   *„Nicht stören“ ist an*. Ist die Person schon in einem anderen Gespräch, sieht er *In einem anderen Anruf*. *Letzte Anrufe* listet die
   letzten 30 Anrufe mit einem **Anrufen**-Knopf.

**Kontakte und Nachrichten:** **+ Kontakt hinzufügen** in der Karte *Kontakte* speichert die ID einer Person unter einem
beliebigen Namen; das Klingelfenster und *Letzte Anrufe* zeigen dann diesen Namen. Jeder Kontakt hat einen Knopf
**Nachricht** und **Anrufen**; wer dir schreibt, ohne gespeichert zu sein, erscheint ebenfalls, mit *In Kontakten speichern*.
Eine Nachricht wird genauso verschlüsselt wie die Klingelnachricht und läuft über dieselben Server; dort wird nichts
gespeichert. Sie kommt an, wenn beide GOS offen sind: bis dahin wartet sie auf deinem Computer (*nicht zugestellt · wartet*)
und wird erst alle paar Sekunden, dann alle zwei Minuten erneut gesendet, auch nach einem Neustart von GOS. Ist sie
angekommen, siehst du *✓ zugestellt*. Nachrichten liegen im Chatverlauf, im selben Gespräch wie der Chat aus euren
Anrufen; ist der Verlauf für direkte Anrufe aus, bleiben sie nur, bis GOS geschlossen wird.

**Privatsphäre:** Anrufe nutzen dieselben öffentlichen MQTT-Server wie Räume und Teams. Jede ID hat ein eigenes Thema, das
per SHA-256 aus der ID abgeleitet wird; dort wartet dein öffentlicher Schlüssel (X25519) auf Anrufer. Die Klingelnachricht ist
mit einem Schlüssel verschlüsselt, den nur ihr beide berechnen könnt (X25519 + XChaCha20-Poly1305), und enthält deinen Namen,
dein Bild und einen zufälligen 256-Bit-Schlüssel für das Gespräch. Die Stimme fließt danach wie gewohnt verschlüsselt direkt
zwischen den beiden Computern. Die Server können Namen, Bilder und den Gesprächsschlüssel nicht lesen, sehen aber deine
IP-Adresse, wann du online bist und dass jemand in dein Thema geschrieben hat.

Bevor du deine ID teilst, kann dich niemand anrufen; deshalb verbindet sich GOS für direkte Anrufe erst mit diesen Servern,
wenn du die ID kopierst oder jemanden anrufst. Danach bleibt es im Normal-Modus verbunden, damit es klingeln kann. Wenn du das
nicht willst, schalte in *⚙ Einstellungen* **Direkte Anrufe empfangen** aus: Dann verbindet sich GOS nur, während du jemanden
anrufst, und niemand kann dich anrufen. Im Ghost-Modus gibt es keine direkten Anrufe.

**Ganz ohne Server:** Unter *Verbindung ohne Server (mit IP-Code)* unten im Reiter funktioniert der alte
[Verbindungscode](#einzelgespräche-per-verbindungscode-der-alte-weg) weiterhin.

## Deine Daten

Alles, was GOS über dich weiß (Benutzername, Bild, Einstellungen, Teams, Identität und Schlüssel), steht in einer einzigen
Datei namens **`GOS-data.gos`** in dem Ordner, aus dem die App läuft. Ist dieser Ordner nicht beschreibbar (z. B. Programme),
liegt sie in `%LOCALAPPDATA%\com.mokoko.app`; *⚙ Einstellungen* → *Deine Daten* zeigt den Ort. Daten aus 1.9.0 und früher werden
beim ersten Öffnen der neuen Version dorthin übernommen. KI-Stimmmodelle und das RVC-Paket sind groß und bleiben in jenem
LocalAppData-Ordner.

Die Datei ist mit einem zufälligen Schlüssel verschlüsselt, dieser wiederum mit deinem Windows-Konto (DPAPI): Die Datei einfach
auf einen anderen Computer zu kopieren, funktioniert nicht. Unter Linux liegt die Datei in `~/.local/share/com.mokoko.app`, und ihr
Schlüssel ist mit einer eigenen Schlüsseldatei verpackt, die nur dein Benutzer lesen kann (`~/.config/com.mokoko.app/hesap.anahtar`);
den Datenordner allein zu kopieren, funktioniert also ebenfalls nicht. Zum Umziehen dienen:

- **Exportieren:** legt deine Daten und auf Wunsch den Chatverlauf in eine Datei, verschlüsselt mit einem Passwort deiner Wahl
  (Argon2id, 256 MB + XChaCha20-Poly1305). Diese Datei **ist deine Identität**: Wer sie und das Passwort hat, kann sich in deinen
  Teams als du ausgeben. Vergisst du das Passwort, kann sie niemand öffnen.
- **Importieren:** fragt nach dem Passwort, ersetzt die Daten auf diesem Computer durch den Inhalt der Datei und startet neu. Ein
  falsches Passwort ändert nichts. Verwende dieselbe Identität nicht gleichzeitig auf zwei Computern.
- **Deine Existenz auslöschen:** Nach Eingabe eines Bestätigungsworts verlässt GOS deine Teams, überschreibt und löscht
  Datendatei, Schlüssel und Chatverlauf, entfernt den Autostart-Eintrag, temporäre Dateien und den Browser-Cache und beendet
  sich. Auf Wunsch verschwinden auch die hinzugefügten KI-Stimmen und aus Chats geladene Dateien. Übrig bleibt nur `GOS.exe`; nach einer Installation mit GOS-Setup.exe bietet GOS an, sich auch selbst zu deinstallieren.

Unwiderruflich wird das durch den vernichteten Schlüssel: Ohne ihn sind verschlüsselte Reste auf der Festplatte nicht lesbar. Die
Grenzen: GOS erreicht weder exportierte Sicherungen noch Kopien von Windows oder Cloud-Diensten (Dateiversionsverlauf,
Wiederherstellungspunkte, OneDrive), auch nicht Windows-eigene Aufzeichnungen darüber, dass die App lief, oder Nachrichten auf
den Computern deiner Freunde. Nie verschlüsselte Dateien, etwa in Downloads, werden überschrieben, aber eine SSD kann alte
Blöcke noch eine Weile behalten. Im Ghost-Modus wird kein Server kontaktiert, deine Teams führen dich also weiter als offline;
wechsle vorher zu Normal, wenn sie sehen sollen, dass du gegangen bist.

## Chat (Text, Bilder und Dateien)

Der Reiter **Chat** oben auf dem Anrufbildschirm. In einem Raum gehen Nachrichten an alle, in einem Einzelgespräch
an die andere Person.

- **Enter** sendet, **Umschalt+Enter** fügt eine neue Zeile ein. Unter deiner Nachricht steht „wird gesendet“ →
  „✓ zugestellt“.
- **Dateien/Bilder:** der 📎-Knopf, Dateien per **Drag & Drop** aufs Fenster ziehen oder ein Bild mit **Strg+V**
  einfügen. Bis zu 8 GB pro Datei.
- **Bilder** (bis 25 MB) werden automatisch geladen und erscheinen im Chat; Klick zum Öffnen. Bei anderen Dateien
  drückst du **Herunterladen**, damit niemand gezwungen ist, eine große Datei zu laden, die er nicht will.
- Downloads werden im Ordner `Downloads\Ghost of 50cr4735` gespeichert. Jede Datei wird mit SHA-256 geprüft; ein
  beschädigter Download wird nicht gespeichert.
- Sicherheit: Programmdateien (`.exe`, `.bat`, `.ps1`, `.msi`…) werden aus der App **nicht geöffnet**, sondern nur in
  ihrem Ordner gezeigt.
- Nachrichten werden auf keinem Server gespeichert. Wenn der Anruf endet, verschwinden sie auch vom Bildschirm, sofern du den
  Chatverlauf nicht eingeschaltet hast.

**Chatverlauf (optional):** *⚙ Einstellungen* → *Chatverlauf speichern* auf dem Startbildschirm; bei Neuinstallation an (eine frühere Wahl bleibt erhalten). Darunter wählst du, welche Gespräche gespeichert werden: *Raum*, *Team*, *Direkter Anruf*, *Verbindung per Code*.
Eingeschaltet werden Nachrichten und auf Wunsch Kopien von Dateien und Bildern (je bis 200 MB) verschlüsselt im Ordner
`GOS-history` neben der App aufbewahrt. Bist du wieder im selben Team oder Raum, stehen die früheren Nachrichten über den
neuen. Unter *Verlauf öffnen* kannst du alle Unterhaltungen lesen, Dateien erneut speichern, eine Unterhaltung, nur die
Dateien oder alles löschen; Nachrichten können auch nach 7, 30 oder 90 Tagen automatisch gelöscht werden. Ghost-Chats werden
nie gespeichert. Das entscheidet jeder für sich: Hat jemand im Anruf den Verlauf eingeschaltet, bleiben deine Nachrichten auf
**dessen** Computer, und die App weist nicht darauf hin.

**Wie funktioniert das?** Nachrichten reisen über denselben verschlüsselten UDP-Weg wie das Audio. Jede Nachricht
wird bestätigt; ohne Bestätigung wird sie alle 600 ms erneut gesendet (bis zu 30 s), und Duplikate werden
herausgefiltert. Bei Dateien **zieht der Empfänger**: Teile (1150 Byte) werden innerhalb eines Fensters angefordert,
verlorene Teile erneut angefordert. Das Fenster wächst und schrumpft wie bei TCP und bremst, sobald die Latenz zu
steigen beginnt (ähnlich LEDBAT), damit Gespräche auch beim Laden einer großen Datei nicht stocken. In einem Testnetz
mit 10 % Verlust kommt eine 3-MB-Datei in ~3 Sekunden an. Der Sender liest die Datei von der Festplatte und lädt sie
nicht in den Arbeitsspeicher.

## Bildschirmfreigabe (bis 4K 120 FPS)

Auf dem Anrufbildschirm **Bildschirmfreigabe → Bildschirm teilen**: Bildschirm, Auflösung und Bildrate (30/60/120 FPS)
wählen, optional **Computerton mitteilen** einschalten und **Freigabe starten** drücken. Die anderen sehen
*„… teilt den Bildschirm“* mit einem Knopf **Ansehen**. Ansehen öffnet den Stream **in einem eigenen Fenster**:
Doppelklick oder **F** für Vollbild, **M** schaltet den Stream-Ton stumm, und mit dem Regler stellst du seine
Lautstärke ein.

**Deine eigene Übertragung:** Während der Freigabe zeigt **Deine Übertragung ansehen** den kodierten Stream in einem
eigenen Fenster (ohne Netzwerk, zählt nicht als Zuschauer). Teilst du den ganzen Bildschirm, fehlt dieses Fenster im
Stream und in Bildschirmfotos; sonst entstünde ein endloses Bild im Bild.

Maximum pro Zuschauer:

| Auflösung | 30 FPS | 60 FPS | 120 FPS |
|---|---|---|---|
| 720p | 3 Mbit/s | 4,5 Mbit/s | 7 Mbit/s |
| 1080p | 6 Mbit/s | 9 Mbit/s | 14 Mbit/s |
| 2K (1440p) | 10 Mbit/s | 16 Mbit/s | 25 Mbit/s |
| 4K (2160p) | 18 Mbit/s | 28 Mbit/s | 45 Mbit/s |

- **Die Bildrate kann die Bildwiederholrate des Bildschirms nicht übersteigen** (120 FPS sind an einem 60-Hz-Bildschirm
  nicht wählbar). Nur Zuschauer mit einem Bildschirm ab 120 Hz sehen bei 120 FPS einen Unterschied. Kann die
  Grafikkarte keine 120 FPS kodieren, startet die Freigabe mit 60 FPS und die App sagt das. Nicht jede
  Zuschauer-Grafikkarte kann 4K mit 120 FPS dekodieren; ruckelt es, wähle 60 FPS.
- **Das Video kann nicht größer sein als die Auflösung des Bildschirms selbst.** Bei einem 1080p-Bildschirm sind
  1440p/4K nicht wählbar (die Liste zeigt das). Ein 4K-Stream braucht einen 4K-Bildschirm. Wird eine niedrigere
  Qualität gewählt, wird das Bild auf der Grafikkarte verkleinert.
- **Upload-Geschwindigkeit:** Da es keinen Server gibt, sendet der Streamer an jeden Zuschauer einzeln. Ein
  1080p60-Stream mit 3 Zuschauern braucht ~27 Mbit/s Upload; 4K60 mit 3 Zuschauern ~84 Mbit/s. Der Stream startet
  mit 8 Mbit/s und steigt, soweit das Netz es zulässt; kommt dein Internet nicht mit, sinkt die Qualität (Bitrate)
  automatisch und steigt wieder, wenn sich die Verbindung erholt.
- **Streamen schadet deiner Stimme nicht:** Die Bitrate reagiert nicht nur auf Verlust, sondern auch auf **Latenz**.
  Heimrouter puffern Hunderte Millisekunden, bevor sie bei voller Leitung Pakete verwerfen; die **Sprache**, die über
  dieselbe Leitung geht, wartet dann in dieser Schlange und stockt „wie bei hohem Ping“. Jetzt wird die Stream-Rate
  gesenkt, sobald sich auf dem Weg eine Schlange bildet, sodass die Leitung nie voll wird. (Test: 12-Mbit/s-Leitung +
  ein Router mit 1 s Puffer, 4K60-Stream: Die Sprach-Umlaufzeit blieb im Median bei ~20 ms.)
- **Spiel-Übertragungen frieren nicht ein:** Bei schnell bewegten Spielbildern kann der Encoder ein Vielfaches der
  gewünschten Bitrate erzeugen. Früher wurde die Sendewarteschlange beim Überlaufen geleert und ein Schlüsselbild
  angefordert; das Schlüsselbild ist das größte Bild, die Warteschlange lief erneut über, die Bitrate fiel aufs
  Minimum und die Übertragung blieb bei 0 FPS hängen. Jetzt wird bei voller Warteschlange kein neues Bild kodiert,
  sondern gewartet: Reicht die Leitung nicht, sinkt nur die Bildrate. (Test: Vollbild-Spielsimulation, 1080p120:
  vorher kamen beim Zuschauer 0 Bilder/s an, jetzt 60.)
- **Im Infobereich und beim Spielen:** Windows kann ausgeblendete oder Hintergrund-Apps ausbremsen. Die Audio-Threads
  laufen in der Audioklasse von Windows (MMCSS), die App ist von der Effizienzdrosselung ausgenommen, und die
  Übertragung hat hohe GPU-Priorität.
- **Video wird nicht über ein anderes Mitglied weitergeleitet.** Kann ein Zuschauer keine direkte Verbindung zum
  Streamer aufbauen (manche Router), kommt kein Video an und das Fenster sagt das; Sprache und Chat laufen über die
  Weiterleitung weiter. Früher lief Video über das Internet des weiterleitenden Mitglieds und ruinierte dessen Audio.
  Auch Dateiübertragungen sind pro Weiterleitung auf ~1,5 Mbit/s begrenzt. Video wird nur an Personen gesendet, die
  **Ansehen** gedrückt haben; sieht niemand zu, wird gar nichts kodiert (die Grafikkarte bleibt im Leerlauf).
- **Ein einzelnes Fenster:** Die Liste *Was teilen* zeigt unter den Bildschirmen auch deine offenen Fenster. Wählst du ein
  Fenster, sind Desktop, Benachrichtigungen und andere Fenster nicht sichtbar, und der Ton kommt nur von diesem Programm.
  Die Fenstergröße darf sich ändern; wird das Fenster geschlossen, endet die Freigabe. Ist es minimiert, friert das Bild
  ein. Beim Browser ist der Ton aller Tabs zu hören. Programme, die andere starten (z. B. der Explorer), werden ohne Ton
  geteilt.
- **Computer-Audio:** Alles, was auf dem Computer läuft (Spiele, Videos, Musik), kommt in den Stream, **außer den
  Stimmen aus dem Anruf** (der eigene Ton der App wird nicht aufgenommen, also kein Echo). Erfordert Windows 10 2004
  oder neuer. Die Zuschauer hören den Stream-Ton mit dem Anruf gemischt und können seine Lautstärke im Fenster getrennt
  einstellen.
- **Wenn der Task-Manager 0 % GPU zeigt:** Standardmäßig zeigt das GPU-Diagramm des Task-Managers die „3D“-Engine.
  Videokodierung und -dekodierung laufen auf eigenen Engines: Klicke auf den Diagrammtitel und wähle **Video Encode**
  oder **Video Decode** (auf Intel-Karten erscheint auch die Kodierung im Diagramm „Video Decode“). Die Dekodierung
  beim Zuschauer erscheint unter dem Prozess **Microsoft Edge WebView2**, nicht unter dieser App. Die obere Leiste des
  Zuschauerfensters zeigt, wo dekodiert wird („Grafikkarte“ oder „CPU“). Auf diesem Computer beim Kodieren von
  1080p120 gemessen: Video-Decode-Engine ~35 %, Videoverarbeitung ~16 %, 3D nur ~4 %.
- Während du zuschaust, schaltet sich der Bildschirm nicht von selbst ab (unter Linux muss der Desktop das anbieten, wie
  GNOME oder KDE Plasma).
- Die Latenz liegt in einem guten Netz bei etwa 100–200 ms. Bei Verlust werden fehlende Teile erneut angefordert;
  lassen sie sich nicht wiederherstellen, fordert der Zuschauer ein Schlüsselbild an und das Bild erholt sich nach
  einer kurzen Pause (beschädigte oder grüne Bilder werden nie gezeigt).

**Wie funktioniert das?** Windows Graphics Capture nimmt den Bildschirm (mit Mauszeiger) in den Grafikspeicher auf →
der Direct3D-11-Videoprozessor wandelt ihn in NV12 um und skaliert ihn → ein **Hardware-H.264-, -HEVC- oder -AV1**-Encoder
über Media Foundation (die Komprimierung wählt die übertragende Person neben Auflösung und Bildrate, Standard ist H.264,
und sie gilt bei jeder Auflösung; HEVC und AV1 bekommen für dasselbe Bild 25 % weniger Bitrate. Wer das gewählte Format
nicht dekodieren kann, sieht die Übertragung nicht und die übertragende Person erfährt es; kann die Grafikkarte es nicht
kodieren, startet die Übertragung nicht, und es wird nicht heimlich ein anderes Format genommen; geringe Latenz, keine B-Frames; spitzenbegrenztes VBR auf Intel, weil Quick Sync Bitratenänderungen im
CBR-Modus ignoriert) → jeder Frame wird in 1120-Byte-Teile zerlegt und in gleichmäßigen Abständen mit der 1,25-fachen
Bitrate gesendet (Pacing, Bursts von höchstens ~5 ms). Das Bild geht nie durch die CPU. Jeder Teil trägt seine
Sendezeit; alle 250 ms meldet der Zuschauer Verluste und wie viel zusätzliche Verzögerung er gegenüber dem Minimum
des Weges sieht (Warteschlangenverzögerung). Der Streamer stellt die Bitrate für den schlechtesten Zuschauer ein
(senken, wenn die Schlange 60 ms übersteigt, langsam anheben unter 35 ms ohne Verlust). Fehlende Teile werden per
NACK angefordert. Das Zuschauerfenster bekommt die Frames über gemeinsamen Speicher, dekodiert sie auf der Grafikkarte mit
dem **WebCodecs**-Decoder von WebView2 und zeigt sie in einem Videoelement; so erreichen sie den Bildschirm ohne die
3D-Engine der Karte. Anders als das Hauptfenster läuft es in einer eigenen WebView2-Umgebung mit aktivierter GPU. Computer-Audio
wird mit WASAPI *Process Loopback* aufgenommen (ohne den eigenen Prozessbaum der App), in Stereo mit Opus (128 kbit/s; 96 kbit/s in Ghost-Räumen) kodiert
und nur an Zuschauer gesendet.

Auf diesem Computer gemessen: Intel Iris Xe (Quick Sync) kodiert 1920×1080 mit 60 und 120 FPS (355/355 Frames bei
120 FPS zugestellt), ~0,6 s bis zum Start eines Streams; Quick Sync akzeptiert auch 2560×1440 und 3840×2160 mit
120 FPS.

## Einzelgespräche (per Verbindungscode, der alte Weg)

In der App: Reiter **Direkt** → *Verbindung ohne Server (mit IP-Code)*. Sie nutzt keinen Treffpunkt-Server, nur STUN.

1. Ihr beide **setzt Kopfhörer auf** und **doppelklickt** `GOS.exe`. (Die folgenden Schritte sind für die
   Kommandozeilenversion `mokoko-cli.exe` geschrieben; in der App machst du dasselbe mit Knöpfen: deinen Code
   kopieren, den Code deines Freundes und das Passwort eingeben, *Verbinden*.)
   (Sagt Windows „Unbekannte App“: *Weitere Informationen → Trotzdem ausführen*.)
2. Die App ermittelt deine Internetadresse und zeigt dir einen **Verbindungscode**. Die Kommandozeilenversion gibt ihn
   auf Türkisch aus:
   ```
     ┌────────────────────────────────────────────────┐
     │  SENİN BAĞLANTI KODUN:  188.132.140.189:30636  │
     └────────────────────────────────────────────────┘
     (Panoya kopyalandı — arkadaşına yapıştırıp gönder.)
   ```
   („Dein Verbindungscode“ … „In die Zwischenablage kopiert, füge ihn bei deinem Freund ein.“)
3. Schickt euch eure Codes (WhatsApp, SMS…). Dein Code ist schon in der Zwischenablage, einfach einfügen.
4. Füge den Code **deines Freundes** in die App ein und drücke Enter.
5. Gib ein **gemeinsames Passwort** ein. Ihr müsst beide dasselbe eingeben; das Audio wird damit Ende-zu-Ende
   verschlüsselt.
6. Innerhalb weniger Sekunden steht da `✅ Bağlantı kuruldu` (Verbunden). Ihr könnt reden.

Fragt die Windows-Firewall nach Erlaubnis, wähle **Zulassen**.

Während des Anrufs (Kommandozeile):
- **Enter**: Mikrofon stumm / an
- **+ und Enter**: Lautsprecher lauter (`+++` für drei Stufen), **- und Enter**: leiser
- **e + Enter**: nächster Stimmeffekt (oder ein Effektname + Enter, z. B. `robot`)
- **q + Enter**: beenden

**Wichtig:**
- Dein Code ändert sich nicht, solange die App offen ist. **Schließt und öffnest du die App, kann sich der Code
  ändern**; teile ihn dann neu.
- Die App wartet, bis beide Codes eingegeben sind. Es wird keine Verbindung aufgebaut, bevor jeder den Code des
  anderen eingegeben hat. Das ist normal.

### Wie funktioniert das?

Beim Start fragt die App öffentliche STUN-Server (Google, Cloudflare), welche Adresse:Port dein Router im Internet für
dich verwendet. Diese Server sagen dir nur deine Adresse; **Audio läuft nie über sie**. Sind die Codes eingegeben,
senden beide Apps gleichzeitig Pakete aneinander, sodass beide Router den Verkehr als „von innen begonnen“ ansehen und
durchlassen (**UDP-Hole-Punching**). Das Audio fließt direkt zwischen den beiden Computern.

Beim Start sagt dir die App auch, ob dein Netz geeignet ist:
- `✅ Uygun` (geeignet): Eine direkte Verbindung klappt sehr wahrscheinlich (die meisten Heimanschlüsse).
- `⚠ simetrik NAT` (symmetrisches NAT): Dein Router oder Anbieter vergibt für jedes Ziel einen anderen Port. Es kann
  trotzdem klappen, wenn das Netz deines Freundes geeignet ist. Haben es beide, ist keine direkte Verbindung möglich.

### Wenn keine Verbindung zustande kommt

| Situation | Lösung |
|---|---|
| Beide haben die Codes eingegeben, aber in 20–30 s verbindet sich nichts | Beide starten die App neu und teilen die **neuen** Codes |
| Einer von euch ist im Mobilfunknetz (Hotspot) | Mobilfunkanbieter nutzen meist symmetrisches NAT/CGNAT. Probiert WLAN zu Hause |
| Beim Start steht `⚠ simetrik NAT` | Leite am Router dieser Person einen UDP-Port weiter (unten) |

**Portweiterleitung (letzter Ausweg):** Leite in den Router-Einstellungen (meist `192.168.1.1`) den UDP-Port **5000**
an deinen Computer weiter. Dein Freund gibt die IP aus deinem Code mit `:5000` ein (z. B. `188.132.140.189:5000`).
Du gibst seinen Code wie gewohnt ein.

## Selbsttest

```powershell
.\target\release\mokoko-cli.exe --test --sifre test --kayip 15
```

Deine Stimme wird kodiert, verschlüsselt, durch den Netzwerkstapel geschickt und dir wieder vorgespielt.
`--kayip 15` verwirft absichtlich 15 % der Pakete.

## Kommandozeilennutzung (optional)

Die Meldungen und Optionsnamen der Kommandozeilenversion sind auf Türkisch. Code und Passwort kannst du direkt
übergeben:

```powershell
mokoko-cli.exe --hedef 85.102.33.4:51234 --sifre "gemeinsames-passwort"
```

### Alle Optionen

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

## Architektur

```
Mikro ─► Ringpuffer ─► auf 48 kHz umtasten ─► Echounterdrückung ─► DeepFilterNet3 ─► AGC ─► Stimmeffekt ─► Opus kodieren ─► [verschlüsseln] ─► UDP an alle im Raum ──┐
                                                                                                                                                  │
Lautsprecher ◄─ Ringpuffer ◄─ auf Geräterate umtasten ◄─ mischen ◄─ pro Person: Opus dekodieren / PLC ◄─ Jitter ◄─ [entschlüsseln] ◄─────────────┘
```

Pakete (innerhalb der Verschlüsselung) sehen so aus: `[Typ:1][Absender-ID:8][…]`. Typen: 1 Audio, 2 Ping (trägt den
Namen und die Personen, die direkt erreichbar sind), 3 Pong, 4 Weiterleitung, 5 weitergeleitet, 6 verlassen; Chat:
7 Nachricht, 8 Nachrichtenbestätigung, 9 Dateiteil-Anforderung, 10 Dateiteil, 11 Datei nicht mehr verfügbar;
Bildschirmfreigabe: 21 Stream-Computer-Audio, 22 Stream-Info, 23 schaut zu/schaut nicht mehr zu, 24 Videoteil (mit
Sendezeit), 25 Anforderung fehlender Teile (NACK), 26 Verlust- und Warteschlangenbericht / Schlüsselbild-Anforderung,
27 „schick mir die redundante Audiokopie“ ja/nein; 28 Benutzerbilder.
(16–20 waren das frühere Stream-Format; sie werden nicht mehr genutzt, und Streams können nicht mit alten Versionen
geteilt werden.) Alte Versionen ignorieren Typen, die sie nicht kennen.

- `src/engine.rs`: Audio-Engine (Teilnehmertabelle, Mesh-Senden, Weiterleitung, Jitter-Puffer und Decoder pro Person, Mischen, Statistik). Wird von CLI und App genutzt
- `src/portre.rs`: Bilder der Personen im Anruf (Ankündigung, Anforderung der Teile, Prüfung)
- `src/room.rs`: Räume: Schlüsselableitung, Treffen, Prüfung „Raum voll“, Adressankündigungen
- `src/signal.rs`: ein kleiner, selbst geschriebener MQTT-3.1.1-Client (Treffen; verbindet sich gleichzeitig mit drei Servern)
- `src/saat.rs`: die Uhr fürs Warten; sie läuft weiter, während das Gerät schläft
- `src/ekip.rs`: Teams: Einladungscodes, signierte Mitgliederliste und Online-Status, Anrufen
- `src/hat.rs`: direkte Anrufe: GOS-IDs, verschlüsselte Klingelnachrichten, Anrufliste
- `src/kasa.rs`: die verschlüsselte Datendatei, Export und Import, überschreibendes Löschen
- `src/gecmis.rs`: verschlüsselter Chatverlauf auf der Festplatte
- `src/chat.rs`: Chat: zuverlässige Nachrichten (Bestätigungen/Wiederholungen), empfängergesteuerte Dateiübertragung, SHA-256-Prüfung
- `src/tor.rs`: Ghost-Modus: Tor-(Arti-)Onion-Dienst und -Client, lokale UDP-Brücke, Auffüllen mit konstanter Rate
- `src/video/`: Bildschirmfreigabe: `transport.rs` (Zerlegen, gleichmäßiges Senden, NACK, Bitratensteuerung, Zustellung in
  Reihenfolge), `gpu.rs` (Bildschirme, Direct3D 11, NV12-Umwandlung), `capture.rs` (Windows Graphics Capture),
  `encoder.rs` (Media-Foundation-Hardware-H.264/HEVC/AV1), `pipeline.rs` (Aufnahme → Umwandlung → Kodierung → Senden),
  `loopback.rs` (Computer-Audio), `anlik.rs` (Bildschirmfotos), `kayit.rs` (Bildschirmaufnahme als MP4), `pencere.rs` (teilbare Fenster), `mod.rs` (`VideoHub`: wer streamt, wer schaut zu)
- `src/main.rs`: die Kommandozeilenversion
- `gui/`: die Tauri-App (`src/lib.rs` Befehle, `src/guncelle.rs` Aktualisierung, `src/sponsor.rs` signierte Sponsorenliste, `src/ekip.rs` Anruffenster, `src/veri.rs` die Datendatei des Nutzers, `src/gecmis.rs` Aufzeichnen des Chatverlaufs, `src/otobaslat.rs` Start mit Windows, `src/yayin.rs` Befehle der
  Bildschirmfreigabe, `src/anlik.rs` Tastenkürzel für Bildschirmfotos und Aufnahmen, `ui/` HTML/CSS/JS; `ui/izle.*` das Zuschauerfenster, `ui/i18n.js` Übersetzungen)
- `gui/android/`: das Android-Projekt: Kotlin-Seite (`Kopru.kt` Brücke zu Rust, Hintergrunddienst, Benachrichtigungen, Anrufbildschirm, Audioausgabe, Bildschirmaufnahme, Zuschaueransicht `Goruntu.kt`, der Puls `Nabiz.kt`, der das Handy beim Warten schlafen lässt), das Gegenstück ist `gui/src/android.rs` (für die Zuschaueransicht `gui/src/sahne_android.rs`); `derle.sh` baut das APK
- `src/audio.rs`: Mikrofon/Lautsprecher (cpal, WASAPI), Mono-Mikrofon, Stereo-Ausgabe
- `src/codec.rs`: Einstellungen des Opus-Encoders/-Decoders
- `src/jitter.rs`: adaptiver Jitter-Puffer, Wiederherstellung aus der Redundanz
- `src/esnek.rs`: Kürzen/Dehnen der Sprache ohne Änderung der Tonhöhe, um die Verzögerung anzupassen
- `src/plc.rs`: Verschleierung von Paketverlusten (Tonhöhenwiederholung + weiche Übergänge)
- `src/agc.rs`: automatische Verstärkungsregelung und weicher Limiter
- `src/cue.rs`: App-Töne (im Code erzeugte Benachrichtigungstöne, in die Lautsprecherausgabe des Anrufs gemischt)
- `src/fon.rs`: Lautsprecherausgabe der Hintergrundmusik (`gui/src/muzik.rs` dekodiert und mischt sie)
- `src/voice/`: Stimmverzerrer: `psola.rs` (impulsausgerichtetes TD-PSOLA mit Zieltonhöhe), `pitch.rs` (Tonhöhendetektor),
  `vocoder.rs` (LPC-Vocoder: Roboter, 8-Bit, Flüstern), `fx.rs` (Filter, FDN-Hall, Walkie-Talkie-Squelch…), `mod.rs` (Effektrezepte)
- `src/yanki.rs`: Echounterdrückung: Taktabgleich zwischen Mikrofon und Lautsprecher, partitionierter
  Block-Kalman-Filter im Frequenzbereich, Restechounterdrücker
- `src/dfn.rs`, `src/denoise.rs`: DeepFilterNet3-Rauschunterdrückung (ihre Lizenzen liegen im Ordner `lisanslar/`).
  Das Netz läuft mit unserem eigenen Code und 8-Bit-Gewichten: gleiche Sprachqualität wie das Original (innerhalb von
  0,2 dB) bei etwa einem Viertel der Prozessorzeit. Es schläft, solange nichts lauter als das Raumrauschen ist.
  `src/dfn3ll.bin` erzeugt `araclar/gurultu_modeli.py` aus dem veröffentlichten Modell
- `paketle.ps1`: baut und bereitet den zu verschickenden Ordner vor
- `src/resample.rs`: Abtastratenwandler mit gefenstertem Sinc (Verzerrung unter −70 dB)
- `src/crypto.rs`: Passwort → Schlüssel, Raumname + Passwort → Audio-/Treffpunktschlüssel und Thema, ChaCha20-Poly1305
- `src/keyring.rs`: anrufbezogene Schlüssel (X25519 + HKDF, Senderschlüssel, Erneuerung), Sicherheitscode
- `src/stun.rs`: Ermittlung der öffentlichen Adresse (STUN) und Erkennung des NAT-Typs

Die Audio-Callbacks nutzen lockfreie Ringpuffer, sodass das Audio nicht stockt, selbst wenn Netz oder Kodierung
langsamer werden.

## Bekannte Einschränkungen

- Die Echounterdrückung entfernt nur, was die App selbst abspielt, nicht den Ton anderer Programme (Spiele, Musik). Bei
  sehr lauten Lautsprechern kann etwas Echo bleiben, wenn beide gleichzeitig sprechen. Am saubersten klingen Kopfhörer.
- Ohne Passwort werden Pakete nicht verschlüsselt. Nutze über das Internet immer `--sifre`. Das Passwort wird mit
  Argon2id abgeleitet (64 MB Speicher pro Versuch, 256 MB in Ghost), wähle trotzdem keine kurzen oder erratbaren
  Passwörter: Wer das Passwort kennt, kann dem Raum beitreten.
- Ein Raum fasst höchstens 8 Personen. Weil jeder an jeden einzeln sendet (Mesh), wächst der Upload mit der Zahl der
  Personen (bis ~0,8 Mbit/s bei 8 Personen, für Heiminternet kein Problem).
- Bei der Bildschirmfreigabe sendet auch der Streamer an jeden Zuschauer einzeln: Mehrere Zuschauer in hoher Qualität
  brauchen einen schnellen Upload (siehe Tabelle oben). Bildschirmfreigabe funktioniert nur unter Windows und mit
  Grafikkarten mit Hardware-H.264-Encoder (Intel/NVIDIA/AMD-Karten etwa der letzten 10 Jahre). HEVC-Komprimierung
  braucht einen Hardware-HEVC-Encoder und bei den Zuschauern HEVC-Dekodierung (fehlt sie in Windows, die kostenlosen
  „HEVC-Videoerweiterungen“ aus dem Microsoft Store). AV1-Komprimierung braucht eine neuere Karte, die AV1 kodiert
  (NVIDIA RTX 40, AMD RX 7000, Intel Arc oder Core Ultra); kann die Grafikkarte eines Zuschauers AV1 nicht dekodieren,
  übernimmt das der Prozessor. Geteilt wird der ganze
  Bildschirm, nicht ein einzelnes Fenster.
- Das Treffen in einem Raum braucht ausgehendes TCP 1883 (MQTT). Manche Firmen-/Schulnetze sperren es; dann
  funktioniert die *Verbindung ohne Server (mit IP-Code)*. Die Treffpunkt-Server sind kostenlose öffentliche Dienste; werden sie
  abgeschaltet, ist nur der Raummodus betroffen.
- Auch Teams brauchen TCP 1883. Du kannst nur angerufen werden, solange GOS läuft (das Symbol im Infobereich genügt). Jeder
  mit dem Einladungscode kann dem Team beitreten, und Mitglieder lassen sich noch nicht entfernen: Gerät ein Code in falsche
  Hände, gründe ein neues Team. Verliert ein Computer Strom oder Verbindung, erscheint er noch bis zu 2,5 Minuten online (ein Handy, das im Hintergrund wartet: bis zu 9 Minuten).
  Spiele im exklusiven Vollbild können das Anruffenster verdecken; den Klingelton hörst du trotzdem.
- **Die eingebaute PLC und FEC von `unsafe-libopus`** (eine automatische C-nach-Rust-Übersetzung von libopus) **sind
  fehlerhaft**: Bei einem verlorenen Frame trieben sie das Signal auf Vollaussteuerung und verursachten Knacken im
  Lautsprecher (gemessen). Daher sind beide abgeschaltet; stattdessen werden Paketredundanz auf Anwendungsebene und
  unsere eigene Verschleierung in `src/plc.rs` genutzt.

## Statuszeile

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
- **mikrofonun … dB** (dein Mikrofon): der Rohpegel deines Mikrofons beim Sprechen. Liegt er unter -45 dB, erhöhe den
  Mikrofonpegel in Windows unter *Einstellungen → System → Sound → Eingabe*. AGC kann höchstens +30 dB hinzufügen.
- **otomatik kazanç** (automatische Verstärkung): die Anhebung, die AGC gerade anwendet

### Wenn die Lautstärke zu gering ist

- **Klingt die Gegenseite leise:** AGC läuft in der App der anderen Person. Dein Freund braucht also **ebenfalls eine
  aktuelle `mokoko-cli.exe` oder `GOS.exe`**. Für eine sofortige Anhebung drücke auf deiner Seite `+` und
  Enter.
- Liegt der Mikrofonpegel in der Statuszeile deines Freundes unter -45 dB, sollte er seinen Mikrofonpegel in Windows
  erhöhen.

## Sponsoren: Die den Geist befreien

GOS hat keine Werbung, keine Kosten und keine Konten. Diese Sponsoren helfen, dass es so bleibt:

<!--SPONSORLAR-->
<table align="center"><tr>
<td align="center" width="33%"><a href="https://www.instagram.com/gul.hali/"><img src="sponsorlar/readme/altin-43bfbc1a6d.png" width="120" alt="Gül Halı Perde"></a><br><b>Gül Halı Perde</b><br><sub>GOLD-SPONSOR</sub></td>
<td align="center" width="33%"><a href="https://steamcommunity.com/profiles/76561198594984961"><img src="sponsorlar/readme/gumus-6d75b771c4.png" width="100" alt="Loop Guy"></a><br><b>Loop Guy</b><br><sub>SILBER-SPONSOR</sub></td>
<td align="center" width="33%"><a href="https://github.com/50cr4735"><img src="sponsorlar/readme/bronz-e15757278e.png" width="84" alt="50cr4735"></a><br><b>50cr4735</b><br><sub>BRONZE-SPONSOR</sub></td>
</tr></table>
<!--/SPONSORLAR-->

Alle Sponsoren stehen in [SPONSORS.md](SPONSORS.md). In der App drückst du oben auf dem Startbildschirm auf
**Die den Geist befreien**. Du willst GOS unterstützen? [Eröffne ein Issue](https://github.com/50cr4735/ghost-of-50cr4735/issues/new?title=Sponsorship).

Die App lädt die Sponsorenliste aus dem Ordner `sponsorlar/` dieses Repositorys, wenn du das Pergament öffnest (höchstens
alle 6 Stunden, nie im Ghost-Modus); so können Sponsoren ohne neue Version wechseln. Die Liste ist mit demselben Schlüssel
signiert wie Updates, und die App zeigt nichts Unsigniertes; beim Abrufen sieht GitHub deine IP-Adresse.
**Für den Maintainer:** `sponsorlar\liste.txt` bearbeiten, Bilder in `sponsorlar\kaynak\` legen und `.\sponsor.ps1`
ausführen. Das Skript verkleinert die Bilder, signiert die Liste, aktualisiert diese Tabelle und `SPONSORS.md` und pusht
nach einer Rückfrage.

## Lizenz

Dieses Projekt steht unter der **MIT-Lizenz** (siehe Datei `LICENSE`): Du darfst den Code nutzen, ändern und
weitergeben, auch kommerziell, solange der Urheberrechtshinweis und der Lizenztext erhalten bleiben. Die Software wird
„wie besehen“ ohne jede Gewährleistung bereitgestellt.

Komponenten Dritter haben ihre eigenen Lizenzen; die Lizenzen der eingebetteten DeepFilterNet3-Rauschunterdrückung
liegen im Ordner `lisanslar/`. Die KI-Stimmen-Engine ist eine eigene Umsetzung der Netze aus dem MIT-lizenzierten
Trainer von Project Beatrice (`lisanslar/Beatrice-Trainer-LICENSE-MIT.txt`). Das RVC-Netz ist eine Neufassung des Netzes aus dem MIT-lizenzierten RVC-Projekt; die
optionale RVC-Unterstützung enthält ONNX Runtime und ContentVec (MIT), RMVPE (Apache-2.0) sowie Microsoft DirectML, unter Linux stattdessen das WebGPU-Plugin von ONNX Runtime (MIT) (Lizenzen in `lisanslar/` und im Download).
