# 默认快捷键

设置里每一项都可以改；下面是无配置时的出厂值。老配置升级时缺的项会自动补上，
显式清空（按退格）的项保持为空。

## 全局（后台也生效）

| 动作 | 默认键 |
|---|---|
| 截图（框选） | 双击 Ctrl |
| 截全屏 | Ctrl+Shift+3 |
| 快捷钉图 | Ctrl+Shift+4 |
| 录制 | Ctrl+Shift+5 |
| 历史面板 | Ctrl+Shift+6 |
| 上传当前截图 | Ctrl+Shift+7 |
| 合并图片 | Ctrl+Shift+8 |
| 复制图中文字 | Ctrl+Shift+9 |
| 编辑剪贴板图片 | Ctrl+Shift+0 |
| 文字识别（OCR） | Ctrl+Shift+1 |
| 截图翻译 | Ctrl+Shift+2 |

## 仅编辑器

| 动作 | 默认键 |
|---|---|
| 复制到剪贴板 | 双击 Ctrl |
| 保存到文件 | Ctrl+S |
| 上一张 / 下一张历史 | , / . |
| 钉起选中的图片 | Ctrl+P |
| 取色器 | Ctrl+Shift+I |

## 工具（编辑器内，裸键）

| 工具 | 键 |
|---|---|
| 移动选区 | V |
| 矩形 | R |
| 椭圆 | O |
| 直线 | L |
| 箭头 | A |
| 画笔 | D |
| 马克笔 | H |
| 马赛克 | M |
| 橡皮 | E |
| 序号 | N |
| 文字 | T |
| 裁剪 | C |
| 取色 | I |
| 撤销 / 重做 | Ctrl+Z / Z |
| 钉图 / 保存 / 关闭 | P / Ctrl+S / X |
| 确认（复制） | 双击 Ctrl |

## 为什么这样选

- 全局键统一用 **Ctrl+Shift+数字**：浏览器和 IDE 大量占用 Ctrl+Shift+字母
  （Ctrl+Shift+T 重开标签、Ctrl+Shift+R 强刷、Ctrl+Shift+V 纯文本粘贴……），
  注册成全局热键会把别人的键抢掉；数字组合很少冲突。
- 数字对应 macOS 截图键位：⌘⇧3 全屏、⌘⇧4 选区、⌘⇧5 录制，Windows 版把 ⌘ 换成 Ctrl。
- 工具键参考 Photoshop / Snipaste：V 移动、R 矩形、O 椭圆、A 箭头、T 文字、C 裁剪、I 取色。
- 复制/确认保留 padada 的「双击 Ctrl」，保存保留 ⌘S，翻历史保留 , / .。

没给默认值的动作：编辑选中图片、钉起当前或剪贴板图片、钉起剪贴板文本——按需自己绑定。

## 管理员窗口在前台时（Windows）

任务管理器、事件查看器等窗口属于**提权进程**，Windows 的 UIPI 会让非提权 padada
收不到键盘输入（Raw Input、`GetAsyncKeyState` 都为零），此时双击 Ctrl 不会触发。
padada **双击启动时默认自动请求管理员权限**（弹一次 UAC，无法静默绕过）；同意后
新实例以管理员权限运行。取消 UAC 时本次按普通权限继续，下次启动会再次请求。
界面里没有额外的提权开关或菜单项。
开机自启（`--tray`）与验收脚本参数（`--capture` / `--capture-rect` / `--bench` / `--perf-*`）
不自动提权；`--no-elevate` 或环境变量 `PADADA_NO_ELEVATE=1` 可关闭自动请求。
