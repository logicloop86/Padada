# 自动更新

## 清单

发布时在仓库根 `updates/latest.json` 生成（随代码同步到 Gitee，Gitee raw 可直接读取）：

```json
{
  "version": "0.1.1",
  "pub_date": "2026-12-13T10:00:00Z",
  "notes": "更新说明",
  "assets": {
    "windows-x64": {
      "urls": [
        "https://gitee.com/<owner>/<repo>/releases/download/v0.1.1/padada-0.1.1-win64.zip",
        "https://github.com/<owner>/<repo>/releases/download/v0.1.1/padada-0.1.1-win64.zip"
      ],
      "sha256": "<64 hex>",
      "size": 4945453
    }
  }
}
```

- 版本比较按数字段，忽略 `v` 前缀；只接受 HTTPS 下载地址，资产 ≤100MB。
- `urls` 按顺序尝试；客户端还会按「更新源」设置重排 feed：Auto 按界面语言选择一个起始源
  （内部启发式，UI 不展示地区字样），失败逐个回退。

### macOS 资产

macOS 使用同一份清单与同一套 ed25519 验签，只新增资产键：

```json
"macos-x86_64": {
  "urls": [".../padada-0.2.0-macos-x86_64.zip"],
  "sha256": "<64 hex>",
  "size": 12345678
}
```

- 资产键：`macos-x86_64`、`macos-arm64`、`macos-universal`
  （`macos-arm64` 预留；`macos-universal` 由 macOS CI 同 job 产出）。
- 客户端按 `std::env::consts::{OS, ARCH}` 选择：arm64 先找 `macos-arm64`，
  Intel 先找 `macos-x86_64`，都没有时回退 `macos-universal`；一个都没有就报
  「清单没有 macos-x86_64 资产」，不会静默跳过。
- `urls` 指向 `.zip` 或 `.dmg` 均可：zip 用 `ditto` 解压，dmg 用 `hdiutil` 挂载。
- Windows 的 `windows-x64` 选择逻辑未改动。

## 发布流程

### Windows

1. `cargo build --release -p padada-app --locked`
2. `tools/release.ps1 -Version 0.1.1 -GiteeAssetUrl ... -GitHubAssetUrl ... -Notes "..."`
   —— 内部调用 `tools/package.ps1 -NoOpen`，生成 zip/SHA256 并写 `updates/latest.json`。
3. 把 zip 上传到 GitHub Release 和 Gitee Release（Actions 的 gitee-sync 会同步 Releases）。
4. 提交 `updates/latest.json` 并推送 GitHub；Gitee 镜像同步后，国内用户即可收到更新。

### macOS

```bash
bash tools/release-macos.sh \
  --version 0.2.0 \
  --gitee-url  https://gitee.com/<owner>/<repo>/releases/download/v0.2.0/padada-0.2.0-macos-x86_64.zip \
  --github-url https://github.com/<owner>/<repo>/releases/download/v0.2.0/padada-0.2.0-macos-x86_64.zip \
  --signing-key /path/to/padada-update-ed25519.pem \
  --notes "..." [--format zip|dmg] [--arch x86_64|arm64|universal] [--no-build]
```

- 默认调用 `tools/package-macos.sh` 产出 `.app` / zip / dmg，计算 SHA256 + size，
  **合并**已有 `assets`（不会删掉 `windows-x64`），再调 `sign_update.py` 重新签名。
- 字段与 Windows 完全一致：`urls`、`sha256`、`size`。

## 客户端行为（后台自动下载，2026-12-14）

- 启动 5 秒后静默检查；24 小时内最多一次；设置可关。
- 设置「自动下载更新」`auto_download_update` 默认开（旧配置缺键按开处理）：
  静默检查发现新版本后直接在后台线程下载，不弹模态。
- 关于页「检查更新」随时手动检查；**手动检查发现新版本后总是开始后台下载**
  （用户已明确表达更新意图，不受自动下载开关限制）。
- 下载进度显示在关于页：状态文字、百分比、进度条、取消按钮；托盘悬停提示每
  10% 更新一次。下载不阻塞任何其它功能。
- 下载完成 → SHA256 校验 → 清单 ed25519 验签通过后标记「更新已就绪」：
  非阻塞 Toast + 托盘气泡 + 关于页「已就绪」徽标；用户可「立即重启更新」，
  或直接退出 / 重启，进程退出前自动启动替换脚本。
- 就绪状态写入 `<数据目录>/updates/ready.json`，跨进程重启仍可安装；暂存文件
  被系统清理时启动即丢弃标记并记录原因。
- 失败静默记录到 `<数据目录>/updates/update-error.log`，关于页错误日志卡显示；
  不弹窗、不打断使用，下次启动会再试，也可在关于页点「重试」。
- 下载包校验 SHA256；解压只允许 `padada.exe`、`README.txt`、`LICENSE.txt`、
  `SHA256.txt`，拒绝路径穿越/ADS/额外可执行文件。
- Windows 替换脚本放 `%TEMP%`：等待当前进程退出 → 备份安装目录 → 覆盖 →
  启动新版；失败恢复备份、写 `updates/install-failure.txt` 并启动旧版。
  安装目录不可写时直接提示手动下载。
- macOS 复用 `.app` 替换脚本（zip/dmg → ditto → 备份/替换/codesign 校验，
  失败回滚），失败原因同样写 `install-failure.txt`，下次启动读入关于页。
- 更新不触碰 `<数据目录>` 的设置/历史。

## 故障排查

- 检查失败：确认网络、feed 地址与 `更新源` 设置；某一源未同步时可手动切换另一源。
- SHA256 不匹配：清单与发布包不一致，重新生成 `latest.json`，不要强行安装。
- 安装回滚：更新后启动失败时脚本会恢复备份；也可手动重新解压官方 ZIP。
- 本机无法实跑 Actions；首次发布需在 GitHub 手动触发 `gitee-sync` 验证 secret 与权限。

## 签名与密钥管理

- **私钥离线保存**：`D:\AiProjects\padada-release\keys\padada-update-ed25519.pem`。
  私钥绝不进入仓库、CI secret 或日志；请把它和离线备份放在一起（丢失后只能换公钥
  发一版过渡包）。
- **公钥**：`LDKoUSt9oDvKeHaEGAUfTfq9EOproZbUL/wi7Zi2VO0=`，嵌入
  `padada_core::update::UPDATE_PUBLIC_KEY`，同时见 `updates/update-pubkey.txt`。
- `tools/release.ps1` 生成 latest.json 后调用 `tools/sign_update.py`，用
  `openssl pkeyutl -sign -rawin` 对「去掉 signature 字段的规范 JSON」签名。
  签名对象字段顺序固定为 version/pub_date/notes/assets，紧凑 JSON、UTF-8。
- 客户端收到清单后先验签；缺签名、坏签名、字段被改动都会中止并提示
  「更新源校验失败」，不解析、不提供继续安装。

## 断电/崩溃恢复

替换脚本把备份放在 `%TEMP%\padada-update-<pid>\backup`。若更新过程中断电或脚本被
强杀，安装目录可能停在半更新状态：

1. 找到最近的 `%TEMP%\padada-update-*\backup`；
2. 把其中 `padada.exe` 连同 README/LICENSE/SHA256 覆盖回安装目录；
3. 或直接重新解压官方 ZIP（设置与历史在 `%LOCALAPPDATA%\padada`，不受影响）。

脚本正常成功或失败回滚后会删除备份；残留备份可安全删除。
