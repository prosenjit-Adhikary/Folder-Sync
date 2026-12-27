$ErrorActionPreference = 'Stop'
$subKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Folder Sync'
$registryViews = @([Microsoft.Win32.RegistryView]::Registry64, [Microsoft.Win32.RegistryView]::Registry32)

function Get-UninstallEntry([Microsoft.Win32.RegistryHive]$hive) {
    foreach ($view in $registryViews) {
        $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey($hive, $view)
        try {
            $key = $base.OpenSubKey($subKey)
            if ($key) {
                try {
                    return [pscustomobject]@{
                        View = $view
                        DisplayName = $key.GetValue('DisplayName')
                        DisplayVersion = $key.GetValue('DisplayVersion')
                        UninstallString = $key.GetValue('UninstallString')
                        InstallLocation = $key.GetValue('InstallLocation')
                        SystemComponent = $key.GetValue('SystemComponent')
                        NoRemove = $key.GetValue('NoRemove')
                    }
                } finally { $key.Close() }
            }
        } finally { $base.Close() }
    }
    return $null
}

function Get-UninstallerPath([string]$command) {
    if ($command -match '^\s*"([^"]+)"') { return $Matches[1] }
    return ($command -split '\s+', 2)[0]
}

# Install the last current-user release first, then exercise the v1.3.1
# migration to perMachine. This reproduces an upgrade from the shipped app.
$legacyInstaller = Join-Path $env:RUNNER_TEMP 'Folder.Sync_1.3.0_x64-setup.exe'
$legacyUrl = 'https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.3.0/Folder.Sync_1.3.0_x64-setup.exe'
Invoke-WebRequest -Uri $legacyUrl -OutFile $legacyInstaller
$legacySetup = Start-Process -FilePath $legacyInstaller -ArgumentList '/S' -Wait -PassThru
if ($legacySetup.ExitCode -ne 0) { throw "v1.3.0 current-user install failed: $($legacySetup.ExitCode)" }
$oldEntry = Get-UninstallEntry -hive ([Microsoft.Win32.RegistryHive]::CurrentUser)
if (-not $oldEntry -or $oldEntry.DisplayName -ne 'Folder Sync' -or $oldEntry.DisplayVersion -ne '1.3.0') {
    throw 'The legacy v1.3.0 per-user uninstall entry was not created as expected.'
}
if (-not $oldEntry.UninstallString) { throw 'The legacy per-user uninstall command is missing.' }
$oldUninstaller = Get-UninstallerPath $oldEntry.UninstallString
$oldInstallLocation = ([string]$oldEntry.InstallLocation).Trim('"')
$expectedPerUserLocation = Join-Path $env:LOCALAPPDATA 'Folder Sync'
if ($oldInstallLocation -ne $expectedPerUserLocation) { throw "Unexpected legacy install location: $oldInstallLocation" }
if (-not (Test-Path -LiteralPath $oldUninstaller -PathType Leaf)) { throw "Legacy uninstaller missing: $oldUninstaller" }

# A sentinel stands in for settings/password state that must survive the
# old uninstaller's /UPDATE path.
$userData = Join-Path $env:LOCALAPPDATA 'FolderSync'
New-Item -ItemType Directory -Path $userData -Force | Out-Null
$sentinel = Join-Path $userData 'migration-preserve-sentinel.txt'
Set-Content -LiteralPath $sentinel -Value 'preserve-across-per-user-to-machine migration' -NoNewline

$bundleDir = Join-Path $PSScriptRoot '..\src-tauri\target\release\bundle\nsis'
$installer = Get-ChildItem -LiteralPath $bundleDir -Filter '*_x64-setup.exe' -File |
    Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
if (-not $installer) { throw "No x64 NSIS installer found in $bundleDir" }
Write-Output 'Installing the new machine-wide candidate; setup must migrate the old HKCU install with /UPDATE.'
$install = Start-Process -FilePath $installer.FullName -ArgumentList '/S' -Wait -PassThru
if ($install.ExitCode -ne 0) { throw "Machine-wide NSIS install failed with exit code $($install.ExitCode)." }

$migratedUserEntry = Get-UninstallEntry -hive ([Microsoft.Win32.RegistryHive]::CurrentUser)
if ($migratedUserEntry) { throw 'The previous HKCU per-user uninstall registration remained after migration.' }
if (-not (Test-Path -LiteralPath $sentinel -PathType Leaf)) { throw 'User data sentinel was lost during migration.' }
Write-Output 'PASS: previous current-user installation was removed through an unelevated /UPDATE launch and user data was preserved.'

$machineEntry = Get-UninstallEntry -hive ([Microsoft.Win32.RegistryHive]::LocalMachine)
if (-not $machineEntry) { throw "Folder Sync was not registered under HKLM\$subKey after installation." }
if ($machineEntry.DisplayName -ne 'Folder Sync') { throw "Unexpected Programs and Features DisplayName: $($machineEntry.DisplayName)" }
if ($machineEntry.DisplayVersion -ne '1.3.1') { throw "Unexpected machine install version: $($machineEntry.DisplayVersion)" }
if (-not $machineEntry.UninstallString) { throw 'UninstallString is missing from the HKLM entry.' }
if ($machineEntry.SystemComponent -eq 1) { throw 'SystemComponent=1 hides the Programs and Features entry.' }
if ($machineEntry.NoRemove -eq 1) { throw 'NoRemove=1 disables the Programs and Features Remove action.' }
$uninstallerPath = Get-UninstallerPath $machineEntry.UninstallString
if (-not (Test-Path -LiteralPath $uninstallerPath -PathType Leaf)) { throw "Registered uninstaller does not exist: $uninstallerPath" }
Write-Output "PASS: HKLM uninstall entry is present in $($machineEntry.View), with an enabled Remove action and valid uninstaller."

# No password is configured on the disposable CI runner. Exercise the actual
# generated machine-wide uninstaller, then verify HKLM registry cleanup.
$remove = Start-Process -FilePath $uninstallerPath -ArgumentList '/S' -Wait -PassThru
if ($remove.ExitCode -ne 0) { throw "NSIS uninstall smoke test failed with exit code $($remove.ExitCode)." }
if (Get-UninstallEntry -hive ([Microsoft.Win32.RegistryHive]::LocalMachine)) {
    throw 'HKLM uninstall registration was not removed after running the registered uninstaller.'
}
Write-Output 'PASS: actual machine-wide uninstall removed its Programs and Features entry.'

Remove-Item -LiteralPath $sentinel -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $userData -Force -ErrorAction SilentlyContinue
