<div align="center">
  <img src="src/assets/dropshelf-logo.svg" alt="DeskShelf Logo" width="108" height="108" />
  <h1>DeskShelf</h1>
  <p>
    <strong>Install standalone Linux archives, AppImages, and binaries with zero-effort GNOME desktop integration.</strong>
  </p>

  <p>
    <img src="https://img.shields.io/badge/Tauri-v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Rust-Backend-CE422B?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/React-19-61DAFB?style=for-the-badge&logo=react&logoColor=black" alt="React 19" />
    <img src="https://img.shields.io/badge/TypeScript-5.7-3178C6?style=for-the-badge&logo=typescript&logoColor=white" alt="TypeScript" />
    <img src="https://img.shields.io/badge/Tailwind_CSS-v4-06B6D4?style=for-the-badge&logo=tailwindcss&logoColor=white" alt="Tailwind CSS v4" />
    <img src="https://img.shields.io/badge/License-GPL--3.0--or--later-2EC27E?style=for-the-badge" alt="License: GPL-3.0-or-later" />
  </p>

  <p>
    <img src="https://img.shields.io/badge/Platform-Linux%20%7C%20Fedora%20Silverblue-3584E4?style=flat-square&logo=fedora&logoColor=white" alt="Linux & Fedora Silverblue" />
    <img src="https://img.shields.io/badge/Desktop-GNOME%20Wayland%20%26%20X11-4A86CF?style=flat-square&logo=gnome&logoColor=white" alt="GNOME Wayland & X11" />
    <img src="https://img.shields.io/badge/App_ID-io.github.cr33p1ngp4ck3t.DeskShelf-1A5FB4?style=flat-square" alt="App ID" />
  </p>
</div>

---

**DeskShelf** by **cr33p1ngp4ck3t** (`io.github.cr33p1ngp4ck3t.DeskShelf`) is a native Linux desktop installer built with **Tauri v2**, **Rust**, **React**, and **Tailwind CSS** using a **GNOME Adwaita**-inspired light/dark interface. It is designed especially for immutable distributions like **Fedora Silverblue** where installing portable tarballs, ZIPs, AppImages, and standalone binaries should never require mutating `/usr`.

---

## Screenshots

<table>
  <tr>
    <td align="center">
      <img src="screenshots/install-view.png" alt="DeskShelf Install View" width="100%" />
      <br />
      <sub><b>Install View</b> — Drag &amp; drop archives, AppImages, or raw binaries</sub>
    </td>
    <td align="center">
      <img src="screenshots/installed-view.png" alt="DeskShelf Installed Apps View" width="100%" />
      <br />
      <sub><b>Installed View</b> — Launch, update in place, inspect logs, or uninstall</sub>
    </td>
  </tr>
</table>

---

## Key Features

- **Drag-and-Drop & Native File Picker:** Uses Tauri's native window drag-and-drop events (`tauri://drag-drop` via `getCurrentWebview().onDragDropEvent`) and `@tauri-apps/plugin-dialog` for `.tar.gz`, `.tgz`, `.tar.xz`, `.txz`, `.zip`, `.AppImage`, and raw ELF/script binaries.
- **Smart Extraction & Path Portability:** Dynamically resolves `$HOME` and `$XDG_DATA_HOME` (targeting `~/.local/share` inside Flatpak sandboxes), extracts into `~/.local/share/dropshelf/apps/<slug>/`, strips redundant single top-level wrapper folders, and safely protects against path traversal / symlink escapes.
- **AppImage Support (`--appimage-extract`):** Copies `.AppImage` files to `~/.local/share/dropshelf/apps/<slug>/<slug>.AppImage` (`0o755`), extracts metadata & icons via `--appimage-extract` in a self-cleaning `/tmp` workspace, and ensures AppImages appear first in executable selection.
- **Byte-Level Icon Validation:** Inspects actual PNG (`89 50 4E 47 0D 0A 1A 0A`) and SVG (`<svg` / `<?xml`) headers regardless of filename extension (including `.DirIcon` or misnamed `.png` files), places validated icons into `~/.local/share/icons/hicolor/{scalable,<size>}/apps/<slug>.{svg,png}`, and logs warnings when extensions mismatch.
- **Automatic `StartupWMClass` & Reverse-DNS Naming:** Detects Wayland/X11 window IDs from bundled `.desktop` files, `resources/app/package.json`, `resources/app.asar` header JSON (`appId`, `productName`, `name`), Chromium `*.pak`/`locales`, or executable slugs — and names reverse-DNS entries `~/.local/share/applications/<StartupWMClass>.desktop` (e.g., `bot.dusk.app.desktop`) so GNOME matches dock icons cleanly.
- **CLI Integration & Cache Diagnostics:** Optionally symlinks commands into `~/.local/bin/<slug>`, captures `stdout`, `stderr`, and exit status from `update-desktop-database` and `gtk-update-icon-cache` (safely skipping inside `/.flatpak-info` sandboxes), persists logs to `~/.local/share/dropshelf/logs/<slug>.log`, and provides a collapsible **Diagnostics Log** drawer with one-click **Copy Logs**.

---

## Project Structure

```text
DeskShelf/
├── packaging/
│   ├── io.github.cr33p1ngp4ck3t.DeskShelf.desktop
│   ├── io.github.cr33p1ngp4ck3t.DeskShelf.metainfo.xml
│   └── icons/hicolor/                     # Scalable SVG & 128/256/512 PNG icons
├── screenshots/                           # AppStream & README screenshots
├── src/                                   # React + TypeScript + Tailwind CSS v4 UI
│   ├── assets/dropshelf-logo.svg
│   ├── components/                        # HeaderBar, DropZone, InspectPanel, InstalledView, DiagnosticsDrawer
│   ├── api.ts                             # Typed Tauri IPC + dialog wrappers
│   └── types.ts
└── src-tauri/                             # Rust backend & Tauri v2 configuration
    ├── capabilities/default.json
    ├── icons/
    ├── tauri.conf.json                    # enableGTKAppId + assetProtocol scope
    └── src/
        ├── archive.rs                     # Tar/Zip/AppImage/Binary extraction
        ├── commands.rs                    # Tauri IPC commands (inspect, install, update, uninstall)
        ├── desktop.rs                     # XDG .desktop, hicolor icons, cache commands, self-registration
        ├── detector.rs                    # ELF/AppImage, StartupWMClass, ASAR & icon inspection
        ├── models.rs
        ├── paths.rs                       # Dynamic $HOME / $XDG_DATA_HOME & byte magic helpers
        └── registry.rs                    # Atomic registry.json + persistent per-app logs
```

---

## Development & Local GNOME Installation

### Prerequisites (Fedora / Silverblue Toolbox)

```bash
toolbox enter
sudo dnf install -y gcc gcc-c++ make pkgconf-pkg-config libatomic \
  webkit2gtk4.1-devel gtk3-devel libsoup3-devel openssl-devel \
  librsvg2-devel libappindicator-gtk3-devel xz-devel file
```

### Run in Development Mode

```bash
npm install
npm run tauri dev
```

### Build & Install Locally for GNOME

```bash
npm run tauri build -- --no-bundle
mkdir -p ~/.local/bin
cp src-tauri/target/release/deskshelf ~/.local/bin/deskshelf
chmod +x ~/.local/bin/deskshelf
~/.local/bin/deskshelf
```

On first launch outside Flatpak, DeskShelf registers its own `.desktop` entry and hicolor icons into `~/.local/share/applications/` and `~/.local/share/icons/hicolor/` so it appears immediately in GNOME's App Grid and Dock.

### Verification

```bash
cd src-tauri && cargo test && cargo clippy -- -D warnings
npm run build
desktop-file-validate packaging/io.github.cr33p1ngp4ck3t.DeskShelf.desktop
appstreamcli validate --pedantic --no-net packaging/io.github.cr33p1ngp4ck3t.DeskShelf.metainfo.xml
```

---

## License

Licensed under **GPL-3.0-or-later**.
