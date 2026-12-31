<p align="center">
<a href="README.md"><img src="docs/img/lang/en.webp" width="94" alt="English"></a>
<a href="README.tr.md"><img src="docs/img/lang/tr.webp" width="94" alt="Türkçe"></a>
<a href="README.de.md"><img src="docs/img/lang/de.webp" width="94" alt="Deutsch"></a>
<a href="README.ru.md"><img src="docs/img/lang/ru.webp" width="94" alt="Русский"></a>
<a href="README.zh.md"><img src="docs/img/lang/zh-on.webp" width="94" alt="中文"></a>
</p>

<p align="center">
<a href="#download"><picture>
<source media="(prefers-reduced-motion: reduce)" srcset="docs/img/hero-still.webp">
<img src="docs/img/hero.webp" width="100%" alt="动画：石雕胸像化作 50cr4735 的幽灵，一道声波从画面中穿过">
</picture></a>
</p>

<h1 align="center">通话、聊天、共享屏幕，<br>只有你们知道。</h1>

<p align="center">
<b>GOS</b>（Ghost of 50cr4735）是一款免费开源的应用，用于语音和视频通话、聊天和屏幕共享。<br>声音、视频、文件和屏幕内容经过端到端加密，在你们的设备之间直接传输。<br><b>无需账号，没有广告，也没有我们自己的服务器。</b>
</p>

<p align="center">
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe"><img src="docs/img/btn-windows.webp" width="200" alt="下载 Windows 10/11 版（GOS.exe，无需安装）"></a>
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe"><img src="docs/img/btn-setup.webp" width="200" alt="下载 Windows 安装程序（GOS-Setup.exe）"></a>
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage"><img src="docs/img/btn-linux.webp" width="200" alt="下载 Linux 版（AppImage）"></a>
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk"><img src="docs/img/btn-android.webp" width="200" alt="下载 Android 9 及以上版本（GOS.apk）"></a>
</p>

<p align="center">
<sub>免费开源（MIT） &nbsp;·&nbsp; <a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest">.deb 安装包与所有版本</a> &nbsp;·&nbsp; <a href="#download">首次启动时会看到什么</a></sub>
</p>

<p align="center">
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest"><img src="https://img.shields.io/github/v/release/50cr4735/ghost-of-50cr4735?style=flat-square&label=%E7%89%88%E6%9C%AC&labelColor=0b1f1c&color=12b8a6" alt="版本"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/%E8%AE%B8%E5%8F%AF%E8%AF%81-MIT-2f8f6b?style=flat-square&labelColor=0b1f1c" alt="许可证: MIT"></a>
<a href="#how"><img src="https://img.shields.io/badge/%E5%8A%A0%E5%AF%86-%E7%AB%AF%E5%88%B0%E7%AB%AF-1c7ed6?style=flat-square&labelColor=0b1f1c" alt="加密: 端到端"></a>
<a href="docs/technical.zh.md#architecture"><img src="https://img.shields.io/badge/%E7%BC%96%E5%86%99%E8%AF%AD%E8%A8%80-Rust-b7410e?style=flat-square&labelColor=0b1f1c&logo=rust" alt="编写语言: Rust"></a>
<a href="#faq"><img src="https://img.shields.io/badge/%E8%B4%A6%E5%8F%B7%20%C2%B7%20%E5%B9%BF%E5%91%8A-%E6%97%A0-c92a2a?style=flat-square&labelColor=0b1f1c" alt="账号 · 广告: 无"></a>
</p>

<p align="center">
<a href="#rooms">房间</a> ·
<a href="#calls">呼叫</a> ·
<a href="#video">视频通话</a> ·
<a href="#screen">屏幕共享</a> ·
<a href="#chat">聊天</a> ·
<a href="#voices">变声</a> ·
<a href="#ghost">Ghost 模式</a> ·
<a href="#android">Android</a> ·
<a href="#data">你的数据</a> ·
<a href="#download">下载</a> ·
<a href="#faq">常见问题</a>
</p>

<p align="center">
<a href="docs/img/zh/showcase.webp"><picture>
<source media="(prefers-reduced-motion: reduce)" srcset="docs/img/zh/showcase-still.webp">
<img src="docs/img/zh/showcase.webp" width="100%" alt="GOS 使用画面：五人房间通话、共享屏幕中的赛车游戏、手机上的聊天，以及一个来电">
</picture></a>
</p>

<p align="center">
<img src="docs/img/zh/numbers.webp" width="100%" alt="GOS 的数字：房间最多 8 人，屏幕共享最高 4K 120 FPS，文件最大 8 GB，14 种变声效果，Ghost 模式经过 6 个 Tor 节点，0 个账号和广告">
</p>

<h2 align="center"><a id="start"></a>一分钟就能用上</h2>

<p align="center">
不用注册，不要手机号，也不要邮箱。打开 GOS，输入名字，选好模式，然后用你和朋友约好的名称和密码碰头。
</p>

<p align="center">
<img src="docs/img/zh/steps.webp" width="100%" alt="三步：输入名字、选择模式、和朋友碰头">
</p>

<h2 align="center"><a id="rooms"></a>集合点、房间与团队</h2>

<p align="center">
用同一个名称和密码，最多 <b>8 人</b>可以聚在一起。在<b>集合点</b>人人平等，而用<b>创建房间</b>开的房间由你管理。也可以建一个<b>团队</b>：邀请码只需分享一次，之后就能看到谁在线，点一下就能互相呼叫。
</p>

<p align="center">
<img src="docs/img/zh/rooms.webp" width="100%" alt="左边是团队列表，右边是由创建者管理的房间，带有“对所有人静音”和“移出房间”按钮；前面是一位队友的来电">
</p>

- **你的房间你做主**：可以将某人对所有人静音、移出房间，或者锁定房间。
- **一次呼叫整个团队**。即使 GOS 只待在通知区域，也照样会响铃。
- **团队聊天随时可用**：不管在不在通话中，谁都可以发言。没打开 GOS 的人，打开后就能看到。
- **每个人都有单独的音量滑块**，GOS 会记住你的设置。
- **有两个人无法直接连接**？房间里的其他成员会自动帮忙转发声音。

<h2 align="center"><a id="calls"></a>直接呼叫</h2>

<p align="center">
每个人都有一个 <b>GOS ID</b>，用起来就像电话号码。把你的 ID 告诉信任的人，用自己喜欢的名字保存他们的 ID，之后点一下就能呼叫或发消息。
</p>

<p align="center">
<img src="docs/img/zh/calls.webp" width="100%" alt="你的 GOS ID 和联系人、手机上的来电，以及与联系人的聊天">
</p>

- **像电话一样响铃**。电脑上会在角落弹出小窗口，不会抢走游戏的键盘；在 Android 上，锁屏时也能看到来电。
- **消息会等着你们**。无论是文字、语音消息还是贴纸，只要双方都打开了 GOS，就会送达。
- **勿扰模式**下不会响铃，未接来电会列在列表里。

<h2 align="center"><a id="video"></a>视频通话</h2>

<p align="center">
打开摄像头，让朋友看到你：直接呼叫、房间或团队里都可以，通话到一半也行。画面和声音一样经过端到端加密，直接传给对方。
</p>

<p align="center">
<img src="docs/img/zh/video.webp" width="100%" alt="四个人的视频通话窗口，旁边是手机上的一对一视频通话">
</p>

- **开不开摄像头都能接听**：收到视频通话时由你选择。你不愿意，摄像头就不会打开。
- **最高 1080p 60 FPS**。网络变差或人数增加时，画面会自动缩小，不影响通话。
- **电脑和手机都能用**：点一下就能切换前后摄像头，也可以全屏观看。

<h2 align="center"><a id="screen"></a>屏幕共享</h2>

<p align="center">
共享整个屏幕或单个窗口，最高 <b>4K 120 FPS</b>，还可以带上电脑的声音。编码由显卡的视频编码器完成，处理器留给游戏。
</p>

<p align="center">
<img src="docs/img/zh/screen.webp" width="100%" alt="观看窗口中的共享屏幕，旁边是共享设置">
</p>

- **H.264、HEVC 或 AV1**：由你选择，码率会自动适应你的网络。
- **语音优先**。带宽不够时，让步的是画面，而不是对话。
- **F12 截图，F10 录屏**，玩游戏时也能用。分辨率和画质由你选择，点一下就能把结果发到聊天里。

<h2 align="center"><a id="chat"></a>聊天与文件</h2>

<p align="center">
发文字、留<b>语音消息</b>、发贴纸，还能用表情回应消息。图片和<b>最大 8 GB</b> 的文件直接传给你的朋友，不需要先上传到别处。
</p>

<p align="center">
<img src="docs/img/zh/chat.webp" width="100%" alt="电脑和手机上的聊天，包含一张图片和一个正在下载的视频">
</p>

<p align="center">
<img src="docs/img/zh/stickers.webp" width="100%" alt="带语音消息的团队聊天、手机上的贴纸面板，以及制作贴纸的窗口">
</p>

- **自己制作贴纸**：用图片、GIF 或视频制作，还可以加上文字和声音。
- **隐藏信息留在你这里**。需要时，GOS 会在发送前去掉文件里的位置、设备和日期。在 Ghost 模式下，这项功能一开始就是打开的。
- **图片直接显示在聊天里**。用 Ctrl+V 粘贴，或把文件拖进窗口。
- **收到的与发出的完全一致**：每个文件都用 SHA-256 校验。
- **聊天记录只保存在你自己的设备上**，并且加密。保存什么、保存多久由你决定，也可以完全关闭。

<h2 align="center"><a id="voices"></a>变声效果与 AI 声音</h2>

<p align="center">
想当恶魔、机器人还是幽灵？从 <b>14 种声音</b>里选一种，通话中也能随时切换。效果在你自己的设备上处理，朋友只会听到变化后的声音。
</p>

<p align="center">
<img src="docs/img/zh/voices.webp" width="100%" alt="变声效果列表：幽灵、机器人、恶魔以及 AI 声音">
</p>

- **先自己听听**：在别人听到之前，先试听加了效果的声音。
- **添加你自己的 AI 声音**：Beatrice 2 模型在处理器上运行，延迟约 30 毫秒；有合适显卡的电脑还可以使用 RVC v2 模型。
- GOS 不附带任何 AI 声音，也绝不会自行下载。

<h2 align="center"><a id="sound"></a>干净的声音</h2>

<p align="center">
键盘声、风扇声、窗外的车流声：降噪（<b>DeepFilterNet3</b>）会把它们去掉，只留下你的声音。如果你用音箱，回声消除会学习音箱播放的内容，并把它从麦克风中去除。
</p>

<p align="center">
<img src="docs/img/zh/sound.webp" width="100%" alt="进去的是噪声，出来的是干净的人声；旁边是音频设置">
</p>

- 网络良好时，**从嘴到耳大约 60–100 毫秒。**
- **丢失的数据包**会用备份恢复，音量过小的麦克风会被提升到正常水平。
- **通话中随时可以调整**：麦克风、耳机、音质、降噪。

<h2 align="center"><a id="ghost"></a>Ghost 模式</h2>

<p align="center">
适合不想让任何人知道谁在和谁通话的时候。在 Ghost 模式下，<b>所有数据都经过 Tor 网络</b>，没有人能看到你的 IP 地址，连通话对方也不能。Tor 已经内置，无需另外安装。
</p>

<p align="center">
<img src="docs/img/zh/ghost.webp" width="100%" alt="模式选择：左边是普通，右边是 Ghost；旁边是一个 Ghost 房间">
</p>

| &nbsp; | 普通 | Ghost |
|---|---|---|
| **侧重** | 速度和质量 | 隐私高于一切 |
| **连接方式** | 你们的设备之间直接相连 | 经过 6 个 Tor 节点 |
| **谁能看到你的 IP 地址** | 通话中的人和会面服务器 | **没有人** |
| **声音延迟（往返）** | 约 20–80 毫秒 | 约 300–700 毫秒 |
| **屏幕共享** | 最高 4K 120 FPS | 720p 30 FPS |
| **视频通话** | 最高 1080p 60 FPS | 最高 360p 15 FPS |
| **外界能看出什么** | 你发送的数据变多或变少 | 无论说不说话，数据流始终一样平稳 |
| **聊天记录** | 可以保存在你的设备上 | 从不保存 |

Ghost 做不到的事：别人仍然能听出你的声音，打开摄像头时也会看到你的脸。语音通话每小时约消耗 200 MB 流量。[使用指南](docs/guide.zh.md#ghost)如实列出了所有限制。

<h2 align="center"><a id="how"></a>工作原理</h2>

<p align="center">
GOS 没有自己的服务器。在普通模式下，公共会面服务器帮你们的设备找到对方，并以加密形式传递你们在通话之外发送的消息，但无法读取名字、消息或声音。通话时，你们的设备直接相互通信。
</p>

<p align="center">
<img src="docs/img/zh/how.webp" width="100%" alt="示意图：普通模式下两台设备直接通话，Ghost 模式下通话经过六个 Tor 节点">
</p>

- **每次通话都使用新密钥**（X25519、ChaCha20-Poly1305），每 30 分钟更换一次，Ghost 模式下每 2 分钟更换一次。
- **安全码**：互相念出 12 位数字。如果一致，说明中间没有别人。
- **签名更新**：只有带有开发者签名的新版本，GOS 才会安装。

<h2 align="center"><a id="android"></a>在手机上</h2>

<p align="center">
同样的应用、同样的房间，支持 <b>Android 9 及以上</b>。可以视频通话，熄屏也能继续通话，锁屏时也能接听，可以观看朋友共享的屏幕，也可以共享自己的屏幕。
</p>

<p align="center">
<img src="docs/img/zh/android.webp" width="100%" alt="五部手机：通话、变声效果、联系人、Ghost 模式和开始界面">
</p>

- **几乎什么都有**：房间、团队、直接呼叫、视频通话、聊天、文件、Ghost 模式、变声效果和 Beatrice 2 声音。只有 RVC 声音需要电脑。
- **通话时录屏或截图**，并直接发到聊天里。
- **随时找得到你**：GOS 在后台安静等待，并让手机在间隙中休眠。

<h2 align="center"><a id="data"></a>你的数据</h2>

<p align="center">
你的名字、头像、团队、联系人和密钥都保存在你自己设备上的<b>一个加密文件</b>里。没有账号，所以我们这里也没有任何副本。
</p>

<p align="center">
<img src="docs/img/zh/data.webp" width="100%" alt="导出数据、设置，以及“抹除你的存在”窗口">
</p>

- **换了新电脑**？把所有内容导出为有密码保护的文件，再在新电脑上导入。
- **抹除你的存在**：确认一次后，GOS 会退出你的团队，并从设备上删除你的数据、密钥和聊天记录。

<h2 align="center"><a id="download"></a>下载</h2>

<p align="center">
每个版本都由 GitHub Actions 从本仓库的代码构建；发布说明中列出了每个文件的 SHA-256 校验值。
</p>

| 系统 | 文件 | 说明 |
|---|---|---|
| **Windows 10/11** | [GOS.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe) | 单个文件，无需安装，双击即用。 |
| **Windows 10/11** | [GOS-Setup.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe) | 像普通程序一样安装，带开始菜单项，不需要管理员权限。 |
| **Linux**（64 位） | [GOS-x86_64.AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage) | 适用于大多数较新的发行版，并能自动更新。 |
| **Ubuntu、Debian、Mint** | [.deb 安装包](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest) | `sudo apt install ./GOS_<版本>_amd64.deb` |
| **Android 9+**（ARM64） | [GOS.apk](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk) | 在手机上打开本页面，点按该文件。 |

<details>
<summary><b>Windows：“Windows 已保护你的电脑”</b></summary>

GOS 没有使用付费证书签名，所以首次启动时 Windows 可能会发出警告。点击**更多信息 → 仍要运行**。如果防火墙询问，请选择**允许**，否则通话无法连接。

请把 `GOS.exe` 放在你自己的文件夹里（例如 `文档\GOS`），这样它才能自动更新。

</details>

<details>
<summary><b>Linux：让 AppImage 可以运行</b></summary>

```bash
chmod +x GOS-x86_64.AppImage
./GOS-x86_64.AppImage
```

托盘图标需要 AppIndicator 支持（GNOME 上是 “AppIndicator and KStatusNotifierItem Support” 扩展）。屏幕共享在 X11 和 Wayland 下的区别见[使用指南](docs/guide.zh.md#linux)。

</details>

<details>
<summary><b>Android：不通过 Play 商店安装</b></summary>

Android 会询问一次是否允许浏览器安装应用。由于 GOS 不在 Play 商店中，Play 保护机制也可能发出警告。如果 Play 保护机制或银行应用曾对 2.8.0 或更早的版本发出警告，请从本页下载新文件并覆盖安装，你的消息会保留。安装后请允许通知，并允许不受限制地使用电池，否则来电可能延迟，甚至收不到。

</details>

<h2 align="center"><a id="faq"></a>常见问题</h2>

<details>
<summary><b>真的免费吗？</b></summary>

是的。没有广告，没有订阅，也没有付费功能。GOS 是采用 MIT 许可证的开源软件，靠[赞助者](#sponsors)支持。

</details>

<details>
<summary><b>集合点和创建房间有什么区别？</b></summary>

集合点没有管理者：输入相同名称和密码的人都能进来，只要里面有人就一直存在。创建的房间由一个人开启，这个人可以将别人静音、移出房间，也可以锁定房间；创建者离开后，房间就会关闭。详见[使用指南](docs/guide.zh.md#rooms)。

</details>

<details>
<summary><b>没有服务器，我们怎么找到对方？</b></summary>

普通模式下通过公共会面服务器（MQTT）。你们的设备在那里给对方留下一条包含地址的加密信息，然后直接连接。Ghost 模式下，房间是 Tor 网络中的一个隐藏地址，由房间名和密码计算得出。

</details>

<details>
<summary><b>会有人偷听吗？</b></summary>

声音、视频、聊天、文件和屏幕都经过端到端加密。不过，知道密码的人都能加入，所以请选一个好密码，或者点骰子按钮让 GOS 生成。想确认中间没有别人，可以比对安全码。

</details>

<details>
<summary><b>会拖慢我的游戏吗？</b></summary>

几乎不会。在一台 4 核笔记本上，通话约占用 90 MB 内存和 1% 左右的处理器。关闭窗口后，GOS 在等待时只占约 14 MB。

</details>

<details>
<summary><b>我们连不上，怎么办？</b></summary>

有些学校、公司和移动网络会阻止直接连接。使用指南里写了[可以尝试的办法](docs/guide.zh.md#trouble)。

</details>

<details>
<summary><b>有 iPhone 或 Mac 版吗？</b></summary>

没有。GOS 支持 Windows、Linux 和 Android。

</details>

<h2 align="center"><a id="more"></a>了解更多</h2>

- **[使用指南](docs/guide.zh.md)**：所有功能的分步说明，配有图片
- **[技术细节](docs/technical.zh.md)**：加密、架构、自行编译、命令行
- **[Issues](https://github.com/50cr4735/ghost-of-50cr4735/issues)**：报告问题或提出建议
- **[版本](https://github.com/50cr4735/ghost-of-50cr4735/releases)**：每个版本的变化

<h2 align="center"><a id="sponsors"></a>赞助者：让幽灵自由的人</h2>

<p align="center">没有广告，不收费用，无需账号：是这些人和企业帮助 GOS 保持这样。谢谢！</p>

<!--SPONSORLAR-->
<table align="center"><tr>
<td align="center" width="33%"><a href="https://www.instagram.com/gul.hali/"><img src="sponsorlar/readme/altin-43bfbc1a6d.png" width="120" alt="Gül Halı Perde"></a><br><b>Gül Halı Perde</b><br><sub>金牌赞助</sub></td>
<td align="center" width="33%"><a href="https://steamcommunity.com/profiles/76561198594984961"><img src="sponsorlar/readme/gumus-6d75b771c4.png" width="100" alt="Loop Guy"></a><br><b>Loop Guy</b><br><sub>银牌赞助</sub></td>
<td align="center" width="33%"><a href="https://github.com/50cr4735"><img src="sponsorlar/readme/bronz-e15757278e.png" width="84" alt="50cr4735"></a><br><b>50cr4735</b><br><sub>铜牌赞助</sub></td>
</tr></table>
<!--/SPONSORLAR-->

<p align="center">
<a href="https://github.com/50cr4735/ghost-of-50cr4735/issues/new?title=Sponsorship"><img src="docs/img/zh/sponsor.webp" width="100%" alt="写着“你的名字”的金牌、银牌和铜牌赞助卡片"></a>
</p>

<p align="center">想让你的名字出现在这里和应用内的金色卷轴上吗？<a href="https://github.com/50cr4735/ghost-of-50cr4735/issues/new?title=Sponsorship"><b>提交一个 issue</b></a> &nbsp;·&nbsp; <a href="SPONSORS.md">所有赞助者</a></p>

<h2 align="center"><a id="license"></a>许可证</h2>

<p align="center">
GOS 采用 <a href="LICENSE">MIT 许可证</a>发布：只要保留版权和许可证文本，你就可以使用、修改和分享它，包括商业用途。不提供任何担保。第三方组件的许可证在 <a href="lisanslar"><code>lisanslar/</code></a> 文件夹中。
</p>
