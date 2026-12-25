<p align="center">
<img src="gui/ui/img/bayrak/en.svg" width="18" alt="">&nbsp;<a href="README.md">English</a> &nbsp;·&nbsp;
<img src="gui/ui/img/bayrak/tr.svg" width="18" alt="">&nbsp;<a href="README.tr.md">Türkçe</a> &nbsp;·&nbsp;
<img src="gui/ui/img/bayrak/de.svg" width="18" alt="">&nbsp;<a href="README.de.md">Deutsch</a> &nbsp;·&nbsp;
<img src="gui/ui/img/bayrak/ru.svg" width="18" alt="">&nbsp;<b>Русский</b> &nbsp;·&nbsp;
<img src="gui/ui/img/bayrak/zh.svg" width="18" alt="">&nbsp;<a href="README.zh.md">中文</a>
</p>

<p align="center">
<a href="#download"><picture>
<source media="(prefers-reduced-motion: reduce)" srcset="docs/img/hero-still.webp">
<img src="docs/img/hero.webp" width="100%" alt="Анимация: каменный бюст превращается в призрака 50cr4735, а через картинку проходит звуковая волна">
</picture></a>
</p>

<h1 align="center">Говори. Пиши. Показывай.<br>Всё останется между вами.</h1>

<p align="center">
<b>GOS</b> (Ghost of 50cr4735) — бесплатное приложение с открытым кодом для голосовых звонков, чата и показа экрана.<br>Голос, файлы и экран идут со сквозным шифрованием напрямую с устройства на устройство.<br><b>Без аккаунтов. Без рекламы. Без наших серверов.</b>
</p>

<p align="center">
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe"><img src="docs/img/btn-windows.webp" width="200" alt="Скачать для Windows 10 и 11 (GOS.exe, без установки)"></a>
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe"><img src="docs/img/btn-setup.webp" width="200" alt="Скачать установщик для Windows (GOS-Setup.exe)"></a>
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage"><img src="docs/img/btn-linux.webp" width="200" alt="Скачать для Linux (AppImage)"></a>
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk"><img src="docs/img/btn-android.webp" width="200" alt="Скачать для Android 9 и новее (GOS.apk)"></a>
</p>

<p align="center">
<sub>Бесплатно, открытый код (MIT) &nbsp;·&nbsp; <a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest">пакет .deb и все версии</a> &nbsp;·&nbsp; <a href="#download">что спросят при первом запуске</a></sub>
</p>

<p align="center">
<a href="https://github.com/50cr4735/ghost-of-50cr4735/releases/latest"><img src="https://img.shields.io/github/v/release/50cr4735/ghost-of-50cr4735?style=flat-square&label=%D0%B2%D0%B5%D1%80%D1%81%D0%B8%D1%8F&labelColor=0b1f1c&color=12b8a6" alt="версия"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/%D0%BB%D0%B8%D1%86%D0%B5%D0%BD%D0%B7%D0%B8%D1%8F-MIT-2f8f6b?style=flat-square&labelColor=0b1f1c" alt="лицензия: MIT"></a>
<a href="#how"><img src="https://img.shields.io/badge/%D1%88%D0%B8%D1%84%D1%80%D0%BE%D0%B2%D0%B0%D0%BD%D0%B8%D0%B5-%D1%81%D0%BA%D0%B2%D0%BE%D0%B7%D0%BD%D0%BE%D0%B5-1c7ed6?style=flat-square&labelColor=0b1f1c" alt="шифрование: сквозное"></a>
<a href="docs/technical.ru.md#architecture"><img src="https://img.shields.io/badge/%D0%BD%D0%B0%D0%BF%D0%B8%D1%81%D0%B0%D0%BD%D0%BE%20%D0%BD%D0%B0-Rust-b7410e?style=flat-square&labelColor=0b1f1c&logo=rust" alt="написано на: Rust"></a>
<a href="#faq"><img src="https://img.shields.io/badge/%D0%B0%D0%BA%D0%BA%D0%B0%D1%83%D0%BD%D1%82%D1%8B%20%C2%B7%20%D1%80%D0%B5%D0%BA%D0%BB%D0%B0%D0%BC%D0%B0-%D0%BD%D0%B5%D1%82-c92a2a?style=flat-square&labelColor=0b1f1c" alt="аккаунты · реклама: нет"></a>
</p>

<p align="center">
<a href="#rooms">Комнаты</a> ·
<a href="#calls">Звонки</a> ·
<a href="#screen">Показ экрана</a> ·
<a href="#chat">Чат</a> ·
<a href="#voices">Голоса</a> ·
<a href="#ghost">Режим Ghost</a> ·
<a href="#android">Android</a> ·
<a href="#data">Твои данные</a> ·
<a href="#download">Скачать</a> ·
<a href="#faq">Вопросы</a>
</p>

<p align="center">
<a href="docs/img/ru/showcase.webp"><picture>
<source media="(prefers-reduced-motion: reduce)" srcset="docs/img/ru/showcase-still.webp">
<img src="docs/img/ru/showcase.webp" width="100%" alt="GOS в работе: звонок в комнате на пятерых, гонка на показанном экране, чат на телефоне и входящий звонок">
</picture></a>
</p>

<p align="center">
<img src="docs/img/ru/numbers.webp" width="100%" alt="GOS в цифрах: 8 человек в комнате, показ экрана до 4K при 120 FPS, файлы до 8 ГБ, 14 эффектов голоса, 6 узлов Tor в режиме Ghost, 0 аккаунтов и рекламы">
</p>

<h2 align="center"><a id="start"></a>Готово за минуту</h2>

<p align="center">
Ни регистрации, ни номера телефона, ни адреса почты. Открой GOS, введи имя и выбери режим. Затем войди в комнату с названием и паролем, о которых вы договорились с друзьями.
</p>

<p align="center">
<img src="docs/img/ru/steps.webp" width="100%" alt="Три шага: введи имя, выбери режим, войди в комнату">
</p>

<h2 align="center"><a id="rooms"></a>Комнаты и команды</h2>

<p align="center">
В одной комнате могут говорить <b>до 8 человек</b>: кто ввёл то же название и пароль, тот в том же разговоре. Или собери <b>команду</b>. Код приглашения нужен всего один раз, а дальше видно, кто в сети, и позвонить друг другу можно одним нажатием.
</p>

<p align="center">
<img src="docs/img/ru/rooms.webp" width="100%" alt="Список команды и звонок в комнате, а поверх них — вызов от товарища по команде">
</p>

- **Позвони сразу всей команде.** Звонок раздастся, даже если GOS просто свёрнут в область уведомлений.
- **У каждого свой регулятор громкости,** и GOS запоминает его положение.
- **Двое не могут соединиться напрямую?** Звук сам пойдёт через другого участника комнаты.

<h2 align="center"><a id="calls"></a>Прямые звонки</h2>

<p align="center">
У каждого есть <b>GOS ID</b>, который работает как номер телефона. Дай свой тем, кому доверяешь, сохрани чужие под любыми именами, а потом звони или пиши одним нажатием.
</p>

<p align="center">
<img src="docs/img/ru/calls.webp" width="100%" alt="Твой GOS ID и контакты, входящий звонок на телефоне и переписка с контактом">
</p>

- **Звонит как телефон.** На компьютере в углу появляется маленькое окно, которое не отбирает клавиатуру у игры. На Android вызов виден даже на экране блокировки.
- **Сообщения подождут.** Они придут, как только GOS будет открыт у вас обоих.
- **«Не беспокоить»** сохраняет тишину и складывает пропущенные звонки в список.

<h2 align="center"><a id="screen"></a>Показ экрана</h2>

<p align="center">
Показывай весь экран или одно окно в качестве до <b>4K при 120 FPS</b>, со звуком компьютера. Работу берёт на себя видеокодер видеокарты, а процессор остаётся игре.
</p>

<p align="center">
<img src="docs/img/ru/screen.webp" width="100%" alt="Показ экрана в окне просмотра, рядом — настройки показа">
</p>

- **H.264, HEVC или AV1:** выбор за тобой, а битрейт сам подстраивается под соединение.
- **Голос важнее.** Если канала не хватает, уступает картинка, а не разговор.
- **F12 делает снимок экрана, F10 записывает видео,** даже посреди игры. Одно нажатие — и результат в чате.

<h2 align="center"><a id="chat"></a>Чат и файлы</h2>

<p align="center">
Пиши, вставляй картинки и отправляй файлы <b>до 8 ГБ</b>. Они идут прямо к друзьям, их не нужно сначала куда-то загружать.
</p>

<p align="center">
<img src="docs/img/ru/chat.webp" width="100%" alt="Чат на компьютере и на телефоне: картинка и видео, которое ещё загружается">
</p>

- **Картинки сразу видны в чате.** Вставь их через Ctrl+V или перетащи файлы в окно.
- **Приходит ровно то, что отправлено:** каждый файл проверяется по SHA-256.
- **История чата остаётся на твоём устройстве** в зашифрованном виде. Ты решаешь, что и как долго хранить, или отключаешь её совсем.

<h2 align="center"><a id="voices"></a>Эффекты голоса и ИИ-голоса</h2>

<p align="center">
Демон, робот или призрак? Выбери один из <b>14 голосов</b> и меняй его прямо во время разговора. Эффект накладывается на твоём устройстве, друзья слышат только изменённый голос.
</p>

<p align="center">
<img src="docs/img/ru/voices.webp" width="100%" alt="Список эффектов голоса: призрак, робот, демон и ИИ-голоса">
</p>

- **Сначала послушай сам:** проверь свой голос с эффектом, пока его никто не слышит.
- **Добавляй свои ИИ-голоса:** модели Beatrice 2 работают на процессоре с задержкой около 30 мс, а на компьютерах с подходящей видеокартой доступны и модели RVC v2.
- В GOS нет встроенных ИИ-голосов, и сам он их никогда не скачивает.

<h2 align="center"><a id="sound"></a>Чистый звук</h2>

<p align="center">
Стук клавиатуры, вентилятор, машины за окном: шумоподавление (<b>DeepFilterNet3</b>) убирает их и оставляет твой голос. Если у тебя колонки, эхоподавление запоминает, что они играют, и вычитает это из микрофона.
</p>

<p align="center">
<img src="docs/img/ru/sound.webp" width="100%" alt="На входе шум, на выходе чистый голос; рядом настройки звука">
</p>

- **Примерно 60–100 мс от рта до уха** при хорошем соединении.
- **Потерянные пакеты** восстанавливаются из запасной копии, а тихий микрофон поднимается до обычного уровня.
- **Меняй всё прямо во время звонка:** микрофон, наушники, качество, шумоподавление.

<h2 align="center"><a id="ghost"></a>Режим Ghost</h2>

<p align="center">
Для разговоров, о которых никто не должен знать. В режиме Ghost <b>всё идёт через сеть Tor</b>, и твой IP-адрес не видит никто, даже собеседники. Tor уже внутри, больше ничего устанавливать не нужно.
</p>

<p align="center">
<img src="docs/img/ru/ghost.webp" width="100%" alt="Выбор режима: слева Обычный, справа Ghost; рядом комната Ghost">
</p>

| &nbsp; | Обычный | Ghost |
|---|---|---|
| **Что важнее** | скорость и качество | приватность превыше всего |
| **Соединение** | напрямую между вашими устройствами | через 6 узлов Tor |
| **Кто видит твой IP-адрес** | участники разговора и серверы встречи | **никто** |
| **Задержка звука (туда и обратно)** | около 20–80 мс | около 300–700 мс |
| **Показ экрана** | до 4K при 120 FPS | 720p при 30 FPS |
| **Что видно снаружи** | что данных идёт больше или меньше | один и тот же ровный поток, говоришь ты или молчишь |
| **История чата** | на твоём устройстве, если хочешь | никогда не сохраняется |

Чего Ghost не может: тебя всё равно узнают по голосу, а час разговора расходует около 200 МБ. Все ограничения честно перечислены в [руководстве](docs/guide.ru.md#ghost).

<h2 align="center"><a id="how"></a>Как это работает</h2>

<p align="center">
Своих серверов у GOS нет. В обычном режиме общедоступные серверы встречи только помогают вашим устройствам найти друг друга; имена, сообщения и звук они прочитать не могут. Дальше устройства общаются напрямую.
</p>

<p align="center">
<img src="docs/img/ru/how.webp" width="100%" alt="Схема: в обычном режиме два устройства говорят напрямую, в режиме Ghost разговор идёт через шесть узлов Tor">
</p>

- **Новые ключи для каждого разговора** (X25519, ChaCha20-Poly1305); они обновляются каждые 30 минут, в режиме Ghost — каждые 2 минуты.
- **Код безопасности:** сравните вслух 12 цифр. Если они совпали, между вами никого нет.
- **Подписанные обновления:** GOS ставит новую версию, только если на ней есть подпись разработчика.

<h2 align="center"><a id="android"></a>На телефоне</h2>

<p align="center">
То же приложение и те же комнаты на <b>Android 9 и новее</b>. Разговаривай с выключенным экраном, отвечай с экрана блокировки, смотри, что показывают друзья, и показывай свой экран.
</p>

<p align="center">
<img src="docs/img/ru/android.webp" width="100%" alt="Пять телефонов: звонок, эффекты голоса, контакты, режим Ghost и стартовый экран">
</p>

- **Есть почти всё:** комнаты, команды, прямые звонки, чат, файлы, режим Ghost, эффекты голоса и голоса Beatrice 2. Только для голосов RVC нужен компьютер.
- **Записывай экран или делай снимки** во время звонка и сразу отправляй их в чат.
- **Ты всегда на связи:** GOS тихо ждёт в фоне и даёт телефону спать.

<h2 align="center"><a id="data"></a>Твои данные</h2>

<p align="center">
Имя, картинка, команды, контакты и ключи лежат в <b>одном зашифрованном файле</b> на твоём устройстве. Аккаунта нет, поэтому и у нас нет никакой копии.
</p>

<p align="center">
<img src="docs/img/ru/data.webp" width="100%" alt="Экспорт данных, настройки и окно «Уничтожить все следы»">
</p>

- **Новый компьютер?** Экспортируй всё в файл под паролем и импортируй его там.
- **Уничтожить все следы:** после одного подтверждения GOS выходит из твоих команд и стирает с устройства данные, ключи и историю чата.

<h2 align="center"><a id="download"></a>Скачать</h2>

<p align="center">
Каждую версию собирает GitHub Actions из кода этого репозитория; в описании версии указана контрольная сумма SHA-256 каждого файла.
</p>

| Система | Файл | Полезно знать |
|---|---|---|
| **Windows 10/11** | [GOS.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.exe) | Один файл, без установки. Двойной щелчок — и готово. |
| **Windows 10/11** | [GOS-Setup.exe](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-Setup.exe) | Обычная установка с пунктом в меню «Пуск», без прав администратора. |
| **Linux** (64 бита) | [GOS-x86_64.AppImage](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS-x86_64.AppImage) | Работает в большинстве современных дистрибутивов и обновляется сам. |
| **Ubuntu, Debian, Mint** | [пакет .deb](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest) | `sudo apt install ./GOS_<версия>_amd64.deb` |
| **Android 9+** (ARM64) | [GOS.apk](https://github.com/50cr4735/ghost-of-50cr4735/releases/latest/download/GOS.apk) | Открой эту страницу на телефоне и нажми на файл. |

<details>
<summary><b>Windows: «Система Windows защитила ваш компьютер»</b></summary>

GOS не подписан платным сертификатом, поэтому при первом запуске Windows может предупредить. Нажми **Подробнее → Выполнить в любом случае**. Если спросит брандмауэр, выбери **Разрешить**, иначе звонки не смогут соединиться.

Положи `GOS.exe` в свою папку (например, `Документы\GOS`), чтобы приложение могло обновлять само себя.

</details>

<details>
<summary><b>Linux: как сделать AppImage исполняемым</b></summary>

```bash
chmod +x GOS-x86_64.AppImage
./GOS-x86_64.AppImage
```

Для значка в трее нужна поддержка AppIndicator (в GNOME — расширение «AppIndicator and KStatusNotifierItem Support»). Чем отличается показ экрана в X11 и Wayland, описано в [руководстве](docs/guide.ru.md#linux).

</details>

<details>
<summary><b>Android: установка без Play Маркета</b></summary>

Android один раз спросит, можно ли браузеру устанавливать приложения. GOS нет в Play Маркете, поэтому может предупредить и Play Защита. После установки разреши уведомления и работу от батареи без ограничений, иначе звонки могут приходить с опозданием или не приходить совсем.

</details>

<h2 align="center"><a id="faq"></a>Вопросы</h2>

<details>
<summary><b>Это правда бесплатно?</b></summary>

Да. Ни рекламы, ни подписки, ни платных дополнений. GOS — открытая программа под лицензией MIT, и живёт он благодаря [спонсорам](#sponsors).

</details>

<details>
<summary><b>Если серверов нет, как мы находим друг друга?</b></summary>

В обычном режиме — через общедоступные серверы встречи (MQTT). Ваши устройства оставляют там друг для друга зашифрованную записку со своими адресами, а потом соединяются напрямую. В режиме Ghost комната — это скрытый адрес в сети Tor, который вычисляется из названия и пароля.

</details>

<details>
<summary><b>Может ли кто-то подслушать?</b></summary>

Звук, чат, файлы и экран защищены сквозным шифрованием. Но войти в комнату может каждый, кто знает пароль, поэтому выбери хороший или попроси GOS создать его кнопкой с кубиком. Чтобы убедиться, что между вами никого нет, сравните код безопасности.

</details>

<details>
<summary><b>Не будет ли тормозить игра?</b></summary>

Почти нет. На ноутбуке с 4 ядрами звонок занимал около 90 МБ памяти и примерно 1 % процессора. Если окно закрыто, GOS в ожидании ужимается примерно до 14 МБ.

</details>

<details>
<summary><b>Не удаётся соединиться. Что делать?</b></summary>

Некоторые школьные, рабочие и мобильные сети блокируют прямые соединения. В руководстве написано, [что можно попробовать](docs/guide.ru.md#trouble).

</details>

<details>
<summary><b>Есть ли версия для iPhone или Mac?</b></summary>

Нет. GOS работает на Windows, Linux и Android.

</details>

<h2 align="center"><a id="more"></a>Подробнее</h2>

- **[Руководство](docs/guide.ru.md)**: все возможности шаг за шагом, с картинками
- **[Технические подробности](docs/technical.ru.md)**: шифрование, архитектура, сборка, командная строка
- **[Issues](https://github.com/50cr4735/ghost-of-50cr4735/issues)**: сообщить об ошибке или что-то предложить
- **[Версии](https://github.com/50cr4735/ghost-of-50cr4735/releases)**: что изменилось в каждой версии

<h2 align="center"><a id="sponsors"></a>Спонсоры: освободившие призрака</h2>

<p align="center">Без рекламы, без платы, без аккаунтов: эти люди и компании помогают сохранить GOS таким. Спасибо!</p>

<!--SPONSORLAR-->
<table align="center"><tr>
<td align="center" width="33%"><a href="https://www.instagram.com/gul.hali/"><img src="sponsorlar/readme/altin-43bfbc1a6d.png" width="120" alt="Gül Halı Perde"></a><br><b>Gül Halı Perde</b><br><sub>ЗОЛОТОЙ СПОНСОР</sub></td>
<td align="center" width="33%"><a href="https://steamcommunity.com/profiles/76561198594984961"><img src="sponsorlar/readme/gumus-6d75b771c4.png" width="100" alt="Loop Guy"></a><br><b>Loop Guy</b><br><sub>СЕРЕБРЯНЫЙ СПОНСОР</sub></td>
<td align="center" width="33%"><a href="https://github.com/50cr4735"><img src="sponsorlar/readme/bronz-e15757278e.png" width="84" alt="50cr4735"></a><br><b>50cr4735</b><br><sub>БРОНЗОВЫЙ СПОНСОР</sub></td>
</tr></table>
<!--/SPONSORLAR-->

<p align="center">
<a href="https://github.com/50cr4735/ghost-of-50cr4735/issues/new?title=Sponsorship"><img src="docs/img/ru/sponsor.webp" width="100%" alt="Золотая, серебряная и бронзовая карточки спонсоров с надписью «Твоё имя»"></a>
</p>

<p align="center">Хочешь оказаться здесь и на золотом свитке в приложении? <a href="https://github.com/50cr4735/ghost-of-50cr4735/issues/new?title=Sponsorship"><b>Создай issue</b></a> &nbsp;·&nbsp; <a href="SPONSORS.md">Все спонсоры</a></p>

<h2 align="center"><a id="license"></a>Лицензия</h2>

<p align="center">
GOS распространяется по <a href="LICENSE">лицензии MIT</a>: используй, изменяй и распространяй его, в том числе в коммерческих целях, если сохраняешь текст об авторских правах и лицензии. Никаких гарантий нет. Лицензии сторонних компонентов лежат в папке <a href="lisanslar"><code>lisanslar/</code></a>.
</p>
