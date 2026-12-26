# Folder Sync

Windows desktop folder synchronization built with Rust + Tauri v2.

## Sync modes and safety

- One-way Update copies new and changed files from Source to Destination. Destination-only files are never deleted.
- Two-way Update copies new files in either direction and propagates one-sided changes using SHA-256 history. A missing file on one side is treated as a possible deletion and protected rather than silently propagated.
- Conflict resolution supports Manual (default), Keep Source, Keep Destination, or Keep Both. Keep Both preserves the destination-side version under a conflict-copy filename before synchronizing the primary version.
- Source and destination cannot be identical or nested. Source symlinks are skipped and destination symlinks rejected. Two-way history is specific to this PC/user and folder pair; run one independent two-way scheduler per pair.
- Existing destination files are backed up before replacement when Version Backup is enabled. Backups are stored under %LOCALAPPDATA%\FolderSync\backups and can be restored from Advanced Settings.
- Delete Protection is enforced: Folder Sync does not propagate deletions in either mode. Destination-only files stay untouched.

## Productivity features

- Sync Preview / Dry Run shows files to add/update, conflicts and protected files without copying or replacing anything.
- Automatic Network Recovery has configurable retry count and delay; interrupted copies retain durable 8 MiB checkpoints and resume from the last verified chunk.
- Exclusion Rules support * and ? wildcards, for example *.tmp, *.log, node_modules and Thumbs.db.
- Sync History & Reports append run summaries to %LOCALAPPDATA%\FolderSync\sync_history.jsonl; Activity logs remain persistent, and a CSV report can be exported.
- Multiple Sync Profiles save and load named configurations with independent paths, modes, intervals and policies.
- Bandwidth Control supports an optional per-transfer KB/s cap; zero means unlimited.
- Manual and configurable automatic sync (10 seconds to 24 hours); local folders or SMB/UNC destinations; SHA-256 content verification; safe replacement/rollback; system tray; close-to-tray; optional Windows sign-in startup.

## Build on Windows 10/11

Requirements: Node.js 22, Rust stable/MSVC, Microsoft C++ Build Tools, WebView2 Runtime.

    npm install
    npm run tauri -- dev
    npm run tauri -- build --bundles nsis

Installer output: src-tauri\target\release\bundle\nsis\. GitHub Actions builds the Windows x64 installer.

## Notes

Backups and profile/history data are stored locally under %LOCALAPPDATA%\FolderSync; they are not a shared network coordination protocol. Real SMB disconnect/reconnect, process termination and reboot recovery must be verified on a Windows PC and SMB server, not inferred from CI tests.
