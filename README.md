# padada · 拍嗒

[English](README.md) | [简体中文](README.chinese.md)

![padada — screenshot, annotate and pin, local-first on Windows](docs/readme/banner.png)

<p align="center">
  <img alt="Windows 10/11 x64" src="https://img.shields.io/badge/Windows-10%2F11%20x64-F26A21?style=flat-square">
  <img alt="Rust 1.95" src="https://img.shields.io/badge/Rust-1.95%2B-2F3238?style=flat-square">
  <img alt="MIT" src="https://img.shields.io/badge/License-MIT-2E9B78?style=flat-square">
  <img alt="v0.1.0" src="https://img.shields.io/badge/Version-0.1.0-FF9F43?style=flat-square">
</p>

<p align="center">
  <a href="https://github.com/logicloop86/Padada/releases"><b>Download</b></a> ·
  <a href="https://gitee.com/myspace1111/padada/releases">Gitee mirror</a> ·
  <a href="docs/SHORTCUTS.md">Shortcuts</a> ·
  <a href="docs/RELEASE_NOTES.md">Release notes</a> ·
  <a href="https://github.com/logicloop86/Padada/issues">Feedback</a>
</p>

## A screenshot tool that stays out of your way

Double-tap <kbd>Ctrl</kbd>, drag a region, annotate, copy. padada freezes the screen
before you choose, so the selection stays sharp and stable even on large or
multi-monitor desktops. Everything runs locally; cloud OCR, translation and image
upload only touch the network when you explicitly use them.

![Editor with annotations and the 2+1 toolbars](docs/readme/card-editor.png)

## Gallery

| Settings · light | Settings · dark |
|---|---|
| ![Light settings with update controls](docs/readme/card-settings-light.png) | ![Dark settings with update controls](docs/readme/card-settings-dark.png) |
| **Annotations** | **About & updates** |
| ![Annotation tools and a selected rectangle](docs/readme/card-annotations.png) | ![About page with version and update check](docs/readme/card-about.png) |

## Features

- **Capture** — full screen, window hover, region selection, 8-way handles
  (expand outward / shrink inward at 1:1), aspect lock, magnifier, color picker,
  scrolling capture.
- **Annotate** — rectangle, ellipse, line, arrow, pen, highlighter, mosaic, blur,
  spotlight (multi-spotlight composition), numbered badges, text, image, eraser;
  undo/redo, rotate, crop, multi-select, beautify (background, padding, radius,
  shadow, presets).
- **Output** — copy, save, pin to screen, history, image merge, text QR code,
  image-host upload.
- **Recording** — region MP4; region GIF at 5/10/15 fps, auto-save or ask where
  to save.
- **Text** — local OCR, cloud OCR providers, screenshot translation with 8 target
  languages.
- **Settings** — 12 pages, dark/light themes, Chinese/English UI, configurable
  global shortcuts and toolbar.

## Download & run

**Windows 10/11 x64 · portable ZIP · no installer**

1. Download `padada-0.1.0-win64.zip` (7.1 MB / 7,098,159 bytes) from
   [GitHub Releases](https://github.com/logicloop86/Padada/releases).
2. Extract it anywhere and run `padada.exe`. padada stays in the tray.
3. Double-tap <kbd>Ctrl</kbd> to capture.

- Users in mainland China can use [Gitee Releases](https://gitee.com/myspace1111/padada/releases)
  as the primary mirror; both channels carry the same build.
- No Rust toolchain or VC++ runtime is required — the MSVC CRT is linked statically.
- Data lives in `%LOCALAPPDATA%\padada`; the portable package writes no registry
  entries unless you enable “start at login”.
- macOS native features are in the source tree and passed Mac smoke testing, but no
  macOS package is published yet. macOS builds require Xcode Command Line Tools.
- The build is **not code-signed**. On first run Windows SmartScreen may show
  “Windows protected your PC”; choose **More info → Run anyway**. Verify the
  SHA256 published with each release.

### Updates

Automatic update is built in on Windows. padada checks a signed `updates/latest.json`
(ed25519 signature, Gitee raw primary with GitHub raw fallback) shortly after
startup, at most once every 24 hours, and from **Settings → About → Check for
updates** at any time. A new version shows its notes and size; download progress
can be cancelled. The ZIP is SHA256-verified, entries are whitelisted, and the
portable install is replaced in place with automatic rollback on failure.
Settings and history in `%LOCALAPPDATA%\padada` are never touched.

## Development progress

Windows 0.1.0 is the current public baseline. macOS native capabilities are
merged into `master` and passed David’s Mac smoke test, but a macOS package is
**not published yet**.

| Area | Windows | macOS |
|---|---|---|
| Capture / window / multi-monitor | ✅ | ✅ merged, Mac smoke passed (no package yet) |
| Annotation / undo / rotate / crop | ✅ | ✅ shared core |
| Beautify / presets | ✅ | ✅ shared core |
| Pin to screen / history | ✅ | ✅ merged, cross-space + drag-out smoke passed (no package yet) |
| MP4 recording | ✅ | ✅ merged, ScreenCaptureKit smoke passed (no package yet) |
| GIF recording | ✅ | ⬜ |
| Local OCR | ✅ WinRT | ✅ Vision merged, Mac smoke passed (no package yet) |
| Cloud OCR / translation / upload | ✅ | ✅ shared |
| Global shortcuts | ✅ | ✅ CGEventTap merged, Mac smoke passed (no package yet) |
| Tray / menu bar | ✅ | ✅ NSStatusItem merged, Mac smoke passed (no package yet) |
| Auto update | ✅ signed manifest, startup + manual | ⬜ not packaged yet |
| Main-window rounded corners & shadow | ⬜ | ⬜ |
| Settings-window rounded corners & shadow | ⬜ | ⬜ |
| Semi-bold title font | ⬜ | ⬜ |
| Code signing (SmartScreen) | ⬜ | ⬜ |
| Performance P1/P2 acceptance | 🟡 | 🟡 |
| Third-party recorder capture test | ⬜ | ⬜ |
| Telemetry | ⬜ | ⬜ |

## Shortcuts

| Action | Default |
|---|---|
| Capture region | Double-tap <kbd>Ctrl</kbd> |
| Capture full screen | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>3</kbd> |
| Quick pin | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>4</kbd> |
| Record | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>5</kbd> |
| History | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>6</kbd> |
| Copy / confirm | <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>Enter</kbd> / double-click selection |
| Save | <kbd>Ctrl</kbd>+<kbd>S</kbd> |
| Cancel | <kbd>Esc</kbd> |

Double-tap <kbd>Ctrl</kbd> is reserved for capture by default; copying no longer
occupies it. See [docs/SHORTCUTS.md](docs/SHORTCUTS.md) for the full editor and
tool key map.

## Architecture

Windows uses **wgpu** hardware acceleration for the canvas preview and falls back
to the CPU renderer automatically; non-Windows builds compile a GPU stub and stay
CPU-only. The screenshot pipeline remains CPU-rasterized for deterministic output.

Six Rust crates, one binary:

```
padada-core      geometry, annotations, document/undo, export raster, settings, shortcuts
padada-platform  screen capture, windows, clipboard, hotkeys, tray, recording, storage
padada-render    CPU raster backend (triangles, textures, dirty rectangles)
padada-shell     winit event loop + egui-winit + softbuffer presentation
padada-ui        theme, layout, widgets, editor and settings views
padada-app       state machine and use cases (capture/output/pin/record/edit/settings/tray)
```

Dependencies flow one way: `core ← platform ← app`, `core ← ui ← app`,
`render ← shell ← app`.

## Build from source

Requirements: Windows 10/11 x64, MSVC toolchain, Rust stable **≥ 1.95**.

```bash
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo build --release -p padada-app --locked
# run without requesting elevation
target/release/padada.exe --no-elevate
```

Portable packaging: `tools/package.ps1` builds `padada-<version>-win64.zip` plus
SHA256. Release notes live in [docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md).

## Privacy

Screenshots and annotations are processed locally. Cloud OCR, translation and
image upload run only when you explicitly invoke them; credentials are stored
locally in `%LOCALAPPDATA%\padada` and are never written to logs.

## Contributing

- GitHub Issues / Pull Requests: [logicloop86/Padada](https://github.com/logicloop86/Padada)
- Gitee Issues (mainland China): [myspace1111/Padada](https://gitee.com/myspace1111/padada/issues)

Please include Windows version, reproduction steps and screenshots. Error logs
are available in Settings → About → Error log.

## License

MIT © 2026 padada contributors. See [LICENSE](LICENSE).

## Acknowledgments

Special thanks to [CapCap](https://github.com/realskyrin/capcap) for the inspiration
and UX reference; padada is an independent Windows implementation and is not
affiliated with it.

Also inspired by the original [padada](https://github.com/realskyrin/padada). Built with
[egui](https://github.com/emilk/egui), [winit](https://github.com/rust-windowing/winit),
[image](https://github.com/image-rs/image) and [tiny-skia](https://github.com/RazrFalcon/tiny-skia).
