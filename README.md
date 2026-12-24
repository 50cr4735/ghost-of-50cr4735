# Ghost of 50cr4735: peer-to-peer voice calls in Rust

**English** | [Türkçe](README.tr.md) | [Deutsch](README.de.md) | [Русский](README.ru.md) | [中文](README.zh.md)

<div align="center">

<img src="docs/img/banner-en.webp" alt="GOS: your data stays with you. No ads, no fees, no accounts." width="100%">

### [⬇ Download GOS.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe)
Windows 10/11 ([setup](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe)) · Linux ([AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage)) · [Android](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk) · free and open source (MIT)

<table><tr>
<td valign="top" width="33%"><h3 align="center">YOUR DATA STAYS WITH YOU</h3><p align="center">No accounts and no servers of our own. Voice, chat and files go straight from computer to computer, end-to-end encrypted.</p></td>
<td valign="top" width="33%"><h3 align="center">NO ADS · NO FEES</h3><p align="center">No ads, no subscription, no tracking. GOS is open source and kept alive by its sponsors.</p></td>
<td valign="top" width="33%"><h3 align="center">GHOST MODE</h3><p align="center">When privacy matters most, everything goes through Tor: nobody sees your IP address, not even the people you talk to.</p></td>
</tr></table>

<table><tr>
<td align="center" width="25%"><img src="docs/img/en/oda.webp" width="190" alt="Rooms"><br><b>Rooms</b><br><sub>up to 8 people</sub></td>
<td align="center" width="25%"><img src="docs/img/en/dogrudan.webp" width="190" alt="Direct calls"><br><b>Direct calls</b><br><sub>with a GOS ID</sub></td>
<td align="center" width="25%"><img src="docs/img/en/mod.webp" width="190" alt="Normal or Ghost"><br><b>Normal or Ghost</b><br><sub>Ghost goes through Tor</sub></td>
<td align="center" width="25%"><img src="docs/img/en/parsomen.webp" width="190" alt="Sponsors"><br><b>Sponsors</b><br><sub>instead of ads</sub></td>
</tr></table>

</div>

## Download

**[⬇ Download GOS.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe)** (Windows 10/11, 64-bit) ·
[all versions](https://github.com/50cr4735/ghost-of-50cr4735/releases)

No installation, no building: download the exe, double-click it, done. It's a single file; everything it needs is
inside, and WebView2 already comes with Windows 10/11. Put it in a folder of your own (for example
`Documents\GOS`) rather than Program Files, so the built-in updater can replace it.

**Prefer a normal installation?** [GOS-Setup.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe) installs the same app for your Windows account (into
`%LOCALAPPDATA%\Programs\GOS`, no administrator rights needed), with a Start menu entry, an optional desktop shortcut and an entry
under *Installed apps* to uninstall it. It offers to copy the data of a portable GOS it finds (next to the setup file, or the copy that
starts with Windows), and installs WebView2 if it's missing. Both versions update themselves in the same way. Uninstalling keeps your data unless you say otherwise.

- **"Windows protected your PC" (SmartScreen):** the exe isn't signed with a paid certificate, so Windows may warn
  the first time. Click **More info → Run anyway**.
- **Firewall:** if Windows asks, choose **Allow**; calls can't connect otherwise.
- **Updates:** the app tells you at startup when a new version is out; press *Update* if you want it.
- Every release is built from this repository's source code by GitHub Actions (see `.github/workflows/release.yml`),
  and the release notes list the SHA-256 checksum of every file.

**Linux (64-bit):** download **[GOS-x86_64.AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage)**, make it executable (`chmod +x GOS-x86_64.AppImage`, or
*Properties → Allow executing as a program*) and run it. It updates itself like the Windows version. On Ubuntu, Debian or
Linux Mint you can install the `.deb` from the [release page](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest) instead (`sudo apt install ./GOS_<version>_amd64.deb`);
that one is updated by installing the new `.deb`. Everything in the Windows version works; see
[Screen sharing on Linux](#screen-sharing-on-linux) for the few differences. The tray icon needs
AppIndicator support (on GNOME, the "AppIndicator and KStatusNotifierItem Support" extension).

**Android 9 or newer (64-bit ARM):** open this page on the phone, download **[GOS.apk](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk)** and tap it. Android asks once whether your
browser may install apps, and Play Protect may warn because the app isn't from the Play Store. Rooms, teams, direct calls, chat, files, Ghost mode, voice effects and
Beatrice 2 voices work, and you can watch the screens that computers share. Calls go on while the screen is off, and you can answer without unlocking the phone. Differences:

- The phone can share its own screen in a call, with the sound playing on it (Android 10 or newer; some music and movie apps don't allow their sound to be captured). Android asks for permission each time.
- *Record the screen* is under the share button. For a screenshot, open the notification panel during a call and tap *Screenshot* in the call notification. GOS then asks whether to send it to the chat; what you send is also kept in `Download/Ghost of 50cr4735/Kayıtlar` (not in Ghost mode).
- There are no RVC voices on the phone.
- To be reachable, GOS stays connected in the background; Android shows a silent notification for that (*⚙ Settings* → *Stay connected in the background*). Allow notifications too: without them you only see calls while GOS is on the screen. After the
  phone restarts, GOS connects by itself once you unlock it (*Start when the phone starts*); some phones also ask you to allow *Autostart* for GOS in Android's settings. On Honor and Huawei phones that is the *App launch* setting; GOS asks once and takes you there. The first time you enter, GOS asks you to lift Android's battery restriction. Allow it: calls then arrive on time, and GOS uses less battery because the phone can sleep while it waits. (You can also do this later with *Remove battery restriction* in the settings.)
- Received files are in `Download/Ghost of 50cr4735`. Updates are checked against the developer's signature like on the computer, then Android asks you to confirm the installation.
- Uninstalling deletes your data, so export it first (*⚙ Settings* → *Export*).

## What is it?

*Stream • Voice • Ghost Mode.* (Formerly known as Mokoko.)

A serverless calling app that connects computers directly over UDP. It has **rooms of up to 8 people**, **teams**
that ring each other and **direct calls** to a person's GOS ID, like a phone number. During a call you can **chat** (images and files included) and
**share your screen at up to 4K 120 FPS**. There are two modes: **Normal** for performance and quality, and
**Ghost** for maximum privacy, where everything goes through the Tor network (see below).
The app is kept simple, but the parts that decide call quality are all there:

| Feature | What it does |
|---|---|
| **Opus** (48 kHz, fullband, 20 ms, VBR, complexity 10) | Far better than phone quality at low bandwidth (~40 kbps voice, ~80 kbps with redundancy while there is loss) |
| **DeepFilterNet3 noise suppression** (CPU, 10 ms latency) | Removes background noise such as fans, traffic, hum, and keyboard and mouse clicks, without touching speech |
| **Echo cancellation** | You can talk over speakers: what they play is learned and removed from your microphone, so others don't hear themselves. With headphones the sound passes through untouched. Adds 2.7 ms |
| **Automatic gain control (AGC) + limiter** | Raises quiet microphones to a standard level (~-18 dBFS). It adapts only while you speak, doesn't pump up noise, and never clips |
| **Settings during the call** | Microphone, speakers, sound quality, noise suppression and automatic gain can be changed during the call; only the device that changed is reopened, the call keeps going |
| **Adaptive jitter buffer** | Reorders late or out-of-order packets. The delay follows the network to the millisecond: it grows just as much as packets are late, and extra delay is removed by speeding speech up imperceptibly (pitch unchanged) instead of dropping audio |
| **Packet redundancy** | While there is packet loss, each packet also carries a copy of the previous frame, so single losses are recovered at **full quality**. After 30 s without loss the copy is no longer sent, which saves upload. Ghost rooms always send it, so packet sizes reveal nothing |
| **Custom PLC** (pitch repetition) | During consecutive losses, the last pitch period is repeated and gently faded out, then crossfaded back into real audio. No clicks or pops |
| **Clock drift correction** | Latency doesn't build up over time when two sound cards run at slightly different clock rates |
| **Voice changer** (14 effects) | Woman, robot, cyborg, demon, walkie-talkie, cave… Switch instantly during a call; the other side hears the changed voice |
| **Rooms (up to 8 people)** | Everyone who enters the same room name and password ends up in the same call. Everyone hears everyone directly; if two people can't connect directly, their audio is relayed automatically through another member |
| **Direct calls** | Everyone has a **GOS ID** (`XXXX-XXXX-XXXX-XXXX`). Type someone's ID and call them like a phone: it rings on their side, they answer or decline. With *Do not disturb* it doesn't ring and shows up as a missed call. Save people in your **contacts** under any name, then call or **message** them with one click |
| **Teams** | Join once with an invite code, then see who is online and **ring each other** like on Discord. It rings even while the app is just an icon in the notification area |
| **Chat** | Text messages, images (previewed in the chat) and files up to 8 GB, sent person to person, end-to-end encrypted and verified with SHA-256 |
| **Screen sharing** (720p30 to 4K60) | GPU capture + hardware encoding in the compression you choose: H.264 (default), HEVC or AV1 (Intel Quick Sync / NVIDIA NVENC / AMD AMF), hardware decoding for viewers. Can include computer audio |
| **Screenshots and screen recording** | During a call, F12 takes a screenshot and F10 starts and stops a screen recording (H.264 MP4 up to 1080p60 with computer audio; call voices aren't recorded). A small window in the bottom right shares it to the chat (it's kept in a `Kayıtlar` folder next to `GOS.exe`, or in Pictures or Videos\Ghost of 50cr4735 if that folder isn't writable; in Ghost mode it's deleted after the call) or deletes it; if you don't choose, it's deleted. Works in the background and in games; the keys can be changed in the settings |
| **ChaCha20-Poly1305 + forward secrecy** | The password is turned into a key with Argon2id. Voice, chat, files and video are encrypted with per-call keys that are renewed regularly. A safety code shows whether anyone is in the middle |
| **Your data in one file** | Name, settings, teams and keys are kept in a single encrypted file next to the app. Export it with a password, import it on another computer, or destroy everything at once |
| **Chat history** | On by default in new installs. Messages and files are kept encrypted on your computer only; you choose which calls are saved (rooms, teams, direct calls, code connections). Never in Ghost mode |
| **5 languages** | The interface is available in Turkish, English, German, Russian and Chinese (chosen on the start screen). Defaults to the Windows language |
| **Ping/RTT and loss statistics** | Connection status every 5 seconds |
| **Pure Rust** | No CMake or C compiler needed (`unsafe-libopus` is used for Opus) |

On a lossless network, mouth-to-ear latency is about **60–100 ms**.

## Building

```powershell
cargo build --release
```

Output: `target\release\mokoko-cli.exe`, the command-line version. It's a single file (~3 MB) and **needs no
installation**. The C runtime is linked in, so the other person doesn't need Visual C++ or anything else installed.
Send this file to your friend.

### Graphical interface (Tauri)

```powershell
cargo build --release -p mokoko-gui
```

Output: `target\release\GOS.exe` (the command-line `mokoko-cli.exe` stays separate). It's a dark-themed
window app with the connection code, a copy button, level meters, mute, a volume slider and connection statistics.
The interface files are embedded in the exe, so it can be sent as a single file. It uses WebView2, which comes
with Windows 10/11 (Chromium isn't bundled, which keeps it small and light). Node.js isn't needed.

### Android

```bash
ANDROID_HOME=… JAVA_HOME=… bash gui/android/derle.sh
```

Output: `gui/android/app/build/outputs/apk/release/app-release.apk`. It needs the Android SDK (platform 36, build tools 35, the NDK version named in `gui/android/ortam.sh`), Java 17 and
`rustup target add aarch64-linux-android`; on Windows run it in Git Bash. Without a key (`GOS_ANAHTAR_DOSYA`, `GOS_ANAHTAR_PAROLA`) the APK is signed with the local debug key: it installs, but can't
update a published GOS, because Android only accepts updates signed with the same key.

### How the app behaves

**Start screen:** every launch opens with a short intro animation (the stone bust turning into the ghost,
ending on the "GHOST OF 50cr4735" title), your username, language selection with flags, an update check and a link
to this GitHub page. The name and language are asked only here. The **Those who set the ghost free** button at the top unrolls a parchment with GOS's sponsors (see [Sponsors](#sponsors-those-who-set-the-ghost-free)).

**Your picture:** click the circle next to your name and choose a picture. It replaces the app's logo to the left of
*GHOST OF …* at the top, and the people in your call see you with it. On your computer the picture is cropped to a
square, scaled down to 256×256 and re-encoded (so hidden details such as a photo's location aren't sent), then sent
encrypted only to the people in the call. People on older versions see your initials instead.

**Mode selection:** after *Continue* the screen splits in two: dark green **Normal** on the left, dark red **Ghost**
on the right. The colors and scenery of the side you choose become the app's theme. Outside a call, **← Back** at the
top returns here, and the back button here returns to the start screen. Click the mode's logo at the top to see
how that mode works.

**Sounds:** on the start and mode selection screens the intro's music plays first, then blends into a calm 96-second piece. Once you choose a mode, its own background
music takes over (peaceful in Normal, dark and mysterious in Ghost) and loops seamlessly until you enter a room or a
call; it returns when the call ends and pauses while the window is hidden. All three pieces were generated in code for this
project (`araclar/fon_muzigi.py`). Short sounds mark joining and leaving, new messages, muting and
unmuting, and switching modes (Ghost's is a deeper, darker version of Normal's). They're generated in code, play through the selected
headphones during a call and are heard even when the window is in the tray. The message sound is skipped while the
chat is in front of you. The 🔊 button at the top mutes the music; **⚙ Settings** at the top left of the
start screen has switches for both.

**Updates:** when the app opens it asks GitHub for the latest release; if there's a newer one, a notice appears at the
top. Installing is up to you: *Later* hides it until the next launch. *Update* downloads the new exe (HTTPS, only from this repository's releases; size and file type are
checked, and it isn't installed without the developer's valid **Ed25519 signature**), puts it in place of the running exe and restarts the app. If you enter a call while it's downloading, the restart waits until the call ends.

The startup check goes to GitHub directly (not through Tor), so GitHub can see your IP address and that you opened the
app. If you don't want that, turn off *⚙ Settings* → *Check for updates at startup* on the start screen: GitHub is then contacted only
when you press *Check for updates* on the start screen. If the app sits in a folder you can't write to (e.g. Program Files), it says so.

The signing key exists only on the developer's computer, not on GitHub: even if the GitHub account is taken over, the
app won't install an unsigned exe. The signature also covers the version number, so an old exe can't be passed off as a
new version. (This check doesn't cover the first download, or updates made by 1.1.1 and earlier.)

To publish a new version: raise `version` in `gui/Cargo.toml` and `gui/tauri.conf.json`, commit, then push a tag
with the same version (`git tag v0.2.0`, `git push origin v0.2.0`). GitHub Actions builds the exe on Windows and
creates the release with `GOS.exe` and `GOS-Setup.exe` (built from `kurulum/gos.nsi` with NSIS) attached (~20–30 minutes). The workflow refuses a tag that doesn't
match the version in `gui/Cargo.toml`.

Once the release exists, download the exe and sign it: `cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS.exe`; the AppImage too: `cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS-x86_64.AppImage linux` (writes `imzalar/v1.2.0-linux.sig`), and the Android app with `-- 1.2.0 GOS.apk android`.
The APK itself is signed during the build with the Android key from the repository secrets (see `.github/workflows/release.yml`).
Push the resulting `imzalar/v1.2.0.sig` to `main`; until then the app says the version hasn't been signed yet. The key
is in `%USERPROFILE%\.ghost50-imza`: back it up and keep it out of the repository. If you fork the project, create your
own with `-- anahtar`.

**Keeps running in the background:** closing the window doesn't quit the app; it keeps running in the notification
area (bottom right, under the **^** arrow if Windows hides the icon), and a call in progress continues. Click the
icon to bring the window back; to quit, right-click it and choose **Quit**. Only one copy runs at a time: opening
the app again brings back the existing window (`--coklu` allows a second copy, e.g. for testing on one computer; put it in its own
folder, because only one copy can use a data file).

**Starts with Windows:** GOS starts when you sign in to Windows, without opening a window, as an icon in the notification
area, so your team can ring you. This is on by default; turn it off with *⚙ Settings* → *Start with Windows* on the start
screen. It's an ordinary entry in your account's startup list (`HKCU\…\CurrentVersion\Run`), needs no administrator
rights, and if you turn GOS off in Task Manager's startup list, the app respects that. Before deleting the exe, turn the
switch off.

`.\paketle.ps1` builds everything and prepares the `dagitim\GOS\` folder (exes + `lisanslar\`); zip the
folder and send it. Sending only `GOS.exe` is also enough.

Resource usage was a design goal:
- The interface is plain HTML/CSS/JS with no framework, the system font and inline SVG icons. Nothing is downloaded.
- Status is polled only during a call (5 times a second when connected, 2 while waiting). Polling **stops
  completely** when the window is minimized or hidden. Only changed values are written to the page (even
  rewriting the same text makes the browser do needless style and paint work).
- Animations use only `transform`/`opacity` (the page isn't laid out again for them), and there are no blur effects.
- WebView2 starts in a lightweight mode: GPU acceleration, background network traffic and browser features such
  as translation, SmartScreen and extensions are off, and the JavaScript engine runs in `lite-mode`. The GPU and
  network services run inside the main WebView2 process instead of separate ones (two fewer processes and
  ~20 MB less; the separate GPU process used CPU even when idle).
- Measured on Windows (laptop with 4 cores and 8 threads, memory as Task Manager shows it, app + all WebView2 processes):

  | State | Memory | CPU (of all cores) |
  |---|---|---|
  | Start screen, idle | ~80 MB | ~0.1% |
  | In a call, window open | ~90 MB | ~0.5–1.2% (more while people talk) |
  | In a call, minimized | ~65 MB | ~0.6–0.7% (almost all of it audio processing) |
  | Sharing a moving picture (720p60) | ~85–130 MB | ~2–3% |
  | Watching a moving picture (720p60) | ~220 MB | ~5–8% |

  **In the tray**, WebView2 is suspended and Windows takes its memory back: **~14 MB** after 1 minute (~70 MB without
  suspending). Calls, sounds and streams aren't affected; the window picks up where it left off.

  A call adds ~10 MB, and memory stays flat during long calls. The window opens in ~0.3 s and the
  connection code is ready in ~1 s.
- Keyboard: **M** mute, **+ / -** volume, **E** next voice effect (**Shift+E** previous).
- Voice effects use 0.1–0.8% of one core (the pitch search is written to be SIMD-friendly, window functions come
  from a table, layered effects share one pitch search, and "denormal" number slowdowns are disabled in silence).


## Voice effects

You can change your voice during a call. The effect is applied on your own computer, so your friend only hears
the changed voice. Your friend **doesn't need** the same version (incoming audio is decoded like normal audio).

**In the app:** click an effect in the *Voice effect* card. Before a call, **Test my voice** plays your own voice
back with the effect (wear headphones). During a call the card sits below the controls, and **E** switches to the
next effect.

| Effect | What it does |
|---|---|
| 🎙️ Original | No change, no added latency |
| 👩 Woman | ~205 Hz, female vocal tract timbre |
| 👨 Man | ~108 Hz, male vocal tract timbre |
| 🐿️ Chipmunk | ~520 Hz, cartoon voice |
| 🗿 Giant | ~66 Hz, large vocal tract, slight growl, wide room |
| 😈 Demon | ~55 Hz sub-octave growl + a second deep layer, distortion, dark reverb |
| 🦾 Cyborg | Your own voice + a synthesized (vocoder) voice that follows your pitch, metallic timbre |
| 🤖 Robot | Classic talking robot: your mouth shapes are kept, the source is a fixed 105 Hz synth tone |
| 👽 Alien | Wobbling high pitch, ring modulation, chorus |
| 👻 Phantom | Whisper (real breath noise) + a trembling low layer, cold long reverb |
| 📻 Walkie-talkie | Narrow band, distortion, static while talking, a "kssht" squelch at the end |
| 🏔️ Cave | Rock reflections + long cave reverb |
| 👾 8-bit | Square-wave synth that snaps your pitch to notes, low resolution |
| 🎛️ Custom | Set pitch (−12..+12) and timbre (−8..+8 semitones) yourself |

- **Human voices** (woman, man, chipmunk, giant, demon) don't shift by a fixed number of
  semitones. They learn the speaker's own average pitch within a few seconds and move the voice to a **target
  pitch**; timbre is adjusted to the speaker's vocal tract length too. So a deep male voice and a high female
  voice both reach the same target.
- Pitch shifting uses TD-PSOLA, with grains **aligned to glottal pulses** (they used to be cut at random
  positions, which made the voice rough and muffled). These effects add **~43 ms** of latency.
- The robot, 8-bit, cyborg and whisper layers use an LPC vocoder: the mouth shape is extracted every 10 ms and the
  source is replaced with a synthetic one; sounds like "s" and "sh" are voiced with noise.
- Reverbs are 8-line FDN reverbs (no metallic ringing). All effects are loudness-matched to the original.
- Each effect uses 0.1–0.8% of one core.

**On the command line:** `--efekt kadin` (or `-e robot`); for custom settings `--efekt ozel --perde 5 --tini 2`.
During a call **e + Enter** switches to the next effect, and typing an effect name and pressing Enter
(e.g. `iblis`) selects it directly.

### AI voices (Beatrice 2 and RVC)

The *Voice effect* card also has an **AI voices** section with two headings, **Beatrice 2** and **RVC** (optional, installed from there). It runs [Beatrice 2](https://prj-beatrice.com/) voice models:
your words and intonation stay, the voice becomes the model's. **The app ships without any model and downloads none on its own.**

- **Tsukuyomi-chan:** click **Project Beatrice**, accept the terms on the [official page](https://prj-beatrice.com/2.0.0-rc.0-official-model-1-terms.html), download the .zip, then pick that
  file in the app. The model's terms don't allow redistributing it, so it can't be bundled or hosted here.
- **Your own models:** **+ Add model** accepts a `.zip`, or the `.toml` of an unpacked model folder, made with Beatrice 2
  **2.0.0-rc** (other versions are refused). Each model has its own terms of use; following them is up to you.
- **RVC voices:** **AI LAB Türkiye** under the RVC heading links to that community's [model page](https://huggingface.co/ailabturkiye/models). **+ Add model** also accepts RVC **v2** models with pitch (`.pth`, or a `.zip` containing one). They run on the graphics card
  (DirectML on Windows, Vulkan on Linux) and add about 150 ms of latency (up to about 300 ms on a card that needs longer blocks, which is usual on Linux), so prefer Beatrice 2 where you can. Measured on an RTX 3050 Ti laptop: 25–50% GPU load while
  talking, almost none in silence; weaker cards may not keep up. RVC needs extra files that don't ship with the app: **Install RVC support**
  downloads them once (281 MB; 302 MB on Linux) and checks them against a built-in SHA-256. They come from this repository's releases; on Linux, ONNX Runtime and its WebGPU
  plugin come from Microsoft's own releases on GitHub and PyPI, and the app turns off the usage data they would otherwise send to Microsoft. Linux needs a Vulkan driver for your card (the NVIDIA driver includes one; for AMD and Intel it's `mesa-vulkan-drivers`). The app reads from the
  file which pitches the model has learned and limits the pitch slider to them; for models not based on RVC's official 40k/48k base this isn't possible, so set it by ear.
- Beatrice 2 runs on the CPU only, with about 30 ms of extra latency. While a voice is loading, or if it can't be opened, **silence** is sent,
  so your real voice doesn't slip out.
- Models are stored in the app's data folder and can be deleted from the same card. They are treated purely as data; no code in them is run.

## Modes: Normal and Ghost

The mode is chosen on the split screen after the start screen. **Normal** aims for the best speed and quality, as before.
**Ghost** picks privacy in every decision, accepting more latency and lower quality. The choice isn't saved; the app asks at every launch. **Ghost rooms are separate from normal rooms:** everyone must choose Ghost to meet,
even with the same name and password. Ghost has rooms only (the connection code is disabled because it contains
your IP address).

| | Normal | Ghost |
|---|---|---|
| Password → key (Argon2id) | 64 MB, ~0.1 s | 256 MB, ~0.6 s |
| Renewal of per-call keys | Every 30 minutes | Every 2 minutes |
| Safety code | On hover over a person | Shown in the people list |
| Room name, per-person volume | Saved on the computer | Not saved |
| Chat history | On by default, can be turned off | Never saved |
| Connection | Direct (UDP), relayed by a room member if needed | **Tor network** (hidden .onion address) |
| Who sees your IP address | Room members, the meeting server | **Nobody** |
| Meeting server (MQTT), STUN | Used | **Not used** |
| Voice latency (round trip) | ~20–80 ms | ~300–700 ms |
| Screen sharing | Up to 4K 120 FPS | 720p 30 FPS, ~0.5–1.5 Mbps |
| Voice packets | Variable size (best quality) | **Fixed size** (up to 48 kbps) |
| Cover traffic (constant-rate padding) | — | **Yes**: speech and silence can't be told apart from the traffic |
| Received files, pasted images | Saved to Downloads | Kept in a temporary folder and **deleted** when the call ends |

Your username is saved on the start screen in both modes.

### Setting up a Ghost room

1. Everyone chooses **Ghost** on the mode selection screen and enters the room name and the password. Send the invite
   text over a secure channel.
2. **One person presses "Create room".** The others press **"Join room"**. The room exists as long as its creator
   stays online; if the creator leaves, the others wait and reconnect automatically once the room is created again.
3. Because of Tor, the first connection can take 10–60 seconds. The room card shows the Tor status.

**How it works:** a key is derived from the room name + password (Argon2id), and the room's hidden **.onion
address** is derived from that key. The creator opens a Tor onion service at that address using **Arti**, the Tor
Project's official Rust implementation, built into the app (Tor Browser isn't needed). Joiners connect to that
address over Tor. Each connection passes through 6 Tor relays: the creator **never learns** the joiners' IP
addresses and the joiners never learn the creator's; your internet provider only sees that you use Tor, not who
you talk to. The creator forwards the others' packets to each other. The call engine's own encryption (below)
stays intact inside Tor's encryption. The engine is bound only to the local machine (127.0.0.1), so it can't send
a single packet to the internet by bypassing Tor. Tor's temporary files are deleted when the room closes, and keys
are kept only in memory. If the app crashes or the computer shuts down, leftover temporary folders are deleted
the next time the app starts.

**Traffic hiding (cover traffic and fixed-size packets):**
- Every packet Tor puts on the network is already **the same size** (a 514-byte cell). In Ghost, audio is also
  encoded at a constant bit rate (CBR), so every voice packet is the same size; variable sizes could reveal when
  someone speaks (and even roughly what).
- Each Tor connection sends at a **constant rate**: exactly the same number of cells goes out every 20 ms, and if
  there's little real data the rest is **padding** (cover traffic). Measured on the real Tor network: exactly 50
  cells (24,400 bytes) per second were sent both while talking and while silent. Talking, silence and typing
  can't be told apart from the traffic.
- The rate rises **in steps** (1, 2, 4 … 32 cells) only for large jobs such as screen sharing or file transfers,
  and stays there for at least 10 seconds. An observer can tell that "something big is being sent", but not
  what, and can't see short events (a message, an image). The cost: at least ~200 kbit/s per person
  (~90 MB per hour) for the whole call.

**Limits (honestly):**
- **Room members must trust each other.** Anyone who knows the password hears the call; they can't see your IP
  address, but they can recognize your voice.
- **Your voice, what you type and the screen you share can identify you.** Tor only hides your network address.
- **On networks that block Tor** (in some countries, school or work networks) the connection may fail. Bridge
  support isn't there yet.
- **Connection time and duration:** constant-rate traffic hides the conversation, but not when the call starts
  and ends. A very powerful observer who can watch both your connection and the other side's at the same time
  could try to match start/end times and the moment a large job such as screen sharing begins.
- **Opening a file outside the app leaves traces:** if you open a received file or image in Windows (Photos,
  Explorer), Windows may record it in its "recent items" list and its own cache. The image preview in the chat
  is kept only in memory.
- If the computer itself is compromised (malware, screen recording), no mode can protect you.

### How encryption works (in both modes)

- **Password → room key:** Argon2id (memory-hard), so trying billions of passwords per second on graphics cards
  isn't possible. The room name is used as the salt, and the mode is mixed into the key as well.
- **The room key only protects the handshake** (ping/pong/leave) and the meeting announcements.
- **Forward secrecy:** at the start of a call each person generates a random X25519 key pair (never written to
  disk). Voice, chat, files and video are encrypted with each person's random **sender key**
  (ChaCha20-Poly1305). The sender key is sent to each peer wrapped in a key derived with HKDF from the two
  people's X25519 shared secret, and it is renewed regularly; old keys are wiped from memory. Even if someone
  records all traffic and learns the password after the call, they **can't decrypt** the recordings. Content
  packets that arrive under the room key are rejected.
- **Safety code:** a 12-digit code computed from both people's temporary public keys (e.g. `791 457 178 341`).
  Compare it out loud with your friend: if it matches, nobody who knows the password is sitting in the middle
  (man-in-the-middle). If it differs, end the call.
- Details: `src/keyring.rs`, `src/crypto.rs`.

## Room calls (up to 8 people)

1. Everyone **puts on headphones** and opens `GOS.exe`. You enter your username once on the start screen, then choose the mode. The **Room** tab is open by default.
2. One of you fills in **Room name** and **Room password**. The 🎲 button generates a long random room
   name (24 letters and digits, e.g. `j321cSD2…`; ~124 bits, room names ignore case) and a 32-character password (~190 bits), using the system's secure random generator. Use *Copy invite text* to send the room name and password over WhatsApp or similar.
3. Everyone enters **the same room name and the same password** and presses **Join room**. No codes to exchange.
4. Room members appear in the list: who is connected, their latency, who is speaking (green ring). You can set
   each person's volume with their own slider; the setting is remembered under that person's name.

On the command line: `mokoko-cli.exe --oda valheim-crew --sifre "password" --ad Alice` (or start it with no
arguments and it asks for the room name, password and your name).

If the room is full (8/8), the person trying to join gets a *"The room is full"* warning. Someone who enters the
same name but a different password ends up in **a different room** (the password is part of the room key).
Room members never see them.

### How does a room work?

- **Meeting:** room members learn each other's addresses through public MQTT servers (broker.emqx.io,
  broker.hivemq.com, test.mosquitto.org; TCP 1883). Every 5 seconds each person publishes their addresses
  (internet, local network) **encrypted with the room key**. The topic name is also a hash derived from the room
  name and password. The servers can't see the room name, the password, who is who, or the addresses; they only
  see small encrypted messages going back and forth. **Audio never passes through these servers.** One working
  server out of three is enough.
- **Audio:** everyone encodes their voice once and sends it directly over UDP to everyone in the room (UDP hole
  punching, same as in one-to-one calls). ~50–70 kbps per person on a clean line, ~80–110 kbps
  while there is packet loss; in a full room of 8 the upload is ~0.5–0.8 Mbps.
  Each person has their own jitter buffer and decoder; voices are mixed and passed through a limiter.
- **Relaying:** if two people can't connect directly (e.g. both behind symmetric NAT), another member connected to
  both relays their packets. The list shows *"via …"*. Because the relaying person is a room member, they can
  decrypt the audio they relay (everyone in the room hears everyone anyway); outsiders (servers, routers) can't.
  The same happens when the direct path works in only one direction. And if someone's voice still arrives broken, a
  second copy is sent through another member until it clears up (not in Ghost rooms).
- **Leaving:** *End* tells everyone "I left" and removes the announcement. If the app crashes, the others drop that
  person from the list after ~20 s.

## Teams (ringing each other)

A team is a fixed group of up to 8 people who can call each other without exchanging room names and passwords.

1. In Normal mode open the **Team** tab, type a name under *New team's name* and press **Create**.
2. Press **Copy invite code** and send it to your friends. They paste it into *Invite code* once and press **Join**; from
   then on they're members. You can be in up to 5 teams.
3. Your teams are in one list; click a team to see its members. It shows everyone's status: online, in another call, do not disturb, offline. Press **Ring** next to a person, or
   **Ring everyone**. You enter the team's call right away and wait there.
4. On the other side a small window appears at the bottom right and the ringtone plays, even when GOS is only an icon in the
   notification area. It doesn't take the keyboard focus away from a game. **Answer** joins the call; after **Decline** you
   see *Busy*. After 30 seconds without an answer the ringing stops and the other person sees a missed call.

With **Do not disturb** nothing rings; calls are listed as missed. The ringtone follows the *Notification sounds* switch.

**How it works:** team messages use the same public MQTT servers as rooms. The invite code contains a random 256-bit key;
the topic name, the message key and the keys of the team's call are derived from it. Every message is encrypted and
additionally signed with the sender's own Ed25519 key, so even a member can't ring in someone else's name. The servers
can't read the team's name, its members or who rings whom, but they do see your IP address and when you're connected. The
keys are stored only on your computer, in your [data file](#your-data). With no team and no shared GOS ID
(see [Direct calls](#direct-calls-gos-id)), GOS doesn't connect to these servers outside calls.

**Ghost:** teams don't exist in Ghost mode. Choosing Ghost cuts the connection to the team servers; you appear offline and
can't be rung until you return to Normal. If you're in a team (or have shared your GOS ID with *Receive direct calls* on),
though, GOS connects as soon as it starts, **before** you choose a mode. If nobody should see that you're online, don't join
a team on that computer and turn off *Receive direct calls*.

## Direct calls (GOS ID)

<p align="center"><img src="docs/img/en/zil.webp" width="340" alt="The ringing window"></p>

Like a phone number: everyone has a **GOS ID** of 16 characters, e.g. `3C36-42RJ-JTTK-6HEU`. It's made on your computer the
first time you open GOS and kept in your [data file](#your-data); exporting and importing the data file moves it too.

1. In Normal mode open the **Direct** tab. Your ID is at the top; the copy button copies it with a short how-to. Give it only
   to people you trust: anyone who knows it can call you.
2. Paste the other person's ID into *ID of the person to call* and press **Call**. You enter the call right away and see
   *Ringing…*.
3. On their side the small ringing window appears at the bottom right, with your name and picture, even if GOS is only an
   icon in the notification area. **Answer** connects you; **Decline** shows *Declined your call* to you. After 30 seconds
   without an answer, or if you hang up first, they see a **missed call**: the tab shows a red badge.
4. **Do not disturb** (in the same tab): calls don't ring and are listed as missed; the caller sees *Do not disturb is on*.
   If they're already in another call, the caller sees *On another call*. *Recent calls* lists the last 30 calls with a **Call** button.

**Contacts and messages:** **+ Add contact** in the *Contacts* card saves someone's ID under any name you like, and the
ringing window and *Recent calls* then show that name. Each contact has a **Message** and a **Call** button; people who
message you without being saved are listed too, with *Save to contacts*. A message is encrypted the same way as the ringing
message and goes over the same servers; nothing is stored there. It arrives when both GOS apps are open: until then it waits
on your computer (*not delivered · waiting*) and is sent again every few seconds, then every two minutes, also after GOS
restarts. Once it arrives you see *✓ delivered*. Messages are kept with your chat history (the same conversation as your
calls with that person); if direct-call history is off, they stay only until GOS closes.

**Privacy:** calls use the same public MQTT servers as rooms and teams. Each ID has its own topic, derived from the ID with
SHA-256; your public key (X25519) waits there for callers. The ringing message is encrypted with a key that only the two of
you can compute (X25519 + XChaCha20-Poly1305) and carries your name, picture and a random 256-bit key for the call. The voice
then flows directly between the two computers with the usual encryption. The servers can't read names, pictures or the call
key, but they see your IP address, when you're online and that someone wrote to your topic.

Nobody can call you before you share your ID, so until you copy it or call someone, GOS doesn't connect to these servers
for direct calls at all. After that it stays connected in Normal mode so it can ring. If you don't want that, turn off
**Receive direct calls** in *⚙ Settings*: GOS then connects only while you're calling someone, and nobody can call you.
Direct calls don't exist in Ghost mode.

**Without any server:** under *Serverless connection (with IP code)* at the bottom of the tab, the old
[connection code](#one-to-one-calls-by-connection-code-the-old-way) still works.

## Your data

Everything GOS knows about you (username, picture, settings, teams, identity and keys) is in a single file named
**`GOS-data.gos`** in the folder the app runs from. If that folder isn't writable (e.g. Program Files), the file is kept in
`%LOCALAPPDATA%\com.mokoko.app`; *⚙ Settings* → *Your data* shows where it is. Data from 1.9.0 and earlier is moved there the first
time you open the new version. AI voice models and the RVC pack are large and stay in that LocalAppData folder.

The file is encrypted with a random key, and that key with your Windows account (DPAPI): copying the file itself to another
computer doesn't work. On Linux the file is in `~/.local/share/com.mokoko.app`, and its key is wrapped with a separate key
file that only your user can read (`~/.config/com.mokoko.app/hesap.anahtar`), so copying the data folder alone doesn't work
either. To move, use:

- **Export:** puts your data, and your chat history if you want, into one file encrypted with a password of your choice
  (Argon2id, 256 MB + XChaCha20-Poly1305). This file **is your identity**: anyone who has it and the password can act as you in
  your teams. If you forget the password, nobody can open it.
- **Import:** asks for the password and replaces the data on this computer with the file's contents, then restarts. A wrong
  password changes nothing. Don't use the same identity on two computers at the same time.
- **Destroy Your Existence:** after you type a confirmation word, GOS leaves your teams, overwrites and deletes the data file,
  the key and the chat history, removes the start-with-Windows entry, temporary files and its browser cache, and closes. If
  you want, the added AI voices and the files downloaded from chats go too. Only `GOS.exe` is left; if you used the setup, GOS offers to uninstall itself too.

What makes this irreversible is the destroyed key: without it, encrypted remains on the disk can't be read. The limits: GOS
can't reach backups you exported, copies made by Windows or a cloud service (File History, restore points, OneDrive), what
Windows itself recorded about the app running, or messages on your friends' computers. Files that were never encrypted, such
as ones in Downloads, are overwritten, but an SSD may keep old blocks for a while. If you're in Ghost mode, no server is
contacted, so your teams keep listing you as offline; switch to Normal first if they should see that you left.

## Chat (text, images and files)

The **Chat** tab at the top of the call screen. In a room, messages go to everyone; in a one-to-one call, to the
other person.

- **Enter** sends, **Shift+Enter** adds a new line. Below your message it says "sending" → "✓ delivered".
- **Files/images:** the 📎 button, **drag and drop** files onto the window, or paste an image with **Ctrl+V**.
  Up to 8 GB per file.
- **Images** (up to 25 MB) download automatically and appear in the chat; click to open. For other files you press
  **Download**, so nobody is forced to download a large file they don't want.
- Downloads are saved to the `Downloads\Ghost of 50cr4735` folder. Every file is verified with SHA-256; a corrupted
  download isn't saved.
- Safety: program files (`.exe`, `.bat`, `.ps1`, `.msi`…) are **not opened** from the app, only shown in their folder.
- Messages aren't stored on any server. When the call ends they disappear from the screen too, unless you turned on chat
  history.

**Chat history (optional):** *⚙ Settings* → *Save chat history* on the start screen; it's on by default in new installs (an earlier choice is kept). Below it you choose which calls are saved: *Room*, *Team*, *Direct call*, *Code connection*. Messages, and if you
want copies of files and images (up to 200 MB each), are then kept encrypted in the `GOS-history` folder next to the app.
The next time you're in the same team or room, the earlier messages are shown above the new ones. In *Open history* you
can read all conversations, save files again, delete one conversation, delete only the files, or clear everything; you can
also have messages deleted after 7, 30 or 90 days. Ghost chats are never saved. Everyone decides this for themselves: if
someone in the call has history turned on, your messages stay on **their** computer, and the app doesn't announce it.

**How does it work?** Messages travel over the same encrypted UDP path as the audio. Every message is
acknowledged; without an acknowledgement it's resent every 600 ms (for up to 30 s), and duplicates are filtered
out. For files **the receiver pulls**: chunks (1150 bytes) are requested within a window, and lost chunks are
requested again. The window grows and shrinks like TCP and slows down as soon as latency starts rising
(LEDBAT-like), so conversations don't stutter even while a large file downloads. On a test network with 10% loss
a 3 MB file arrives in ~3 seconds. The sender reads the file from disk and doesn't load it into memory.

## Screen sharing (up to 4K 120 FPS)

On the call screen, **Screen sharing → Share your screen**: pick the screen, resolution and frame rate
(30/60/120 FPS), optionally turn on **Also share computer audio**, and press **Start sharing**. The others see
*"… is sharing their screen"* with a **Watch** button. Pressing Watch opens the stream **in a separate window**:
double-click or press **F** for full screen, **M** to mute the stream audio, and use the slider to set its volume.

**Your own stream:** while sharing, **View your stream** shows your encoded stream in a separate window (it uses no
network and doesn't count as a viewer). If you share the whole screen, this window is left out of the stream and of
screenshots; otherwise you'd get an endless picture-in-picture.

Maximum per viewer:

| Resolution | 30 FPS | 60 FPS | 120 FPS |
|---|---|---|---|
| 720p | 3 Mbps | 4.5 Mbps | 7 Mbps |
| 1080p | 6 Mbps | 9 Mbps | 14 Mbps |
| 2K (1440p) | 10 Mbps | 16 Mbps | 25 Mbps |
| 4K (2160p) | 18 Mbps | 28 Mbps | 45 Mbps |

- **The frame rate can't exceed the screen's refresh rate** (120 FPS can't be selected on a 60 Hz screen). Only
  viewers with a 120 Hz or faster screen see the difference at 120 FPS. If the graphics card can't encode 120 FPS,
  sharing starts at 60 FPS and the app says so. Not every viewer's graphics card can decode 4K at 120 FPS; if it
  stutters, choose 60 FPS.
- **The video can't be larger than the screen's own resolution.** With a 1080p screen, 1440p/4K can't be selected
  (the list shows this). A 4K stream needs a 4K screen. If a lower quality is chosen, the image is scaled down on
  the graphics card.
- **Upload speed:** since there's no server, the streamer sends to each viewer separately. A 1080p60 stream
  watched by 3 people needs ~27 Mbps of upload; 4K60 watched by 3 people needs ~84 Mbps. The stream starts at
  8 Mbps and rises as the network allows; if your internet can't keep up, quality (bit rate) drops automatically
  and comes back when the connection recovers.
- **Streaming doesn't hurt your voice:** the bit rate reacts not only to loss but also to **latency**. Home routers
  buffer hundreds of milliseconds before dropping packets when the line is full; **voice** going over the same
  line then waits in that queue and stutters "as if the ping were high". Now the stream rate is lowered as soon
  as a queue starts building on the path, so the line never fills. (Test: 12 Mbps line + a router with a 1 s
  buffer, 4K60 stream: the voice round trip stayed at a median of ~20 ms.)
- **Game streams don't freeze:** with fast-moving game footage the encoder can produce several times the requested
  bitrate. Previously, when the send queue overflowed it was flushed and a keyframe requested; the keyframe is the
  largest frame, so the queue overflowed again, the bitrate fell to the minimum and the stream locked at 0 FPS. Now
  no new frame is encoded while the queue is full; it waits instead, so a slow line only lowers the frame rate.
  (Test: full-screen game simulation, 1080p120: viewers got 0 frames/s before, 60 now.)
- **In the tray and while gaming:** Windows can slow down apps that are hidden or in the background. The audio
  threads run in Windows' audio class (MMCSS), the app opts out of efficiency throttling, and streaming gets high
  GPU priority. On Linux, audio and streaming threads get a higher CPU priority from RealtimeKit (`rtkit`), which common
  desktops install with their sound server; without it they run at normal priority.
- **Video isn't relayed through another member.** If a viewer can't connect directly to the streamer (some
  routers), no video arrives and the window says so; voice and chat continue through the relay. Video used to
  go through the relaying member's internet and ruin their audio. File transfers are also limited to ~1.5 Mbps
  per relay. Video is sent only to people who pressed **Watch**; if nobody is watching, nothing is encoded at all
  (the graphics card stays idle).
- **A single window:** the *What to share* list also shows your open windows below the screens. If you pick a window, your
  desktop, notifications and other windows aren't visible, and audio comes only from that program. You can resize the
  window; sharing ends when it closes. A minimized window's picture freezes. A browser's audio includes all its tabs.
  Programs that start other programs, such as File Explorer, are shared without audio.
- **Computer audio:** everything playing on the computer (games, videos, music) goes into the stream, **except the
  voices from the call** (the app's own audio isn't captured, so there's no echo). Requires Windows 10 2004 or
  later. Viewers hear the stream audio mixed with the call and can set its volume separately in the window.
- **If Task Manager shows 0% GPU:** by default Task Manager's GPU graph shows the "3D" engine. Video encoding and
  decoding run on separate engines: click the graph title and choose **Video Encode** or **Video Decode** (on Intel
  cards encoding also shows up in the "Video Decode" graph). Decoding on the viewer side appears under the
  **Microsoft Edge WebView2** process, not this app. The viewer window's top bar shows where decoding happens
  ("graphics card" or "CPU"). Measured on this computer while encoding 1080p120: Video Decode engine ~35%,
  Video Processing ~16%, 3D only ~4%.
- While you watch, the screen doesn't turn off by itself (on Linux this needs a desktop that lets apps ask for it, such as
  GNOME or KDE Plasma).
- Latency on a good network is about 100–200 ms. If there's loss, missing chunks are requested again; if they
  can't be recovered, the viewer asks for a keyframe and the picture recovers after a short pause (corrupted or
  green frames are never shown).

**How does it work?** Windows Graphics Capture grabs the screen (mouse cursor included) into graphics memory →
the Direct3D 11 video processor converts it to NV12 and scales it → a **hardware H.264, HEVC or AV1** encoder via
Media Foundation (the streamer picks the compression next to resolution and frame rate, H.264 by default, and it's used
at every resolution; HEVC and AV1 get 25% less bit rate for the same picture. A viewer who can't decode the chosen
format can't see the stream and the streamer is told; if the graphics card can't encode it, the stream doesn't start and
nothing switches formats behind your back; low latency, no B-frames; peak-constrained VBR on Intel, because Quick Sync ignores bit rate changes
in CBR mode) → each frame is split into 1120-byte chunks and sent at evenly spaced intervals at 1.25× the bit rate
(pacing, bursts of at most ~5 ms). The image never goes through the CPU. Each chunk carries its send time; every
250 ms the viewer reports loss and how much extra delay it sees compared to the path's minimum (queuing delay).
The streamer sets the bit rate for the worst viewer (lower it if the queue exceeds 60 ms, raise it slowly below
35 ms with no loss). Missing chunks are requested with NACKs. The viewer window gets the frames through shared memory,
decodes them on the graphics card with WebView2's **WebCodecs** decoder and shows them in a video element, so they reach
the screen without using the card's 3D engine. Unlike the main window, it runs in a separate WebView2 environment with the
GPU enabled. Computer audio is captured with WASAPI *process loopback* (excluding the app's own process tree),
encoded in stereo with Opus (128 kbps; 96 kbps in Ghost rooms) and sent only to viewers. While nobody is watching,
the screen isn't captured or encoded at all. There are no periodic keyframes; they are sent only when a viewer needs
one, so the picture doesn't blur every few seconds.

### Screen sharing on Linux

Sharing, watching, computer audio, screenshots and recordings work like on Windows, and Windows and Linux users can watch
each other. The differences:

- **X11:** you pick a screen or a window in GOS. A window is shared without whatever covers it.
- **Wayland:** apps can't see screens or windows, so your desktop asks in its own window what to share. This needs
  `xdg-desktop-portal` with PipeWire (GNOME, KDE Plasma and wlroots desktops have it).
- **Encoding:** VA-API (Intel, AMD) or NVENC (NVIDIA) if GStreamer offers it, otherwise H.264 on the processor (x264 or
  OpenH264; 1080p60 takes about one CPU core, so choose a lower quality on weak computers). HEVC and AV1 can only be chosen
  if the graphics card encodes them. The AppImage carries an older GStreamer that can't use NVENC with recent NVIDIA drivers,
  so it encodes on the processor there; with the `.deb` on a current distribution NVENC works.
- **Watching:** GStreamer decodes the stream (on the graphics card through VA-API if it can, otherwise on the processor)
  and GOS draws the picture itself, so no 3D graphics are needed; it also runs well in a virtual machine. H.264 always works
  with the AppImage. The `.deb` uses your system's GStreamer; if there is no picture, install `gstreamer1.0-libav`. HEVC needs the same package or a card that decodes it. AV1 needs the `vaav1dec` or
  `dav1ddec` decoder.
- **Computer audio** needs PulseAudio or PipeWire (every common desktop has one of them). Each playing program is captured
  separately, except GOS itself.
- **Shortcuts (F12/F10):** on X11 they work everywhere. On Wayland the desktop has to support global shortcuts (KDE
  Plasma, GNOME 48 or later, Hyprland); otherwise they work only while a GOS window is focused, and GOS says so.
- Linux can't hide a window from captures. If you view your own stream while sharing the whole screen, you get a
  picture-in-picture, and the recording mark is shown only on a screen that isn't being recorded.

Measured on this computer: Intel Iris Xe (Quick Sync) encoding 1920×1080 at 60 and 120 FPS (355/355 frames
delivered at 120 FPS), ~0.6 s to start a stream; Quick Sync also accepts 2560×1440 and 3840×2160 at 120 FPS.

## One-to-one calls (by connection code, the old way)

In the app: **Direct** tab → *Serverless connection (with IP code)*. It doesn't use a meeting server, only STUN.

1. Both of you **put on headphones** and **double-click** `GOS.exe`. (The steps below are written for
   the command-line version `mokoko-cli.exe`; in the app you do the same with buttons: copy your code, enter your
   friend's code and the password, *Connect*.)
   (If Windows says "unrecognized app": *More info → Run anyway*.)
2. The app finds your internet address and shows you a **connection code**. The command-line version prints it
   in Turkish:
   ```
     ┌────────────────────────────────────────────────┐
     │  SENİN BAĞLANTI KODUN:  188.132.140.189:30636  │
     └────────────────────────────────────────────────┘
     (Panoya kopyalandı — arkadaşına yapıştırıp gönder.)
   ```
   ("Your connection code" … "Copied to the clipboard, paste it to your friend.")
3. Send each other your codes (WhatsApp, SMS…). Your code is already on the clipboard, just paste it.
4. Paste **your friend's** code into the app and press Enter.
5. Enter a **shared password**. You both have to enter the same one; the audio is end-to-end encrypted with it.
6. Within a few seconds it says `✅ Bağlantı kuruldu` (Connected). You can talk.

If Windows Firewall asks for permission, choose **Allow**.

During the call (command line):
- **Enter**: mute / unmute the microphone
- **+ and Enter**: raise speaker volume (`+++` for three steps), **- and Enter**: lower it
- **e + Enter**: next voice effect (or an effect name + Enter, e.g. `robot`)
- **q + Enter**: quit

**Important:**
- Your code doesn't change while the app is open. **If you close and reopen the app, the code may change**;
  share it again then.
- The app waits until both codes are entered. No connection is made until each of you has entered the other's
  code. This is normal.

### How does it work?

At startup the app asks public STUN servers (Google, Cloudflare) which address:port your router uses for you on
the internet. These servers only tell you your address; **audio never passes through them**. After the codes are
entered, both apps send packets to each other at the same time, so both routers treat the traffic as "started
from inside" and let it through (**UDP hole punching**). Audio flows directly between the two computers.

At startup the app also tells you whether your network is suitable:
- `✅ Uygun` (suitable): a direct connection will most likely work (most home internet).
- `⚠ simetrik NAT` (symmetric NAT): your router or provider gives a different port for each destination. It may
  still work if your friend's network is suitable. If both of you have this, a direct connection isn't possible.

### If you can't connect

| Situation | Fix |
|---|---|
| You both entered the codes but nothing connected in 20–30 s | Both of you restart the app and share the **new** codes |
| One of you is on mobile data (hotspot) | Mobile carriers usually use symmetric NAT/CGNAT. Try home Wi-Fi |
| Startup shows `⚠ simetrik NAT` | Forward a UDP port on that person's router (below) |

**Port forwarding (last resort):** in your router's settings (usually `192.168.1.1`), forward UDP port **5000** to
your computer. Your friend enters the IP from your code with `:5000` (e.g. `188.132.140.189:5000`). You enter
their code as usual.

## Self-test

```powershell
.\target\release\mokoko-cli.exe --test --sifre test --kayip 15
```

Your voice is encoded, encrypted, sent through the network stack and played back to you. `--kayip 15` drops 15%
of the packets on purpose.

## Command-line usage (optional)

The command-line version's messages and option names are in Turkish. You can pass the code and password directly:

```powershell
mokoko-cli.exe --hedef 85.102.33.4:51234 --sifre "shared-password"
```

### All options

| Option | Default | Description |
|---|---|---|
| `-o, --oda` | — | Room name (up to 8 people). Password with `--sifre` |
| `-a, --ad` | — | Your name as shown to others in the room |
| `-p, --port` | 5000 (random if taken) | Local UDP port |
| `-k, --hedef` | — | The other side's `IP:PORT`. Interactive mode if omitted |
| `-s, --sifre` | — | Shared password (asked in interactive mode if omitted) |
| `-b, --bitrate` | 40 | kbps. 24 is good, 32–48 very good, 64+ for music |
| `-g, --gecikme` | 60 | Initial jitter buffer (ms). Adjusts itself |
| `--gurultu-kapali` | — | Turns off noise suppression (DeepFilterNet3), e.g. while playing music |
| `--yanki-kapali` | — | Turns off echo cancellation |
| `--agc-kapali` | — | Turns off automatic microphone gain |
| `--ses` | 100 | Speaker volume (%), 0–800 |
| `--giris`, `--cikis` | default | Part of the input/output device name, e.g. `--giris "USB"` |
| `--cihazlar` | — | Lists audio devices |
| `-e, --efekt` | orijinal | Voice effect: `orijinal, kadin, erkek, sincap, dev, iblis, cyborg, robot, uzayli, hayalet, telsiz, magara, retro, ozel` |
| `--perde`, `--tini` | 0 | Pitch (−12..12) and timbre (−8..8) for the `ozel` (custom) effect, in semitones |
| `--test` | — | Echo test (talk to yourself) |
| `--kayip` | 0 | Artificial packet loss percentage, for testing |

## Architecture

```
Mic ─► ring buffer ─► resample to 48 kHz ─► echo cancellation ─► DeepFilterNet3 ─► AGC ─► voice effect ─► Opus encode ─► [encrypt] ─► UDP to everyone in the room ──┐
                                                                                                                                               │
Speaker ◄─ ring buffer ◄─ resample to device rate ◄─ mix ◄─ per person: Opus decode / PLC ◄─ jitter ◄─ [decrypt] ◄─────────────────────────────┘
```

Packets (inside the encryption) look like `[type:1][sender id:8][…]`. Types: 1 audio, 2 ping (carries the name
and the people it can reach directly), 3 pong, 4 relay, 5 relayed, 6 left; chat: 7 message, 8 message
acknowledgement, 9 file chunk request, 10 file chunk, 11 file no longer available; screen sharing: 21 stream
computer audio, 22 stream info, 23 watching/stopped watching, 24 video chunk (with send time), 25 missing chunk
request (NACK), 26 loss + queuing delay report / keyframe request; 27 "send me the redundant audio copy" yes/no; 28 user pictures. (16–20 were the previous streaming format;
they're no longer used, and streams can't be shared with old versions.) Old versions ignore types they don't know.

- `src/engine.rs`: audio engine (peer table, mesh sending, relaying, per-person jitter buffer and decoder, mixing, statistics). Used by both the CLI and the app
- `src/portre.rs`: pictures of the people in the call (announcing, requesting chunks, checking)
- `src/room.rs`: rooms: key derivation, meeting, "room full" check, address announcements
- `src/signal.rs`: a small hand-written MQTT 3.1.1 client (meeting; connects to three servers at once)
- `src/saat.rs`: the clock used while waiting; it keeps counting while the device sleeps
- `src/ekip.rs`: teams: invite codes, signed member list and online status, ringing
- `src/hat.rs`: direct calls: GOS IDs, encrypted ringing messages, call history
- `src/kasa.rs`: the encrypted data file, export and import, overwriting deletion
- `src/gecmis.rs`: encrypted chat history on disk
- `src/chat.rs`: chat: reliable messages (acknowledgements/resends), receiver-driven file transfer, SHA-256 verification
- `src/tor.rs`: Ghost mode: Tor (Arti) onion service and client, local UDP bridge, constant-rate padding
- `src/video/`: screen sharing: `transport.rs` (chunking, paced sending, NACK, bit rate control, in-order delivery),
  `gpu.rs` (screens, Direct3D 11, NV12 conversion), `capture.rs` (Windows Graphics Capture), `encoder.rs`
  (Media Foundation hardware H.264 / HEVC / AV1), `pipeline.rs` (capture → convert → encode → send), `loopback.rs` (computer audio), `anlik.rs` (screenshots), `kayit.rs` (screen recording to MP4),
  `pencere.rs` (windows that can be shared), `linux/` the same modules for Linux: `gst.rs` (GStreamer, loaded at run time),
  `renk.rs` (BGRx → NV12 conversion), `cozucu.rs` (decoding for the viewer window), `x11.rs` (X11 capture and shortcuts), `portal.rs` (Wayland: xdg-desktop-portal and PipeWire), `ses.rs` (computer audio),
  `mod.rs` (`VideoHub`: who is streaming, who is watching)
- `src/main.rs`: the command-line version
- `gui/`: the Tauri app (`src/lib.rs` commands, `src/guncelle.rs` updates, `src/sponsor.rs` signed sponsor list, `src/imza.rs` update signature, `src/uyku.rs` suspending in the tray, `src/ekip.rs` ringing window, `src/veri.rs` the user's data file, `src/gecmis.rs` recording chat history, `src/otobaslat.rs` starting with Windows, `src/kurulum.rs` the copy installed by GOS-Setup.exe, `src/yayin.rs` screen sharing commands (`src/halka.rs` hands the frames to the Windows viewer, `src/sahne.rs` decodes and draws them on Linux), `src/cizim.rs` drawing the Linux windows without OpenGL, `src/muzik.rs` background music, `src/anlik.rs` screenshot and recording shortcuts (`kisayol_win.rs` and `kisayol_linux.rs` for each system), `ui/` HTML/CSS/JS;
  `ui/izle.*` the stream viewer window, `ui/i18n.js` translations)
- `gui/android/`: the Android project: Kotlin side (`Kopru.kt` bridge to Rust, background service, notifications, incoming call screen, audio routing, screen capture and recording, stream viewer `Goruntu.kt`, the pulse that lets the phone sleep while waiting `Nabiz.kt`), its other half is `gui/src/android.rs` (for the viewer `gui/src/sahne_android.rs`); `derle.sh` builds the APK
- `src/audio.rs`: microphone/speaker (cpal, WASAPI), mono microphone, stereo output
- `src/codec.rs`: Opus encoder/decoder settings
- `src/jitter.rs`: adaptive jitter buffer, recovery from redundancy
- `src/esnek.rs`: shortening/stretching speech without changing its pitch, to adjust the delay
- `src/plc.rs`: packet loss concealment (pitch repetition + smooth transitions)
- `src/agc.rs`: automatic gain control and soft limiter
- `src/cue.rs`: app sounds (notification sounds generated in code, mixed into the call's speaker output)
- `src/fon.rs`: speaker output for the background music (`gui/src/muzik.rs` decodes and mixes it)
- `src/voice/`: voice changer: `psola.rs` (pulse-aligned TD-PSOLA with target pitch), `pitch.rs` (pitch detector),
  `vocoder.rs` (LPC vocoder: robot, 8-bit, whisper), `fx.rs` (filters, FDN reverb, walkie-talkie squelch…), `mod.rs` (effect recipes)
- `src/yanki.rs`: echo cancellation: clock matching between microphone and speaker, partitioned-block frequency-domain
  Kalman filter, residual echo suppressor
- `src/dfn.rs`, `src/denoise.rs`: DeepFilterNet3 noise suppression (its licenses are in the `lisanslar/` folder).
  The network runs on our own inference code with 8-bit weights: same speech quality as the original (within 0.2 dB)
  for about a quarter of its CPU time. It sleeps while there is no sound above the room noise. `src/dfn3ll.bin` is
  made from the published model by `araclar/gurultu_modeli.py`
- `paketle.ps1`: builds and prepares the folder to send
- `kurulum/gos.nsi`: the installer, GOS-Setup.exe (NSIS)
- `src/resample.rs`: windowed-sinc sample rate converter (distortion below −70 dB)
- `src/crypto.rs`: password → key, room name + password → audio/meeting keys and topic, ChaCha20-Poly1305
- `src/keyring.rs`: per-call keys (X25519 + HKDF, sender keys, renewal), safety code
- `src/stun.rs`: public address discovery (STUN) and NAT type detection

Audio callbacks use lock-free ring buffers, so the audio doesn't stutter even if the network or encoding slows down.

## Known limitations

- Echo cancellation removes only what the app itself plays, not other programs' sound (games, music). At very high speaker
  volume, some echo may remain while both sides talk at once. Headphones always sound cleanest.
- Without a password, packets aren't encrypted. Always use `--sifre` over the internet. The password is derived
  with Argon2id (64 MB of memory per attempt, 256 MB in Ghost), but still don't pick short or guessable passwords:
  anyone who knows the password can join the room.
- A room holds at most 8 people. Because everyone sends to everyone separately (mesh), upload grows with the number
  of people (up to ~0.8 Mbps with 8 people, fine for home internet).
- In screen sharing the streamer also sends to each viewer separately: several viewers at high quality need a fast
  upload (see the table above). On Windows, sharing needs a graphics card with a hardware H.264
  encoder (Intel/NVIDIA/AMD cards from roughly the last 10 years); Linux can also encode on the processor. HEVC compression needs a hardware HEVC encoder, and
  viewers need HEVC decoding (the free "HEVC Video Extensions" from the Microsoft Store if Windows lacks it). AV1
  compression needs a newer card that encodes AV1 (NVIDIA RTX 40, AMD RX 7000, Intel Arc or Core Ultra); viewers whose
  card can't decode AV1 decode it on the processor (Linux: see [above](#screen-sharing-on-linux)).
- Meeting in a room needs outgoing TCP 1883 (MQTT). Some corporate/school networks block it; the *Serverless connection
  (with IP code)* works then. The meeting servers are free public services; if they shut down, only room mode is affected.
- Teams also need TCP 1883. You can only be rung while GOS is running (the notification area icon is enough). Anyone who has
  the invite code can join the team, and members can't be removed yet: if a code leaks, create a new team. If a computer
  loses power or its connection, it still appears online for up to 2.5 minutes (a phone waiting in the background: up to 9 minutes). Games in exclusive fullscreen may cover the
  ringing window; you still hear the ringtone.
- The **built-in PLC and FEC of `unsafe-libopus`** (an automatic C-to-Rust translation of libopus) **are buggy**:
  on a lost frame they threw the signal to full scale and caused pops in the speaker (measured). So both are
  turned off; packet redundancy at the application level and our own concealer in `src/plc.rs` are used instead.

## Status line

The command-line version prints a status line every 5 seconds (in Turkish):

```
📶 RTT 32 ms | kayıp %3.1 (yedekten kurtarılan 41, tahmin edilen 2) | geç 0 | tampon 60 ms (hedef 60 ms) | boşalma 0
   🎤 mikrofonun -34 dB | otomatik kazanç +16 dB | 🔊 hoparlör %100
```

- **kayıp** (loss): share of packets lost
- **yedekten kurtarılan** (recovered from redundancy): lost frames restored losslessly from the copy in the next packet
- **tahmin edilen** (concealed): frames filled in by PLC because several were lost in a row
- **geç** (late): packets that arrived too late for the jitter buffer. If it keeps rising, the buffer grows by itself
- **tampon / hedef** (buffer / target): current and target jitter buffer size
- **boşalma** (underruns): times audio didn't reach the speaker in time. If it keeps rising, the computer is overloaded
- **mikrofonun … dB** (your microphone): the raw level of your microphone while speaking. If it's below -45 dB,
  raise the microphone level in Windows under *Settings → System → Sound → Input*. AGC can add at most +30 dB.
- **otomatik kazanç** (automatic gain): the boost AGC is applying right now

### If the volume is low

- **If the other side sounds quiet:** AGC runs in the other person's app. So **your friend also needs an up-to-date
  `mokoko-cli.exe` or `GOS.exe`**. For an immediate boost, press `+` and Enter on your side.
- If the microphone level in your friend's status line is below -45 dB, they should raise their Windows
  microphone level.

## Sponsors: those who set the ghost free

GOS has no ads, no fees and no accounts. These sponsors help keep it that way:

<!--SPONSORLAR-->
<table align="center"><tr>
<td align="center" width="33%"><a href="https://www.instagram.com/gul.hali/"><img src="sponsorlar/readme/altin-43bfbc1a6d.png" width="120" alt="Gül Halı Perde"></a><br><b>Gül Halı Perde</b><br><sub>GOLD SPONSOR</sub></td>
<td align="center" width="33%"><a href="https://steamcommunity.com/profiles/76561198594984961"><img src="sponsorlar/readme/gumus-6d75b771c4.png" width="100" alt="Loop Guy"></a><br><b>Loop Guy</b><br><sub>SILVER SPONSOR</sub></td>
<td align="center" width="33%"><a href="https://github.com/50cr4735"><img src="sponsorlar/readme/bronz-e15757278e.png" width="84" alt="50cr4735"></a><br><b>50cr4735</b><br><sub>BRONZE SPONSOR</sub></td>
</tr></table>
<!--/SPONSORLAR-->

All sponsors are listed in [SPONSORS.md](SPONSORS.md). In the app, press **Those who set the ghost free** at the top of
the start screen. Want to sponsor GOS? [Open an issue](https://github.com/50cr4735/ghost-of-50cr4735/issues/new?title=Sponsorship).

The app loads the sponsor list from this repository's `sponsorlar/` folder when you open the parchment (at most every
6 hours, never in Ghost mode), so sponsors can change without a new release. The list is signed with the same key as
updates, and the app shows nothing that isn't signed; GitHub sees your IP address when the list is fetched.
**For the maintainer:** edit `sponsorlar\liste.txt`, put the pictures in `sponsorlar\kaynak\` and run `.\sponsor.ps1`.
It resizes the pictures, signs the list, updates this table and `SPONSORS.md`, and pushes after asking.

## License

This project is released under the **MIT License** (see the `LICENSE` file): you may use, modify and distribute the
code, including commercially, as long as the copyright notice and license text are kept. The software is provided
"as is", without any warranty.

Third-party components have their own licenses; the licenses of the embedded DeepFilterNet3 noise suppression are
in the `lisanslar/` folder. The AI voice engine is a from-scratch implementation of the networks in Project Beatrice's
MIT-licensed trainer (`lisanslar/Beatrice-Trainer-LICENSE-MIT.txt`). The RVC network is a rewrite of the one in the MIT-licensed RVC project; the
optional RVC support contains ONNX Runtime and ContentVec (MIT), RMVPE (Apache-2.0) and Microsoft DirectML, on Linux the ONNX Runtime WebGPU plugin (MIT) instead (licenses in `lisanslar/` and in the download).
