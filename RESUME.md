# Resume Folder Sync

Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
Default branch: main
Integration PR: https://github.com/prosenjit-Adhikary/Folder-Sync/pull/2
Integration branch: feature/v1.3.0-mainline

## Current release line

- v1.2.0 remains the latest historical published release until the v1.3.0 exact-main build/release workflow completes.
- v1.3.0 contains picture themes and password-protected Windows uninstall; it is a feature release, not a v1.2.1 patch.
- v1.2.1 is reserved for patch-only changes to the v1.2 line.
- Preserve all published tags and installers. Never overwrite v1.2.0 or historical releases.

## Release/CI workflow

- Windows build workflow: `.github/workflows/build-windows.yml`.
- v1.3.0 release automation: `.github/workflows/release-v1.3.0.yml`.
- Release workflow checks version metadata, refuses to overwrite an existing v1.3.0 release/tag, waits for a successful Windows build on the exact main commit, downloads that build's installer and publishes the checksum with the release.
- After merge, verify the exact main commit's Windows Build workflow and the v1.3.0 release workflow. Do not confuse a feature-branch artifact with the final main-commit artifact.
- See PROGRESS.md and docs/RELEASE-HISTORY.md for exact status and package features.

## v1.3.0 feature set

- Picture themes: PNG/JPG/JPEG/WebP, local persistence, restore at launch, clear/reset.
- Password-protected Windows manual uninstall using PBKDF2-HMAC-SHA256; update mode is exempt.
- Maximize disabled and fixed-width window.
- Image validation and scoped Tauri asset protocol.
- Retain one-way/two-way sync, preview, delete protection, backups, resumable transfers, conflict policies, exclusions, history, profiles and bandwidth limit.

## Manual Windows acceptance — not inferred from CI

On Windows 10/11:
1. Install the v1.3.0 installer; confirm Folder Sync appears in Installed Apps.
2. Upload PNG/JPG/WebP theme, restart, verify persistence and remove it.
3. Set a password; try changing/removing with an incorrect current password and confirm rejection.
4. Verify correct password allows uninstall; wrong password and Cancel prevent uninstall.
5. Verify normal in-place update does not prompt for uninstall password.
6. Record the Windows build, installer version, results and screenshots/logs in PROGRESS.md.

The interactive acceptance remains a user's real-machine step. The uninstall password is not intended to resist local administrator tampering.

## Version policy

- Feature addition increments MINOR: v1.2.0 → v1.3.0 → v1.4.0.
- Patch-only maintenance increments PATCH: v1.2.0 → v1.2.1 or v1.3.0 → v1.3.1.
- Breaking major changes increment MAJOR.
- Keep package.json, Cargo.toml, tauri.conf.json, installer filename, tag and GitHub Release title aligned.
