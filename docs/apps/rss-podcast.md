# Yimi Feeds 开发计划（RSS / Podcast）

> **2026-11-29**：Tauri 应用 UI 从 Semi 改为 **TDesign**（`tdesign-react` / `tdesign-icons-react`）；本文中的 Semi 组件名按 TDesign 对应组件理解。
>
> 状态：计划，未开工
> 优先级：P4（已选，长尾）
> 推荐技术：**Tauri 2 + Rust 抓取/解析（`feed-rs`）+ SQLite**
> 目录：`apps/feeds/`
> app_id：`yimi-feeds`（Tauri identifier `dev.yimi.feeds`）
> 依赖：Tauri 2、React/Semi、`feed-rs`、`reqwest`、`rusqlite`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **Tauri** 做 RSS/Atom 阅读器，后续加播客：订阅、文件夹、未读/星标、搜索、OPML 导入导出；播客音频用 HTML5 `<audio>`（MVP）或 GStreamer（P1）。

阅读器是内容型 UI，Tauri 合适；Rust 后端负责抓取、解析、去重、缓存和 HTML 清洗。

## 2. 目标与非目标

### 目标

- 订阅 RSS/Atom（URL/OPML）；文件夹/标签。
- 文章列表：标题/来源/时间/摘要/未读/星标。
- 阅读：抓取正文（feed 内容或全文，P1）、HTML 清洗、链接确认。
- 未读/已读/全部已读/星标；搜索。
- 刷新：手动/定时；失败重试/错误提示。
- 播客：识别 enclosure，播放/下载（P1）。
- 安装为 `/usr/local/bin/yimi-feeds`；`.desktop`。

### 非目标（本阶段不做）

- 在线服务/账号/多端同步（P2 可 WebDAV）。
- 推荐算法/社交/评论。
- 全文抓取所有网站（P1 可选 readability）。
- 视频播客/直播。
- 与 KDE Akregator 集成。

## 3. 现状与复用

- 系统没有 Yimi RSS 阅读器；Akregator/网页可过渡。
- 复用 `yimi-platform`（XDG/通知）；Tauri 前端 Semi。
- 不依赖 KDE Akregator/Akonadi。

## 4. 技术方案

### 4.1 架构

```
apps/feeds/src/               React + Semi
  App.tsx                     侧栏（文件夹/订阅）+ 列表 + 阅读
  reader/                     文章渲染（sandbox iframe）
  podcasts/                   播放器（P1）
  api.ts                      invoke 封装

apps/feeds/src-tauri/         Tauri 2
  lib.rs                      subscribe/refresh/mark/search
crates/feeds-core/            无 Tauri/GTK
  fetch.rs                    HTTP/ETag/Last-Modified/超时
  parse.rs                    feed-rs → 统一模型
  store.rs                    SQLite schema/migrations
  search.rs                   FTS5
  sanitize.rs                 HTML 清洗
  opml.rs                     OPML 导入/导出
  podcast.rs                  enclosure/下载（P1）
```

### 4.2 抓取/解析

- `reqwest`（rustls）+ 超时 + 重定向限制；User-Agent `YimiFeeds/<version>`。
- 条件请求：`ETag`/`If-Modified-Since`；304 不更新。
- `feed-rs` 解析 RSS 0.9x/1.0/2.0、Atom、JSON Feed（若支持）。
- 统一模型：feed(id,title,site_url,icon_url)、entry(id,guid,title,link,published,updated,summary,content,author,enclosures)。
- 去重：`guid` 优先，否则 `link + published` 哈希。
- 刷新：手动/每 15/30/60 分钟；串行/限制并发；失败退避。
- 图标：feed icon/favicon 缓存到 `~/.cache/yimi/feeds/icons/`。

### 4.3 存储

`~/.local/share/yimi/feeds/feeds.db`（SQLite WAL）：

```sql
feeds(id, url, title, site_url, folder_id, icon_path, last_fetched, etag, last_modified)
folders(id, name, position)
entries(id, feed_id, guid, title, link, published, updated, author, summary, content,
        read, starred, fetched_at)
enclosures(id, entry_id, url, mime, length, duration)
entries_fts USING fts5(title, summary, content, content='entries', content_rowid='id')
```

- 正文缓存限制（如每篇 512KB）；清理旧文章（保留 N 天/条）。
- 已读/星标本地；P2 同步。

### 4.4 阅读/安全

- Feed 内容是不可信 HTML；`ammonia` 清洗：
  - 允许排版/图片/链接；删除 script/iframe/form/on*。
  - 远程图片默认允许？阅读器通常允许；隐私模式可默认阻止（P1）。
  - 链接外部打开，确认域名（P1）。
- 前端在 sandbox iframe 渲染（同 Mail 的策略），不加 scripts。
- 全文抓取（P1）：readability 算法（Rust `readability` crate? 或前端 `@mozilla/readability`）；只对用户点击的文章。
- 播客音频：HTML5 `<audio>`（MP3/AAC）MVP；GStreamer（P1，格式/后台播放）。

### 4.5 UI

- 三栏：文件夹/订阅 / 文章列表 / 阅读。
- 列表：未读圆点、标题、来源、时间、摘要、星标。
- 阅读：标题/来源/时间/正文；已读自动标记（延迟 1s）；原文链接。
- 工具栏：刷新、全部已读、搜索、视图切换。
- OPML：导入/导出；订阅 URL 校验。
- 播客（P1）：播放条、进度、下载、队列。
- 空状态/错误/离线缓存。

### 4.6 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| Tauri 2 | 应用壳 | MIT/Apache |
| React 19 + Semi 2.104.0 | UI | MIT |
| `feed-rs` | RSS/Atom 解析 | MIT/Apache |
| `reqwest`（rustls） | HTTP | MIT/Apache |
| `rusqlite`（bundled） | 存储 | MIT |
| `ammonia` | HTML 清洗 | MIT |
| `quick-xml`（OPML） | OPML | MIT |
| `yimi-platform` | XDG | MIT |

## 5. 功能范围

### MVP

- 订阅 RSS/Atom；文件夹；文章列表/阅读；已读/星标。
- 手动/定时刷新；OPML 导入导出；搜索。
- HTML 清洗；离线缓存。
- `.desktop`。

### P1

- 播客识别/播放/下载；全文抓取；图标缓存；通知。
- 隐私模式（阻止远程图片）；键盘快捷键；未读计数。
- 清理策略；导入失败报告。

### P2

- 同步（WebDAV/自建）；规则/过滤；推荐；视频播客；分享。

## 6. 里程碑

### M0：订阅/抓取/列表（3–5 天）

- [ ] Tauri 骨架；`feeds-core` fetch/parse/store。
- [ ] 订阅 URL → 文章列表；手动刷新。
- **验收**：订阅 5 个 feed；文章去重/排序正确。

### M1：阅读/已读/星标（3–5 天）

- [ ] 阅读视图 + HTML 清洗；已读/星标；OPML。
- [ ] 搜索；错误/空态。
- **验收**：阅读 100 篇文章；XSS fixture 被清洗；OPML 往返。

### M2：文件夹/定时/播客（3–5 天）

- [ ] 文件夹/排序；定时刷新；图标缓存。
- [ ] 播客 enclosure/播放/下载。
- **验收**：文件夹切换；播客可播放；刷新不重复。

### M3：打磨/打包（2–3 天）

- [ ] 性能：10k 文章列表/搜索；启动；RSS。
- [ ] `.desktop`/`--version`/文档。
- **验收**：用户用 Yimi Feeds 替代 Akregator/网页 RSS。

## 7. 测试计划

- 单元：feed 解析（RSS/Atom/异常）；去重；OPML；FTS；HTML 清洗；enclosure。
- 集成：真实 feed（限流）；ETag/304；断网；错误 XML。
- GUI：订阅/列表/阅读/星标/文件夹/播客。
- 性能：10k 文章；刷新；搜索。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| Feed 格式差异 | `feed-rs` + fixture；容错 |
| HTML XSS | ammonia + sandbox iframe；安全测试 |
| 图片/正文缓存膨胀 | 限制/清理；LRU |
| 播客音频格式 | HTML5 audio MVP；GStreamer P1 |
| 刷新频率/限流 | 串行/退避；尊重 Cache-Control |
| 全文抓取质量 | P1；readability；失败回退摘要 |
| 同步 | P2；先本地 |

**备选**：如果 Tauri 的 `<audio>` 播客支持不足，P1 用 Rust GStreamer 播放（新增 `feeds-player` 进程/命令）；不要用 libmpv（GPL）。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 建 `apps/feeds` Tauri 骨架 + `feeds-core`。
3. fetch/parse/store + 单测（fixture feed）。
4. 订阅/列表/阅读/已读。
5. OPML/搜索/文件夹/定时。
6. 播客/图标/清理。
7. `.desktop`/性能/文档。

## 10. 参考

- RSS 2.0：<https://www.rssboard.org/rss-specification>
- Atom：<https://datatracker.ietf.org/doc/html/rfc4287>
- OPML：<https://opml.org/spec2.opml>
- `feed-rs`：<https://docs.rs/feed-rs>
- `ammonia`：<https://docs.rs/ammonia>
- Akregator（仅 UX）：<https://apps.kde.org/akregator/>
