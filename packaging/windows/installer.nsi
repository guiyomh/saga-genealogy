; The Windows installer of Saga, made by installer.sh. It installs for the person who runs it, without an administrator's password, and says that Saga opens .saga files.
; The part "Sharing" is the exception: it asks Windows, once, for an administrator's agreement, to let the other computers of the network reach Saga. Refused, or left out, all the rest is installed.
; With /S it asks nothing, and leaves "Sharing" out unless /SHARING is given; with /D=C:\folder, last, it installs there.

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
!define MUI_COMPONENTSPAGE_SMALLDESC
!insertmacro MUI_PAGE_COMPONENTS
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
LangString SHARING_NAME ${LANG_ENGLISH} "Sharing between computers"
LangString SHARING_NAME ${LANG_FRENCH} "Partage entre ordinateurs"
LangString SAGA_TEXT ${LANG_ENGLISH} "The application and its files."
LangString SAGA_TEXT ${LANG_FRENCH} "L'application et ses fichiers."
LangString SHARING_TEXT ${LANG_ENGLISH} "Let the other computers of your network join a tree you share from this one. Windows asks for an administrator's agreement."
LangString SHARING_TEXT ${LANG_FRENCH} "Permet aux autres ordinateurs de votre réseau de rejoindre un arbre que vous partagez depuis celui-ci. Windows demande l'accord d'un administrateur."
LangString SHARING_REFUSED ${LANG_ENGLISH} "Saga is installed, but Windows does not let the other computers join a tree shared from this one. To allow it later, run this installer again."
LangString SHARING_REFUSED ${LANG_FRENCH} "Saga est installé, mais Windows ne laisse pas les autres ordinateurs rejoindre un arbre partagé depuis celui-ci. Pour l'autoriser plus tard, relancez cet installateur."

; The rule of the firewall has the folder in its name: another person of this computer has their own Saga, and their own rule.
!define RULE "Saga ($INSTDIR)"
!define FIREWALL '"$SYSDIR\netsh.exe" advfirewall firewall'

; $0 is "0" when the rule is there. Reading it needs no administrator.
!macro FIND_RULE
    nsExec::Exec '${FIREWALL} show rule name="${RULE}"'
    Pop $0
!macroend

; Run these commands as an administrator, in one agreement.
!macro AS_ADMINISTRATOR COMMANDS
    ClearErrors
    ExecShellWait "runas" "$SYSDIR\cmd.exe" '/s /c "${COMMANDS}"' SW_HIDE
    ClearErrors
!macroend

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

Section "Saga"
    SectionIn RO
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

; Windows writes a rule that blocks Saga when the person closes its question on the firewall, and a rule that blocks wins over one that allows: the rules of this program go first.
Section "$(SHARING_NAME)" SHARING
    !insertmacro FIND_RULE
    StrCmp $0 "0" allowed
    !insertmacro AS_ADMINISTRATOR '${FIREWALL} delete rule name=all dir=in program="$INSTDIR\saga-app.exe" & ${FIREWALL} add rule name="${RULE}" dir=in action=allow protocol=TCP remoteip=localsubnet profile=any program="$INSTDIR\saga-app.exe"'
    !insertmacro FIND_RULE
    StrCmp $0 "0" allowed
    MessageBox MB_OK|MB_ICONINFORMATION "$(SHARING_REFUSED)" /SD IDOK
    allowed:
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
    !insertmacro MUI_DESCRIPTION_TEXT 0 "$(SAGA_TEXT)"
    !insertmacro MUI_DESCRIPTION_TEXT ${SHARING} "$(SHARING_TEXT)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Function .onInit
    IfSilent 0 asked
    ${GetParameters} $0
    ClearErrors
    ${GetOptions} $0 "/SHARING" $1
    IfErrors 0 asked
    SectionSetFlags ${SHARING} 0
    asked:
FunctionEnd

; The trees and the preferences stay. So does the folder, if something else is in it.
Section "Uninstall"
    Call un.Closed

    !insertmacro FIND_RULE
    StrCmp $0 "0" 0 no_rule
    IfSilent 0 remove_rule
    ${GetParameters} $0
    ClearErrors
    ${GetOptions} $0 "/SHARING" $1
    IfErrors no_rule
    remove_rule:
    !insertmacro AS_ADMINISTRATOR '${FIREWALL} delete rule name="${RULE}"'
    no_rule:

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
