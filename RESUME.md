# Resume Folder Sync

Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
Working branch: feature/windows-folder-sync
Base branch: main

When work stops: read PROGRESS.md and this file; fetch the current branch head from GitHub; inspect the latest Actions run and logs; fix failures in a new commit on this branch; rerun the Windows test/build; verify the installer artifact; create a PR only after CI passes; update both progress files.

Invariants: one-way update only; never delete destination-only files; skip source symlinks and reject destination symlinks; reject nested/equal source and destination; copy to a unique temporary file; serialize manual, tray and scheduled sync; attempt rollback when replacement fails; distinguish committed code, CI pass and installer availability.
