# Folder Sync progress

Updated: 2026-12-22 (UTC)

## Verified checkpoint

- Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
- Working branch: `feature/windows-folder-sync`
- Verified application code commit: `9a8b98a7d3dd9b2d6dee34f4438ac2adbc660561`
- Successful Windows CI run #10: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51050511931
- CI result: all steps passed (frontend build, Rust tests, Windows NSIS build, artifact upload).
- Rust unit tests: 3 passed, 0 failed.
- Artifact: `Folder-Sync-Windows-Installer`
- Artifact ID: `17543093307`
- Artifact size: 2,077,849 bytes.
- SHA-256: `66392d91895a451fba2b740735fd6f4ffe4d5e6916031eab8703ceb258311f74`
- Artifact expires: 2027-01-21 12:00:47 UTC (GitHub Actions retention).

## Fixes completed

- [x] Add a valid Windows application icon at `src-tauri/icons/icon.ico` and explicitly reference it from Tauri bundle configuration.
- [x] Resolve Rust E0502 borrow errors by formatting the sync summary before borrowing the summary mutably for logging.
- [x] Fix Windows nested-folder validation when canonical and lexical paths differ (including 8.3 short names): canonicalize the nearest existing destination ancestor and append the missing path components.
- [x] Apply source modified time to the temporary copy using the returned `FileTimes` value.
- [x] Verify frontend build and all three Rust unit tests on the Windows MSVC runner.
- [x] Build and upload the NSIS installer successfully.

## Remaining real-machine verification

- [ ] Install the generated NSIS installer on a supported Windows machine and launch the application.
- [ ] Smoke-test one-way copy/update to a local destination and to a real UNC share (for example, `\\ServerName\SharedFolder`).
- [ ] Verify retry behavior when the share is unavailable and when permissions are denied.
- [ ] Verify tray behavior, close-to-tray, exit, and Windows startup setting.
- [ ] Exercise replacement/rollback failure paths on a real SMB server before describing the app as production-ready.

## Resume protocol

1. Read this file and `RESUME.md`.
2. Fetch the latest `feature/windows-folder-sync` head from GitHub; never assume a stale SHA.
3. Inspect the latest Actions run and logs before editing.
4. Keep source and fixes on the feature branch; do not push directly to `main`.
5. Re-run the Windows workflow after code changes and verify the installer artifact.
6. Do not claim runtime/UNC behavior is proven by CI alone.
