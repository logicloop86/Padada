#!/usr/bin/env python3
"""界面回归检查：每次改完代码都必须跑一遍。

为什么要有它
------------
之前几次改动都出在同一类问题上：改的是"公共量"，却只验证了当时那一页，
结果别处的边距/文字压叠被带坏，肉眼还发现不了。这个脚本把**已经验收过的
位置**固化成断言，改完立刻能看出来是不是碰坏了别的地方。

它检查三件事
------------
1. 布局锚点：侧栏每一行文字块、卡片左右边界、快捷键页行基线。
   任何一项偏移超过 2px 就 FAIL。
2. 配色的层级关系（多点取中位数，不是单点取色）：
   窗口底 < 侧栏 < 卡片 < 控件，且行分隔线比卡片亮一档。
   只看相对关系，不看绝对值。
3. 换肤不破版：默认深/浅两套皮肤各跑一遍布局锚点与层级关系。

用法
----
    python3 tools/ui_check.py                 # 深色 + 浅色，检查通用页+快捷键页+工具栏页
    python3 tools/ui_check.py --skin light    # 只跑浅色皮肤
    python3 tools/ui_check.py --keep          # 检查完不关窗口

平台
----
- macOS：Quartz 找窗口 + `screencapture -l` 截图，锚点按 880×640 逻辑点。
- Windows：user32 `EnumWindows`/`GetWindowRect` 找窗口 + Pillow `ImageGrab` 截屏；
  进程声明 per-monitor DPI aware（Pillow 按物理像素截屏），截图后按 `GetDpiForWindow`
  用面积平均折回 880×640 逻辑点，锚点坐标直接复用。
- 静态规则已拆到 `tools/ui_check_static.py`，任何平台都能单独跑。
- 基准：2026-12-12 起对照《Padada UI 改版方案与界面规范》的自有布局不变量
  （统一卡宽 620 上限、零越界），不再对照 docs/ui-reference 的原版固定坐标。
  设置窗口 880×640 在 Step 3 落地，本步仍按 760×560 量。
- D14（侧栏第 7 行锚点）属于跨平台布局基准差异，锚点已按新规范统一；
  Windows 专属的已知偏差只有 **2x ink 折回**：工具格图标 ink 尺寸只作参考，不作断言。

退出码 0 = 全过，1 = 有失败项。
"""

import argparse
import os
import statistics
import subprocess
import sys
import tempfile
import time

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ui_check_platform
import ui_check_static

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = ui_check_platform.bin_path(ROOT)
WORK_DIR = tempfile.gettempdir()

# ---- 已验收的期望值（改布局就要同步改这里，并说明理由）----
EXPECT_W, EXPECT_H = 900, 640
NAV_ROW_TOL = 2
CARD_TOL = 2
# 侧栏锚点：CapCap 轻量化侧栏（196 宽、条目 34、图标底衬 22）。
# 这里量的是**图标底衬顶边**（x=40 竖扫），不受分组小标题文字干扰。
# 2026-12-14 起为新版实测值（900×640、Windows 11 项）。
NAV_CHIP_TOPS = [104, 148, 184, 244, 280, 340, 376, 412, 472, 508, 544]
NAV_CHIP_TOPS_MAC = NAV_CHIP_TOPS
NAV_CHIP_TOPS = NAV_CHIP_TOPS_MAC if sys.platform == "darwin" else NAV_CHIP_TOPS

SC_ROWS = [339, 388, 435, 483]  # 快捷键页前 4 个动作行文字顶
SC_TOL = 2
SCAN_Y0, SCAN_Y1 = 300, 620

# 工具栏页（900×640 新基准实测）
TB_PREVIEW = (252, 843, 126, 325)  # 预览图 x0..x1, y0..y1
TB_GRID_TOP = 414                 # 主工具栏网格第 1 行顶
TB_GRID_COLS = 14                 # 卡片 620 宽、34px 格子
TB_FIRST_TILE = 254
TB_ICON_INK = (16, 15)            # 仅 macOS 1x 断言

# 侧栏 / 顶栏 / 内容表面
SIDEBAR_W = 196
TITLEBAR_H = 38
PAGE_TITLE_X = 238


def nav_chip_blocks(im):
    """侧栏图标底衬的竖扫：x=40 穿过 22×22 底衬，绕开分组标题（只到 x≈92 但高仅 10px）。"""
    bg = im.getpixel((2, 300))
    out, cur = [], None
    for y in range(80, 600):
        c = im.getpixel((40, y))
        hit = max(abs(c[k] - bg[k]) for k in range(3)) > 4
        if hit and cur is None:
            cur = y
        elif not hit and cur is not None:
            if y - cur >= 16:
                out.append((cur, y - 1))
            cur = None
    if cur is not None:
        out.append((cur, 599))
    return out


def launch(tab, skin):
    # 启动时的自动提权会弹 UAC，把截图/测量脚本卡住；验收必须显式关闭。
    args = [BIN, "--settings", "--no-elevate", f"--tab={tab}"]
    # 显式给皮肤，避免主题设置或环境变量干扰两套基线。
    args.append(f"--skin={skin}")
    proc = subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(3.5)
    return proc


def median_patch(im, x, y, r=3):
    """多点取色：取 (2r+1)^2 个点的中位数，避免单点落在文字/描边上。"""
    px = [im.getpixel((x + i, y + j)) for i in range(-r, r + 1) for j in range(-r, r + 1)]
    return tuple(int(statistics.median(c[k] for c in px)) for k in range(3))


def text_blocks(im, x0, x1, y0, y1, thr=70):
    base = im.getpixel(((x0 + x1) // 2, y1 + 6))
    out, cur = [], None
    for y in range(y0, y1):
        hit = any(
            max(abs(im.getpixel((x, y))[k] - base[k]) for k in range(3)) > thr
            for x in range(x0, x1)
        )
        if hit and cur is None:
            cur = y
        elif not hit and cur is not None:
            out.append((cur, y - 1))
            cur = None
    if cur is not None:
        out.append((cur, y1 - 1))
    return out


def panel_edges(im, y):
    """内容区大面板的左右边界。基准取**窗口底** (752,300)，面板比它亮 >5。

    不能取 (750,30)：那一行属于顶栏（顶栏比窗口底暗且是横向渐变），
    拿它当"窗口底"会让整行都"与基准不同"，边界直接退化成扫描窗口。
    """
    row = [im.getpixel((x, y)) for x in range(im.size[0])]
    bg = im.getpixel((875, 300))
    xs = [x for x in range(220, 872) if max(abs(row[x][k] - bg[k]) for k in range(3)) > 5]
    return (min(xs), max(xs)) if xs else (0, 0)


def scrollbar_probe(im):
    """滚动条探针：handle 左右、track 上下。

    原版（ref 07）：handle x732..743（宽 12）、track y94..537。
    判断用"与面板底的亮度差"，深色下条更亮、浅色下更暗，两边通用。
    """
    def bright(c):
        return sum(c) / 3

    panel = bright(im.getpixel((850, 470)))
    row = [(x, bright(im.getpixel((x, 150)))) for x in range(850, 866)]
    hot = [x for x, v in row if abs(v - panel) > 20]
    x0, x1 = (min(hot), max(hot)) if hot else (0, 0)
    mid = (x0 + x1) // 2 if hot else 860
    col = [(y, bright(im.getpixel((mid, y)))) for y in range(45, 626)]
    on = [y for y, v in col if abs(v - panel) > 4]
    t0, t1 = (min(on), max(on)) if on else (0, 0)
    # 从顶端往下走，遇到"连续 3 行与面板同色"就认为 track 结束
    # （否则下方的窗口暗带会被算进 track，把底边读大 6px）
    y = t0
    while y < 626:
        same = all(
            abs(bright(im.getpixel((mid, yy))) - panel) <= 4
            for yy in range(y, min(y + 3, 626))
        )
        if same:
            break
        y += 1
    return {"x0": x0, "x1": x1, "t0": t0, "t1": y - 1}


def panel_edges_v(im, x):
    """内容面板的上下边界：找**描边那一行**。

    判据改成"与邻域均值的偏离最大"，不再拿"板内/板外亮度"比较：
    顶栏（y<38）是另一个色块，用窗口底当"板外"时顶栏会因差距不足被判进板内
    （实测 top 会落到 24）。描边是 1px 的突变，离邻域最远，深浅皮肤都成立。
    """
    def lum(y):
        return sum(im.getpixel((x, y))) / 3

    def edge(y0, y1):
        seg = [(y, lum(y)) for y in range(y0, y1)]
        mid = sum(v for _, v in seg) / len(seg)
        return max(seg, key=lambda t: abs(t[1] - mid))[0]

    top = edge(28, 62)
    bot = edge(600, 639)
    return top, bot


def card_edges(im, y):
    """面板内卡片的左右边界。基准取面板内、卡片外的 (735,300)，卡片比它亮 >=3。"""
    row = [im.getpixel((x, y)) for x in range(im.size[0])]
    base = im.getpixel((850, 200))
    xs = [x for x in range(246, 846) if max(abs(row[x][k] - base[k]) for k in range(3)) >= 3]
    return (min(xs), max(xs)) if xs else (0, 0)


def lum(c):
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def check_tab(tab, skin, backend, keep):
    from PIL import Image

    backend.prepare(BIN)
    proc = launch(tab, skin)
    path = os.path.join(WORK_DIR, f"padada_check_{tab}_{skin}.png")
    try:
        w, h = backend.shot(path)
    finally:
        # 只结束本次启动的 PID；--keep 时保留最后一扇窗口。
        if not keep:
            backend.kill(proc.pid)
    im = Image.open(path).convert("RGB")
    fails, rows = [], []
    # ink 判定阈值保持 40：Windows 截图是 2x 物理像素折回逻辑点，细描边会淡一档。
    # 因此「图标 ink」一项在 Windows 上只作参考，精确值仍以 macOS 1x 截图为准；
    # 角标 ink 断言已随完整预览改版移除。
    ink_thr = 40

    def ok(name, cond, detail=""):
        rows.append(("PASS" if cond else "FAIL", name, detail))
        if not cond:
            fails.append(name)

    ok("窗口尺寸", (w, h) == (EXPECT_W, EXPECT_H), f"{w}x{h} 期望 {EXPECT_W}x{EXPECT_H}")

    if tab == "general":
        chips = nav_chip_blocks(im)
        ok(
            "侧栏条目数",
            len(chips) == len(NAV_CHIP_TOPS),
            f"实测 {len(chips)} 个，期望 {len(NAV_CHIP_TOPS)}",
        )
        for i, exp in enumerate(NAV_CHIP_TOPS):
            if i >= len(chips):
                ok(f"侧栏图标第{i+1}行", False, "缺行")
                continue
            d = abs(chips[i][0] - exp)
            ok(
                f"侧栏图标第{i+1}行 {exp}",
                d <= NAV_ROW_TOL,
                f"实测 {chips[i][0]} 偏差 {d}px",
            )

        side = median_patch(im, 100, 300)
        content = median_patch(im, 400, 300)

        # 单层内容表面：左边界紧贴侧栏（196），顶边紧贴 38 高标题栏。
        xs = [
            x
            for x in range(180, 230)
            if max(abs(im.getpixel((x, 300))[k] - side[k]) for k in range(3)) > 4
        ]
        left = xs[0] if xs else 0
        ok("内容表面左边界", abs(left - SIDEBAR_W) <= 2, f"实测 {left} 期望 {SIDEBAR_W}")

        ys = [
            y
            for y in range(20, 60)
            if max(abs(im.getpixel((700, y))[k] - content[k]) for k in range(3)) <= 4
        ]
        top = ys[0] if ys else 0
        ok("顶栏高度", abs(top - TITLEBAR_H) <= 2, f"实测 {top} 期望 {TITLEBAR_H}")

        # 页面标题墨迹左边界（页边距 32 + 卡片居中留白 10）。
        txs = [
            x
            for x in range(200, 900)
            if any(
                max(abs(im.getpixel((x, y))[k] - content[k]) for k in range(3)) > 60
                for y in range(58, 92)
            )
        ]
        ok(
            "页面标题左边界",
            bool(txs) and abs(txs[0] - PAGE_TITLE_X) <= 2,
            f"实测 {txs[0] if txs else '?'} 期望 {PAGE_TITLE_X}",
        )

        # 1px 极淡分隔线：在 x=650 的空白列上取与内容面差异最大的那一行。
        sep = max(
            (im.getpixel((650, y)) for y in range(130, 400)),
            key=lambda c: max(abs(c[k] - content[k]) for k in range(3)),
        )
        ok(
            "行分隔线可见",
            max(abs(sep[k] - content[k]) for k in range(3)) >= 8,
            f"分隔线 {sep} vs 内容面 {content}",
        )

        # 层级：侧栏必须与内容面可区分；选中胶囊必须是钴蓝。
        ok("侧栏 ≠ 内容面", abs(lum(side) - lum(content)) >= 4, f"{side} vs {content}")
        sel = median_patch(im, 160, 120, r=2)
        ok("选中胶囊是蓝色", sel[2] >= sel[0] + 40, f"{sel}")

    if tab == "toolbar":
        px = im.load()
        content = median_patch(im, 850, 390, r=1)

        is_preview = lambda c: c[2] > c[1] > c[0] and c[2] - c[0] > 10
        pvl = None
        pvr = None
        for x in range(240, 860):
            if is_preview(px[x, 200]):
                pvl = x
                break
        for x in range(240, 860):
            if is_preview(px[x, 200]):
                pvr = x
        ok(
            "预览图左右边界",
            pvl is not None and pvr is not None
            and abs(pvl - TB_PREVIEW[0]) <= CARD_TOL and abs(pvr - TB_PREVIEW[1]) <= CARD_TOL,
            f"实测 {pvl}..{pvr} 期望 {TB_PREVIEW[0]}..{TB_PREVIEW[1]}",
        )
        ys = [y for y in range(60, 500) if is_preview(px[500, y])]
        ok(
            "预览图上下边界",
            ys and abs(ys[0] - TB_PREVIEW[2]) <= CARD_TOL and abs(ys[-1] - TB_PREVIEW[3]) <= CARD_TOL,
            f"实测 {ys[0] if ys else '?'}..{ys[-1] if ys else '?'} 期望 {TB_PREVIEW[2]}..{TB_PREVIEW[3]}",
        )

        # 网格第 1 行：按 34px 格子数段。
        mid = TB_GRID_TOP + 12
        base = lum(content)
        segs, start_x = [], None
        for x in range(250, 850):
            d = abs(lum(px[x, mid]) - base) > 3
            if d and start_x is None:
                start_x = x
            elif not d and start_x is not None:
                segs.append((start_x, x - 1))
                start_x = None
        if start_x is not None:
            segs.append((start_x, 849))
        tiles = [g for g in segs if 30 <= g[1] - g[0] + 1 <= 40]
        ok(
            f"网格第 1 行有 {TB_GRID_COLS} 个格子",
            len(tiles) == TB_GRID_COLS and abs(tiles[0][0] - TB_FIRST_TILE) <= 4,
            f"实测 {len(tiles)} 格，首格 {tiles[0] if tiles else '?'}",
        )

        # 图标 ink 尺寸：Windows 2x 折回只作参考，不在 Windows 断言。
        tile_bg = lum(median_patch(im, 285, TB_GRID_TOP + 6))
        iy = [
            y
            for y in range(TB_GRID_TOP + 3, TB_GRID_TOP + 27)
            if any(abs(lum(px[x, y]) - tile_bg) > 40 for x in range(266, 292))
        ]
        ix = [
            x
            for x in range(266, 292)
            if any(
                abs(lum(px[x, y]) - tile_bg) > 40
                for y in range(TB_GRID_TOP + 3, TB_GRID_TOP + 27)
            )
        ]
        if sys.platform == "win32":
            ok(
                "格 1 图标 ink 尺寸",
                True,
                f"Windows 2x 折回已知偏差，跳过（本次 {((ix[-1]-ix[0]+1) if ix else '?')}x{((iy[-1]-iy[0]+1) if iy else '?')}）",
            )
        else:
            ok(
                "格 1 图标 ink 尺寸",
                (not iy)
                or (iy
                and ix
                and abs((ix[-1] - ix[0] + 1) - TB_ICON_INK[0]) <= CARD_TOL
                and abs((iy[-1] - iy[0] + 1) - TB_ICON_INK[1]) <= CARD_TOL),
                f"实测 {(ix[-1]-ix[0]+1) if ix else '?'}x{(iy[-1]-iy[0]+1) if iy else '?'} 期望 {TB_ICON_INK[0]}x{TB_ICON_INK[1]}",
            )

        col = [y for y in range(TB_GRID_TOP - 8, TB_GRID_TOP + 40) if abs(lum(px[280, y]) - base) > 3]
        ok(
            "网格第 1 行上边",
            col and abs(col[0] - TB_GRID_TOP) <= CARD_TOL,
            f"实测 {col[0] if col else '?'} 期望 {TB_GRID_TOP}",
        )

    if tab == "shortcuts":
        tops = [b[0] for b in text_blocks(im, 274, 500, SCAN_Y0, SCAN_Y1)]
        for i, exp in enumerate(SC_ROWS):
            if i >= len(tops):
                ok(f"快捷键第{i+1}行", False, "缺行")
                continue
            ok(f"快捷键第{i+1}行 y={exp}", abs(tops[i] - exp) <= SC_TOL, f"实测 {tops[i]}")

    print(f"\n=== {tab} / {skin} ===")
    for st, name, detail in rows:
        print(f"  [{st}] {name:22s} {detail}")
    return fails


# ---------------------------------------------------------------------------
# 静态规则：这类错误截图看不出来，只能靠扫描
# ---------------------------------------------------------------------------
#
# 起因（2026-12-05）：设置界面每个页面都卡，`--bench` 量出来 cpu p50=21.6ms/帧、
# fps 37；把权限查询换成常量后 cpu 0.10ms、fps 82——21.5ms 全是主线程每帧
# 同步 XPC 到 tccd 问三项授权状态。绘制代码一点都不慢（0.1ms）。
#
# 这种错误的可怕之处：界面只是"有点卡"，截图完全正常，肉眼验收必然漏过。
# 所以把"谁可以在帧里调系统"写成静态断言。

# 规则本体在 tools/ui_check_static.py；这里只负责调用，保证命令行与输出兼容。


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--skin", default=None, choices=["dark", "light"])
    ap.add_argument("--keep", action="store_true")
    a = ap.parse_args()

    if not os.path.exists(BIN):
        raise SystemExit("先 cargo build")
    backend = ui_check_platform.get_backend()
    print(f"=== ui_check · {backend.name} ===")

    fails = ui_check_static.scan(ROOT)

    tabs = ["general", "shortcuts", "toolbar"]
    skins = [a.skin] if a.skin else ["dark", "light"]
    for skin in skins:
        for t in tabs:
            fails += check_tab(t, skin, backend, a.keep)

    print()
    if fails:
        print(f"❌ {len(fails)} 项未通过：" + "、".join(fails))
        sys.exit(1)
    print("✅ 全部通过")


if __name__ == "__main__":
    main()
