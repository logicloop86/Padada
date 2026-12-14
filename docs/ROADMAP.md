# Roadmap & platform status

[简体中文](ROADMAP.chinese.md) · Back to [README](../README.md)

**Current release: 0.2.2.** Published packages: Windows x64 portable ZIP and macOS Universal (`.dmg` / `.zip`,
Intel and Apple Silicon). The macOS package is ad-hoc signed and not yet notarized (see [MACOS-SIGNING.md](MACOS-SIGNING.md)).
Platform-level capability details are tracked in [PLATFORM_CAPABILITIES.md](PLATFORM_CAPABILITIES.md).

Legend: ✅ done · 🟡 in progress / partial · ⬜ not started

| Area | Windows | macOS |
|---|---|---|
| Capture / window / multi-monitor | ✅ | ✅ |
| Annotation / undo / rotate / crop | ✅ | ✅ shared core |
| Beautify / presets | ✅ | ✅ shared core |
| Pin to screen / history | ✅ | ✅ merged, cross-space + drag-out smoke passed |
| MP4 recording | ✅ | ✅ ScreenCaptureKit (macOS 15+), smoke passed |
| GIF recording | ✅ | ⬜ |
| Local OCR | ✅ WinRT | ✅ Vision merged, Mac smoke passed |
| Cloud OCR / translation / upload | ✅ | ✅ shared |
| Global shortcuts | ✅ | ✅ CGEventTap merged, Mac smoke passed |
| Tray / menu bar | ✅ | ✅ NSStatusItem merged, Mac smoke passed |
| Auto update | ✅ signed manifest, startup + manual | ✅ signed manifest, zip/dmg replace + rollback |
| Main-window rounded corners & shadow | ⬜ | ⬜ |
| Settings-window rounded corners & shadow | ⬜ | ⬜ |
| Semi-bold title font | ⬜ | ⬜ |
| Code signing (SmartScreen / notarization) | ⬜ | ⬜ |
| Performance P1/P2 acceptance | 🟡 | 🟡 |
| Third-party recorder capture test | ⬜ | ⬜ |
| Telemetry | ⬜ | ⬜ |
