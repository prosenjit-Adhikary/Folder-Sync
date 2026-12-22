# Resume Folder Sync

Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
Working branch: `feature/windows-folder-sync`
Base branch: `main`

## Last verified build

- Application code commit: `9a8b98a7d3dd9b2d6dee34f4438ac2adbc660561`
- Successful Actions run #10: https://github.com/prosenjit-Adhikary/Folder-Sync/actions/runs/51050511931
- Result: frontend build, Rust tests (3/3), Windows NSIS build, and artifact upload all passed.
- Installer artifact: `Folder-Sync-Windows-Installer` (ID `17543093307`, 2,077,849 bytes).
- SHA-256: `66392d91895a451fba2b740735fd6f4ffe4d5e6916031eab8703ceb258311f74`.
- Artifact expiry: 2027-01-21 12:00:47 UTC.

## Next work

1. Fetch current branch head and latest workflow before making changes.
2. Perform real Windows installation and launch smoke tests.
3. Verify local-folder and UNC-share sync, offline-share retry, access-denied behavior, tray lifecycle, and startup registration.
4. Add/expand tests for replacement rollback and SMB-specific behavior based on observed results.
5. Keep `main` untouched; only merge through a reviewed PR after the runtime checks are satisfactory.

## Safety and product invariants

- One-way update only. Never delete destination-only files.
- Skip source symlinks and reject destination symlinks.
- Reject equal or nested source/destination paths.
- Copy each file to a unique temporary file, flush it, and install via the Windows replacement helper.
- Serialize manual, tray, and scheduled sync operations.
- Attempt rollback when replacement fails.
- Distinguish source commit, CI pass, installer artifact availability, and real-machine runtime validation. CI success does not prove real SMB durability or production readiness.
