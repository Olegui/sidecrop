; Instalador do Sidecrop para o usuário atual, sem administrador. Gerado por gerar-instalador.ps1.
Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
RequestExecutionLevel user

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
VIAddVersionKey /LANG=1046 "ProductName" "${NOME}"
VIAddVersionKey /LANG=1046 "FileDescription" "Instalador do ${NOME}"
VIAddVersionKey /LANG=1046 "FileVersion" "${VERSAO}"
VIAddVersionKey /LANG=1046 "ProductVersion" "${VERSAO}"
VIAddVersionKey /LANG=1046 "LegalCopyright" ""

!define MUI_ICON "assets\sidecrop.ico"
!define MUI_UNICON "assets\sidecrop.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "assets\instalador.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_WELCOMEPAGE_TEXT "O ${NOME} será instalado só para o seu usuário.$\r$\n$\r$\nSe ele estiver aberto, será fechado para concluir a instalação.$\r$\n$\r$\nClique em Instalar para começar."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o ${NOME} agora"
!define MUI_FINISHPAGE_TEXT "O ${NOME} fica na bandeja do Windows. Aperte PrintScreen para capturar a tela."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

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
FunctionEnd

Section
  !insertmacro RETIRAR
  SetOutPath "$INSTDIR"
  File "/oname=${EXE}" "target\release\sidecrop.exe"
  File "assets\mingcute-LICENSE"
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
SectionEnd

Section "Uninstall"
  !insertmacro RETIRAR
  Delete "$INSTDIR\mingcute-LICENSE"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NOME}.lnk"
  ; Cor e espessura lembradas e a abertura com o Windows, ligada pelo menu da bandeja.
  Delete "$APPDATA\${NOME}\estilo.txt"
  RMDir "$APPDATA\${NOME}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${NOME}"
  DeleteRegKey HKCU "${DESINSTALAR}"
SectionEnd
