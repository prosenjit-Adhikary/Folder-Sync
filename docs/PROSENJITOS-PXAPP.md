# ProsenjitOS native package target

**Status:** Planned integration; no runnable `.pxapp` is currently produced.

Folder Sync has a separate native ProsenjitOS target. The existing Tauri application is built around a web frontend and platform WebView integrations; its Windows, Flatpak, AppImage, and macOS binaries are not native ProsenjitOS executables and must never be renamed or wrapped as though they were.

## Target package

- Filename: `Folder-Sync-<version>-x86_64.pxapp`
- Package ID: `com.prosenjit.folder-sync`
- Architecture: `x86_64`
- ABI: `prosenjitos-native-1`
- Entry point: a native ProsenjitOS ELF executable under `payload/bin/`
- Package format: USTAR-based native `.pxapp`, following ProsenjitOS's canonical `docs/NATIVE-PXAPP-PACKAGE-FORMAT.md`.

## Required implementation path

1. Audit and freeze the ProsenjitOS `.pxapp` schema, trust policy, and package transaction contract.
2. Build a native Folder Sync executable against the published ProsenjitOS native ABI/SDK. Do not link to Tauri, GTK, WebKitGTK, or host Linux GUI libraries.
3. Port/reuse the Rust sync core only where its required filesystem, threading, hashing, and networking APIs are available in ProsenjitOS. Keep platform adapters separate.
4. Initially deliver a bounded native console/service target if a graphical desktop, notifications, and tray APIs are not ready. Do not pretend a console target is the full desktop app.
5. Package only a validated native ELF executable and its manifest/resources.
6. Install through the native package manager, launch through the native process manager, and test a real sync run, cancellation, restart/recovery, permissions, update, rollback, and uninstall.

## Current blockers

- ProsenjitOS has a DML registry/preflight but no production `.pxapp` installer.
- General native spawn/exec and process supervision are not complete.
- The graphical desktop/window/input and notification runtime are not verified.
- The existing Folder Sync Tauri binary is not compatible with the native ProsenjitOS ABI.

A `.pxapp` archive fixture or successful host-side package inspection is not proof of OS installation or application runtime. Do not publish a ProsenjitOS download until the exact ProsenjitOS build passes install, launch, and sync acceptance tests.
