# Folder Sync

Desktop folder synchronization for Windows 10/11, Linux and macOS, built with Rust + Tauri v2. Made by Prosenjit Adhikary.

## Latest published release — v1.3.0

**[Download Folder Sync v1.3.0 — Windows x64 installer](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.3.0/Folder.Sync_1.3.0_x64-setup.exe)** · [Release notes](https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.3.0)

v1.3.0 is the latest published feature release. The v1.3.1 compact-interface patch is being prepared; it is not a published download yet. The candidate includes all v1.2.0 sync features plus persistent picture themes with translucent glass foreground panels, a pulsing activity light while a sync run is active, optional password-protected Windows uninstall, adaptive compact window sizing and hardened picture/asset handling.

## Release history

See [Release History](docs/RELEASE-HISTORY.md) for the complete version-by-version list, package features and direct installer links. The list is sorted by numeric semantic version, not alphabetically or by text.

Published packages currently run from v1.0.0 through v1.3.0. There is no official v1.1.3 or v1.1.5 package. Do not use the Tauri dependency version (2.x) as the Folder Sync application version.

## Version numbering policy

Folder Sync uses three-part semantic versions: MAJOR.MINOR.PATCH.

- **1.x.0 — feature release:** increment MINOR when a new user-facing feature or a substantial new capability is added. Example: v1.2.0 → v1.3.0.
- **1.x.y — bug-fix release:** increment PATCH for bug fixes, stability fixes and small corrections without introducing a new feature set. For example, v1.2.1 and v1.2.2 are patch-only updates on the v1.2 line; patches for v1.3.0 use v1.3.1, v1.3.2 and so on.
- **2.0.0 — major release:** increment MAJOR only for an intentional major/breaking change, not because a dependency uses version 2.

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

Core functionality also includes manual and scheduled synchronization, local folders and SMB/UNC paths, SHA-256 verification, system tray, close-to-tray, optional Windows sign-in startup and persistent activity logs.

## Linux and macOS support (candidate)

The cross-platform branch is adding native Linux and macOS builds without changing the published Windows release.

- **Linux x86_64:** distro-neutral Flatpak bundle (primary) and portable AppImage. No `.deb` or `.rpm` packages are produced.
- **macOS:** DMG packages for Apple Silicon (arm64) and Intel (x86_64).
- Settings, profiles, backups, logs, sync history and picture themes use each operating system's per-user application-data directory.
- Run at sign-in uses the operating system's native autostart mechanism.
- The Windows-only uninstall-password panel and Windows installer migration are not shown on Linux or macOS.
- On Linux and macOS, network shares should be mounted by the operating system and selected as ordinary folders. Windows UNC paths such as `\\\\server\\share` are Windows-specific.
- File synchronization, SHA-256 verification, preview, two-way conflict protection, backups and profiles are shared Rust functionality.

### Linux distribution and installation

Flatpak is the primary Linux distribution format. It uses the GNOME 51 runtime, so the application does not depend on the host distribution shipping the same GTK/WebKitGTK library versions. It is suitable for Flatpak-enabled distributions such as Ubuntu, Debian, Fedora, Linux Mint, Arch, openSUSE and other compatible desktops.

Install Flatpak and enable Flathub using your distribution's official instructions, then install the downloaded bundle:

```sh
flatpak install --user --bundle ./Folder-Sync-Linux-x86_64.flatpak
flatpak run com.prosenjit.folder-sync
```

Folder Sync needs access to arbitrary source and destination folders for background synchronization. The Flatpak therefore requests host filesystem access; review this permission before installing. File selection uses the desktop portal where available.

AppImage is provided as a portable alternative:

```sh
chmod +x Folder-Sync.AppImage
./Folder-Sync.AppImage
```

AppImage is not as isolated as Flatpak and still relies on compatible host desktop libraries. For the broadest distro compatibility, use the Flatpak bundle. Neither format guarantees support for every historical distro release, CPU architecture or unsupported desktop environment.

To build on a supported Linux development host, install the Tauri GTK/WebKitGTK build dependencies:

```sh
sudo apt-get install build-essential curl wget file libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf \
  libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev
npm install
npm run tauri -- icon src-tauri/icon-source.svg --output src-tauri/icons
npm run build
cd src-tauri && cargo test && cd ..
npm run tauri -- build --bundles appimage
```

The CI workflow additionally installs Flatpak/flatpak-builder, the GNOME 51 runtime and SDK, and builds the `.flatpak` bundle. It does not build `.deb` or `.rpm` packages.
### ProsenjitOS native package (planned)

Folder Sync will also target a native ProsenjitOS `.pxapp` package. The current Tauri/WebView application cannot be relabelled as a ProsenjitOS executable; a native ABI build/port and the OS package installer/process-launch path are required first. See [ProsenjitOS package integration plan](docs/PROSENJITOS-PXAPP.md). No runnable ProsenjitOS package is currently available.

## macOS build prerequisites

Install Xcode Command Line Tools, Node.js 22 and stable Rust. Then:

```sh
npm install
npm run tauri -- icon src-tauri/icon-source.svg --output src-tauri/icons
npm run build
cd src-tauri && cargo test && cd ..
npm run tauri -- build --bundles dmg
```

macOS distribution is currently unsigned; Gatekeeper may require the user to approve or remove quarantine for a locally built package. Code signing and notarization require an Apple Developer account and are not part of the free CI build.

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
