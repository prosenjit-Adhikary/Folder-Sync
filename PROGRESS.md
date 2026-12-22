# Folder Sync progress

Updated: 2026-12-22 (UTC)

## Released version

- Product: Folder Sync v1.0.0
- GitHub Release: https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.0.0
- Direct installer: https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.0.0/Folder.Sync_1.0.0_x64-setup.exe
- Release asset: Folder.Sync_1.0.0_x64-setup.exe
- Release asset size: 2,133,888 bytes.
- Release asset SHA-256: 8ba698a2b4b6ec7826b32ca6b0b725164a64a4df3c6158e28bb929a6a6b0f82c
- Release tag target / application build commit: d9a5ecf21bb2d555d263ba34a890274411643087
- Pull Request #1 merged into main: https://github.com/prosenjit-Adhikary/Folder-Sync/pull/1
- PR squash merge commit: 53d517faf2df74e41a5bf94e6db86ed6cd964e4d
- Post-release workflow maintenance commit: 0d13f8c4605be12638f863dbc9c44912b1ebacda (workflow-only; no app source change).
- Latest main documentation checkpoint commit: 1c59b83e5bbdc4671d6af53cca933b15917f9d8b (README/PROGRESS/RESUME only).

## Final Windows verification

- Main Windows CI run #36: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51062315586
- Result: successful frontend build, Rust tests, NSIS installer build and artifact upload.
- Rust tests: 5 passed, 0 failed.
- Final Windows job log contains no compiler warnings and no compiler errors.
- GitHub release automation run #5: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51062315852
- Release workflow: successful; installer download, single-installer verification and GitHub Release publication all passed.
- Actions artifact ID: 17548597536
- Actions artifact archive size: 2,115,375 bytes.
- Actions artifact archive SHA-256: da3922bc7dbe64c7b34355314b976e620ff0e1267fddac5ab2f6446ecac9db5f
- Artifact expires: 2027-01-21 13:00:42 UTC.

## Implemented features

- [x] One-way Update: copy new and changed files from Source to Destination; never remove destination-only files.
- [x] Two-way Update: copy new files in either direction; propagate a one-sided change using saved SHA-256 baseline.
- [x] Conflict safety: concurrent different edits and one-sided deletion are reported; no side is silently overwritten and deletions are not propagated.
- [x] Two-way history saved per folder pair under %LOCALAPPDATA%\FolderSync\state.
- [x] Existing settings files default to One-way mode.
- [x] Compact UI: 820px default window width, source/destination on the left and mode/interval/hash/startup options in the settings column.
- [x] Header creator credit: “Made by Prosenjit Adhikary”.
- [x] Warning cleanup: removed unnecessary parentheses in the tray icon pixel condition.
- [x] Automatic interval uses the latest saved config on subsequent cycles.
- [x] Windows NSIS installer and versioned GitHub Release published.

## Two-way operating notes

- Two-way mode always uses SHA-256 even if the optional one-way verification checkbox was previously unchecked.
- Baseline history is local to the current Windows user and folder pair. Use one running Folder Sync instance for a given pair, hosted from one PC.
- If history is corrupt, the app fails closed. If history is absent, same-path files with different contents are conflicts rather than being guessed/overwritten.
- A one-sided deletion is reported as a conflict; the surviving copy is preserved. If both copies are absent, the baseline entry is cleared.
- Deletions are never synchronized.

## Remaining real-machine verification

CI and installer publication are verified, but a real Windows installation and real SMB/UNC test have not been performed in this session.

- [ ] Install the released installer on Windows 10/11 and launch the app.
- [ ] Smoke-test one-way copy/update to a local destination and a real UNC share.
- [ ] Smoke-test two-way new-file propagation and edits made on either side.
- [ ] Verify simultaneous conflicting edits preserve both copies and are clearly logged.
- [ ] Verify one-sided deletion is reported without deleting the surviving copy.
- [ ] Verify tray behavior, close-to-tray, Windows startup registration, offline-share retry and access-denied behavior.
- [ ] Exercise replacement/rollback failure paths on a real SMB server before describing the app as production-ready.

## Resume protocol

1. Read this file and RESUME.md.
2. Fetch the latest main head from GitHub before making changes.
3. For any app-source change, increment the app version and update the release tag/workflow deliberately; do not overwrite v1.0.0.
4. Keep the two-way mode's non-overwrite and no-delete safeguards intact.
5. Validate new code using Windows CI and publish a versioned installer only after build and tests succeed.
6. Distinguish CI success, installer publication and real-machine runtime verification.
