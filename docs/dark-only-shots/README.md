# 深色锁定验收截图（2026-12-14，分支 `fix/dark-only`）

全部截图来自 `target/debug/padada.exe`（Windows 11，200% DPI）。设置页使用
`--no-elevate --skin=dark`，编辑器使用 `--no-elevate --capture --capture-rect=…`
冻结一块屏幕后进入编辑态；所有进程使用独立的临时 `LOCALAPPDATA` / `USERPROFILE`，
不会读写本机原有设置或历史。

| 文件 | 内容 |
|---|---|
| `settings-general.png` | 通用页：外观主题只显示不可切换的「深色」，其余行保持原布局 |
| `settings-shortcuts.png` | 快捷键页 |
| `settings-toolbar.png` | 工具栏页 |
| `settings-capture.png` | 截取与贴图页 |
| `settings-recording.png` | 录制页 |
| `settings-history.png` | 历史记录页 |
| `settings-files.png` | 文件与输出页 |
| `settings-imagehost.png` | 图床页 |
| `settings-ocr.png` | 文字识别页 |
| `settings-translate.png` | 翻译页 |
| `settings-permission.png` | 权限页 |
| `settings-about.png` | 关于页 |
| `editor.png` | 真实编辑器（`--capture --capture-rect` 冻结一块屏幕后进入编辑态） |
| `toast.png` | 真实 Toast 浮窗（`PADADA_DEBUG_TOAST` 长驻钩子） |
| `popup-dropdown.png` | 下拉菜单展开态（组件总览第 2 页，与运行时同一 `widgets::popup_choice`） |
| `popup-dialog.png` | 对话框（组件总览第 5 页） |
| `menu-context.png` | 右键菜单（组件总览第 6 页） |

复核命令：

```text
cargo check --workspace --all-targets        # 0 error / 0 warning
cargo test --workspace                       # 全过
python tools/ui_check.py                     # 固定深色，全部通过
```

`tools/ui_check.py` 的 `--skin light` 已随浅色入口一起移除；浅色路径由
`padada_ui::theme::tests::light_skin_is_not_available` 守卫。
