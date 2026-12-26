# Folder Sync — Release History

This list is in ascending numeric semantic-version order. Each entry describes the features and fixes included in that exact Windows x64 installer. Historical tag names and released installer URLs are preserved.

## v1.0.0 — Initial release

[Download Folder.Sync_1.0.0_x64-setup.exe](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.0.0/Folder.Sync_1.0.0_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.0.0)

- One-way Update copies new and changed files from Source to Destination.
- Two-way Update uses a local SHA-256 baseline to detect one-sided changes and conflicts.
- Conflicting edits and one-sided deletions are reported/protected rather than silently overwriting or deleting data.
- Compact desktop interface with configurable automatic sync interval.
- SHA-256 content verification, Windows sign-in startup and system-tray support.

## v1.1.0 — UI and startup feature release

[Download Folder.Sync_1.1.0_x64-setup.exe](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.1.0/Folder.Sync_1.1.0_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.1.0)

- Multi-size transparent application icon.
- Startup auto-sync support.
- Collapsible activity panel.
- Retains one-way and two-way update with conflict protection.

## v1.1.1 — Windows icon correction

[Download Folder.Sync_1.1.1_x64-setup.exe](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.1.1/Folder.Sync_1.1.1_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.1.1)

- Fixes the Windows application icon and desktop shortcut icon.
- Generates a multi-resolution transparent ICO from the canonical SVG during CI.
- Retains one-way/two-way update, startup option and conflict protection.

## v1.1.2 — Activity-panel and window-sizing corrections

[Download Folder.Sync_1.1.2_x64-setup.exe](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.1.2/Folder.Sync_1.1.2_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.1.2)

- Corrects transparent multi-resolution app and desktop shortcut icon generation.
- Activity panel starts collapsed and expands on demand.
- Native window expands for the activity panel while preserving its current width.
- Includes one-way/two-way update, startup option and non-destructive conflict handling.

## v1.1.3 — No official release

No official v1.1.3 tag, GitHub Release or installer is published. There is no download for this version.

## v1.1.4 — Windows build, UI stability and transfer-recovery fixes

[Download Folder.Sync_1.1.4_x64-setup.exe](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.1.4/Folder.Sync_1.1.4_x64-setup.exe) · [Release page](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.1.4)

- Fixed-size native desktop UI.
- Restores the missing Windows Registry dependency required by the Windows build.
- Resumable 8 MiB chunk transfers.
- Durable SHA-256-verified checkpoints, restart recovery and safe final-file replacement.
- Retains one-way/two-way sync safeguards.
- Real SMB interruption/reconnection, forced termination and reboot recovery still require testing on a real Windows/SMB environment.

## v1.1.5 — No official release

No official v1.1.5 tag, GitHub Release or installer is published. v1.1.5 must not be presented as a download or as a replacement for v1.2.0.

## v1.2.0 — Advanced Sync & Safety feature release

**[Download Folder.Sync_1.2.0_x64-setup.exe](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.2.0/Folder.Sync_1.2.0_x64-setup.exe)** · [Release page and full notes](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.2.0)

Includes the core v1.0.x–v1.1.x functionality plus:

1. **Sync Preview / Dry Run** — review planned additions, updates, conflicts and protected files without modifying either folder.
2. **Delete Protection** — deletions are not silently propagated; destination-only and one-sided-missing files are preserved.
3. **Version Backup & Restore** — back up destination files before replacement and restore a selected backup.
4. **Automatic Network Recovery** — configurable retry count/delay and resumable 8 MiB SHA-256-verified transfer checkpoints.
5. **Advanced Conflict Resolution** — Manual (default), Keep Source, Keep Destination or Keep Both.
6. **Exclusion Rules** — wildcard * and ? matching for files and folders.
7. **Sync History & Reports** — persistent JSONL run history and CSV export.
8. **Multiple Sync Profiles** — named profiles with independent paths, modes, intervals and policies.
9. **Bandwidth Control** — optional per-transfer KB/s cap; zero means unlimited.

This is a full Windows x64 installer, not an incremental patch. Unit tests cover implemented preview, safety, exclusion, conflict and resumable-transfer logic. Real SMB outage/reconnect, forced-process-termination and reboot recovery remain environment-dependent and must be tested on a Windows PC with an SMB server.


## v1.3.0 — Picture Themes & Uninstall Protection

**[Download Folder.Sync_1.3.0_x64-setup.exe](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.3.0/Folder.Sync_1.3.0_x64-setup.exe)** · [Release page and full notes](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.3.0)

Includes the complete v1.2.0 advanced synchronization suite plus:

1. **Picture Theme** — upload PNG, JPG/JPEG or WebP as the application background; the picture is stored locally, restored after restart and removable from settings.
2. **Password-protected Windows uninstall** — optional salted PBKDF2-HMAC-SHA256 password record; current password required to change or remove protection.
3. **Windows uninstaller integration** — standard NSIS uninstall registration and a password dialog for manual uninstall; failed verification or Cancel blocks removal.
4. **Upgrade compatibility** — in-place application update mode is exempt from the uninstall prompt.
5. **Fixed native window** — maximize disabled to prevent background/layout mismatch.
6. **Image and asset hardening** — 12 MiB input limit, 10,000 px maximum side, 20-megapixel maximum, full decode validation and a scoped local asset protocol.

The exact-head Windows CI passed frontend build, 24 Rust tests, PowerShell/Rust KDF compatibility, NSIS installer build and artifact upload. Interactive picture rendering and uninstaller acceptance on the end user's Windows PC remain environment-dependent and are not claimed as verified by CI.

## v1.3.1 — Compact interface patch (candidate; not published)

This patch candidate reorganizes the fixed-size window into Sync, Advanced and Activity views. Advanced options use focused tabs with click-to-open information buttons. The Sync screen places source and destination controls before the action row and keeps Save Settings directly beside Stop. The native window automatically sizes to the current monitor's usable work area and DPI scale, within compact minimum and maximum dimensions; the window remains non-resizable. During a sync run, the status light pulses; it remains steady while the automatic scheduler is waiting between runs. Applying a picture theme switches the foreground panels to translucent glass surfaces so the selected image is visible through the application UI while controls remain readable. The candidate installs machine-wide under Program Files with an HKLM Programs and Features entry, migrates the prior default per-user install by launching its `/UPDATE` uninstaller as the unelevated signed-in user (never as the elevated installer), and launches the interactive PowerShell verifier through NSIS `nsExec` to avoid a visible console window. Custom prior install locations are not auto-executed. Password management has separate Enable, Change and Remove flows, visible protection state, temporary show/hide controls and inline validation. Existing PBKDF2 password records and fail-closed uninstall behavior are preserved. The v1.3.1 installer requests Administrator/UAC permission. CI now performs an actual silent install, checks the HKLM uninstall registration and executes the generated uninstaller to verify registry cleanup. The published v1.3.0 installer remains unchanged; no v1.3.1 download is available until exact-head CI passes and the patch is released.

## Versioning policy

Folder Sync uses MAJOR.MINOR.PATCH and the following rules:

- Increase **MINOR** for a feature release: 1.0.0 → 1.1.0 → 1.2.0 → 1.3.0 and onward.
- Increase **PATCH** for bug fixes and small corrections on the current feature line: 1.2.0 → 1.2.1 → 1.2.2.
- Increase **MAJOR** only for an intentional major/breaking release: 1.x.x → 2.0.0.
- Compare version components numerically: 1.9.0 < 1.10.0 < 2.0.0. Do not sort version strings alphabetically.
- After v1.2.0, v1.2.1 is reserved for patch-only maintenance on the v1.2 line. The next feature release is v1.3.0. After v1.3.0, patch releases use v1.3.1 and the next feature release is v1.4.0.
- Application metadata, installer filename, Git tag and GitHub Release title must all use the same app version. Tauri and other dependency versions are separate.
- Already published historical tags and download links are retained; this policy governs new releases.
