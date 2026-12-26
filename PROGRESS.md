# Folder Sync progress

Updated: 2026-12-26

## Current published release — v1.3.0

- Release page: https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.3.0
- Direct Windows x64 installer: https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.3.0/Folder.Sync_1.3.0_x64-setup.exe
- Installer filename: `Folder.Sync_1.3.0_x64-setup.exe`
- Installer size: 2,589,882 bytes.
- Installer SHA-256: `58e6ad4987f630f4b070f29ec0835b50cca754a6810c2ed598dd21a49ab1ec8e`
- Checksum file: https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.3.0/SHA256SUMS.txt
- Tag target / release main commit: `593d543e5fb8bf8c1785f9964dee385826b17f81`
- Integration PR #2: https://github.com/prosenjit-Adhikary/Folder-Sync/pull/2 — merged.
- PR squash merge commit: `fe3c98cb015a80b6ea4533378ad6b6064b4324e3`
- Release filename-normalization workflow fix: `593d543e5fb8bf8c1785f9964dee385826b17f81`.
- Exact-main Windows build Run #106: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51930272614 — SUCCESS.
- Exact-main release workflow Run #2: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51930272585 — SUCCESS.
- Build included frontend, 24 Rust tests, PowerShell/Rust password KDF compatibility self-test, NSIS installer packaging and artifact upload.
- Existing v1.2.0 tag, release and installer remain unchanged.

## v1.3.0 feature set

- Picture Theme: PNG/JPG/JPEG/WebP upload, local storage, restore after restart and remove/reset.
- Password-protected Windows uninstall using salted PBKDF2-HMAC-SHA256.
- Manual uninstall password prompt integrated with the NSIS uninstall lifecycle; incorrect password or Cancel blocks manual removal.
- In-place app update flow is exempt from uninstall password prompt.
- Standard current-user Windows install/uninstall registration.
- Fixed window with maximize disabled.
- Image hardening: 12 MiB cap, 10,000 px per side, 20 MP cap, format allow-list and full decode validation.
- Restricted local Tauri asset protocol and restrictive CSP.
- Retains v1.2.0 sync suite: preview, delete protection, backups/restore, resumable network retry, conflict policies, exclusions, JSONL history/CSV, profiles and bandwidth control.

## Automated verification

- Feature-head Run #93: PASS — 24 Rust tests, KDF interoperability, frontend build, NSIS package and artifact upload.
- Mainline integration Run #94 / #95: PASS — all build/test/package/upload steps.
- Exact release metadata workflow was corrected to normalize Tauri's `Folder Sync_1.3.0_x64-setup.exe` output to the established `Folder.Sync_1.3.0_x64-setup.exe` release filename.
- Exact-main Run #106 and release Run #2 succeeded for commit `593d543e5fb8bf8c1785f9964dee385826b17f81`.
- Release includes the installer and `SHA256SUMS.txt`; the installer SHA-256 is recorded above.
- No historical v1.2.0 tag or installer was changed.

## Manual Windows acceptance — still outstanding

CI does not equal interactive acceptance on the end user's PC. The following remain to be checked on Windows 10/11:
- Install v1.3.0 and confirm Folder Sync appears in Windows Installed Apps.
- Upload a picture theme, restart the application, confirm it persists, then remove it.
- Set, change and remove the uninstall password.
- Correct password permits uninstall; wrong password and Cancel block it.
- An ordinary application upgrade does not trigger the uninstall password dialog.
- Record the Windows build, installer version, results and screenshots/logs here after testing.

The uninstall password is a local-user confirmation barrier, not tamper-proof against a local administrator. Do not claim the interactive checks above passed until they have been observed on a real PC.

## Release numbering

- v1.2.0 is the published advanced-sync feature release and remains unchanged.
- v1.2.1 remains available for patch-only fixes on the v1.2 line; do not put the new v1.3.0 features under that patch version.
- v1.3.0 is the current feature release; patches on that line use v1.3.1 onward.
- Preserve all published historical tags/assets.


## v1.3.1 compact UI patch — in progress

- Candidate branch: `fix/compact-window-ui-v1.3.1`.
- Adaptive fixed window: 400–820 logical pixels wide and 300–560 logical pixels high, calculated from the current monitor work area and DPI scale factor.
- Machine-wide installer mode for Control Panel → Programs and Features: Tauri `perMachine` install under Program Files with an HKLM uninstall entry; setup requests Administrator/UAC permission.
- Sync, Advanced and Activity are separate views; advanced options use Profiles, Transfer, Backups, Appearance and Uninstall tabs.
- Source/Destination controls and Sync actions are moved upward; Save Settings sits beside Stop.
- Explanatory help is hidden behind click-to-open information buttons.
- Native window auto-sizes once at startup to the current monitor work area, excluding taskbar/dock and accounting for DPI; it remains non-resizable and page-level scrolling is disabled.
- During manual, scheduled and tray-triggered sync runs, the status light pulses; the automatic scheduler's idle wait is shown with a steady light.
- Picture Theme enables translucent glass foreground panels while retaining readable controls; the default dark theme remains unchanged.
- v1.3.1 installer uses Tauri `perMachine` mode so Programs and Features metadata is registered under HKLM; setup requests Administrator/UAC permission. It migrates the known default current-user installation by launching its `/UPDATE` uninstaller as the unelevated signed-in user (not as admin), preserving user data/password before placing the app in Program Files. Custom per-user install locations are left untouched and require manual uninstall.
- The password verifier launches through NSIS `nsExec`, suppressing the PowerShell console window while retaining the visible password dialog and fail-closed result check.
- Password controls use separate Enable, Change and Remove flows, protection-state feedback, temporary show/hide and inline validation; the existing PBKDF2 backend is unchanged.
- Candidate app version: 1.3.1. No release/tag/installer is published by this candidate.
- Added Rust unit tests for full-HD, scaled 1366×768, 1024×600 and small-display sizing cases.
- Exact-head Windows CI Run #51936305140 for commit `6e319d5132e170d6353ff820a78e0692040453c3` — SUCCESS (frontend, Rust tests, KDF, uninstall registry/verifier checks, NSIS installer and artifact upload).

- Photo Theme rendering follow-up: selected image is moved to a dedicated viewport backdrop and the foreground panels/controls use stronger translucent glass surfaces; real-PC visual confirmation remains outstanding.
- Control Panel follow-up: switched the candidate to machine-wide `perMachine` installation (HKLM), added migration of the old current-user installation, and added a CI smoke test that actually installs the generated EXE, checks the HKLM Programs and Features entry/Remove metadata, runs its uninstaller, and checks registry cleanup. Exact-head Windows CI and real-PC Control Panel validation are pending.

