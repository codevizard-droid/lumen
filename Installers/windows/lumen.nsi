; Lumen NSIS installer (native Rust/Slint build; no Tauri/WebView).
;
; Build from the repository root:
;   makensis /DVERSION=0.1.9 /DSOURCE_EXE=<abs path to lumen.exe> ^
;            /DOUTFILE=<abs path to Lumen_0.1.9_x64-setup.exe> ^
;            /DICON_FILE=<abs path to lumen.ico> Installers\windows\lumen.nsi
;
; Per-user install ($LOCALAPPDATA\Programs\Lumen), no administrator rights.
; Silent mode (/S) is used by Lumen's self-updater: it stops a running
; instance, replaces the files and starts the new version.

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !error "VERSION define is required (for example /DVERSION=0.1.7)"
!endif
!ifndef SOURCE_EXE
  !define SOURCE_EXE "..\..\crates\lumen-app\target\release\lumen.exe"
!endif
!ifndef OUTFILE
  !define OUTFILE "..\..\crates\lumen-app\target\release\nsis\Lumen_${VERSION}_x64-setup.exe"
!endif
!ifndef ICON_FILE
  !define ICON_FILE "lumen.ico"
!endif
!ifndef REPO_ROOT
  !define REPO_ROOT "..\.."
!endif

Name "Lumen ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\Lumen"
InstallDirRegKey HKCU "Software\Lumen" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

Icon "${ICON_FILE}"
UninstallIcon "${ICON_FILE}"

VIProductVersion "${VERSION}.0"
VIFileVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "Lumen"
VIAddVersionKey /LANG=1033 "FileDescription" "Lumen — Universal Search"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "CompanyName" "Lumen"
VIAddVersionKey /LANG=1033 "LegalCopyright" "Copyright (C) 2024-2026 Lumen Contributors. AGPL-3.0-or-later."

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\lumen.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Lumen"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${REPO_ROOT}\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Ukrainian"
!insertmacro MUI_LANGUAGE "Russian"

LangString DESC_SecMain ${LANG_ENGLISH} "Lumen application files"
LangString DESC_SecMain ${LANG_UKRAINIAN} "Файли застосунку Lumen"
LangString DESC_SecMain ${LANG_RUSSIAN} "Файлы приложения Lumen"
LangString DESC_SecDesktop ${LANG_ENGLISH} "Create a desktop shortcut"
LangString DESC_SecDesktop ${LANG_UKRAINIAN} "Створити ярлик на робочому столі"
LangString DESC_SecDesktop ${LANG_RUSSIAN} "Создать ярлык на рабочем столе"

Section "Lumen" SecMain
  SectionIn RO
  ; Close a running instance so the executable can be replaced, including
  ; during a silent self-update from the app.
  nsExec::ExecToLog 'taskkill /F /IM lumen.exe'
  Sleep 300

  SetOutPath "$INSTDIR"
  File "${SOURCE_EXE}"
  File "${REPO_ROOT}\LICENSE"
  File "${REPO_ROOT}\NOTICE"
  File "${REPO_ROOT}\TRADEMARK.md"
  File "${REPO_ROOT}\THIRD_PARTY_NOTICES.md"
  SetOutPath "$INSTDIR\licenses"
  File "${REPO_ROOT}\licenses\*.txt"
  File "${REPO_ROOT}\licenses\README.md"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Lumen"
  CreateShortCut "$SMPROGRAMS\Lumen\Lumen.lnk" "$INSTDIR\lumen.exe" "" "$INSTDIR\lumen.exe" 0

  WriteRegStr HKCU "Software\Lumen" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen" "DisplayName" "Lumen"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen" "Publisher" "Lumen"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen" "DisplayIcon" "$INSTDIR\lumen.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen" "NoRepair" 1
SectionEnd

Section "Desktop shortcut" SecDesktop
  CreateShortCut "$DESKTOP\Lumen.lnk" "$INSTDIR\lumen.exe" "" "$INSTDIR\lumen.exe" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} $(DESC_SecMain)
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} $(DESC_SecDesktop)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; Silent installs skip the finish page; start the newly installed app so the
; self-updater can hand over to the installer and exit.
Function .onInstSuccess
  IfSilent 0 +2
    Exec '"$INSTDIR\lumen.exe"'
FunctionEnd

Section "Uninstall"
  nsExec::ExecToLog 'taskkill /F /IM lumen.exe'
  Sleep 300

  Delete "$INSTDIR\lumen.exe"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\TRADEMARK.md"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
  Delete "$INSTDIR\licenses\*.txt"
  Delete "$INSTDIR\licenses\README.md"
  RMDir "$INSTDIR\licenses"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\Lumen\Lumen.lnk"
  RMDir "$SMPROGRAMS\Lumen"
  Delete "$DESKTOP\Lumen.lnk"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumen"
  DeleteRegKey HKCU "Software\Lumen"
SectionEnd
