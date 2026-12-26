!macro NSIS_HOOK_PREINSTALL
  ; Migrate an older current-user install before registering the machine-wide
  ; copy. /UPDATE preserves the user config, themes and password record.
  ReadRegStr $R0 HKCU "${UNINSTKEY}" "UninstallString"
  StrCmp $R0 "" fs_user_install_migration_done
  ClearErrors
  ExecWait '$R0 /S /UPDATE' $R1
  IfErrors fs_user_install_migration_failed
  StrCmp $R1 "0" fs_user_install_migration_done fs_user_install_migration_failed

fs_user_install_migration_failed:
  MessageBox MB_ICONSTOP|MB_OK "The previous per-user Folder Sync installation could not be migrated. Close Folder Sync and run this installer again. The old installation has been left in place."
  Abort

fs_user_install_migration_done:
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
