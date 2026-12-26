$ErrorActionPreference = 'Stop'
$hookPath = Join-Path $PSScriptRoot '..\\src-tauri\\windows\\installer-hooks.nsh'
$hook = Get-Content -LiteralPath $hookPath -Raw
$configPath = Join-Path $PSScriptRoot '..\\src-tauri\\tauri.conf.json'
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json

if ($config.bundle.windows.nsis.installMode -ne 'currentUser') {
    throw 'Folder Sync is expected to use a current-user NSIS install; do not silently switch to a machine-wide install.'
}

$required = @(
    '!macro NSIS_HOOK_POSTINSTALL',
    'DeleteRegValue SHCTX "${UNINSTKEY}" "SystemComponent"',
    'DeleteRegValue SHCTX "${UNINSTKEY}" "NoRemove"',
    'WriteRegStr SHCTX "${UNINSTKEY}" "DisplayName" "${PRODUCTNAME}"',
    'WriteRegStr SHCTX "${UNINSTKEY}" "DisplayIcon"',
    'WriteRegStr SHCTX "${UNINSTKEY}" "DisplayVersion"',
    'WriteRegStr SHCTX "${UNINSTKEY}" "Publisher"',
    'WriteRegStr SHCTX "${UNINSTKEY}" "InstallLocation"',
    'WriteRegStr SHCTX "${UNINSTKEY}" "UninstallString"',
    'WriteRegDWORD SHCTX "${UNINSTKEY}" "NoModify" 1',
    'WriteRegDWORD SHCTX "${UNINSTKEY}" "NoRepair" 1',
    '!macro NSIS_HOOK_PREUNINSTALL',
    'nsExec::Exec',
    'fs_uninstall_password_blocked:',
    '!macro NSIS_HOOK_POSTUNINSTALL'
)
foreach ($item in $required) {
    if (-not $hook.Contains($item)) { throw "NSIS uninstall verification failed. Missing: $item" }
}
if ($hook -match '(?im)^\\s*WriteReg(?:Str|DWORD)\\s+HKLM\\s+.*CurrentVersion\\\\Uninstall') {
    throw 'A current-user install must not create an HKLM uninstall registration.'
}
if ($hook -match '(?im)^\\s*WriteRegDWORD\\s+.*"NoRemove"\\s+1') {
    throw 'NoRemove=1 would hide or disable the Control Panel uninstall action.'
}
if ($hook -match '(?im)^\\s*WriteRegDWORD\\s+.*"SystemComponent"\\s+1') {
    throw 'SystemComponent=1 would hide Folder Sync from Programs and Features.'
}
if ($hook -match '(?im)^\\s*ExecWait\\s+.*powershell') {
    throw 'PowerShell must be launched through nsExec to avoid a visible console flash.'
}
if ($hook -match '(?im)^\\s*WriteReg(?:Str|DWORD)\\s+.*"QuietUninstallString"') {
    throw 'Do not register a silent uninstaller that can bypass the interactive password gate.'
}
Write-Output 'PASS: Tauri uninstall key is visible, Remove is enabled, hidden verifier and interactive password guard are present.'
