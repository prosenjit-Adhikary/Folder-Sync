# Folder Sync — Release History

This page lists actual published Windows x64 packages in version order. The feature description is specific to each installer, so users can choose the correct download.

## Current sequential release

### v1.1.5 — Advanced Sync & Safety
**Recommended download:** [Folder.Sync_1.1.5_x64-setup.exe](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.1.5/Folder.Sync_1.1.5_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.1.5)

Includes the core v1.0.x–v1.1.x functionality plus:
- Sync Preview / Dry Run.
- Delete Protection; missing and destination-only files are not silently deleted.
- Version Backup & Restore for destination files before replacement.
- Configurable network retry and resumable 8 MiB SHA-256-verified transfer checkpoints.
- Conflict policies: Manual, Keep Source, Keep Destination, Keep Both.
- Wildcard exclusion rules using `*` and `?`.
- Persistent sync history (JSONL) and CSV export.
- Multiple independent sync profiles.
- Per-transfer bandwidth limit in KB/s.

The installer is a complete Windows x64 application package, not an incremental patch. Real SMB outage/reconnect, forced-process-termination and reboot scenarios still require testing against a real Windows/SMB environment.

### v1.1.4 — Resumable Transfer & UI Stability
[Download installer](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.1.4/Folder.Sync_1.1.4_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.1.4)

- Fixed-size native desktop UI.
- Restored the missing Windows Registry dependency required by the Windows build.
- Added resumable 8 MiB chunk transfers.
- Durable SHA-256-verified checkpoints, restart recovery and safe final-file replacement.
- Retained one-way/two-way sync safeguards and conflict protection.

### v1.1.3 — Not published
No official v1.1.3 tag, GitHub Release or installer was found. The release sequence therefore moves from v1.1.2 to v1.1.4; this is an intentional record of the gap, not a missing download link.

### v1.1.2 — Activity Panel & Window Sizing
[Download installer](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.1.2/Folder.Sync_1.1.2_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.1.2)

- Corrected transparent multi-resolution application and desktop shortcut icon generation from the canonical SVG.
- Activity panel is collapsed by default and expands on demand.
- Window expands for activity and preserves its current width.
- Includes one-way/two-way update, startup option and non-destructive conflict handling.

### v1.1.1 — Windows Icon Fix
[Download installer](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.1.1/Folder.Sync_1.1.1_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.1.1)

- Fixed the Windows application and desktop shortcut icon.
- Generates a multi-resolution transparent ICO from the canonical SVG through the official Tauri icon tooling during CI.
- Retains one-way/two-way update, startup option and conflict protection. Two-way mode does not propagate deletions.

### v1.1.0 — UI & Startup Improvements
[Download installer](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.1.0/Folder.Sync_1.1.0_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.1.0)

- Added a multi-size transparent application icon.
- Added/updated startup auto-sync support.
- Added a collapsible activity panel.
- Includes one-way and two-way update with conflict protection.

### v1.0.0 — Initial Release
[Download installer](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.0.0/Folder.Sync_1.0.0_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.0.0)

- One-way Update and Two-way Update modes.
- Compact desktop interface and configurable automatic sync interval.
- SHA-256 content verification.
- Windows sign-in startup and system-tray support.
- Uses a local SHA-256 baseline for two-way change detection.
- Conflicting edits and one-sided deletions are reported/protected instead of silently overwriting or deleting data.

## Superseded historical label — v1.2.0

[Old v1.2.0 release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.2.0)

The v1.2.0 tag and installer name were published due to a version-numbering mistake. The package contains the advanced feature set now rebuilt with the correct sequential application version **v1.1.5**. Keep the old release only for existing download URLs; use v1.1.5 for new installations. This is not a v2.0.0 major release.

## Versioning rules

- Patch releases follow the existing 1.1.x sequence; the next sequential package after v1.1.4 is v1.1.5.
- The same application version must be used in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, the installer filename, Git tag and GitHub Release title.
- Dependency versions (for example Tauri `2.x)) are not the Folder Sync application version.
- A new major version such as 2.0.0 must be intentional and must not be introduced by a dependency version or accidental metadata edit.
