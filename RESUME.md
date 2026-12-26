# Resume Folder Sync

Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
Working branch: feature/v1.2.0-advanced-sync
Base branch: main

## Current work
- v1.1.4 release remains published and unchanged.
- v1.2.0 is developed on a dedicated feature branch from the verified v1.1.4 commit. Keep main untouched until exact-head Windows build, tests, installer and review are green.
- Added backend and UI for preview, persistent backups/restore, configurable conflict resolution, exclusions, retry policy, JSONL history/CSV export, multiple profiles and bandwidth limiting.
- Delete Protection remains conservative: deletions are never propagated automatically.
- Backup/profile/history data lives under %LOCALAPPDATA%\FolderSync. Real SMB disconnect/reconnect, app termination and reboot testing must be performed on a Windows machine.

## Safety invariants
- Preserve v1.1.4's 8 MiB chunk resume, durable checkpoints, prefix hash verification, full-file verification, safe replacement and hidden internal artifacts.
- One-way keeps destination-only files. Two-way conflicts use the configured policy; default Manual does not overwrite either side. Missing files are treated as possible deletions and protected.
- Source/destination cannot be identical or nested. Source symlinks are skipped and destination symlinks rejected.
- Use one independent two-way scheduler per folder pair on one PC/user. The local baseline is not a multi-machine lock.
- Do not publish v1.2.0 until exact-head Windows CI (Rust tests, frontend build, NSIS installer) and review pass. Do not claim real SMB testing from CI.