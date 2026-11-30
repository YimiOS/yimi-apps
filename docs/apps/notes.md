# Yimi Notes 开发计划

> **2026-11-29**：Tauri 应用 UI 从 Semi 改为 **TDesign**（`tdesign-react` / `tdesign-icons-react`）；本文中的 Semi 组件名按 TDesign 对应组件理解。
>
> 状态：计划，未开工
> 优先级：P3 / Wave 3
> 推荐技术：**Tauri 2 + Markdown（Rust 渲染/清洗）**
> 目录：`apps/notes/`
> app_id：`yimi-notes`（Tauri identifier `dev.yimi.notes`）
> 依赖：Tauri 2、React/Semi、`pulldown-cmark`、`ammonia`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **Tauri + Markdown** 做本地笔记：列表、编辑、预览、标签、搜索、自动保存、导出。正文是 Markdown 文件（可被其他工具读取），索引/元数据在 SQLite；**默认纯本地、无账号、无云同步**。

Tauri 适合这个应用：Markdown 编辑/预览/代码高亮都是 Web 技术；Rust 负责文件存储、索引和 HTML 清洗。

## 2. 目标与非目标

### 目标

- 笔记列表：标题/摘要/更新时间/标签；搜索。
- Markdown 编辑：等宽字体、行号（P1）、快捷键、自动保存。
- 预览：GFM（表格/任务列表/代码块/脚注）；代码高亮；图片。
- 标签/文件夹；置顶/收藏。
- 导出 HTML/Markdown/PDF（P1）。
- 回收站/恢复。
- 附件/图片粘贴存入 `assets/`。
- 安装为 `/usr/local/bin/yimi-notes`；`.desktop`。

### 非目标（本阶段不做）

- 云同步/多端/协作。
- 端到端加密（P2）。
- 富文本 WYSIWYG（先 Markdown）。
- 手写/绘图/白板。
- 与 Obsidian/Notion 格式深度兼容。

## 3. 现状与复用

- 系统没有 Yimi 笔记应用；可用文本编辑器过渡。
- 复用 `yimi-platform`（XDG/日志）；Tauri 前端用 Semi。
- 不依赖任何 KDE 笔记/Akonadi。

## 4. 技术方案

### 4.1 架构

```
apps/notes/src/               React + Semi
  App.tsx                     侧栏（全部/标签/收藏/回收站）+ 列表 + 编辑/预览
  editor/                     Markdown 编辑器（CodeMirror 6 或 textarea）
  preview/                    预览（后端渲染的 HTML）
  api.ts                      invoke 封装

apps/notes/src-tauri/         Tauri 2
  lib.rs                      notes CRUD/search/render/export

crates/notes-core/            无 Tauri/GTK
  store.rs                    SQLite + 文件读写
  markdown.rs                 pulldown-cmark + ammonia 清洗
  index.rs                    FTS5 索引
  assets.rs                   附件/图片
  export.rs                   HTML/Markdown
```

### 4.2 存储

- 笔记正文：`~/.local/share/yimi/notes/notes/<id>.md`（UTF-8）。
- 元数据/索引：`~/.local/share/yimi/notes/notes.db`（SQLite WAL）。
- 附件：`~/.local/share/yimi/notes/assets/<id>/`。
- 回收站：`~/.local/share/yimi/notes/trash/`（保留 30 天，P1 自动清理）。

```sql
notes(id, title, path, created_at, updated_at, pinned, trashed_at)
tags(id, name)
note_tags(note_id, tag_id)
notes_fts USING fts5(title, body, content='notes', content_rowid='id')
```

- 标题：第一行 `# 标题` 或文件名；列表用摘要。
- 自动保存：编辑停止 500ms 后写临时文件 + rename；同时更新 SQLite。
- 冲突：外部修改检测（mtime）；提示保留/重载。

### 4.3 Markdown 渲染

- `pulldown-cmark` 解析 GFM；`ammonia` 清洗：
  - 允许标题/段落/列表/表格/代码/引用/链接/图片。
  - 删除 `script/iframe/object/embed/form`、`on*`、`javascript:`。
  - 链接 `rel="noopener noreferrer"`；外链点击确认。
- 代码高亮：前端 `highlight.js`/`shiki`（P1）或后端 `syntect`；MVP 用 `<pre><code>`。
- 图片：本地 `assets/` 路径；粘贴时复制文件并插入相对路径。
- 预览在 sandbox iframe 或受控容器中渲染；不要直接把用户 HTML 注入主 DOM。
- 导出 HTML：内联 CSS + 清洗后的内容；PDF 用 WebView 打印（P1）。

### 4.4 编辑器

- MVP：`textarea` + 等宽字体 + Tab 插入 + 快捷键（Ctrl+B/I/K、Ctrl+S）。
- P1：CodeMirror 6（MIT）做 Markdown 语法高亮/行号/自动列表；仍以 Markdown 文本为准。
- 查找/替换（P1）。
- 预览同步滚动（P1）。

### 4.5 UI

- 三栏：侧栏（全部/标签/收藏/回收站）/ 笔记列表 / 编辑+预览（可切换/分栏）。
- 列表：标题、摘要、更新时间、标签。
- 顶部：新建、搜索、预览切换、导出、删除。
- 标签：多选/新建；颜色可选。
- 空状态/错误态。

### 4.6 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| Tauri 2 | 应用壳 | MIT/Apache |
| React 19 + Semi 2.104.0 | UI | MIT |
| `pulldown-cmark` | Markdown | MIT |
| `ammonia` | HTML 清洗 | MIT |
| `rusqlite`（bundled） | 索引 | MIT |
| `serde`/`serde_json` | 数据 | MIT/Apache |

## 5. 功能范围

### MVP

- 笔记 CRUD；列表/搜索；Markdown 编辑/预览。
- 自动保存；标签；回收站。
- 图片粘贴。
- `.desktop`。

### P1

- 收藏/置顶；导出 HTML；查找替换；CodeMirror 高亮。
- 外部修改检测；回收站自动清理；预览同步滚动。
- 快捷键/命令面板（P2）。

### P2

- 加密笔记；云同步/WebDAV；WYSIWYG；双向链接/图谱；PDF 导出。

## 6. 里程碑

### M0：CRUD/预览（3–5 天）

- [ ] Tauri 骨架；SQLite schema；笔记 CRUD。
- [ ] Markdown 渲染 + 清洗；列表/编辑/预览。
- **验收**：创建/编辑/删除 20 条笔记；重启保留；XSS fixture 被清洗。

### M1：标签/搜索/自动保存（3–5 天）

- [ ] 标签/筛选；FTS5 搜索。
- [ ] 自动保存/外部修改检测；回收站。
- **验收**：搜索 1k 条 <100ms；崩溃后不丢最近编辑。

### M2：图片/导出/高亮（3–5 天）

- [ ] 图片粘贴/附件；导出 HTML。
- [ ] CodeMirror 高亮/快捷键。
- **验收**：粘贴图片显示；导出 HTML 可独立打开。

### M3：打磨/打包（2–3 天）

- [ ] 性能：10k 条列表/搜索；启动；RSS。
- [ ] `.desktop`/`--version`。
- **验收**：用户用 Yimi Notes 做日常笔记一周。

## 7. 测试计划

- 单元：Markdown 渲染/清洗（XSS/链接/图片）；FTS；标签；自动保存；回收站。
- 集成：临时笔记库 CRUD；外部修改；附件路径。
- GUI：列表/编辑/预览/标签/搜索/导入图片。
- 性能：10k 条搜索/列表；大笔记（1MB）。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| Markdown XSS | 后端 ammonia + sandbox 预览；安全 fixture |
| 自动保存丢数据 | 临时文件 + rename + 版本备份；测试崩溃 |
| 搜索中文分词 | FTS5 `unicode61` + LIKE 回退；测试 |
| 大笔记卡顿 | 预览节流；分块；P1 CodeMirror |
| 图片路径/清理 | assets 按 note id；删除笔记时移入回收站 |
| 范围滑向 Notion | 严格非目标；先 Markdown |

**备选**：如果 Tauri 编辑器体验不足，改用原生 GTK4 + GtkSourceView + Markdown 预览；数据格式不变。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 建 `apps/notes` Tauri 骨架 + `notes-core`。
3. SQLite/文件存储 + CRUD + 单测。
4. Markdown 渲染/清洗 + 预览。
5. 列表/搜索/标签/自动保存。
6. 图片/导出/高亮。
7. `.desktop`/性能/文档。

## 10. 参考

- CommonMark：<https://commonmark.org/>
- GFM：<https://github.github.com/gfm/>
- `pulldown-cmark`：<https://docs.rs/pulldown-cmark>
- `ammonia`：<https://docs.rs/ammonia>
- CodeMirror 6：<https://codemirror.net/>
