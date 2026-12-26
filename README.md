# Folder Sync

Windows desktop folder synchronization for Windows 10/11 x64, built with Rust + Tauri v2. Made by Prosenjit Adhikary.

## Recommended download

**Recommended sequential release: [Folder Sync v1.1.5](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.1.5).**

The v1.1.5 installer contains the advanced feature set: Sync Preview, deletion protection, version backup/restore, retry and resumable transfer, conflict policies, exclusion rules, sync history/CSV export, multiple profiles and bandwidth control. It also includes the core one-way/two-way sync functionality.

> **Version-number correction:** the same advanced feature set was first published by mistake under the v1.2.0 label. That old release is retained for existing links but is superseded. Download v1.1.5 for the correctly numbered package. There is no Folder Sync v2.0.0 release.

## Version history and package contents

See **[Release History](docs/RELEASE-HISTORY.md)** for the ordered version list and features included in each downloadable installer. Every GitHub Release page also contains its own feature notes before the download asset.

- **v1.1.5** — recommended corrected release; advanced sync and safety features.
- **v1.1.4** — resumable 8 MiB transfer checkpoints, restart recovery and safe replacement.
- **v1.1.3** — no official release/tag was published.
- **v1.1.2, v1.1.1, v1.1.0, v1.0.0** — earlier packages with their own feature and fix history.
- **v1.2.0** — superseded/misnumbered historical release; see the warning above.

## Sync modes and safety

- **One-way Update:** copies new and changed files from Source to Destination. Destination-only files are never deleted.
- **Two-way Update:** copies new files in either direction and propagates one-sided changes using SHA-256 history. Conflicting edits and possible one-sided deletions are protected rather than silently overwritten or removed.
- Conflict resolution in the advanced release supports Manual (default), Keep Source, Keep Destination, and Keep Both.
- Source and destination cannot be identical or nested. Source symlinks are skipped and destination symlinks rejected. Two-way history is specific to this PC/user and folder pair; use one independent two-way scheduler per pair.

## Advanced features in v1.1.5

- Sync Preview / Dry Run shows proposed additions, updates, conflicts and protected files without changing either folder.
- Delete Protection prevents deletions from being propagated; destination-only files remain untouched.
- Version Backup & Restore backs up destination files before replacement when enabled.
- Automatic Network Recovery provides configurable retry count/delay. Interrupted copies retain durable 8 MiB checkpoints and resume from the last verified chunk.
- Advanced conflict policies: Manual, Keep Source, Keep Destination, Keep Both.
- Exclusion Rules support `*` and `?` wildcards, such as `*.tmp`, `*.log`, `node_modules` and `Thumbs.db`.
- Sync History & Reports store JSONL run summaries and support CSV export.
- Multiple Sync Profiles store independent paths, modes, intervals and policies.
- Bandwidth Control supports an optional per-transfer KB/s cap; zero means unlimited.
- Core features include manual and scheduled sync, local/SMB UNC paths, SHA-256 verification, system tray, close-to-tray, optional Windows sign-in startup and persistent activity logs.

## Build on Windows 10/11

Requirements: Node.js 22, Rust stable/MSVC, Microsoft C++ Build Tools, WebView2 Runtime.

```powershell
npm install
npm run tauri -- dev
npm run tauri -- build --bundles nsis
```

Installer output: `src-tauri\target\release\bundle\nsis\`. GitHub Actions builds the Windows x64 NSIS installer.

## Operational notes

Backups, profiles and history are stored locally under `%LOCALAPPDATA%\FolderSync`; they are not a shared network coordination protocol. Real SMB disconnect/reconnect, forced process termination and reboot recovery must be verified on a Windows PC and SMB server, not inferred from unit tests alone.
