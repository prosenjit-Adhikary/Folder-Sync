# Folder Sync progress

Updated: 2026-12-23

## v1.1.2 release candidate
- Base: v1.1.1 source commit 14b2d7fcbca594d1d1209a3ebbc41d287794785c.
- Generate the complete transparent Windows icon set from src-tauri/icon-source.svg during Windows CI using the Tauri icon generator. The resulting icon.ico is consumed by the executable resource and NSIS desktop shortcut.
- Activity is collapsed by default. Native window height is 560 logical px when collapsed and 760 logical px when expanded; current width is preserved. Minimum height is 500 logical px.
- Keep one-way and two-way conflict safeguards, startup and tray behavior unchanged.
- Do not claim release complete until the exact commit's Windows CI, Rust tests and NSIS artifact publication succeed.
- Real Windows desktop shortcut appearance, Windows icon cache refresh, and real SMB behavior still require machine-side smoke tests.
