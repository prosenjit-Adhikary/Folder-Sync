$ErrorActionPreference = 'Stop'
$hookPath = Join-Path $PSScriptRoot '..\src-tauri\windows\installer-hooks.nsh'
$hook = Get-Content -LiteralPath $hookPath -Raw
$configPath = Join-Path $PSScriptRoot '..\src-tauri\tauri.conf.json'
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json

if ($config.bundle.windows.nsis.installMode -ne 'perMachine') {
    throw 'Control Panel support requires a perMachine install registered under HKLM.'
}

$required = @(
    '!macro NSIS_HOOK_PREINSTALL',
    'ReadRegStr $R0 HKCU "${UNINSTKEY}" "UninstallString"',
    'ReadRegStr $R1 HKCU "${UNINSTKEY}" "InstallLocation"',
    'StrCpy $R2 $R1 1 0',
    'fs_user_migration_path_normalized:',
    'StrCmp $R1 "$LOCALAPPDATA\${PRODUCTNAME}" 0 fs_user_migration_custom_path',
    'nsis_tauri_utils::FindProcess "${MAINBINARYNAME}.exe"',
    'nsis_tauri_utils::RunAsUser "$R1\uninstall.exe" "/S /UPDATE"',
    '; RunAsUser launches the old uninstaller in the interactive user''s',
    '!macro NSIS_HOOK_POSTINSTALL',
    'DeleteRegValue SHCTX "${UNINSTKEY}" "SystemComponent"',
    'DeleteRegValue SHCTX "${UNINSTKEY}" "NoRemove"',
    'Software\Microsoft\Windows\CurrentVersion\Run',
    '!macro NSIS_HOOK_PREUNINSTALL',
    'nsExec::Exec',
    'fs_uninstall_password_blocked:',
    '!macro NSIS_HOOK_POSTUNINSTALL',
    'DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "FolderSync"'
)
foreach ($item in $required) {
    if (-not $hook.Contains($item)) { throw "NSIS installer verification failed. Missing: $item" }
}
if ($hook -match '(?im)^\s*ExecWait\s+.*uninstall\.exe') {
    throw 'Do not execute the previous per-user uninstaller with the elevated installer token.'
}
if ($hook -match '(?im)^\s*WriteRegDWORD\s+.*"NoRemove"\s+1') {
    throw 'NoRemove=1 would disable the Control Panel uninstall action.'
}
if ($hook -match '(?im)^\s*WriteRegDWORD\s+.*"SystemComponent"\s+1') {
    throw 'SystemComponent=1 would hide Folder Sync from Programs and Features.'
}
if ($hook -match '(?im)^\s*ExecWait\s+.*powershell') {
    throw 'PowerShell must be launched through nsExec to avoid a visible console flash.'
}
if ($hook -match '(?im)^\s*WriteReg(?:Str|DWORD)\s+.*"QuietUninstallString"') {
    throw 'Do not register a silent uninstaller that can bypass the interactive password gate.'
}
$postUninstall = $hook.Substring($hook.IndexOf('!macro NSIS_HOOK_POSTUNINSTALL'))
if ($postUninstall -notmatch '(?s)\$\{If\} \$UpdateMode <> 1.*?DeleteRegValue HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Run" "FolderSync"') {
    throw 'Manual uninstall must remove the FolderSync startup value without removing it during update mode.'
}
foreach ($label in @('fs_user_migration_app_running:', 'fs_user_migration_custom_path:', 'fs_user_migration_launch_failed:', 'fs_user_migration_invalid:')) {
    $pattern = '(?s)' + [regex]::Escape($label) + '\s*IfSilent fs_user_migration_abort'
    if ($hook -notmatch $pattern) {
        throw "Silent migration failure must abort without opening a MessageBox: $label"
    }
}
if ($hook -notmatch '(?s)fs_uninstall_password_blocked:\s*IfSilent fs_uninstall_password_abort') {
    throw 'Silent password-protected uninstall must fail without opening a modal MessageBox.'
}

Write-Output 'PASS: machine-wide Programs and Features registration, safe unelevated legacy migration, hidden verifier startup cleanup, and interactive password protection are configured.'
