; Windows installer of Presenting App RS, built by packaging/package.py.
;
; - Installs for this user only, no administrator rights.
; - Writes and deletes exactly the files of the list that package.py makes; never a whole folder.
; - The library page (wire card 327, from React's installer) is shown only when the app has no settings yet.
; - PRESENTING_APP_USER_DATA replaces %APPDATA%\presenting-app here too, as it does in the app.

Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
SetCompressorDictSize 64

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh
!include nsDialogs.nsh
!include StrFunc.nsh
!include WinVer.nsh
!include x64.nsh
!include "${FILE_LISTS}"
${StrRep}

!define NAME "Presenting App RS"
!define PROGRAM "presenting-app.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PresentingAppRS"

Name "${NAME}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
RequestExecutionLevel user
BrandingText "${NAME} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME} Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "GNU General Public License v3.0"

Var OldDir
Var DataDir
Var LibraryDir
Var LibraryText

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${__FILEDIR__}\side.bmp"
!define MUI_WELCOMEPAGE_TEXT "This installs ${NAME} ${VERSION} for you, without administrator rights.$\r$\n$\r$\nIt works offline: FFmpeg for video and sound and the Bibles KJV and WEB are included.$\r$\n$\r$\nAn older version is replaced. Your library stays as it is."
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${PROGRAM}"
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Create a desktop shortcut"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION CreateDesktopShortcut

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
Page custom LibraryPage LibraryPageLeave
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Asks to close the app while its program file is in use. A silent run ends with an error instead.
!macro WaitUntilClosed FOLDER
  ${DoWhile} ${FileExists} "${FOLDER}\${PROGRAM}"
    ClearErrors
    FileOpen $0 "${FOLDER}\${PROGRAM}" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${NAME} is running. Close it, then choose Retry." /SD IDCANCEL IDRETRY +3
      SetErrorLevel 1
      Abort
  ${Loop}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "${NAME} needs Windows 10 or 11, 64 bit." /SD IDOK
    Abort
  ${EndIf}
  ReadEnvStr $DataDir PRESENTING_APP_USER_DATA
  ${If} $DataDir == ""
    StrCpy $DataDir "$APPDATA\presenting-app"
  ${EndIf}
  StrCpy $LibraryDir $DataDir
FunctionEnd

; ---- Library page ----

Function LibraryPage
  ${If} ${FileExists} "$DataDir\settings.machine.json"
    Abort ; the app has its library already
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "Library folder" "Where songs, presentations, Bibles and media are stored."
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateLabel} 0 0 100% 30u "Keep the folder to store the library with the settings of the app. Choose another drive or a synced folder to share it or to back it up easily."
  Pop $0
  ${NSD_CreateDirRequest} 0 40u 78% 13u "$LibraryDir"
  Pop $LibraryText
  ${NSD_CreateBrowseButton} 82% 39u 18% 15u "Browse..."
  Pop $0
  ${NSD_OnClick} $0 BrowseLibrary
  nsDialogs::Show
FunctionEnd

Function BrowseLibrary
  nsDialogs::SelectFolderDialog "Choose the library folder" "$LibraryDir"
  Pop $0
  ${If} $0 != error
    ${NSD_SetText} $LibraryText $0
  ${EndIf}
FunctionEnd

Function LibraryPageLeave
  ${NSD_GetText} $LibraryText $LibraryDir
  ${If} $LibraryDir == ""
    StrCpy $LibraryDir $DataDir
  ${EndIf}
  ${If} $LibraryDir != $DataDir
    ClearErrors
    CreateDirectory "$LibraryDir"
    ${If} ${Errors}
      MessageBox MB_ICONEXCLAMATION "This folder cannot be created:$\r$\n$LibraryDir"
      Abort
    ${EndIf}
  ${EndIf}
FunctionEnd

; Writes the settings file with the chosen library as UTF-8 (FileWrite would lose other letters).
; The app adds the rest of its settings at the first start.
Function WriteLibrarySetting
  ${If} $LibraryDir == $DataDir
  ${OrIf} ${FileExists} "$DataDir\settings.machine.json"
    Return
  ${EndIf}
  ${StrRep} $0 "$LibraryDir" "\" "\\"
  StrCpy $0 '{"schemaVersion":1,"libraryFolder":"$0"}'
  CreateDirectory "$DataDir"
  System::Call 'kernel32::WideCharToMultiByte(i 65001, i 0, w r0, i -1, p 0, i 0, p 0, p 0) i .r1'
  System::Alloc $1
  Pop $2
  System::Call 'kernel32::WideCharToMultiByte(i 65001, i 0, w r0, i -1, p r2, i r1, p 0, p 0) i .r1'
  IntOp $1 $1 - 1 ; without the final zero
  FileOpen $3 "$DataDir\settings.machine.json" w
  System::Call 'kernel32::WriteFile(p r3, p r2, i r1, *i .r4, p 0)'
  FileClose $3
  System::Free $2
FunctionEnd

; ---- Install ----

Function CreateDesktopShortcut
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\${PROGRAM}"
FunctionEnd

Section
  ReadRegStr $OldDir HKCU "${UNINSTALL_KEY}" "InstallLocation"
  ${If} $OldDir != ""
  ${AndIf} ${FileExists} "$OldDir\Uninstall.exe"
    ; an update: the old uninstaller knows the files of its version. It leaves the desktop shortcut.
    !insertmacro WaitUntilClosed "$OldDir"
    ExecWait '"$OldDir\Uninstall.exe" /S /UPDATE _?=$OldDir'
    Delete "$OldDir\Uninstall.exe"
    RMDir "$OldDir"
  ${EndIf}
  !insertmacro WaitUntilClosed "$INSTDIR"
  SetOverwrite on
  !insertmacro INSTALL_FILES
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  Call WriteLibrarySetting
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${PROGRAM}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${PROGRAM}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" ${SIZE_KB}
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

; ---- Uninstall: the library and the settings stay ----

Section "Uninstall"
  !insertmacro WaitUntilClosed "$INSTDIR"
  !insertmacro DELETE_FILES
  Delete "$SMPROGRAMS\${NAME}.lnk"
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${If} ${Errors}
    Delete "$DESKTOP\${NAME}.lnk"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
  ${EndIf}
SectionEnd
