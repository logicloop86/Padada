#!/usr/bin/env python3
"""ui_check 的平台后端：找窗口 / 截图 / 结束进程。

- macOS：Quartz 找窗口、`screencapture -l` 截图、`pkill` 结束进程（保持旧实现）。
- Windows：user32 `EnumWindows` + `GetWindowRect` 找窗口、Pillow `ImageGrab` 截屏、
  `taskkill` 结束进程。

对外暴露 `prepare(bin_path)` / `find_window()` / `shot(path)` / `kill(pid)`。
窗口坐标与尺寸一律是**逻辑点**：Windows 后端会显式声明 per-monitor DPI aware，
`GetWindowRect` 与 Pillow `ImageGrab` 都按物理像素工作，截图后再用
`GetDpiForWindow()` 按面积平均折回 760×560 逻辑点，锚点坐标才能直接复用。
"""

import os
import signal
import subprocess
import sys
import time


def bin_path(root):
    name = "padada.exe" if sys.platform == "win32" else "padada"
    return os.path.join(root, "target", "debug", name)


class MacBackend:
    name = "macOS"

    def _window_id(self):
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

    def find_window(self):
        return self._window_id()

    def shot(self, path):
        wid, w, h = self._window_id()
        if not wid:
            raise SystemExit("没找到 padada 窗口，启动失败？")
        subprocess.run(
            ["screencapture", "-l", str(wid), "-o", path],
            capture_output=True,
            text=True,
        )
        return w, h

    def prepare(self, bin_path):
        """结束上一轮遗留的 debug 实例（精确到 target/debug/padada）。"""
        subprocess.run(
            ["pkill", "-9", "-f", "target/debug/padada"],
            capture_output=True,
            text=True,
        )
        time.sleep(0.6)

    def kill(self, pid=None):
        if pid is None:
            return
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        except OSError as e:
            raise SystemExit(f"无法结束 padada PID {pid}：{e}")
        time.sleep(0.4)


class WindowsBackend:
    name = "Windows"

    def __init__(self):
        import ctypes
        import ctypes.wintypes as wt

        self.ctypes = ctypes
        self.wt = wt
        self.user32 = ctypes.windll.user32
        # 统一坐标空间：Pillow 的 ImageGrab 在 Windows 上会按物理像素截屏，
        # 所以进程也声明成 per-monitor DPI aware，GetWindowRect 和截屏都用物理像素；
        # 对外再按 GetDpiForWindow 折回逻辑点（锚点是 760×560 逻辑点）。
        ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
        # SetProcessDpiAwarenessContext 失败时不能静默按 aware 计算：先确认线程的
        # 实际 awareness（0 = unaware，1 = system，2 = per-monitor）。
        self.user32.GetThreadDpiAwarenessContext.restype = ctypes.c_void_p
        self.user32.GetAwarenessFromDpiAwarenessContext.argtypes = [ctypes.c_void_p]
        self.user32.GetAwarenessFromDpiAwarenessContext.restype = ctypes.c_int
        ctx = self.user32.GetThreadDpiAwarenessContext()
        awareness = self.user32.GetAwarenessFromDpiAwarenessContext(ctypes.c_void_p(ctx))
        if awareness == 0:
            raise SystemExit(
                "当前 Python 进程是 DPI-unaware，Windows 下窗口坐标与截图会对不上；"
                "请用系统 python 直接运行 tools/ui_check.py。"
            )
        self.user32.GetWindowRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
        self.user32.GetWindowRect.restype = wt.BOOL
        self.user32.GetDpiForWindow.argtypes = [wt.HWND]
        self.user32.GetDpiForWindow.restype = wt.UINT
        self.user32.SetWindowPos.argtypes = [
            wt.HWND,
            wt.HWND,
            ctypes.c_int,
            ctypes.c_int,
            ctypes.c_int,
            ctypes.c_int,
            wt.UINT,
        ]
        self.user32.SetWindowPos.restype = wt.BOOL

    def _find(self):
        ctypes, wt, u = self.ctypes, self.wt, self.user32
        found = []

        @ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
        def cb(hwnd, lparam):
            if not u.IsWindowVisible(hwnd):
                return True
            n = u.GetWindowTextLengthW(hwnd)
            title = ctypes.create_unicode_buffer(n + 1)
            u.GetWindowTextW(hwnd, title, n + 1)
            if title.value != "padada":
                return True
            cls = ctypes.create_unicode_buffer(128)
            u.GetClassNameW(hwnd, cls, 128)
            if cls.value != "Window Class":
                return True
            r = wt.RECT()
            u.GetWindowRect(hwnd, ctypes.byref(r))
            if r.right - r.left > 700:
                found.append((hwnd, r))
                return False
            return True

        u.EnumWindows(cb, 0)
        return found[0] if found else None

    def _scale(self, hwnd):
        dpi = self.user32.GetDpiForWindow(hwnd) or 96
        return dpi / 96.0

    def find_window(self):
        info = self._find()
        if not info:
            return None, 0, 0
        hwnd, r = info
        s = self._scale(hwnd)
        return hwnd, round((r.right - r.left) / s), round((r.bottom - r.top) / s)

    def shot(self, path):
        from PIL import Image, ImageGrab

        info = self._find()
        if not info:
            raise SystemExit("没找到 padada 窗口，启动失败？")
        hwnd, r = info
        # 先临时置顶再拉前台：别的窗口（终端/IDE）压在上面时，ImageGrab 截到的是
        # 别人的界面而不是设置窗。置顶后截图，再恢复成普通层级。
        ctypes, wt = self.ctypes, self.wt
        SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW = 0x0001, 0x0002, 0x0040
        self.user32.ShowWindow(hwnd, 5)  # SW_SHOW
        self.user32.SetWindowPos(
            hwnd,
            wt.HWND(-1),  # HWND_TOPMOST
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        )
        im = None
        try:
            self.user32.SetForegroundWindow(hwnd)
            time.sleep(0.45)
            im = ImageGrab.grab(bbox=(r.left, r.top, r.right, r.bottom))
        finally:
            # 截图/保存抛异常时也要把窗口恢复成普通层级，不能留在置顶层。
            self.user32.SetWindowPos(
                hwnd,
                wt.HWND(-2),  # HWND_NOTOPMOST
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE,
            )
        # 截到的是物理像素；折回逻辑点，锚点坐标才能直接复用。
        s = self._scale(hwnd)
        target = (round((r.right - r.left) / s), round((r.bottom - r.top) / s))
        if im.size != target:
            # 面积平均降采样：保持细笔画/角标的 ink，用 LANCZOS 会把 1px 描边压淡。
            im = im.resize(target, Image.BOX)
        im.save(path)
        return target

    def _padada_procs(self):
        """返回 [(pid, exe_path)]；exe_path 可能为空（提权/受限读不到）。"""
        # ThreadCount > 0：排除已经终止、只是内核对象还被句柄引用的僵尸记录
        # （CIM 仍会把它列出来，路径读不到，会被误判成提权实例）。
        ps = (
            'Get-CimInstance Win32_Process -Filter "Name=\'padada.exe\'" | '
            'Where-Object { $_.ThreadCount -gt 0 } | '
            'ForEach-Object { "{0}`t{1}" -f $_.ProcessId, $_.ExecutablePath }'
        )
        out = subprocess.run(
            ["powershell", "-NoProfile", "-Command", ps],
            capture_output=True,
            text=True,
        )
        procs = []
        for line in out.stdout.splitlines():
            parts = line.strip().split("\t")
            if parts and parts[0].isdigit():
                procs.append((int(parts[0]), parts[1] if len(parts) > 1 else ""))
        return procs

    def _taskkill_pid(self, pid):
        r = subprocess.run(
            ["taskkill", "/F", "/PID", str(pid)],
            capture_output=True,
            text=True,
        )
        if r.returncode != 0:
            msg = (r.stderr or r.stdout).strip()
            raise SystemExit(
                f"无法结束 padada.exe PID {pid}（{msg}）。\n"
                "请先手动退出托盘里的 padada，或用管理员终端运行 ui_check。"
            )
        time.sleep(0.4)

    def prepare(self, bin_path):
        """只清理 target/debug 下的实例；发现 release/提权实例时直接报错退出。

        不能用 taskkill /IM：那会把用户正在跑的 release/托盘实例一起杀掉；
        而如果留着它，单实例互斥体会挡住 --no-elevate 起的 debug 实例，
        截图就会截到另一份构建。
        """
        target = os.path.normcase(os.path.abspath(bin_path))
        for pid, path in self._padada_procs():
            if path and os.path.normcase(os.path.abspath(path)) == target:
                self._taskkill_pid(pid)
            else:
                shown = path or "路径不可读（可能是提权实例）"
                raise SystemExit(
                    f"检测到另一个 padada 实例（PID {pid}，{shown}）。\n"
                    "ui_check 只操作 target/debug/padada.exe 的实例；请先退出托盘里的 "
                    "padada，或用管理员终端运行。"
                )

    def kill(self, pid=None):
        if pid is None:
            return
        self._taskkill_pid(pid)


def get_backend():
    if sys.platform == "darwin":
        return MacBackend()
    if sys.platform == "win32":
        return WindowsBackend()
    raise SystemExit("ui_check 目前只支持 macOS / Windows（静态规则见 ui_check_static.py）")
