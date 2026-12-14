<p align="right"><b>English</b> · <a href="README.chinese.md">简体中文</a></p>

<p align="center">
  <img src="docs/readme/hero-en.png" alt="padada — capture, annotate, pin. A fast, local-first screenshot tool for Windows and macOS" width="100%">
</p>

<p align="center">
  <a href="https://github.com/logicloop86/Padada/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/logicloop86/Padada?style=flat-square&color=F97316&label=release"></a>
  <a href="https://github.com/logicloop86/Padada/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/logicloop86/Padada/total?style=flat-square&color=374151"></a>
  <a href="https://github.com/logicloop86/Padada/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/logicloop86/Padada?style=flat-square&color=374151"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-374151?style=flat-square">
  <img alt="Rust 1.95+" src="https://img.shields.io/badge/Rust-1.95%2B-374151?style=flat-square&logo=rust">
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-374151?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://github.com/logicloop86/Padada/releases/latest"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%20x64-F97316?style=for-the-badge&logo=windows&logoColor=white"></a>
  <a href="https://github.com/logicloop86/Padada/releases/latest"><img alt="Download for macOS" src="https://img.shields.io/badge/Download-macOS%20Universal-111827?style=for-the-badge&logo=apple&logoColor=white"></a>
  <a href="https://gitee.com/myspace1111/padada/releases"><img alt="Gitee mirror (mainland China)" src="https://img.shields.io/badge/Mirror-Gitee-C71D23?style=for-the-badge&logo=gitee&logoColor=white"></a>
</p>

<p align="center">
  <b>Double-tap <kbd>Ctrl</kbd>, drag, annotate, copy.</b><br>
  A tiny native screenshot tool written in Rust — no Electron, no telemetry, everything stays on your machine.
</p>

<p align="center">
  <img src="docs/readme/editor-showcase.png" alt="padada editor: a code window captured with numbered callouts, an arrow, and the annotation and action toolbars" width="100%">
</p>

<!-- Demo GIF placeholder — uncomment once docs/readme/demo.gif exists:
<p align="center">
  <img src="docs/readme/demo.gif" alt="padada demo: double-tap Ctrl, select a region, annotate and copy" width="100%">
</p>
-->

The screen is frozen the moment you start, so selections stay pixel-sharp on large and multi-monitor setups.
Annotate with rectangles, arrows, numbered badges, text, mosaic and spotlight, then copy, save or pin.

## Features

<p align="center">
  <img src="docs/readme/features-en.png" alt="Feature overview: scrolling capture, pin to screen, OCR and translation, screen recording, one-click beautify, local history" width="100%">
</p>

Also included: window snapping, full-screen capture, pixel magnifier and live color picker,
undo/redo, rotate and crop, image upload to your own host (S3, R2, custom HTTP and more), and signed automatic updates.

## Light & dark

<p align="center">
  <img src="docs/readme/themes.png" alt="padada settings window in the light theme (left) and the dark theme (right)" width="100%">
</p>
<p align="center"><sub>Follows the system theme, or pick light or dark in <b>Settings → General</b>.</sub></p>

## Download & run

| | Windows 10/11 x64 | macOS 13+ (Intel & Apple Silicon) |
|---|---|---|
| **Package** | `padada-<version>-win64.zip` (portable, ~7 MB) | `padada-<version>-macos-universal.dmg` / `.zip` |
| **Run** | Extract anywhere and run `padada.exe`; it lives in the tray | Open the DMG (or unzip) and move Padada.app to Applications |
| **First launch** | Unsigned: SmartScreen may warn — **More info → Run anyway** | Ad-hoc signed, not notarized: right-click → **Open** |

Get the latest build from [GitHub Releases](https://github.com/logicloop86/Padada/releases/latest) or the
[Gitee mirror](https://gitee.com/myspace1111/padada/releases) (recommended in mainland China; same build).
Verify the SHA256 listed in the [release notes](docs/RELEASE_NOTES.md).

- No installer, no Rust toolchain and no VC++ runtime needed on Windows (the MSVC CRT is statically linked).
- Windows data lives in `%LOCALAPPDATA%\padada`; no registry entries unless you enable “start at login”.
- macOS asks for Screen Recording and Accessibility permission on first use; region recording needs macOS 15+.

## Shortcuts

| Action | Default |
|---|---|
| Capture region | Double-tap <kbd>Ctrl</kbd> |
| Capture full screen | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>3</kbd> |
| Quick pin | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>4</kbd> |
| Record | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>5</kbd> |
| History | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>6</kbd> |
| OCR / Translate screenshot | <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>1</kbd> / <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>2</kbd> |
| Copy / confirm | <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>Enter</kbd> / double-click the selection |
| Save · Cancel | <kbd>Ctrl</kbd>+<kbd>S</kbd> · <kbd>Esc</kbd> |

Every shortcut can be changed in Settings. Full editor and tool key map: [docs/SHORTCUTS.md](docs/SHORTCUTS.md).

## Privacy

Screenshots and annotations are processed locally. Cloud OCR, translation and image upload run only when you
explicitly use them. Credentials are stored locally and are never written to logs. No telemetry.

## For developers

<details>
<summary><b>Automatic updates</b></summary>

padada checks a signed `updates/latest.json` (ed25519; Gitee raw primary, GitHub raw fallback) shortly after
startup, at most once every 24 hours, and on demand from **Settings → About → Check for updates**. Updates can
download in the background; the package is SHA256- and signature-verified, replaced in place, and rolled back
automatically if replacement fails. Settings and history are never touched.
See [docs/AUTO-UPDATE.md](docs/AUTO-UPDATE.md) and [docs/MACOS-UPDATE.md](docs/MACOS-UPDATE.md).

</details>

<details>
<summary><b>Architecture</b></summary>

Windows uses **wgpu** hardware acceleration for the canvas preview and falls back to the CPU renderer
automatically; other platforms stay CPU-only. Exported screenshots are always CPU-rasterized for deterministic output.

Six Rust crates, one binary:

```
padada-core      geometry, annotations, document/undo, export raster, settings, shortcuts
padada-platform  screen capture, windows, clipboard, hotkeys, tray, recording, storage
padada-render    CPU raster backend (triangles, textures, dirty rectangles)
padada-shell     winit event loop + egui-winit + softbuffer presentation
padada-ui        theme, layout, widgets, editor and settings views
padada-app       state machine and use cases (capture/output/pin/record/edit/settings/tray)
```

Dependencies flow one way: `core ← platform ← app`, `core ← ui ← app`, `render ← shell ← app`.

</details>

<details>
<summary><b>Build from source</b></summary>

Requirements: Rust stable **≥ 1.95**; on Windows the MSVC toolchain, on macOS the Xcode Command Line Tools.

```bash
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo build --release -p padada-app --locked
# run without requesting elevation (Windows)
target/release/padada.exe --no-elevate
```

Portable packaging: `tools/package.ps1` builds `padada-<version>-win64.zip` plus SHA256.
macOS packaging is described in [docs/PACKAGING.md](docs/PACKAGING.md).

</details>

Roadmap and per-platform status: **[docs/ROADMAP.md](docs/ROADMAP.md)** · Release notes: [docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md)

## Contributing

Issues and pull requests are welcome on [GitHub](https://github.com/logicloop86/Padada/issues) or
[Gitee](https://gitee.com/myspace1111/padada/issues) (mainland China). Please include your OS version,
reproduction steps and screenshots; error logs are in **Settings → About → Error log**.

## License

MIT © 2026 padada contributors. See [LICENSE](LICENSE).

## Acknowledgments

Special thanks to [CapCap](https://github.com/realskyrin/capcap) for the inspiration and UX reference;
padada is an independent implementation and is not affiliated with it.

Also inspired by the original [padada](https://github.com/realskyrin/padada). Built with
[egui](https://github.com/emilk/egui), [winit](https://github.com/rust-windowing/winit),
[image](https://github.com/image-rs/image) and [tiny-skia](https://github.com/RazrFalcon/tiny-skia).
