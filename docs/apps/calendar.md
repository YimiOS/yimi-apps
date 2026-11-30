# Yimi Calendar 开发计划

> 状态：计划，未开工
> 优先级：P2 / Wave 3
> 推荐技术：**原生 GTK4 + SQLite + iCalendar（Rust）**
> 目录：`apps/native/yimi-calendar/`
> app_id：`yimi-calendar`
> 依赖：`yimi-appkit`、`yimi-platform`、`icalendar`、`rrule`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4** 做本地日历：月/周/日视图、事件增删改、提醒、ICS 导入导出。数据先存本地 SQLite，**MVP 不做 CalDAV/Google 同步**；等本地可用后再接同步。

现有 React 月历原型（`packages/calendar`）只参考布局和日期逻辑；它的 `events.ts` 是假数据，不能复用。

## 2. 目标与非目标

### 目标

- 月视图、周视图、日视图；今天/上一月/下一月。
- 事件：标题、开始/结束、全天、地点、描述、日历/颜色、提醒。
- 重复事件：每天/每周/每月/每年、结束条件、例外日期（P1）。
- 提醒：应用运行时通知（MVP）；后台提醒（P1，systemd user timer/daemon）。
- ICS 导入/导出（单事件/整个日历）。
- 多日历（个人/工作），可见性/颜色。
- 搜索事件。
- 安装为 `/usr/local/bin/yimi-calendar`；MIME `text/calendar`。

### 非目标（本阶段不做）

- CalDAV/Google/Outlook 同步（P2）。
- 会议邀请/参与者/资源预订。
- 任务/待办（P2 可加）。
- 自然语言输入、AI 日程。
- 与 KOrganizer/Akonadi 集成。

## 3. 现状与复用

- `packages/calendar`：`MonthCalendar`、`CalendarApp`、`events.ts`（假数据）、`dateFormat.ts`。
- `apps/desktop` 里的日历是原型，只参考布局。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG/通知）。
- 日期库候选：`chrono` + `chrono-tz`；ICS：`icalendar`；重复：`rrule`（先 spike 许可/维护）。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ CalendarWindow（AdwApplicationWindow）
      ├─ AdwHeaderBar（今天/视图切换/新建/搜索）
      ├─ AdwNavigationSplitView
      │   ├─ 侧栏：日历列表（可见性/颜色）、小月历
      │   └─ 内容：月/周/日视图
      ├─ 事件对话框（新建/编辑）
      └─ 提醒通知

calendar-core（无 GTK）
  ├─ model.rs        Event/Calendar/Reminder
  ├─ store.rs        SQLite schema/migrations
  ├─ recurrence.rs   RRULE/EXDATE 展开
  ├─ ics.rs          导入/导出
  ├─ query.rs        按时间范围/搜索
  └─ reminder.rs     到期计算/去重
```

### 4.2 数据模型

`~/.local/share/yimi/calendar/calendar.db`：

```sql
calendars(id, name, color, visible, created_at)
events(
  id, calendar_id, uid, summary, description, location,
  start_utc, end_utc, all_day, tzid,
  rrule, exdate, reminder_minutes, created_at, updated_at
)
reminders(event_id, trigger_utc, notified)
```

- 时间存 UTC + `tzid`；全天事件用本地日期（不存 UTC，避免跨时区漂移）。
- `uid` 用于 ICS 同步/导入去重。
- `rrule` 存原始字符串；展开用 `rrule` crate；`exdate` 存逗号分隔。
- 迁移用 `user_version`。

### 4.3 视图

- 月视图：7×6 网格；每天显示最多 3 条 + “+N”；点击日期切换选中；点击事件打开编辑。
- 周视图：7 列 × 24 小时时间网格；事件块定位；重叠事件并排（P1）。
- 日视图：单日议程列表 + 时间网格。
- 侧栏：日历复选框/颜色；小月历。
- 事件对话框：标题/日历/开始/结束/全天/地点/描述/提醒/重复。
- 键盘：`Ctrl+N` 新建、`T` 今天、`←/→` 切换周期、`Delete` 删除、`Ctrl+F` 搜索。
- 颜色：日历颜色 + 事件颜色；深色主题对比度。

### 4.4 重复与提醒

- 展开范围：当前视图 ± 1 个月；不要一次展开 100 年。
- RRULE：`FREQ/INTERVAL/COUNT/UNTIL/BYDAY/BYMONTHDAY`；例外 `EXDATE`。
- 修改重复事件：仅此事件/此后所有/整个系列（P1）；MVP 只支持整个系列 + 删除单次例外（P2）。
- 提醒：
  - MVP：应用运行时 `glib::timeout_add_seconds` 检查未来 60s；发 `org.freedesktop.Notifications`；去重。
  - P1：`systemd` user timer 每分钟调用 `yimi-calendar --check-reminders`（需要应用安装时注册）；或常驻 daemon。
- 休眠/唤醒后补发：记录 `notified`，唤醒时检查过期未发。

### 4.5 ICS

- 导入：解析 `VEVENT`/`VTIMEZONE`；UID 去重；冲突提示；导入到指定日历。
- 导出：整个日历/单事件；`PRODID` 标 Yimi；保留 UID/RRULE。
- 编码：UTF-8；行折叠/转义按 RFC 5545。
- 时区：`VTIMEZONE` 解析（P1）；MVP 用 IANA `tzid` + `chrono-tz`。

### 4.6 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口/侧栏 | MIT |
| `chrono` + `chrono-tz` | 日期/时区 | MIT/Apache |
| `icalendar` | ICS | MIT/Apache |
| `rrule` | 重复展开 | 先 spike 许可/维护 |
| `rusqlite`（bundled） | 存储 | MIT |
| `yimi-appkit`/`yimi-platform` | 骨架/通知 | MIT |

## 5. 功能范围

### MVP

- 月视图；今天/切换月份；侧栏日历。
- 事件 CRUD；全天；提醒（应用运行）。
- 本地 SQLite；搜索标题。
- ICS 导入/导出。
- `.desktop`/MIME。

### P1

- 周/日视图；重复事件；多日历颜色；后台提醒。
- 事件拖拽改时间（P1）；冲突提示。
- 导入冲突/UID 去重；时区。

### P2

- CalDAV/Google/Outlook；任务；邀请；自然语言；打印/ agenda 导出。

## 6. 里程碑

### M0：月视图 + 事件 CRUD（3–5 天）

- [ ] workspace、窗口、app_id、日志。
- [ ] SQLite schema/迁移；事件模型/查询。
- [ ] 月视图渲染；新建/编辑/删除事件。
- **验收**：真实创建一周事件；重启保留；月视图正确。

### M1：提醒/ICS/搜索（1 周）

- [ ] 提醒（应用运行）+ 通知。
- [ ] ICS 导入/导出。
- [ ] 搜索；侧栏日历。
- **验收**：导入 Google 导出的 ICS 正确；提醒按时弹出；导出可被其他客户端读取。

### M2：周/日视图/重复（1–1.5 周）

- [ ] 周/日视图；事件块定位。
- [ ] RRULE/EXDATE；重复事件编辑。
- [ ] 后台提醒（systemd timer/daemon）。
- **验收**：每周重复事件显示正确；修改系列生效；休眠唤醒补发。

### M3：打磨/打包（3–5 天）

- [ ] 性能：1000 事件月视图；启动；RSS。
- [ ] `.desktop`/MIME/`--version`/默认日历。
- **验收**：用户用 Yimi Calendar 替代 KOrganizer 一周。

## 7. 测试计划

- 单元：日期/时区/DST；RRULE 展开；EXDATE；ICS 解析/序列化；提醒到期/去重；SQLite 迁移。
- 集成：fixture ICS（Google/Apple/Outlook）；导入冲突；导出回读。
- GUI：月/周/日视图；事件 CRUD；提醒；键盘。
- 性能：1000/10000 事件查询与渲染。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| RRULE 复杂度 | MVP 只支持常用规则；复杂规则原样保留；P1 扩展 |
| 时区/DST | 用 `chrono-tz`；全天事件用本地日期；测试 DST 边界 |
| 后台提醒 | MVP 仅应用运行；P1 systemd timer；文档写清 |
| ICS 兼容性 | 用真实客户端 fixture；UID/时区/折叠测试 |
| 与 KOrganizer 数据 | 不做 Akonadi；ICS 导入是迁移路径 |
| 周视图布局复杂 | P1；MVP 月+议程 |
| 通知去重 | `notified` 表 + 事件 UID/时间 key |

**备选**：如果 `rrule` crate 不可用，自己实现常用规则（DAILY/WEEKLY/MONTHLY/YEARLY + COUNT/UNTIL/BYDAY），复杂规则保留不展开。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 建 `apps/native/yimi-calendar` + `calendar-core`。
3. SQLite schema/迁移 + 事件 CRUD + 单测。
4. 月视图渲染 + 事件对话框。
5. 提醒/通知。
6. ICS 导入/导出。
7. 周/日视图/重复。
8. `.desktop`/性能/文档。

## 10. 参考

- iCalendar RFC 5545：<https://datatracker.ietf.org/doc/html/rfc5545>
- `icalendar` crate：<https://docs.rs/icalendar>
- `rrule` crate：<https://docs.rs/rrule>
- `chrono-tz`：<https://docs.rs/chrono-tz>
- 现有原型（仅 UX）：`packages/calendar/`
- KOrganizer（仅 UX）：<https://apps.kde.org/korganizer/>
