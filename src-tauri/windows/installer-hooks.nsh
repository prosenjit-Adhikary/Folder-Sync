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
  StrCmp $R2 '"'"' 0 fs_user_migration_path_normalized
  StrCpy $R1 $R1 -1 1
fs_user_migration_path_normalized:
  StrCmp $R1 "$LOCALAPPDATA\\${PRODUCTNAME}" 0 fs_user_migration_custom_path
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

  ; RunAsUser is asynchronous. Wait until the previous HKCU uninstall key is
  ; removed before continuing with the new machine-wide installation.
  StrCpy $R3 0
fs_user_migration_wait:
  ReadRegStr $R4 HKCU "${UNINSTKEY}" "DisplayName"
  StrCmp $R4 "" fs_user_migration_done
  IntOp $R3 $R3 + 1
  IntCmp $R3 1200 fs_user_migration_timeout fs_user_migration_poll fs_user_migration_timeout
fs_user_migration_poll:
  Sleep 200
  Goto fs_user_migration_wait

fs_user_migration_app_running:
  MessageBox MB_ICONSTOP|MB_OK "Close Folder Sync before installing the machine-wide version, then run this installer again. The existing installation has been left untouched."
  Abort

fs_user_migration_custom_path:
  MessageBox MB_ICONSTOP|MB_OK "A previous per-user Folder Sync installation uses a custom location. Uninstall that copy from its own uninstall.exe first, then run this installer again. Your user data and uninstall password are kept separately."
  Abort

fs_user_migration_launch_failed:
  MessageBox MB_ICONSTOP|MB_OK "The previous per-user Folder Sync copy could not be started safely as the signed-in user. Close Folder Sync and uninstall the old copy manually, then run this installer again. The old installation has been left in place."
  Abort

fs_user_migration_timeout:
  MessageBox MB_ICONSTOP|MB_OK "The previous per-user Folder Sync uninstall did not finish. The old installation has been left in place. Close Folder Sync, uninstall it manually, then run this installer again."
  Abort

fs_user_migration_invalid:
  MessageBox MB_ICONSTOP|MB_OK "An invalid previous Folder Sync uninstall registration was found. No old program was executed. Remove the old per-user installation manually, then run this installer again."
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
  MessageBox MB_ICONSTOP|MB_OK "Folder Sync was not removed. The uninstall password could not be verified."
  SetErrorLevel 1
  Quit

fs_uninstall_password_done:
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Remove only the uninstall password record on a true manual uninstall.
  ${If} $UpdateMode <> 1
    ReadEnvStr $R0 "LOCALAPPDATA"
    StrCmp $R0 "" fs_uninstall_password_cleanup_done
    Delete "$R0\FolderSync\uninstall-password.ini"
    RMDir "$R0\FolderSync"
  fs_uninstall_password_cleanup_done:
  ${EndIf}
!macroend
