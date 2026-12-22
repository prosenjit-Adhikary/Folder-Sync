# Folder Sync progress

Updated: 2026-12-22 (UTC)

- [x] Confirm GitHub repository and feature branch.
- [x] Keep source, progress and recovery notes in GitHub.
- [x] Upload Rust + Tauri application source and frontend.
- [x] Add Windows GitHub Actions workflow triggered by feature-branch pushes.
- [x] Frontend dependency installation and Vite production build passed in run #2.
- [ ] Confirm Rust unit tests pass in run #2.
- [ ] Confirm Windows NSIS installer build and artifact upload.
- [ ] Fix any CI errors; re-run until green.
- [ ] Open PR to main after verified green CI and installer artifact.

Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
Working branch: feature/windows-folder-sync
Current CI run: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51046401934
Latest observed CI state: Rust tests running; installer build pending.

## Resume protocol
1. Read PROGRESS.md and RESUME.md from GitHub.
2. Fetch the latest feature/windows-folder-sync head; do not assume a stale SHA.
3. Inspect latest Actions run and failed job logs.
4. Fix failures in a new commit on this same branch.
5. Confirm Rust tests, Windows NSIS build and artifact upload all pass.
6. Only then open a PR to main and update these notes.

## Product safety
One-way update only. Never delete destination-only files. Source symlinks are skipped; destination symlinks are rejected. Source/destination equality or nesting is rejected. Copy through a temp file, attempt safe Windows replacement and rollback where possible. Do not claim the installer is ready until CI is green and its artifact is listed.
