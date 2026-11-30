# Yimi 原生应用开发总计划

> **2026-11-29 更新**：桌面改用 **Noctalia Shell + Umbriel**；应用开发迁到 **`Yimi-apps`**；Tauri 应用 UI 从 Semi 改为 **TDesign**；Launchpad 只消费 Applications 里的 `.iapp`/`.mapp`，不兼容 deb/rpm、未解包 AppImage、`.desktop`。详见 [2026-11-29 重组决策](reorg-2026-11-29.md)。
>
> 状态：计划，范围已确认（2026-11-14）
> 更新：2026-11-14
> 适用阶段：阶段 4（自有应用替代）→ 阶段 6（移除 KDE）
> 关联：[自有应用替代与 KDE 移除](native-apps-and-kde-migration.md) · [原生 Shell 计划](native-shell-plan.md) · [Launchpad 与应用包](launchpad-and-app-bundles.md)
> 应用分册：[docs/apps/](apps/README.md)

## 0. 结论（先看这段）

1. **10 个已点名应用全部建议自研**；其中 **8 个原生 GTK4**，**2 个 Tauri**：
   - 原生 GTK4：Terminal、Files、System Monitor、Archive、Screenshot、Calculator、Video、Music。
   - Tauri：**Settings（保留现有 Tauri 应用，扩模块）**、**Mail（HTML 邮件是核心内容）**。
2. 第一波不按点名顺序，按「日常阻塞 + 替代 KDE + 成本」排序：
   **Terminal → Files → Screenshot → Archive → Settings 扩展**。Settings 已有可用版本，与前三项并行推进。
3. 第二波：Calculator、System Monitor、Text Editor、Image Viewer。
4. 第三波：Video、Music、Calendar、PDF/Docs、Notes、Software Center、Clock/Weather、录屏/取色/磁盘等工具。
5. 第四波：Mail（最后，6–10 周）、Camera、Audio Recorder、Log/Font/Character Viewer、Dictionary、Feeds。
6. 开工前先做 **Wave 0 共享层**：`yimi-appkit`、`yimi-platform`、`yimi-calc`、`yimi-fsearch`、`yimi-capture`、`yimi-archive-core`，否则每个应用都会重复造轮子。
7. **Tauri 只用于「HTML 就是内容」或「已有 Tauri 资产」**：Settings、Mail、PDF/Docs、Software Center、Notes、Weather、Feeds。终端、文件管理器、截图、视频、音乐一律原生。
8. 不自研：浏览器（Firefox）、Office（LibreOffice）、聊天、密码管理器（KeePassXC）、图像编辑（GIMP）、视频编辑、地图、分区/驱动管理、下载管理器、远程桌面/虚拟机、磁盘工具/扫描仪/电子书阅读器。

## 1. 背景与约束

### 1.1 已有资产

- `shell/` 是原生 GTK4 Shell，已跑通 Panel/Dock/Launchpad/Search/Installer；`shell-core` 不依赖 GTK。
- `apps/settings` 是已可用的 Tauri 设置应用：关于、输入法、应用（AppImage 导入/更新/卸载/沙箱/文件访问/网络）、安全（信任公钥）、会话、外观。
- `apps/desktop/src/apps/` 是 Files/Terminal/Editor/Monitor/Settings 的 **UX 参考**，数据全部是模拟的，不能复用其实现。
- `packages/calculator`、`packages/calendar` 是 React 包，只有交互与算法参考价值。
- `crates/desktop-index` 已提供应用扫描、规范 ID、启动、`.iapp` 沙箱；`crates/appimport` 提供 AppImage 导入/更新。
- `shell-core` 已有：`search::evaluate`（计算器）、`search::search_files`（有界文件搜索）、`sysinfo`（系统信息）、`compositor::NiriClient`、`indicators`、`apps`。

### 1.2 本机环境（2026-11-14 实测）

| 项 | 状态 |
| --- | --- |
| 系统 | Debian 13.7 trixie，KDE Plasma 6.3.6 仍保留为回退 |
| 显示 | niri 26.04，VMware SVGA II，**无硬件加速** |
| GTK | 4.18.6（dev 已装），`gtk4-layer-shell` 1.0.4 |
| libadwaita | 运行时 1.7.6 + dev 1.7.6 已装（Wave 0 系统 pkg-config 构建通过） |
| VTE | `libvte-2.91-gtk4-dev` 0.80.1 已装（Wave 1 备用） |
| GtkSourceView | `libgtksourceview-5-dev` 5.16.0 已装（Wave 2 备用） |
| GStreamer | 运行时 1.26.2 已装；dev 未装；`gstreamer1.0-gtk4`（gtk4paintablesink）候选 0.13.5 |
| libarchive | `libarchive-dev` 3.7.4 已装；`yimi-archive-core` 已切到 libarchive 后端 |
| glycin | `libglycin-gtk4-1-dev` 候选 1.2.1 |
| Rust | 1.99.1 |
| 现有替代应用 | Nautilus、Alacritty、Ark、Spectacle、Kate、Gwenview、Okular、Firefox、LibreOffice 可用作过渡 |
| 缺失 | mpv、Thunderbird、grim/slurp、wf-recorder 未装 |

**结论：** 开发前需要用户在自己的终端执行一次 `sudo apt install`（见 §8.1）。Agent 不能非交互装系统包。

### 1.3 许可边界

项目是 **MIT**。引入依赖前必须确认分发义务：

| 依赖 | 许可 | 结论 |
| --- | --- | --- |
| GTK4 / libadwaita | LGPL-2.1+ | 动态链接可用 |
| VTE | LGPL-2.1+ | 可用 |
| GtkSourceView | LGPL-2.1+ | 可用 |
| GStreamer | LGPL-2.1+ | 可用；注意个别插件许可 |
| libarchive | BSD-2-Clause | 可用 |
| glycin | LGPL-2.1+（以实际包为准） | 可用，打包时复核 |
| Poppler | **GPL-2.0+** | **不要链接进 MIT 应用**；PDF 用 PDF.js / pdfium |
| libmpv / mpv | **GPL-2.0+**（默认构建） | **不要链接**；视频用 GStreamer |
| PDF.js | Apache-2.0 | 可用 |
| pdfium | BSD-3-Clause | 可用，但打包体积大 |
| Rust 生态常用 crate | MIT / Apache-2.0 | 逐个复核 |

> 这不是法律意见。真正分发镜像前，按 [CLAUDE.md](../CLAUDE.md) 的要求做一次依赖许可审计。

### 1.4 与 Shell 的边界

- 应用**不 import** `shell/yimi-shell` 的 GTK 代码，也不认识 niri 专有类型。
- 需要合成器能力（截图、取色、窗口列表）时，走 `shell-core` 的 `CompositorClient` 或新的 `yimi-capture` 适配层；niri 调用只出现在 adapter。
- 应用不依赖 KIO、Baloo、KParts、Konsole、Dolphin、KCM。
- 应用不绘制 Shell 的 Panel/Dock；截图/取色是例外，它们是用户主动打开的 layer-shell overlay。

## 2. 原生 GTK4 还是 Tauri

### 2.1 判定规则

| 维度 | 原生 GTK4 更合适 | Tauri 更合适 |
| --- | --- | --- |
| 启动/延迟 | 终端、计算器、截图、文件操作 | 不敏感的后台/低频应用 |
| 内存 | 常驻或频繁打开 | 偶尔打开、可接受 200–400MB |
| 系统能力 | PTY、GPU/视频、音频、文件、layer-shell、像素操作 | 表单、列表、HTML 内容 |
| 内容形态 | 原生控件/画布 | **HTML 就是内容**（邮件、PDF、富文本） |
| UI 复杂度 | 中等，需要精细控制 | 高，React/Semi 迭代快 |
| 现有资产 | 新写 | 已有 Tauri 代码可复用 |
| 视觉一致性 | 需要写 `yimi.css` 映射 Semi token | Semi 直接可用 |

**一句话规则：** 核心内容是 HTML，或已有成熟 Tauri 代码 → Tauri；其余 → 原生 GTK4。**Shell、终端、文件管理器、截图、视频永远不用 Tauri。**

### 2.2 结论表

| 应用 | 推荐 | 理由 |
| --- | --- | --- |
| Settings | **Tauri（保留）** | 已有 6 个页签、26 个 command、完整 AppImage 生命周期；低频应用；重写收益低 |
| Terminal | **原生 GTK4 + VTE4** | PTY、IME、选中、滚动缓冲、渲染都在 VTE；WebView 终端是死路 |
| Files | **原生 GTK4 + GIO** | 拖放、挂载、缩略图、回收站、权限；WebView 文件管理器不可维护 |
| System Monitor | **原生 GTK4** | 低开销、`/proc` 采样、常驻图表；WebView 只会更重 |
| Archive | **原生 GTK4 + libarchive** | 薄 UI + 后端库；无需 WebView |
| Screenshot | **原生 GTK4 + layer-shell** | 区域选择、键盘独占、像素级编辑；Tauri 的 layer-shell 适配太脆 |
| Calculator | **原生 GTK4** | 启动必须 <150ms；Tauri 冷启动 1–2s 不可接受 |
| Video | **原生 GTK4 + GStreamer** | 硬解、字幕、音轨、色彩；HTML5 video 编解码受限 |
| Music | **原生 GTK4 + GStreamer** | 媒体库、MPRIS、无缝播放；WebView 无收益 |
| Mail | **Tauri + Rust 后端** | HTML 邮件就是内容；WebKit 渲染最合适；后端仍是 Rust |
| Text Editor | 原生 GTK4 + GtkSourceView 5 | 语法高亮、大文件、编码 |
| Image Viewer | 原生 GTK4 + glycin | 解码在沙箱 loader，格式覆盖好 |
| PDF/Docs | **Tauri + PDF.js** | 避开 GPL 的 Poppler；PDF.js 成熟 |
| Calendar | 原生 GTK4 | 月历/列表原生控件足够 |
| Notes | Tauri 或原生 | 富文本/Markdown 渲染偏 Web；纯文本则原生 |
| Software Center | Tauri（复用 Settings 应用页） | 内容型 UI + 已有 AppImage 后端 |

### 2.3 为什么 Settings 不重写

- 现有 Tauri 设置已经能完成日常设置：输入法、AppImage 应用管理、安全、会话、外观。
- 它**不是 Shell**，不参与常驻进程；偶尔打开，1–2s 启动和 300MB 内存可以接受。
- 真正缺的是 **KDE 系统设置的模块**：显示、声音、网络、蓝牙、电源、用户、日期时间、区域语言、默认应用、快捷键。
- 这些模块的难点是后端（NetworkManager、BlueZ、PipeWire、logind、polkit），不是 UI。先把后端抽成 `yimi-settings-core`，Tauri 前端继续用；将来若要原生 UI，只换前端。
- **重写触发条件**（满足任一才评估原生版）：
  1. 真机冷启动 > 2.5s，或常驻内存 > 500MB；
  2. 需要 GTK4 才能做的系统集成（例如嵌入原生控件）；
  3. Tauri/WebKitGTK 在 Debian 14 不可用或安全更新中断。

### 2.4 为什么 Mail 用 Tauri

- 邮件正文是 HTML，WebKit 是最合适的渲染器；用 GTK4 也要嵌 WebKitGTK，胶水更多。
- Tauri 的 Rust 后端可以直接做 IMAP/SMTP/MIME/存储，前端只负责列表、阅读、撰写。
- 安全设计必须做：后端 `ammonia` 清洗 + 前端 sandbox iframe + CSP + 默认阻止远程图片。
- 原生替代方案是 GTK4 + WebKitGTK 消息视图，功能等价但开发更慢；不推荐先做。

### 2.5 为什么 Video/Music 不用 Tauri

- HTML5 `<video>` 依赖 WebKit 的编解码栈，MKV/ASS 字幕/多音轨/硬解都不可控。
- GStreamer 的 `playbin3` + `gtk4paintablesink` 是 GTK4 原生路径，硬解走 VA-API，字幕走 `subtitleoverlay`。
- 音乐还涉及 MPRIS、媒体键、无缝播放、媒体库扫描，原生更直接。

## 3. 应用清单

### 3.1 已点名（10 个，全部建议自研）

| # | 应用 | 替代对象 | 推荐技术 | 优先级 | 预估 | 说明 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | [Yimi Settings](apps/settings.md) | KDE 系统设置 | Tauri（保留） | P0 | 4–6 周 | 已有基础，补模块 |
| 2 | [Yimi Terminal](apps/terminal.md) | Konsole / Alacritty | 原生 GTK4 + VTE4 | P0 | 2–3 周 | 第一个新应用 |
| 3 | [Yimi Files](apps/files.md) | Dolphin / Nautilus | 原生 GTK4 + GIO | P0 | 4–6 周 | 工作量最大 |
| 4 | [Yimi Monitor](apps/system-monitor.md) | Plasma System Monitor | 原生 GTK4 | P1 | 1.5–2 周 | `/proc` 采样 |
| 5 | [Yimi Archive](apps/archive.md) | Ark | 原生 GTK4 + libarchive | P0 | 1.5–2 周 | 薄 UI |
| 6 | [Yimi Screenshot](apps/screenshot.md) | Spectacle | 原生 GTK4 + capture | P0 | 2–3 周 | niri 已有截图 UI |
| 7 | [Yimi Calculator](apps/calculator.md) | KCalc | 原生 GTK4 | P1 | 3–5 天 | 复用 Search 解析器 |
| 8 | [Yimi Video](apps/video.md) | Haruna / VLC | 原生 GTK4 + GStreamer | P2 | 3–4 周 | 硬解/字幕 |
| 9 | [Yimi Music](apps/music.md) | Elisa | 原生 GTK4 + GStreamer | P2 | 3–4 周 | 媒体库/MPRIS |
| 10 | [Yimi Mail](apps/mail.md) | KMail / Thunderbird | **Tauri** | P3 | 6–10 周 | 最后做 |

> 预估是「单人、含测试、打包、一次真实 GUI 验收」的工作量；不含真机性能调优。VM 上会偏慢。

### 3.2 建议补充（已确认全部开发）

用户在 2026-11-14 确认全部纳入；分册已写，直接按链接开工。

| # | 应用 | 为什么需要 | 推荐技术 | 优先级 | 预估 |
| --- | --- | --- | --- | --- | --- |
| 11 | [Yimi Text Editor](apps/text-editor.md) | Kate 的替代，看配置/写脚本每天用 | 原生 GTK4 + GtkSourceView 5 | P1 | 2–3 周 |
| 12 | [Yimi Image Viewer](apps/image-viewer.md) | Gwenview 的替代，截图/看图高频 | 原生 GTK4 + glycin | P1 | 1–2 周 |
| 13 | [Yimi PDF/Docs](apps/pdf-docs.md) | Okular 的替代；许可上不能用 Poppler | **Tauri + PDF.js** | P2 | 3–4 周 |
| 14 | [Yimi Calendar](apps/calendar.md) | 已有 React 月历原型；接本地 ICS | 原生 GTK4 + SQLite/ICS | P2 | 2–3 周 |
| 15 | [Yimi Software Center](apps/software-center.md) | Discover 的替代；复用 Settings 应用页 | Tauri | P2 | 3–4 周 |
| 16 | [Yimi Screen Recorder](apps/screen-recorder.md) | 录屏/演示；niri `casts` 可作后端 | 原生 GTK4 + 录制后端 | P2 | 1–2 周 |
| 17 | [Yimi Color Picker](apps/color-picker.md) | 取色是设计/开发高频小工具 | 原生 GTK4 + layer-shell | P2 | 3–5 天 |
| 18 | [Yimi Disk Usage](apps/disk-usage.md) | 找大文件/清磁盘 | 原生 GTK4 | P2 | 1 周 |
| 19 | [Yimi Notes](apps/notes.md) | 快速笔记/Markdown | Tauri + Markdown | P3 | 2–3 周 |
| 20 | [Yimi Clock](apps/clock.md) | 闹钟/计时器/秒表 | 原生 GTK4 | P3 | 3–5 天 |
| 21 | [Yimi Weather](apps/weather.md) | 桌面天气 | Tauri + Open-Meteo | P3 | 1 周 |
| 22 | [Yimi Camera](apps/camera.md) | 视频会议前拍照/录像 | 原生 GTK4 + GStreamer | P3 | 1–2 周 |
| 23 | [Yimi Audio Recorder](apps/audio-recorder.md) | 录音/播客 | 原生 GTK4 + GStreamer | P3 | 1–2 周 |
| 24 | [Yimi Log Viewer](apps/log-viewer.md) | 看 journal/日志 | 原生 GTK4 | P3 | 3–5 天 |
| 25 | [Yimi Font Viewer](apps/font-viewer.md) | 字体预览/安装 | 原生 GTK4 | P3 | 2–3 天 |
| 26 | [Yimi Character Map](apps/character-map.md) | 特殊字符/emoji | 原生 GTK4 | P3 | 2–3 天 |
| 27 | [Yimi Dictionary](apps/dictionary.md) | 离线词典 | 原生 GTK4 | P4 | 1 周 |
| 28 | [Yimi Feeds（RSS/播客）](apps/rss-podcast.md) | 订阅阅读 | Tauri + Rust 后端 | P4 | 2–3 周 |

### 3.3 不建议自研

| 领域 | 用什么 | 原因 |
| --- | --- | --- |
| 浏览器 | Firefox | 引擎工程量不可行；Chromium/Firefox 都是战略依赖 |
| Office | LibreOffice | 格式兼容是十年工程 |
| 聊天 | 现有 Matrix/Telegram/Signal 客户端 | 协议与加密不该重写 |
| 密码管理器 | KeePassXC | 安全审计成本高 |
| 图像编辑 | GIMP / Krita | 专业工具 |
| 视频编辑 | Kdenlive | 专业工具 |
| 地图 | 网页地图 | 数据/瓦片授权 |
| 分区/驱动/防火墙 | `gnome-disks` / `fwupd` / `ufw` 前端 | 高风险，系统组件已有 |
| 下载管理器 | 浏览器内置下载 | 不做 |
| 远程桌面/虚拟机 | Remmina / virt-manager | 不做 |
| 磁盘工具/扫描仪/电子书 | `gnome-disks` / `simple-scan` / Calibre | 现有工具足够 |
| 游戏/模拟器 | Steam / RetroArch | 不做 |

### 3.4 属于 Shell 而不是独立应用

以下不要为了「应用数量」拆成 app：

- 剪贴板历史、通知中心、音量混音器、媒体控制、电源菜单：属于 Shell / 控制中心。
- 显示器/网络/蓝牙/电源/用户/日期时间：属于 Settings 模块。
- 文件搜索：属于 Search + Files 的共享 `yimi-fsearch`。
- 计算器：Search 里的 `= ` 与 Calculator 共用 `yimi-calc`，但 Calculator 仍是独立窗口应用。

## 4. 优先级

### 4.1 排序原则

1. **日常阻塞**：没有它就没法在 Yimi 会话里工作一天。
2. **替代 KDE 的必要性**：越接近「移除 Dolphin/Konsole/Spectacle/Ark」越优先。
3. **成本与风险**：先做 2–3 周能验收的，避免一上来被 Files/Mail 拖住。
4. **复用**：能复用 `shell-core` / `desktop-index` / Settings 后端的优先。
5. **用户价值**：高频 > 偶尔 > 锦上添花。

### 4.2 排名

| 排名 | 应用 | 波次 | 预估 | 关键依赖 | 为什么在这个位置 |
| --- | --- | --- | --- | --- | --- |
| 1 | Terminal | Wave 1 | 2–3 周 | VTE4、appkit | 最快形成「能用」的正反馈；验证 IME/PTY |
| 2 | Files | Wave 1 | 4–6 周 | GIO、fsearch、appkit | 日常最阻塞；Dolphin 替代的核心 |
| 3 | Screenshot | Wave 1 | 2–3 周 | capture、layer-shell | 高频、KDE 替代明确；niri 已有截图 UI |
| 4 | Archive | Wave 1 | 1.5–2 周 | libarchive | 成本低；Ark 替代 |
| 5 | Settings 扩展 | Wave 1（并行） | 4–6 周 | settings-core | 已有基础；不阻塞其他应用 |
| 6 | Calculator | Wave 2 | 3–5 天 | yimi-calc | 成本最低；补齐 KCalc |
| 7 | System Monitor | Wave 2 | 1.5–2 周 | `/proc` | 日常诊断；KDE 监视器替代 |
| 8 | Text Editor | Wave 2 | 2–3 周 | GtkSourceView | Kate 替代；高频 |
| 9 | Image Viewer | Wave 2 | 1–2 周 | glycin | Gwenview 替代；高频 |
| 10 | Video | Wave 3 | 3–4 周 | GStreamer | 体验型；有 mpv/VLC 过渡 |
| 11 | Music | Wave 3 | 3–4 周 | GStreamer、MPRIS | 体验型；Elisa 可过渡 |
| 12 | Calendar | Wave 3 | 2–3 周 | ICS/本地存储 | 已有原型；非阻塞 |
| 13 | PDF/Docs | Wave 3 | 3–4 周 | PDF.js、Tauri | Okular 替代；许可绕行 |
| 14 | Notes | Wave 3 | 2–3 周 | Tauri + Markdown | 锦上添花 |
| 15 | Software Center | Wave 3 | 3–4 周 | Settings 后端 | Discover 替代；可后置 |
| 16 | Screen Recorder | Wave 3 | 1–2 周 | wf-recorder/portal | 小而实用 |
| 17 | Color Picker | Wave 3 | 3–5 天 | niri pick-color | 小而实用 |
| 18 | Disk Usage | Wave 3 | 1 周 | 自研扫描器 | 小而实用 |
| 19 | Clock/Weather | Wave 3 | 1–1.5 周 | 原生/API | 锦上添花 |
| 20 | Mail | Wave 4 | 6–10 周 | IMAP/SMTP/WebView | 最大工程；不阻塞 KDE 移除 |
| 21 | Camera/Audio/Log/Font/Char | Wave 4 | 3–5 周合计 | PipeWire/GStreamer | 长尾工具 |
| 22 | Dictionary/Feeds | P4 | 1–3 周 | Rust/DB | 已选，排最后 |

### 4.3 波次与并行

**Wave 0：共享层（1–2 周，一个对话）**

- `apps/native/` Cargo workspace 与 `yimi-appkit`。
- `crates/platform`、`crates/calc`、`crates/fsearch`、`crates/capture`、`crates/archive-core`。
- 从 `shell-core` 抽出 `evaluate` / `search_files`，Shell 改为依赖新 crate。
- `.desktop` 模板、安装脚本、日志/配置约定、CI 检查（fmt/clippy/test）。
- 依赖安装清单交给用户执行 sudo。

**Gate A（Wave 0 出口）**：`yimi-appkit` 能跑一个空白窗口；5 个共享 crate 有单测；Shell 回归通过。

**Wave 1：日常最小集（6–9 周，4–5 个对话并行）**

| 对话 | 应用 | 说明 |
| --- | --- | --- |
| A | Terminal | 先做 M0，尽快能日常用 |
| B | Files | 先做 M0 浏览/打开，再做操作 |
| C | Screenshot | 先包 niri 截图 UI，再做编辑 |
| D | Archive | 独立，依赖少 |
| E | Settings 扩展 | Tauri，补系统模块 |

**Gate B（Wave 1 出口）**：在 Yimi 会话里连续用一天，不需要 Dolphin、Konsole、Spectacle、Ark；Settings 能完成显示/声音/网络/电源的基本配置。

**Wave 2：日常工具（5–7 周，3–4 个对话并行）**

- Calculator（可并到 Wave 1 末尾，成本极低）
- System Monitor
- Text Editor
- Image Viewer

**Gate C**：Calculator/Monitor/Editor/ImageViewer 可用；开始审计 KDE 应用依赖。

**Wave 3：体验补齐（8–12 周，按对话容量并行）**

- Video、Music、Calendar、PDF/Docs、Notes、Software Center、Screen Recorder、Color Picker、Disk Usage、Clock、Weather。

**Gate D**：媒体/文档/日历/工具可用；Mail 进入 Wave 4。

**Wave 4：长线（8–12 周）**

- Mail（单独一个对话，6–10 周）。
- Camera、Audio Recorder、Log Viewer、Font Viewer、Character Map、Dictionary、Feeds 作为长尾，谁有空谁做。

**Gate E**：Mail 达到日常可用；进入阶段 6 的 KDE 移除审计。

### 4.4 为什么不是用户给的顺序

用户给的顺序是：设置、终端、系统监视器、压缩、截图、计算器、文件夹、视频、音乐、邮件。

调整理由：

- **Settings 已经有可用版本**，剩下的是模块扩展，不需要排在第一位从零做；它可以并行。
- **Terminal 和 Files 是「能不能离开 KDE 工作一天」的硬条件**，必须最前。
- **System Monitor 和 Calculator 使用频率低于 Terminal/Files/Screenshot**，放第二波；Calculator 成本极低，可以提前插队。
- **Video/Music/Mail 是内容型应用**，有 mpv/VLC/Thunderbird 过渡，不阻塞 KDE 移除；Mail 尤其大，先做会拖住整个计划。
- **Archive/Screenshot 成本低、替代对象明确**，放在第一波尾部快速补齐。

### 4.5 如果只能开一个对话

按 **Terminal → Files → Screenshot → Archive → Settings → Calculator → Monitor → Editor → Image Viewer** 串行。Terminal 先建立 appkit 和验收流程，Files 紧接着做。

## 5. 共享基础设施（Wave 0）

> Wave 0 的独立开工分册见 [apps/wave-0-foundation.md](apps/wave-0-foundation.md)。

### 5.1 工作区与目录

根目录**暂不建立** Cargo workspace（`shell/` 是独立 workspace）。新增：

```
apps/native/
  Cargo.toml              # 新的 Cargo workspace，只放原生 GTK 应用
  appkit/                 # yimi-appkit：GTK4 应用骨架与主题
  yimi-terminal/
  yimi-files/
  yimi-monitor/
  yimi-archive/
  yimi-screenshot/
  yimi-calculator/
  yimi-video/
  yimi-music/
  yimi-editor/
  yimi-images/
  yimi-calendar/
  yimi-recorder/
  yimi-color/
  yimi-disk-usage/
  yimi-camera/
  yimi-audio-recorder/
  yimi-logs/
  yimi-fonts/
  yimi-charmap/
  yimi-clock/
  yimi-dictionary/
apps/                     # Tauri 应用
  settings/               # 已有
  mail/
  docs/
  software/
  notes/
  weather/
  feeds/
crates/
  platform/               # yimi-platform：无 GTK 的 XDG/配置/MPRIS/通知/keyring
  calc/                   # yimi-calc：表达式解析（从 shell-core 抽出）
  fsearch/                # yimi-fsearch：有界文件搜索（从 shell-core 抽出）
  capture/                # yimi-capture：niri/grim 截图与录屏适配，无 GTK
  archive/                # yimi-archive-core：libarchive 封装
  settings-core/          # yimi-settings-core：Settings 后端（无 Tauri/GTK）
  mail-core/              # yimi-mail-core：IMAP/SMTP/MIME/存储
  notes-core/             # yimi-notes-core：Markdown/存储/索引
  feeds-core/             # yimi-feeds-core：RSS/Atom/OPML/存储
  software-core/          # yimi-software-core：应用目录/更新聚合
```

约定：

- `apps/native` 的成员通过 `path = "../../crates/..."` 依赖共享 crate，也通过 `path = "../../shell/shell-core"` 使用 `CompositorClient`。
- `shell/` 不依赖 `apps/native`；依赖方向永远是 app → shared crate / shell-core。
- Tauri 应用（`apps/settings`、`apps/mail`、`apps/docs`、`apps/software`、`apps/notes`、`apps/weather`、`apps/feeds`）在 `src-tauri/Cargo.toml` 里用 path 依赖对应的 core crate。
- 不要为了「看起来统一」把 GTK 应用塞进 `shell/` workspace。

### 5.2 `yimi-appkit`（GTK4）

每个原生应用都重复的东西：

- `YimiApp` builder：`AdwApplication`、app_id、单实例、`--version`/`--help`、日志初始化。
- 主题：`yimi.css` 映射 Semi token（背景、卡片、圆角 8px、间距、强调色、深色）；`gtk-application-prefer-dark-theme`。
- 窗口：`AdwApplicationWindow` + `AdwToolbarView` + `AdwHeaderBar`；窄窗口/宽窗口断点。
- 通用组件：空状态、错误横幅、加载态、确认对话框、文件选择、关于对话框。
- 配置：`~/.config/yimi/<app>/config.toml` 的读写（原子写、schema 版本）。
- 日志：`tracing` + stderr + `~/.local/state/yimi/<app>/log`；`RUST_LOG`/`YIMI_LOG`。
- i18n：gettext（`gettext-rs`）初始化；MVP 可先中文硬编码，但接口留好。
- 测试辅助：临时 XDG 目录、fixture 路径。

**不要**把业务逻辑放进 appkit；它只做壳。

### 5.3 `yimi-platform`（无 GTK）

- XDG 目录：`config`/`state`/`cache`/`data`，测试可注入。
- 配置：TOML/JSON 原子写、权限 0600、schema 迁移。
- 进程：`spawn` + 后台 `wait()`（防僵尸）、`open`/`xdg-open`、`gio`。
- 通知：`org.freedesktop.Notifications`（zbus）。
- MPRIS：`org.mpris.MediaPlayer2`（zbus），Video/Music 用。
- keyring：Secret Service（Mail 用）。
- 剪贴板：优先 GTK API；需要 Wayland 后端时用 `wl-copy` 兜底。
- 日志与错误类型：统一 `Error`/`Result`，禁止 `unwrap()`。

### 5.4 共享逻辑抽取

| 新 crate | 来源 | 用途 | 注意 |
| --- | --- | --- | --- |
| `yimi-calc` | `shell-core::search::evaluate` | Search `= `、Calculator | 保持 API 与单测；增加函数/百分比 |
| `yimi-fsearch` | `shell-core::search::search_files` | Search、Files | 保留预算/深度/跳过目录；加取消 |
| `yimi-capture` | 新写 | Screenshot、Color Picker | niri `screenshot`/`pick-color` + grim 兜底 |
| `yimi-archive-core` | 新写 | Archive、Files 右键压缩 | 路径穿越防护、编码、密码 |
| `yimi-settings-core` | 从 `apps/settings/src-tauri` 抽 | Settings、未来原生设置 | 先抽只读查询，再抽写入 |
| `yimi-mail-core` | 新写 | Mail | IMAP/SMTP/MIME/SQLite |

抽取时**先加测试再改 Shell**，避免 Shell 回归。

### 5.5 应用约定

| 项 | 约定 |
| --- | --- |
| app_id | `<name>`（例：`terminal`）；安装标识不带 yimi 前缀 |
| 安装名 | `<Name>.mapp`、`bin/<name>`、`<name>.desktop`；源码 crate 可叫 `yimi-<name>` |
| 应用包 | `/Applications/<Name>.mapp`（系统）或 `~/Applications/<Name>.mapp`（用户） |
| 源码 | `apps/native/yimi-<name>/`（Tauri 例外：`apps/<name>/`） |
| 启动 | Launchpad/Search 通过 `Info.toml` 启动；`.desktop` 仅旧式兼容 |
| 配置 | `~/.config/yimi/<name>/config.toml` |
| 状态 | `~/.local/state/yimi/<name>/` |
| 缓存 | `~/.cache/yimi/<name>/` |
| 单实例 | `GtkApplication` 默认唯一；需要多窗口的应用用 `HANDLES_OPEN` |
| CLI | `--help`、`--version`、文件/URI 参数；无守护进程 |
| 错误 | 用户可见错误 + 日志；禁止 `unwrap()`/`expect()` 在 UI 路径 |
| 测试 | 核心逻辑单测；GUI 在 niri 里人工验收 |
| 格式 | `cargo fmt`、`cargo clippy -- -D warnings`、`cargo test` |
| 提交 | 一个应用一个分支 `feat/app-<name>`；共享 crate 改动单独 PR |

### 5.6 视觉与交互

> **2026-11-29**：Tauri 应用改用 **TDesign**；Semi token 只适用于冻结的 Tauri Shell。GTK 应用仍用 `yimi.css`。

- GTK 应用：结构用 libadwaita 的 `AdwToolbarView` / `AdwHeaderBar` / `AdwNavigationSplitView` / `AdwTabView`；颜色/圆角/间距用 `yimi.css` 覆盖，**不追求逐像素复刻**。
- Tauri 应用：用 `tdesign-react` / `tdesign-icons-react` 的组件与 token，深色主题用 TDesign 的 CSS 变量。
- 深色优先；浅色跟随系统（P2）。
- 图标用 `GtkIconTheme`，应用图标用 `desktop-index::resolve_icon` 或 bundle 图标。
- 快捷键：`Ctrl+W` 关闭、`Ctrl+Q` 退出、`F1` 帮助、应用内约定见各分册。
- 无障碍：设置 `accessible-label`，键盘可达，焦点可见。

### 5.7 性能预算

| 应用 | 冷启动 | 常驻 RSS | 空闲 CPU |
| --- | --- | --- | --- |
| Terminal | < 300ms | < 80MB | 0%（无输出时） |
| Files | < 500ms | < 120MB | < 1% |
| Settings（Tauri） | < 1.5s | < 350MB | 0% |
| Monitor | < 300ms | < 60MB | < 1%（1s 采样） |
| Archive | < 300ms | < 60MB | 0% |
| Screenshot | < 250ms | < 80MB | 0% |
| Calculator | < 150ms | < 30MB | 0% |
| Video | < 500ms | < 120MB + 解码 | 播放时按需 |
| Music | < 500ms | < 100MB | < 1% |
| Mail（Tauri） | < 1.5s | < 400MB | IDLE 时低 |

VM 无硬件加速，数字会偏差；真机复测后再收紧。

### 5.8 打包与安装

- 阶段 4 先用 `/usr/local/bin` + `session/apps/*.desktop` + `session/install-apps.sh`。
- 原生 Yimi 应用是**系统组件**，不打包成 `.mapp`；`.mapp`/`.iapp` 留给第三方/用户应用。
- 阶段 5 再考虑 deb（`yimi-terminal`、`yimi-files` 等），由 `install-system.sh` 或独立包安装。
- 图标放 `apps/native/<app>/data/icons/`，安装到 `/usr/share/icons/hicolor/...` 或 `~/.local/share/icons`。
- 每个应用提供 `--version`，安装脚本用它做升级检查。

### 5.9 测试与验收

- **单元测试**：解析器、路径校验、归档安全、`/proc` 解析、配置迁移、IMAP 解析（fixture）。
- **集成测试**：PTY 跑 `printf`；临时目录跑复制/移动/回收站；构造 zip/tar 恶意路径；用 fixture `/proc` 文本。
- **GUI 验收**：在真实 niri 会话里，用鼠标/键盘/IME 走一遍；截图留档。
- **性能**：`/usr/bin/time -v` 或启动打点；`ps`/`smem` 看 RSS；`top` 看空闲 CPU。
- **回归**：`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。

## 6. 交接规则（给不同对话）

每个应用分册都是**自包含**的。新对话按以下顺序开始：

1. 读 [CLAUDE.md](../CLAUDE.md)（项目总约束）。
2. 读本文件（总计划）和对应应用分册。
3. `git status` 确认工作树；从 `main`/当前集成分支开 `feat/app-<name>`。
4. 只改自己的 `apps/native/yimi-<name>/` 和必要的共享 crate；**不要顺手改别的应用**。
5. 共享 crate 的改动先提一个小 PR/commit，说明影响面；不要复制一份到应用里。
6. 先做 M0（能跑的最小闭环），再按 M1/M2/M3 推进；每完成一个里程碑更新分册的 checkbox 和「当前状态」。
7. 汇报必须区分「真实集成」和「模拟/占位」；不要用假数据冒充完成。
8. 完成后给出：启动方式、验收步骤、性能数字、已知限制、下一步。

**Definition of Done（单个应用）**：

- 能安装/启动，`.desktop` 能在 Launchpad/Search/Dock 里找到。
- 在真实 niri 会话完成分册的验收清单。
- 核心逻辑有单测；`fmt`/`clippy`/`test` 通过。
- 不依赖 KDE 服务；许可兼容。
- 分册和 `CLAUDE.md` 状态已更新。

## 7. 已确认范围（2026-11-14）

用户已确认：

1. **已点名的 10 个全部开发**：Settings、Terminal、Files、Monitor、Archive、Screenshot、Calculator、Video、Music、Mail。
2. **追加 18 个**：Text Editor、Image Viewer、PDF/Docs、Calendar、Software Center、Screen Recorder、Color Picker、Disk Usage、Notes、Clock、Weather、Camera、Audio Recorder、Log Viewer、Font Viewer、Character Map、Dictionary、Feeds（RSS/播客）。
3. **Settings 保留 Tauri**，只扩模块，不重写为 GTK4。
4. **Mail 放 Wave 4**，单独长线，不阻塞 KDE 移除。
5. **PDF/Docs 用 Tauri + PDF.js**，不链接 GPL 的 Poppler。
6. **优先级**：Terminal/Files 在 Settings 之前；Settings 与 Wave 1 并行。
7. **分册**：`docs/apps/` 已写 28 个应用计划，可直接交给不同对话。

**当前状态（2026-11-14）：Wave 0 已落地。** `apps/native` workspace、`yimi-appkit` + demo、`crates/{platform,calc,fsearch,capture,archive}` 已完成；Shell 已改为依赖抽取后的 calc/fsearch 并通过回归。Gate A 只剩 `niri msg pick-color` 的人工点击复核。Wave 1 已从 Terminal 起步：`apps/native/yimi-terminal` 的 M0 完成、M1 部分完成（标签/配置/快捷键），中文输入、查找与默认终端切换待验收；详见 [terminal.md](apps/terminal.md)。下一步是 Files。

## 8. 附录

### 8.1 依赖安装（需要用户 sudo）

```bash
sudo apt install \
  libadwaita-1-dev \
  libvte-2.91-gtk4-dev \
  libgtksourceview-5-dev \
  libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
  gstreamer1.0-gtk4 gstreamer1.0-plugins-good gstreamer1.0-plugins-bad \
  gstreamer1.0-plugins-ugly gstreamer1.0-libav gstreamer1.0-pipewire \
  libarchive-dev \
  libglycin-gtk4-1-dev \
  libpipewire-0.3-dev \
  libsecret-1-dev \
  libfontconfig1-dev
```

按应用需要再装：

- 截图兜底：`grim slurp`（niri 自带截图 UI 时可不装）。
- 录屏：`wf-recorder` 或 `gpu-screen-recorder`。
- 视频缩略图：`ffmpegthumbnailer`（可选）。
- PDF 不装 Poppler dev；用 PDF.js。

### 8.2 crate 候选

| 用途 | crate | 许可 | 备注 |
| --- | --- | --- | --- |
| GTK4 | `gtk4` 0.11.x | MIT | 与系统 GTK 4.18 匹配 |
| libadwaita | `libadwaita` | MIT | 版本跟随 gtk4 |
| VTE | `vte4` | MIT | 系统 VTE 0.80 |
| 源码高亮 | `sourceview5` | MIT | 系统 GtkSourceView 5.16 |
| GStreamer | `gstreamer` / `gstreamer-video` | MIT | 运行时 `gstreamer1.0-gtk4` |
| 归档 | `compress-tools` 或 libarchive FFI | MIT/BSD | 注意 `compress-tools` 维护状态 |
| 图像解码 | `image`、`gdk-pixbuf`、`glycin` | MIT/LGPL | 缩略图 |
| 系统信息 | `sysinfo` 或直接 `/proc` | MIT | Monitor |
| 音频标签 | `lofty` | MIT | Music |
| 日期/时区 | `chrono` + `chrono-tz` | MIT/Apache | Calendar/Clock |
| iCalendar | `icalendar` + `rrule` | MIT/Apache | Calendar |
| Markdown | `pulldown-cmark` | MIT | Notes |
| RSS/Atom | `feed-rs` + `reqwest` | MIT/Apache | Feeds |
| 字体 | `fontconfig` / `ttf-parser` | MIT/LGPL | Font Viewer |
| Unicode | `unicode_names2` | MIT/Apache | Character Map |
| 数据库 | `rusqlite`（bundled） | MIT | Music/Mail/Notes/Feeds |
| 邮件 | `imap`、`lettre`、`mail-parser` | MIT/Apache | Mail |
| HTML 清洗 | `ammonia` | MIT | Mail/Notes/Feeds |
| PDF | `pdf.js`（前端资源） | Apache-2.0 | Tauri |
| MPRIS | `zbus` | MIT | Music |
| 通知 | `zbus` | MIT | 通用 |
| 配置 | `serde` + `toml` | MIT/Apache | 通用 |

### 8.3 参考

- [原生 Shell 计划](native-shell-plan.md)：GTK4 技术决策、layer-shell、主题、性能基线。
- [Launchpad 与应用包](launchpad-and-app-bundles.md)：`.mapp`/`.iapp`、`Applications/`、AppImage 生命周期。
- [自有应用替代与 KDE 移除](native-apps-and-kde-migration.md)：替代顺序与阶段 6 边界。
- niri IPC：`niri msg --json outputs/workspaces/windows`、`niri msg action screenshot`、`niri msg pick-color`、`niri msg output`。
- GTK4/libadwaita 文档：<https://docs.gtk.org/gtk4/>、<https://gnome.pages.gitlab.gnome.org/libadwaita/doc/>。
- VTE4：<https://gitlab.gnome.org/GNOME/vte>。
- GStreamer：<https://gstreamer.freedesktop.org/documentation/>。
