# Yimi Software Center 开发计划

> **2026-11-29**：Tauri 应用 UI 从 Semi 改为 **TDesign**（`tdesign-react` / `tdesign-icons-react`）；本文中的 Semi 组件名按 TDesign 对应组件理解。
>
> 状态：计划，未开工
> 优先级：P2 / Wave 3
> 推荐技术：**Tauri 2 + Rust 后端（复用 `appimport` / `desktop-index` / Settings 应用页）**
> 目录：`apps/software/`
> app_id：`yimi-software`（Tauri identifier `dev.yimi.software`）
> 依赖：Tauri 2、React/Semi、`yimi-appimport`、`yimi-desktop-index`、`settings-core`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **Tauri** 做软件中心，替代 Discover 的**应用管理**部分：已安装应用、更新、卸载、AppImage 导入、详情、权限/沙箱。它复用 `apps/settings` 的应用页后端，不重复实现 AppImage 生命周期。

**MVP 不做完整 apt/dpkg GUI**，也不做 Flatpak/Snap/付费商店。先把 Yimi 自己的 `.mapp`/`.iapp` 生态管好。

## 2. 目标与非目标

### 目标

- 已安装应用列表：图标、名称、版本、来源（`.mapp`/`.iapp`/`.desktop`）、更新状态。
- 应用详情：描述、版本、主页/许可、截图（若元数据有）、权限（沙箱/目录/网络）。
- 更新：单个/批量检查、更新（签名验证/SHA-256，复用 `appimport`）。
- 卸载（用户级/系统级，复用 Settings 后端）。
- 导入 AppImage（文件选择/拖放）。
- 分类/搜索/最近更新。
- 系统级安装/卸载走 `pkexec`，有明确确认。
- 安装为 `/usr/local/bin/yimi-software`；`.desktop`。

### 非目标（本阶段不做）

- apt/dpkg 全量包管理（P2 可加入“系统更新”入口）。
- Flatpak/Snap/AppImageHub 在线商店。
- 评分/评论/付费/推荐算法。
- 依赖解析/冲突解决。
- 与 Discover/KDE 后端集成。

## 3. 现状与复用

- `apps/settings` 已实现：`installed_apps`、`install_app`、`check_app_update`、`check_all_app_updates`、`update_app`、`uninstall_app`、`app_permissions`、`set_app_permission`、`set_app_network`、`trusted_keys`。
- `crates/appimport`：AppImage 导入/更新/卸载/签名；`crates/desktop-index`：应用扫描/启动/沙箱。
- `docs/launchpad-and-app-bundles.md`：`.mapp`/`.iapp` 元数据、Applications 目录。
- 复用 `yimi-platform`（XDG/通知）；Tauri 前端用 Semi。

## 4. 技术方案

### 4.1 架构

```
apps/software/src/            React + Semi
  App.tsx                     侧栏（已安装/更新/分类）+ 列表/详情
  detail/                     详情/权限/截图
  updates/                    更新队列
  api.ts                      invoke 封装

apps/software/src-tauri/      Tauri 2 薄命令层
  lib.rs                      → appimport / desktop-index / settings-core

crates/software-core/         可选：目录/详情聚合（无 Tauri/GTK）
  catalog.rs                  本地 .mapp/.iapp/desktop 元数据
  details.rs                  图标/描述/版本/权限
  updates.rs                  批量更新状态
```

- 直接复用 `apps/settings/src-tauri` 的库函数：先把应用管理逻辑抽到 `yimi-settings-core`/`software-core`，Settings 与 Software Center 共用。
- 不要在两个 Tauri 应用里各写一份 AppImage 安装/更新逻辑。

### 4.2 目录与元数据

- 已安装：`/Applications` + `~/Applications` 的 `.mapp`/`.iapp`；XDG `.desktop` 可选（“系统应用”分类）。
- 详情：`Info.toml` 的 `[names]`/`description`/`version`/`homepage`/`license`/`icon`；`.iapp` 的 `source`/`sha256`/`update_url`。
- 截图：`Info.toml` 可选 `screenshots = [...]`（本地相对路径）；没有就显示图标占位。
- 权限：`sandbox`（直通/目录授权/网络关闭）、`appimport` 的 trust keys。
- 更新清单：`update_url` 的 JSON（签名验证在 `appimport`）；UI 只展示状态。

### 4.3 功能流

- 首次启动：扫描已安装 + 检查更新（后台，不阻塞 UI）。
- 列表：虚拟化；分类（全部/最近更新/有更新/用户/系统）。
- 详情：版本/来源/大小/安装时间/权限/更新按钮/卸载按钮。
- 更新：单个/全部；进度；失败保留旧版本；签名错误明确提示。
- 导入：文件选择/拖放 `.AppImage` → 预览 ID/名称/图标 → 安装到 `~/Applications`（系统级需管理员）。
- 卸载：二次确认；系统级 `pkexec`；清理沙箱授权。
- 空状态：没有应用时引导“导入 AppImage”。

### 4.4 安全

- 不执行应用提供的任意脚本；安装/更新只调用 `yimi-appimport`。
- 签名/哈希验证由 `appimport` 负责；UI 不绕过。
- 系统级操作必须 `pkexec` + 明确文案；失败显示 stderr。
- 路径校验：拒绝 `..`/绝对路径；只接受 `.AppImage`/`.iapp`/`.mapp`。
- 不把应用描述/截图当 HTML 渲染；纯文本/Semi 组件。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| Tauri 2 | 应用壳 | MIT/Apache |
| React 19 + Semi 2.104.0 | UI | MIT |
| `yimi-appimport` | 安装/更新/卸载 | MIT |
| `yimi-desktop-index` | 应用扫描/图标 | MIT |
| `yimi-settings-core`（或 software-core） | 应用管理封装 | MIT |

## 5. 功能范围

### MVP

- 已安装列表（图标/名称/版本/来源）。
- 详情；更新检查/更新；卸载；导入 AppImage。
- 分类/搜索；空状态/错误态。
- `.desktop`。

### P1

- 批量更新；更新队列/进度。
- 权限（沙箱/目录/网络）展示与跳转 Settings。
- 截图/描述；系统级安装。
- 最近更新/更新时间排序。

### P2

- 远程目录/编辑推荐；apt/dpkg 系统更新；Flatpak；评分/评论。

## 6. 里程碑

### M0：列表/详情（3–5 天）

- [ ] Tauri 骨架；扫描 `.mapp`/`.iapp`；列表/详情。
- [ ] 图标/版本/来源；空状态。
- **验收**：显示现有安装应用；图标正确；启动 <1.5s。

### M1：更新/卸载/导入（1–1.5 周）

- [ ] 更新检查/单个更新；卸载；导入 AppImage。
- [ ] 错误/确认/进度。
- **验收**：导入一个 AppImage → 更新 → 卸载；旧版本保留/回滚。

### M2：分类/批量/权限（1 周）

- [ ] 分类/搜索；批量更新。
- [ ] 权限展示/跳转 Settings；系统级安装。
- **验收**：批量更新 3 个应用；系统级操作需密码。

### M3：打磨/打包（3–5 天）

- [ ] 性能：100 应用列表/图标缓存。
- [ ] `.desktop`/`--version`/默认软件入口。
- **验收**：用户用 Yimi Software Center 替代 Discover 的应用管理。

## 7. 测试计划

- 单元：元数据解析/排序/过滤；更新状态；路径校验；权限聚合。
- 集成：临时 Applications 目录；导入/更新/卸载；系统级 `pkexec`（手工）。
- GUI：列表/详情/更新/卸载/导入；空状态/错误。
- 安全：签名失败/哈希失败/恶意路径/超大文件。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| 与 Settings 应用页重复 | 抽共享 core；Settings 只保留入口 |
| 目录/远程源缺失 | MVP 只做本地已安装；远程目录 P2 |
| 系统级 pkexec 失败 | 明确文案/错误；不假设 agent |
| 图标/截图性能 | 缓存；虚拟化；懒加载 |
| AppImage 元数据不全 | 回退文件名/图标；不崩溃 |
| 更新签名复杂 | 完全复用 `appimport`；UI 只展示结果 |

**备选**：如果 Tauri 包体/内存不适合，改为 GTK4 前端，复用同一 core；不要重写 `appimport`。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册、`docs/launchpad-and-app-bundles.md`。
2. 抽 `software-core`/复用 `settings-core` 的应用管理函数。
3. 建 `apps/software` Tauri 骨架。
4. 扫描/列表/详情。
5. 更新/卸载/导入。
6. 分类/批量/权限。
7. `.desktop`/性能/文档。

## 10. 参考

- [Launchpad 与应用包](../launchpad-and-app-bundles.md)
- [Settings 分册](settings.md)
- `crates/appimport` / `crates/desktop-index`
- Discover（仅 UX）：<https://apps.kde.org/discover/>
