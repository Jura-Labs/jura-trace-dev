; Test installer for src-tauri/installer-hooks.nsi (W48-17, v1.3.1).
;
; installer-test.yml builds this on a Windows runner so the right-click
; hooks are tested from the branch itself, before any release exists.
; It installs nothing but an uninstaller: the POSTINSTALL hook writes
; the registry keys and the POSTUNINSTALL hook removes them, exactly as
; in the Tauri NSIS installer, where the same macros are inserted.
;
; makensis /DHOOKS=<path to installer-hooks.nsi> /DOUTFILE=<exe> hooks-harness.nsi

Unicode true
RequestExecutionLevel user
SilentInstall silent
SilentUnInstall silent

!define MAINBINARYNAME "jura-trace"
!include "${HOOKS}"

Name "Jura Trace right-click hooks test"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\JuraTraceHooksTest"

Section "Install"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  !insertmacro NSIS_HOOK_POSTINSTALL
SectionEnd

Section "Uninstall"
  !insertmacro NSIS_HOOK_POSTUNINSTALL
SectionEnd
