$ErrorActionPreference = 'Stop'
try {
    if ($args.Count -gt 0 -and $args[0] -eq '-SelfTest') {
        $passwordBytes = [System.Text.Encoding]::Unicode.GetBytes('CorrectHorse9!')
        $saltBytes = [System.Text.Encoding]::Unicode.GetBytes(('0123456789abcdef' * 4))
        $kdf = [System.Security.Cryptography.Rfc2898DeriveBytes]::new(
            $passwordBytes,
            $saltBytes,
            180000,
            [System.Security.Cryptography.HashAlgorithmName]::SHA256
        )
        $actual = $kdf.GetBytes(32)
        $kdf.Dispose()
        $actualHex = [System.BitConverter]::ToString($actual).Replace('-', '').ToLowerInvariant()
        [Array]::Clear($passwordBytes, 0, $passwordBytes.Length)
        [Array]::Clear($saltBytes, 0, $saltBytes.Length)
        [Array]::Clear($actual, 0, $actual.Length)
        if ($actualHex -eq '74d30a15db4af1bf1169215b777245ffaa6eee0d5912ca49d9ce4462e4538d77') { exit 0 }
        exit 1
    }

    Add-Type -AssemblyName System.Windows.Forms
    Add-Type -AssemblyName System.Drawing

    $settingsPath = Join-Path $env:LOCALAPPDATA 'FolderSync\uninstall-password.ini'
    $settingsItem = Get-Item -LiteralPath $settingsPath -Force
    if ($settingsItem.PSIsContainer -or
        (($settingsItem.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) -or
        $settingsItem.Length -gt 512) {
        exit 3
    }
    $values = @{}
    foreach ($line in [System.IO.File]::ReadAllLines($settingsPath)) {
        if ($line -match '^(Salt|Hash|Iterations)=([A-Za-z0-9]+)$') {
            $values[$matches[1]] = $matches[2]
        }
    }

    $salt = [string]$values['Salt']
    $expectedHex = [string]$values['Hash']
    $iterations = 180000
    if ($salt -notmatch '^[0-9a-f]{64}$' -or
        $expectedHex -notmatch '^[0-9a-f]{64}$' -or
        [string]$values['Iterations'] -ne [string]$iterations) {
        exit 3
    }

    $expected = New-Object byte[] 32
    for ($i = 0; $i -lt 32; $i++) {
        $expected[$i] = [Convert]::ToByte($expectedHex.Substring($i * 2, 2), 16)
    }

    for ($attempt = 1; $attempt -le 3; $attempt++) {
        $form = [System.Windows.Forms.Form]::new()
        $form.Text = 'Folder Sync - Uninstall'
        $form.StartPosition = 'CenterScreen'
        $form.FormBorderStyle = 'FixedDialog'
        $form.MaximizeBox = $false
        $form.MinimizeBox = $false
        $form.TopMost = $true
        $form.ClientSize = [System.Drawing.Size]::new(390, 145)

        $label = [System.Windows.Forms.Label]::new()
        $label.Text = 'Enter the uninstall password:'
        $label.AutoSize = $true
        $label.Location = [System.Drawing.Point]::new(16, 18)

        $inputBox = [System.Windows.Forms.TextBox]::new()
        $inputBox.UseSystemPasswordChar = $true
        $inputBox.MaxLength = 128
        $inputBox.Width = 355
        $inputBox.Location = [System.Drawing.Point]::new(16, 48)

        $verifyButton = [System.Windows.Forms.Button]::new()
        $verifyButton.Text = 'Verify'
        $verifyButton.DialogResult = [System.Windows.Forms.DialogResult]::OK
        $verifyButton.Location = [System.Drawing.Point]::new(205, 95)

        $cancelButton = [System.Windows.Forms.Button]::new()
        $cancelButton.Text = 'Cancel'
        $cancelButton.DialogResult = [System.Windows.Forms.DialogResult]::Cancel
        $cancelButton.Location = [System.Drawing.Point]::new(296, 95)

        $form.Controls.AddRange([System.Windows.Forms.Control[]]@(
            $label, $inputBox, $verifyButton, $cancelButton
        ))
        $form.AcceptButton = $verifyButton
        $form.CancelButton = $cancelButton
        $form.Add_Shown({ $inputBox.Focus() })

        $dialogResult = $form.ShowDialog()
        $password = [string]$inputBox.Text
        $inputBox.Clear()
        $form.Dispose()

        if ($dialogResult -ne [System.Windows.Forms.DialogResult]::OK) {
            [Array]::Clear($expected, 0, $expected.Length)
            exit 2
        }
        if ($password.Length -lt 8 -or $password.Length -gt 128 -or
            $password -match '[^\x20-\x7e]') {
            $password = $null
            [System.Windows.Forms.MessageBox]::Show(
                'Use 8-128 printable ASCII characters.',
                'Folder Sync'
            ) | Out-Null
            continue
        }

        # Rust stores the KDF input as UTF-16LE. Windows PowerShell's Unicode
        # encoding uses the same byte order, keeping both verifiers identical.
        $passwordBytes = [System.Text.Encoding]::Unicode.GetBytes($password)
        $saltBytes = [System.Text.Encoding]::Unicode.GetBytes($salt)
        $password = $null
        $kdf = [System.Security.Cryptography.Rfc2898DeriveBytes]::new(
            $passwordBytes,
            $saltBytes,
            $iterations,
            [System.Security.Cryptography.HashAlgorithmName]::SHA256
        )
        $actual = $kdf.GetBytes(32)
        $kdf.Dispose()
        [Array]::Clear($passwordBytes, 0, $passwordBytes.Length)
        [Array]::Clear($saltBytes, 0, $saltBytes.Length)

        $difference = 0
        for ($i = 0; $i -lt 32; $i++) {
            $difference = $difference -bor ($actual[$i] -bxor $expected[$i])
        }
        [Array]::Clear($actual, 0, $actual.Length)

        if ($difference -eq 0) {
            [Array]::Clear($expected, 0, $expected.Length)
            exit 0
        }
        if ($attempt -lt 3) {
            [System.Windows.Forms.MessageBox]::Show(
                ('Password incorrect. Attempts remaining: ' + (3 - $attempt)),
                'Folder Sync'
            ) | Out-Null
        }
    }

    [Array]::Clear($expected, 0, $expected.Length)
    [System.Windows.Forms.MessageBox]::Show(
        'Password verification failed. Uninstall cancelled.',
        'Folder Sync'
    ) | Out-Null
    exit 1
}
catch {
    exit 3
}
