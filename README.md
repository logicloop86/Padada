<p align="right">
  <b>English</b> · <a href="README.chinese.md">简体中文</a>
</p>

<p align="center">
  <img src="docs/readme/hero.png" alt="拍嗒 padada — a fast, local-first screenshot, annotation and pin tool for Windows" width="100%">
</p>

<p align="center">
  <img alt="Windows 10/11 x64" src="https://img.shields.io/badge/Windows-10%2F11%20x64-F97316?style=flat-square&labelColor=F3F4F6">
  <img alt="Rust 1.95+" src="https://img.shields.io/badge/Rust-1.95%2B-374151?style=flat-square&labelColor=F3F4F6">
  <img alt="v0.1.0" src="https://img.shields.io/badge/Release-v0.1.0-374151?style=flat-square&labelColor=F3F4F6">
  <img alt="MIT" src="https://img.shields.io/badge/License-MIT-374151?style=flat-square&labelColor=F3F4F6">
</p>

<p align="center">
  <a href="https://github.com/logicloop86/Padada/releases"><b>Download portable build</b></a> ·
  <a href="https://gitee.com/myspace1111/padada/releases">China mirror (Gitee)</a> ·
  <a href="docs/SHORTCUTS.md">Shortcuts</a> ·
  <a href="docs/RELEASE_NOTES.md">Release notes</a> ·
  <a href="https://github.com/logicloop86/Padada/issues">Feedback</a>
</p>

## Core experience

<p align="center">
  <img src="docs/readme/editor.png" alt="padada editor with code capture, annotations and the 2+1 toolbars" width="100%">
</p>

Double-tap <kbd>Ctrl</kbd>, drag a region, annotate, copy. The screen is frozen
before you choose, so selections stay sharp on large and multi-monitor desktops.
Everything runs locally; cloud OCR, translation and image upload only run when
you explicitly use them.

## Native light & dark UI

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/readme/settings-light.png" alt="padada light settings with update controls"><br>
      <sub><b>Light</b> · follows the system theme</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/readme/settings-dark.png" alt="padada dark settings with update controls"><br>
      <sub><b>Dark</b> · low-noise focus palette</sub>
    </td>
  </tr>
</table>

## Feature overview

| Area | Capabilities |
|---|---|
| **Capture & selection** | Region, window snap, full screen, scrolling capture, magnifier, live color picker |
| **Annotate & beautify** | Rectangle, arrow, numbered badge, mosaic, spotlight, text, one-click beautify & presets |
| **Output & speed** | Pins, local history, region MP4 & GIF, local/cloud OCR, screenshot translation |
| **Light & private** | Rust + egui, 7.1 MB portable build, no Electron, no telemetry, credentials stay local |

<details>
<summary>About page & automatic updates</summary>

<p align="center">
  <img src="docs/readme/about.png" alt="padada about page with version and update check" width="50%">
</p>

</details>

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
