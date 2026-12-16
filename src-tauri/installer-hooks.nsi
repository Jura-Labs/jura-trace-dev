; ── Jura Trace — NSIS installer hooks ──────────────────────────────
;
; Tauri v2 lets us inject snippets into the bundled NSIS installer
; via the bundle.windows.nsis.installerHooks config field. This file
; defines the four NSIS_HOOK_* macros Tauri will splice into the
; install / uninstall flow at the appropriate points.
;
; Two real bugs this addresses (both observed during the rc.21
; Windows VM smoke test on 2026-04-23):
;
; 1. Re-install over a running instance failed mid-extract with
;    "Error opening file for writing: ...\jura-sidecar.exe"
;    because the running sidecar process held the .exe locked.
;    Fix: PREINSTALL hook kills jura-trace.exe + jura-sidecar.exe
;    before any file write begins.
;
; 2. Uninstall left orphan jura-sidecar.exe processes running
;    when the Tauri app was force-killed before the uninstaller
;    ran.  Files in %LOCALAPPDATA%\Jura Trace stayed locked, and
;    the next install failed with the same write error.
;    Fix: PREUNINSTALL hook kills the same two processes before
;    file removal.
;
; taskkill ships with every supported Windows version (XP+) so no
; external dependency.  Stderr is suppressed because the kill is
; expected to fail when nothing is running — that's fine.
;
; Sleep after taskkill gives Windows ~500ms to release the file
; handles; without it, file ops can race with the kernel's
; cleanup and still hit the lock.

!macro NSIS_HOOK_PREINSTALL
  DetailPrint "Stopping any running Jura Trace processes..."
  nsExec::Exec '"taskkill" /F /IM jura-trace.exe /T'
  Pop $0
  nsExec::Exec '"taskkill" /F /IM jura-sidecar.exe /T'
  Pop $0
  Sleep 500
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DetailPrint "Stopping any running Jura Trace processes..."
  nsExec::Exec '"taskkill" /F /IM jura-trace.exe /T'
  Pop $0
  nsExec::Exec '"taskkill" /F /IM jura-sidecar.exe /T'
  Pop $0
  Sleep 500
!macroend

; ── "Check with Jura Trace" on the right-click menu (v1.3.1, W48-17) ──
;
; POSTINSTALL adds one verb per supported image type, for the current
; user only, so no elevation is needed. POSTUNINSTALL removes exactly
; those verbs and nothing else.
;
; Where the keys go, from Microsoft's own pages:
;
; - "Association Arrays" (learn.microsoft.com/windows/win32/shell/
;   fa-associationarray): the file system builds a file's association
;   array from its ProgID and from "HKEY_CLASSES_ROOT\SystemFileAssociations
;   \.fileExtension", and "the list of verbs is built from those verbs
;   that are registered under all the subkeys". A single value such as
;   the default verb comes from the first, most specific entry, which is
;   the ProgID of the user's chosen app. So a verb here adds a menu item
;   and leaves the default opener alone.
; - "Creating Shortcut Menu Handlers" (shell/context-menu-handlers):
;   "you can register any custom verbs under the HKEY_CURRENT_USER\
;   Software\Classes subkey. The main advantage of doing so is that
;   elevated permission is not required."
; - "File Types" (shell/fa-file-types): HKEY_CLASSES_ROOT is the merged
;   view of HKCU and HKLM Software\Classes, and SHChangeNotify with
;   SHCNE_ASSOCCHANGED must be called after a change.
;
; What this deliberately does not do: it never writes the default value
; of Software\Classes\.<ext> (that would make Trace the default opener,
; which is what Tauri's own fileAssociations does on Windows, so that
; setting is not used on Windows), never names the verb "open", never
; sets a default value on a shell key, and never deletes a parent key
; that still holds anything. The MSI does not run these hooks, so MSI
; installs get no menu entry (Help says so). On Windows 11 the entry is
; under "Show more options".
;
; installer-test.yml checks the keys after install and after uninstall,
; and that the .jpg default opener is unchanged, by building this file
; into a small test installer.

!define JURA_CHECK_VERB "JuraTrace.Check"
!define JURA_SFA "Software\Classes\SystemFileAssociations"

!macro JURA_ADD_CHECK_VERB EXT
  WriteRegStr HKCU "${JURA_SFA}\.${EXT}\shell\${JURA_CHECK_VERB}" "" "Check with Jura Trace"
  WriteRegStr HKCU "${JURA_SFA}\.${EXT}\shell\${JURA_CHECK_VERB}" "Icon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
  WriteRegStr HKCU "${JURA_SFA}\.${EXT}\shell\${JURA_CHECK_VERB}\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" --check $\"%1$\""
!macroend

!macro JURA_REMOVE_CHECK_VERB EXT
  DeleteRegKey HKCU "${JURA_SFA}\.${EXT}\shell\${JURA_CHECK_VERB}"
  DeleteRegKey /ifempty HKCU "${JURA_SFA}\.${EXT}\shell"
  DeleteRegKey /ifempty HKCU "${JURA_SFA}\.${EXT}"
!macroend

; The image types the Check page accepts (ui/src/lib/supportedFormats.ts),
; without PDF, MP4, MOV and M4A, which are read for Content Credentials
; only. Add a type here when the Check page gains one.
!macro JURA_FOR_EACH_IMAGE_TYPE MACRO
  !insertmacro ${MACRO} "jpg"
  !insertmacro ${MACRO} "jpeg"
  !insertmacro ${MACRO} "png"
  !insertmacro ${MACRO} "tif"
  !insertmacro ${MACRO} "tiff"
  !insertmacro ${MACRO} "webp"
  !insertmacro ${MACRO} "avif"
  !insertmacro ${MACRO} "heic"
  !insertmacro ${MACRO} "heif"
!macroend

!macro JURA_NOTIFY_ASSOC_CHANGED
  ; SHCNE_ASSOCCHANGED = 0x08000000, SHCNF_IDLIST = 0
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  DetailPrint "Adding Check with Jura Trace to the right-click menu..."
  !insertmacro JURA_FOR_EACH_IMAGE_TYPE JURA_ADD_CHECK_VERB
  !insertmacro JURA_NOTIFY_ASSOC_CHANGED
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DetailPrint "Removing Check with Jura Trace from the right-click menu..."
  !insertmacro JURA_FOR_EACH_IMAGE_TYPE JURA_REMOVE_CHECK_VERB
  !insertmacro JURA_NOTIFY_ASSOC_CHANGED
!macroend
