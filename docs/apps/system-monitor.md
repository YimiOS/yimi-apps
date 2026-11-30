# Yimi Monitor 开发计划

> 状态：计划，未开工
> 优先级：P1 / Wave 2
> 推荐技术：**原生 GTK4 + `/proc` / `/sys`（Rust）**
> 目录：`apps/native/yimi-monitor/`
> app_id：`yimi-monitor`
> 依赖：`yimi-appkit`、`yimi-platform`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4 + `/proc` / `/sys`** 做系统监视器：CPU（总体/每核）、内存/Swap、磁盘 I/O、网络、进程列表、结束/调整优先级。图表用 Cairo 自绘，不引入 WebView 或大型图表库。

它是 Wave 2 的应用，独立性强，可作为「GTK4 自绘图表 + 后台采样线程」的样板。

## 2. 目标与非目标

### 目标

- CPU 总体/每核使用率、负载、频率（若可读）。
- 内存/Swap 使用、缓存、可用。
- 磁盘每设备读写速率、挂载点使用率。
- 网络每接口上下行速率。
- 进程列表：PID、用户、CPU%、内存%、状态、命令；排序/过滤；结束进程（SIGTERM/SIGKILL）、renice（P1）。
- 图表：60–300 点环形缓冲；暂停/继续；采样间隔 0.5–5s。
- 窗口隐藏时暂停采样，降低 CPU。
- 安装为 `/usr/local/bin/yimi-monitor`。

### 非目标（本阶段不做）

- 历史持久化/长期监控（P2 可导出 CSV）。
- 远程监控、告警、插件系统。
- GPU 监控（P2，按 `nvidia-smi`/`intel_gpu_top` 可选）。
- 容器/cgroup 深度视图（P2）。
- 替代 `top`/`htop` 的全部功能。

## 3. 现状与复用

- `apps/desktop/src/apps/monitor/MonitorApp.tsx` 是**随机游走假数据**，只能参考布局，不能复用。
- `shell-core::sysinfo` 只有 OS/内核/会话，不够；新增 `yimi-monitor-core` 或在 app 内做采样。
- 复用 `yimi-appkit`（窗口/主题/配置）和 `yimi-platform`（XDG/日志）。
- 可选 `sysinfo` crate 加速；但为了可控和测试，建议**自己解析 `/proc`**，`sysinfo` 只作对照。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ MonitorWindow（AdwApplicationWindow）
      ├─ AdwViewSwitcher（概览 / CPU / 内存 / 磁盘 / 网络 / 进程）
      ├─ 概览：卡片 + 折线图
      ├─ 进程：GtkColumnView + 搜索/排序
      └─ 状态栏：采样间隔/暂停

sampler（后台线程或 glib timeout）
  ├─ cpu.rs      /proc/stat, /proc/cpuinfo, /sys/devices/system/cpu/*
  ├─ memory.rs   /proc/meminfo, /proc/vmstat
  ├─ disk.rs     /proc/diskstats, /proc/mounts, statvfs
  ├─ network.rs  /proc/net/dev
  ├─ process.rs  /proc/<pid>/{stat,status,cmdline,io}
  ├─ sensors.rs  /sys/class/hwmon, /sys/class/power_supply
  └─ history.rs  环形缓冲 + 速率计算
```

- 采样线程用 `std::thread` + `crossbeam-channel`/`async_channel` 发快照到 GTK 主线程；或 `glib::timeout_add_seconds_local` + 后台线程读文件。
- 采样间隔默认 1s；UI 更新只重绘图表和表格，不重建控件。
- 进程表每秒重建会丢选中/排序；用 `GtkSliceListModel`/自定义 `gio::ListModel` 增量更新，或只更新可见行（P1）。MVP 可每秒重建但保持选中 PID。

### 4.2 采样细节

**CPU**

- `/proc/stat` 第一行 `cpu` 总计 + 每核 `cpuN`：`user nice system idle iowait irq softirq steal guest guest_nice`。
- 使用率 = `1 - Δidle/Δtotal`，`idle = idle + iowait`（按需）。
- 第一次采样没有 delta，显示 0/–；后续 1s。
- 负载 `/proc/loadavg`；频率 `/sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq`（缺失则隐藏）。

**内存**

- `/proc/meminfo`：`MemTotal`、`MemAvailable`、`MemFree`、`Buffers`、`Cached`、`SwapTotal`、`SwapFree`。
- 使用 = `MemTotal - MemAvailable`；缓存 = `Buffers + Cached`（避免重复计算）。
- 单位 KiB → 人类可读。

**磁盘**

- `/proc/diskstats`：读/写完成数、扇区数、耗时；只显示物理盘/分区（过滤 loop/ram）。
- 速率 = Δ扇区 × 512 / Δt；挂载使用率用 `statvfs`。
- `/proc/mounts` 过滤伪文件系统。

**网络**

- `/proc/net/dev`：每接口 rx/tx bytes；速率 = Δ/Δt；过滤 `lo`（可配置显示）。
- 单位 B/s、KiB/s、MiB/s。

**进程**

- `/proc/<pid>/stat`：pid、comm、state、utime、stime、rss、ppid、starttime。
- `/proc/<pid>/status`：Uid、VmRSS、Threads。
- `/proc/<pid>/cmdline`：NUL 分隔；空则用 comm。
- CPU% = Δ(utime+stime)/Δtotal × 100（单核百分比的约定要写清楚；可显示“占单核 %”）。
- 内存% = VmRSS / MemTotal。
- 用户：`/etc/passwd` 或 `users` crate；缓存。
- 结束：`kill(pid, SIGTERM/SIGKILL)`；权限不足提示；二次确认。
- renice：`setpriority`；P1。

**传感器/电池**

- `/sys/class/hwmon/hwmon*/temp*_input`（毫摄氏度）；缺失隐藏。
- `/sys/class/power_supply/BAT*/`；VM 无电池则隐藏。

### 4.3 图表

- `GtkDrawingArea` + Cairo：
  - 折线图：固定 60 点，X 轴时间，Y 轴 0–100%（CPU/内存）或自动缩放（网络/磁盘）。
  - 网格/标签用 Pango。
  - 颜色用 Semi token 近值；暗色背景。
- 重绘只在数据更新时 `queue_draw()`；不要 60fps 定时器。
- 双缓冲/裁剪；大窗口只画可见区域。
- 可暂停；暂停时保留最后一张图。

### 4.4 配置

`~/.config/yimi/monitor/config.toml`：

```toml
[sampling]
interval_ms = 1000
history_points = 60

[processes]
show_kernel_threads = false
sort_column = "cpu"
sort_descending = true

[network]
show_loopback = false
```

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI/画布 | MIT |
| `libadwaita` | 窗口/视图切换 | MIT |
| `yimi-appkit` | 骨架/主题 | MIT |
| `libc` | `kill`/`setpriority`/`statvfs` | MIT/Apache |
| `sysinfo`（可选） | 对照/缺失指标 | MIT |

不需要额外系统包（`/proc`/`/sys` 已挂载）。

## 5. 功能范围

### MVP

- 概览：CPU 总使用率、内存、Swap、负载、网络总速率。
- CPU：每核使用率 + 折线图。
- 内存：使用/缓存/Swap + 折线图。
- 进程：列表、排序、过滤、结束进程。
- 采样间隔/暂停。
- 安装/`.desktop`。

### P1

- 磁盘每设备速率 + 挂载使用率。
- 网络每接口速率。
- renice、进程详情、线程数。
- 图表自动缩放/图例。
- 隐藏时暂停、恢复。

### P2

- GPU、温度/风扇、cgroup/容器、CSV 导出、告警、远程。

## 6. 里程碑

### M0：采样核心（3–5 天）

- [ ] `sampler` crate/module：CPU/内存/负载解析 + 单测（fixture `/proc` 文本）。
- [ ] 后台线程 1s 采样，快照发到主线程。
- [ ] 简单窗口显示 CPU/内存数字。
- **验收**：数字与 `top`/`free` 一致（±5%）；无 busy loop；退出无泄漏。

### M1：概览/图表（1 周）

- [ ] 概览卡片 + CPU/内存折线图。
- [ ] 暂停/继续、采样间隔。
- [ ] 窗口隐藏暂停。
- **验收**：图表 60s 连续更新；CPU 空闲 <1%；RSS <60MB。

### M2：进程/磁盘/网络（3–5 天）

- [ ] 进程列表、排序、过滤、结束。
- [ ] 磁盘/网络速率。
- [ ] 进程详情。
- **验收**：结束测试进程；磁盘/网络数字与 `iostat`/`ip -s` 对照。

### M3：打磨与打包（2–3 天）

- [ ] 传感器/电池（有则显示）。
- [ ] 性能、键盘操作、无障碍。
- [ ] `.desktop`、图标、`--version`。
- **验收**：用户用 Yimi Monitor 替代 KDE 系统监视器。

## 7. 测试计划

- 单元：`/proc/stat`/`meminfo`/`diskstats`/`net/dev`/`<pid>/stat` 解析；delta/百分比/速率；人类可读格式；fixture 边界（字段缺失、回绕、零 delta）。
- 集成：真实 `/proc` 采样 60s；结束子进程；隐藏/显示。
- GUI：排序/过滤/结束确认；图表缩放。
- 性能：1s 采样 CPU；RSS；进程多（500+）时列表。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| `/proc` 字段/内核差异 | fixture 单测；缺失字段隐藏；不做硬编码假设 |
| 进程表每秒重建卡顿 | 只更新可见行/增量模型；MVP 限制行数 |
| PID 复用/进程消失 | 读失败跳过；按 PID+starttime 识别 |
| CPU% 口径混乱 | UI 标注“占单核 %”；文档写清 |
| VM 无电池/传感器 | 隐藏，不造假 |
| 图表性能 | 60 点折线；只在数据更新时重绘 |
| 权限不足 | 结束/renice 失败提示；不弹假成功 |

**备选**：如果自解析 `/proc` 成本过高，MVP 用 `sysinfo`，但保留 fixture 测试和后续替换点。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 建 `apps/native/yimi-monitor`。
3. 写 CPU/内存/负载解析 + fixture 单测。
4. 后台采样线程 + 主线程更新。
5. 概览 + 折线图。
6. 进程列表 + 结束。
7. 磁盘/网络。
8. 性能/打包/文档。

## 10. 参考

- `proc(5)`：<https://man7.org/linux/man-pages/man5/proc.5.html>
- `/proc/stat`、`/proc/meminfo`、`/proc/diskstats`、`/proc/net/dev`
- GTK4 `GtkDrawingArea`/Cairo：<https://docs.gtk.org/gtk4/>
- `sysinfo` crate：<https://docs.rs/sysinfo>
- KDE 系统监视器（仅 UX）：<https://apps.kde.org/plasma-systemmonitor/>
