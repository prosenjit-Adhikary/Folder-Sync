# Folder Sync

Windows desktop folder synchronization for Windows 10/11 x64, built with Rust + Tauri v2. Made by Prosenjit Adhikary.

## Latest published release — v1.3.0

**[Download Folder Sync v1.3.0 — Windows x64 installer](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.3.0/Folder.Sync_1.3.0_x64-setup.exe)** · [Release notes](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.3.0)

v1.3.0 is the latest published feature release. The v1.3.1 Windows stability release is being prepared; it is not a published download yet. The candidate includes all v1.2.0 sync features plus persistent picture themes with translucent glass foreground panels, a pulsing activity light while a sync run is active, optional password-protected Windows uninstall, adaptive compact window sizing and hardened picture/asset handling.

## Release roadmap

Folder Sync releases follow a staged, coordinated platform plan:

1. **v1.3.1 — Windows stability release:** the next release will be Windows-only. Installer migration, installation/uninstallation, application behaviour and Windows CI/acceptance checks must be verified before publishing it.
2. **v2.0.0 — coordinated cross-platform release:** after v1.3.1 is published, prepare Windows, Linux, macOS (Intel and Apple Silicon) and ProsenjitOS for one coordinated v2.0.0 release. Each platform will have its own implementation and reviewable pull request, while sharing the same application release version.
   - Windows: continue the supported Windows desktop package.
   - Linux: provide the supported Linux packages (Flatpak and AppImage).
   - macOS: provide separate Intel and Apple Silicon packages.
   - ProsenjitOS: provide native OS integration and a native `.pxapp` package.

A platform is included in v2.0.0 only after its implementation, packaging, platform-specific tests and release checks are complete. Do not publish v2.0.0 for only a subset of the planned platforms. The platform pull requests remain separate so their changes and test results can be audited independently.

## Release history

See [Release History](docs/RELEASE-HISTORY.md) for the complete version-by-version list, package features and direct installer links. The list is sorted by numeric semantic version, not alphabetically or by text.

Published packages currently run from v1.0.0 through v1.3.0. There is no official v1.1.3 or v1.1.5 package. Do not use the Tauri dependency version (2.x) as the Folder Sync application version.

## Version numbering policy

Folder Sync uses three-part semantic versions: MAJOR.MINOR.PATCH.

- **1.x.0 — feature release:** increment MINOR when a new user-facing feature or a substantial new capability is added. Example: v1.2.0 → v1.3.0.
- **1.x.y — bug-fix/stability release:** increment PATCH for bug fixes, stability fixes and small corrections without introducing a new feature set. The planned Windows stabilization release is v1.3.1.
- **2.0.0 — coordinated major platform release:** v2.0.0 marks the planned cross-platform milestone for Windows, Linux, macOS and ProsenjitOS. It is published only when all four platform packages and their release checks are ready. The major version represents this deliberate product/platform milestone; it must not be confused with the Tauri dependency's 2.x version.

Versions must always be compared numerically by their components. For example, v1.9.0 comes before v1.10.0, and v1.10.0 comes before v2.0.0. Never sort versions as plain text.

The application version must match in package.json, src-tauri/Cargo.toml, src-tauri/tauri.conf.json, the installer filename, Git tag and GitHub Release title. Dependency versions such as @tauri-apps/api 2.x remain independent.

## Sync modes and safety

- **One-way Update:** copies new and changed files from Source to Destination. Destination-only files are never deleted.
- **Two-way Update:** copies new files in either direction and propagates one-sided changes using SHA-256 history. Conflicting edits and possible one-sided deletions are protected rather than silently overwritten or removed.
- Conflict resolution supports Manual (default), Keep Source, Keep Destination and Keep Both.
- Source and destination cannot be identical or nested. Source symlinks are skipped and destination symlinks rejected. Two-way history is specific to this PC/user and folder pair; use one independent two-way scheduler per pair.

## v1.2.0 feature set (retained)

1. **Sync Preview / Dry Run** — review proposed additions, updates, conflicts and protected files without changing either folder.
2. **Delete Protection** — prevent deletions from being propagated; destination-only files remain untouched.
3. **Version Backup & Restore** — back up destination files before replacement and restore a selected backup.
4. **Automatic Network Recovery** — configurable retry count/delay and resumable 8 MiB SHA-256-verified transfer checkpoints.
5. **Advanced Conflict Resolution** — Manual (default), Keep Source, Keep Destination or Keep Both.
6. **Exclusion Rules** — wildcard * and ? matching for files/folders such as *.tmp, *.log, node_modules and Thumbs.db.
7. **Sync History & Reports** — persistent JSONL run history and CSV export.
8. **Multiple Sync Profiles** — named profiles with independent paths, modes, intervals and policies.
9. **Bandwidth Control** — optional per-transfer KB/s cap; zero means unlimited.

## v1.3.0 additions

1. **Picture Theme** — upload PNG, JPG/JPEG or WebP as a persistent app background; restore it on launch or remove it.
2. **Password-protected Windows uninstall** — optional salted PBKDF2-HMAC-SHA256 password; current password required to change/remove it; manual uninstall is blocked on wrong password or Cancel.
3. **Update compatibility** — normal application update mode bypasses the uninstall password prompt.
4. **Fixed window** — maximize disabled so the background image remains aligned with the native app window.
5. **Image and asset hardening** — 12 MiB upload limit, 10,000 px per side / 20 MP limit, full image decode verification and a scoped local asset protocol.

## v1.3.1 — Windows stability candidate (not yet published)

This is a Windows 10/11 x64 release candidate. Linux, macOS and ProsenjitOS packages are not part of v1.3.1.

- **Exclusions:** wildcard rules are checked against every relative path component, including nested folders such as `project/node_modules/package/file.js`.
- **Two-way history:** excluded paths retain their previous SHA-256 baseline. A path temporarily hidden by an exclusion therefore does not lose its deletion/change history when the rule is removed.
- **Windows path identity:** two-way keys are case-insensitive on Windows. Case-only names such as `Report.txt` and `report.txt` enter the configured conflict policy rather than silently being treated as independent files. Ambiguous legacy history is rejected instead of guessed.
- **Preview parity:** two-way Preview normalizes legacy Windows history keys the same way as a real sync, so mixed-case v1.3.0 baselines report the same protected/conflict status as the actual run.
- **Responsive operation:** manual sync, preview and backup restore run in blocking workers, leaving the Tauri UI thread available. One application instance is allowed.
- **Configuration safety:** settings and profiles cannot be loaded/saved while auto-sync or another sync operation is active. The interface disables those controls while work is running.
- **Conflict recovery:** the Activity view explains how to apply Keep Source, Keep Destination or Keep Both and why missing-side files are protected. One-way restore warns that Source remains authoritative and can overwrite a restored Destination file at the next sync.
- **Backup retention:** backup manifests are grouped by sync run. A complete backup batch from one sync is never pruned midway through that run and the latest backup-producing batch remains restorable even when it exceeds 200 entries or 2 GiB. A later run that creates backups can prune older batches toward the 200-entry / 2-GiB policy while protecting the latest 10 entries; a no-op sync does not prune the previous batch. If creating or recording a backup fails, that destination file is not replaced. The active sync log rotates at 4 MiB with two archived generations. JSONL history rotates at 8 MiB with three archived generations, and CSV export includes the retained history segments.
- **Windows uninstall:** manual uninstall removes the `FolderSync` startup Run value. Update mode keeps it intact.

The candidate still needs an exact-head Windows CI pass, including installation/migration and real uninstaller smoke tests. The last verified run (#209, commit `21e0f64`) passed Rust tests, password KDF, static NSIS checks and installer build, but failed the real v1.3.0-to-v1.3.1 migration smoke test: the elevated installer process timed out after 300 seconds and no NSIS diagnostic log was created. The current candidate adds silent-error handling and 30-second process-tree diagnostics, but those changes are not yet CI-verified. CI cannot replace the final interactive acceptance checks on a Windows 10/11 PC. No v1.3.1 tag or public installer is available until those checks pass.

Core functionality also includes manual and scheduled synchronization, local folders and SMB/UNC paths, SHA-256 verification, system tray, close-to-tray, optional Windows sign-in startup and persistent activity logs.

## Build on Windows 10/11

Requirements: Node.js 22, Rust stable/MSVC, Microsoft C++ Build Tools and WebView2 Runtime.

```powershell
npm install
npm run tauri -- dev
npm run tauri -- build --bundles nsis
```

Installer output: src-tauri\target\release\bundle\nsis\. GitHub Actions builds the Windows x64 NSIS installer.

## Windows acceptance note

The exact v1.3.0 Windows CI build verifies Rust tests, password-hash interoperability and NSIS packaging. The v1.3.1 candidate uses a machine-wide NSIS installation under Program Files and registers its uninstaller under HKLM for Control Panel → Programs and Features. Setup requests Administrator permission and migrates the default previous per-user installation by running its `/UPDATE` uninstaller as the unelevated signed-in user; custom install locations must be uninstalled manually. It does not replace interactive checks on a user's own PC. Verify picture upload/restart/removal, password set/change/remove, correct-password uninstall, wrong-password/Cancel blocking and in-place update behaviour on Windows 10/11. The uninstall password is a local-user prompt, not a tamper-proof barrier against a local administrator.

## Operational notes

Backups, profiles and history are stored locally under %LOCALAPPDATA%\FolderSync; they are not a shared network coordination protocol. Real SMB disconnect/reconnect, forced process termination and reboot recovery must be verified on a Windows PC and SMB server, not inferred from unit tests alone.
