; NSIS installer template for lattice-rune on Windows.
; Installs per-user under $LOCALAPPDATA\Programs\lattice-rune (no elevation required)
; and registers the urb:// URL scheme under HKCU\Software\Classes\urb.

!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "1.0.60"
!endif
!ifndef BIN_PATH
  !define BIN_PATH "lattice-rune.exe"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "lattice-rune-setup.exe"
!endif

Name "lattice-rune ${VERSION}"
OutFile "${OUT_FILE}"
Unicode True
InstallDir "$LOCALAPPDATA\Programs\lattice-rune"
InstallDirRegKey HKCU "Software\lattice-rune" "InstallDir"
RequestExecutionLevel user

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Install"
  SetOutPath "$INSTDIR"
  File "/oname=lattice-rune.exe" "${BIN_PATH}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Start Menu shortcut
  CreateDirectory "$SMPROGRAMS\lattice-rune"
  CreateShortcut "$SMPROGRAMS\lattice-rune\lattice-rune.lnk" "$INSTDIR\lattice-rune.exe"
  CreateShortcut "$SMPROGRAMS\lattice-rune\Uninstall lattice-rune.lnk" "$INSTDIR\Uninstall.exe"

  ; Persist install directory and Add/Remove Programs metadata
  WriteRegStr HKCU "Software\lattice-rune" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\lattice-rune" "DisplayName" "lattice-rune"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\lattice-rune" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\lattice-rune" "Publisher" "nisfeb"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\lattice-rune" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\lattice-rune" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\lattice-rune" "NoRepair" 1

  ; Register urb:// protocol handler under HKCU\Software\Classes\urb
  WriteRegStr HKCU "Software\Classes\urb" "" "URL:Urbit Protocol"
  WriteRegStr HKCU "Software\Classes\urb" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\urb\DefaultIcon" "" "$INSTDIR\lattice-rune.exe,0"
  WriteRegStr HKCU "Software\Classes\urb\shell\open\command" "" '"$INSTDIR\lattice-rune.exe" "%1"'
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\lattice-rune.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\lattice-rune\lattice-rune.lnk"
  Delete "$SMPROGRAMS\lattice-rune\Uninstall lattice-rune.lnk"
  RMDir "$SMPROGRAMS\lattice-rune"

  ; Only remove HKCU\Software\Classes\urb if it still points at this install
  ; (preserve the handler if another app such as Lattice desktop registered it).
  ReadRegStr $0 HKCU "Software\Classes\urb\shell\open\command" ""
  StrCmp $0 '"$INSTDIR\lattice-rune.exe" "%1"' 0 +2
    DeleteRegKey HKCU "Software\Classes\urb"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\lattice-rune"
  DeleteRegKey HKCU "Software\lattice-rune"
SectionEnd
