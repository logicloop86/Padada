#!/usr/bin/env python3
"""ui_check 的静态规则扫描：任何平台都能跑。

起因（2026-12-05）：设置界面每个页面都卡，`--bench` 量出来 cpu p50=21.6ms/帧、
fps 37；把权限查询换成常量后 cpu 0.10ms、fps 82——21.5ms 全是主线程每帧
同步 XPC 到 tccd 问三项授权状态。绘制代码一点都不慢（0.1ms）。

这种错误截图看不出来，只能靠扫描源码。这里只做静态检查，不启动应用、
不依赖 Quartz / PowerShell，所以 macOS / Windows / Linux 都能跑。

用法
----
    python3 tools/ui_check_static.py              # 在仓库根目录跑
    python3 tools/ui_check_static.py --root .     # 显式指定仓库根

退出码 0 = 全过，1 = 有失败项。
"""

import argparse
import glob
import os
import re
import sys

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")

STATIC_SCAN_DIRS = ["crates/padada-app/src", "crates/padada-ui/src"]

# std::thread::sleep 的判定分两层：
# 1. 命中函数体里有 `thread::spawn` / `thread::Builder` 的，认为是后台线程，放行；
# 2. 否则查下面的允许列表（按「文件后缀 + 函数名」，调用点用 spawn 起线程、
#    sleep 在子函数里，或事件循环启动前的一次性重试）。
# 新增允许项必须同时确认调用链不在 UI 帧上，并写清理由。
ALLOWED_SLEEP_FUNCS = [
    (
        "pin.rs",
        "pin_title_when_ready",
        "pin.rs:109/119 用 std::thread::spawn 调用；后台等 deferred viewport 建窗，不在 UI 帧上",
    ),
    (
        "main.rs",
        "main",
        "main.rs:215 单实例获取失败时的重试；此时事件循环还没起，不跑 egui",
    ),
]

SPAWN_HINTS = ("thread::spawn", "thread::Builder", "Builder::new()")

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
]


def _indent(line):
    return len(line) - len(line.lstrip(" \t"))


def _enclosing_fn(lines, idx):
    """找 idx 所在行的最近外层函数名（按缩进判断）。"""
    hit_indent = _indent(lines[idx])
    for j in range(idx - 1, -1, -1):
        m = re.match(
            r"^(\s*)(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+([A-Za-z0-9_]+)",
            lines[j],
        )
        if m and len(m.group(1)) < hit_indent:
            return m.group(2), j
    return None, None


def _body_text(lines, fn_idx):
    """缩进法取函数体（这个仓库统一 4 空格缩进，够用）。"""
    fn_indent = _indent(lines[fn_idx])
    body = []
    for line in lines[fn_idx + 1 :]:
        if line.strip() and _indent(line) <= fn_indent:
            break
        body.append(line)
    return "".join(body)


def _sleep_is_background(lines, idx, relpath):
    """返回 (是否放行, 说明)。"""
    fn, fn_idx = _enclosing_fn(lines, idx)
    if fn is None:
        return False, "找不到外层函数"
    body = _body_text(lines, fn_idx)
    if any(hint in body for hint in SPAWN_HINTS):
        return True, f"{fn} 内有线程创建"
    for suffix, allowed_fn, why in ALLOWED_SLEEP_FUNCS:
        if fn == allowed_fn and relpath.replace("\\", "/").endswith(suffix):
            return True, why
    return False, f"{fn} 不在后台函数允许列表里"


def _iter_rust_files(root):
    for d in STATIC_SCAN_DIRS:
        for f in glob.glob(os.path.join(root, d, "**", "*.rs"), recursive=True):
            yield f


def scan(root):
    """扫描源码里「帧内系统调用」类问题。返回失败项名字列表（同时打印结果）。"""
    fails = []
    print("\n=== 静态规则 / 帧内禁止系统调用 ===")

    for pat, ok_files, why in STATIC_FORBIDDEN:
        rx = re.compile(pat)
        hits = []
        for f in _iter_rust_files(root):
            if any(x in f for x in ok_files):
                continue
            try:
                for i, line in enumerate(open(f, encoding="utf-8"), 1):
                    # 注释里点名这些 API 解释"为什么不能这么写"是正当的。
                    code = line.split("//", 1)[0]
                    if rx.search(code):
                        hits.append(f"{os.path.relpath(f, root)}:{i}")
            except OSError:
                pass
        name = why.split("（")[0][:20]
        if hits:
            fails.append(name)
            print(f"  [FAIL] {name:22s} {'、'.join(hits[:4])}  ← {why}")
        else:
            print(f"  [PASS] {name:22s} 0 处")

    # ---- std::thread::sleep：区分 UI 帧与后台线程 ----
    rx = re.compile(r"\bstd::thread::sleep\b")
    bad, allowed = [], []
    for f in _iter_rust_files(root):
        try:
            lines = open(f, encoding="utf-8").readlines()
        except OSError:
            continue
        for i, line in enumerate(lines):
            code = line.split("//", 1)[0]
            if not rx.search(code):
                continue
            rel = os.path.relpath(f, root)
            where = f"{rel}:{i + 1}"
            ok, why = _sleep_is_background(lines, i, rel)
            if ok:
                allowed.append((where, why))
            else:
                bad.append((where, why))
    name = "UI 帧内 sleep"
    if bad:
        fails.append(name)
        for where, why in bad[:4]:
            print(f"  [FAIL] {name:22s} {where}  ← {why}")
    else:
        extra = ""
        if allowed:
            extra = "（放行后台：" + "、".join(w for w, _ in allowed) + "）"
        print(f"  [PASS] {name:22s} 0 处{extra}")
    return fails


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--root",
        default=os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
        help="仓库根目录（默认是脚本上一级）",
    )
    a = ap.parse_args()
    fails = scan(os.path.abspath(a.root))
    if fails:
        print(f"❌ {len(fails)} 项未通过：" + "、".join(fails))
        sys.exit(1)
    print("✅ 静态规则全部通过")


if __name__ == "__main__":
    main()
