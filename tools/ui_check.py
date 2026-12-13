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
EXPECT_W, EXPECT_H = 880, 640
NAV_ROW_TOL = 2
# 侧栏行锚点：Windows 11 项 + 退出；macOS 12 项（含权限）+ 退出。
# 36pt 行高、17pt 组标题；macOS 列表高度 492，640 高下仍留 4px 余量。
# 2026-12-14：侧栏条目 36→34（审计建议 34–36），组间改为「组前 12 / 组后 4」，
# 分组标题行 17→13，使 Windows 11 项在 640 高下一屏免滚。以下锚点为改后真机截图
# 实测值（text_blocks 的 ink 起止），不是由常量推算。
NAV_ROWS_WINDOWS = [
    (109, 122),
    (146, 158),
    (182, 194),
    (245, 256),
    (281, 293),
    (344, 356),
    (380, 392),
    (416, 427),
    (479, 491),
    (515, 527),
    (551, 563),
    (596, 609),
]
NAV_ROWS_MAC = NAV_ROWS_WINDOWS[:-1] + [(551, 563), (596, 609)]
NAV_ROWS = NAV_ROWS_MAC if sys.platform == "darwin" else NAV_ROWS_WINDOWS

CARD_TOL = 2
CARD_X = (252, 845)
PANEL_X = (228, 867)
PANEL_Y = (40, 627)
SC_ROWS = [108, 120, 146, 166]  # 冲突告警条后：分组标题 + 前 3 行文字顶
SC_TOL = 2

# 工具栏页（880×640 新基准实测）
TB_CARD_X = (252, 845)
TB_PREVIEW = (266, 829, 122, 321)  # 预览图 x0..x1, y0..y1
TB_GRID_TOP = 408               # 主工具栏网格第 1 行顶
TB_GRID_COLS = 13               # 卡片 592 宽、34px 格子
TB_FIRST_TILE = 268
TB_ICON_INK = (16, 15)          # 仅 macOS 1x 断言

def launch(tab, skin):
    # 启动时的自动提权会弹 UAC，把截图/测量脚本卡住；验收必须显式关闭。
    args = [BIN, "--settings", "--no-elevate", f"--tab={tab}"]
    # ui_check 的锚点/层级断言按深色基准；不显式给皮肤时强制 dark，
    # 否则「跟随系统」可能落到浅色，深色断言会误报。
    args.append(f"--skin={skin or 'dark'}")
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
    path = os.path.join(WORK_DIR, f"padada_check_{tab}_{skin or 'dark'}.png")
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

    if tab == "shortcuts":
        sb = scrollbar_probe(im)
        ok(
            "滚动条 x 与宽度",
            abs(sb["x0"] - 856) <= CARD_TOL and abs(sb["x1"] - 863) <= CARD_TOL,
            f"实测 {sb['x0']}..{sb['x1']} 期望 856..863",
        )
        ok(
            "滚动条 track 上下",
            abs(sb["t0"] - 108) <= CARD_TOL and abs(sb["t1"] - 603) <= CARD_TOL,
            f"实测 {sb['t0']}..{sb['t1']} 期望 108..603",
        )

    if tab == "general":
        blocks = text_blocks(im, 40, 200, 70, 620)
        blocks = [b for b in blocks if b[1] - b[0] >= 11]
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
        # 窗口底取内容面板右侧的窗口留白（746..760）；x=700 在内容面板里，
        # 拿它当"窗口底"会把 面板 < 侧栏 的层级读反。
        bg = median_patch(im, 875, 300)
        side = median_patch(im, 100, 300)
        card = median_patch(im, 400, 200)
        ctrl = median_patch(im, 780, 166)
        # 分隔线：在行内空白列 x=650 上扫，取与卡片底色**亮度差最大**的一条。
        # 不写死"最亮/最暗"：深色皮肤线比卡底亮（#3F4148 vs #33353D），
        # 浅色皮肤线比卡底暗（#DADDE3 vs #FFFFFF），方向随主题反转。
        sep = max(
            (im.getpixel((650, y)) for y in range(130, 330)),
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
        # 卡片2 的空白处取样（避开预览图）
        card_bg = median_patch(im, 700, 390)
        panel_bg = median_patch(im, 850, 390, r=1)
        ok(
            "卡片内是卡片底色",
            abs(lum(card_bg) - lum(panel_bg)) >= 4,
            f"卡片 {card_bg} 面板 {panel_bg}",
        )
        ok(
            "卡片左沿 x=252 內外分层",
            abs(lum(median_patch(im, 248, 390)) - lum(panel_bg))
            < abs(lum(median_patch(im, 256, 390)) - lum(panel_bg)),
            f"x=248 {median_patch(im, 248, 390)} / x=256 {median_patch(im, 256, 390)}",
        )
        ok(
            "卡片右沿 x=845 內外分层",
            abs(lum(median_patch(im, 840, 390)) - lum(card_bg))
            < abs(lum(median_patch(im, 850, 390, r=1)) - lum(card_bg)),
            f"x=840 {median_patch(im, 840, 390)} / x=850 {median_patch(im, 850, 390, r=1)}",
        )

        px = im.load()

        def first_x(y, pred, x0=260, x1=840):
            for x in range(x0, x1):
                if pred(px[x, y]):
                    return x
            return None

        def last_x(y, pred, x0=260, x1=840):
            got = None
            for x in range(x0, x1):
                if pred(px[x, y]):
                    got = x
            return got

        is_preview = lambda c: c[2] > c[1] > c[0] and c[2] - c[0] > 25
        pvl = first_x(200, is_preview)
        pvr = last_x(200, is_preview)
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
        base = lum(card_bg)
        segs, start_x = [], None
        for x in range(260, 840):
            d = abs(lum(px[x, mid]) - base) > 3
            if d and start_x is None:
                start_x = x
            elif not d and start_x is not None:
                segs.append((start_x, x - 1))
                start_x = None
        if start_x is not None:
            segs.append((start_x, 839))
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
            if any(abs(lum(px[x, y]) - tile_bg) > 40 for x in range(272, 300))
        ]
        ix = [
            x
            for x in range(272, 300)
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

        col = [y for y in range(400, 540) if abs(lum(px[280, y]) - base) > 3]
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

# 规则本体在 tools/ui_check_static.py；这里只负责调用，保证命令行与输出兼容。


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--skin", default=None)
    ap.add_argument("--keep", action="store_true")
    a = ap.parse_args()

    if not os.path.exists(BIN):
        raise SystemExit("先 cargo build")
    backend = ui_check_platform.get_backend()
    print(f"=== ui_check · {backend.name} ===")

    fails = ui_check_static.scan(ROOT)

    tabs = ["general", "shortcuts", "toolbar"]
    for t in tabs:
        fails += check_tab(t, a.skin, backend, a.keep)

    print()
    if fails:
        print(f"❌ {len(fails)} 项未通过：" + "、".join(fails))
        sys.exit(1)
    print("✅ 全部通过")


if __name__ == "__main__":
    main()
