# Folder Sync

A lightweight Windows desktop folder-sync app built with **Rust + Tauri v2**. The full source project is packaged in [Folder-Sync-source.tar.xz](./Folder-Sync-source.tar.xz).

## What it does

- One-way update sync from a local source folder to a local or Windows SMB/UNC destination such as `\\\\ServerName\\SharedFolder`.
- Manual **Sync Now** and automatic sync (60 seconds by default; configurable).
- File size and modification-time checks, with optional SHA-256 verification.
- Temporary-file copy and guarded replacement with backup/rollback fallback.
- Network and file-operation retries, live logs, and persistent logs.
- System tray support and optional Windows sign-in startup.
- Destination-only files are **never deleted**. This is not a destructive mirror or a two-way sync.

## Get the source

Download [Folder-Sync-source.tar.xz](./Folder-Sync-source.tar.xz) and extract it with 7-Zip, or use Windows 10/11 tar where supported. The archive contains the complete Tauri project.

## Build on Windows

Requirements: Windows 10/11, Node.js 22, Rust stable with the MSVC toolchain, Microsoft C++ Build Tools, and WebView2 Runtime.

Open PowerShell in the extracted `Folder-Sync` directory:

```powershell
npm install
npm run tauri -- dev
```

Build the NSIS installer:

```powershell
npm run tauri -- build --bundles nsis
```

The installer is created under `src-tauri\\target\\release\\bundle\\nsis\\`.

## GitHub Actions build

Every push to `main` and every pull request targeting `main` runs **Build Windows installer** on a Windows runner. The installer is published as the workflow artifact **Folder-Sync-Windows-Installer**. Open the repository's **Actions** tab, select the latest run, and download that artifact.

## App data

Settings and logs are stored in `%LOCALAPPDATA%\\FolderSync\\` (`config.json` and `sync_logs.txt`).

## Safety notes

Enable SHA-256 verification for exact content comparison, especially when timestamps on an SMB share are coarse or unreliable. Hashing both files can add network I/O. The fallback replacement strategy preserves the old destination in a uniquely named backup and attempts rollback if installing the new file fails; on some network filesystems this fallback is not atomic. No filesystem operation can guarantee protection against every server outage or power-loss scenario.

## License

MIT
