!macro NSIS_HOOK_PREINSTALL
  ; Migrate the previous current-user installation without executing a
  ; per-user binary with the elevated installer token.
  ReadRegStr $R0 HKCU "${UNINSTKEY}" "UninstallString"
  StrCmp $R0 "" fs_user_migration_done

  ReadRegStr $R2 HKCU "${UNINSTKEY}" "DisplayName"
  StrCmp $R2 "${PRODUCTNAME}" 0 fs_user_migration_invalid

  ; Only auto-migrate the known default per-user install directory. A custom
  ; install location must be uninstalled manually by the user first.
  ReadRegStr $R1 HKCU "${UNINSTKEY}" "InstallLocation"
  ; Registry InstallLocation is normally unquoted. Strip quotes only when
  ; the stored value is actually quoted; never truncate a plain path.
  StrCpy $R2 $R1 1 0
  StrCmp $R2 $\" 0 fs_user_migration_path_normalized
  StrCpy $R1 $R1 -1 1
fs_user_migration_path_normalized:
  StrCmp $R1 "$LOCALAPPDATA\${PRODUCTNAME}" 0 fs_user_migration_custom_path
  IfFileExists "$R1\uninstall.exe" 0 fs_user_migration_invalid

  ; Do not remove the old executable while it is still running.
  nsis_tauri_utils::FindProcess "${MAINBINARYNAME}.exe"
  Pop $R5
  StrCmp $R5 "1" fs_user_migration_not_running fs_user_migration_app_running
fs_user_migration_not_running:
  ; Run the old uninstaller as the unelevated desktop user. /UPDATE preserves
  ; user data and skips the password prompt without granting it admin rights.
  nsis_tauri_utils::RunAsUser "$R1\uninstall.exe" "/S /UPDATE"
  Pop $R2
  StrCmp $R2 "0" 0 fs_user_migration_launch_failed

  ; RunAsUser launches the old uninstaller in the interactive user's
  ; session and returns immediately. Do not wait here: the old uninstaller
  ; can need its own process lifetime to finish, and blocking this elevated
  ; installer deadlocks the upgrade path. The post-install smoke test verifies
  ; that the HKCU registration is eventually removed.
  Goto fs_user_migration_done

fs_user_migration_app_running:
  IfSilent fs_user_migration_abort
  MessageBox MB_ICONSTOP|MB_OK "Close Folder Sync before installing the machine-wide version, then run this installer again. The existing installation has been left untouched."
  Goto fs_user_migration_abort

fs_user_migration_custom_path:
  IfSilent fs_user_migration_abort
  MessageBox MB_ICONSTOP|MB_OK "A previous per-user Folder Sync installation uses a custom location. Uninstall that copy from its own uninstall.exe first, then run this installer again. Your user data and uninstall password are kept separately."
  Goto fs_user_migration_abort

fs_user_migration_launch_failed:
  IfSilent fs_user_migration_abort
  MessageBox MB_ICONSTOP|MB_OK "The previous per-user Folder Sync copy could not be started safely as the signed-in user. Close Folder Sync and uninstall the old copy manually, then run this installer again. The old installation has been left in place."
  Goto fs_user_migration_abort

fs_user_migration_invalid:
  IfSilent fs_user_migration_abort
  MessageBox MB_ICONSTOP|MB_OK "An invalid previous Folder Sync uninstall registration was found. No old program was executed. Remove the old per-user installation manually, then run this installer again."
  Goto fs_user_migration_abort

fs_user_migration_abort:
  SetErrorLevel 1
  Abort

fs_user_migration_done:
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Tauri writes the standard HKLM Programs and Features entry for perMachine.
  ; Remove stale values that could hide the entry or disable the Remove action.
  DeleteRegValue SHCTX "${UNINSTKEY}" "SystemComponent"
  DeleteRegValue SHCTX "${UNINSTKEY}" "NoRemove"

  ; Keep an existing per-user startup preference but point it at the new
  ; Program Files executable after migration.
  ReadRegStr $R0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "FolderSync"
  StrCmp $R0 "" fs_startup_migration_done
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "FolderSync" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" --startup"
fs_startup_migration_done:
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Updates must not prompt. Manual uninstalls remain password-gated.
  ${If} $UpdateMode = 1
    Goto fs_uninstall_password_done
  ${EndIf}

  ReadEnvStr $R0 "LOCALAPPDATA"
  StrCmp $R0 "" fs_uninstall_password_done
  IfFileExists "$R0\FolderSync\uninstall-password.ini" 0 fs_uninstall_password_done

  ; Password verification needs an interactive desktop. Never bypass it for
  ; a silent/passive uninstall when protection has been configured.
  ${If} $PassiveMode = 1
    Goto fs_uninstall_password_blocked
  ${EndIf}
  IfSilent fs_uninstall_password_blocked 0

  IfFileExists "$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" 0 fs_uninstall_password_blocked
  ClearErrors
  ; nsExec hides the PowerShell console; the Windows Forms password prompt stays visible.
  nsExec::Exec '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -STA -WindowStyle Hidden -ExecutionPolicy Bypass -File "$INSTDIR\resources\uninstall-password-check.ps1"'
  Pop $R1
  IfErrors fs_uninstall_password_blocked
  StrCmp $R1 "0" fs_uninstall_password_done fs_uninstall_password_blocked

fs_uninstall_password_blocked:
  IfSilent fs_uninstall_password_abort
  MessageBox MB_ICONSTOP|MB_OK "Folder Sync was not removed. The uninstall password could not be verified."
fs_uninstall_password_abort:
  SetErrorLevel 1
  Quit

fs_uninstall_password_done:
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Remove startup registration and the uninstall password record only on a
  ; true manual uninstall. An app update must preserve the startup preference.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "FolderSync"
    ReadEnvStr $R0 "LOCALAPPDATA"
    StrCmp $R0 "" fs_uninstall_password_cleanup_done
    Delete "$R0\FolderSync\uninstall-password.ini"
    RMDir "$R0\FolderSync"
  fs_uninstall_password_cleanup_done:
  ${EndIf}
!macroend
