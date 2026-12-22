# Resume Folder Sync

Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
Working branch: feature/windows-folder-sync
Base branch: main

## Current work

- One-way and two-way update modes have been committed to the feature branch.
- Latest code commit at checkpoint: 109784a1f87c56f2f2dd7af8e0a3e367f08dd7d6.
- Compact UI changes reduce the default window width to 820px and place sync interval, verify-content, startup and sync-mode controls in a side panel beside the source/destination fields.
- Latest Windows CI run #22: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51057709194. Check its latest job state and logs before continuing; a new installer has not been verified yet.

## Two-way behavior and invariants

- SyncMode::OneWay remains the default for older config files.
- SyncMode::TwoWay uses a SHA-256 manifest keyed by the canonical source/destination folder pair. The manifest lives under %LOCALAPPDATA%\FolderSync\state.
- A new file on only one side is copied to the other side.
- If one side changes since the last baseline and the other side remains unchanged, the changed copy is sent to the unchanged side.
- Different concurrent edits are reported as conflicts; never overwrite either conflicting copy.
- A file missing on one side after a baseline exists is treated as a possible deletion conflict. Do not propagate deletions.
- If history is corrupt, fail closed. If history is absent and two existing same-path files differ, report conflict instead of guessing which is authoritative.
- Two-way history is local to one Windows user/PC and one folder pair. Only run a single Folder Sync instance for that pair from one PC.
- Two-way mode always uses SHA-256 for change detection, regardless of the optional one-way verification checkbox.

## Next steps

1. Inspect Actions run #22 at the link above; check frontend build, Rust tests (now five), Windows installer build and artifact upload.
2. Fix any compile/test failure using the complete Windows job log; commit the fix to feature/windows-folder-sync.
3. Once green, retrieve the Actions artifact and verify its name, size and expiry. Do not reuse the older run #10 installer.
4. Install on Windows 10/11 and test local folders and a real UNC share.
5. Test both one-sided edits and two-sided conflicts; verify no files are deleted or silently overwritten.
6. Verify tray lifecycle, Windows startup registration, offline-share retry and access-denied behavior.
7. Keep main untouched; merge only through a reviewed PR after runtime verification.

## Product safety invariants

- Reject identical or nested source/destination folders.
- Skip source symlinks and reject destination symlinks.
- Use temporary files and the existing Windows replacement/rollback helper.
- Serialize manual, tray and scheduled sync work.
- Distinguish source commit, CI pass, installer artifact availability and real-machine runtime validation.
