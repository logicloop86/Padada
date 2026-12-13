#!/usr/bin/env python3
"""从 assets/brand 的定稿 PNG 安装应用/托盘图标（可复现）。

- icon-256.png -> crates/padada-ui/assets/brand/app-icon.png（顶栏/关于页/窗口）
- 用 icon-16/32/64/128/256 原始 PNG 组装 crates/padada-app/assets/app.ico
  （每个尺寸都是设计师导出的原图，不从 1024 粗暴缩放）
- tray-light/dark-16/32.png -> crates/padada-platform/assets/tray/

用法（仓库根目录）：
    python tools/gen_app_icon.py
"""
from pathlib import Path
import shutil
import struct

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "assets" / "brand"
BRAND = ROOT / "crates" / "padada-ui" / "assets" / "brand"
APP = ROOT / "crates" / "padada-app" / "assets"
TRAY = ROOT / "crates" / "padada-platform" / "assets" / "tray"
SIZES = [16, 32, 64, 128, 256]


def make_ico(out: Path) -> None:
    entries = []
    for s in SIZES:
        p = SRC / f"icon-{s}.png"
        entries.append((s, p.read_bytes()))
    offset = 6 + 16 * len(entries)
    data = bytearray(struct.pack("<HHH", 0, 1, len(entries)))
    for s, blob in entries:
        w = 0 if s == 256 else s
        data += struct.pack("<BBBBHHII", w, w, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
    for _, blob in entries:
        data += blob
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(data)


def main() -> None:
    for s in SIZES:
        if not (SRC / f"icon-{s}.png").is_file():
            raise SystemExit(f"缺少 {SRC / f'icon-{s}.png'}")
    BRAND.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(SRC / "icon-256.png", BRAND / "app-icon.png")
    make_ico(APP / "app.ico")
    TRAY.mkdir(parents=True, exist_ok=True)
    for name in (
        "tray-light-16.png",
        "tray-light-32.png",
        "tray-dark-16.png",
        "tray-dark-32.png",
    ):
        shutil.copyfile(SRC / name, TRAY / name)
    print(f"app-icon.png / app.ico {SIZES} / tray {TRAY.relative_to(ROOT)} 已更新")


if __name__ == "__main__":
    main()
