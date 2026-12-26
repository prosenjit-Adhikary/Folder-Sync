# Folder Sync progress

Updated: 2026-12-26

## v1.3.0 integration and release

- Integration PR: https://github.com/prosenjit-Adhikary/Folder-Sync/pull/2
- Integration branch: `feature/v1.3.0-mainline`
- Integration commit before release automation/docs: `98030b3b2c1108266d13b9f8e268c924306b3c55`
- Release automation/docs follow-up: exact branch head is recorded in the PR.
- v1.3.0 release workflow publishes only after a successful Windows build for the exact main-branch release commit; it refuses to overwrite an existing v1.3.0 tag/release.
- Application version is aligned at 1.3.0 in package.json, src-tauri/Cargo.toml and src-tauri/tauri.conf.json.

## v1.3.0 feature set

- Picture Theme: PNG/JPG/JPEG/WebP upload, local storage, restore after restart and remove/reset.
- Password-protected Windows uninstall using salted PBKDF2-HMAC-SHA256.
- Manual uninstall password prompt integrated with the NSIS uninstall lifecycle; incorrect password or Cancel blocks manual removal.
- In-place app update flow is exempt from uninstall password prompt.
- Fixed window with maximize disabled.
- Image hardening: 12 MiB cap, 10,000 px per side, 20 MP cap, format allow-list and full decode validation.
- Restricted local Tauri asset protocol and restrictive CSP.
- Retains v1.2.0 sync suite: preview, delete protection, backups/restore, resumable network retry, conflict policies, exclusions, JSONL history/CSV, profiles and bandwidth control.

## Automated verification

- Feature-head Run #93: PASS — 24 Rust tests, KDF interoperability, frontend build, NSIS package and artifact upload.
- Mainline integration Run #94 for `98030b3b2c1108266d13b9f8e268c924306b3c55`: PASS — all build/test/package/upload steps.
- Run #97 validates release automation and docs follow-up at its exact commit; see PR #2 for the latest state.
- Exact main-branch build is required again after merge; the release workflow waits for that exact SHA and uses only its artifact.
- No historical v1.2.0 tag or installer is changed.

## Manual Windows acceptance — still outstanding

CI does not equal interactive acceptance on the end user's PC. The following remain to be checked on Windows 10/11:
- Upload a picture theme, restart the application, confirm it persists, then remove it.
- Set, change and remove the uninstall password.
- Correct password permits uninstall; wrong password and Cancel block it.
- An ordinary application upgrade does not trigger the uninstall password dialog.
- Confirm the app remains available in Windows Installed Apps and the uninstaller entry works.

The uninstall password is a local-user confirmation barrier, not tamper-proof against a local administrator. Do not claim the interactive checks above passed until they have been observed on a real PC.

## Release numbering

- v1.2.0 is the published advanced-sync feature release.
- v1.2.1 remains available for patch-only fixes on the v1.2 line; do not put the new v1.3.0 features under that patch version.
- v1.3.0 is the next feature release; patches on that line use v1.3.1 onward.
- Preserve all published historical tags/assets.
