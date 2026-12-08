# master 保护

## 现状

- 本地仓库：所有功能已经合并进 `master`（最近提交 `7db557d`），工作区干净。
- **当前没有配置 git remote**，所以还没有“其他人”能推送；下面是把仓库放到 GitHub 后锁死 master 的步骤。

## 目标

- 其他人（哪怕有 Write 权限）**不能直接 push master**，只能提 PR；
- 合并必须：你的 Code Owner 评审 + 1 个 approval + CI 通过；
- 管理员也受规则约束（`enforce_admins`），强制推送/删除分支禁止。

## 一次性设置

```powershell
# 1. 建私有仓库并推送（或者绑定已有 remote）
gh repo create padada --private --source . --remote origin --push

# 2. 等 CI 至少成功跑一次（状态检查名 "test" 才会出现）

# 3. 应用分支保护
powershell -ExecutionPolicy Bypass -File tools/protect-master.ps1

# 4. 验证（网页 Settings → Branches 也能看）
gh api repos/logicloop86/padada/branches/master/protection
```

> 私有仓库的分支保护和 Code Owner 评审需要 GitHub Pro/Team/Enterprise；公开仓库免费可用。
> 不想公开又没 Pro 的话，只能靠“只把 Read 权限给协作者”这种权限控制。

## 规则内容

| 规则 | 值 |
|---|---|
| Require a pull request before merging | 开（1 个 approval） |
| Dismiss stale approvals | 开 |
| Require review from Code Owners | 开 |
| Require approval of the most recent push | 开 |
| Require status checks | `test`（strict：分支必须最新） |
| Require conversation resolution | 开 |
| Enforce for administrators | 开 |
| Restrict who can push | 仅 `logicloop86` |
| Allow force pushes / deletions | 关 |

## 代码所有权

```
.github/CODEOWNERS
```

`*` 以及 `crates/padada-render`、`padada-shell`、`padada-platform`、`padada-app`、
`.github`、`tools` 全部归 `@logicloop86`。改了这些路径的 PR 必须由所有者批准。

## 协作者权限

- 需要看代码：**Read**
- 需要提 PR/开 issue：**Triage** 或 **Read**（有 Write 也没关系，PR 规则会挡住直接 push）
- 不要给 **Maintain/Admin**

## 本地防手滑（可选）

```powershell
powershell -ExecutionPolicy Bypass -File tools/install-hooks.ps1
```

启用后 `.githooks/pre-commit` 会拒绝在 master 上直接 `git commit`；`--no-ff` 合并提交不受影响。
每个克隆都需要各自执行一次（`core.hooksPath` 是本地配置）。

## CI

`.github/workflows/ci.yml`：PR 和 master push 都跑 `cargo test --workspace --locked` 和 release 构建，
状态检查名 `test`，与保护规则里的 contexts 对应。
