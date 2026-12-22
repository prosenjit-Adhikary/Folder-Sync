# Folder Sync progress

Updated: 2026-12-22 (UTC)

## Current implementation checkpoint

- Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
- Working branch: feature/windows-folder-sync
- Latest code commit at checkpoint: 109784a1f87c56f2f2dd7af8e0a3e367f08dd7d6
- New feature work: one-way/two-way mode selection, SHA-256 baseline conflict detection, and compact 820px default window.
- Latest Windows workflow run #22: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51057709194
- CI status at checkpoint: running; do not claim new installer ready until the latest run succeeds and its artifact is verified.
- The previously verified installer from run #10 is an older build and does not contain this feature work.

## Implemented changes

- [x] Keep one-way behavior as the default for existing settings files.
- [x] Add two-way update using a per-folder-pair SHA-256 baseline in %LOCALAPPDATA%\FolderSync\state.
- [x] Propagate a one-sided edit in either direction; copy new files from either side.
- [x] Report different concurrent edits as conflicts without overwriting either copy.
- [x] Treat missing files after a baseline exists as deletion conflicts; do not propagate deletions.
- [x] Add Rust tests for two-way propagation and non-destructive conflict handling.
- [x] Reduce default window from 1000px to 820px and move interval, verification, startup and mode controls beside the folder fields.
- [x] Make changes to the automatic interval apply while auto-sync is already running.

## Two-way mode safety/operating notes

- Two-way mode always uses SHA-256 even if the optional verification checkbox was unchecked in a previously saved configuration; the checkbox is disabled in this mode.
- Baseline history is local to the current Windows user and folder pair. Use one running Folder Sync instance for a given pair, hosted from one PC.
- If history is missing or corrupt, the application fails closed for corrupt history; with no history, same-path files with different contents are reported as conflicts rather than overwritten.
- Deletions are not synchronized. A one-sided deletion is reported as a conflict and the remaining file is preserved. If both copies are absent, the history entry is cleared.
- CI success will verify compile/tests/packaging, not real SMB durability or real-machine behavior.

## Remaining verification

- [ ] Confirm latest Windows CI run is green, including all five Rust unit tests and NSIS packaging.
- [ ] Download and install the new artifact on Windows 10/11.
- [ ] Smoke-test one-way copy/update to local and UNC destinations.
- [ ] Smoke-test two-way new-file propagation and changes made on either side.
- [ ] Confirm simultaneous conflicting edits preserve both copies and are clearly logged.
- [ ] Confirm one-sided deletion is reported without deleting the surviving copy.
- [ ] Verify tray behavior, close-to-tray, startup registration, offline-share retry and access-denied behavior.
- [ ] Exercise replacement/rollback failure paths on a real SMB server before describing the app as production-ready.

## Resume protocol

1. Read this file and RESUME.md.
2. Fetch the latest feature/windows-folder-sync head from GitHub; never assume a stale SHA.
3. Inspect the latest Actions run and full failure logs before editing.
4. Keep source and fixes on the feature branch; do not push directly to main.
5. Re-run the Windows workflow after code changes and verify the new installer artifact.
6. Keep the two-way mode's non-overwrite and no-delete safeguards intact.
7. Do not claim runtime/UNC behavior is proven by CI alone.
