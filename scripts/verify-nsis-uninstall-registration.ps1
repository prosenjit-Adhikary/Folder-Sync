$ErrorActionPreference = 'Stop'
$hookPath = Join-Path $PSScriptRoot '..\src-tauri\windows\installer-hooks.nsh'
$hook = Get-Content -LiteralPath $hookPath -Raw
$key = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\' + '${PRODUCTNAME}'
$required = @(
    '!macro NSIS_HOOK_POSTINSTALL',
    'WriteRegStr SHCTX "' + $key + '" "DisplayName"',
    'WriteRegStr SHCTX "' + $key + '" "DisplayIcon"',
    'WriteRegStr SHCTX "' + $key + '" "DisplayVersion"',
    'WriteRegStr SHCTX "' + $key + '" "Publisher"',
    'WriteRegStr SHCTX "' + $key + '" "InstallLocation"',
    'WriteRegStr SHCTX "' + $key + '" "UninstallString"',
    'WriteRegDWORD SHCTX "' + $key + '" "NoModify" 1',
    'WriteRegDWORD SHCTX "' + $key + '" "NoRepair" 1',
    '!macro NSIS_HOOK_PREUNINSTALL',
    'nsExec::Exec',
    'fs_uninstall_password_blocked:',
    '!macro NSIS_HOOK_POSTUNINSTALL'
)
foreach ($item in $required) {
    if (-not $hook.Contains($item)) { throw "NSIS uninstall verification failed. Missing: $item" }
}
if ($hook -match '(?im)^\s*WriteReg(?:Str|DWORD)\s+HKLM\s+.*CurrentVersion\\Uninstall') {
    throw 'A current-user install must not create an HKLM uninstall registration.'
}
if ($hook -match '(?im)^\s*ExecWait\s+.*powershell') {
    throw 'PowerShell must be launched through nsExec to avoid a visible console flash.'
}
if ($hook -match '(?im)^\s*WriteReg(?:Str|DWORD)\s+.*"QuietUninstallString"') {
    throw 'Do not register a silent uninstaller that can bypass the interactive password gate.'
}
Write-Output 'PASS: per-user uninstall entry, hidden verifier launch and interactive password guard are present.'
