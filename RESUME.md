# Resume Folder Sync

Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
Default branch: main
Latest release: v1.3.0 — https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.3.0
Integration PR: https://github.com/prosenjit-Adhikary/Folder-Sync/pull/2 (merged)
PR squash merge commit: fe3c98cb015a80b6ea4533378ad6b6064b4324e3
Release/tag target main commit: 593d543e5fb8bf8c1785f9964dee385826b17f81

## Current release line

- v1.3.0 is published with the Picture Theme and password-protected Windows uninstall features.
- Direct installer: https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.3.0/Folder.Sync_1.3.0_x64-setup.exe
- Installer SHA-256: `58e6ad4987f630f4b070f29ec0835b50cca754a6810c2ed598dd21a49ab1ec8e`
- Checksum file: https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.3.0/SHA256SUMS.txt
- Exact-main Windows build Run #106 and release Run #2 both succeeded. See PROGRESS.md for links and exact details.
- v1.2.0 remains intact as the earlier feature release. v1.2.1 remains reserved for patch-only maintenance on the v1.2 line; it was not used to mislabel the v1.3.0 features.
- Preserve all published tags and installers. Never overwrite v1.2.0 or historical releases.

## v1.3.0 feature set

- Picture themes: PNG/JPG/JPEG/WebP, local persistence, restore at launch, clear/reset.
- Password-protected Windows manual uninstall using PBKDF2-HMAC-SHA256; update mode is exempt.
- Standard current-user Windows install/uninstall registration and interactive password prompt.
- Maximize disabled and fixed-width window.
- Image validation and scoped Tauri asset protocol.
- Retain one-way/two-way sync, preview, delete protection, backups, resumable transfers, conflict policies, exclusions, history, profiles and bandwidth limit.

## Manual Windows acceptance — not yet verified on the user's PC

On Windows 10/11:
1. Install the v1.3.0 installer; confirm Folder Sync appears in Installed Apps.
2. Upload PNG/JPG/WebP theme, restart, verify persistence and remove it.
3. Set a password; try changing/removing with an incorrect current password and confirm rejection.
4. Verify correct password allows uninstall; wrong password and Cancel prevent uninstall.
5. Verify normal in-place update does not prompt for uninstall password.
6. Record the Windows build, installer version, results and screenshots/logs in PROGRESS.md.

Automated Windows CI verifies Rust tests, password KDF interoperability and NSIS packaging; it does not prove interactive acceptance on the end user's PC. The uninstall password is not intended to resist local administrator tampering.

## Release/CI workflow

- Windows build workflow: `.github/workflows/build-windows.yml`.
- v1.3.0 release automation: `.github/workflows/release-v1.3.0.yml`.
- Release workflow checks version metadata, refuses to overwrite an existing v1.3.0 release/tag, waits for a successful Windows build on the exact main commit, downloads that build's installer, normalizes the filename to the established package convention and publishes the checksum.
- For future feature additions, increment MINOR; patch-only maintenance on the v1.3 line uses v1.3.1 onward.
- See PROGRESS.md and docs/RELEASE-HISTORY.md for exact status and package features.
