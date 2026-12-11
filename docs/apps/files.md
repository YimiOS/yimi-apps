# Yimi Files 开发计划

## 当前外观

- 使用 TDesign 风格；工具栏外观菜单提供“跟随系统 / 浅色 / 深色”，首次启动默认跟随系统，系统配色变化时实时更新。
- 外观选择保存于 `~/.config/yimi/files/config.toml` 的 `theme` 字段（`system` / `light` / `dark`），重启后保留；兼容迁移旧 `dark` 布尔设置。
- 窗口以 `yimi-themed-header` 标记自行管理标题栏配色；共享用户标题栏样式保留尺寸和窗口按钮，避免固定深色覆盖应用配色。活动和失焦标题栏都遵循应用当前主题。
- 列表内部、网格、侧栏、菜单同步设置前景与背景，避免系统深色偏好导致浅色列表文字不可见。

> 状态：M0 + M0.5 + M1 基础已落地（浏览、应用包呈现、复制/移动/重命名/回收站；GUI 待人工验收）
> 优先级：P0 / Wave 1
> 推荐技术：**原生 GTK4 + GIO（Rust）**
> 目录：`apps/native/yimi-files/`
> app_id：`files`（安装标识不带 yimi 前缀）
> 依赖：`yimi-appkit`、`yimi-platform`、`yimi-fsearch`、`desktop-index`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4 + GIO** 做文件管理器，直接操作真实文件系统：浏览、打开、搜索、复制/移动/重命名/删除到回收站、挂载点、缩略图、属性。**不依赖 KIO/Baloo**，也不把文件操作交给 WebView。

它是 Wave 1 工作量最大的应用，必须严格按 M0→M3 推进，避免一上来做标签、网络位置、批量重命名。

## 2. 目标与非目标

### 目标

- 真实文件系统浏览：主目录、XDG 目录、挂载点、回收站。
- 列表/网格视图；面包屑；前进/后退/上级；刷新；隐藏文件开关。
- 打开文件/目录：`xdg-open`/`AppInfo`；目录进入；可执行文件确认。
- 文件操作：新建目录、重命名、复制、剪切、粘贴、移动、删除到回收站、恢复。
- 冲突处理：替换/跳过/保留两者/重命名；跨文件系统移动。
- 搜索：复用 `yimi-fsearch` 的有界扫描；结果可打开所在目录。
- 缩略图：图片/视频/PDF（可选）；异步、缓存。
- 拖放：内部移动、外部复制、拖出。
- 标签页；属性面板；权限展示。
- 挂载/卸载（P1）。
- 沙箱感知：打开 `.iapp` 走 `desktop-index::launch`，不绕过沙箱授权。
- 安装为 `/Applications/Files.mapp`（系统级），Dock“文件”切换；二进制 `bin/files`，Wayland app_id `files`。

### 非目标（本阶段不做）

- 网络位置（SFTP/SMB/WebDAV）——P2，先依赖 GVfs。
- KIO slave、Baloo 索引、KDE 标签。
- 批量重命名、文件内容搜索、重复文件查找。
- 压缩包内浏览（交给 Archive；右键“压缩/解压”调用它）。
- 分区编辑、格式化、root 文件操作（用 `gnome-disks`/polkit）。
- 文件粉碎、加密容器。
- 与 Dolphin/Konsole 的 DBus 集成。

## 3. 现状与复用

- `apps/desktop/src/apps/files/FilesApp.tsx` 是**内存目录树**，只参考布局/交互，不能复用。
- Nautilus 可作过渡；Yimi Files 可用后切默认。
- 复用：
  - `yimi-appkit`：窗口、主题、配置、日志、确认对话框。
  - `yimi-platform`：XDG 目录、`gio` 打开、spawn、通知。
  - `yimi-fsearch`：有界扫描（从 `shell-core` 抽出）。
  - `desktop-index`：`.iapp`/`.mapp` 启动与沙箱。
  - `gio` crate：枚举、监控、复制、移动、回收站、挂载。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ FilesWindow（AdwApplicationWindow）
      ├─ AdwToolbarView + AdwHeaderBar
      │   ├─ 后退/前进/上级
      │   ├─ 面包屑 / 路径输入（Ctrl+L）
      │   ├─ 搜索
      │   └─ 视图切换（列表/网格）
      ├─ AdwNavigationSplitView
      │   ├─ 侧栏：主目录/桌面/文档/下载/图片/音乐/视频/回收站/挂载卷
      │   └─ 内容区：AdwTabView（P1）→ GtkColumnView / GtkGridView
      └─ 状态栏：选中数量/剩余空间/操作进度
```

模块：

| 模块 | 职责 |
| --- | --- |
| `location.rs` | `Location`（PathBuf/URI）、面包屑、历史栈、路径校验 |
| `entry.rs` | `Entry`（name/path/is_dir/size/mtime/content_type/icon/symlink） |
| `browser.rs` | `GtkDirectoryList` + 排序/过滤模型 + 列视图/网格 |
| `sidebar.rs` | XDG 目录、`VolumeMonitor`、回收站 |
| `operations.rs` | 复制/移动/重命名/删除/回收站/恢复/冲突/进度/撤销 |
| `thumbnails.rs` | 异步缩略图 + 缓存 |
| `search.rs` | `yimi-fsearch` 结果模型 |
| `properties.rs` | 属性对话框、权限展示 |
| `dnd.rs` | 拖放 |
| `open.rs` | 打开文件/目录/`.iapp`/`.mapp` |

### 4.2 GIO 用法

- 枚举：`gio::File::enumerate_children_async()`，`FileInfo` 取 `standard::name/type/size/modified/content-type/is-symlink`。
- 监听：`FileMonitor`，目录变化时增量刷新；不要每次全量重扫。
- 复制/移动：`copy_async`/`move_async` + `Cancellable` + 进度回调；跨文件系统 `move` 失败时回退为 copy+delete。
- 回收站：`File::trash_async()`；恢复用 `gio trash --restore`（GLib 2.84 已支持），或 P1 解析 `~/.local/share/Trash`。
- 删除：`File::delete_async()` 仅用于回收站不可用的场景；必须二次确认。
- 重命名：`File::set_display_name_async()`；冲突时提示。
- 打开：`gio::AppInfo::launch_default_for_uri()`；可执行文件先确认。
- 挂载：`VolumeMonitor` + `MountOperation`；卸载用 `Mount::unmount`。
- 不要用 `std::fs` 做 UI 路径的批量操作；GIO 的异步/取消/进度是必需的。

### 4.3 模型与视图

- `GtkDirectoryList` 持有 `gio::File`；`GtkSortListModel` + `GtkFilterListModel` + `GtkSingleSelection`。
- 列表：`GtkColumnView`，列：名称、大小、类型、修改时间；`SignalListItemFactory` 绑定。
- 网格：`GtkGridView`，图标 + 名称；缩略图异步替换。
- 排序：名称/大小/类型/修改时间；文件夹优先；隐藏文件过滤。
- 空状态/权限错误/不存在路径要有明确 UI，不显示空白。
- 大目录（10k+）必须虚拟化；不要为每个文件建 GTK widget。

### 4.4 文件操作与冲突

- 操作队列：同一时间只跑一个批量操作；可取消。
- 冲突对话框：替换/跳过/保留两者/重命名；可“应用于全部”。
- 撤销栈：重命名、移动、复制（删除副本）；回收站恢复单独入口。
- 进度：`AdwToast`/进度条；完成后通知。
- 错误：逐项报告，不因一个失败中断全部；日志记录路径与错误。
- 路径安全：拒绝空路径、`..` 逃逸（在 UI 层规范化）；符号链接按目标处理但显示链接标记。

### 4.5 缩略图

- 图片：`gdk-pixbuf`/`image`/glycin；优先 glycin（沙箱解码）。
- 视频：`ffmpegthumbnailer` 可选；没有就显示类型图标。
- PDF：P2，调用 `pdftoppm`（poppler-utils 已在系统）生成首页缩略图；不链接 Poppler。
- 缓存：`~/.cache/yimi/files/thumbnails/<hash>.png`，key = canonical path + mtime + size；限制总大小（LRU）。
- 工作线程：固定 2–4 个；可见项优先；滚动时取消不可见任务。

### 4.6 搜索

- `yimi-fsearch` 在主目录内按名称有界扫描；预算/深度/跳过目录沿用 Search。
- 结果列表与普通目录视图分开；显示路径；回车打开，Ctrl+Enter 打开所在目录。
- 搜索期间可取消；不要阻塞 UI。

### 4.7 标签页

- `AdwTabView`；每个标签独立 `Location`/历史/视图模式。
- 新标签 `Ctrl+T`；关闭 `Ctrl+W`；恢复上次标签 P2。
- 标签标题 = 当前目录名；tooltip = 完整路径。

### 4.8 交互与快捷键

| 快捷键 | 行为 |
| --- | --- |
| `Ctrl+L` | 路径输入 |
| `Ctrl+H` | 隐藏文件 |
| `Ctrl+F` | 搜索 |
| `F2` | 重命名 |
| `Delete` | 移到回收站 |
| `Shift+Delete` | 永久删除（二次确认） |
| `Ctrl+C/X/V` | 复制/剪切/粘贴 |
| `Ctrl+T/W` | 新标签/关闭标签 |
| `Alt+Left/Right/Up` | 后退/前进/上级 |
| `Enter` | 打开 |
| `Ctrl+,` | 设置 |

### 4.9 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | Adw 窗口/侧栏/标签 | MIT |
| `gio`/`glib` | 文件/挂载/监控 | MIT |
| `yimi-appkit` | 骨架/主题 | MIT |
| `yimi-fsearch` | 搜索 | MIT |
| `yimi-platform` | XDG/通知 | MIT |
| `desktop-index` | `.iapp`/`.mapp` 启动 | MIT |
| `image`/`glycin` | 缩略图 | MIT/LGPL |

系统包：`libadwaita-1-dev`、`libglycin-gtk4-1-dev`（可选）。

## 4.10 应用包呈现（2026-11-14 补充要求）

`.mapp` / `.iapp` 与 macOS 的 `.app` 一样是**可执行应用**，不是普通文件夹：

- 目录里显示为**单个应用条目**，使用 bundle 的图标与显示名，类型为“应用”，不显示为文件夹。
- 双击 / Enter **启动应用**，走 `desktop-index::launch("mapp:<id>")` / `launch("iapp:<id>")`；`.iapp` 继续使用 bubblewrap 沙箱，Files 不能绕过。
- 右键菜单提供 **“查看目录”**（显示包内容），进入 bundle 内部；普通文件夹不显示这一项。
- bundle 的 `Info.toml` 缺少 `id`/`exec` 或启动失败时显示错误，不静默退化成进入文件夹。
- 侧栏固定 **“应用程序” = `~/Applications`**，与“下载/文档”等 XDG 目录同级、同样待遇。
- 当前实现按以下默认：应用排在文件夹之后、普通文件之前；只固定用户级 `~/Applications`；目录不存在时在打开侧栏时自动创建。system `/Applications` 暂不固定；如需调整再改。

## 5. 功能范围

### MVP

- 浏览主目录/XDG/挂载点；列表 + 网格；面包屑；前进/后退/上级；隐藏文件。
- 打开文件/目录；可执行文件确认。
- 新建目录、重命名、复制/剪切/粘贴、移动、删除到回收站。
- 冲突处理；错误提示。
- 搜索（名称）。
- 安装/`.desktop`。

### P1

- 标签页；缩略图；拖放；右键菜单；属性对话框。
- 回收站恢复/清空。
- 挂载/卸载。
- 撤销。
- 多选、全选、反选。

### P2

- 网络位置（GVfs）；压缩/解压集成；批量重命名；文件内容搜索；权限编辑（polkit）；最近文件；分栏视图。

## 6. 里程碑

### M0：浏览闭环（3–5 天，已完成）

- [x] workspace、窗口、app_id、日志；`apps/native/yimi-files`，app_id `files`。
- [x] 枚举真实主目录，`GtkColumnView` 列表显示名称/大小/类型/时间（目录优先）。
- [x] 面包屑、前进/后退/上级、刷新、隐藏文件；侧栏 XDG 目录。
- [x] 双击进入目录/打开文件；可执行文件确认；`files [PATH]` 可指定初始目录。
- [x] 安装为 `/Applications/Files.mapp`，Launchpad 显示“文件”。
- **验收**：真实主目录与 `/tmp` 浏览通过；`niri msg windows` app_id `files`；文本/图片/目录打开逻辑走 `gio::AppInfo`。

### M0.5：应用包呈现（0.5–1 天）

- [x] `.mapp`/`.iapp` 识别为应用条目，读取 `Info.toml` 的 id、显示名、图标、exec。
- [x] 双击/Enter 通过 `desktop-index::launch` 启动；`.iapp` 沙箱路径不变。
- [x] 右键“查看目录”进入 bundle 内部；普通文件夹无此项。
- [x] 侧栏固定 `~/Applications`（“应用程序”），与 XDG 目录同级。
- [x] 单元测试覆盖 bundle 识别/ID 提取（5 tests passed）。
- [ ] GUI 人工验收双击启动与右键“查看目录”。

### M1：文件操作（1–1.5 周，基础已完成）

- [x] 新建目录、重命名（`Ctrl+Shift+N` / `F2`，名称校验）。
- [x] 复制/剪切/粘贴、移动、删除到回收站（`Ctrl+C/X/V` / `Delete`）。
- [x] 同名冲突对话框：替换 / 保留两者 / 取消；操作在后台线程执行。
- [x] 基础错误显示（首个错误停止并显示路径/错误）。
- [ ] 逐项错误汇总、可取消进度条。
- [ ] 回收站恢复/清空。
- [ ] 100 文件批量、跨文件系统、权限错误的人工验收。
- **验收**：临时目录完成 100 个文件的复制/移动/重命名/删除/恢复；跨文件系统移动；权限错误提示。

### M2：搜索/缩略图/标签/拖放（1.5–2 周）

- [ ] `yimi-fsearch` 搜索与打开所在目录。
- [ ] 图片缩略图 + 缓存。
- [ ] 标签页。
- [ ] 拖放（内部移动、外部复制、拖出）。
- [ ] 右键菜单、属性。
- **验收**：搜索 20k 文件可取消；缩略图滚动不卡；拖放正确。

### M3：挂载/打磨/打包（1 周）

- [ ] 侧栏挂载卷、卸载/弹出。
- [ ] 性能：10k 目录滚动、内存、启动。
- [ ] `.desktop`、图标、`--version`、默认文件管理器。
- [ ] 文档与已知问题。
- **验收**：用户用 Yimi Files 替代 Nautilus 一周。

## 7. 测试计划

- 单元：路径规范化/面包屑/历史栈；冲突策略；回收站恢复路径；排序/过滤。
- 集成：临时目录复制/移动/重命名/删除；跨文件系统（tmpfs→home）；符号链接；只读目录；超长文件名；恶意 `..`。
- GUI：10k 文件滚动；拖放；多选；键盘操作；挂载 U 盘（VM 可用 loop 设备）。
- 性能：枚举 10k 文件耗时；滚动帧率；RSS；启动。
- 回归：`cargo fmt --check`、`clippy -D warnings`、`test`。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| GIO 异步 API 复杂，回调地狱 | 用 `glib` 的 `spawn_local`/`async_channel` 封装；操作队列单一入口 |
| 回收站恢复不统一 | MVP 用 `gio trash --restore`；P1 自己解析 Trash spec；测试 GVfs/非 GVfs |
| 缩略图拖慢滚动 | 固定线程池 + 可见项优先 + 取消 + LRU 缓存 |
| 大目录卡顿 | `GtkDirectoryList` 虚拟化；不要预建 widget；分页/增量 |
| 拖放跨应用不稳定 | 先做内部拖放；外部用 `GdkFileList`；测试 Nautilus/文件选择器 |
| 权限/root 操作危险 | 不做 root 写；polkit 操作放 P2；错误明确 |
| 范围失控（标签/网络/压缩） | 严格 MVP；P1/P2 单列；每个里程碑验收后再加 |
| `.iapp` 沙箱路径 | 只通过 `desktop-index::launch` 打开；不在 Files 里绕过授权 |

**备选**：如果 GIO 文件操作在 niri/VM 下问题过多，先基于 `std::fs` + 后台线程做 MVP，再逐步替换为 GIO；不要退回 WebView 文件管理器。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认 `libadwaita-1-dev` 已装。
2. 建 `apps/native/yimi-files` 成员；空窗口 + app_id。
3. [x] 写 `Entry`/目录枚举/历史栈 + 单测。
4. [x] 枚举主目录，`GtkColumnView` 列表视图显示。
5. [x] 面包屑 + 前进/后退/上级 + 隐藏文件 + 侧栏。
6. [x] 打开文件/目录；可执行文件确认。
7. 文件操作队列 + 冲突对话框 + 回收站（M1）。
8. 搜索（接 `yimi-fsearch`，M2）。
9. 缩略图/标签/拖放（按 P1 顺序）。
10. 打包、性能、文档；更新本分册。

## 10. 参考

- GIO 文件 API：<https://docs.gtk.org/gio/>
- GTK4 `GtkColumnView`/`GtkGridView`：<https://docs.gtk.org/gtk4/>
- libadwaita `AdwNavigationSplitView`/`AdwTabView`：<https://gnome.pages.gitlab.gnome.org/libadwaita/doc/>
- 现有原型（仅 UX）：`apps/desktop/src/apps/files/`
- 回收站规范：<https://specifications.freedesktop.org/trash-spec/latest/>
- `gio trash --restore`：GLib 2.84 已支持
