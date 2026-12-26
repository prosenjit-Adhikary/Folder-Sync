# Resume Folder Sync

Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
Working branch: feature/v1.2.0-advanced-sync
Base branch: main

## Current release and work state

- v1.2.0 is the current published feature release. Its Windows x64 installer and Release page are available.
- The v1.2.0 code line includes the advanced sync feature set and the post-release active-sync safety guards.
- package.json, src-tauri/Cargo.toml and src-tauri/tauri.conf.json must all report application version 1.2.0 for this release.
- Preserve the existing v1.2.0 tag and published installer; do not overwrite or relabel it.
- No v1.1.5 release/tag exists. Do not create one as a replacement for v1.2.0.
- Keep main isolated from feature implementation until an explicit integration/merge decision.

## Versioning policy

Use MAJOR.MINOR.PATCH:
- Feature addition: increment MINOR, e.g. v1.2.0 → v1.3.0.
- Bug fix or small correction without a new feature set: increment PATCH, e.g. v1.2.0 → v1.2.1 → v1.2.2.
- Major/breaking change: increment MAJOR, e.g. v2.0.0.
- Compare numeric components, not strings (v1.9.0 < v1.10.0).
- Keep application metadata, installer filename, Git tag and Release title in sync. Dependency versions such as Tauri 2.x are independent.

## Safety invariants

- Preserve v1.1.4's 8 MiB chunk resume, durable checkpoints, prefix hash verification, full-file verification, safe replacement and hidden internal artifacts.
- One-way keeps destination-only files. Two-way conflicts use the configured policy; default Manual does not overwrite either side. Missing files are treated as possible deletions and protected.
- Source/destination cannot be identical or nested. Source symlinks are skipped and destination symlinks rejected.
- Use one independent two-way scheduler per folder pair on one PC/user. The local baseline is not a multi-machine lock.
- Backup/profile/history data lives under %LOCALAPPDATA%\FolderSync. Real SMB disconnect/reconnect, app termination and reboot testing must be performed on a Windows machine.
