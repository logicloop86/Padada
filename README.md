<p align="center">
  <img src="docs/readme/banner-en.png" alt="padada banner: cross-platform, one experience — double-tap Ctrl to capture, annotate and pin; Windows and macOS, Linux planned" width="760" />
</p>

<h1 align="center">padada</h1>

<p align="center">
  A fast, local-first, cross-platform screenshot tool: double-tap <code>Ctrl</code> to capture, annotate, scroll-capture, beautify, pin and upload.
</p>

<p align="center">
  <a href="https://github.com/logicloop86/Padada/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/logicloop86/Padada?style=flat-square&color=F97316"></a>
  <a href="https://github.com/logicloop86/Padada/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/logicloop86/Padada/total?style=flat-square"></a>
  <a href="https://github.com/logicloop86/Padada/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/logicloop86/Padada?style=flat-square"></a>
  <img alt="Platforms: Windows 10/11 | macOS 13+" src="https://img.shields.io/badge/platform-Windows%2010%2F11%20%7C%20macOS%2013%2B-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Linux planned" src="https://img.shields.io/badge/Linux-planned-lightgrey?style=flat-square&logo=linux">
  <img alt="Rust 1.95+" src="https://img.shields.io/badge/Rust-1.95%2B-orange?style=flat-square&logo=rust">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-lightgrey?style=flat-square"></a>
</p>

<p align="center">
  <a href="README.chinese.md">简体中文</a> · <b>English</b>
</p>

<p align="center">
  <a href="https://github.com/logicloop86/Padada/releases/latest">Download</a> ·
  <a href="https://gitee.com/myspace1111/padada/releases">China mirror</a> ·
  <a href="docs/RELEASE_NOTES.md">Release notes</a> ·
  <a href="docs/SHORTCUTS.md">Shortcuts</a> ·
  <a href="https://github.com/logicloop86/Padada/issues">Issues</a>
</p>

**A cross-platform screenshot tool built for speed.** Windows 10/11 and macOS share one Rust core and the same editing experience (Linux is planned). Double-tap `Ctrl` and you're in: the screen freezes instantly, windows snap automatically and selections are pixel-exact. Annotate, beautify and pin from one floating editor. Written natively in Rust, about 7 MB portable, lives in the tray — no Electron, no telemetry. Bring your own service when you want cloud OCR, translation or image hosting.

<p align="center">
  <img src="docs/readme/editor-showcase.png" alt="padada editor: numbered callouts, an arrow and a rectangle over a capture, with the annotation toolbar, color bar and action bar" width="760" />
</p>

<!-- Demo GIF placeholder — uncomment once docs/readme/demo.gif exists:
<p align="center">
  <img src="docs/readme/demo.gif" alt="padada demo: double-tap Ctrl, select a region, annotate and copy" width="760" />
</p>
-->

<p align="center">
  <a href="https://github.com/logicloop86/Padada/releases/latest"><b>Download the latest release</b></a> &nbsp;·&nbsp;
  <a href="https://gitee.com/myspace1111/padada/releases">Gitee mirror</a> &nbsp;·&nbsp;
  🪟 <b>Windows 10/11 x64</b> (portable ZIP) &nbsp;·&nbsp; 🍎 <b>macOS 13+ Universal</b> (Apple Silicon + Intel)<br>
  🐧 Linux (planned)
</p>

## Why padada

- **Cross-platform, one experience.** Ships for Windows 10/11 x64 (portable) and macOS 13+ Universal (runs natively on Intel and Apple Silicon). Both share the Rust core, so annotation, beautify, pin and history behave the same, while each platform uses its native capabilities (for example WinRT for local OCR on Windows, Apple Vision on macOS). Linux is planned, not released yet.
- **One shortcut, nothing to learn.** Double-tap `Ctrl` in any app to capture. Full screen, pin, record, history, OCR and translate have their own shortcuts, all customizable.
- **Frozen frame, precise selection.** The screen freezes the moment you start; hover to snap to a window or drag any region. Multi-monitor, with a pixel magnifier and live color picker.
- **Annotations stay editable.** Rectangle, ellipse, line, arrow, pen, highlighter, mosaic, spotlight, numbered badge and text — move and tweak them after placing, undo/redo, rotate and crop.
- **Scrolling capture.** Scroll inside the selection and padada stitches one long image, removing duplicated rows, then keep editing it.
- **One-click beautify.** Gradient or wallpaper backdrop, padding, rounded corners and shadow, with Paper, Midnight, Ocean and Sunset presets.
- **Pin to screen.** Keep a capture floating above every window for reference; on Windows it follows virtual desktops, and `Ctrl`-drag drops it into other apps as a PNG.
- **Local history.** Every capture stays on your disk — edit again, star, batch export or batch upload.
- **OCR & translation.** Local system OCR works offline; translate via OpenAI, DeepSeek, DeepL, DeepLX, Claude or a custom endpoint.
- **Upload to your own image host.** Custom HTTP, S3, Cloudflare R2, Qiniu, Aliyun OSS or Tencent COS; copy links as Markdown or URL. Keys stay on your machine.
- **Region recording.** Record any region to MP4 with optional system audio and microphone; GIF on Windows too.
- **Native Rust, small and fast.** No Electron, no telemetry; signed (ed25519) automatic updates with rollback on failure.

## Preview

<table>
<tr>
  <td align="center">
    <img src="docs/readme/settings-dark.png" alt="padada dark settings window with the CapCap reskin" /><br/>
    <sub><b>Dark by default</b><br/>Ships dark and light token sets plus “Follow system”; switch live in General → Appearance.</sub>
  </td>
</tr>
<tr>
  <td align="center">
    <img src="docs/readme/history.png" alt="History panel with batch export, batch upload queue and uploaded links" width="520" /><br/>
    <sub><b>Local history & batch upload</b><br/>Upload several captures to your image host at once, retry failures one by one, copy links as Markdown or URL.</sub>
  </td>
</tr>
</table>

## Download & run

| Platform | Status | Package |
|---|---|---|
| Windows 10/11 x64 | ✅ Released | `padada-<version>-win64.zip` |
| macOS 13+ Universal | ✅ Released | `padada-<version>-macos-universal.dmg` / `.zip` |
| Linux | 🚧 Planned | — |

| | Windows 10/11 x64 | macOS 13+ (Intel & Apple Silicon) |
|---|---|---|
| **Package** | `padada-<version>-win64.zip` (portable, ~7 MB) | `padada-<version>-macos-universal.dmg` / `.zip` |
| **Run** | Extract anywhere and run `padada.exe`; it lives in the tray | Open the DMG (or unzip) and move Padada.app to Applications |
| **First launch** | Unsigned: SmartScreen may warn — **More info → Run anyway** | Ad-hoc signed, not notarized: right-click → **Open** |

Get the latest build from [GitHub Releases](https://github.com/logicloop86/Padada/releases/latest) or the [Gitee mirror](https://gitee.com/myspace1111/padada/releases) (recommended in mainland China; same build). Verify the SHA256 listed in the [release notes](docs/RELEASE_NOTES.md).

- No installer, no Rust toolchain and no VC++ runtime needed on Windows (the MSVC CRT is statically linked).
- Windows data lives in `%LOCALAPPDATA%\padada`; no registry entries unless you enable “start at login”.
- macOS asks for Screen Recording and Accessibility permission on first use; region recording needs macOS 15+.

## Usage

1. Double-tap `Ctrl` (or use the tray menu) to start a capture.
2. Hover to snap to a window, or drag to select any region.
3. Annotate with the bottom toolbar; the side bar offers OCR, translate, beautify, upload, save, pin and record.
4. Press `Enter`, `Ctrl+C` or double-click the selection to copy; press `Esc` to cancel.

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

Full editor and tool key map: [docs/SHORTCUTS.md](docs/SHORTCUTS.md).

## Privacy

Screenshots and annotations are processed locally. Cloud OCR, translation and image upload run only when you explicitly use them. Credentials are stored locally and are never written to logs. No telemetry.

## For developers

<details>
<summary><b>Automatic updates</b></summary>

padada checks a signed `updates/latest.json` (ed25519; Gitee raw primary, GitHub raw fallback) shortly after startup, at most once every 24 hours, and on demand from **Settings → About → Check for updates**. Updates can download in the background; the package is SHA256- and signature-verified, replaced in place, and rolled back automatically if replacement fails. Settings and history are never touched. See [docs/AUTO-UPDATE.md](docs/AUTO-UPDATE.md) and [docs/MACOS-UPDATE.md](docs/MACOS-UPDATE.md).

</details>

<details>
<summary><b>Architecture</b></summary>

Windows uses **wgpu** hardware acceleration for the canvas preview and falls back to the CPU renderer automatically; other platforms stay CPU-only. Exported screenshots are always CPU-rasterized for deterministic output.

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

Portable packaging: `tools/package.ps1` builds `padada-<version>-win64.zip` plus SHA256. macOS packaging is described in [docs/PACKAGING.md](docs/PACKAGING.md).

</details>

Roadmap and per-platform status: **[docs/ROADMAP.md](docs/ROADMAP.md)** · Release notes: [docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md)

## Contributing

Issues and pull requests are welcome on [GitHub](https://github.com/logicloop86/Padada/issues) or [Gitee](https://gitee.com/myspace1111/padada/issues) (mainland China). Please include your OS version, reproduction steps and screenshots; error logs are in **Settings → About → Error log**.

## License

MIT © 2026 padada contributors. See [LICENSE](LICENSE).

## Acknowledgments

Special thanks to [CapCap](https://github.com/realskyrin/capcap) for the inspiration and UX reference; padada is an independent implementation and is not affiliated with it.

Also inspired by the original [padada](https://github.com/realskyrin/padada). Built with [egui](https://github.com/emilk/egui), [winit](https://github.com/rust-windowing/winit), [image](https://github.com/image-rs/image) and [tiny-skia](https://github.com/RazrFalcon/tiny-skia).
