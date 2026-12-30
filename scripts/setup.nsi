; SPDX-License-Identifier: GPL-3.0-only
Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
Name "Hackintosh Installer"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Hackintosh Installer"
SetCompressor /SOLID lzma
!define MUI_ICON "..\assets\app.ico"
!define MUI_UNICON "..\assets\app.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${STAGE}\LICENSE"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Turkish"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\HackintoshInstaller"
Function .onInit
    IfSilent +2 0
    Call ChooseLanguage
FunctionEnd
Function ChooseLanguage
    !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd
Section
    SetShellVarContext current
    SetOutPath "$INSTDIR"
    File "${STAGE}\hackintosh-installer.exe"
    File "${STAGE}\LICENSE"
    File "${STAGE}\Inter-LICENSE.txt"
    File "${STAGE}\START-HERE.txt"
    WriteUninstaller "$INSTDIR\uninstall.exe"
    CreateShortcut "$SMPROGRAMS\Hackintosh Installer.lnk" "$INSTDIR\hackintosh-installer.exe"
    WriteRegStr HKCU "${KEY}" "DisplayName" "Hackintosh Installer"
    WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\hackintosh-installer.exe"
    WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
SectionEnd
Section "Uninstall"
    SetShellVarContext current
    Delete "$SMPROGRAMS\Hackintosh Installer.lnk"
    Delete "$INSTDIR\hackintosh-installer.exe"
    Delete "$INSTDIR\START-HERE.txt"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\Inter-LICENSE.txt"
    Delete "$INSTDIR\uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKCU "${KEY}"
SectionEnd
