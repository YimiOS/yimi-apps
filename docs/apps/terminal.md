# Yimi Terminal 开发计划

> 状态：M0 基本完成，M1 继续验收；2026-12-12 已接入公共 CardTabs 并补齐窗口/退出确认（未更新系统安装包）
> 当前进度与组件需求：[终端开发进度](../../apps/native/yimi-terminal/DEVELOPMENT.md)；后文保留历史规划，架构草图及旧 AdwTabView 描述以进度文档和当前源码为准。
> 优先级：P0 / Wave 1
> 推荐技术：**原生 GTK4 + VTE4（Rust）**
> 目录：`apps/native/yimi-terminal/`
> app_id：`terminal`（安装标识不带 yimi 前缀）
> 依赖：`yimi-appkit`、`yimi-platform`、`vte4`、`libadwaita`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

> 当前状态（2026-11-14）：`apps/native/yimi-terminal` 已落地。已系统安装为 `/Applications/Terminal.mapp`（`org.yimi.Terminal`；Launchpad 已列出“终端”，`Info.toml` 被 `desktop-index` 解析）。真实 niri 会话验证：app_id `terminal`、VTE PTY（`sh -c 'stty size'` 输出 24x80）、普通 `$SHELL`、`-e` 命令、`--working-directory`/`--title`、子进程退出后窗口关闭且无遗留进程；AT-SPI 点击「新建标签」后确实出现两个标签页。配置文件 `~/.config/yimi/terminal/config.toml` 自动生成。默认启动目录是 `$HOME`（`--working-directory` 可覆盖；新标签优先继承当前目录，取不到时回 `$HOME`）。尚未验收：中文输入、复制/粘贴实际动作、查找条。**默认终端已切换**：niri `Mod+T`、Dock「终端」、原生 Search 的终端命令与 `x-terminal-emulator` 都指向 `/Applications/Terminal.mapp/bin/terminal`；Alacritty 已移除。

> **2026-12-05（批次 2）**：URL 识别 + `Ctrl+Click`、右键菜单（复制/粘贴/全选/打开链接/清屏）、窗口标题跟随标签（OSC 0/2 已验证）、新标签 cwd 兜底读 `/proc/<pid>/cwd`，并附可选 `shell/yimi-shell-integration.sh`（OSC 7）。OSC 133 仍无公开 API。
>
> **2026-12-05（批次 1）**：补上查找条（`Ctrl+Shift+F`，窗口级，作用于当前标签）、`colors.cursor`、按 `window.columns/rows` 估算初始窗口尺寸、`behavior.copy_on_select`、关闭运行中标签的确认、`--help` 与参数单测（7 个测试）。查找条/关标签确认的键盘操作仍需人工验收（沙箱里的合成按键无法带 Shift）。

## 系统标题栏与 TDesign 风格（2026-12-08）

- 主窗口使用普通 `GtkApplicationWindow`，不设置自定义标题栏，不绘制窗口控制按钮。GTK 在支持的系统上协商服务端装饰，其他环境保留工具包回退。
- 新建标签、标签列表和应用菜单位于独立的业务工具栏；标签不拉伸填满窗口。使用 TDesign 深色配色、蓝色选中态、紧凑圆角控件和菜单。
- 窗口标题继续跟随当前标签，终端内容配色继续尊重已有配置。
- Yimi Compositor 补充 GTK4 4.18 所使用的 KDE legacy decoration 协议，复用现有 28px 系统标题栏的绘制和命中。此协议不依赖 KDE 桌面组件；已有 xdg-decoration 模式优先，客户端装饰不会被强制覆盖。
- 实测：独立 fcitx5 + 原生 Wayland 会话中 `inspect_windows` 确认 `server_titlebar=true`；截图展示真实合成器标题栏。右键、全选、复制动作及关闭菜单后的输入回归通过。
- 原生 workspace 测试及 clippy 通过；合成器 50 项测试通过（另 1 项 GLES 默认忽略），包含 legacy Server/Client/release 切换与保留 CSD 的真实协议回归；release 构建通过。
- 需要同时更新终端与合成器，保存工作并重新登录后生效。安装前的桌面仍使用旧版；niri 与真实 DRM 物理鼠标矩阵尚需验收。

## 右键菜单修订（2026-12-08）

- 使用 VTE 的 `context-menu-model` / `setup-context-menu` 原生入口，移除竞争鼠标事件的手动 Popover 手势；由 VTE 管理定位、关闭及键盘入口。
- 提供复制、粘贴、全选、打开链接、清屏；无选区时禁用复制，仅点击链接时启用打开链接。补齐 URL 匹配必需的 `PCRE2_MULTILINE` 标志。
- 菜单 action 使用弱引用，避免 action group 与终端相互持有。
- 验证：9 项单测、fmt、clippy 与 release 构建通过；隔离 Yimi Compositor 中原生 Wayland 的真实鼠标右键、重复弹出、全选和复制动作通过；XWayland 下另验证复制文本及粘贴到 shell 的实际结果。
- 原生 Wayland 的 `Shift+F10` 入口可弹出；自动化重复键盘测试在菜单动作之间显式重新聚焦窗口，不作为焦点恢复已验收的证据。
- 根因已复现：fcitx5 持有 `InputMethodKeyboardGrab` 时，Yimi Compositor 的 popup grab 校验把它误判为冲突模态抓取，立即发送 `popup_done`。修复位于 `Yimi-shell/compositor/yimi-compositor/src/xdg.rs`：保留输入法的键盘路由与客户端焦点，继续安装 popup 的鼠标抓取；其他模态抓取仍检查 serial。
- 带隔离配置的真实 fcitx5 + 原生 Wayland 鼠标回归：修复前菜单立即消失；修复后菜单、重复弹出、全选、复制动作通过，关闭菜单后物理按键路径仍可通过输入法向 shell 输入并执行命令。合成器新增两项真实 Wayland 协议回归，49 项测试通过（另 1 项 GLES 测试默认忽略）。
- 系统安装仍在 `/Applications/Terminal.mapp`，源码构建不会自动更新该应用包；安装更新后需重新打开终端验收。

## 1. 结论

用 **GTK4 + VTE4** 做一个真正的终端模拟器：PTY、标签、滚动缓冲、复制粘贴、搜索、字体缩放、配置文件和 fcitx5 输入法。**不自己写渲染器**，也不把 WebView 终端作为过渡。它是 Wave 1 的第一个应用，同时用来验证 `yimi-appkit`、GTK4 输入法和打包流程。

第一版目标不是「比 Alacritty 快」，而是：**在 Yimi 会话里能替代 Konsole 完成日常终端工作**。

## 2. 目标与非目标

### 目标

- 真实 PTY：启动用户默认 shell，支持 `vim`、`htop`、`git`、`ssh` 等交互程序。
- 标签页；滚动缓冲；复制/粘贴；清屏；字体缩放。
- 查找（正则/大小写）；URL 识别与打开。
- 配置文件：字体、字号、配色、光标、滚动行数、默认 shell、内边距。
- Wayland + fcitx5 中文输入；不设置 `GTK_IM_MODULE=fcitx`。
- 窗口标题、当前工作目录（OSC 7）、退出状态。
- 安装为 `/Applications/Terminal.mapp`（系统级 `.mapp`），由 Launchpad/Search 启动；默认终端已切换（见下文）。

### 非目标（本阶段不做）

- 自研 GPU 渲染器、六宫格图像协议、终端内图片预览。
- SSH 管理器、tmux 会话管理、命令补全、AI 助手。
- 分屏（P1 再做，不阻塞 MVP）。
- 主题市场、字体连字开关的完整矩阵。
- 把终端嵌进 Shell 或 Files。

## 3. 现状与复用

- `apps/desktop/src/apps/terminal/TerminalApp.tsx` 是**假终端**（JS 命令表、内存文件系统），只能参考布局，不能复用。
- 默认终端已切到 Yimi Terminal；niri `Mod+T`、Dock、原生 Search 和 `x-terminal-emulator` 都使用 `/Applications/Terminal.mapp/bin/terminal`。
- 复用 `yimi-appkit`（窗口/主题/配置/日志）和 `yimi-platform`（XDG 路径、spawn、notifications）。
- VTE 自己管理 PTY、屏幕缓冲、选中、IME、超链接、搜索；不要重复实现。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ YimiApp（appkit）
      └─ TerminalWindow（AdwApplicationWindow）
          ├─ AdwToolbarView + AdwHeaderBar（新建标签/搜索/菜单）
          └─ AdwTabView
              └─ TerminalPage（每个标签）
                  ├─ vte4::Terminal
                  ├─ 搜索条（GtkSearchBar + GtkSearchEntry）
                  └─ 退出提示条（进程退出后）
```

- 每个标签一个 `vte4::Terminal`；`AdwTabView` 管理标签与关闭确认。
- `vte4::Terminal::spawn_async()` 直接创建 PTY 并启动子进程；不要自己用 `portable-pty` 再喂给 VTE。
- `Terminal::watch_child()` 拿退出状态；`child-exited` 后按配置关闭标签或保留。
- 单实例策略：**每个进程一个窗口**（`GtkApplicationFlags::NON_UNIQUE`），符合终端直觉；需要「在当前窗口新标签」时用 `--tab`（P1）。
- CLI：`terminal [-e CMD...] [--working-directory DIR] [--title TITLE]`。

### 4.2 配置

`~/.config/yimi/terminal/config.toml`（appkit `Config` 会包在 `[config]` 表下）：

```toml
schema_version = 1

[config.font]
family = "Monospace"
size = 12.0
use_system_monospace = false

[config.window]
columns = 100
rows = 30
padding = 8

[config.scrollback]
lines = 10000

[config.cursor]
shape = "block"   # block | ibeam | underline
blink = true

[config.colors]
foreground = "#e6e6e6"
background = "#17181c"
cursor = "#8ab4f8"
palette = ["#1d1f21", "#cc6666", "#b5bd68", "#f0c674", "#81a2be", "#b294bb", "#8abeb7", "#c5c8c6",
           "#666666", "#d54e53", "#b9ca4a", "#e7c547", "#7aa6da", "#c397d8", "#70c0b1", "#eaeaea"]

[config.behavior]
shell = ""            # 空 = 用户默认 shell
keep_open_on_exit = false
copy_on_select = false
```

- 启动目录：默认 `$HOME`；`--working-directory DIR` 覆盖。
- 读取失败时用内置默认值并记日志，不弹错误阻断启动。
- 配置热重载 P1（`notify` 监听）。
- 旧 schema 用 `schema_version` 字段迁移；未知字段忽略。

### 4.3 交互与快捷键

| 快捷键 | 行为 |
| --- | --- |
| `Ctrl+Shift+T` | 新建标签 |
| `Ctrl+Shift+W` | 关闭标签 |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | 切换标签 |
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | 复制/粘贴 |
| `Ctrl+Shift+F` | 查找 |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | 放大/缩小/重置字号 |
| `Ctrl+Shift+Q` | 退出 |
| `Shift+PageUp/PageDown` | 滚动 |
| `Ctrl+Click` | 打开 URL |

- 复制粘贴用 VTE 内置；`Ctrl+C` 必须留给 SIGINT，不能抢。
- 选中即复制默认关闭，避免和鼠标选择冲突。
- URL 用 `vte_terminal_check_match_at` / 正则匹配，`gio::AppInfo::launch_default_for_uri` 打开；打开前确认（P1）。

### 4.4 Shell 集成

- **OSC 7**：当前目录 → 标签标题、新建标签的 cwd、窗口副标题。
- **OSC 133**：命令开始/结束标记 → 退出码、通知、命令跳转（P1）。
- **OSC 0/2**：窗口/标签标题。
- **OSC 52**：剪贴板读写，默认允许写、读取需确认（P1）。
- 不修改用户 shell 配置；需要 shell 集成时提供 `yimi-shell-integration.sh`，由用户显式 source。仓库里的脚本是 `apps/native/yimi-terminal/shell/yimi-shell-integration.sh`，只发 OSC 7（当前目录），bash/zsh 都支持；没有它时新标签靠 `/proc/<pid>/cwd` 兜底。

### 4.5 输入法

- 不设置 `GTK_IM_MODULE=fcitx`；GTK4 走 `text-input-v3`，fcitx5 前端 `wayland_v2`。
- 验收必须实际输入中文：`fcitx5-remote -n` 为 `pinyin`，在终端里输入「中文测试」。
- VTE 的 IME 光标定位要跟随光标；如不跟随，记录为已知问题，不阻塞 MVP。

### 4.6 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | 窗口/控件 | MIT |
| `libadwaita` | Adw 窗口/标签 | MIT |
| `vte4` | 终端控件/PTY | MIT（绑定），VTE LGPL-2.1+ |
| `yimi-appkit` | 应用骨架/主题 | MIT |
| `yimi-platform` | XDG/日志/spawn | MIT |
| `toml`/`serde` | 配置 | MIT/Apache |

系统包：`libvte-2.91-gtk4-dev`、`libadwaita-1-dev`（见总计划 §8.1）。

## 5. 功能范围

### MVP

- 单窗口、单标签、真实 shell、PTY 尺寸随窗口变化。
- 字体/字号/配色/滚动行数配置。
- 复制/粘贴、清屏、退出状态。
- 中文输入。
- 标签页。
- 安装/`.mapp`。

### P1

- 分屏（水平/垂直）。
- 查找条、URL 打开、OSC 7/133。
- 配置热重载、标签恢复。
- 鼠标选择即复制、右键菜单（复制/粘贴/打开链接）。
- 通知：长命令结束（OSC 133）。

### P2

- 多窗口/`--tab`、会话恢复。
- 主题导入（iTerm/GNOME Terminal 配色）。
- 无障碍与高对比度。
- 六宫格图像（如果 VTE 支持且真机验证）。

## 6. 里程碑

### M0：最小闭环（3–5 天）——基本完成

- [x] `apps/native` workspace + `yimi-appkit` 可用。
- [x] `terminal` 空窗口，app_id `terminal`。
- [x] `vte4::Terminal` 启动 `$SHELL`，可输入、可 resize、可退出。
- [x] 日志与配置目录就位。
- **验收**：在 niri 里打开，跑 `ls`、`vim`、`htop`，输入中文，关闭窗口无僵尸进程。
  （已实测 PTY/`stty size`/普通 shell/`-e`/退出回收；中文输入与 vim/htop 交互仍需人工验收。）

### M1：日常可用（1–1.5 周）——部分完成

- [x] 标签页（新建/关闭/切换/标题；AT-SPI 实测新建）。
- [x] 配置文件（字体、颜色、滚动、shell；自动生成默认 TOML）。
- [x] 复制/粘贴、字号缩放、清屏（动作已接入，实际剪贴板/快捷键待人工验收）。
- [x] 查找条（`Ctrl+Shift+F`；窗口级，Ctrl+Shift+F 打开、Enter/Shift+Enter 跳转、Esc 关闭；快捷键待人工验收）。
- [x] 退出码/子进程回收（`-e sh -c 'sleep 1'` 后窗口关闭、无僵尸）。
- **验收**：连续用一天替代 Alacritty；10 个标签不崩；`ssh` 可用。

### M2：补齐（3–5 天）

- [ ] 分屏。
- [x] OSC 7（可选 shell 集成脚本 + `/proc/<pid>/cwd` 兜底）、URL 打开（`Ctrl+Click`）、右键菜单。
- [ ] OSC 133（VTE 0.80 没有公开 API，暂缓）。
- [ ] 配置热重载、标签恢复。
- **验收**：cwd 跟随、命令结束通知、链接可打开。

### M3：打磨与打包（2–3 天）——部分完成

- [ ] 性能：冷启动 <300ms、RSS <80MB、空闲 CPU 0%（未测）。
- [x] `.mapp`（`/Applications/Terminal.mapp`）、图标、`--version`。
- [x] 默认终端切换说明（niri `Mod+T`、Dock、原生 Search、`x-terminal-emulator`）。
- [x] 文档与已知问题。
- **验收**：用户用 Yimi Terminal 作为默认终端一周。

## 7. 测试计划

- 单元：配置解析/默认值/迁移；快捷键映射；标题清洗（控制字符）。
- 集成：PTY 启动 `printf`/`sh -c 'exit 7'`，检查输出与退出码；resize 后 `stty size`。
- GUI：`vim` 编辑保存、`htop` 交互、`ssh`、中文输入、复制粘贴、10 标签。
- 性能：`/usr/bin/time -v` 冷启动；`ps -o rss`；空闲 60s 的 CPU。
- 回归：`cargo fmt --check`、`cargo clippy -- -D warnings`、`cargo test`。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| `vte4` crate 与 GTK4 0.11 版本不匹配 | 先做 30 分钟 spike；不行就用 `vte4` 对应版本或降 GTK 绑定 |
| fcitx5 在 VTE 里光标不跟随 | 记录已知问题；必要时用 `text-input-v3` 调试；不设 `GTK_IM_MODULE` |
| VTE 在 VM 的 llvmpipe 上慢 | 用 `GSK_RENDERER=cairo` 对比；真机复测 |
| 滚动缓冲吃内存 | 默认 10k 行；可配置；压测 1M 行 |
| Wayland 剪贴板/主选择区差异 | 用 VTE 内置 + GTK 剪贴板；不自己调 `wl-copy` |
| 分屏复杂度 | 放 P1；MVP 不做 |
| 退出后僵尸进程 | `watch_child` + 后台 `wait()`；测试 `ps` |

**备选**：如果 VTE4 在 GTK4 下不可用（极小概率），可临时安装其他终端并重新评估；不要再把 Alacritty 作为默认，也不要用 WebView。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认 `libvte-2.91-gtk4-dev` 已装。
2. 建 `apps/native/Cargo.toml`（若 Wave 0 已建则直接用）和 `yimi-terminal` 成员。
3. 写 `main.rs`：`YimiApp` + 空窗口，确认 `niri msg windows` 里 app_id 为 `terminal`。
4. 加 `vte4`，在窗口里放 `Terminal`，`spawn_async($SHELL)`。
5. 处理 resize：`Terminal::set_size` 由 GTK 分配自动完成；验证 `stty size`。
6. 加标签页；每页独立 terminal。
7. 加配置模型与默认 TOML；启动时应用字体/颜色/滚动。
8. 加复制/粘贴/缩放/查找。
9. 写 PTY 集成测试与配置单测。
10. 打包 `.mapp`、`--version`、性能打点；更新本分册。

## 10. 参考

- VTE 文档：<https://gitlab.gnome.org/GNOME/vte>
- `vte4` crate：<https://docs.rs/vte4>
- libadwaita `AdwTabView`：<https://gnome.pages.gitlab.gnome.org/libadwaita/doc/1-latest/class.TabView.html>
- 现有 Tauri 终端原型（仅 UX）：`apps/desktop/src/apps/terminal/`
- [x] 默认终端切换：niri/Dock/Search/`x-terminal-emulator` 已指向 `/Applications/Terminal.mapp/bin/terminal`；Alacritty 已移除。


## 11. 已知问题（2026-11-14）

- VTE 0.78 起 `window_title()` / `current_directory_uri()` 被标记 deprecated，但仍可用；代码用 `#[allow(deprecated)]` 包住。后续用 OSC 7/133 自己解析，不依赖这两个 API。
- `behavior.copy_on_select` 已用 `selection-changed` 实现（选中即复制，默认关闭）。
- 分屏、配置热重载、标签恢复都还没做。
- URL 识别用 PCRE2 正则 + `check_match_at`，OSC 8 超链接用 `check_hyperlink_at`；右键菜单是终端级 `ctx.*` 动作组。
- 查找条是窗口级而不是每个标签一份；切换标签时会沿用当前查找词。
- 关闭运行中标签的确认弹窗已接入 `AdwTabView::close-page`，快捷键 `Ctrl+Shift+W` 的确认流程待人工验收。
- 中文输入尚未实际验收；终端没有设置 `GTK_IM_MODULE`，走 GTK4 text-input-v3。
- [x] 默认终端切换：niri `Mod+T`、Dock「终端」、原生 Search 的终端命令与 `x-terminal-emulator` 已指向 `/Applications/Terminal.mapp/bin/terminal`；Alacritty 已移除。
