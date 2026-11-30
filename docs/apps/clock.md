# Yimi Clock 开发计划

> 状态：计划，未开工
> 优先级：P3 / Wave 3
> 推荐技术：**原生 GTK4（Rust）**
> 目录：`apps/native/yimi-clock/`
> app_id：`yimi-clock`
> 依赖：`yimi-appkit`、`yimi-platform`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4** 做时钟应用：大时钟/日期、世界时钟、计时器、秒表、闹钟。MVP 做前四个；闹钟/后台提醒放 P1（需要 systemd user timer 或常驻 daemon）。

## 2. 目标与非目标

### 目标

- 时钟：大号时间/日期/星期；12/24 小时；秒显示。
- 世界时钟：多城市；时区/时差；排序。
- 计时器：时/分/秒；开始/暂停/重置；结束通知；预设。
- 秒表：开始/暂停/重置/计次；毫秒显示。
- 闹钟（P1）：每天/工作日/自定义；贪睡；通知；后台。
- 持久化：计时器/秒表/闹钟重启恢复。
- 安装为 `/usr/local/bin/yimi-clock`；`.desktop`。

### 非目标（本阶段不做）

- 世界时间会议规划/时区转换器。
- 番茄钟/习惯打卡（P2 可加）。
- 与日历事件联动（P2）。
- 智能家居/语音。

## 3. 现状与复用

- 系统有 KClock/GNOME Clocks 可过渡。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG/通知）。
- 日期/时区用 `chrono` + `chrono-tz`；UI 用 GLib timeout。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ ClockWindow（AdwApplicationWindow）
      ├─ AdwViewSwitcher（时钟/世界时钟/计时器/秒表/闹钟）
      ├─ 大显示/控制
      └─ 通知/声音

clock-core（无 GTK）
  ├─ timer.rs       剩余时间/状态/结束时间
  ├─ stopwatch.rs   累计/计次
  ├─ alarm.rs       重复规则/下次触发/贪睡
  ├─ world.rs       城市/时区/时差
  └─ persist.rs     JSON 状态
```

### 4.2 时间与通知

- 时钟：每秒 `glib::timeout_add_seconds_local` 更新；显示用 `chrono::Local`。
- 世界时钟：`chrono_tz::Tz` 城市列表（内置常用城市 + 搜索）；显示当地时间和与本地时差。
- 计时器：记录 `end_at`（UTC/Instant）+ 暂停剩余；每秒更新；结束发 `org.freedesktop.Notifications` + 声音（可选）。
- 秒表：`Instant` 累计 + 暂停；计次列表；毫秒显示（刷新 30–60ms，仅在秒表视图）。
- 闹钟（P1）：
  - 数据：时间、重复（每天/工作日/周末/自定义）、启用、贪睡分钟、声音。
  - 应用运行时：每分钟检查下次触发；通知 + 贪睡。
  - 后台：`systemd` user timer 每分钟调用 `yimi-clock --check-alarms`；或常驻 daemon（P1）。
  - 休眠/唤醒：记录上次检查；唤醒补发过期闹钟（只补最近一个）。
- 持久化：`~/.local/state/yimi/clock/state.json`（计时器/秒表/闹钟）；`~/.config/yimi/clock/config.toml`（12/24h、城市、声音）。

### 4.3 UI

- 顶部 `AdwViewSwitcher` + `AdwViewStack`。
- 时钟：大号时间（等宽数字）、日期、星期；全屏/专注模式（P1）。
- 世界时钟：卡片列表（城市/时间/时差/昼夜图标）；添加/删除/排序。
- 计时器：数字输入/预设（1/5/10/25 分钟）；开始/暂停/重置；进度环（P1）。
- 秒表：大号毫秒；开始/暂停/计次/重置；计次列表。
- 闹钟：列表（时间/重复/开关）；新建/编辑；贪睡。
- 键盘：空格开始/暂停、`R` 重置、`L` 计次。
- 深色主题；数字字体（等宽/大字号）。

### 4.4 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口/视图 | MIT |
| `chrono` + `chrono-tz` | 时间/时区 | MIT/Apache |
| `serde`/`serde_json` | 持久化 | MIT/Apache |
| `yimi-appkit`/`yimi-platform` | 骨架/通知 | MIT |

## 5. 功能范围

### MVP

- 时钟/日期；世界时钟；计时器；秒表。
- 开始/暂停/重置/计次；结束通知。
- 持久化；`.desktop`。

### P1

- 闹钟（应用运行 + systemd 后台）；贪睡；重复规则。
- 全屏/专注；声音选择；计时器预设。
- 世界城市搜索/排序。

### P2

- 番茄钟/习惯；日历联动；多计时器；主题。

## 6. 里程碑

### M0：时钟/世界时钟（2–3 天）

- [ ] 窗口/视图切换；大时钟。
- [ ] 世界时钟城市/时区/时差。
- **验收**：时间正确；时区/时差正确；跨午夜更新。

### M1：计时器/秒表（3–5 天）

- [ ] 计时器开始/暂停/重置/结束通知。
- [ ] 秒表/计次/毫秒。
- **验收**：10 分钟计时器准时；秒表计次正确；暂停恢复。

### M2：闹钟/持久化（3–5 天）

- [ ] 闹钟 CRUD/重复/贪睡；应用运行通知。
- [ ] systemd 后台检查；休眠唤醒补发。
- **验收**：闹钟按时通知；重启恢复；贪睡生效。

### M3：打磨/打包（2–3 天）

- [ ] `.desktop`/`--version`/性能。
- **验收**：用户用 Yimi Clock 替代 KClock/GNOME Clocks。

## 7. 测试计划

- 单元：计时器剩余/结束；秒表累计；闹钟下次触发/重复/贪睡；时区/DST；持久化 JSON。
- 集成：10 分钟计时器（可缩短）；系统通知；休眠模拟（改系统时间/暂停进程）。
- GUI：视图切换/键盘/全屏。
- 性能：秒表 60fps 刷新 CPU；长时间运行。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| 后台闹钟 | MVP 应用运行；P1 systemd timer；文档写清 |
| 休眠/唤醒 | 记录时间戳；唤醒补发最近一个；测试 |
| 时区/DST | `chrono-tz`；测试边界 |
| 秒表漂移 | 用 `Instant` 累计，不用 tick 计数 |
| 通知声音 | 可选；尊重系统设置 |
| 计时器精度 | `end_at` 时间戳；每秒校正 |

**备选**：如果 systemd timer 方案复杂，P1 做常驻轻量 daemon；不要用 WebView。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 建 `apps/native/yimi-clock` + `clock-core`。
3. 时钟/世界时钟。
4. 计时器/秒表 + 通知。
5. 闹钟/持久化/后台。
6. `.desktop`/性能/文档。

## 10. 参考

- `chrono`/`chrono-tz`：<https://docs.rs/chrono>、<https://docs.rs/chrono-tz>
- 通知：`org.freedesktop.Notifications`
- systemd user timer：`systemd.timer(5)`
- GNOME Clocks（仅 UX）：<https://gitlab.gnome.org/GNOME/gnome-clocks>
