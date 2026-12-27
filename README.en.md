<div align="center">
  <img src="assets/app-icon.png" alt="Mist Deck" width="96" height="96">
  <h1>Mist Deck</h1>
  <p>A local, non-destructive image manager built with Rust and GPUI</p>
  <p>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="License: Apache-2.0"></a>
  </p>
  <p><a href="README.md">日本語</a> | English</p>
</div>

## Overview

**Mist Deck** is a local desktop image manager designed around the following principles:

- **Non-destructive management**: Imported image files are never moved or copied; metadata and thumbnails are stored in a local SQLite database referencing original paths.
- **Date-grouped view**: Automatically groups images onto separate rows by day, month, or year using taken, modified, or imported date.
- **Rust + [GPUI](https://github.com/zed-industries/gpui)**: Fast, native desktop rendering.

## Features

- **Non-destructive import & link checking**: Drag-and-drop import for files and folders, optional group/tag assignment on import, and automatic missing-link check on startup.
- **Viewing & selection**: Date-grouped and grid views, thumbnail size slider, sorting, persisted display settings, marquee drag selection, and `Ctrl`+click multi-selection.
- **Groups & tags**: Hierarchical groups (drag-and-drop move/reorder, expand/collapse, rename), a two-pane tag picker with tag groups, and a folder manager (batch removal, rescan, group reordering).
- **Search & filtering**: Keyword search, plus filtering by rating, extension, color (presets & color picker), and tags.
- **Inspector & lightbox**: EXIF metadata (camera, lens, aperture, shutter speed, ISO, focal length, exposure bias), color palette display, and a lightbox with scroll-wheel zoom and drag panning.
- **Auto-import & camera sync**: Watch folders for automatic import of newly added images, and removable-drive `DCIM` detection to safely move photos to your PC and import them automatically.
- **Multilingual UI**: Instant switching between Japanese and English from the Display Settings menu.
- **In-app auto-update**: Detects new releases from GitHub Releases, downloads with SHA-256 verification, and applies updates (Windows Installer, portable ZIP, and macOS).

## Supported Image Formats

- **Standard**: `png`, `jpg`, `jpeg`, `webp`, `gif`, `bmp`, `tif`, `tiff`, `ico`, `tga`, `qoi`
- **RAW**: `arw`, `cr2`, `cr3`, `crw`, `dng`, `nef`, `nrw`, `orf`, `ori`, `pef`, `raf`, `raw`, `rw2`, `rwl`, `srw`, `3fr`, `fff`, `x3f`, `ari`, `crm`, `dcr`, `dcs`, `erf`, `iiq`, `kdc`, `mef`, `mos`, `mrw`, `qtk`

## Installation

Download the latest release from [GitHub Releases](https://github.com/mistgfcs/MistDeck/releases):

- **Windows (Installer)**: `mist-deck-<tag>-windows-x86_64-setup.exe`
- **Windows (Portable ZIP)**: `mist-deck-<tag>-windows-x86_64.zip`

Note: The CI and release pipelines currently build Windows artifacts only.

## Keyboard Shortcuts

Available when no text input is focused:

| Key | Action |
| --- | --- |
| `Space` | Open / close lightbox |
| `Esc` | Close active dialog, menu, or lightbox |
| `←` / `→` | Navigate to previous / next image in lightbox |
| `Ctrl+A` (`Cmd+A`) | Select all visible images |
| `Delete` | Remove selected images from the library (with confirmation) |
| `0` – `5` | Set rating (★0–5) on selected images |

## Development & Build

### Prerequisites

- Rust (stable toolchain supporting Edition 2024)

### Commands

```sh
# Run
cargo run

# Lint (zero warnings)
cargo clippy --all-targets --locked -- -D warnings

# Test
cargo test --locked

# Release build
cargo build --release --locked
```

## Data Storage & Environment Variables

Library data (`library.sqlite` and `thumbnails/`) is stored in your OS local application data directory.

| Variable | Description |
| --- | --- |
| `MIST_DECK_DATA_DIR` | Override the directory where the database and thumbnails are stored |
| `MIST_DECK_UPDATE_REPO` | Override the GitHub repository (`owner/repo`) used for auto-update checks (default: `mistgfcs/MistDeck`) |
| `MIST_DECK_DISABLE_AUTO_UPDATE` | Set to `1` or `true` to disable automatic update checks on startup |

## License

[Apache License 2.0](LICENSE) — Copyright 2026 mistgfcs

### Key Dependencies

- [GPUI](https://github.com/zed-industries/gpui) (`Apache-2.0`)
- [rawler](https://crates.io/crates/rawler) (`LGPL-2.1`) — RAW image decoding
- [image](https://crates.io/crates/image) (`MIT OR Apache-2.0`)
- [rusqlite](https://crates.io/crates/rusqlite) (`MIT`)
- [kamadak-exif](https://crates.io/crates/kamadak-exif) (`BSD-2-Clause`)
- [ureq](https://crates.io/crates/ureq) (`MIT OR Apache-2.0`)
- [zip](https://crates.io/crates/zip) (`MIT`)
