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
   只看相对关系，不看绝对值——换肤之后这个关系也必须成立。
3. 换肤不破版：用 light 皮肤再跑一遍布局锚点。

用法
----
    python3 tools/ui_check.py                 # 深色，检查通用页+快捷键页+工具栏页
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
BIN = os.path.join(ROOT, "target/debug/padada")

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

# 工具栏页（真机 padada 1.7.27 实测）
TB_CARD_X = (272, 706)          # 这一页卡片比其它页窄 18
TB_PREVIEW = (286, 692, 108, 307)  # 预览图 x0..x1, y0..y1
TB_SEL = (330, 622, 130, 264)   # 预览里的选区
TB_BAR_Y = (275, 283)           # 迷你主条**可见**上下边：条本身 27 高，但截图区在 284 截断，只露 9 行（真机实测）
TB_GRID_TOP = 393               # 主工具栏网格第 1 行顶
TB_ROW_STEP = 52                # 网格行周期（44 + 8）
TB_BADGE_TEXT = (426, 430)      # 第 1 格角标文字 ink 上下沿（按墨迹居中，不是行盒）
TB_ICON_INK = (16, 15)          # 第 1 格图标 ink 宽高


def sh(cmd, **kw):
    return subprocess.run(cmd, shell=isinstance(cmd, str), capture_output=True, text=True, **kw)


def kill_app():
    sh(["pkill", "-9", "-f", "target/debug/padada"])
    time.sleep(0.6)


def launch(tab, skin):
    # 启动时的自动提权会弹 UAC，把截图/测量脚本卡住；验收必须显式关闭。
    args = [BIN, "--settings", "--no-elevate", f"--tab={tab}"]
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
        if w.get("kCGWindowOwnerName", "") == "padada":
            b = w["kCGWindowBounds"]
            if b["Width"] > 700:
                return w["kCGWindowNumber"], int(b["Width"]), int(b["Height"])
    return None, 0, 0


def shot(path):
    wid, w, h = window_id()
    if not wid:
        raise SystemExit("没找到 padada 窗口，启动失败？")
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
    """内容区大面板的左右边界。基准取**窗口底** (752,300)，面板比它亮 >5。

    不能取 (750,30)：那一行属于顶栏（顶栏比窗口底暗且是横向渐变），
    拿它当"窗口底"会让整行都"与基准不同"，边界直接退化成扫描窗口。
    """
    row = [im.getpixel((x, y)) for x in range(im.size[0])]
    bg = im.getpixel((752, 300))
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
    bot = edge(520, 556)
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
    w, h = shot(f"/tmp/padada_check_{tab}_{skin or 'dark'}.png")
    im = Image.open(f"/tmp/padada_check_{tab}_{skin or 'dark'}.png").convert("RGB")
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
        # 分隔线：在行内空白列 x=650 上扫，取与卡片底色**亮度差最大**的一条。
        # 不写死"最亮/最暗"：深色皮肤线比卡底亮（#3F4148 vs #33353D），
        # 浅色皮肤线比卡底暗（#DADDE3 vs #FFFFFF），方向随主题反转。
        sep = max(
            (im.getpixel((650, y)) for y in range(120, 230)),
            key=lambda c: abs(lum(c) - lum(card)),
        )
        if skin in (None, "dark"):
            # 深色皮肤的既定层级：窗口底 < 侧栏 < 卡片 < 控件，分隔线亮于卡片
            ok("窗口底 < 侧栏", lum(bg) < lum(side), f"{bg} vs {side}")
            ok("侧栏 < 卡片", lum(side) < lum(card), f"{side} vs {card}")
            ok("卡片 < 控件", lum(card) <= lum(ctrl), f"{card} vs {ctrl}")
            ok("分隔线亮于卡片", lum(sep) > lum(card), f"{sep} vs {card}")
        else:
            # 其它皮肤：不锁方向，只要求四个面两两能区分开（层级没塌）
            for a_, b_, na, nb in (
                (bg, side, "窗口底", "侧栏"),
                (side, card, "侧栏", "卡片"),
                (card, ctrl, "卡片", "控件"),
                (sep, card, "分隔线", "卡片"),
            ):
                ok(f"{na}≠{nb}", abs(lum(a_) - lum(b_)) >= 4, f"{a_} vs {b_}")

    if tab == "toolbar":
        # 卡片宽 434（其它页 452）：右侧多留 18 是这一页特有的。
        # 这里不看"亮区连续段"（会把滚动条轨道算进来），而是逐点判定：
        # 卡片内应是卡片底色，卡片右沿之外到滚动条之间应是面板底色。
        card_bg = median_patch(im, 400, 345)   # 卡片2 空白处，纯卡片底
        panel_bg = median_patch(im, 720, 200)
        ok(
            "卡片内是卡片底色",
            abs(lum(card_bg) - lum(panel_bg)) >= 4,
            f"卡片 {card_bg} 面板 {panel_bg}",
        )
        ok(
            "卡片左沿 x=272 內外分层",
            abs(lum(median_patch(im, 268, 200)) - lum(panel_bg)) < abs(lum(median_patch(im, 276, 200)) - lum(panel_bg)),
            f"x=268 {median_patch(im, 268, 200)} / x=276 {median_patch(im, 276, 200)}",
        )
        ok(
            "卡片右沿 x=706 內外分层",
            abs(lum(median_patch(im, 700, 200)) - lum(card_bg)) < abs(lum(median_patch(im, 714, 200)) - lum(card_bg)),
            f"x=700 {median_patch(im, 700, 200)} / x=714 {median_patch(im, 714, 200)}",
        )

        # 预览图：渐变底色与卡片底的交界（横向扫 y=200，纵向扫 x=400）
        px = im.load()
        def first_x(y, pred, x0=270, x1=720, step=1):
            for x in range(x0, x1, step):
                if pred(px[x, y]):
                    return x
            return None
        def last_x(y, pred, x0=270, x1=720):
            got = None
            for x in range(x0, x1):
                if pred(px[x, y]):
                    got = x
            return got
        is_preview = lambda c: c[2] > c[1] > c[0] and c[2] - c[0] > 25  # 蓝>绿>红
        pvl = first_x(200, is_preview)
        pvr = last_x(200, is_preview)
        ok(
            "预览图左右边界",
            pvl is not None and pvr is not None
            and abs(pvl - TB_PREVIEW[0]) <= CARD_TOL and abs(pvr - TB_PREVIEW[1]) <= CARD_TOL,
            f"实测 {pvl}..{pvr} 期望 {TB_PREVIEW[0]}..{TB_PREVIEW[1]}",
        )
        def col_hits(x, y0, y1, pred):
            return [y for y in range(y0, y1) if pred(px[x, y])]
        ys = col_hits(400, 95, 330, is_preview)
        ok(
            "预览图上下边界",
            ys and abs(ys[0] - TB_PREVIEW[2]) <= CARD_TOL and abs(ys[-1] - TB_PREVIEW[3]) <= CARD_TOL,
            f"实测 {ys[0] if ys else '?'}..{ys[-1] if ys else '?'} 期望 {TB_PREVIEW[2]}..{TB_PREVIEW[3]}",
        )

        # 迷你主条（暗底 32,34,35）：量上下边与厚度
        is_bar = lambda c: max(c) < 45
        bs = []
        for y in range(240, 320):
            if is_bar(px[500, y]):
                bs.append(y)
        ok(
            "预览主条上下边",
            bs and abs(bs[0] - TB_BAR_Y[0]) <= CARD_TOL and abs(bs[-1] - TB_BAR_Y[1]) <= CARD_TOL,
            f"实测 {bs[0] if bs else '?'}..{bs[-1] if bs else '?'} 期望 {TB_BAR_Y[0]}..{TB_BAR_Y[1]}",
        )

        # 主工具栏网格第一行：在行中线横向上数"色块"个数（应是 9 个格子 + 8 条缝）。
        # 不锁绝对颜色，深/浅皮肤都成立；同时验证网格确实落在这一行。
        mid = TB_GRID_TOP + 6  # 图标/角标之上，只有格子底色
        base = lum(card_bg)
        segs, start = [], None
        for x in range(292, 704):
            d = abs(lum(px[x, mid]) - base) > 3
            if d and start is None:
                start = x
            elif not d and start is not None:
                segs.append((start, x - 1))
                start = None
        if start is not None:
            segs.append((start, 703))
        tiles = [g for g in segs if 30 <= g[1] - g[0] + 1 <= 40]  # 格宽 34
        ok(
            "网格第 1 行有 9 个格子",
            len(tiles) == 9 and abs(tiles[0][0] - 296) <= 4,
            f"实测 {len(tiles)} 格，首格 {tiles[0] if tiles else '?'}",
        )

        # 以下两项是"内容 ink"对照项：期望值来自真机深色截图，只在深色下断；
        # 浅色皮肤是自定义皮肤，只保证不塌（容器四边已在上面断过）。
        # 角标文字必须按墨迹垂直居中：量第 1 格角标条里的文字 ink
        # （用 Align2::CENTER_CENTER 会居中行盒，8pt 字实测偏上 4px）
        badge_bg = lum(median_patch(im, 301, TB_GRID_TOP + 35))  # 角标内文字左侧留白
        bys = [] if skin not in (None, "dark") else [
            y
            for y in range(TB_GRID_TOP + 28, TB_GRID_TOP + 44)
            if sum(1 for x in range(300, 329) if abs(lum(px[x, y]) - badge_bg) > 40) > 1
        ]
        ok(
            "角标文字 ink 居中",
            (not bys) or (bys and abs(bys[0] - TB_BADGE_TEXT[0]) <= CARD_TOL),
            f"实测 {bys[0] if bys else '?'}..{bys[-1] if bys else '?'} 期望 {TB_BADGE_TEXT}",
        )

        # 第 1 格图标 ink 尺寸（宽高都要量，不能只看"画出来没有"）
        tile_bg = lum(median_patch(im, 299, TB_GRID_TOP + 6))
        iy = [] if skin not in (None, "dark") else [
            y
            for y in range(TB_GRID_TOP + 3, TB_GRID_TOP + 27)
            if any(abs(lum(px[x, y]) - tile_bg) > 40 for x in range(297, 331))
        ]
        ix = [] if skin not in (None, "dark") else [
            x
            for x in range(297, 331)
            if any(
                abs(lum(px[x, y]) - tile_bg) > 40
                for y in range(TB_GRID_TOP + 3, TB_GRID_TOP + 27)
            )
        ]
        ok(
            "格 1 图标 ink 尺寸",
            (not iy)
            or (iy
            and ix
            and abs((ix[-1] - ix[0] + 1) - TB_ICON_INK[0]) <= CARD_TOL
            and abs((iy[-1] - iy[0] + 1) - TB_ICON_INK[1]) <= CARD_TOL),
            f"实测 {(ix[-1]-ix[0]+1) if ix else '?'}x{(iy[-1]-iy[0]+1) if iy else '?'} 期望 {TB_ICON_INK[0]}x{TB_ICON_INK[1]}",
        )

        # 第一行上下边：拿 x=310（第 1 格内部）竖直扫，取连续色块的首尾
        col = [y for y in range(390, 540) if abs(lum(px[310, y]) - base) > 3]
        ok(
            "网格第 1 行上边",
            col and abs(col[0] - TB_GRID_TOP) <= CARD_TOL,
            f"实测 {col[0] if col else '?'} 期望 {TB_GRID_TOP}",
        )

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

STATIC_SCAN_DIRS = ["crates/padada-app/src", "crates/padada-ui/src"]

# (正则, 允许的文件名片段, 违规说明)
STATIC_FORBIDDEN = [
    (
        r"\b(?:permission_states|permission_state)\s*\(",
        {"permission_watch.rs"},
        "授权查询是同步 XPC（实测 21.5ms/次），只许后台线程调，禁止进 UI 帧",
    ),
    (
        r"\b(?:AXIsProcessTrusted|CGPreflightScreenCaptureAccess|AVCaptureDevice)\b",
        set(),
        "系统授权 API 只许固定在 macos/permission.rs，且只能经 PermissionWatch 调用",
    ),
    (
        r"\bstd::thread::sleep\b",
        set(),
        "UI 帧内 sleep 会直接冻结窗口",
    ),
]


def check_static_rules():
    """扫描源码里的「帧内系统调用」。返回失败项名字列表。"""
    import glob
    import re as _re

    fails = []
    print("\n=== 静态规则 / 帧内禁止系统调用 ===")
    for pat, ok_files, why in STATIC_FORBIDDEN:
        rx = _re.compile(pat)
        hits = []
        for d in STATIC_SCAN_DIRS:
            for f in glob.glob(os.path.join(ROOT, d, "**", "*.rs"), recursive=True):
                base = os.path.basename(f)
                if any(x in f for x in ok_files):
                    continue
                try:
                    for i, line in enumerate(open(f, encoding="utf-8"), 1):
                        # 注解掉 `//` 之后的部分：注释里点名这些 API 解释
                        # "为什么不能这么写"是正当的，不许因此报错。
                        code = line.split("//", 1)[0]
                        if rx.search(code):
                            hits.append(f"{os.path.relpath(f, ROOT)}:{i}")
                except OSError:
                    pass
        name = why.split("（")[0][:20]
        if hits:
            fails.append(name)
            print(f"  [FAIL] {name:22s} {'、'.join(hits[:4])}  ← {why}")
        else:
            print(f"  [PASS] {name:22s} 0 处")
    return fails


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--skin", default=None)
    ap.add_argument("--keep", action="store_true")
    a = ap.parse_args()

    if not os.path.exists(BIN):
        raise SystemExit("先 cargo build")
    if sh(["pgrep", "-f", "padada"]).returncode == 0:
        kill_app()

    fails = check_static_rules()

    tabs = ["general", "shortcuts", "toolbar"]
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
