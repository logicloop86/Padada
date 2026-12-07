#!/usr/bin/env python3
"""把品牌原图裁成应用图标资源（透明圆角 PNG）。

原图是带暗色底的正方形海报图，图标本体是一个橙色圆角方块。
本脚本用「从四边泛洪填充暗色背景」得到图标形状的 alpha（不靠猜圆角半径），
再裁到图标墨迹范围并缩放到 256×256，输出到
`crates/capcap-ui/assets/brand/app-icon.png`。

缩放前先按 alpha 预乘，再 LANCZOS，再还原 —— 直接缩 RGBA 会让
透明区域的黑色渗进边缘，在浅色卡片上出现一圈黑边。

用法：
    python tools/gen_app_icon.py <品牌原图> [输出路径]
"""

import sys
from collections import deque

import numpy as np
from PIL import Image

THRESHOLD = 45  # 背景（暗色渐变）最高通道都 < 30，图标最暗边也有 40+


def outline_alpha(im: Image.Image) -> Image.Image:
    """从四边泛洪填充「与外界连通的暗色像素」，其余视为图标。"""
    w, h = im.size
    px = im.load()
    outside = bytearray(w * h)
    queue = deque()

    def push(x: int, y: int) -> None:
        i = y * w + x
        if outside[i] == 0 and max(px[x, y]) < THRESHOLD:
            outside[i] = 1
            queue.append((x, y))

    for x in range(w):
        push(x, 0)
        push(x, h - 1)
    for y in range(h):
        push(0, y)
        push(w - 1, y)

    while queue:
        x, y = queue.popleft()
        if x > 0:
            push(x - 1, y)
        if x < w - 1:
            push(x + 1, y)
        if y > 0:
            push(x, y - 1)
        if y < h - 1:
            push(x, y + 1)

    alpha = Image.new("L", (w, h), 255)
    ap = alpha.load()
    for y in range(h):
        row = y * w
        for x in range(w):
            if outside[row + x]:
                ap[x, y] = 0
    return alpha


def main() -> None:
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    src = sys.argv[1]
    dst = sys.argv[2] if len(sys.argv) > 2 else "crates/capcap-ui/assets/brand/app-icon.png"

    im = Image.open(src).convert("RGB")
    alpha = outline_alpha(im)
    rgba = im.convert("RGBA")
    rgba.putalpha(alpha)

    box = alpha.getbbox()
    pad = 2
    box = (
        max(0, box[0] - pad),
        max(0, box[1] - pad),
        min(im.width, box[2] + pad),
        min(im.height, box[3] + pad),
    )
    cropped = rgba.crop(box)

    arr = np.asarray(cropped).astype(np.float32)
    a = arr[..., 3:4] / 255.0
    prem = arr.copy()
    prem[..., :3] *= a
    resized = np.asarray(
        Image.fromarray(prem.astype(np.uint8)).resize((256, 256), Image.LANCZOS)
    ).astype(np.float32)
    a2 = resized[..., 3:4]
    out = resized.copy()
    out[..., :3] = np.where(a2 > 0, resized[..., :3] * 255.0 / np.maximum(a2, 1.0), 0)
    out[..., 3:4] = a2
    Image.fromarray(np.clip(out, 0, 255).astype(np.uint8), "RGBA").save(dst)
    print("wrote", dst, "crop", box)


if __name__ == "__main__":
    main()
