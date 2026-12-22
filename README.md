# Folder Sync

Windows desktop folder synchronization built with Rust + Tauri v2. The application header says **Made by Prosenjit Adhikary**.

## Download

**Folder Sync v1.0.0 is released.** Download the Windows 10/11 64-bit installer from the [GitHub Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.0.0), or download [Folder.Sync_1.0.0_x64-setup.exe](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.0.0/Folder.Sync_1.0.0_x64-setup.exe) directly.

## Sync modes

- **One-way Update:** copies new and changed files from Source to Destination. Destination-only files are left untouched. SHA-256 content comparison can be enabled or disabled.
- **Two-way Update:** copies new files in either direction and propagates a change from the side that changed since the last successful sync. SHA-256 is always used with a saved baseline so the app can distinguish one-sided edits from conflicting edits.
- If the same file changed differently on both sides, or a previously synchronized file is missing on one side, the app reports a conflict and does not overwrite the remaining copy. Deletions are not propagated in either mode.
- The two-way baseline is stored in the current Windows user's %LOCALAPPDATA%\FolderSync\state directory. It is specific to this PC/user and this folder pair. For a folder pair, run one Folder Sync instance from one PC; do not run independent two-way schedulers from multiple PCs against the same pair.

Other features: manual and configurable automatic sync (10 seconds to 24 hours); local folders or SMB/UNC destinations (for example, \\ServerName\SharedFolder); temporary-file copies and safe replacement/rollback; retries; live and persistent logs; system tray; close-to-tray; optional Windows sign-in startup; saved settings; compact resizable window.

## Build on Windows 10/11

Requirements: Node.js 22, Rust stable/MSVC, Microsoft C++ Build Tools, WebView2 Runtime.

    npm install
    npm run tauri -- dev
    npm run tauri -- build --bundles nsis

Installer output: src-tauri\target\release\bundle\nsis\. GitHub Actions builds the installer and uploads the Folder-Sync-Windows-Installer artifact.

Safety: source and destination cannot be identical or nested. Source symlinks are skipped and destination symlinks rejected. Two-way history must remain available for reliable change/conflict detection; if the history file is lost, the next two-way sync treats files already present on both sides with different contents as conflicts. SMB backup-rename fallback is recoverable, but not atomic on every server/filesystem. Use UNC paths and a Windows account with share access.

Read PROGRESS.md and RESUME.md before continuing work.
