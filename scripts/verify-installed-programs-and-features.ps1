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

function Invoke-InstallerProcess {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [Parameter(Mandatory = $true)][string]$Arguments,
        [Parameter(Mandatory = $true)][string]$Description,
        [ValidateRange(1, 1800)][int]$TimeoutSeconds = 300,
        [string]$InstallerLogPath,
        [switch]$RunElevated
    )

    Write-Output "START: $Description (timeout: $TimeoutSeconds seconds)"
    if ($InstallerLogPath) {
        $Arguments = "$Arguments /LOG=`"$InstallerLogPath`""
        Write-Output "NSIS diagnostic log: $InstallerLogPath"
    }

    if ($RunElevated) {
        $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
        $currentPrincipal = [Security.Principal.WindowsPrincipal]::new($identity)
        if (-not $currentPrincipal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        # On a non-elevated runner, use an interactive highest-privilege task.
        # An already-elevated CI process must launch NSIS directly: a nested
        # scheduled task can inherit session/desktop state that blocks setup.
        $taskName = "FolderSync-CI-$([guid]::NewGuid().ToString('N'))"
        $workingDirectory = Split-Path -Parent $FilePath
        $action = New-ScheduledTaskAction -Execute $FilePath -Argument $Arguments -WorkingDirectory $workingDirectory
        $principal = New-ScheduledTaskPrincipal -UserId $identity.Name -LogonType Interactive -RunLevel Highest
        $settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit (New-TimeSpan -Seconds $TimeoutSeconds) -MultipleInstances IgnoreNew
        $registered = $false
        try {
            Register-ScheduledTask -TaskName $taskName -Action $action -Principal $principal -Settings $settings -Force | Out-Null
            $registered = $true
            $startedAt = Get-Date
            Start-ScheduledTask -TaskName $taskName

            $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
            $launchDeadline = [DateTime]::UtcNow.AddSeconds(30)
            $completed = $false
            $exitCode = $null
            $diagnosticsEmitted = $false
            while ([DateTime]::UtcNow -lt $deadline) {
                $task = Get-ScheduledTask -TaskName $taskName
                $info = Get-ScheduledTaskInfo -TaskName $taskName
                if ($info.LastRunTime -ge $startedAt.AddSeconds(-2)) {
                    if ($task.State -ne 'Running') {
                        $exitCode = [int]$info.LastTaskResult
                        $completed = $true
                        break
                    }

                    # Capture the first live snapshot while the installer is
                    # still running. This distinguishes a task that never
                    # launches NSIS from a setup/uninstaller child-process
                    # deadlock without waiting for the full timeout.
                    if (-not $diagnosticsEmitted -and [DateTime]::UtcNow -ge $startedAt.ToUniversalTime().AddSeconds(30)) {
                        $diagnosticsEmitted = $true
                        Write-Warning "Elevated task is still running after 30 seconds: state=$($task.State); lastRun=$($info.LastRunTime); lastTaskResult=$($info.LastTaskResult)"
                        Write-Output "Task principal: user=$($task.Principal.UserId); logonType=$($task.Principal.LogonType); runLevel=$($task.Principal.RunLevel)"
                        $currentIdentity = [Security.Principal.WindowsIdentity]::GetCurrent()
                        $currentPrincipal = [Security.Principal.WindowsPrincipal]::new($currentIdentity)
                        $shellProcess = Get-Process -Name explorer -ErrorAction SilentlyContinue |
                            Select-Object Id, SessionId, StartTime
                        Write-Output "Runner security: identity=$($currentIdentity.Name); administratorRole=$($currentPrincipal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)); powershellSessionId=$((Get-Process -Id $PID).SessionId)"
                        if ($shellProcess) {
                            Write-Output "Interactive Explorer sessions:"
                            $shellProcess | Format-Table -AutoSize | Out-String | Write-Output
                        } else {
                            Write-Warning 'No Explorer shell process is present on this runner.'
                        }
                        Write-Output "Task action: executable=$($task.Actions[0].Execute); arguments=$($task.Actions[0].Arguments); workingDirectory=$($task.Actions[0].WorkingDirectory)"
                        $matchingProcesses = Get-CimInstance Win32_Process |
                            Where-Object { $_.Name -match 'Folder|setup|uninst|consent|credential' } |
                            Select-Object ProcessId, ParentProcessId, SessionId, Name, ExecutablePath, CommandLine
                        if ($matchingProcesses) {
                            $matchingProcesses | Format-List | Out-String | Write-Output
                        } else {
                            Write-Warning 'No installer or uninstaller process was visible while the scheduled task remained Running.'
                        }
                        if ($InstallerLogPath -and (Test-Path -LiteralPath $InstallerLogPath)) {
                            Get-Content -LiteralPath $InstallerLogPath -Tail 100 | ForEach-Object { Write-Output "NSIS: $_" }
                        } else {
                            Write-Warning 'NSIS log has not been created while the scheduled task remains Running.'
                        }
                    }
                } elseif ([DateTime]::UtcNow -ge $launchDeadline) {
                    throw "Elevated scheduled task did not start for $Description. The runner may not have an interactive logon session."
                }
                Start-Sleep -Milliseconds 500
            }

            if (-not $completed) {
                try { Stop-ScheduledTask -TaskName $taskName -ErrorAction SilentlyContinue } catch {}
                if ($InstallerLogPath -and (Test-Path -LiteralPath $InstallerLogPath)) {
                    Write-Warning "Last NSIS installer log lines for ${Description}:"
                    Get-Content -LiteralPath $InstallerLogPath -Tail 100 | ForEach-Object { Write-Output "NSIS: $_" }
                }
                throw "$Description exceeded its $TimeoutSeconds-second elevated execution timeout."
            }
            if ($exitCode -ne 0) {
                if ($InstallerLogPath -and (Test-Path -LiteralPath $InstallerLogPath)) {
                    Write-Warning "Last NSIS installer log lines for ${Description}:"
                    Get-Content -LiteralPath $InstallerLogPath -Tail 100 | ForEach-Object { Write-Output "NSIS: $_" }
                }
                throw "$Description failed in its elevated scheduled task with result code $exitCode."
            }
            Write-Output "PASS: $Description (elevated scheduled task result 0)"
        } finally {
            if ($registered) {
                try { Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue } catch {}
            }
        }
        return
        }
        Write-Output 'The current CI process is already elevated; launching the installer directly.'
    }

    $workingDirectory = Split-Path -Parent $FilePath
    $process = Start-Process -FilePath $FilePath -ArgumentList $Arguments -WorkingDirectory $workingDirectory -PassThru
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $nextDiagnosticSeconds = 30
    try {
        while (-not $process.WaitForExit(500)) {
            if ($timer.Elapsed.TotalSeconds -ge $nextDiagnosticSeconds) {
                $process.Refresh()
                Write-Warning "$Description is still running after $nextDiagnosticSeconds seconds (pid=$($process.Id), responding=$($process.Responding), mainWindow=$($process.MainWindowTitle))."
                $allProcesses = @(Get-CimInstance -ClassName Win32_Process -ErrorAction SilentlyContinue)
                $processIds = [System.Collections.Generic.HashSet[int]]::new()
                [void]$processIds.Add([int]$process.Id)
                $changed = $true
                while ($changed) {
                    $changed = $false
                    foreach ($candidate in $allProcesses) {
                        if ($processIds.Contains([int]$candidate.ParentProcessId) -and
                            $processIds.Add([int]$candidate.ProcessId)) {
                            $changed = $true
                        }
                    }
                }
                $children = $allProcesses |
                    Where-Object { $processIds.Contains([int]$_.ProcessId) } |
                    Select-Object ProcessId, ParentProcessId, SessionId, Name, ExecutablePath, CommandLine
                if ($children) {
                    Write-Output "Installer process tree for ${Description}:"
                    $children | Format-List | Out-String | Write-Output
                } else {
                    Write-Warning "No process snapshot was available for $Description."
                }
                $explorer = Get-Process -Name explorer -ErrorAction SilentlyContinue |
                    Select-Object Id, SessionId, StartTime
                if ($explorer) {
                    Write-Output "Interactive Explorer sessions:"
                    $explorer | Format-Table -AutoSize | Out-String | Write-Output
                }
                if ($InstallerLogPath -and (Test-Path -LiteralPath $InstallerLogPath)) {
                    Get-Content -LiteralPath $InstallerLogPath -Tail 80 |
                        ForEach-Object { Write-Output "NSIS: $_" }
                } else {
                    Write-Warning "NSIS log has not been created for $Description."
                }
                $nextDiagnosticSeconds += 30
            }
            if ($timer.Elapsed.TotalSeconds -ge $TimeoutSeconds) { break }
        }
        if (-not $process.HasExited) {
            Write-Warning "$Description exceeded its $TimeoutSeconds-second timeout; terminating the process."
            try { $process.Kill($true) } catch {
                try { $process.Kill() } catch { Write-Warning "Could not terminate process $($process.Id): $_" }
            }
            $process.WaitForExit()
            if ($InstallerLogPath -and (Test-Path -LiteralPath $InstallerLogPath)) {
                Write-Warning "Last NSIS installer log lines for ${Description}:"
                Get-Content -LiteralPath $InstallerLogPath -Tail 100 | ForEach-Object { Write-Output "NSIS: $_" }
            }
            throw "$Description timed out."
        }

        $process.WaitForExit()
        if ($process.ExitCode -ne 0) {
            throw "$Description failed with exit code $($process.ExitCode)."
        }
        Write-Output "PASS: $Description (exit code 0)"
    } finally {
        $process.Dispose()
    }
}

# Install the last current-user release first, then exercise the v1.3.1
# migration to perMachine. This reproduces an upgrade from the shipped app.
$legacyInstaller = Join-Path $env:RUNNER_TEMP 'Folder.Sync_1.3.0_x64-setup.exe'
$legacyUrl = 'https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.3.0/Folder.Sync_1.3.0_x64-setup.exe'
Write-Output "Downloading legacy installer from $legacyUrl (timeout: 120 seconds)."
Invoke-WebRequest -Uri $legacyUrl -OutFile $legacyInstaller -TimeoutSec 120
if (-not (Test-Path -LiteralPath $legacyInstaller -PathType Leaf)) { throw 'Legacy installer download did not produce a file.' }
Invoke-InstallerProcess -FilePath $legacyInstaller -Arguments '/S' -Description 'Install legacy v1.3.0 per-user release' -TimeoutSeconds 300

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

# Seed the real startup value to verify that the migration rewrites it to the
# machine-wide executable and that a later manual uninstall removes it.
$runKeyPath = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
New-Item -Path $runKeyPath -Force | Out-Null
$legacyExecutable = Join-Path $oldInstallLocation 'Folder Sync.exe'
$legacyStartup = '"' + $legacyExecutable + '" --startup'
New-ItemProperty -Path $runKeyPath -Name 'FolderSync' -Value $legacyStartup -PropertyType String -Force | Out-Null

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
$migrationLog = Join-Path $env:RUNNER_TEMP 'folder-sync-v1.3.1-migration-nsis.log'
Invoke-InstallerProcess -FilePath $installer.FullName -Arguments '/S' -Description 'Install v1.3.1 machine-wide candidate and migrate v1.3.0' -TimeoutSeconds 300 -InstallerLogPath $migrationLog -RunElevated

# RunAsUser starts the previous uninstaller asynchronously in the user's
# session. Give that unelevated process a bounded window to remove its HKCU
# registration after the new machine-wide installer has returned.
$migrationDeadline = [DateTime]::UtcNow.AddSeconds(60)
$migratedUserEntry = Get-UninstallEntry -hive ([Microsoft.Win32.RegistryHive]::CurrentUser)
while ($migratedUserEntry -and [DateTime]::UtcNow -lt $migrationDeadline) {
    Start-Sleep -Milliseconds 500
    $migratedUserEntry = Get-UninstallEntry -hive ([Microsoft.Win32.RegistryHive]::CurrentUser)
}
if ($migratedUserEntry) {
    throw 'The previous HKCU per-user uninstall registration remained 60 seconds after migration launch.'
}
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

$machineInstallLocation = ([string]$machineEntry.InstallLocation).Trim('"')
$machineExecutable = Join-Path $machineInstallLocation 'Folder Sync.exe'
$expectedStartup = '"' + $machineExecutable + '" --startup'
$startupAfterMigration = Get-ItemProperty -Path $runKeyPath -Name 'FolderSync' -ErrorAction SilentlyContinue
if (-not $startupAfterMigration -or $startupAfterMigration.FolderSync -ne $expectedStartup) {
    throw 'Startup registry value was not migrated to the machine-wide Folder Sync executable.'
}
Write-Output 'PASS: existing startup preference now targets the machine-wide executable.'

# No password is configured on the disposable CI runner. Exercise the actual
# generated machine-wide uninstaller, then verify HKLM and startup cleanup.
$uninstallLog = Join-Path $env:RUNNER_TEMP 'folder-sync-v1.3.1-uninstall-nsis.log'
Invoke-InstallerProcess -FilePath $uninstallerPath -Arguments '/S' -Description 'Run registered v1.3.1 uninstaller' -TimeoutSeconds 300 -InstallerLogPath $uninstallLog -RunElevated
if (Get-UninstallEntry -hive ([Microsoft.Win32.RegistryHive]::LocalMachine)) {
    throw 'HKLM uninstall registration was not removed after running the registered uninstaller.'
}
$startupAfterUninstall = Get-ItemProperty -Path $runKeyPath -Name 'FolderSync' -ErrorAction SilentlyContinue
if ($startupAfterUninstall) {
    throw 'Manual uninstall left the FolderSync startup registry entry behind.'
}
Write-Output 'PASS: actual machine-wide uninstall removed its Programs and Features entry and startup registration.'

Remove-Item -LiteralPath $sentinel -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $userData -Force -ErrorAction SilentlyContinue
