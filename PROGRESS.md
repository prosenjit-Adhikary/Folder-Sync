# Folder Sync progress

Updated: 2026-12-26

## v1.1.4 — resumable transfer and Windows build recovery
- Root cause of the failed v1.1.3 Windows build: the refactor of src-tauri/Cargo.toml omitted the direct Windows-only winreg dependency while src/win_replace.rs still uses winreg for HKCU Run startup integration. Re-add winreg as a direct Windows target dependency; the exact-head Windows workflow failed during cargo test with E0432/E0433 and skipped installer packaging.
- Preserve the fixed-size native desktop window: 820 logical px wide, 560 px default height, Activity expands to 760 px; user resize and WebView zoom are disabled.
- Replace restart-from-zero copies with resumable 8 MiB chunks. Each file transfer writes a hidden, destination-side partial file and an atomically replaced checkpoint. The checkpoint records source/destination identity, source size/mtime, completed byte offset and SHA-256 of the durable partial prefix.
- Resume validates the checkpoint and re-hashes the saved prefix before seeking to the recorded byte offset. Uncheckpointed tail bytes are truncated; a stale/corrupt checkpoint or changed source safely restarts that file.
- Each completed chunk is flushed and synced before its checkpoint advances. Final SHA-256 must match the source before the partial file is atomically installed; the prior destination remains intact until then.
- Ignore Folder Sync reserved internal partial/checkpoint/backup artifacts during one-way and two-way scans. Internal partial and checkpoint files are marked hidden on Windows.
- Add recovery tests for a checkpointed interrupted transfer, stale source fingerprint, tampered-prefix rejection, truncation of uncheckpointed tail data, on-disk final SHA-256 verification, and reserved-artifact exclusion.
- The first v1.1.4 Windows test attempt exposed a Vec<u8>-versus-hex-String comparison in final transfer verification. Corrected by hashing the persisted part from disk, hex-encoding both digests, and rechecking source metadata after hashing.
- Do not claim release complete until the exact commit's Windows CI, Rust tests and NSIS artifact publication succeed. Real SMB disconnect/power-loss behavior still requires a Windows machine-side smoke test.

## v1.2.0 — advanced sync suite
- Added non-destructive Sync Preview / Dry Run with planned add/update/conflict/protected counts.
- Retained and surfaced Delete Protection: neither sync mode silently propagates deletions; destination-only and one-sided-missing files are preserved.
- Added local version backups before destination replacement and a validated restore command.
- Added configurable network retry attempts/delay and retained resumable per-file chunk checkpoints.
- Added configurable two-way conflict policy: manual, keep source, keep destination, keep both.
- Added wildcard exclusion rules for file names and nested paths.
- Added JSONL per-run sync history and CSV export.
- Added named, persistent sync profiles.
- Added configurable transfer bandwidth cap (KB/s; zero is unlimited).
- Windows CI and runtime verification remain pending for the final v1.2.0 commit. Real SMB network interruption testing still requires a Windows/SMB environment.