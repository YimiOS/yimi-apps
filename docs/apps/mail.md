# Yimi Mail 开发计划

> **2026-11-29**：Tauri 应用 UI 从 Semi 改为 **TDesign**（`tdesign-react` / `tdesign-icons-react`）；本文中的 Semi 组件名按 TDesign 对应组件理解。
>
> 状态：计划，未开工
> 优先级：P3 / Wave 4
> 推荐技术：**Tauri 2 + Rust 后端 `yimi-mail-core`**
> 目录：`apps/mail/`（前端 `src/`，后端 `src-tauri/`）
> app_id：`yimi-mail`（Tauri identifier `dev.yimi.mail`）
> 依赖：`yimi-mail-core`、Tauri 2、React/Semi
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **Tauri + Rust 后端**做邮件客户端：IMAP/SMTP、多账户、本地 SQLite 缓存、MIME 解析、HTML 清洗、附件、搜索、撰写/回复/转发、草稿、通知、OAuth2。

这是整个计划里**最大的单体应用**（6–10 周），也是唯一一个明确放到 Wave 4 的应用。原因：它不是离开 KDE 的必要条件（Thunderbird/网页邮箱可用），且安全/协议复杂度高，先做会拖住 Terminal/Files。

**核心安全原则**：邮件正文是不可信 HTML。后端清洗 + 前端 sandbox iframe + CSP + 默认阻止远程图片，四层都要有。

## 2. 目标与非目标

### 目标

- 多账户：IMAP + SMTP；TLS；应用密码/授权码；OAuth2（Gmail/Outlook，P1）。
- 文件夹同步：收件箱/已发送/草稿/垃圾箱/自定义文件夹；未读数。
- 邮件列表：发件人/主题/时间/摘要/附件/未读/星标。
- 阅读：纯文本/HTML（清洗）、附件下载/打开、内嵌图片、链接确认。
- 撰写：新邮件/回复/全部回复/转发；收件人/抄送/密送；附件；草稿自动保存；签名。
- 搜索：主题/发件人/收件人/正文（FTS5）。
- 线程：References/In-Reply-To；回退主题归一化。
- 本地缓存/离线阅读；同步队列；断网可写草稿。
- 通知：新邮件桌面通知；点击打开。
- 密码/令牌存 Secret Service（keyring），**不落 SQLite/JSON/日志**。
- 安装为 `/usr/local/bin/yimi-mail`；MIME `x-scheme-handler/mailto`。

### 非目标（本阶段不做）

- Exchange/EWS、CalDAV/CardDAV、日历/联系人同步。
- PGP/S/MIME 端到端加密（P2，需专门设计）。
- 服务端规则/过滤、垃圾邮件训练（P2）。
- 插件系统、模板市场、团队共享邮箱。
- 完整 HTML 邮件客户端（复杂 CSS/JS）；邮件里的 JS 永远不执行。

## 3. 现状与复用

- 系统未装 Thunderbird；KMail 是 KDE 的，不作为依赖。
- `apps/settings` 是现有 Tauri 2 参考：命令、capabilities、Semi UI、打包。
- 复用：
  - `yimi-platform`：XDG 路径、通知、keyring、日志。
  - `yimi-appkit` 不适用（Tauri 前端用 Semi）。
  - `desktop-index`：附件“用其他应用打开”（可选）。
- 不能复用：任何 KDE KMail/Akonadi 存储。

## 4. 技术方案

### 4.1 架构

```
apps/mail/src/                 React + Semi
  App.tsx                      三栏：文件夹/列表/阅读
  accounts/                    账户设置向导
  compose/                     撰写窗口
  reader/                      阅读器（sandbox iframe）
  api.ts                       invoke/event 封装

apps/mail/src-tauri/           Tauri 2 命令层
  lib.rs                       #[tauri::command] → mail-core
  capabilities/                最小权限

crates/mail-core/              无 Tauri/GTK
  account.rs                   账户配置/校验
  imap.rs                      IMAP 连接/文件夹/UID/IDLE
  smtp.rs                      SMTP 发送
  sync.rs                      同步调度/增量/队列
  mime.rs                      MIME 解析/附件/内嵌图
  store.rs                     SQLite schema/migrations
  search.rs                    FTS5
  sanitize.rs                  HTML 清洗/远程内容策略
  thread.rs                    References/In-Reply-To 线程
  keyring.rs                   Secret Service
  oauth.rs                     OAuth2（P1）
  error.rs                     统一错误
```

### 4.2 账户与协议

- 账户字段：`id/name/email/username/imap_host/imap_port/imap_tls/smtp_host/smtp_port/smtp_tls/auth_kind`。
- 认证：
  - 应用密码/授权码（MVP）。
  - OAuth2（P1）：`oauth2` crate + loopback redirect；Gmail/Outlook provider 配置；refresh token 存 keyring。
- IMAP：
  - `imap` crate（阻塞）放专用线程/线程池；不要阻塞 Tauri 主线程。
  - `SELECT` 文件夹；`UIDVALIDITY`/`UIDNEXT`；`FETCH` 头/结构/正文按需。
  - 增量：记录每个文件夹的 `UIDVALIDITY` + 最后 `UID`；`UID FETCH <last+1>:*`。
  - 标志：`\Seen`/`\Flagged`/`\Deleted`；`STORE` 更新。
  - IDLE：P1；MVP 轮询（默认 5 分钟，可配）。
- SMTP：
  - `lettre`（rustls）；`Message-ID`/`In-Reply-To`/`References` 正确生成。
  - 发送成功后再写“已发送”/更新草稿；失败保留草稿并提示。
- 超时/重试/限流：每个账户串行同步；指数退避；错误分类（网络/认证/协议）。

### 4.3 MIME 与 HTML 安全

- `mail-parser` 解析：multipart/alternative、mixed、related；`text/plain`、`text/html`、附件。
- 附件：文件名清洗（路径穿越）、大小限制、保存到 `~/.cache/yimi/mail/attachments/<hash>/`；打开用 `xdg-open`，先确认。
- 内嵌图片：`cid:` → 从 related part 取 → data URL（限制大小/类型）。
- HTML 清洗（后端 `ammonia`）：
  - 允许基本排版标签/属性；删除 `script/iframe/object/embed/form/input/meta/link`。
  - 删除 `on*` 事件、`javascript:`/`data:`（除图片 data URL）、`style` 中的 `url()`/`expression`。
  - 链接加 `rel="noopener noreferrer"`，点击前确认域名。
- 前端渲染：
  - 在 `<iframe sandbox srcdoc="...">` 中渲染；**不加** `allow-scripts`；`allow-same-origin` 不要与 scripts 同开。
  - Tauri CSP 限制 `frame-src`/`img-src`；`srcdoc` 内容只允许内联样式/图片。
  - 默认阻止远程图片/跟踪像素；顶部提示“显示图片”，按发件人白名单（P1）。
- 永远不在应用主 WebView 直接 `innerHTML` 渲染邮件。

### 4.4 数据模型

`~/.local/share/yimi/mail/mail.db`（SQLite WAL）：

```sql
accounts(id, name, email, imap_host, imap_port, imap_tls, smtp_host, smtp_port, smtp_tls, auth_kind, username)
folders(id, account_id, name, delimiter, uidvalidity, uidnext, last_synced)
messages(id, account_id, folder_id, uid, message_id, thread_id, subject, from_addr, to_addrs,
         cc_addrs, date, flags, size, has_attachments, snippet, body_text, body_html_sanitized)
threads(id, account_id, subject_norm, last_date)
attachments(id, message_id, filename, mime, size, cache_path)
drafts(id, account_id, to_addrs, cc_addrs, subject, body, updated_at)
contacts(id, name, email, last_used)
messages_fts USING fts5(subject, from_addr, to_addrs, body_text, content='messages', content_rowid='id')
```

- 正文缓存：`body_text` + 清洗后的 `body_html_sanitized`；原始 HTML 不长期存（或加密存，P2）。
- 附件缓存单独目录，LRU 清理。
- 迁移用 `user_version`。

### 4.5 搜索/线程

- FTS5 索引主题/发件人/收件人/正文文本；中文分词用 `unicode61`（够用）或 `simple`。
- 线程：优先 `References`/`In-Reply-To`；缺失时按 `subject_norm`（去 Re:/Fwd:/列表标签）+ 时间窗归并。
- 搜索结果高亮；点击跳到邮件。

### 4.6 同步与离线

- 每个账户一个 sync worker；Tauri 事件推送进度/新邮件。
- 启动：加载本地缓存 → 后台增量同步。
- 离线：可读缓存、写草稿；发送进队列，联网重试。
- 冲突：服务器标志为准；本地草稿单独存。
- 删除：移到垃圾箱（IMAP `\Deleted` + expunge 策略）；永久删除二次确认。

### 4.7 UI

- 三栏：文件夹侧栏 / 邮件列表 / 阅读器（可折叠）。
- 列表：发件人、主题、摘要、时间、未读圆点、星标、附件图标；多选/批量已读/删除。
- 阅读器：头部（发件人/收件人/时间）、正文 iframe、附件条、回复/转发/删除/标星。
- 撰写：独立窗口/模态；收件人 chips；主题；正文（MVP 纯文本 + HTML 预览；P1 富文本）；附件；保存草稿；发送。
- 账户向导：邮箱/密码或 OAuth；自动探测 IMAP/SMTP（P1）；测试连接。
- 设置：签名、同步间隔、通知、远程图片策略、附件缓存上限。
- 空状态/错误态/离线态。

### 4.8 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| Tauri 2 | 应用壳 | MIT/Apache |
| React 19 + Semi 2.104.0 | UI | MIT |
| `imap` | IMAP | Apache-2.0/MIT |
| `lettre` | SMTP | MIT/Apache |
| `mail-parser` | MIME | Apache-2.0/MIT |
| `ammonia` | HTML 清洗 | MIT |
| `rusqlite`（bundled） | 缓存/搜索 | MIT |
| `keyring` / Secret Service | 密码/令牌 | MIT/Apache |
| `oauth2`（P1） | OAuth2 | MIT/Apache |
| `zbus` | 通知 | MIT |
| `yimi-mail-core` | 后端 | MIT |

## 5. 功能范围

### MVP

- 单账户 IMAP/SMTP（应用密码/授权码）。
- 文件夹列表/同步；邮件列表；阅读纯文本/HTML（清洗）；附件下载。
- 撰写/回复/转发/发送；草稿。
- 本地缓存/离线阅读；搜索（主题/发件人/正文）。
- 密码存 keyring；通知。
- `.desktop`/`mailto`。

### P1

- 多账户；OAuth2（Gmail/Outlook）。
- 线程视图；星标/未读/批量操作；远程图片白名单。
- 富文本撰写；签名；联系人自动补全。
- IDLE/更快的同步；附件缓存 LRU。

### P2

- PGP/S/MIME、过滤规则、垃圾邮件、日历/联系人、模板、共享邮箱、离线发送队列增强。

## 6. 里程碑

### M0：账户 + 列表（1–1.5 周）

- [ ] `apps/mail` Tauri 骨架；`yimi-mail-core` 账户/连接。
- [ ] IMAP 登录、文件夹列表、最近 N 封邮件头。
- [ ] SQLite schema/迁移；keyring 存密码。
- **验收**：连接一个真实 IMAP 账户（测试账户），列出收件箱 50 封；重启不丢账户。

### M1：阅读 + 附件（1.5–2 周）

- [ ] 拉取正文；MIME 解析；纯文本/HTML 清洗。
- [ ] sandbox iframe 渲染；远程图片默认阻止。
- [ ] 附件下载/打开；内嵌图。
- **验收**：阅读 HTML 邮件无脚本执行；XSS fixture 被清洗；附件可保存/打开。

### M2：撰写 + 发送（1.5–2 周）

- [ ] 新邮件/回复/全部回复/转发；收件人/抄送/密送。
- [ ] SMTP 发送；Message-ID/References；已发送/草稿。
- [ ] 草稿自动保存；失败保留。
- **验收**：给自己发一封带附件的邮件；回复线程正确；断网保留草稿。

### M3：同步/搜索/线程（1.5–2 周）

- [ ] 增量同步/标志/删除/垃圾箱；离线。
- [ ] FTS5 搜索；线程归并。
- [ ] 通知。
- **验收**：10k 封邮件搜索 <200ms；离线可读；新邮件通知。

### M4：OAuth2/多账户/打磨（1–2 周）

- [ ] OAuth2（至少一个 provider）；多账户。
- [ ] 远程图片白名单；联系人补全；性能/打包。
- **验收**：Gmail/Outlook OAuth 登录；两个账户并行同步；连续使用一周。

## 7. 测试计划

- 单元：MIME fixture（multipart/alternative/related、附件、编码）；线程归并；HTML 清洗（XSS/远程图片/链接）；FTS；数据库迁移。
- 集成：本地 IMAP/SMTP 测试服务器（Dovecot/GreenMail，可选）；真实账户手工验收；断网/重连。
- 安全：XSS payload、`javascript:` 链接、`cid:` 路径穿越、超大附件、恶意文件名。
- 性能：10k 封列表/搜索；同步；启动；RSS。
- 回归：`pnpm typecheck/lint/build`；`cargo test/clippy`。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| HTML 邮件 XSS | 后端清洗 + sandbox iframe + CSP + 默认禁远程内容；安全测试 |
| OAuth2 应用注册/审核 | 先支持应用密码；OAuth 作为 P1，按 provider 文档申请 |
| 提供商 IMAP 差异 | 用标准命令；记录 Gmail/Outlook/Fastmail 差异；可配置 |
| 大邮箱同步慢 | 增量 UID + 头优先 + 正文按需；分页 |
| IDLE/长连接复杂 | MVP 轮询；P1 IDLE；断线重连 |
| 附件/内嵌图内存 | 流式/大小限制；缓存 LRU |
| 密码泄漏 | keyring；日志脱敏；不写 SQLite |
| Tauri CSP 与 iframe | 先做最小 `srcdoc` spike；CSP 逐步收紧 |
| 范围失控（加密/日历/规则） | 严格 MVP；P2 单列 |

**备选**：如果 Tauri 的 WebView 安全模型无法满足（CSP/iframe 限制），改为 GTK4 + WebKitGTK 消息视图（仍用 `mail-core`）；不要在主 WebView 直接渲染邮件 HTML。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认 Tauri 2 构建环境。
2. 建 `apps/mail`（Tauri + React/Semi）和 `crates/mail-core`。
3. 账户模型 + keyring + IMAP 连接 spike（测试账户）。
4. SQLite schema/迁移 + 文件夹/邮件头入库。
5. 三栏 UI（文件夹/列表/阅读占位）。
6. MIME 解析 + HTML 清洗 + sandbox iframe。
7. 撰写/发送/草稿。
8. 同步/搜索/线程/通知。
9. 安全测试与真实账户验收；更新本分册。

## 10. 参考

- IMAP RFC 3501/9051；SMTP RFC 5321；MIME RFC 2045–2049
- `imap` crate：<https://docs.rs/imap>
- `lettre`：<https://docs.rs/lettre>
- `mail-parser`：<https://docs.rs/mail-parser>
- `ammonia`：<https://docs.rs/ammonia>
- MPRIS 不需要；通知用 `org.freedesktop.Notifications`
- Tauri CSP：<https://v2.tauri.app/security/csp/>
- Secret Service：<https://specifications.freedesktop.org/secret-service-spec/>
