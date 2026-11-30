# Yimi Text Editor 开发计划

> 状态：计划，未开工
> 优先级：P1 / Wave 2
> 推荐技术：**原生 GTK4 + GtkSourceView 5（Rust）**
> 目录：`apps/native/yimi-editor/`
> app_id：`yimi-editor`
> 依赖：`yimi-appkit`、`yimi-platform`、`sourceview5`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4 + GtkSourceView 5** 做文本编辑器，替代 Kate 的日常用途：打开/保存、标签页、语法高亮、查找替换、编码/换行符、最近文件、会话恢复。**不做 IDE**（LSP、调试器、项目构建留给 VS Code/Zed）。

它是 Wave 2 的高频应用，也是 GtkSourceView 的验证项目。

## 2. 目标与非目标

### 目标

- 打开/保存/另存为；原子写；保留权限。
- 标签页；未保存提示；关闭确认。
- 语法高亮（GtkSourceView 语言定义）；行号；当前行高亮；括号匹配。
- 查找/替换：普通/正则、区分大小写、全词、循环、全部替换。
- 编码：UTF-8/UTF-16/GBK 等检测与手动选择；BOM；CRLF/LF。
- 字体/字号/主题；缩放。
- 最近文件；会话恢复（打开的标签/光标位置）。
- 外部修改检测与重新加载。
- 安装为 `/usr/local/bin/yimi-editor`；MIME 关联文本文件。

### 非目标（本阶段不做）

- LSP/补全/诊断、调试器、终端面板、Git 集成。
- 项目管理/文件树（P2 可加简单侧栏）。
- 插件系统、Vim/Emacs 键位（P2 可选）。
- 协同编辑、云同步。
- 大文件（>100MB）的极致优化；先保证 10MB 级可用。

## 3. 现状与复用

- `apps/desktop/src/apps/editor/EditorApp.tsx` 是**假编辑器**（内存文件），只参考布局。
- Kate 可作过渡；Yimi Editor 可用后切默认文本编辑器。
- 复用 `yimi-appkit`（窗口/标签/主题/配置/最近文件）、`yimi-platform`（XDG/日志/文件监听）。
- GtkSourceView 5.16 已可在 trixie 安装（`libgtksourceview-5-dev`）。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ EditorWindow（AdwApplicationWindow）
      ├─ AdwToolbarView + AdwHeaderBar（新建/打开/保存/查找/菜单）
      └─ AdwTabView
          └─ EditorPage
              ├─ sourceview5::View + Buffer
              ├─ GtkSourceMap（可选迷你地图，P1）
              └─ 查找替换条

document.rs    文件加载/保存/编码/换行/修改状态
encoding.rs    检测/转换/BOM
search.rs      GtkSourceSearchContext 封装
session.rs     会话/最近文件 JSON
```

### 4.2 文件 IO

- 读取：`gio::File::load_contents_async` 或后台线程 `std::fs`；大文件先限制。
- 编码检测：`chardetng` 猜编码 + `encoding_rs` 转换；默认 UTF-8；BOM 识别 UTF-8/UTF-16LE/BE。
- 保存：临时文件 + `rename` 原子替换；保留原权限；失败保留原文件。
- 换行：检测 CRLF/LF/CR；保存时按用户选择。
- 外部修改：`gio::FileMonitor`；未修改自动重载，已修改提示“重新加载/保留我的”。
- 二进制检测：NUL 字节/不可解码 → 提示只读/十六进制（P2）。
- 大文件：>10MB 警告；>100MB 建议用其他工具（P2）。

### 4.3 编辑器

- `sourceview5::View`：显示行号、当前行、右边距、自动缩进、括号匹配、高亮匹配括号。
- 语言：`sourceview5::LanguageManager` 按 content-type/扩展名；状态栏显示语言，可手动切换。
- 样式：`sourceview5::StyleSchemeManager`；默认跟随 Yimi 深色主题；可选几个内置 scheme。
- 字体：等宽字体；Ctrl+滚轮/快捷键缩放；配置持久化。
- 标签：`AdwTabView`；标题 = 文件名；modified 圆点；关闭确认。
- 查找：`GtkSourceSearchContext` + `SearchSettings`；正则/大小写/全词；替换/全部替换；查找条不抢焦点。
- 撤销/重做：GtkSourceBuffer 内置；保存点标记。

### 4.4 会话与最近文件

- `~/.local/state/yimi/editor/session.json`：打开的 URI、光标位置、滚动位置、活动标签；启动恢复（可配置）。
- `~/.local/state/yimi/editor/recent.json`：最近 20 个文件；打开失败自动移除。
- 配置：`~/.config/yimi/editor/config.toml`：字体、字号、tab 宽度、软 tab、自动保存、恢复会话、显示行号、主题。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口/标签 | MIT |
| `sourceview5` | 编辑器控件 | MIT（绑定），GtkSourceView LGPL-2.1+ |
| `encoding_rs` | 编码转换 | MIT/Apache |
| `chardetng` | 编码检测 | MIT/Apache |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG | MIT |

系统包：`libgtksourceview-5-dev`、`libadwaita-1-dev`。

## 5. 功能范围

### MVP

- 打开/保存/另存为；新建；关闭确认。
- 标签页；语法高亮；行号；当前行。
- 查找/替换（普通/正则）。
- 编码/换行检测与保存。
- 最近文件；字体缩放。
- `.desktop`/MIME。

### P1

- 会话恢复；外部修改检测；自动保存。
- 括号匹配/自动缩进/软 tab。
- 迷你地图；全屏/专注模式。
- 简单文件树侧栏（打开文件夹）。
- 打印/导出 PDF（P2）。

### P2

- LSP/补全、Git 状态、终端面板、Vim 键位、多光标、列编辑、十六进制模式。

## 6. 里程碑

### M0：打开/保存（2–3 天）

- [ ] workspace、窗口、app_id、日志。
- [ ] `sourceview5::View` 显示文件；打开/保存/另存为。
- [ ] 未保存提示；关闭确认。
- **验收**：打开/编辑/保存 UTF-8 文件；权限保留；二进制文件提示。

### M1：标签/搜索/编码（1 周）

- [ ] 标签页；语法高亮；行号。
- [ ] 查找/替换；正则。
- [ ] 编码/换行检测与手动选择。
- **验收**：GBK/UTF-16/CRLF 文件正确打开/保存；10 个标签稳定。

### M2：会话/外部修改（3–5 天）

- [ ] 会话恢复；最近文件。
- [ ] 外部修改检测/重载。
- [ ] 自动保存、括号匹配。
- **验收**：重启恢复标签/光标；外部改文件有提示。

### M3：打磨/打包（2–3 天）

- [ ] 性能：10MB 文件打开、滚动、内存。
- [ ] `.desktop`/MIME/`--version`/默认编辑器。
- **验收**：用户用 Yimi Editor 替代 Kate 一周。

## 7. 测试计划

- 单元：编码检测/转换/BOM；换行检测；原子保存；会话 JSON；最近文件；搜索选项。
- 集成：临时文件打开/保存/权限；GBK/UTF-16 文件；外部修改。
- GUI：标签、查找替换、缩放、中文输入。
- 性能：1MB/10MB 文件打开/滚动；RSS。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| GtkSourceView 5 绑定版本不匹配 | 先 spike；用系统 5.16 对应 crate |
| 编码检测误判 | 手动选择 + 预览；保存前确认 |
| 大文件卡顿 | 限制/警告；后台加载；P2 优化 |
| 外部修改冲突 | FileMonitor + 明确选择；自动保存不覆盖外部 |
| 中文输入 | GTK4 text-input-v3；不设 `GTK_IM_MODULE` |
| 范围滑向 IDE | 严格非目标；LSP/终端不提前 |

**备选**：如果 GtkSourceView 5 不可用，退回 `gtk4::TextView` + 简单高亮（P2），或暂时用 Kate；不要用 WebView 编辑器。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；安装 `libgtksourceview-5-dev`。
2. 建 `apps/native/yimi-editor`；空窗口 + `sourceview5::View`。
3. 文件加载/保存 + 编码/换行 + 单测。
4. 标签页 + 未保存提示。
5. 查找/替换。
6. 最近/会话/外部修改。
7. `.desktop`/MIME/性能/文档。

## 10. 参考

- GtkSourceView 5：<https://gitlab.gnome.org/GNOME/gtksourceview>
- `sourceview5` crate：<https://docs.rs/sourceview5>
- Kate（仅 UX）：<https://apps.kde.org/kate/>
- 现有原型（仅 UX）：`apps/desktop/src/apps/editor/`
