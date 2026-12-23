# Folder Sync progress

Updated: 2026-12-23

## Current release checkpoint

- Repository: https://github.com/prosenjit-Adhikary/Folder-Sync
- Working branch: feature/windows-folder-sync
- Previous release: v1.1.0
- Current work: v1.1.1 desktop/application icon correction.
- v1.1.0's manually assembled ICO did not reliably deliver the intended transparent desktop shortcut icon.
- Canonical icon source: `src-tauri/icon-source.svg`, transparent SVG artwork.
- Windows CI now regenerates the full Tauri icon set with the official `tauri icon` command before packaging. This ensures the executable resource and NSIS-created desktop shortcut inherit the same alpha-transparent Windows ICO.
- v1.1.1 must not be called released until Windows CI passes and the new installer is uploaded to the v1.1.1 GitHub Release.

## Included functionality

- [x] One-way Update and Two-way Update modes.
- [x] Two-way SHA-256 baseline, one-sided propagation, and non-destructive conflict reporting.
- [x] Deletions are not propagated; one-sided deletion is reported as a conflict.
- [x] Compact resizable window and collapsible Activity panel.
- [x] Configurable automatic sync, Windows sign-in startup, system tray.
- [x] Transparent source icon in SVG; Windows multi-resolution icon generation is performed during the release build.

## Release verification

- [ ] Confirm icon-generation step succeeds on Windows CI.
- [ ] Confirm Rust tests, frontend build, and NSIS installer build succeed on the exact release commit.
- [ ] Confirm v1.1.1 installer asset is published.
- [ ] Install v1.1.1 on Windows 10/11 and verify the desktop shortcut icon shows the transparent artwork (not an opaque square or stale icon).
- [ ] Verify Windows icon cache refresh if replacing an existing v1.1.0 shortcut; remove the old shortcut and create a new one during installation or refresh Explorer's icon cache if Windows retains a cached image.
- [ ] Real SMB/UNC durability and failure-path testing remain separate from CI and are not claimed complete.

## Resume protocol

1. Fetch the latest feature branch head before editing.
2. Keep source and release fixes on feature/windows-folder-sync; do not push directly to main.
3. Regenerate icons from the checked-in SVG during every Windows release build.
4. Verify the exact commit's Windows CI and release asset before claiming release complete.
5. Preserve two-way non-overwrite and no-delete safeguards.
