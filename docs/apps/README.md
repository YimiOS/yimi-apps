# Yimi 应用开发分册

> **2026-11-29**：Tauri 应用 UI 统一 **TDesign**（`tdesign-react` / `tdesign-icons-react`），不再新增 Semi；分册中的 Semi 描述视为历史。Launchpad 只消费 Applications 目录里的 `.iapp`/`.mapp`，不兼容 deb/rpm、未解包 AppImage、`.desktop`；详见 [项目边界与开发约定](../project-boundaries.md)。

每个应用一份独立计划，交给不同对话负责。分册是**自包含**的：负责该应用的对话只需要读 [CLAUDE.md](../../CLAUDE.md)、[总计划](../native-apps-plan.md) 和对应分册。

## 怎么用

1. 先读 [总计划](../native-apps-plan.md) 的 §0、§4、§5、§6。
2. 选一个分册，按里面的「开工清单」开分支、建目录。
3. 只改自己的应用目录；共享 crate 的改动单独提交。
4. 每完成一个里程碑，更新分册的 checkbox 和「当前状态」。
5. 验收必须区分真实集成与占位/模拟。

## 当前分册（28 个应用 + Wave 0）

### Wave 0：共享基础层

| 工作包 | 分册 | 优先级 | 说明 |
| --- | --- | --- | --- |
| 共享层 | [wave-0-foundation.md](wave-0-foundation.md) | P0 | **已完成**（2026-11-14）：appkit/platform/calc/fsearch/capture/archive + 打包；用法见 [appkit.md](appkit.md) |

### Wave 1：日常最小集

| 应用 | 分册 | 优先级 | 推荐技术 | 状态 |
| --- | --- | --- | --- | --- |
| Yimi Settings | [settings.md](settings.md) | P0 | Tauri（保留） | 已有基础，待扩模块 |
| Yimi Terminal | [terminal.md](terminal.md) | P0 | 原生 GTK4 + VTE4 | M0 基本完成，M1 部分（标签/配置/快捷键） |
| Yimi Files | [files.md](files.md) | P0 | 原生 GTK4 + GIO | M0/M0.5/M1 基础已完成（GUI 待人工验收） |
| Yimi Screenshot | [screenshot.md](screenshot.md) | P0 | 原生 GTK4 + yimi-capture | M0 已完成（区域/窗口待验收） |
| Yimi Archive | [archive.md](archive.md) | P0 | 原生 GTK4 + libarchive | M0 基础已完成 |

### Wave 2：日常工具

| 应用 | 分册 | 优先级 | 推荐技术 | 状态 |
| --- | --- | --- | --- | --- |
| Yimi Calculator | [calculator.md](calculator.md) | P1 | 原生 GTK4 | 计划 |
| Yimi Monitor | [system-monitor.md](system-monitor.md) | P1 | 原生 GTK4 | 计划 |
| Yimi Text Editor | [text-editor.md](text-editor.md) | P1 | 原生 GTK4 + GtkSourceView 5 | 计划 |
| Yimi Image Viewer | [image-viewer.md](image-viewer.md) | P1 | 原生 GTK4 + glycin | 计划 |

### Wave 3：体验补齐

| 应用 | 分册 | 优先级 | 推荐技术 | 状态 |
| --- | --- | --- | --- | --- |
| Yimi Video | [video.md](video.md) | P2 | 原生 GTK4 + GStreamer | 计划 |
| Yimi Music | [music.md](music.md) | P2 | 原生 GTK4 + GStreamer | 计划 |
| Yimi Calendar | [calendar.md](calendar.md) | P2 | 原生 GTK4 + SQLite/ICS | 计划 |
| Yimi Docs（PDF） | [pdf-docs.md](pdf-docs.md) | P2 | Tauri + PDF.js | 计划 |
| Yimi Notes | [notes.md](notes.md) | P3 | Tauri + Markdown | 计划 |
| Yimi Software Center | [software-center.md](software-center.md) | P2 | Tauri | 计划 |
| Yimi Screen Recorder | [screen-recorder.md](screen-recorder.md) | P2 | 原生 GTK4 + 录制后端 | 计划 |
| Yimi Color Picker | [color-picker.md](color-picker.md) | P2 | 原生 GTK4 + layer-shell | 计划 |
| Yimi Disk Usage | [disk-usage.md](disk-usage.md) | P2 | 原生 GTK4 | 计划 |
| Yimi Clock | [clock.md](clock.md) | P3 | 原生 GTK4 | 计划 |
| Yimi Weather | [weather.md](weather.md) | P3 | Tauri + Open-Meteo | 计划 |

### Wave 4 / P4：长线

| 应用 | 分册 | 优先级 | 推荐技术 | 状态 |
| --- | --- | --- | --- | --- |
| Yimi Mail | [mail.md](mail.md) | P3 | Tauri + Rust 后端 | 计划 |
| Yimi Camera | [camera.md](camera.md) | P3 | 原生 GTK4 + GStreamer | 计划 |
| Yimi Audio Recorder | [audio-recorder.md](audio-recorder.md) | P3 | 原生 GTK4 + GStreamer | 计划 |
| Yimi Log Viewer | [log-viewer.md](log-viewer.md) | P3 | 原生 GTK4 | 计划 |
| Yimi Font Viewer | [font-viewer.md](font-viewer.md) | P3 | 原生 GTK4 | 计划 |
| Yimi Character Map | [character-map.md](character-map.md) | P3 | 原生 GTK4 | 计划 |
| Yimi Dictionary | [dictionary.md](dictionary.md) | P4 | 原生 GTK4 | 计划 |
| Yimi Feeds（RSS/播客） | [rss-podcast.md](rss-podcast.md) | P4 | Tauri + Rust 后端 | 计划 |

## 共享约定（所有分册都必须遵守）

- 源码：本仓库 **`Yimi-apps`** 负责原生 GTK4 / Tauri 应用与共享 crate；Shell 与合成器在 **`Yimi-shell`**。
- 安装标识：`.mapp` 为 `<Name>.mapp`，bundle 内可执行文件为 `bin/<name>`；Wayland app_id 为 `<name>`；`--version` 输出 `<name> <version>`。
- 配置：`~/.config/yimi/<name>/`；状态：`~/.local/state/yimi/<name>/`；缓存：`~/.cache/yimi/<name>/`。
- UI：GTK 应用用 `yimi-appkit`；Tauri 应用用 **TDesign**（`tdesign-react`/`tdesign-icons-react`，不再用 Semi）。
- 不 import 其他应用；合成器能力走 `yimi-capture`/`desktop-index` 等适配层，不直接依赖 niri。
- 不依赖 KDE 的 KIO、Baloo、KParts、Konsole、Dolphin、KCM。
- `cargo fmt`、`cargo clippy -- -D warnings`、`cargo test` 必须通过。
- 性能预算见总计划 §5.7。
- 许可：MIT 项目；引入 GPL 依赖（Poppler、libmpv 等）前先停下来确认。

## 独立产品（不属于应用分册）

- **Launchpad**：[launchpad-and-app-bundles.md](../launchpad-and-app-bundles.md)。只消费 Applications 里的 `.iapp`/`.mapp`，不做导入/转换。
- **AppImport**：独立 core + CLI + GUI；AppImage 主路径，deb/rpm 可选后端。
- **Search**：由 `Yimi-shell/shell/yimi-search` 提供，随 Shell 开发。

## 交接检查表

- [ ] 读过 `CLAUDE.md`、总计划、本分册。
- [ ] `git status` 干净，分支 `feat/app-<name>`。
- [ ] 依赖已装（见总计划 §8.1）；没有让 agent 非交互 sudo。
- [ ] 只改自己的目录；共享 crate 改动单独说明。
- [ ] M0 能启动、能交互、有日志。
- [ ] 验收用真实 **Yimi Compositor + Yimi Shell** 会话，并验证 niri 回退兼容性。
- [ ] 更新了分册的「当前状态」和 checkbox。
