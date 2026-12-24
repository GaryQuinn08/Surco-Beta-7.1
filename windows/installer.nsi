Unicode true
Target amd64-unicode
RequestExecutionLevel user
Name "Surco Beta"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\SurcoBeta"
InstallDirRegKey HKCU "Software\SurcoBeta" "InstallDir"
SetCompressor /SOLID zlib
ShowInstDetails nevershow
VIProductVersion "0.10.0.7"
VIAddVersionKey "ProductName" "Surco Beta"
VIAddVersionKey "CompanyName" "Surco Beta"
VIAddVersionKey "FileDescription" "Instalador de Surco Beta para Windows"
VIAddVersionKey "FileVersion" "7.1"
VIAddVersionKey "LegalCopyright" "edgar lopez y colaboradores"
!include "MUI2.nsh"
!define MUI_ICON "surco.ico"
!define MUI_UNICON "surco.ico"
!define MUI_WELCOMEPAGE_TITLE "Surco Beta para Windows"
!define MUI_WELCOMEPAGE_TEXT "Reproduce tu música, conéctate por invitación o comparte una carpeta desde esta PC.$\r$\n$\r$\nEl servidor está desactivado de inicio. Puedes activarlo en Servidores cuando quieras.$\r$\n$\r$\nSi ya tienes Surco, cierra su ventana antes de actualizar."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\surco-beta.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir Surco Beta"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SpanishInternational"

Section
  SetShellVarContext current
  IfFileExists "$INSTDIR\server\win_server.py" 0 newInstall
  ExecWait '"$INSTDIR\runtime\python.exe" -I -X utf8 "$INSTDIR\server\win_server.py" pause' $0
  StrCmp $0 0 newInstall
  MessageBox MB_OK|MB_ICONSTOP "No se pudo detener el servidor. Cierra Surco e inténtalo de nuevo." /SD IDOK
  Abort
  newInstall:
  SetOutPath "$INSTDIR"
  File /r /x "__pycache__" /x "*.pyc" "${PACKAGE}/*"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  WriteRegStr HKCU "Software\SurcoBeta" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SurcoBeta" "DisplayName" "Surco Beta"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SurcoBeta" "DisplayVersion" "7.1"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SurcoBeta" "Publisher" "edgar lopez"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SurcoBeta" "DisplayIcon" "$INSTDIR\surco.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SurcoBeta" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  CreateShortCut "$SMPROGRAMS\Surco Beta.lnk" "$INSTDIR\surco-beta.exe" "" "$INSTDIR\surco.ico"
  CreateShortCut "$DESKTOP\Surco Beta.lnk" "$INSTDIR\surco-beta.exe" "" "$INSTDIR\surco.ico"
  IfFileExists "$LOCALAPPDATA\SurcoBeta\servidor\profile.json" 0 done
  ExecWait '"$INSTDIR\runtime\python.exe" -I -X utf8 "$INSTDIR\server\win_server.py" resume'
  done:
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  IfFileExists "$INSTDIR\server\win_server.py" 0 clean
  ExecWait '"$INSTDIR\runtime\python.exe" -I -X utf8 "$INSTDIR\server\win_server.py" disable' $0
  StrCmp $0 0 clean
  MessageBox MB_OK|MB_ICONSTOP "Cierra Surco antes de desinstalarlo." /SD IDOK
  Abort
  clean:
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "SurcoBetaServidor"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\SurcoBeta"
  DeleteRegKey HKCU "Software\SurcoBeta"
  Delete "$DESKTOP\Surco Beta.lnk"
  Delete "$SMPROGRAMS\Surco Beta.lnk"
  !include "${CLEANUP}"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
SectionEnd
