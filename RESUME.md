# Resume Folder Sync

Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
Default branch: main
Released version: v1.0.0

## Last verified release

- Release: https://github.com/prosenjit-Adhikary/Folder-Sync/releases/tag/v1.0.0
- Direct Windows installer: https://github.com/prosenjit-Adhikary/Folder-Sync/releases/download/v1.0.0/Folder.Sync_1.0.0_x64-setup.exe
- File: Folder.Sync_1.0.0_x64-setup.exe (2,133,888 bytes)
- SHA-256: 8ba698a2b4b6ec7826b32ca6b0b725164a64a4df3c6158e28bb929a6a6b0f82c
- App build commit: d9a5ecf21bb2d555d263ba34a890274411643087
- PR #1 merged: 53d517faf2df74e41a5bf94e6db86ed6cd964e4d
- Release workflow maintenance commit: 0d13f8c4605be12638f863dbc9c44912b1ebacda (workflow-only; no app source change).
- Latest main documentation checkpoint: 1c59b83e5bbdc4671d6af53cca933b15917f9d8b (README/PROGRESS/RESUME only).
- Windows build run #36: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51062315586 (success).
- Release workflow run #5: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51062315852 (success).
- Five Rust tests passed, frontend build passed, NSIS installer build/upload passed; final Windows job log had no compiler warnings or errors.

## Features and invariants

- One-way Update is the default for existing settings files and copies new/changed files Source -> Destination.
- Two-way Update copies new files from either side and propagates an edit if only one side changed since the previous successful baseline.
- Two-way mode uses SHA-256 and a folder-pair baseline in %LOCALAPPDATA%\FolderSync\state.
- Different simultaneous edits are reported as conflicts. Neither copy is overwritten automatically.
- A one-sided deletion after a baseline exists is a conflict; preserve the other copy. Deletions are not propagated.
- A new two-way folder pair with different existing same-path file contents is reported as a conflict (no baseline to decide which side wins).
- Corrupt history fails closed. If history is missing, different existing same-path files are not guessed/overwritten.
- Two-way history is local to one Windows user/PC/folder pair. Run only one Folder Sync instance for a folder pair, hosted from one PC.
- Reject identical or nested source/destination folders.
- Skip source symlinks and reject destination symlinks.
- Use temporary files and the existing Windows replacement/rollback helper.
- Serialize manual, tray and scheduled sync work.
- Default window size is 820x690 with min 680x560.
- Release creator credit is shown under the app title.

## Next steps

1. Install the v1.0.0 installer on Windows 10/11 and perform a launch smoke test.
2. Test one-way update to a local path and real UNC share.
3. Test two-way new-file propagation, edits from both directions, conflicting edits and one-sided deletion.
4. Verify tray lifecycle, close-to-tray, startup registration, offline-share retry and access-denied behavior.
5. Test replacement/rollback on a real SMB server; CI does not prove real power-loss durability.
6. For future product changes, work from latest main, increment the version and publish a new tag rather than overwriting v1.0.0.

## Release automation

- .github/workflows/build-windows.yml builds and tests the Windows NSIS installer.
- .github/workflows/release.yml waits for a successful main-branch Windows build, downloads and verifies exactly one installer, then publishes a versioned GitHub Release.
- The release workflow is scoped to app/workflow paths, skips an already-published v1.0.0 and ignores documentation-only commits.
