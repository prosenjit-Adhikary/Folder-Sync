# Folder Sync progress

Updated: 2026-12-26

## Current published release — v1.2.0

- v1.2.0 is the current feature release and its Windows x64 installer is published on GitHub Releases.
- The application version is aligned at 1.2.0 in package.json, src-tauri/Cargo.toml and src-tauri/tauri.conf.json.
- Advanced features: Sync Preview/Dry Run, Delete Protection, Version Backup & Restore, configurable network retries with resumable transfers, conflict policies, wildcard exclusions, JSONL history/CSV reports, multiple profiles and bandwidth control.
- The v1.2.0 installer was created by the successful exact-build Windows workflow. Follow-up active-sync safety guards were also built and tested successfully in Windows CI.
- Existing v1.0.0–v1.1.4 tags and installers remain unchanged. There is no published v1.1.3 or v1.1.5 package.

## Verification and remaining limitations

- Rust unit tests cover preview non-destructiveness, deletion protection, exclusion patterns, conflict policies, and resumable-transfer checkpoint behavior.
- The Windows build workflow runs the frontend build, Rust tests and NSIS installer packaging.
- Real SMB outage/reconnect, forced process termination, and reboot recovery still require testing on a Windows PC with a real SMB server. Do not claim those physical tests passed based only on CI.

## Versioning policy

- Feature additions: increment MINOR (v1.2.0 → v1.3.0).
- Bug fixes and small corrections without a new feature set: increment PATCH (v1.2.0 → v1.2.1 → v1.2.2).
- Major/breaking changes only: increment MAJOR (eventually v2.0.0).
- Sort numeric components, so v1.10.0 follows v1.9.0.
- Never use dependency versions (such as Tauri 2.x) as the Folder Sync application version.
