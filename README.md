# Folder Sync

Windows desktop folder synchronization built with Rust + Tauri v2.

Features: one-way update sync from a local folder to a local destination or SMB/UNC share (for example, `\\ServerName\SharedFolder`); manual and 60-second automatic sync; optional SHA-256; copy-to-temp and Windows ReplaceFileW/backup rollback; retries; live and persistent logs; system tray; close-to-tray; optional Windows sign-in startup; saved settings. Destination-only files are never deleted.

## Build on Windows 10/11
Requirements: Node.js 22, Rust stable/MSVC, Microsoft C++ Build Tools, WebView2 Runtime.

```powershell
npm install
npm run tauri -- dev
npm run tauri -- build --bundles nsis
```

Installer output: `src-tauri\target\release\bundle\nsis\`. GitHub Actions builds the installer and uploads the `Folder-Sync-Windows-Installer` artifact.

Safety: source and destination cannot be identical or nested. Source symlinks are skipped and destination symlinks rejected. SMB backup-rename fallback is recoverable, but not atomic on every server/filesystem. Use UNC paths and a Windows account with share access.

Read PROGRESS.md and RESUME.md before continuing work.