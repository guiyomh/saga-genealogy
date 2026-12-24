; The Windows installer of Saga, made by installer.sh. It installs for the person who runs it, without an administrator's password, and says that Saga opens .saga files.
; With /S it asks nothing; with /D=C:\folder, last, it installs there.

Unicode true
!include MUI2.nsh
!include FileFunc.nsh

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\io.github.guiyomh.saga"
; The types of the files, as those of the macOS bundle.
!define TREE "io.github.guiyomh.saga.tree"
!define LOCK "io.github.guiyomh.saga.lock"

Name "Saga"
OutFile "${OUTPUT}"
BrandingText "Saga ${VERSION}"
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
InstallDir "$LOCALAPPDATA\Programs\Saga"
InstallDirRegKey HKCU "${UNINSTALL}" "InstallLocation"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Saga"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Saga ${VERSION}"
VIAddVersionKey "CompanyName" "The Saga Genealogy contributors"
VIAddVersionKey "LegalCopyright" "(c) 2026 The Saga Genealogy contributors. GNU AGPL v3."

!define MUI_ICON "${FILES}\Saga.ico"
!define MUI_UNICON "${FILES}\Saga.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\saga-app.exe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; The installer speaks the language of Windows, English when it is neither.
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "French"

LangString TREE_NAME ${LANG_ENGLISH} "Saga family tree"
LangString TREE_NAME ${LANG_FRENCH} "Arbre généalogique Saga"
LangString LOCK_NAME ${LANG_ENGLISH} "Lock of an open Saga family tree"
LangString LOCK_NAME ${LANG_FRENCH} "Verrou d'un arbre Saga ouvert"
LangString RUNNING ${LANG_ENGLISH} "Saga is open. Close it, then choose Retry."
LangString RUNNING ${LANG_FRENCH} "Saga est ouvert. Fermez-le, puis choisissez Réessayer."

; A program that runs cannot be opened for writing.
!macro CLOSED UN
Function ${UN}Closed
    IfFileExists "$INSTDIR\saga-app.exe" 0 closed
    again:
    ClearErrors
    FileOpen $0 "$INSTDIR\saga-app.exe" a
    IfErrors 0 free
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(RUNNING)" /SD IDCANCEL IDRETRY again
    SetErrorLevel 2
    Quit
    free:
    FileClose $0
    closed:
FunctionEnd
!macroend
!insertmacro CLOSED ""
!insertmacro CLOSED "un."

; Windows reads again which program opens what, and the icons.
!macro FILE_TYPES_CHANGED
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

Section
    Call Closed
    SetOutPath "$INSTDIR"
    File "${FILES}\*.*"
    WriteUninstaller "$INSTDIR\uninstall.exe"
    CreateShortcut "$SMPROGRAMS\Saga.lnk" "$INSTDIR\saga-app.exe"

    WriteRegStr HKCU "Software\Classes\.saga" "" "${TREE}"
    WriteRegStr HKCU "Software\Classes\${TREE}" "" "$(TREE_NAME)"
    WriteRegStr HKCU "Software\Classes\${TREE}\DefaultIcon" "" "$INSTDIR\SagaDocument.ico"
    WriteRegStr HKCU "Software\Classes\${TREE}\shell\open\command" "" '"$INSTDIR\saga-app.exe" "%1"'
    WriteRegStr HKCU "Software\Classes\.sagalock" "" "${LOCK}"
    WriteRegStr HKCU "Software\Classes\${LOCK}" "" "$(LOCK_NAME)"
    WriteRegStr HKCU "Software\Classes\${LOCK}\DefaultIcon" "" "$INSTDIR\SagaLock.ico"
    !insertmacro FILE_TYPES_CHANGED

    WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Saga"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\Saga.ico"
    WriteRegStr HKCU "${UNINSTALL}" "Publisher" "The Saga Genealogy contributors"
    WriteRegStr HKCU "${UNINSTALL}" "URLInfoAbout" "https://github.com/guiyomh/saga-genealogy"
    WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
    WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
    WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
    ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
    WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0
SectionEnd

; The trees and the preferences stay. So does the folder, if something else is in it.
Section "Uninstall"
    Call un.Closed
    Delete "$SMPROGRAMS\Saga.lnk"
    Delete "$INSTDIR\saga-app.exe"
    Delete "$INSTDIR\saga.exe"
    Delete "$INSTDIR\Saga.ico"
    Delete "$INSTDIR\SagaDocument.ico"
    Delete "$INSTDIR\SagaLock.ico"
    Delete "$INSTDIR\example.gramps"
    Delete "$INSTDIR\LICENSE.txt"
    Delete "$INSTDIR\NOTICE.txt"
    Delete "$INSTDIR\THIRD-PARTY.txt"
    Delete "$INSTDIR\*-OFL.txt"
    Delete "$INSTDIR\uninstall.exe"
    RMDir "$INSTDIR"

    ReadRegStr $0 HKCU "Software\Classes\.saga" ""
    StrCmp $0 "${TREE}" 0 +2
    DeleteRegKey HKCU "Software\Classes\.saga"
    DeleteRegKey HKCU "Software\Classes\${TREE}"
    ReadRegStr $0 HKCU "Software\Classes\.sagalock" ""
    StrCmp $0 "${LOCK}" 0 +2
    DeleteRegKey HKCU "Software\Classes\.sagalock"
    DeleteRegKey HKCU "Software\Classes\${LOCK}"
    DeleteRegKey HKCU "${UNINSTALL}"
    !insertmacro FILE_TYPES_CHANGED
SectionEnd
