; HIDE para Windows: what the installer does besides Tauri's own (tauri-bundler 2.11.0), which
; includes this file before its own definitions. The release workflow proves it on windows-latest
; (.github/workflows/release-pc.yml), with a HIDE 4.x faked beside it.
;
; - The shortcuts are named after the app in the installer's language, as GLOSSARY.md names it:
;   «HIDE for Windows» in English, «HIDE para Windows» in Portuguese and in Spanish. Never «HIDE»:
;   HIDE 4.x (electron-builder) has $SMPROGRAMS\HIDE.lnk and $DESKTOP\HIDE.lnk, which Tauri's own
;   shortcuts, named after the product, would overwrite; the two HIDE coexist (ADR-0009). So
;   Tauri's are turned off, by setting its /NS (no shortcuts) before it makes them, and these are
;   made instead, under the same rules as Tauri's: none with /NS or when updating; the desktop one
;   from the finish page's checkbox, or always in a silent or passive install. Uninstalling removes
;   them by either name, whatever language installed them.
; - «Abrir com» for PNG and JPEG, without becoming the app by default: a ProgID of HIDE's own,
;   listed in the OpenWithProgids of each extension. Tauri's fileAssociations would write the
;   extension's default value, which makes HIDE the default where the person never chose one.
;   Nothing is written under Applications\HIDE.exe, a key HIDE 4.x's HIDE.exe could share.
; - Updating keeps the identity (the Credential Manager) and the contacts (%APPDATA%\HIDE): no
;   installer or uninstaller touches either.

!define HIDE_SHORTCUT_EN "HIDE for Windows"
!define HIDE_SHORTCUT_PT "HIDE para Windows"
!define HIDE_PROGID "uk.hideapp.hide.imagem"

; 1 when this installation makes the shortcuts.
Var HideShortcuts
; The shortcuts' name, in the installer's language.
Var HideShortcutName

!macro HIDE_FOR_EACH_EXTENSION MACRO
  !insertmacro ${MACRO} ".png"
  !insertmacro ${MACRO} ".jpg"
  !insertmacro ${MACRO} ".jpeg"
!macroend

!macro HIDE_OPEN_WITH EXTENSION
  WriteRegStr HKCU "Software\Classes\${EXTENSION}\OpenWithProgids" "${HIDE_PROGID}" ""
!macroend

!macro HIDE_NOT_OPEN_WITH EXTENSION
  DeleteRegValue HKCU "Software\Classes\${EXTENSION}\OpenWithProgids" "${HIDE_PROGID}"
!macroend

!macro HIDE_REMOVE_SHORTCUTS NAME
  !insertmacro UnpinShortcut "$SMPROGRAMS\${NAME}.lnk"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  !insertmacro UnpinShortcut "$DESKTOP\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
!macroend

!macro NSIS_HOOK_PREINSTALL
  StrCpy $HideShortcuts 1
  ${If} $NoShortcutMode = 1
  ${OrIf} $UpdateMode = 1
    StrCpy $HideShortcuts 0
  ${EndIf}
  StrCpy $NoShortcutMode 1
  ; The languages are loaded by now: Tauri's template inserts this hook in its install section.
  ${If} $LANGUAGE = ${LANG_ENGLISH}
    StrCpy $HideShortcutName "${HIDE_SHORTCUT_EN}"
  ${Else}
    StrCpy $HideShortcutName "${HIDE_SHORTCUT_PT}"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $HideShortcuts = 1
    CreateShortcut "$SMPROGRAMS\$HideShortcutName.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\$HideShortcutName.lnk"
    ${If} $PassiveMode = 1
    ${OrIf} ${Silent}
      Call HideDesktopShortcut
    ${EndIf}
  ${EndIf}

  WriteRegStr HKCU "Software\Classes\${HIDE_PROGID}" "" "${PRODUCTNAME}"
  WriteRegStr HKCU "Software\Classes\${HIDE_PROGID}\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
  WriteRegStr HKCU "Software\Classes\${HIDE_PROGID}\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
  !insertmacro HIDE_FOR_EACH_EXTENSION HIDE_OPEN_WITH
  ; SHCNE_ASSOCCHANGED: Explorer reads the associations again.
  System::Call "shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)"
!macroend

; The finish page's checkbox makes this desktop shortcut instead of Tauri's.
!macro NSIS_HOOK_PREFINISHPAGE
  !undef MUI_FINISHPAGE_SHOWREADME_FUNCTION
  !define MUI_FINISHPAGE_SHOWREADME_FUNCTION HideDesktopShortcut

  Function HideDesktopShortcut
    ${If} $HideShortcuts = 1
      CreateShortcut "$DESKTOP\$HideShortcutName.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      !insertmacro SetLnkAppUserModelId "$DESKTOP\$HideShortcutName.lnk"
    ${EndIf}
  FunctionEnd
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    !insertmacro HIDE_REMOVE_SHORTCUTS "${HIDE_SHORTCUT_EN}"
    !insertmacro HIDE_REMOVE_SHORTCUTS "${HIDE_SHORTCUT_PT}"

    !insertmacro HIDE_FOR_EACH_EXTENSION HIDE_NOT_OPEN_WITH
    DeleteRegKey HKCU "Software\Classes\${HIDE_PROGID}"
    System::Call "shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)"
  ${EndIf}
!macroend
