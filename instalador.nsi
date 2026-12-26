; Instalador do Sidecrop para o usuário atual, sem administrador. Gerado por gerar-instalador.ps1.
Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!include FileFunc.nsh
!include MUI2.nsh
!include x64.nsh

; Outro NOME gera um instalador de teste que não toca no Sidecrop instalado.
!ifndef NOME
  !define NOME "Sidecrop"
!endif
!define EXE "${NOME}.exe"
!define DESINSTALAR "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NOME}"

Name "${NOME}"
OutFile "${SAIDA}"
InstallDir "$LOCALAPPDATA\Programs\${NOME}"
BrandingText "${NOME} ${VERSAO}"

VIProductVersion "${VERSAO}.0"
VIAddVersionKey /LANG=1033 "ProductName" "${NOME}"
VIAddVersionKey /LANG=1033 "FileDescription" "Instalador do ${NOME}"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSAO}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSAO}"
VIAddVersionKey /LANG=1033 "LegalCopyright" ""

!define MUI_ICON "assets\sidecrop.ico"
!define MUI_UNICON "assets\sidecrop.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "assets\instalador.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_WELCOMEPAGE_TEXT "$(INICIO)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "$(ABRIR)"
!define MUI_FINISHPAGE_TEXT "$(FIM)"
!define MUI_LANGDLL_WINDOWTITLE "${NOME}"
!define MUI_LANGDLL_INFO "Language / Idioma / 语言"
; Quem atualiza não precisa escolher de novo.
!define MUI_LANGDLL_REGISTRY_ROOT HKCU
!define MUI_LANGDLL_REGISTRY_KEY "${DESINSTALAR}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "InstallerLanguage"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
; O primeiro vale para sistemas em um idioma que não está aqui. CODIGO é o de src/idioma.rs.
!macro IDIOMA NSIS CODIGO INICIO ABRIR FIM SO_64
  !insertmacro MUI_LANGUAGE "${NSIS}"
  LangString CODIGO ${LANG_${NSIS}} "${CODIGO}"
  LangString INICIO ${LANG_${NSIS}} "${INICIO}"
  LangString ABRIR ${LANG_${NSIS}} "${ABRIR}"
  LangString FIM ${LANG_${NSIS}} "${FIM}"
  LangString SO_64 ${LANG_${NSIS}} "${SO_64}"
!macroend
!define L "$\r$\n$\r$\n"
!insertmacro IDIOMA "English" "en" "${NOME} will be installed only for your user.${L}If it is open, it will be closed to finish the installation.${L}Click Install to start." "Open ${NOME} now" "${NOME} stays in the Windows tray. Press PrintScreen to capture the screen." "${NOME} requires 64-bit Windows."
!insertmacro IDIOMA "PortugueseBR" "pt" "O ${NOME} será instalado só para o seu usuário.${L}Se ele estiver aberto, será fechado para concluir a instalação.${L}Clique em Instalar para começar." "Abrir o ${NOME} agora" "O ${NOME} fica na bandeja do Windows. Aperte PrintScreen para capturar a tela." "$(SO_64)"
!insertmacro IDIOMA "Spanish" "es" "${NOME} se instalará solo para tu usuario.${L}Si está abierto, se cerrará para completar la instalación.${L}Haz clic en Instalar para empezar." "Abrir ${NOME} ahora" "${NOME} queda en la bandeja de Windows. Pulsa ImprPant para capturar la pantalla." "${NOME} necesita Windows de 64 bits."
!insertmacro IDIOMA "French" "fr" "${NOME} sera installé uniquement pour votre utilisateur.${L}S’il est ouvert, il sera fermé pour terminer l’installation.${L}Cliquez sur Installer pour commencer." "Ouvrir ${NOME} maintenant" "${NOME} reste dans la zone de notification de Windows. Appuyez sur Impr. écran pour capturer l’écran." "${NOME} nécessite Windows 64 bits."
!insertmacro IDIOMA "German" "de" "${NOME} wird nur für deinen Benutzer installiert.${L}Falls es geöffnet ist, wird es zum Abschluss der Installation geschlossen.${L}Klicke auf Installieren, um zu beginnen." "${NOME} jetzt öffnen" "${NOME} bleibt im Infobereich von Windows. Drücke die Druck-Taste, um den Bildschirm aufzunehmen." "${NOME} benötigt ein 64-Bit-Windows."
!insertmacro IDIOMA "Italian" "it" "${NOME} sarà installato solo per il tuo utente.${L}Se è aperto, verrà chiuso per completare l’installazione.${L}Fai clic su Installa per iniziare." "Apri ${NOME} ora" "${NOME} resta nell’area di notifica di Windows. Premi Stamp per catturare lo schermo." "${NOME} richiede Windows a 64 bit."
!insertmacro IDIOMA "Russian" "ru" "${NOME} будет установлен только для вашей учётной записи.${L}Если программа открыта, она будет закрыта для завершения установки.${L}Нажмите «Установить», чтобы начать." "Открыть ${NOME} сейчас" "${NOME} находится в области уведомлений Windows. Нажмите PrintScreen, чтобы сделать снимок экрана." "Для ${NOME} требуется 64-разрядная версия Windows."
!insertmacro IDIOMA "SimpChinese" "zh" "${NOME} 将仅为当前用户安装。${L}如果它正在运行，将被关闭以完成安装。${L}点击“安装”开始。" "立即打开 ${NOME}" "${NOME} 会留在 Windows 系统托盘中。按 PrintScreen 键即可截图。" "${NOME} 需要 64 位 Windows。"
!insertmacro IDIOMA "Japanese" "ja" "${NOME} は現在のユーザーのみにインストールされます。${L}起動中の場合は、インストールを完了するために終了します。${L}［インストール］をクリックして開始してください。" "今すぐ ${NOME} を開く" "${NOME} は Windows の通知領域に常駐します。PrintScreen キーで画面をキャプチャできます。" "${NOME} には 64 ビット版の Windows が必要です。"

; Fecha o programa e apaga o executável, que o Windows só libera instantes depois.
!macro RETIRAR
  nsExec::Exec 'taskkill /F /IM "${EXE}"'
  Pop $0
  StrCpy $0 0
  ${Do}
    ClearErrors
    Delete "$INSTDIR\${EXE}"
    ${IfNot} ${Errors}
      ${Break}
    ${EndIf}
    Sleep 100
    IntOp $0 $0 + 1
  ${LoopUntil} $0 = 30
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "O ${NOME} precisa do Windows de 64 bits." /SD IDOK
    Abort
  ${EndIf}
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd

Function un.onInit
  !insertmacro MUI_UNGETLANGUAGE
FunctionEnd

Section
  !insertmacro RETIRAR
  SetOutPath "$INSTDIR"
  File "/oname=${EXE}" "target\release\sidecrop.exe"
  File "assets\mingcute-LICENSE"
  File "assets\inter-LICENSE"
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\${NOME}.lnk" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${DESINSTALAR}" "DisplayName" "${NOME}"
  WriteRegStr HKCU "${DESINSTALAR}" "DisplayVersion" "${VERSAO}"
  WriteRegStr HKCU "${DESINSTALAR}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${DESINSTALAR}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${DESINSTALAR}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
  WriteRegStr HKCU "${DESINSTALAR}" "QuietUninstallString" '"$INSTDIR\desinstalar.exe" /S'
  WriteRegDWORD HKCU "${DESINSTALAR}" "NoModify" 1
  WriteRegDWORD HKCU "${DESINSTALAR}" "NoRepair" 1
  ; O programa abre no idioma escolhido aqui; o que já foi escolhido na bandeja continua valendo.
  ${IfNot} ${Silent}
  ${AndIfNot} ${FileExists} "$APPDATA\${NOME}\idioma.txt"
    CreateDirectory "$APPDATA\${NOME}"
    FileOpen $0 "$APPDATA\${NOME}\idioma.txt" w
    FileWrite $0 "$(CODIGO)"
    FileClose $0
  ${EndIf}
  ; Quem atualiza pelo próprio programa espera que ele volte a abrir.
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/ABRIR" $1
  ${IfNot} ${Errors}
    Exec '"$INSTDIR\${EXE}"'
  ${EndIf}
SectionEnd

Section "Uninstall"
  !insertmacro RETIRAR
  Delete "$INSTDIR\mingcute-LICENSE"
  Delete "$INSTDIR\inter-LICENSE"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NOME}.lnk"
  ; Cor, espessura e idioma lembrados e a abertura com o Windows, ligada pelo menu da bandeja.
  Delete "$APPDATA\${NOME}\estilo.txt"
  Delete "$APPDATA\${NOME}\idioma.txt"
  RMDir "$APPDATA\${NOME}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${NOME}"
  DeleteRegKey HKCU "${DESINSTALAR}"
SectionEnd
