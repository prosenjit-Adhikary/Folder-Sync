# Resume Folder Sync

Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
Working branch: feature/windows-folder-sync
Base branch: main

## Current work
- Keep ongoing development on feature/windows-folder-sync. Do not merge to main until exact-head Windows build, tests, installer and Windows runtime checks are complete.
- v1.1.3 fixed-size UI code is present on the feature branch, but its Windows build failed in Rust tests because the direct Windows-only winreg dependency was omitted from Cargo.toml. The job log showed E0432/E0433 from src/win_replace.rs; installer build was skipped.
- v1.1.4 restores that dependency and adds resumable per-file transfer checkpoints. The first v1.1.4 CI attempt caught a raw-byte digest vs hex-string comparison; final verification now re-hashes the persisted partial from disk and validates source metadata again after hashing. A test also tampers with the saved prefix and verifies safe restart. Inspect the latest branch head before every further write.
- Default app window is fixed at 820 logical px width; 560 px collapsed height and 760 px Activity-expanded height. Native resizing and browser-style zoom are disabled.

## Resumable transfer design
- Transfers use 8 MiB chunks. The partial data file and checkpoint live beside the destination file so final installation stays on the same volume/share and uses the existing safe replacement helper.
- A checkpoint stores schema version, source and destination path identity, source length, source modified time, durable byte offset and SHA-256 digest of the completed prefix.
- A chunk is flushed and synced before the checkpoint offset is advanced. On restart, the saved prefix is re-hashed; the part is truncated to the checkpoint offset before appending. Bytes beyond the last durable checkpoint are discarded safely.
- If the checkpoint is missing/corrupt, source fingerprint is stale, partial file is shorter than recorded offset, or prefix digest differs, the partial is discarded and that file starts from byte zero.
- The full source and completed partial are SHA-256 compared before installation. The existing destination is not touched until verification succeeds.
- If power/network fails after final replacement but before checkpoint cleanup, the next run recognizes the already-complete destination and removes the stale checkpoint instead of retransferring.
- Internal partial/checkpoint/backup artifacts are excluded from both one-way and two-way file enumeration and are marked hidden on Windows.
- The progress checkpoint is kept on the destination volume/share so the same Windows user/machine can resume a disconnected UNC transfer when the share returns. This does not provide a multi-machine shared scheduler/locking protocol.
- The app retries a failed transfer three times with five-second delays, retaining only durable checkpoints between attempts.

## Sync safety invariants
- SyncMode::OneWay remains the default for older configs. Destination-only files are not deleted.
- SyncMode::TwoWay uses the existing SHA-256 manifest keyed by canonical source/destination folder pair, under %LOCALAPPDATA%\FolderSync\state.
- New files on one side are copied to the other. One-sided edits propagate; conflicting edits and one-sided deletions are reported, never silently overwritten or propagated.
- Corrupt two-way history fails closed. Two-way history remains local to one Windows user/PC and one folder pair. Run only one independent two-way scheduler per pair from one PC.
- Reject identical or nested source/destination folders. Skip source symlinks and reject destination symlinks. Keep replacement/rollback behavior; SMB backup-rename fallback is recoverable but not atomic on every server.
- Serialize manual, tray and scheduled sync operations.

## Verification required
1. Check exact-head GitHub Actions Windows build, frontend build, Rust tests, NSIS packaging and artifact upload.
2. Keep tests proving checkpoint resume, changed-source reset, prefix-hash rejection, incomplete-tail truncation, full-file hash verification, no premature replacement and internal artifact exclusion.
3. Install on Windows 10/11 and test local folders plus a real UNC share. Disconnect/reconnect during a large file transfer, terminate the app after a checkpoint, reboot if practical, and confirm it resumes at the recorded byte offset.
4. Test existing one-way and two-way behavior, conflicts, deletions, startup registration, tray lifecycle, access denied and offline-share retries.
5. Do not mark runtime validation complete based only on GitHub CI. Keep main untouched until review and real Windows validation.
