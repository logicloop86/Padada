# 0.2.4 主题切换与数据目录截图

| 文件 | 说明 |
|---|---|
| `general-dark.png` | 默认深色；「通用 → 外观主题」选中「深色」 |
| `general-light.png` | 在同一实例里点击「浅色」后实时切换为 CapCap 浅色皮肤，选中「浅色」 |
| `about-light.png` | 浅色皮肤下的关于页；「数据目录」保持只读路径，右侧新增「更改目录…」 |
| `data-dir-dialog.png` | 点击「更改目录…」弹出的系统「选择文件夹」对话框 |
| `data-dir-after-restart.png` | 迁移并重启后，关于页显示新的数据目录（已去掉 `\\?\` 扩展前缀） |

截图环境：Windows 11、200% DPI、调试构建 `target/debug/padada.exe`。
主题截图来自真实点击（不是 `--skin` 启动参数）；数据目录截图走完
「取消不写 pointer → 选择目录复制设置/历史 → 重启读取新目录」全流程。
