!macro NSIS_HOOK_POSTINSTALL
  ; Reassert Tauri's standard Add/Remove Programs key in the current
  ; install context (SHCTX). currentUser installs resolve this to HKCU.
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}" "DisplayName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}" "DisplayIcon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\""
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}" "DisplayVersion" "${VERSION}"
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}" "Publisher" "${MANUFACTURER}"
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}" "NoModify" 1
  WriteRegDWORD SHCTX "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCTNAME}" "NoRepair" 1
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Keep automated update/uninstall flows working. Manual uninstalls are
  ; password-gated only when the user has explicitly configured a password.
  ${If} $UpdateMode = 1
    Goto fs_uninstall_password_done
  ${EndIf}

  ReadEnvStr $R0 "LOCALAPPDATA"
  StrCmp $R0 "" fs_uninstall_password_done
  IfFileExists "$R0\FolderSync\uninstall-password.ini" 0 fs_uninstall_password_done

  ; Password verification requires an interactive desktop. A silent or
  ; passive uninstall must not silently bypass the user's configured password.
  ${If} $PassiveMode = 1
    Goto fs_uninstall_password_blocked
  ${EndIf}
  IfSilent fs_uninstall_password_blocked 0

  IfFileExists "$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" 0 fs_uninstall_password_blocked
  ClearErrors
  ; nsExec runs console programs without showing a console window.
  ; The verifier's Windows Forms password dialog remains interactive.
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
  ; Remove only the uninstall password record; leave other user data intact.
  ${If} $UpdateMode <> 1
    ReadEnvStr $R0 "LOCALAPPDATA"
    StrCmp $R0 "" fs_uninstall_password_cleanup_done
    Delete "$R0\FolderSync\uninstall-password.ini"
    RMDir "$R0\FolderSync"
  fs_uninstall_password_cleanup_done:
  ${EndIf}
!macroend
