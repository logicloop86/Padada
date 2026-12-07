#!/usr/bin/env python3
"""已停用。设置侧栏图标改由 `nav_icons::paint` 自绘，不再提交 SF Symbol 位图。

历史说明：这个脚本曾把 padada 侧栏用到的 SF Symbols 预渲染成白色 alpha 蒙版 PNG。

**只在 macOS 上跑一次**，产物（`crates/padada-ui/assets/symbols/*.png`）随源码提交，
其他平台直接用位图，不需要 AppKit。

用法：
    python3 tools/gen_symbols.py

为什么要预渲染而不是运行时调系统 API：
- Windows/Linux 没有 SF Symbols，运行时调用会把图标能力绑死在 macOS（违反铁律五）；
- 位图与平台无关，三个平台共用同一份资源，形状与真机逐像素一致。

参数（15pt / regular / 位图 30px = 15pt@2x）是拿真机截图逐图标 8 倍放大调出来的：
真机图标 ink 约 13~14px，15pt 渲染后 ink 占位 0.867 → 15px rect 里正好 13px。
"""
import io
import os
import sys

import AppKit
from PIL import Image

# NavIcon -> SF Symbol 名。改名要同步改 crates/padada-ui/src/nav_icons.rs 的 symbol()
SYMBOLS = {
    "general": "gearshape.fill",
    "keyboard": "keyboard.fill",
    "sliders": "slider.horizontal.3",
    "capture": "crop",
    "record": "record.circle",
    "history": "clock",
    "output": "doc",
    "imagehost": "icloud.and.arrow.up.fill",
    "ocr": "text.viewfinder",
    "translate": "character.bubble",
    "shield": "lock.shield",
    "info": "info.circle",
    "quit": "power",
}

POINT_SIZE = 13.0
SCALE = 3  # 3x 超采样。1x/2x 在 14px 这个尺寸细节全糊（键盘按键合并成一块），
# 3x 再双线性缩小是实测最锐的一档
CANVAS = 60  # 统一画布（px）= 20pt @3x
WEIGHT = 0.0  # regular


def render(name: str) -> Image.Image:
    img = AppKit.NSImage.imageWithSystemSymbolName_accessibilityDescription_(name, None)
    if img is None:
        raise SystemExit(f"SF Symbol 不存在：{name}")
    cfg = AppKit.NSImageSymbolConfiguration.configurationWithPointSize_weight_(POINT_SIZE, WEIGHT)
    img = img.imageWithSymbolConfiguration_(cfg)
    # 符号**不是正方形**（keyboard 是 23×14）。把矩形画布按原比例铺满
    # 会把它拉伸变形（本项目踩过：键盘 12×13 变成方的，真机是 12×8）。
    # 所以画布取「长边 + 留白」，图形按原始比例居中绘制。
    w, h = img.size()
    # 所有符号共用同一画布尺寸，否则各图 ink 占比不同，画到同一个 15×15 rect 里
    # 会出现"有的图标大有的小"。CANVAS 取最宽符号（keyboard 23pt）的 2x + 2px 余量。
    S = CANVAS
    rep = AppKit.NSBitmapImageRep.alloc().initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel_(
        None, S, S, 8, 4, True, False, "NSDeviceRGBColorSpace", 0, 0
    )
    ctx = AppKit.NSGraphicsContext.graphicsContextWithBitmapImageRep_(rep)
    AppKit.NSGraphicsContext.saveGraphicsState()
    AppKit.NSGraphicsContext.setCurrentContext_(ctx)
    AppKit.NSColor.blackColor().set()
    dw, dh = w * SCALE, h * SCALE
    img.drawInRect_(AppKit.NSMakeRect((S - dw) / 2.0, (S - dh) / 2.0, dw, dh))
    AppKit.NSGraphicsContext.restoreGraphicsState()
    png = rep.representationUsingType_properties_(AppKit.NSBitmapImageFileTypePNG, {})
    src = Image.open(io.BytesIO(png)).convert("RGBA")
    # 只留 alpha，颜色统一为白：运行时按 NavIcon::tint() 乘算着色
    out = Image.new("RGBA", src.size, (255, 255, 255, 0))
    out.putalpha(src.getchannel("A"))
    return out


def main() -> None:
    if sys.platform != "darwin":
        raise SystemExit("只在 macOS 上跑（需要 AppKit 的 SF Symbols）")
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
    out_dir = os.path.join(root, "crates", "padada-ui", "assets", "symbols")
    os.makedirs(out_dir, exist_ok=True)
    for key, sym in SYMBOLS.items():
        img = render(sym)
        path = os.path.join(out_dir, f"{key}.png")
        img.save(path)
        print(f"{key:10s} <- {sym:28s} bbox={img.getchannel('A').getbbox()}")


if __name__ == "__main__":
    main()
