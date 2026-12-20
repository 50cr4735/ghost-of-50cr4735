; GOS-Setup.exe: GOS.exe'yi yönetici izni istemeden kullanıcının kendi klasörüne kurar (%LOCALAPPDATA%\Programs\GOS).
; Orası yazılabilir olduğu için uygulamanın kendi güncellemesi kurulu sürümde de çalışır.
;   makensis -INPUTCHARSET UTF8 -DSURUM=2.2.0 -DEXE=<GOS.exe> -DCIKTI=<GOS-Setup.exe> kurulum/gos.nsi
Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user
ManifestDPIAware true

; Deneme kurulumu gerçeğiyle karışmasın diye bu üçü değiştirilebilir.
!ifndef KIMLIK
  !define KIMLIK "GOS"
!endif
!ifndef AD
  !define AD "Ghost of 50cr4735"
!endif
!ifndef OLAY
  !define OLAY "Local\Ghost50cr4735-goster" ; açık kopyanın adlı olayı (main.rs, tek)
!endif
!define KAYIT "Software\Microsoft\Windows\CurrentVersion\Uninstall\${KIMLIK}"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define WEBVIEW "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh
!include WinVer.nsh
!include x64.nsh

Name "${AD}"
OutFile "${CIKTI}"
InstallDir "$LOCALAPPDATA\Programs\${KIMLIK}"
InstallDirRegKey HKCU "${KAYIT}" "InstallLocation"
BrandingText "GOS ${SURUM}"
ShowInstDetails nevershow
ShowUninstDetails nevershow

VIProductVersion "${SURUM}.0"
VIAddVersionKey "ProductName" "${AD}"
VIAddVersionKey "FileDescription" "${AD} Setup"
VIAddVersionKey "FileVersion" "${SURUM}"
VIAddVersionKey "ProductVersion" "${SURUM}"
VIAddVersionKey "LegalCopyright" "MIT License"

!define MUI_ICON "../gui/icons/icon.ico"
!define MUI_UNICON "../gui/icons/icon.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "yan.bmp"
!define MUI_WELCOMEPAGE_TEXT "$(KARSILAMA)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\GOS.exe"
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(MASAUSTU)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION masaustu
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; Windows'un dili bunlardan biriyse o, değilse ilki kullanılır.
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Turkish"
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "SimpChinese"

!macro METIN ad en tr de ru zh
  LangString ${ad} ${LANG_ENGLISH} "${en}"
  LangString ${ad} ${LANG_TURKISH} "${tr}"
  LangString ${ad} ${LANG_GERMAN} "${de}"
  LangString ${ad} ${LANG_RUSSIAN} "${ru}"
  LangString ${ad} ${LANG_SIMPCHINESE} "${zh}"
!macroend

!insertmacro METIN KARSILAMA \
  "GOS will be installed for your Windows account only; no administrator rights are needed.$\r$\n$\r$\nYou can uninstall it later under Installed apps in Windows Settings.$\r$\n$\r$\n$_CLICK" \
  "GOS yalnızca senin Windows hesabına kurulur; yönetici izni gerekmez.$\r$\n$\r$\nDaha sonra Windows Ayarları'ndaki Yüklü uygulamalar'dan kaldırabilirsin.$\r$\n$\r$\n$_CLICK" \
  "GOS wird nur für dein Windows-Konto installiert; Administratorrechte sind nicht nötig.$\r$\n$\r$\nDu kannst es später in den Windows-Einstellungen unter Installierte Apps deinstallieren.$\r$\n$\r$\n$_CLICK" \
  "GOS устанавливается только для вашей учётной записи Windows; права администратора не нужны.$\r$\n$\r$\nУдалить его можно в параметрах Windows, в разделе «Установленные приложения».$\r$\n$\r$\n$_CLICK" \
  "GOS 只安装到你的 Windows 账户，无需管理员权限。$\r$\n$\r$\n以后可以在 Windows 设置的“已安装的应用”中卸载。$\r$\n$\r$\n$_CLICK"
!insertmacro METIN MASAUSTU "Create a desktop shortcut" "Masaüstüne kısayol oluştur" "Verknüpfung auf dem Desktop erstellen" "Создать ярлык на рабочем столе" "创建桌面快捷方式"
!insertmacro METIN ESKI_WINDOWS \
  "GOS needs 64-bit Windows 10 or 11." \
  "GOS, 64 bit Windows 10 ya da 11 ister." \
  "GOS benötigt Windows 10 oder 11 (64 Bit)." \
  "Для GOS нужна 64-разрядная Windows 10 или 11." \
  "GOS 需要 64 位 Windows 10 或 11。"
!insertmacro METIN ACIK \
  "GOS is running. Close it first (right-click its icon next to the clock, then Quit), then press Retry." \
  "GOS şu anda açık. Önce kapat (saatin yanındaki simgesine sağ tıkla, Çıkış), sonra Yeniden Dene'ye bas." \
  "GOS läuft gerade. Beende es zuerst (Rechtsklick auf das Symbol neben der Uhr, dann Beenden) und klicke auf Wiederholen." \
  "GOS сейчас запущен. Сначала закройте его (правый щелчок по значку у часов, затем «Выход») и нажмите «Повтор»." \
  "GOS 正在运行。请先关闭它（右键点击时钟旁的图标，选择“退出”），然后点击“重试”。"
!insertmacro METIN YAZILAMADI \
  "GOS.exe couldn't be written. An antivirus program may be blocking it." \
  "GOS.exe yazılamadı. Bir virüs tarayıcısı engelliyor olabilir." \
  "GOS.exe konnte nicht geschrieben werden. Vielleicht blockiert es ein Virenscanner." \
  "Не удалось записать GOS.exe. Возможно, его блокирует антивирус." \
  "无法写入 GOS.exe，可能被杀毒软件阻止。"
!insertmacro METIN TASINABILIR \
  "Data of the portable GOS was found here:$\n$R0$\n$\nShould the installed GOS use a copy of it (name, settings, teams, keys, chat history)? The old copy isn't touched; use only the installed GOS from now on." \
  "Taşınabilir GOS'un bilgileri burada bulundu:$\n$R0$\n$\nKurulan GOS bunların bir kopyasını kullansın mı (ad, ayarlar, ekipler, anahtarlar, sohbet geçmişi)? Eskisine dokunulmaz; bundan sonra yalnızca kurulu GOS'u kullan." \
  "Daten des portablen GOS wurden hier gefunden:$\n$R0$\n$\nSoll das installierte GOS eine Kopie davon verwenden (Name, Einstellungen, Teams, Schlüssel, Chatverlauf)? Die alten Daten bleiben unberührt; verwende ab jetzt nur noch das installierte GOS." \
  "Данные портативной версии GOS найдены здесь:$\n$R0$\n$\nИспользовать их копию в установленной версии (имя, настройки, команды, ключи, история чата)? Старые данные не изменятся; дальше пользуйтесь только установленной версией." \
  "在此处找到便携版 GOS 的数据：$\n$R0$\n$\n安装版是否使用其副本（名称、设置、团队、密钥、聊天记录）？旧数据不会改动；今后请只使用安装版。"
!insertmacro METIN KOPYALANAMADI \
  "The portable GOS's data couldn't be copied. You can move it with Export and Import in the app's settings." \
  "Taşınabilir GOS'un bilgileri kopyalanamadı. Uygulamanın ayarlarındaki Dışa aktar ve İçe aktar ile taşıyabilirsin." \
  "Die Daten des portablen GOS konnten nicht kopiert werden. Du kannst sie in den Einstellungen mit Exportieren und Importieren übertragen." \
  "Не удалось скопировать данные портативной версии. Их можно перенести через экспорт и импорт в настройках приложения." \
  "无法复制便携版 GOS 的数据。你可以在应用设置中通过导出和导入来迁移。"
!insertmacro METIN WEBVIEW_SOR \
  "GOS needs Microsoft Edge WebView2, which isn't installed on this computer. Download it from Microsoft and install it now?" \
  "GOS, bu bilgisayarda bulunmayan Microsoft Edge WebView2'yi ister. Şimdi Microsoft'tan indirilip kurulsun mu?" \
  "GOS benötigt Microsoft Edge WebView2, das auf diesem Computer fehlt. Jetzt von Microsoft herunterladen und installieren?" \
  "Для GOS нужен Microsoft Edge WebView2, которого нет на этом компьютере. Скачать его у Microsoft и установить?" \
  "GOS 需要 Microsoft Edge WebView2，但此电脑未安装。现在从微软下载并安装吗？"
!insertmacro METIN WEBVIEW_HATA \
  "WebView2 couldn't be installed. GOS won't open until you install it from Microsoft's website." \
  "WebView2 kurulamadı. Microsoft'un sitesinden kurana kadar GOS açılmaz." \
  "WebView2 konnte nicht installiert werden. GOS startet erst, wenn du es von der Microsoft-Website installierst." \
  "Не удалось установить WebView2. GOS не откроется, пока вы не установите его с сайта Microsoft." \
  "无法安装 WebView2。在你从微软网站安装之前，GOS 无法打开。"
!insertmacro METIN BILGI_SOR \
  "Also delete your GOS data (name, identity, keys, teams, chat history, AI voices)? This can't be undone.$\n$\nChoose No to keep it: GOS finds it again if you reinstall." \
  "GOS bilgilerin de silinsin mi (ad, kimlik, anahtarlar, ekipler, sohbet geçmişi, AI sesleri)? Bu geri alınamaz.$\n$\nHayır dersen kalır: GOS'u yeniden kurarsan kaldığın yerden sürer." \
  "Auch deine GOS-Daten löschen (Name, Identität, Schlüssel, Teams, Chatverlauf, KI-Stimmen)? Das lässt sich nicht rückgängig machen.$\n$\nBei Nein bleiben sie erhalten: Nach einer Neuinstallation findet GOS sie wieder." \
  "Удалить также данные GOS (имя, идентификатор, ключи, команды, история чата, голоса ИИ)? Это необратимо.$\n$\nЕсли выбрать «Нет», они останутся, и GOS найдёт их после переустановки." \
  "是否同时删除你的 GOS 数据（名称、身份、密钥、团队、聊天记录、AI 声音）？此操作无法撤销。$\n$\n选择“否”则保留：重新安装后 GOS 会继续使用。"
!insertmacro METIN BILGI_KALDI \
  "Some of your data couldn't be deleted. What is left is in these folders:$\n$INSTDIR$\n$LOCALAPPDATA\com.mokoko.app" \
  "Bilgilerinin bir kısmı silinemedi. Kalanlar şu klasörlerde:$\n$INSTDIR$\n$LOCALAPPDATA\com.mokoko.app" \
  "Einige deiner Daten konnten nicht gelöscht werden. Der Rest liegt in diesen Ordnern:$\n$INSTDIR$\n$LOCALAPPDATA\com.mokoko.app" \
  "Часть данных не удалось удалить. Остатки находятся в этих папках:$\n$INSTDIR$\n$LOCALAPPDATA\com.mokoko.app" \
  "部分数据无法删除，剩余内容位于以下文件夹：$\n$INSTDIR$\n$LOCALAPPDATA\com.mokoko.app"

; GOS açıkken dosyası değiştirilemez: kapatılmasını iste. Sessiz kurulumda vazgeçilir.
!macro KAPALI_OLSUN
  ${Do}
    System::Call 'kernel32::OpenEventW(i 0x100000, i 0, w "${OLAY}") p .r0'
    ${If} $0 P= 0
      ${Break}
    ${EndIf}
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(ACIK)" /SD IDCANCEL IDRETRY +3
    SetErrorLevel 2
    Quit
  ${Loop}
!macroend

Function .onInit
  ${IfNot} ${AtLeastWin10}
  ${OrIfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "$(ESKI_WINDOWS)" /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  !insertmacro KAPALI_OLSUN
FunctionEnd

Function un.onInit
  !insertmacro KAPALI_OLSUN
FunctionEnd

Function masaustu
  CreateShortcut "$DESKTOP\${AD}.lnk" "$INSTDIR\GOS.exe"
FunctionEnd

; $R0: taşınabilir GOS'un klasörü (yoksa boş). Kurulum dosyasının yanına ya da Windows ile başlayan kopyaya bakılır.
Function tasinabilir_bul
  ${If} ${FileExists} "$EXEDIR\GOS-data.gos"
    StrCpy $R0 $EXEDIR
    Return
  ${EndIf}
  ReadRegStr $R0 HKCU "${RUN}" "GOS" ; "C:\...\GOS.exe" --arka
  ${If} $R0 != ""
    StrCpy $R1 $R0 1
    ${If} $R1 == '"'
      StrCpy $R0 $R0 "" 1
      StrCpy $R2 0
      ${Do}
        StrCpy $R1 $R0 1 $R2
        ${If} $R1 == '"'
        ${OrIf} $R1 == ""
          ${Break}
        ${EndIf}
        IntOp $R2 $R2 + 1
      ${Loop}
      StrCpy $R0 $R0 $R2
    ${EndIf}
    ${GetParent} $R0 $R0
    ${If} $R0 == $INSTDIR
    ${OrIfNot} ${FileExists} "$R0\GOS-data.gos"
      StrCpy $R0 ""
    ${EndIf}
  ${EndIf}
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  ; Kullanıcının kendi verisi hiçbir zaman ezilmez; yalnızca ilk kurulumda sorulur.
  ${IfNot} ${FileExists} "$INSTDIR\GOS-data.gos"
    Call tasinabilir_bul
    ${If} $R0 != ""
    ${AndIf} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION "$(TASINABILIR)" /SD IDNO IDYES`
      ClearErrors
      ; Veri dosyası en son ve tek adımda: yarıda kalırsa GOS yarım bir dosya bulmaz.
      ${If} ${FileExists} "$R0\GOS-history\*.*"
        CopyFiles /SILENT "$R0\GOS-history" "$INSTDIR"
      ${EndIf}
      ${IfNot} ${Errors}
        CopyFiles /SILENT "$R0\GOS-data.gos" "$INSTDIR\GOS-data.yarim"
        ${IfNot} ${Errors}
          Rename "$INSTDIR\GOS-data.yarim" "$INSTDIR\GOS-data.gos"
        ${EndIf}
      ${EndIf}
      ${If} ${Errors}
        MessageBox MB_OK|MB_ICONEXCLAMATION "$(KOPYALANAMADI)" /SD IDOK
      ${EndIf}
    ${EndIf}
  ${EndIf}

  ClearErrors
  SetOverwrite try
  File "/oname=GOS.exe" "${EXE}"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "$(YAZILAMADI)" /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${AD}.lnk" "$INSTDIR\GOS.exe"

  WriteRegStr HKCU "${KAYIT}" "DisplayName" "${AD}"
  WriteRegStr HKCU "${KAYIT}" "DisplayVersion" "${SURUM}"
  WriteRegStr HKCU "${KAYIT}" "DisplayIcon" "$INSTDIR\GOS.exe"
  WriteRegStr HKCU "${KAYIT}" "Publisher" "50cr4735"
  WriteRegStr HKCU "${KAYIT}" "URLInfoAbout" "https://github.com/50cr4735/ghost-of-50cr4735"
  WriteRegStr HKCU "${KAYIT}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KAYIT}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KAYIT}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KAYIT}" "NoModify" 1
  WriteRegDWORD HKCU "${KAYIT}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${KAYIT}" "EstimatedSize" $0

  ; WebView2 Windows 10/11'de hazır gelir; çıkarılmış kurulumlarda eksik olabilir.
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${WEBVIEW}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\${WEBVIEW}" "pv"
  ${EndIf}
  ${If} $0 == ""
  ${AndIf} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION "$(WEBVIEW_SOR)" /SD IDNO IDYES`
    InitPluginsDir
    nsExec::Exec '"$WINDIR\Sysnative\curl.exe" -fsSL --proto =https --max-time 600 -o "$PLUGINSDIR\webview2.exe" "https://go.microsoft.com/fwlink/p/?LinkId=2124703"'
    Pop $0
    ${If} $0 == 0
      ExecWait '"$PLUGINSDIR\webview2.exe" /silent /install' $0
    ${EndIf}
    ${If} $0 != 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "$(WEBVIEW_HATA)" /SD IDOK
    ${EndIf}
  ${EndIf}
SectionEnd

Section Uninstall
  ${If} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(BILGI_SOR)" /SD IDNO IDYES`
    ; Hangi dosyaların silineceğini uygulama bilir; üzerine yazarak siler.
    ClearErrors
    ExecWait '"$INSTDIR\GOS.exe" --bilgileri-sil' $0
    ${If} ${Errors}
    ${OrIf} $0 != 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "$(BILGI_KALDI)" /SD IDOK
    ${EndIf}
  ${EndIf}

  ; "Varlığını Yok Et" kaldırıcıyı GOS.exe'nin içinden başlatır: kapanması bir an sürebilir.
  ${For} $1 1 40
    Delete "$INSTDIR\GOS.exe"
    ${IfNot} ${FileExists} "$INSTDIR\GOS.exe"
      ${Break}
    ${EndIf}
    Sleep 250
  ${Next}
  Delete "$INSTDIR\GOS.exe.eski"
  Delete "$INSTDIR\GOS.exe.yeni"
  Delete "$INSTDIR\Uninstall.exe"
  Delete "$SMPROGRAMS\${AD}.lnk"
  Delete "$DESKTOP\${AD}.lnk"
  ; Windows ile başlama kaydı taşınabilir bir kopyanınsa kalır.
  ReadRegStr $0 HKCU "${RUN}" "GOS"
  StrCpy $1 '"$INSTDIR\GOS.exe"'
  StrLen $2 $1
  StrCpy $0 $0 $2
  ${If} $0 == $1
    DeleteRegValue HKCU "${RUN}" "GOS"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "GOS"
  ${EndIf}
  DeleteRegKey HKCU "${KAYIT}"
  SetOutPath "$TEMP"
  RMDir "$INSTDIR" ; yalnızca boşsa: bilgiler ve Kayıtlar klasörü kullanıcınındır
SectionEnd
