<p align="center">
<a href="guide.md"><img src="img/lang/en-on.webp" width="94" alt="English"></a>
<a href="guide.tr.md"><img src="img/lang/tr.webp" width="94" alt="Türkçe"></a>
<a href="guide.de.md"><img src="img/lang/de.webp" width="94" alt="Deutsch"></a>
<a href="guide.ru.md"><img src="img/lang/ru.webp" width="94" alt="Русский"></a>
<a href="guide.zh.md"><img src="img/lang/zh.webp" width="94" alt="中文"></a>
</p>

<p align="center">
<a href="../README.md"><img src="img/logo.webp" width="104" alt="GOS"></a>
</p>

<h1 align="center">User guide</h1>

<p align="center">
Every feature step by step, with pictures.<br>In a hurry? Open GOS, type your name, choose <b>Normal</b>, enter the name and password you agreed on with your friends and press <b>Go to the meeting point</b>.
</p>

<p align="center">
<a href="../README.md">Overview</a> &nbsp;·&nbsp;
<b>User guide</b> &nbsp;·&nbsp;
<a href="technical.md">Technical details</a>
</p>

---

<p align="center">
<a href="#install">Installing</a> &nbsp;·&nbsp;
<a href="#first">First start</a> &nbsp;·&nbsp;
<a href="#rooms">Meeting Point and rooms</a> &nbsp;·&nbsp;
<a href="#teams">Teams</a> &nbsp;·&nbsp;
<a href="#direct">Direct calls</a> &nbsp;·&nbsp;
<a href="#video">Video calls</a> &nbsp;·&nbsp;
<a href="#chat">Chat</a> &nbsp;·&nbsp;
<a href="#screen">Screen sharing</a> &nbsp;·&nbsp;
<a href="#voices">Voices</a> &nbsp;·&nbsp;
<a href="#ghost">Ghost mode</a> &nbsp;·&nbsp;
<a href="#data">Your data</a> &nbsp;·&nbsp;
<a href="#code">Without a server</a> &nbsp;·&nbsp;
<a href="#trouble">When something doesn't work</a>
</p>

## <a id="install"></a>Installing

### Windows 10 and 11

**[GOS.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe)** is a single file and needs no installation. Put it in a folder of your own, for example `Documents\GOS`, and double-click it. GOS keeps its data right next to it.

**[GOS-Setup.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe)** installs the same app for your Windows account, without administrator rights. You get a Start menu entry, a desktop shortcut if you like, and an entry under *Installed apps* for removing it. If it finds a portable GOS, it offers to copy its data. Uninstalling keeps your data unless you choose otherwise.

- **"Windows protected your PC":** GOS isn't signed with a paid certificate, so Windows may warn you the first time. Click **More info → Run anyway**.
- **Firewall:** choose **Allow** when Windows asks. Calls can't connect otherwise.

### Linux (64-bit)

Download **[GOS-x86_64.AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage)**, make it executable and start it:

```bash
chmod +x GOS-x86_64.AppImage
./GOS-x86_64.AppImage
```

It updates itself like the Windows version. On Ubuntu, Debian and Linux Mint you can install the `.deb` from the [release page](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest) instead (`sudo apt install ./GOS_<version>_amd64.deb`); to update it, install the newer `.deb`. The tray icon needs AppIndicator support, on GNOME the extension "AppIndicator and KStatusNotifierItem Support". What is different about screen sharing is described [below](#linux).

### Android 9 or newer (64-bit ARM)

<p align="center">
<img src="img/en/android.webp" width="100%" alt="Five phones showing a call, the voice effects, the contacts, Ghost mode and the start screen">
</p>

Open the project page on your phone, download **[GOS.apk](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk)** and tap the file. Chrome says of every APK that it might be harmful and asks you to confirm. Android asks once whether your browser may install apps. Play Protect may warn you too, because GOS isn't in the Play Store.

Allow what GOS asks for at the first start, so that calls reach you on time:

- **Notifications.** Without them you only see calls while GOS is on the screen.
- **Battery use without restrictions.** Calls arrive on time, and GOS even needs less battery, because the phone can sleep while it waits.
- **Autostart,** on phones that have this setting (on Honor and Huawei it's called *App launch*). GOS takes you there.

A few things are different from the computer:

- To keep you reachable, GOS stays connected in the background, and Android shows a silent notification for that. After a restart, GOS connects by itself as soon as you unlock the phone. You can turn off both in the settings (*Stay connected in the background*, *Start when the phone starts*).
- Android asks for permission each time you share the phone's screen. The phone's sound can go along from Android 10 on, but some music and movie apps don't allow it.
- *Record the screen* is under the share button. For a screenshot, open the notification panel during a call and tap *Screenshot* in the call notification.
- Files from chats are in `Download/Ghost of 50cr4735`. The screenshots and recordings you send are in its subfolder `Kayıtlar`.
- In [video calls](#video), your camera only runs while GOS is on the screen. Android asks for the camera permission the first time you use it.
- RVC voices need a computer. The other voices work on the phone too.
- Uninstalling deletes your data. [Export it](#data) first.

### Updates

When GOS opens, it asks GitHub whether there is a newer version and shows a notice at the top. *Update* downloads and installs it, *Later* hides the notice until the next start. If you are in a call, the restart waits until it's over. GOS only installs files that carry the developer's signature ([how that works](technical.md#releases)). On the phone it checks the signature and opens the download in your browser; tap the downloaded `GOS.apk` and confirm the update. Your messages and settings stay.

This question goes straight to GitHub, so GitHub can see your IP address. If you don't want that, turn off *Check for updates at startup* in the settings and press *Check for updates* whenever it suits you.

## <a id="first"></a>First start

<p align="center">
<img src="img/en/w-start.webp" width="270" alt="The start screen with name, picture, language and the Continue button">
<img src="img/en/w-mode.webp" width="270" alt="The mode selection: Normal in green on the left, Ghost in red on the right">
<img src="img/en/w-settings.webp" width="270" alt="The settings with switches for sounds, music, updates and direct calls and the F12 and F10 shortcuts">
</p>

1. **Type your name.** Click the circle next to it to choose a picture. The people in your calls and teams see both, and so does anyone you message or call directly. Your device makes the picture smaller first and removes hidden details such as where a photo was taken.
2. **Choose your language** and press **Continue**.
3. **Choose your mode:** *Normal* for speed and quality, *Ghost* for [privacy](#ghost). To meet, everyone has to choose the same mode. Clicking the mode's logo at the top explains how it works, and **← Back** brings you back to this choice.

The gear at the top left opens the **settings**: sounds and music, updates, direct calls, shortcuts, [screenshots and recordings](#shots), [your camera](#video), [chat history](#history) and [your data](#data).

**Closing the window doesn't end GOS.** It stays next to the clock as an icon (under the **^** arrow if Windows hides it), your friends can still reach you, and a call simply goes on. Click the icon to bring the window back. Right-click it and choose **Quit** to end GOS.

**GOS starts together with Windows,** without a window, so that your team can ring you. If you don't want that, turn off *Start with Windows* in the settings (on Linux: *Start when I log in*).

| Key | What it does |
|---|---|
| **M** | microphone off and on |
| **+** and **−** | volume |
| **E**, **Shift+E** | next or previous voice effect |
| **F12** | screenshot |
| **F10** | start and stop a screen recording |

F12 and F10 also work while a game is in front. You can choose other keys in the settings.

## <a id="rooms"></a>Meeting Point and rooms

<p align="center">
<img src="img/en/w-room.webp" width="400" alt="The Meeting Point tab with name, password and the button Go to the meeting point">
<img src="img/en/w-create.webp" width="400" alt="The Create Room tab with room name, room password and the buttons Create room and Join room">
</p>

There are two ways to meet under a name and a password, both for up to 8 people:

| | Meeting Point | Create Room |
|---|---|---|
| **How it starts** | everyone enters the same name and password and presses **Go to the meeting point** | one person presses **Create room**, the others press **Join room** |
| **How long it lasts** | as long as anyone is there | as long as its creator is there |
| **Who is in charge** | nobody, everyone is equal | the creator can mute someone for everyone, remove them and lock the room |
| **Older versions** | join as before; there it's called *Room* | everyone needs version 2.7.0 or newer |

1. Open **Meeting Point** or **Create Room** and enter a name and a password. The dice button makes up long random ones. **Copy invite text** copies both, ready to be sent to your friends.
2. Go in. The list shows who is connected and with how much delay. A green ring marks whoever is speaking.
3. Everyone has a volume slider. It only changes what you hear yourself, and GOS remembers where you left it.

<p align="center">
<img src="img/en/w-call.webp" width="400" alt="A call at a meeting point with five people, their delays and volume sliders, and a shared screen to watch">
<img src="img/en/w-powers.webp" width="400" alt="A created room as its creator sees it: under one person the buttons Mute for everyone and Remove, below the list Lock room">
</p>

**If you created the room,** the arrow next to each person opens two buttons, and a third one is below the list:

- **Mute for everyone:** nobody hears this person until you press **Unmute**. They are told that they have been muted.
- **Remove:** the call ends for this person right away. They know the password and could come back, so GOS offers to lock the room at the same time.
- **Lock room:** whoever is inside stays, and newcomers wait at the door until you press **Unlock room**.

When you leave, the room closes for everyone. If you create it again, the others reconnect by themselves.

**If a room with the same name and password already exists,** GOS doesn't open a second one and tells you so; press **Join room** to get in. If two were opened at the same moment anyway, the empty one closes by itself. If there are people in both, both stay open.

Good to know:

- Someone who types a different password ends up somewhere else, and you don't notice anything of each other. A meeting point and a created room are separate too, even with the same name and password.
- If two people can't connect directly, someone else in the room passes their sound on. The list then says *via* and that person's name.
- Headphones give the cleanest sound. If someone uses speakers, echo cancellation removes what GOS plays through them.
- Under *Audio settings* you can change the microphone, headphones, quality, noise suppression, echo cancellation and automatic gain, even in the middle of a call.
- **Safety code:** on the computer, hover over a person; on the phone, tap them. You will see 12 digits. Read them out to each other. If they match, nobody is sitting between you.

## <a id="teams"></a>Teams

<p align="center">
<img src="img/en/w-team.webp" width="400" alt="A team with its members, who is online, and the buttons Ring and Ring everyone">
</p>

A team is a fixed group of up to 8 people who can ring each other without a room name and password.

1. In Normal mode, open **Team**, type a name under *New team's name* and press **Create**.
2. Press **Copy invite code** and send the code to your friends. They paste it under *Invite code* and press **Join**. They only need to do this once. You can be in up to 5 teams.
3. Click a team to see who is online, in another call or offline. **Ring** calls one person, **Ring everyone** the whole team. You enter the team's call right away and wait there.
4. Your friends hear the ringtone for 30 seconds and see a small window in the corner, which leaves the keyboard to their game. **Answer** brings them to you. If they decline, you see *Busy*. If nobody answers, they find a missed call.

- With *Do not disturb* nothing rings, and calls are listed as missed.
- Anyone who has the invite code can join, and members can't be removed. If the code gets into the wrong hands, create a new team.
- There are no teams in Ghost mode. You appear offline there.

### <a id="teamchat"></a>Team chat

<p align="center">
<img src="img/en/w-teamchat.webp" width="400" alt="The team chat with reactions, a voice message and a sticker">
</p>

You don't have to be in a call to write to each other. Click the team and open **Team chat**: everyone in the team sees what you write, in a call or not. Whoever has GOS closed at the moment reads it after opening it.

- You can send text, emojis, [voice messages, stickers and reactions](#stickers). **Files and pictures** need a call and only go to the people in it.
- The **Chat** tab in a team call is the same chat.
- New messages show a notification. The **bell** at the top of the chat mutes them for this team.
- **Someone who joins the team later** may also see the last messages written before that.
- **Versions older than 2.8.0** don't show the team chat. The top of the chat says who needs to update.
- The messages travel through the meeting servers, but encrypted so that only your team can open them ([details](technical.md#teamchat)).

## <a id="direct"></a>Direct calls

<p align="center">
<img src="img/en/w-direct.webp" width="400" alt="The Direct tab with your GOS ID, the field for the ID to call and your contacts">
<img src="img/en/w-message.webp" width="400" alt="A conversation with a contact: text, a reaction, a delivered voice message and a sticker">
</p>

<p align="center">
<img src="img/en/w-ring.webp" width="330" alt="The small window that appears when someone calls, with Answer and Decline">
</p>

Your **GOS ID** works like a phone number, for example `GH5T-2K7M-R4PX-9CVB`. Your device makes it up the first time you open GOS.

1. In Normal mode, open **Direct** and copy your ID. Give it only to people you trust, because anyone who knows it can call you.
2. Enter the other person's ID and press **Call** or [**Video call**](#video).
3. It rings on their side, with your name and picture. If they decline, you see *Declined your call*. After 30 seconds without an answer, they find a missed call.

- **Contacts:** *+ Add contact* saves an ID under any name you like. That name also appears when this person calls you.
- **Messages:** you can write to someone without calling, or send a [voice message or a sticker](#stickers). The message waits on your device until both of you have GOS open, and then shows *✓ delivered*. It is never stored on a server.
- **Recent calls** lists the last 30 calls.
- **Being reachable:** until you copy your ID or call someone for the first time, GOS doesn't connect to the meeting servers for direct calls. From then on it stays connected so that it can ring. If you don't want that, turn off *Receive direct calls* in the settings. You can still call others.

## <a id="video"></a>Video calls

<p align="center">
<img src="img/en/w-video.webp" width="780" alt="The video call window with four people, a green frame around whoever is speaking, and buttons for microphone, camera, switching cameras, full screen and hanging up">
</p>

1. **To call someone,** press **Video call** under *Direct*. The other person sees that it's a video call and answers **With camera** or **Without camera**.
2. **During any call** (meeting point, room, team or direct call), the camera button next to the microphone turns your camera on. The others get a notice, and **View** opens the pictures.
3. The pictures are in a window of their own. There you can also turn your microphone and camera off and on, switch cameras and go to full screen with **F** or a double-click. With two of you, your own picture sits in the corner. With more people everyone gets a tile, and a green frame marks whoever is speaking.

<p align="center">
<img src="img/en/w-video-ring.webp" width="330" alt="The small window for an incoming video call with the choices With camera, Without camera and Decline">
</p>

Good to know:

- **Your camera only runs when you turn it on.** Closing the window turns it off, and the conversation goes on.
- **Quality:** as much as your camera, your line and your graphics card can manage, up to 1080p at 60 FPS. There is no server in between, so your picture is sent to each viewer separately and gets smaller when there are many. The upload is at most 6 Mbps for one viewer, 3 Mbps each for two, 1.8 Mbps each for three, and 0.7–1 Mbps each for more. If you want less, lower *Highest quality of my camera* under *Settings → Video calls*.
- **Your voice comes first:** when the line gets tight, the picture shrinks, not the conversation.
- **Both sides need version 2.7.0 or newer.** On an older version, it rings as a voice call and shows no picture. For 1080p you both need 2.8.0; versions 2.7 are sent up to 720p at 30 FPS.
- **No direct connection, no picture.** The sound still gets through.
- **On the phone,** your camera pauses when you switch to another app or the screen locks, and turns on again by itself when you come back. The sound never stops.
- **In Ghost mode** the picture is small, and GOS asks before your camera turns on ([here's why](#ghost)).

## <a id="chat"></a>Chat and files

<p align="center">
<img src="img/en/w-chat.webp" width="400" alt="The chat in a call with a picture, a video being downloaded and a message field">
<img src="img/en/w-history.webp" width="400" alt="The chat history with three saved conversations">
</p>

- **Enter** sends, **Shift+Enter** starts a new line. As soon as your message has arrived, you see *✓ delivered*.
- **Who wrote it:** next to the messages you see the author's picture, or their initials if they don't have one. Team chats, direct messages and the history show it too. In direct messages you both need version 2.9.0 or newer for this.
- **Sending files:** use the paper clip, drag files into the window or paste a picture with **Ctrl+V**. Each file can be up to 8 GB.
- **Receiving files:** pictures up to 25 MB appear on their own. For everything else, you decide by pressing *Download*. Files are saved in `Downloads\Ghost of 50cr4735`.
- **Safety:** a file is only saved if it arrived undamaged. Programs (`.exe`, `.bat` and so on) aren't opened from the chat, only shown in their folder.

### <a id="stickers"></a>Voice messages, emojis and stickers

<p align="center">
<img src="img/en/w-stickers.webp" width="400" alt="The sticker panel with your own stickers on top and the GOS stickers below">
<img src="img/en/w-maker.webp" width="400" alt="Making a sticker from a picture: shape, zoom, text and sound">
</p>

These work the same way in the chat of a call, in the team chat and when you write to your contacts.

- **Voice message:** while the text box is empty, press the microphone on the right and speak, then send it or listen to it first. If you hold the button, it is sent when you let go, and sliding to the left deletes it. A message can be up to 5 minutes long. Noise suppression and your voice effect apply here too. During a call, the others don't hear you while you record.
- **Listening:** click anywhere on the line to jump there, and play at 1×, 1.5× or 2× speed.
- **Emojis:** the smiley button opens all of them; type a name to search.
- **Reacting:** on the computer, move the mouse over a message and press the smiley, or right-click the message; on the phone, hold the message. Everyone has one reaction per message, and pressing the same emoji again takes it back.
- **Stickers:** GOS comes with its own ghosts, some of them with sound. With **Make a sticker** you create your own from a picture, a GIF or up to 6 seconds of a video: square, round or in full, with text and sound if you like. The sound can come from the video, from a sound file or from your microphone.
- **If you like a sticker** someone sent, keep it with *Add to my stickers* in the message's menu.
- The other person needs **version 2.8.0 or newer** too. Older versions don't show voice messages and the stickers you made properly.

### <a id="metadata"></a>Removing file metadata

Photos, videos and documents often carry details you don't notice: where, when and with which phone a photo was taken, or who wrote a document. While **Remove file metadata** above the message field is on, GOS takes them out on your own device before the file is sent. In Normal mode it's off at first and GOS remembers your choice. In Ghost mode it's on every time you start.

- **What can be cleaned:** pictures (JPG, PNG, GIF, WebP, HEIC, AVIF, BMP), video and sound (MP4, MOV, MKV, WebM, AVI, MP3, M4A, FLAC, OGG, WAV), PDF, Word, Excel, PowerPoint and OpenDocument files, and plain text files.
- **The quality stays the same,** because pictures and sound aren't compressed again. Your own file isn't touched, only the copy that is sent.
- **The file name changes too:** phones name photos and videos after the moment they were taken, so the copy gets a neutral name such as *image-3f9c.jpg*. Documents keep their name.
- **What was removed** is shown below the file you sent.
- **If a file type can't be cleaned** (such as zip files, programs and old Office documents), GOS asks first. You decide whether to send it as it is or not at all.
- **Everything you can see in the file stays,** for example a street sign in a photo or a name in a document.

### <a id="history"></a>Chat history

**Your chat history** stays on your device, encrypted. It's on by default. In the settings you choose which chats are kept (rooms, teams, direct calls, code connections), whether files are kept too, and whether old messages are deleted after 7, 30 or 90 days. **Open history** lets you read conversations, save files again and delete whatever you like.

Ghost chats are never saved. But everyone decides for themselves: others in a call may keep the chat on their own device, and GOS doesn't announce it.

## <a id="screen"></a>Screen sharing

<p align="center">
<img src="img/en/w-viewer.webp" width="780" alt="The viewer window showing a racing game that someone is sharing at 120 FPS">
</p>

1. During a call, press **Share your screen**. Choose a screen or a single window, then the resolution, frame rate and compression, and whether the computer's sound goes along. **Start sharing** gets it going.
2. The others see a notice with a **Watch** button, and the picture opens in a window of its own. A double-click or **F** makes it full screen, **M** mutes the stream, and a slider sets its volume.
3. **View your stream** shows you what the others see.

<p align="center">
<img src="img/en/w-share.webp" width="400" alt="The sharing options: what to share, resolution, frame rate, compression and computer audio">
</p>

This is the most upload that one viewer needs:

| | 30 FPS | 60 FPS | 120 FPS |
|---|---|---|---|
| **720p** | 3 Mbps | 4.5 Mbps | 7 Mbps |
| **1080p** | 6 Mbps | 9 Mbps | 14 Mbps |
| **2K** (1440p) | 10 Mbps | 16 Mbps | 25 Mbps |
| **4K** (2160p) | 18 Mbps | 28 Mbps | 45 Mbps |

- **Several viewers add up,** because there is no server in between: 1080p at 60 FPS for 3 people takes about 27 Mbps. If your connection can't keep up, GOS lowers the quality by itself and raises it again later. Your voice always goes first.
- **Resolution and frame rate** can't be higher than your own screen's. Only viewers with a 120 Hz or faster screen see the difference at 120 FPS.
- **Compression:** H.264 works everywhere. HEVC and AV1 need about 25% less upload for the same picture, but your graphics card has to be able to encode them (AV1: NVIDIA RTX 40, AMD RX 7000, Intel Arc or Core Ultra and newer). For HEVC, your viewers' devices have to support it too.
- **A single window:** the others see only this window and hear only this program. Your desktop and your notifications stay private. If you minimize the window, its picture freezes.
- **Computer sound** includes games, videos and music, but never the voices from the call.
- **No direct connection, no picture:** if a viewer can only reach you through someone else in the room, voice and chat still work, but the picture doesn't.

### <a id="shots"></a>Screenshots and recordings

<p align="center">
<img src="img/en/w-capture.webp" width="400" alt="The settings for screenshots, video recordings and the camera: resolution, file type, frame rate and quality">
</p>

During a call, **F12** takes a screenshot, and **F10** starts and stops a recording: MP4, with the computer's sound but without the voices from the call. A small window in the corner then sends the result to the chat or deletes it. If you don't choose anything, it's deleted.

You choose the quality in the *settings*. For a **screenshot**, that is the resolution (from your screen's own down to 720p) and the file type: lossless PNG or a smaller JPEG. For a **recording**, it is the resolution (from your screen's own down to 480p), 60 or 30 FPS, the quality and whether the sound is recorded. It is set to 1080p at 60 FPS at first; below, you can read how much space one minute takes at most.

What you send is also kept in the `Kayıtlar` folder next to `GOS.exe`. If GOS can't write there, it's under *Pictures* or *Videos*. In Ghost mode it's deleted after the call.

### <a id="linux"></a>Screen sharing on Linux

Sharing, watching, sound, screenshots and recordings work like on Windows, and you can watch each other across systems. These are the differences:

- **X11:** you choose a screen or window in GOS itself.
- **Wayland:** apps can't see your screens there, so your desktop asks in its own window what to share. This needs `xdg-desktop-portal` with PipeWire, which GNOME, KDE Plasma and wlroots desktops have.
- **Sending:** the graphics card does the work if GStreamer offers VA-API (Intel, AMD) or NVENC (NVIDIA), otherwise the processor does. 1080p at 60 FPS then keeps about one processor core busy, so choose a lower quality on weaker computers. With a recent NVIDIA driver, prefer the `.deb`, because the GStreamer inside the AppImage is too old for its NVENC.
- **Watching:** H.264 always works with the AppImage. If the `.deb` shows no picture, install `gstreamer1.0-libav`. AV1 needs the `vaav1dec` or `dav1ddec` decoder.
- **Computer sound** needs PulseAudio or PipeWire. Every common desktop has one of them.
- **F12 and F10** work everywhere on X11. Wayland needs a desktop with global shortcuts (KDE Plasma, GNOME 48 or newer, Hyprland), otherwise they only work while a GOS window is in front.
- **Your own stream:** if you view it while sharing the whole screen, you see a picture within a picture, because Linux can't leave a window out.

## <a id="voices"></a>Voices

<p align="center">
<img src="img/en/w-effects.webp" width="400" alt="The list of voice effects with the AI voices below it">
<img src="img/en/w-sound.webp" width="400" alt="The audio settings: microphone, headphones, quality, noise suppression, echo cancellation and automatic gain">
</p>

Open **Voice effect** and click a voice, before or during a call. **Test my voice** plays your voice back to you with the effect (wear headphones for this). During a call, **E** switches to the next one. The effect is applied on your own device, so your friends don't need anything special to hear it.

| Voice | How it sounds |
|---|---|
| 🎙️ **Original** | your own voice, unchanged |
| 👩 **Woman** | a woman's voice, whoever is speaking |
| 👨 **Man** | a man's voice, whoever is speaking |
| 🐿️ **Chipmunk** | tiny and high, straight out of a cartoon |
| 🗿 **Giant** | deep and huge, in a wide hall |
| 😈 **Demon** | two growling layers with a dark echo |
| 🦾 **Cyborg** | you and a machine, speaking in step |
| 🤖 **Robot** | the classic talking robot |
| 👽 **Alien** | high and wobbly, from another planet |
| 👻 **Phantom** | a whisper with a trembling shadow |
| 📻 **Walkie-talkie** | crackling radio with a "kssht" at the end |
| 🏔️ **Cave** | your words bouncing off the rocks |
| 👾 **8-bit** | an old games console that sings what you say |
| 🎛️ **Custom** | you set pitch and timbre yourself |

**AI voices** turn your voice into the voice of a model, while your words and the way you say them stay. GOS comes without any model and never downloads one on its own.

- **Beatrice 2** runs on the processor, adds about 30 ms of delay and works on the phone too. *Project Beatrice* leads you to the official voice Tsukuyomi-chan: accept its terms on the [official page](https://prj-beatrice.com/2.0.0-rc.0-official-model-1-terms.html), download the `.zip` and choose it in GOS. With *+ Add model* you can add models of your own (Beatrice 2 **2.0.0-rc**, as `.zip` or `.toml`).
- **RVC v2** runs on the graphics card and adds about 150 ms, on some cards up to 300 ms. *Install RVC support* downloads the extra files it needs once (281 MB, on Linux 302 MB). Then add a model with pitch (`.pth` or `.zip`). *AI LAB Türkiye* leads to that community's [model page](https://huggingface.co/ailabturkiye/models). On Linux you also need a Vulkan driver: the NVIDIA driver includes one, for AMD and Intel it's `mesa-vulkan-drivers`.
- **Your real voice doesn't slip out:** while a voice is loading or can't be opened, GOS sends silence.
- **Every model has its own terms of use,** and following them is up to you. Don't use a real person's voice without their permission.

## <a id="ghost"></a>Ghost mode

<p align="center">
<img src="img/en/w-ghost-room.webp" width="400" alt="The Ghost screen with the buttons Create room and Join room">
<img src="img/en/w-ghost-call.webp" width="400" alt="A Ghost room: everyone is connected through Tor, with the safety code next to each person">
</p>

In Ghost mode everything goes through the Tor network. The people you talk to don't learn your IP address, and your internet provider doesn't learn who you talk to.

1. Everyone chooses **Ghost** and enters the same room name and password. Send them to your friends over a secure channel.
2. **One person** presses **Create room**, the others press **Join room**. The room exists as long as that person stays online. If they leave and come back, the others reconnect by themselves.
3. The first connection can take 10 to 60 seconds. The room card shows how far Tor has got.

What is different from Normal mode:

- **Only rooms:** there are no teams and no direct calls. Ghost rooms and normal rooms are separate, even with the same name and password.
- **Nothing is saved:** no room name, no volumes, no chat. Received files are kept in a temporary folder and deleted after the call. If you want to keep one, copy it somewhere else during the call.
- **The person who created the room** can mute people, remove them and lock the room, just like in [rooms created in Normal mode](#rooms).
- **More delay, less picture:** sound needs about 300–700 ms there and back. Screens are shared at up to 720p and 30 FPS, cameras at up to 360p and 15 FPS.
- **GOS asks before your camera turns on:** your address stays hidden, but your face and the place around you don't. The voice effect doesn't hide your picture.
- **[Remove file metadata](#metadata)** is on every time you start.
- **The [safety code](#rooms)** is shown right next to each person.
- **Steady data use:** GOS sends the same amount of data all the time, so nobody can tell from outside when you are talking. That takes about 200 MB per hour in total, and for the person who created the room that much for everyone who joined. Sharing your screen, sending files and using the camera add to it. Keep an eye on this with mobile data.

### What Ghost can't do

- **Your voice, what you write, your screen and your camera can still give you away.** Tor only hides your network address.
- **The people in the room hear everything.** Only invite people you trust.
- **Some networks block Tor,** for example at school, at work or in some countries. Bridges aren't supported yet.
- **The beginning and end of a call can be seen** by someone who watches your connection, but not who you are talking to. A very powerful observer who can watch both sides at once could try to match the times.
- **Files opened outside GOS leave traces,** for example in Windows' list of recent files.
- **A compromised device** (malware, someone recording your screen) can't be protected by any mode.
- **Before you choose a mode,** GOS may already have been online: it asks GitHub for updates, and if you are in a team or have given out your GOS ID, it connects to the meeting servers. If nobody should see that, turn off *Check for updates at startup* and *Receive direct calls*, and don't join a team on this device.

How Ghost mode works inside is described in the [technical details](technical.md#ghost).

## <a id="data"></a>Your data

<p align="center">
<img src="img/en/w-export.webp" width="400" alt="Exporting your data with a password">
<img src="img/en/w-destroy.webp" width="400" alt="The Destroy Your Existence window, which lists what will be deleted">
</p>

Your name, picture, settings, teams, contacts and keys are in one encrypted file called `GOS-data.gos`. It's in the same folder as `GOS.exe`, or in `%LOCALAPPDATA%\com.mokoko.app` if GOS can't write there. On Linux it's in `~/.local/share/com.mokoko.app`. *Settings → Your data* shows the exact place.

Copying this file to another computer isn't enough, because it can only be opened with your account on this device. Use these instead:

- **Export** puts everything into one file with a password, together with your chat history if you like. This file **is your identity**: anyone who has it and the password can act as you. If you forget the password, nobody can open it.
- **Import** replaces the data on this device with the contents of such a file and restarts GOS. A wrong password changes nothing. Don't use the same identity on two devices at the same time.
- **Destroy Your Existence** asks you to type a word, leaves your teams and then erases the data file, the keys and the chat history beyond recovery. If you like, the AI voices and the files from chats go too.

GOS can't erase what is out of its reach: backups you exported, copies made by Windows or a cloud service, and what your friends saved. In Ghost mode it doesn't contact any server either, so your teams keep listing you as offline. Switch to Normal first if they should see that you have left.

## <a id="code"></a>Without any server

Two people can also connect without the meeting servers, for example if a network blocks them:

1. In Normal mode, open **Direct** and then **Serverless connection (with IP code)** at the bottom.
2. Send each other your connection codes (**Copy code**). A code contains an IP address, so only give yours to people you trust.
3. On both sides, enter the friend's code and the same **shared password** and press **Connect**.

Your code can change when you restart GOS. In that case, send the new one.

## <a id="trouble"></a>When something doesn't work

### You can't connect

| What you see | What helps |
|---|---|
| Nobody appears | Check that everyone chose the same mode and the same tab (*Meeting Point* or *Create Room*) and typed the same name and password. A single different letter leads somewhere else. |
| *"Room not found"* | The person who creates the room isn't there yet or has left. You connect by yourself as soon as they are back. |
| It doesn't work at school, at work or in a hotel | These networks often block the meeting servers (TCP port 1883). Try another network or [connect without a server](#code). |
| You see each other, but the connection doesn't come about | Allow GOS in the firewall. Mobile networks often block direct connections, so try Wi-Fi. A third person in the room can pass the sound on. |
| *"Your network is difficult (symmetric NAT)"* | It often works anyway if your friend's network is suitable. The last resort is port forwarding. |

**Port forwarding:** in your router's settings (usually at `192.168.1.1`), forward UDP port **5000** to your computer. When you [connect without a server](#code), your friend then enters the IP address from your code with `:5000` at the end, for example `203.0.113.24:5000`. You enter their code as usual.

### Something sounds wrong

| What you hear | What helps |
|---|---|
| Someone is too quiet | *Automatic gain* works on the device of the person speaking, so they should turn it on and raise their microphone in Windows under *Settings → System → Sound → Input*. You can also turn up their slider. |
| You hear yourself | The other person's speakers reach their microphone. They should turn on *Echo cancellation* or wear headphones. GOS only removes its own sound, not that of a game. |

### Calls don't ring

| What happens | What helps |
|---|---|
| Your friends can't ring you | GOS has to be running, but the icon next to the clock is enough. On the phone, allow notifications and battery use without restrictions. |
| You hear the ringtone but see no window | A game in exclusive full screen can cover it. Set the game to a borderless window. |
| Someone looks online but isn't | After a power cut it takes up to 2.5 minutes until others notice, for a phone waiting in the background up to 9 minutes. |

### There is no picture in a video call

| What happens | What helps |
|---|---|
| *"Another program is using the camera"* | Close the program or browser tab that uses it and try again. |
| *"Windows is blocking the camera"* | In Windows, open *Settings → Privacy & security → Camera* and allow camera access, also for desktop apps. |
| Your friend's camera is on, but you don't see them | Both of you need version 2.7.0 or newer. If the list says *via* and a name, there is no direct connection and only the sound gets through. |
| Linux doesn't find your camera | GOS opens cameras through V4L2 (such as `/dev/video0`). Some new laptop cameras that only work with libcamera aren't supported. |

### Screen sharing causes trouble

| What happens | What helps |
|---|---|
| Sharing doesn't start on Windows | It needs a graphics card that can encode H.264. Intel, NVIDIA and AMD cards from about the last 10 years can. |
| A viewer sees no picture | Choose H.264 as the compression. For HEVC, Windows may need the free "HEVC Video Extensions" from the Microsoft Store. |
| The picture stutters at 4K and 120 FPS | Not every graphics card can decode that much. Choose 60 FPS. |

Still stuck? [Open an issue](https://github.com/50cr4735/ghost-of-50cr4735/issues) and tell us what you see.
