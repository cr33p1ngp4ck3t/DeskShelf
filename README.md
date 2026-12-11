# DropShelf

**Application ID:** `io.github.cr33p1ngp4ck3t.DropShelf`

DropShelf is a Linux desktop application built with **Tauri v2**, **React**, **TypeScript**, and **Tailwind CSS** that installs standalone archives (`.tar.gz`, `.tgz`, `.tar.xz`, `.zip`) and raw executable binaries onto Linux desktops — especially immutable distributions like **Fedora Silverblue** — with full GNOME integration.

## Features

- **Drag-and-Drop & File Picker:** Uses Tauri's native window drag-and-drop events (`tauri://drag-drop` via `getCurrentWebview().onDragDropEvent`) alongside `@tauri-apps/plugin-dialog` for `.tar.gz`, `.tgz`, `.tar.xz`, `.zip`, `.AppImage`, and raw binaries.
- **Smart Extraction & Normalization:** Dynamically resolves `$HOME` / `dirs::home_dir()`, extracts archives into `~/.local/share/dropshelf/apps/<slug>/`, strips redundant single top-level wrapper folders, and extracts `.AppImage` icons and `.desktop` metadata via `--appimage-extract` with `/tmp` cleanup.
- **Byte-Level Icon Validation:** Inspects actual PNG (`89 50 4E 47 0D 0A 1A 0A`) and SVG (`<svg` / `<?xml` markup) headers regardless of filename extension (including `.DirIcon`), saving validated icons into `~/.local/share/icons/hicolor/{scalable,<size>}/apps/<slug>.{svg,png}`.
- **`StartupWMClass` Detection:** Inspects bundled `.desktop` `StartupWMClass` or filename, Electron/Chromium `resources/app/package.json` (`resources/app.asar` fallback) and `*.pak` / `locales` metadata, or falls back to a normalized lowercase slug — editable before install and in the Installed tab.
- **GNOME Cache & Diagnostics Logs:** Captures stdout, stderr, and exit codes from `update-desktop-database` and `gtk-update-icon-cache` (skipping safely when `/.flatpak-info` is present), persists per-app logs in `~/.local/share/dropshelf/logs/<slug>.log` and `registry.json`, and includes a collapsible **Diagnostics Log** drawer with **Copy Logs**.

## Project Structure

- `src/` — React + TypeScript + Tailwind CSS v4 GNOME Adwaita-inspired UI
- `src-tauri/` — Rust backend (`archive.rs`, `detector.rs`, `desktop.rs`, `registry.rs`, `paths.rs`, `commands.rs`)
- `packaging/` — Upstream desktop metadata (`io.github.cr33p1ngp4ck3t.DropShelf.metainfo.xml`, `io.github.cr33p1ngp4ck3t.DropShelf.desktop`, and hicolor SVG/PNG icons)

## Replacing the GitHub Username Placeholder

Before publishing or building Flatpak manifests, replace `cr33p1ngp4ck3t` across:
- `src-tauri/tauri.conf.json`
- `packaging/io.github.cr33p1ngp4ck3t.DropShelf.desktop`
- `packaging/io.github.cr33p1ngp4ck3t.DropShelf.metainfo.xml`
- `packaging/icons/hicolor/*/apps/io.github.cr33p1ngp4ck3t.DropShelf.*`

## Development & Build

Ensure Rust (`rustc` / `cargo`), Node.js (`npm`), and Tauri v2 Linux prerequisites (`webkit2gtk4.1`, `gtk3`, `libsoup3`, `openssl`, etc.) are installed:

```bash
npm install
npm run tauri dev
```

To build a release binary:

```bash
npm run tauri build
```
