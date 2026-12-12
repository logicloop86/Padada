#!/usr/bin/env python3
"""ui_check 的平台后端：找窗口 / 截图 / 结束进程。

- macOS：Quartz 找窗口、`screencapture -l` 截图、`pkill` 结束进程（保持旧实现）。
- Windows：user32 `EnumWindows` + `GetWindowRect` 找窗口、Pillow `ImageGrab` 截屏、
  `taskkill` 结束进程。

对外只暴露 `find_window()` / `shot(path)` / `kill()` / `is_running()`。
窗口坐标与尺寸一律是**逻辑点**：Python 在 Windows 上默认是 DPI-unaware，
`GetWindowRect` 与 `ImageGrab` 都返回虚拟化后的 760×560，正好和锚点坐标同一套。
"""

import os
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

    def kill(self):
        subprocess.run(
            ["pkill", "-9", "-f", "target/debug/padada"],
            capture_output=True,
            text=True,
        )
        time.sleep(0.6)

    def is_running(self):
        return subprocess.run(
            ["pgrep", "-f", "padada"], capture_output=True, text=True
        ).returncode == 0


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
        self.user32.SetForegroundWindow(hwnd)
        time.sleep(0.45)
        im = ImageGrab.grab(bbox=(r.left, r.top, r.right, r.bottom))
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

    def kill(self):
        subprocess.run(
            ["taskkill", "/F", "/IM", "padada.exe"],
            capture_output=True,
            text=True,
        )
        time.sleep(0.6)

    def is_running(self):
        out = subprocess.run(
            ["tasklist", "/FI", "IMAGENAME eq padada.exe"],
            capture_output=True,
            text=True,
        )
        return "padada.exe" in out.stdout


def get_backend():
    if sys.platform == "darwin":
        return MacBackend()
    if sys.platform == "win32":
        return WindowsBackend()
    raise SystemExit("ui_check 目前只支持 macOS / Windows（静态规则见 ui_check_static.py）")
