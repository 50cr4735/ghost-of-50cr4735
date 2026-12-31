<p align="center">
<a href="technical.md"><img src="img/lang/en-on.webp" width="94" alt="English"></a>
<a href="technical.tr.md"><img src="img/lang/tr.webp" width="94" alt="Türkçe"></a>
<a href="technical.de.md"><img src="img/lang/de.webp" width="94" alt="Deutsch"></a>
<a href="technical.ru.md"><img src="img/lang/ru.webp" width="94" alt="Русский"></a>
<a href="technical.zh.md"><img src="img/lang/zh.webp" width="94" alt="中文"></a>
</p>

<p align="center">
<a href="../README.md"><img src="img/logo.webp" width="104" alt="GOS"></a>
</p>

<h1 align="center">Technical details</h1>

<p align="center">
What is inside GOS, how it keeps calls private and how to build it yourself.<br>Looking for how to use the app? That's in the <a href="guide.md">user guide</a>.
</p>

<p align="center">
<a href="../README.md">Overview</a> &nbsp;·&nbsp;
<a href="guide.md">User guide</a> &nbsp;·&nbsp;
<b>Technical details</b>
</p>

---

<p align="center">
<a href="#features">At a glance</a> &nbsp;·&nbsp;
<a href="#encryption">Encryption</a> &nbsp;·&nbsp;
<a href="#ghost">Ghost mode</a> &nbsp;·&nbsp;
<a href="#rooms">Rooms and calls</a> &nbsp;·&nbsp;
<a href="#chat">Chat</a> &nbsp;·&nbsp;
<a href="#screen">Screen sharing</a> &nbsp;·&nbsp;
<a href="#video">Video calls</a> &nbsp;·&nbsp;
<a href="#voices">Voice changer</a> &nbsp;·&nbsp;
<a href="#data">Data file</a> &nbsp;·&nbsp;
<a href="#resources">Resource usage</a> &nbsp;·&nbsp;
<a href="#build">Building</a> &nbsp;·&nbsp;
<a href="#releases">Releases</a> &nbsp;·&nbsp;
<a href="#cli">Command line</a> &nbsp;·&nbsp;
<a href="#architecture">Architecture</a> &nbsp;·&nbsp;
<a href="#licenses">Licenses</a>
</p>

## <a id="features"></a>At a glance

GOS is written in Rust. The app (Tauri 2, with an interface in plain HTML, CSS and JavaScript) and a small command-line version share the same call engine. These parts decide how a call sounds and what it gives away:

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
| **Meeting Point and Create Room** (up to 8 people) | At a meeting point, everyone who enters the same name and password ends up in the same call. A created room is in the hands of the person who created it: they can mute, remove and lock. Everyone hears everyone directly; if two people can't connect directly, their audio is relayed automatically through another member |
| **Direct calls** | Everyone has a **GOS ID** (`XXXX-XXXX-XXXX-XXXX`). Type someone's ID and call them like a phone: it rings on their side, they answer or decline. With *Do not disturb* it doesn't ring and shows up as a missed call. Save people in your **contacts** under any name, then call or **message** them with one click |
| **Teams** | Join once with an invite code, then see who is online and **ring each other** like on Discord. It rings even while the app is just an icon in the notification area |
| **Chat** | Text messages, images (previewed in the chat) and files up to 8 GB, sent person to person, end-to-end encrypted and verified with SHA-256 |
| **Removing file metadata** | Takes location, device, dates and author out of pictures, videos, sound files and documents before they are sent, without compressing them again |
| **Video calls** (up to 720p at 30 FPS) | The camera picture goes straight to everyone who watches, end-to-end encrypted. It can be switched on in any call |
| **Screen sharing** (720p at 30 FPS to 4K at 120 FPS) | GPU capture + hardware encoding in the compression you choose: H.264 (default), HEVC or AV1 (Intel Quick Sync / NVIDIA NVENC / AMD AMF), hardware decoding for viewers. Can include computer audio |
| **Screenshots and screen recording** | During a call, F12 takes a screenshot and F10 starts and stops a screen recording (H.264 MP4 up to 1080p60 with computer audio; call voices aren't recorded). A small window in the bottom right shares it to the chat (it's kept in a `Kayıtlar` folder next to `GOS.exe`, or in Pictures or Videos\Ghost of 50cr4735 if that folder isn't writable; in Ghost mode it's deleted after the call) or deletes it; if you don't choose, it's deleted. Works in the background and in games; the keys can be changed in the settings |
| **ChaCha20-Poly1305 + forward secrecy** | The password is turned into a key with Argon2id. Voice, chat, files and video are encrypted with per-call keys that are renewed regularly. A safety code shows whether anyone is in the middle |
| **Your data in one file** | Name, settings, teams and keys are kept in a single encrypted file next to the app. Export it with a password, import it on another computer, or destroy everything at once |
| **Chat history** | On by default in new installs. Messages and files are kept encrypted on your computer only; you choose which calls are saved (rooms, teams, direct calls, code connections). Never in Ghost mode |
| **5 languages** | The interface is available in Turkish, English, German, Russian and Chinese (chosen on the start screen). Defaults to your system's language |
| **Ping/RTT and loss statistics** | Connection status every 5 seconds |
| **Pure Rust** | No CMake or C compiler needed (`unsafe-libopus` is used for Opus) |

On a lossless network, mouth-to-ear latency is about **60–100 ms**.

## <a id="encryption"></a>Encryption

- **Password → room key:** Argon2id (memory-hard), so trying billions of passwords per second on graphics cards isn't possible. The room name is used as the salt, and the mode is mixed into the key as well.
- **The room key only protects the handshake** (ping/pong/leave) and the meeting announcements.
- **Forward secrecy:** at the start of a call each person generates a random X25519 key pair (never written to disk). Voice, chat, files and video are encrypted with each person's random **sender key** (ChaCha20-Poly1305). The sender key is sent to each peer wrapped in a key derived with HKDF from the two people's X25519 shared secret, and it is renewed regularly; old keys are wiped from memory. Even if someone records all traffic and learns the password after the call, they **can't decrypt** the recordings. Content packets that arrive under the room key are rejected.
- **Safety code:** a 12-digit code computed from both people's temporary public keys (e.g. `791 457 178 341`). Compare it out loud with your friend: if it matches, nobody who knows the password is sitting in the middle (man-in-the-middle). If it differs, end the call.
- Details: `src/keyring.rs`, `src/crypto.rs`.

### Normal and Ghost side by side

| | Normal | Ghost |
|---|---|---|
| Password → key (Argon2id) | 64 MB, ~0.1 s | 256 MB, ~0.6 s |
| Renewal of per-call keys | Every 30 minutes | Every 2 minutes |
| Safety code | On the computer when you hover over a person, on the phone when you tap them | Shown in the people list |
| Room name, per-person volume | Saved on the computer | Not saved |
| Chat history | On by default, can be turned off | Never saved |
| Connection | Direct (UDP), relayed by a room member if needed | **Tor network** (hidden .onion address) |
| Who sees your IP address | Room members, the meeting server | **Nobody** |
| Meeting server (MQTT), STUN | Used | **Not used** |
| Voice latency (round trip) | ~20–80 ms | ~300–700 ms |
| Screen sharing | Up to 4K 120 FPS | 720p 30 FPS, ~0.5–1.5 Mbps |
| Video calls | Up to 720p 30 FPS | Up to 360p 15 FPS; asks before the camera turns on |
| Voice packets | Variable size (best quality) | **Fixed size** (up to 48 kbps) |
| Cover traffic (constant-rate padding) | — | **Yes**: speech and silence can't be told apart from the traffic |
| Received files, pasted images | Saved to Downloads | Kept in a temporary folder and **deleted** when the call ends |
| Metadata in files you send | Removed if you switch it on | Removed unless you switch it off |

## <a id="ghost"></a>Ghost mode under the hood

<p align="center">
<img src="img/en/how.webp" width="100%" alt="Diagram: in Normal mode two devices talk directly to each other, in Ghost mode the call runs through six Tor relays">
</p>

A key is derived from the room name + password (Argon2id), and the room's hidden **.onion address** is derived from that key. The creator opens a Tor onion service at that address using **Arti**, the Tor Project's official Rust implementation, built into the app (Tor Browser isn't needed). Joiners connect to that address over Tor. Each connection passes through 6 Tor relays: the creator **never learns** the joiners' IP addresses and the joiners never learn the creator's; your internet provider only sees that you use Tor, not who you talk to. The creator forwards the others' packets to each other. The call engine's own encryption (below) stays intact inside Tor's encryption. The engine is bound only to the local machine (127.0.0.1), so it can't send a single packet to the internet by bypassing Tor. Tor's temporary files are deleted when the room closes, and keys are kept only in memory. If the app crashes or the computer shuts down, leftover temporary folders are deleted the next time the app starts.

### Hiding the traffic

- Every packet Tor puts on the network is already **the same size** (a 514-byte cell). In Ghost, audio is also encoded at a constant bit rate (CBR), so every voice packet is the same size; variable sizes could reveal when someone speaks (and even roughly what).
- Each Tor connection sends at a **constant rate**: exactly the same number of cells goes out every 20 ms, and if there's little real data the rest is **padding** (cover traffic). Measured on the real Tor network: exactly 50 cells (24,400 bytes) per second were sent both while talking and while silent. Talking, silence and typing can't be told apart from the traffic.
- The rate rises **in steps** (1, 2, 4 … 32 cells) only for large jobs such as screen sharing or file transfers, and stays there for at least 10 seconds. An observer can tell that "something big is being sent", but not what, and can't see short events (a message, an image). The cost: ~200 kbit/s in each direction, together about 200 MB per hour, for the whole call. For the person who created the room it is that much for everyone who joined.

## <a id="rooms"></a>Rooms and calls

### How a meeting point works

- **Meeting:** room members learn each other's addresses through public MQTT servers (broker.emqx.io, broker.hivemq.com, test.mosquitto.org; TCP 1883). Every 5 seconds each person publishes their addresses (internet, local network) **encrypted with the room key**. The topic name is also a hash derived from the room name and password. The servers can't see the room name, the password, who is who, or the addresses; they only see small encrypted messages going back and forth. **Audio never passes through these servers.** One working server out of three is enough.
- **Audio:** everyone encodes their voice once and sends it directly over UDP to everyone in the room (UDP hole punching, same as in one-to-one calls). ~50–70 kbps per person on a clean line, ~80–110 kbps while there is packet loss; in a full room of 8 the upload is ~0.5–0.8 Mbps. Each person has their own jitter buffer and decoder; voices are mixed and passed through a limiter.
- **Relaying:** if two people can't connect directly (e.g. both behind symmetric NAT), another member connected to both relays their packets. The list shows *"via …"*. Because the relaying person is a room member, they can decrypt the audio they relay (everyone in the room hears everyone anyway); outsiders (servers, routers) can't. The same happens when the direct path works in only one direction. And if someone's voice still arrives broken, a second copy is sent through another member until it clears up (not in Ghost rooms).
- **Leaving:** *End* tells everyone "I left" and removes the announcement. If the app crashes, the others drop that person from the list after ~20 s.

### How a created room works

**Create Room** brings people together the same way, but a signed **room state** decides who belongs to the room. It lists the members, who is muted, who was removed and whether the room is locked. The creator's device signs it with an Ed25519 key made for this one room and sends it out every 2 seconds and after every change. The others hold on to the first creator key they see, and a counter that only grows keeps anyone from bringing back an older state.

- **The door:** devices accept packets only from the people on the signed list. Someone who knows the password but hasn't been let in hears nothing and isn't heard. Each member is listed with their temporary key for this call, so a removed person can't slip back in under someone else's ID.
- **Muting** doesn't depend on the muted person's goodwill. All the others leave that voice out of the mix, and the muted person's own GOS sends silence instead.
- **If the creator drops out,** the conversation goes on for up to 45 seconds. After that the room counts as closed, and everyone waits at the door until it is created again.
- **Before a second room with the same name and password** opens, GOS looks whether someone is already running one: in Normal mode at their announcements, in Ghost mode at the room's Tor address. If two come into being anyway, say because one person was offline at that moment, the creators see each other's signed state and the empty room closes, or one of them if both are empty. A room that has been open for 20 seconds and has someone else in it never closes this way, so nobody who knows the password can shut it down.
- **In Ghost mode** all packets run through the creator's device anyway, so it closes the connection of a removed person. Everyone gets the creator's key directly from the creator, through Tor.
- **The limit:** as long as the room isn't locked, a removed person can come back as somebody new, because they know the password. Lock the room or meet under another password to keep them out.
- Details: `src/yonet.rs`.

### Teams

Team messages use the same public MQTT servers as rooms. The invite code contains a random 256-bit key; the topic name, the message key and the keys of the team's call are derived from it. Every message is encrypted and additionally signed with the sender's own Ed25519 key, so even a member can't ring in someone else's name. The servers can't read the team's name, its members or who rings whom, but they do see your IP address and when you're connected. The keys are stored only on your computer, in your [data file](#data). With no team and no shared GOS ID (see [Direct calls](guide.md#direct)), GOS doesn't connect to these servers outside calls.

### <a id="teamchat"></a>Team chat

The team chat travels through the same public MQTT servers. The author signs every message, and then it is encrypted with the team's key.

- **Members who are offline:** everyone leaves their latest messages (up to 8 KB, 14 days) on the server as an encrypted list, and whoever connects later picks them up. Every message carries the time of its author's previous one. If something is missing in between, GOS notices and asks the members who are online. Because messages are signed, it doesn't matter who passes them on.
- **Voice messages and stickers** are sent in encrypted pieces of 16 KB and checked with SHA-256. Direct messages work the same way.
- **The servers** can read neither texts nor names. What they see: your IP address, when you send something and how much.
- Details: `src/ekip/sohbet.rs`, `src/parca.rs`.

### Direct calls

Calls use the same public MQTT servers as rooms and teams. Each ID has its own topic, derived from the ID with SHA-256; your public key (X25519) waits there for callers. The ringing message is encrypted with a key that only the two of you can compute (X25519 + XChaCha20-Poly1305) and carries your name, picture and a random 256-bit key for the call. The voice then flows directly between the two computers with the usual encryption. The servers can't read names, pictures or the call key, but they see your IP address, when you're online and that someone wrote to your topic.

**Your picture** goes only to people you message, call or answer directly, encrypted inside that message. Their app replies with the hash of the picture it has, so the same one is never sent twice.

### Without a server

Two people can also connect with a code that contains an IP address and a port. GOS learns both from public STUN servers (Google, Cloudflare, Nextcloud), which only tell a device its own address; sound never passes through them. Once both codes are entered, the two apps send packets to each other at the same time, so both routers treat the connection as started from inside and let it through (**UDP hole punching**). This doesn't work if both sides are behind a symmetric NAT, which uses a different port for every destination.

## <a id="chat"></a>Chat and files

Messages travel over the same encrypted UDP path as the audio. Every message is acknowledged; without an acknowledgement it's resent every 600 ms (for up to 30 s), and duplicates are filtered out. For files **the receiver pulls**: chunks (1150 bytes) are requested within a window, and lost chunks are requested again. The window grows and shrinks like TCP and slows down as soon as latency starts rising (LEDBAT-like), so conversations don't stutter even while a large file downloads. On a test network with 10% loss a 3 MB file arrives in ~3 seconds. The sender reads the file from disk and doesn't load it into memory.

### Voice messages, stickers and emojis

- **A voice message** is recorded the same way as your voice in a call, including noise suppression and the voice effect. The result is an ordinary Ogg/Opus file at 24 kbps; one minute takes about 180 KB. Playback goes through the speaker path of the call, so echo cancellation keeps it from being sent back to the others. Playing it faster doesn't make the voice higher.
- **A sticker** is a WebP of at most 512 pixels on the longer side; animated ones run at 12 frames per second. The sound sits in the same file in a chunk of its own (`GOSs`), which other programs skip, showing only the picture. GOS's own stickers and their sounds are generated by code.
- **Emojis** are drawn by the system's font, so they look a little different on each system; the one in Windows has no country flags. GOS brings the list and the names in five languages (Unicode CLDR).

### Removing file metadata

`src/temiz/` knows how each file type is built. It doesn't compress anything again and writes no temporary copy. It only notes which parts of the file stay and what goes in place of the rest, and the chat reads the file through these notes while sending.

- **Pictures:** only what is needed to draw the picture stays. EXIF, XMP, comments, the thumbnail, the video behind a motion photo and everything after the end of the picture go. The orientation and the colour profile stay, because the photo would look different without them; device names and dates inside the profile go.
- **Video and sound:** tags, cover pictures, the writing program, creation times and the tracks for location and motion are blanked. Picture and sound aren't touched, so whatever the encoder wrote into the video stream itself stays.
- **Documents:** author, program and dates go, in Office and OpenDocument files also the names on comments and tracked changes and the folder names from your computer. Photos, videos, tables and other files inside the document are cleaned too. What the document says stays, and so do the comments themselves.
- **When in doubt, GOS asks:** if the type is unknown or the file isn't built as expected, it doesn't count as cleaned. The same goes for documents that are signed, encrypted or contain macros.

## <a id="screen"></a>Screen sharing

How a picture gets from one screen to the other:

1. **Capture:** Windows Graphics Capture puts the screen, including the mouse pointer, into graphics memory. From there to the encoder it never touches the processor.
2. **Convert:** the Direct3D 11 video processor scales it and converts it to NV12.
3. **Encode:** a hardware encoder turns it into H.264, HEVC or AV1 through Media Foundation, with low latency and without B-frames. HEVC and AV1 get 25% less bit rate for the same picture. On Intel cards the bit rate is variable with a fixed peak, because Quick Sync ignores changes in constant mode. GOS never switches the format on its own: if the card can't encode it, sharing doesn't start.
4. **Send:** each frame is cut into chunks of 1120 bytes, which leave at even intervals at 1.25 times the bit rate. Every chunk carries the time it was sent.
5. **Adjust:** every 250 ms the viewers report loss and how much longer the path takes than at its fastest. GOS follows the weakest viewer: if a queue of more than 50 ms persists, it lowers the bit rate; once the queue is gone, it raises it again step by step.
6. **Repair:** missing chunks are requested again (NACK). If that isn't enough, the viewer asks for a keyframe; broken pictures are never shown. There are no periodic keyframes, so the picture doesn't blur every few seconds.
7. **Show:** the viewer window takes the frames from shared memory, decodes them on the graphics card with WebCodecs and shows them in a video element, without using the card's 3D engine.

On Linux, X11 or PipeWire delivers the picture, GStreamer encodes and decodes it, and GOS draws it itself without 3D graphics. On Android, MediaProjection and MediaCodec do the work.

- **Voices stay clear.** Home routers collect hundreds of milliseconds of data before they drop a packet, and a voice on the same line would wait in that queue. GOS notices the queue while it builds up and lowers the bit rate in time. In a test with a 12 Mbps line, a router with a 1-second buffer and a 4K stream at 60 FPS, the voice's round trip stayed at about 20 ms.
- **Fast games don't freeze the picture.** If the encoder produces more than the line can take, GOS waits instead of encoding the next frame. Only the frame rate drops.
- **Nobody watching, nothing to do:** without viewers, GOS doesn't capture, encode or send anything.
- **Pictures aren't relayed through others,** because the detour would burden their connection and their sound. For the same reason, files that take a detour are limited to about 1.5 Mbps.
- **Computer sound** is captured with WASAPI process loopback, without GOS's own processes, and sent to viewers as stereo Opus (128 kbps, in Ghost rooms 96 kbps). It needs Windows 10 version 2004 or newer.
- **In the background and during games,** audio runs in Windows' audio class (MMCSS), GOS opts out of efficiency throttling, and sharing gets a high GPU priority. On Linux, RealtimeKit (`rtkit`) gives these threads a higher priority.
- **Task Manager shows 0% GPU?** Its graph starts with the 3D engine. Choose **Video Encode** or **Video Decode** (on Intel cards, encoding also appears under "Video Decode"). On the viewer's side, decoding belongs to the process **Microsoft Edge WebView2**.
- **The delay** is about 100–200 ms on a good network.

Measured on a laptop with Intel Iris Xe: 1920×1080 at 120 FPS arrives complete (355 of 355 frames), and a stream starts in about 0.6 s. The same card also accepts 2560×1440 and 3840×2160 at 120 FPS.

## <a id="video"></a>Video calls

The camera has a channel of its own next to screen sharing and is sent the same way: in small chunks at even intervals, with loss reports and repeated requests, and always after the voice.

1. **Capture:** Media Foundation on Windows, V4L2 through GStreamer on Linux and Camera2 on Android, at up to 60 FPS, in Ghost rooms at 15. Most USB cameras deliver MJPG; GOS only decodes the frames it is going to send.
2. **Encode:** always H.264, because every device can decode it. The graphics card or the phone's video chip does the work. If there is no suitable one, the processor does it, at up to 720p and 30 FPS.
3. **Adjust:** everyone who watches gets a copy of their own, so the limit for each copy depends on how many there are: 6 Mbps for one viewer, 3 Mbps for two, 1.8 Mbps for three, 1 Mbps for 4 or 5 and 700 kbps for more. In Ghost rooms it is 400 kbps for one and 250 for more. The size of the picture follows the rate: 1080p at 60 FPS from 3.8 Mbps, 1080p at 30 FPS from 2 Mbps, 720p from 900 kbps, 480p from 420, 360p from 200 and 240p below that. Viewers report the size of their window and whether they can keep up, and never get more than they need. If one couldn't keep up, the next larger size is tried again after a while.
4. **Show:** the video window decodes all the pictures with WebCodecs. On Linux, GStreamer decodes them and GOS draws them itself.

- **Only those who look get the picture:** it goes only to people whose video window is open. If nobody needs it, it isn't even encoded.
- **The ringing message** of a direct call says that it's a video call. Older versions ignore that and ring as usual.
- **Closing the window turns your camera off.** On Android the camera also stops while GOS isn't on the screen, because the system doesn't leave it to apps in the background.

Measured between two copies on one computer, with a test recording in place of the camera: the window opens in about 0.4 s, the first picture arrives about 1.5 s after *View*, and 1080p at 60 FPS is reached after about 6 s.

## <a id="voices"></a>Voice changer

The effect runs on the device of the person speaking, so the others don't need a particular version.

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

- **Human voices** (woman, man, chipmunk, giant, demon) don't shift by a fixed number of semitones. They learn the speaker's own average pitch within a few seconds and move the voice to a **target pitch**; timbre is adjusted to the speaker's vocal tract length too. So a deep male voice and a high female voice both reach the same target.
- Pitch shifting uses TD-PSOLA, with grains **aligned to glottal pulses**. These effects add **~43 ms** of latency.
- The robot, 8-bit, cyborg and whisper layers use an LPC vocoder: the mouth shape is extracted every 10 ms and the source is replaced with a synthetic one; sounds like "s" and "sh" are voiced with noise.
- Reverbs are 8-line FDN reverbs (no metallic ringing). All effects are loudness-matched to the original.
- Each effect uses 0.1–0.8% of one core.

### AI voices

- **Beatrice 2** runs on GOS's own implementation of the network, on the processor alone, with about 30 ms of extra delay.
- **RVC v2** runs through ONNX Runtime: DirectML on Windows, WebGPU on top of Vulkan on Linux. The extra files are downloaded once and checked against a built-in SHA-256, and the usage data that ONNX Runtime would send to Microsoft is turned off. On a laptop with an RTX 3050 Ti, talking takes 25–50% of the graphics card and silence almost nothing.
- **Pitch range:** GOS reads from an RVC file which pitches the model has learned and limits the slider to them. This isn't possible for models that aren't based on RVC's official 40k or 48k model.
- **Models are data, not programs.** GOS reads only the numbers from the files and never runs code from them.

## <a id="data"></a>Data file

- `GOS-data.gos` is encrypted with a random key (XChaCha20-Poly1305). That key is locked with your Windows account (DPAPI), so the file alone can't be opened on another computer.
- On Linux the key is locked with a second key in `~/.config/com.mokoko.app/hesap.anahtar`, which only your user can read. On Android the file is in the app's private storage.
- **Exported files** use a password of your choice: Argon2id with 256 MB, then XChaCha20-Poly1305.
- **Destroy Your Existence** overwrites and deletes the key first. Without it, encrypted remains on the disk are worthless. Files that were never encrypted, such as those in Downloads, are overwritten too, but an SSD may keep old blocks for a while.

## <a id="resources"></a>Resource usage

Measured on Windows (laptop with 4 cores and 8 threads, memory as Task Manager shows it, app + all WebView2 processes):

| State | Memory | CPU (of all cores) |
|---|---|---|
| Start screen, idle | ~80 MB | ~0.1% |
| In a call, window open | ~90 MB | ~0.5–1.2% (more while people talk) |
| In a call, minimized | ~65 MB | ~0.6–0.7% (almost all of it audio processing) |
| Sharing a moving picture (720p60) | ~85–130 MB | ~2–3% |
| Watching a moving picture (720p60) | ~220 MB | ~5–8% |

**In the tray**, WebView2 is suspended and Windows takes its memory back: **~14 MB** after 1 minute (~70 MB without suspending). Calls, sounds and streams aren't affected; the window picks up where it left off.

A call adds ~10 MB, and memory stays flat during long calls. The window opens in ~0.3 s and the connection code is ready in ~1 s.

How GOS stays small:

- The interface is plain HTML/CSS/JS with no framework, the system font and inline SVG icons. Nothing is downloaded.
- Status is polled only during a call (5 times a second when connected, 2 while waiting). Polling **stops completely** when the window is minimized or hidden. Only changed values are written to the page (even rewriting the same text makes the browser do needless style and paint work).
- Animations use only `transform`/`opacity` (the page isn't laid out again for them), and there are no blur effects.
- WebView2 starts in a lightweight mode: GPU acceleration, background network traffic and browser features such as translation, SmartScreen and extensions are off, and the JavaScript engine runs in `lite-mode`. The GPU and network services run inside the main WebView2 process instead of separate ones (two fewer processes and ~20 MB less; the separate GPU process used CPU even when idle).
- Voice effects use 0.1–0.8% of one core (the pitch search is written to be SIMD-friendly, window functions come from a table, layered effects share one pitch search, and "denormal" number slowdowns are disabled in silence).

## <a id="build"></a>Building

You need [Rust](https://rustup.rs). There's no need for CMake, a C compiler or Node.js.

**The app:**

```powershell
cargo build --release -p mokoko-gui
```

This creates `target\release\GOS.exe` with the whole interface inside. It uses WebView2, which comes with Windows 10 and 11.

**The command-line version:**

```powershell
cargo build --release
```

This creates `target\release\mokoko-cli.exe`, a single file of about 3 MB that needs nothing else installed.

`.\paketle.ps1` builds both and prepares the folder `dagitim\GOS\` with the programs and licenses. The packages that a Linux build needs are listed in [`release.yml`](../.github/workflows/release.yml).

**Android:**

```bash
ANDROID_HOME=… JAVA_HOME=… bash gui/android/derle.sh
```

This creates `gui/android/app/build/outputs/apk/release/app-release.apk`. You need the Android SDK (platform 36, build tools 35 and the NDK version named in `gui/android/ortam.sh`), Java 17 and `rustup target add aarch64-linux-android`. On Windows, run it in Git Bash. Without a key (`GOS_ANAHTAR_DOSYA`, `GOS_ANAHTAR_PAROLA`), the APK is signed with your local debug key: it can be installed, but it can't update a published GOS, because Android only accepts updates with the same signature.

## <a id="releases"></a>Updates and releases

**How GOS updates itself:** it asks GitHub for the latest release, downloads the file for your system over HTTPS and only from this repository, and checks its size, its type and the developer's **Ed25519 signature**. Then it replaces itself and restarts. Nothing is installed without a valid signature. **On Android** GOS itself installs nothing and doesn't ask for permission to: it checks the signature against the SHA-256 that GitHub reports for the file and opens the download in the browser. Android then asks you to confirm the installation.

The signing key exists only on the developer's computer, not on GitHub. Even someone who takes over the GitHub account can't get an update installed. The signature also covers the version number, so an old file can't pass as a new one. Only the very first download isn't covered by this check. For that one, compare the SHA-256 checksum in the release notes.

**Publishing a version** (for the maintainer):

1. Raise `version` in `Cargo.toml`, `gui/Cargo.toml` and `gui/tauri.conf.json`, commit, and push a tag with the same number (`git tag v1.2.0`, `git push origin v1.2.0`). The workflow refuses a tag that doesn't match.
2. GitHub Actions builds `GOS.exe`, `GOS-Setup.exe` (from `kurulum/gos.nsi` with NSIS), the AppImage, the `.deb` and the APK and publishes the release. The APK is signed on the way with the Android key from the repository secrets.
3. Download the published files and sign them on your own computer:

   ```powershell
   cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS.exe
   cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS-x86_64.AppImage linux
   cargo run --release -p mokoko-gui --example imzala -- 1.2.0 GOS.apk android
   ```

4. Push the new files in `imzalar/` to `main`. Until then, GOS says that the version hasn't been signed yet.

The key is in `%USERPROFILE%\.ghost50-imza`. Back it up and keep it out of the repository. If you fork the project, create your own with `-- anahtar`.

## <a id="cli"></a>Command line

`mokoko-cli.exe` makes calls without a window. Its messages and option names are in Turkish.

```powershell
# Go to a meeting point (up to 8 people)
mokoko-cli.exe --oda valheim-crew --sifre "password" --ad Alice

# Call one person by their code, without a server
mokoko-cli.exe --hedef 198.51.100.7:51234 --sifre "shared-password"

# Without arguments it shows your own code and asks for everything else
mokoko-cli.exe
```

During the call, type one of these and press Enter:

| Input | What it does |
|---|---|
| *(only Enter)* | microphone off and on |
| `+`, `-` | volume up, down (`+++` for three steps) |
| `e` | next voice effect; the name of an effect, such as `robot`, selects it directly |
| `q` | quit |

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

**Self-test:** `mokoko-cli.exe --test --sifre test --kayip 15` encodes and encrypts your voice, sends it through the network stack and plays it back to you. `--kayip 15` drops 15% of the packets on purpose.

### The status line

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
- **mikrofonun … dB** (your microphone): the raw level of your microphone while speaking. If it's below -45 dB, raise the microphone level in Windows under *Settings → System → Sound → Input*. AGC can add at most +30 dB.
- **otomatik kazanç** (automatic gain): the boost AGC is applying right now

## <a id="architecture"></a>Architecture

```
Mic ─► ring buffer ─► resample to 48 kHz ─► echo cancellation ─► DeepFilterNet3 ─► AGC ─► voice effect ─► Opus encode ─► [encrypt] ─► UDP to everyone in the room ──┐
                                                                                                                                               │
Speaker ◄─ ring buffer ◄─ resample to device rate ◄─ mix ◄─ per person: Opus decode / PLC ◄─ jitter ◄─ [decrypt] ◄─────────────────────────────┘
```

Every packet is encrypted and looks like `[type:1][sender id:8][…]` inside. The types: 1 audio, 2 ping (with name and reachable people), 3 pong, 4 and 5 relayed packets, 6 left; 7 message, 8 acknowledgement, 9 to 11 files; 21 to 26 screen sharing; 27 spare copy of the audio on or off; 28 pictures of the people; 29 state of a created room; 30 to 34 camera. Older versions ignore types they don't know.

The audio callbacks use lock-free ring buffers, so the sound doesn't stutter even if the network or the encoder slows down.

### Call engine: `src/`

| File | What it does |
|---|---|
| `engine.rs` | the heart of a call: who is there, sending to everyone, relaying, mixing, statistics |
| `room.rs`, `signal.rs` | rooms and finding each other, with a small MQTT client that uses three servers at once |
| `yonet.rs` | created rooms: the signed state, the door, muting, removing and locking |
| `ekip.rs`, `hat.rs` | teams and direct calls: invite codes, GOS IDs, encrypted ringing |
| `ekip/sohbet.rs`, `parca.rs` | the team chat; sending voice messages and stickers piece by piece without a call |
| `chat.rs`, `gecmis.rs` | messages, file transfer and the encrypted chat history |
| `sesli.rs`, `cikartma.rs` | voice messages and sticker files |
| `temiz/` | takes the metadata out of pictures, videos, sound files and documents |
| `crypto.rs`, `keyring.rs` | from password to key, keys for each call, safety code |
| `kasa.rs` | the encrypted data file: export, import, deletion by overwriting |
| `tor.rs` | Ghost mode: Tor (Arti), hidden address, constant-rate traffic |
| `stun.rs` | finds the public address and the kind of NAT |
| `audio*.rs`, `pulse.rs` | microphone and speakers on Windows, Linux and Android |
| `jitter.rs`, `esnek.rs`, `plc.rs` | sorts late packets, stretches speech without changing its pitch, fills gaps |
| `dfn.rs`, `denoise.rs` | noise suppression (DeepFilterNet3) on our own inference code with 8-bit weights: same quality within 0.2 dB for a quarter of the CPU time |
| `yanki.rs`, `agc.rs` | echo cancellation (frequency-domain Kalman filter) and automatic gain |
| `codec.rs`, `resample.rs` | Opus and conversion between sample rates |
| `cue.rs`, `fon.rs` | app sounds and background music, all made in code |
| `portre.rs` | the pictures of the people in the call |
| `oncelik.rs`, `saat.rs` | priority for time-critical threads, a clock that keeps counting while the device sleeps |
| `main.rs` | the command-line version |

The **built-in PLC and FEC of `unsafe-libopus`** (an automatic C-to-Rust translation of libopus) **are buggy**: on a lost frame they threw the signal to full scale and caused pops in the speaker (measured). So both are turned off; packet redundancy at the application level and our own concealer in `src/plc.rs` are used instead.

### Voices: `src/voice/`, `src/rvc/`

| File | What it does |
|---|---|
| `voice/` | the voice effects: pitch detector, pitch shifter (TD-PSOLA), LPC vocoder, reverb and more |
| `ai.rs`, `aimodel.rs` | running AI voices; opening, checking and listing models |
| `beatrice.rs` | Beatrice 2 on the processor |
| `rvc/` | RVC v2 on the graphics card |

### Screen sharing: `src/video/`

| File | What it does |
|---|---|
| `capture.rs`, `gpu.rs`, `encoder.rs`, `pipeline.rs` | capturing, converting and encoding on Windows |
| `transport.rs` | chunks, paced sending, repeated requests, bit rate control |
| `loopback.rs`, `ses_win.rs` | computer sound without GOS itself |
| `anlik.rs`, `kayit.rs`, `pencere.rs` | screenshots, recordings, windows that can be shared |
| `linux/` | the same for Linux: GStreamer, X11, Wayland portal, PipeWire |
| `kamera.rs`, `kamera_win.rs`, `linux/kamera.rs` | the camera for video calls: opening it, choosing the size, encoding |
| `android.rs` | the screen and the camera of the phone |

### The app: `gui/`

| File | What it does |
|---|---|
| `ui/` | the interface; `i18n.js` holds the translations, `sohbet.js` the chats, `cikartma*.js` the stickers, `emoji/` the emojis, `izle.*` is the viewer window, `kamera.*` the video call |
| `src/lib.rs` | windows, notification area and the commands for the interface |
| `src/veri.rs`, `src/gecmis.rs` | the user's data file and chat history |
| `src/ekip.rs`, `src/yazisma.rs` | ringing window, contacts, messages, voice messages and stickers |
| `src/yayin.rs`, `src/halka.rs`, `src/sahne.rs` | screen sharing; hands frames to the viewer window (Windows) or draws them (Linux) |
| `src/kamera.rs`, `src/duvar.rs` | video calls: your camera and everyone's pictures; `duvar.rs` draws them on Linux |
| `src/anlik.rs`, `src/anlik_ayar.rs`, `src/kisayol_*.rs` | screenshots and recordings with their settings and shortcuts |
| `src/guncelle.rs`, `src/imza.rs`, `src/sponsor.rs` | updates, signature check, signed sponsor list |
| `src/aises.rs`, `src/destek.rs` | AI voices and the extra files for RVC |
| `src/otobaslat.rs`, `src/uyku.rs`, `src/cizim.rs` | starting with the system, suspending in the notification area, drawing on Linux without OpenGL |
| `src/kurulum.rs`, `kurulum/gos.nsi` | the installed copy and its installer |

### Android: `gui/android/`

| File | What it does |
|---|---|
| `Kopru.kt`, `gui/src/android.rs` | the bridge between Kotlin and Rust |
| `Hizmet.kt`, `Nabiz.kt` | background service, and the pulse that lets the phone sleep while waiting |
| `CagriActivity.kt`, `Bildirimler.kt` | incoming call screen and notifications |
| `Ekran.kt`, `EkranSes.kt`, `Kayit.kt` | capturing the screen and its sound, recording |
| `Goruntu.kt`, `IzleActivity.kt` | watching a shared screen |
| `Kamera.kt`, `KameraActivity.kt` | the phone's camera and the video call screen |
| `Ses.kt` | where the sound comes out: speaker, earpiece, headset |
| `derle.sh` | builds the APK |

### Tools: `araclar/`

| File | What it does |
|---|---|
| `fon_muzigi.py` | composes the background music |
| `gurultu_modeli.py` | converts the noise suppression model to GOS's own format (`src/dfn3ll.bin`) |
| `rvc*.py`, `rmvpenet.py` | prepare the networks for RVC |
| `emoji_listesi.py` | builds the emoji list and its names from Unicode's data |

`yamalar/rdrand` stands in for a small library that Arti uses. The original made GOS crash on phones with an old Linux kernel when someone created a Ghost room.

## <a id="sponsors"></a>The sponsor list

The app loads the sponsor list from this repository's `sponsorlar/` folder when you open the parchment (at most every 6 hours, never in Ghost mode), so sponsors can change without a new release. The list is signed with the same key as updates, and the app shows nothing that isn't signed; GitHub sees your IP address when the list is fetched. **For the maintainer:** edit `sponsorlar\liste.txt`, put the pictures in `sponsorlar\kaynak\` and run `.\sponsor.ps1`. It resizes the pictures, signs the list, updates the table on the start page and `SPONSORS.md`, and pushes after asking.

## <a id="licenses"></a>Licenses

GOS itself is released under the [MIT License](../LICENSE).

Third-party components have their own licenses; the licenses of the embedded DeepFilterNet3 noise suppression are in the [`lisanslar/`](../lisanslar) folder. The AI voice engine is a from-scratch implementation of the networks in Project Beatrice's MIT-licensed trainer (`lisanslar/Beatrice-Trainer-LICENSE-MIT.txt`). The RVC network is a rewrite of the one in the MIT-licensed RVC project; the optional RVC support contains ONNX Runtime and ContentVec (MIT), RMVPE (Apache-2.0) and Microsoft DirectML, on Linux the ONNX Runtime WebGPU plugin (MIT) instead (licenses in `lisanslar/` and in the download).

The emoji list and the names come from Unicode's data; its license is in [`gui/ui/emoji/LICENSE.txt`](../gui/ui/emoji/LICENSE.txt).
