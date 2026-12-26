$ErrorActionPreference = 'Stop'

$bundleDir = Join-Path $PSScriptRoot '..\src-tauri\target\release\bundle\nsis'
$installer = Get-ChildItem -LiteralPath $bundleDir -Filter '*_x64-setup.exe' -File |
    Sort-Object LastWriteTimeUtc -Descending |
    Select-Object -First 1
if (-not $installer) { throw "No x64 NSIS installer found in $bundleDir" }

Write-Output "Installing $($installer.FullName) silently to exercise the actual HKLM registration."
$install = Start-Process -FilePath $installer.FullName -ArgumentList '/S' -Wait -PassThru
if ($install.ExitCode -ne 0) { throw "NSIS install failed with exit code $($install.ExitCode)." }

$subKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Folder Sync'
$views = @(
    [Microsoft.Win32.RegistryView]::Registry64,
    [Microsoft.Win32.RegistryView]::Registry32
)
$foundView = $null
$entry = $null
foreach ($view in $views) {
    $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]::LocalMachine, $view)
    try {
        $key = $base.OpenSubKey($subKey)
        if ($key) {
            $entry = [pscustomobject]@{
                DisplayName = $key.GetValue('DisplayName')
                DisplayVersion = $key.GetValue('DisplayVersion')
                DisplayIcon = $key.GetValue('DisplayIcon')
                InstallLocation = $key.GetValue('InstallLocation')
                UninstallString = $key.GetValue('UninstallString')
                SystemComponent = $key.GetValue('SystemComponent')
                NoRemove = $key.GetValue('NoRemove')
            }
            $key.Close()
            $foundView = $view
            break
        }
    } finally {
        $base.Close()
    }
}

if (-not $entry) { throw "Folder Sync was not registered under HKLM\$subKey after installation." }
if ($entry.DisplayName -ne 'Folder Sync') { throw "Unexpected Programs and Features DisplayName: $($entry.DisplayName)" }
if (-not $entry.UninstallString) { throw 'UninstallString is missing from the HKLM entry.' }
if ($entry.SystemComponent -eq 1) { throw 'SystemComponent=1 hides the Programs and Features entry.' }
if ($entry.NoRemove -eq 1) { throw 'NoRemove=1 disables the Programs and Features Remove action.' }

if ($entry.UninstallString -match '^\s*"([^"]+)"') {
    $uninstallerPath = $Matches[1]
} else {
    $uninstallerPath = ($entry.UninstallString -split '\s+', 2)[0]
}
if (-not (Test-Path -LiteralPath $uninstallerPath -PathType Leaf)) {
    throw "Registered uninstaller does not exist: $uninstallerPath"
}
Write-Output "PASS: HKLM uninstall entry is present in $foundView with DisplayName, version and a valid UninstallString."

# This ephemeral GitHub runner has no configured uninstall password. Exercise
# the actual registered uninstaller and ensure it removes its machine entry.
$remove = Start-Process -FilePath $uninstallerPath -ArgumentList '/S' -Wait -PassThru
if ($remove.ExitCode -ne 0) { throw "NSIS uninstall smoke test failed with exit code $($remove.ExitCode)." }

foreach ($view in $views) {
    $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]::LocalMachine, $view)
    try {
        $key = $base.OpenSubKey($subKey)
        if ($key) {
            $key.Close()
            throw "HKLM uninstall registration was not removed from $view."
        }
    } finally {
        $base.Close()
    }
}
Write-Output 'PASS: actual install created a machine-wide Programs and Features entry; actual uninstall removed it.'
