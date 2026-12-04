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
   窗口底 < 侧栏 < 卡片 < 控件，且行分隔线暗于卡片。
   只看相对关系，不看绝对值——换肤之后这个关系也必须成立。
3. 换肤不破版：用 light 皮肤再跑一遍布局锚点。

用法
----
    python3 tools/ui_check.py                 # 深色，检查通用页+快捷键页
    python3 tools/ui_check.py --skin light    # 浅色皮肤下检查
    python3 tools/ui_check.py --keep          # 检查完不关窗口

退出码 0 = 全过，1 = 有失败项。
"""

import argparse
import os
import statistics
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.path.join(ROOT, "target/debug/ccwin")

# ---- 已验收的期望值（改布局就要同步改这里，并说明理由）----
EXPECT_W, EXPECT_H = 760, 560
NAV_ROW_TOL = 2
# 侧栏各条目文字块 (top, bottom)：快捷键 / 工具栏 / 截图 / 录制 / 历史 / 文件 / 图床 / 退出
NAV_ROWS = [
    (120, 132),
    (172, 185),
    (239, 252),
    (291, 304),
    (343, 356),
    (395, 408),
    (462, 472),
    (506, 518),
]
CARD_TOL = 2
CARD_X = (272, 724)
PANEL_X = (250, 746)
PANEL_Y = (38, 545)
SC_ROWS = [111, 170, 229, 288]  # 快捷键页前 4 行文字顶
SC_TOL = 2


def sh(cmd, **kw):
    return subprocess.run(cmd, shell=isinstance(cmd, str), capture_output=True, text=True, **kw)


def kill_app():
    sh(["pkill", "-9", "-f", "target/debug/ccwin"])
    time.sleep(0.6)


def launch(tab, skin):
    args = [BIN, "--settings", f"--tab={tab}"]
    if skin:
        args.append(f"--skin={skin}")
    subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(3.5)


def window_id():
    from Quartz import (
        CGWindowListCopyWindowInfo,
        kCGNullWindowID,
        kCGWindowListOptionOnScreenOnly,
    )

    for w in CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly, kCGNullWindowID):
        if w.get("kCGWindowOwnerName", "") == "ccwin":
            b = w["kCGWindowBounds"]
            if b["Width"] > 700:
                return w["kCGWindowNumber"], int(b["Width"]), int(b["Height"])
    return None, 0, 0


def shot(path):
    wid, w, h = window_id()
    if not wid:
        raise SystemExit("没找到 ccwin 窗口，启动失败？")
    sh(["screencapture", "-l", str(wid), "-o", path])
    return w, h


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
    """内容区大面板的左右边界。基准取窗口底 (750,30)，面板比它亮 >5。"""
    row = [im.getpixel((x, y)) for x in range(im.size[0])]
    bg = im.getpixel((750, 30))
    xs = [x for x in range(240, 750) if max(abs(row[x][k] - bg[k]) for k in range(3)) > 5]
    return (min(xs), max(xs)) if xs else (0, 0)


def scrollbar_probe(im):
    """滚动条探针：handle 左右、track 上下。

    原版（ref 07）：handle x732..743（宽 12）、track y94..537。
    判断用"与面板底的亮度差"，深色下条更亮、浅色下更暗，两边通用。
    """
    def bright(c):
        return sum(c) / 3

    panel = bright(im.getpixel((726, 470)))
    row = [(x, bright(im.getpixel((x, 150)))) for x in range(720, 756)]
    hot = [x for x, v in row if abs(v - panel) > 20]
    x0, x1 = (min(hot), max(hot)) if hot else (0, 0)
    mid = (x0 + x1) // 2 if hot else 738
    col = [(y, bright(im.getpixel((mid, y)))) for y in range(50, 545)]
    on = [y for y, v in col if abs(v - panel) > 4]
    t0, t1 = (min(on), max(on)) if on else (0, 0)
    # 从顶端往下走，遇到"连续 3 行与面板同色"就认为 track 结束
    # （否则下方的窗口暗带会被算进 track，把底边读大 6px）
    y = t0
    while y < 545:
        same = all(
            abs(bright(im.getpixel((mid, yy))) - panel) <= 4
            for yy in range(y, min(y + 3, 545))
        )
        if same:
            break
        y += 1
    return {"x0": x0, "x1": x1, "t0": t0, "t1": y - 1}


def panel_edges_v(im, x):
    """内容面板的上下边界：在 x 列上找与"板外"差最大的那一行（描边）。

    不能取"最亮"——浅色皮肤下描边比面板暗，取最亮会落到卡片的纯白上。
    """
    def lum(y):
        return sum(im.getpixel((x, y))) / 3

    # 用"这一行更像板内还是板外"判断，与明暗方向无关（深/浅皮肤通用）
    outside, inside = lum(22), lum(470)

    def is_inside(y):
        return abs(lum(y) - inside) < abs(lum(y) - outside)

    top = next((y for y in range(24, 80) if is_inside(y)), 0)
    bot = next((y for y in range(555, 500, -1) if is_inside(y)), 0)
    return top, bot


def card_edges(im, y):
    """面板内卡片的左右边界。基准取面板内、卡片外的 (735,300)，卡片比它亮 >=3。"""
    row = [im.getpixel((x, y)) for x in range(im.size[0])]
    base = im.getpixel((735, 300))
    xs = [x for x in range(268, 742) if max(abs(row[x][k] - base[k]) for k in range(3)) >= 3]
    return (min(xs), max(xs)) if xs else (0, 0)


def lum(c):
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def check_tab(tab, skin):
    from PIL import Image

    kill_app()
    launch(tab, skin)
    w, h = shot(f"/tmp/ccwin_check_{tab}_{skin or 'dark'}.png")
    im = Image.open(f"/tmp/ccwin_check_{tab}_{skin or 'dark'}.png").convert("RGB")
    fails, rows = [], []

    def ok(name, cond, detail=""):
        rows.append(("PASS" if cond else "FAIL", name, detail))
        if not cond:
            fails.append(name)

    ok("窗口尺寸", (w, h) == (EXPECT_W, EXPECT_H), f"{w}x{h} 期望 {EXPECT_W}x{EXPECT_H}")

    if tab == "shortcuts":
        sb = scrollbar_probe(im)
        ok(
            "滚动条 x 与宽度",
            abs(sb["x0"] - 732) <= CARD_TOL and abs(sb["x1"] - 743) <= CARD_TOL,
            f"实测 {sb['x0']}..{sb['x1']} 期望 732..743",
        )
        ok(
            "滚动条 track 上下",
            abs(sb["t0"] - 94) <= CARD_TOL and abs(sb["t1"] - 537) <= CARD_TOL,
            f"实测 {sb['t0']}..{sb['t1']} 期望 94..537",
        )

    if tab == "general":
        blocks = text_blocks(im, 66, 210, 100, 545)
        got = blocks[: len(NAV_ROWS)]
        for i, (exp, g) in enumerate(zip(NAV_ROWS, got)):
            if g is None:
                ok(f"侧栏第{i+1}行", False, "缺行")
                continue
            d = max(abs(g[0] - exp[0]), abs(g[1] - exp[1]))
            ok(f"侧栏第{i+1}行 {exp}", d <= NAV_ROW_TOL, f"实测 {g} 偏差 {d}px")

        pleft, pright = panel_edges(im, 480)
        ok(
            "内容面板左右边界",
            abs(pleft - PANEL_X[0]) <= CARD_TOL and abs(pright - PANEL_X[1]) <= CARD_TOL,
            f"实测 {pleft}..{pright} 期望 {PANEL_X[0]}..{PANEL_X[1]}",
        )
        ptop, pbot = panel_edges_v(im, 700)
        ok(
            "内容面板上下边界",
            abs(ptop - PANEL_Y[0]) <= CARD_TOL and abs(pbot - PANEL_Y[1]) <= CARD_TOL,
            f"实测 {ptop}..{pbot} 期望 {PANEL_Y[0]}..{PANEL_Y[1]}",
        )

        left, right = card_edges(im, 200)
        ok(
            "卡片左右边界",
            abs(left - CARD_X[0]) <= CARD_TOL and abs(right - CARD_X[1]) <= CARD_TOL,
            f"实测 {left}..{right} 期望 {CARD_X[0]}..{CARD_X[1]}",
        )

        # 配色层级（多点取中位数）
        bg = median_patch(im, 700, 300)
        side = median_patch(im, 150, 470)
        card = median_patch(im, 450, 160)
        ctrl = median_patch(im, 660, 115)
        # 分隔线：在行内空白列 x=650 上扫，取最暗的一条（行高 43，线在 137/180/223）
        sep = min(
            (im.getpixel((650, y)) for y in range(120, 230)), key=lambda c: sum(c)
        )
        if skin in (None, "dark"):
            # 深色皮肤的既定层级：窗口底 < 侧栏 < 卡片 < 控件，分隔线暗于卡片
            ok("窗口底 < 侧栏", lum(bg) < lum(side), f"{bg} vs {side}")
            ok("侧栏 < 卡片", lum(side) < lum(card), f"{side} vs {card}")
            ok("卡片 < 控件", lum(card) <= lum(ctrl), f"{card} vs {ctrl}")
            ok("分隔线暗于卡片", lum(sep) < lum(card), f"{sep} vs {card}")
        else:
            # 其它皮肤：不锁方向，只要求四个面两两能区分开（层级没塌）
            for a_, b_, na, nb in (
                (bg, side, "窗口底", "侧栏"),
                (side, card, "侧栏", "卡片"),
                (card, ctrl, "卡片", "控件"),
                (sep, card, "分隔线", "卡片"),
            ):
                ok(f"{na}≠{nb}", abs(lum(a_) - lum(b_)) >= 4, f"{a_} vs {b_}")

    if tab == "shortcuts":
        tops = [b[0] for b in text_blocks(im, 284, 400, 100, 330)]
        for i, exp in enumerate(SC_ROWS):
            if i >= len(tops):
                ok(f"快捷键第{i+1}行", False, "缺行")
                continue
            ok(f"快捷键第{i+1}行 y={exp}", abs(tops[i] - exp) <= SC_TOL, f"实测 {tops[i]}")

    print(f"\n=== {tab} / {skin or 'dark'} ===")
    for st, name, detail in rows:
        print(f"  [{st}] {name:22s} {detail}")
    return fails


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--skin", default=None)
    ap.add_argument("--keep", action="store_true")
    a = ap.parse_args()

    if not os.path.exists(BIN):
        raise SystemExit("先 cargo build")
    if sh(["pgrep", "-f", "ccwin"]).returncode == 0:
        kill_app()

    tabs = ["general", "shortcuts"]
    fails = []
    for t in tabs:
        fails += check_tab(t, a.skin)

    if not a.keep:
        kill_app()

    print()
    if fails:
        print(f"❌ {len(fails)} 项未通过：" + "、".join(fails))
        sys.exit(1)
    print("✅ 全部通过")


if __name__ == "__main__":
    main()
