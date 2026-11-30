# Yimi Log Viewer 开发计划

> 状态：计划，未开工
> 优先级：P3 / Wave 4
> 推荐技术：**原生 GTK4（Rust，读 journalctl/file）**
> 目录：`apps/native/yimi-logs/`
> app_id：`yimi-logs`
> 依赖：`yimi-appkit`、`yimi-platform`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4** 做日志查看器：读 systemd journal（当前用户/系统，权限允许时）和常见日志文件，支持按单元/优先级/时间过滤、搜索、跟随、复制、导出。它是排障工具，不做日志分析/告警平台。

## 2. 目标与非目标

### 目标

- 查看 journal：当前 boot / 指定 boot；system/user。
- 过滤：unit、priority、时间范围、PID、grep 关键词。
- 搜索/高亮；跟随（follow）；暂停/继续。
- 详情：时间/优先级/unit/PID/消息/字段。
- 复制选中行；导出当前视图到文本文件。
- 查看 `/var/log/*.log`、`~/.local/state/yimi/*/log`（P1）。
- 安装为 `/usr/local/bin/yimi-logs`；`.desktop`。

### 非目标（本阶段不做）

- 日志聚合/远程 syslog/ELK。
- 告警/规则/仪表盘。
- 日志轮转/清理（用 journalctl/系统工具）。
- 二进制日志解析（直接读 journal 文件）。
- 与 KDE 日志工具集成。

## 3. 现状与复用

- 系统有 `journalctl`；用户可用 `gnome-logs`/终端过渡。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG/日志）。
- 不链接 `libsystemd`；用 `journalctl --output=json` 子进程，避免许可/ABI 绑定。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ LogsWindow（AdwApplicationWindow）
      ├─ 过滤栏（source/boot/unit/priority/时间/搜索/跟随）
      ├─ 日志列表（GtkColumnView：时间/优先级/unit/消息）
      ├─ 详情面板（字段/完整消息）
      └─ 状态栏（行数/跟随/错误）

journal.rs
  ├─ JournalSource      journalctl --output=json 子进程
  ├─ parse.rs           JSON 行 → LogEntry
  ├─ filters.rs         unit/priority/time/grep
  └─ follow.rs          流式读取/取消

file.rs                 普通日志文件 tail/搜索（P1）
```

### 4.2 journalctl 调用

- 命令：
  ```
  journalctl --output=json --no-pager [--boot] [--unit UNIT] [--priority N] [--since ...] [--until ...] [-f]
  ```
- 权限：普通用户可读自己的 user journal；系统 journal 需要 `adm`/`systemd-journal` 组；失败提示“权限不足，使用 sudo/加入组”。
- 流式：`std::process::Child` + BufReader 按行读 JSON；follow 时持续读取；取消时 kill 子进程。
- 大日志：限制初始条数（如 5000），follow 增量；不要一次加载全部。
- 字段：`__REALTIME_TIMESTAMP`（微秒）、`PRIORITY`、`_SYSTEMD_UNIT`、`_PID`、`MESSAGE`、`_HOSTNAME`、`SYSLOG_IDENTIFIER`。
- 消息可能是字节数组（非 UTF-8）；用 `String::from_utf8_lossy` 或十六进制显示。

### 4.3 UI

- 顶部过滤：source（system/user）、boot、unit（自动补全）、priority（emerg…debug）、时间（最近 15m/1h/24h/自定义）、搜索、follow 开关。
- 列表：虚拟化；时间本地化；优先级颜色（error 红/warn 黄/debug 灰）。
- 详情：右侧/底部面板；字段表；复制消息。
- 搜索：客户端过滤（已加载）+ 重新查询（grep）；高亮。
- 跟随：自动滚动到底部；用户上滚时暂停自动滚动（提示“回到底部”）。
- 导出：当前过滤结果到文本；复制选中。
- 配置：`~/.config/yimi/logs/config.toml`：默认 source/boot/行数/字号。

### 4.4 普通文件（P1）

- 打开 `/var/log/*.log`/`~/.local/state/yimi/*/log`；tail -f 等价；大文件按块读。
- 编码：UTF-8/损失转换；二进制提示。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口 | MIT |
| `serde_json` | journal JSON | MIT/Apache |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG | MIT |

不链接 `libsystemd`；`journalctl` 是系统工具。

## 5. 功能范围

### MVP

- 当前 boot journal；unit/priority/搜索过滤；follow。
- 列表/详情/复制；错误提示。
- `.desktop`。

### P1

- 时间范围/boot 列表/system+user；unit 自动补全。
- 普通日志文件；导出；跟随暂停。
- 字号/主题；键盘导航。

### P2

- 多窗口/标签；书签；正则搜索；日志高亮规则；远程 syslog。

## 6. 里程碑

### M0：读取/列表（2–3 天）

- [ ] `journalctl --output=json` 子进程 + 解析 + 单测。
- [ ] 列表显示时间/优先级/unit/消息。
- **验收**：显示当前 boot 1000 行；非 UTF-8 不崩。

### M1：过滤/搜索/详情（3–5 天）

- [ ] unit/priority/时间/搜索；详情/复制。
- [ ] 权限错误提示。
- **验收**：过滤 unit 正确；搜索跳转；权限失败明确。

### M2：follow/导出/文件（3–5 天）

- [ ] follow/暂停/自动滚动；导出。
- [ ] 普通日志文件 tail。
- **验收**：follow 实时更新；导出内容与视图一致。

### M3：打磨/打包（2–3 天）

- [ ] 性能：10 万行列表/滚动；内存。
- [ ] `.desktop`/`--version`/文档。
- **验收**：用户用 Yimi Logs 替代终端 journalctl 日常排障。

## 7. 测试计划

- 单元：JSON 解析（字段缺失/字节消息/时间戳）；过滤（unit/priority/时间/关键词）；优先级映射。
- 集成：真实 journalctl 当前 boot；follow；权限拒绝（非 adm 用户）。
- GUI：过滤/搜索/详情/follow/导出。
- 性能：10 万行加载/滚动；follow 长时间运行。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| 系统 journal 权限 | 明确提示加入 `systemd-journal`/`adm`；不自动 sudo |
| journalctl 输出格式变化 | JSON 稳定；解析容错；fixture |
| 大日志内存 | 限制初始行数；增量；虚拟化 |
| follow 子进程泄漏 | 取消/退出 kill + wait；测试 |
| 非 UTF-8 消息 | lossy/hex；不崩溃 |
| 时间戳时区 | 本地化显示；保留原始 |

**备选**：如果 `journalctl` 不可用，MVP 只读 `/var/log/syslog`/`~/.local/state/yimi/*/log`；journal 作为 P1。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认 `journalctl` 可用。
2. 建 `apps/native/yimi-logs`。
3. journalctl 子进程 + JSON 解析 + 单测。
4. 列表/详情/复制。
5. 过滤/搜索/follow。
6. 文件/导出/`.desktop`/文档。

## 10. 参考

- `journalctl(1)`：<https://www.freedesktop.org/software/systemd/man/journalctl.html>
- journal JSON 字段：`systemd.journal-fields(7)`
- GNOME Logs（仅 UX）：<https://gitlab.gnome.org/GNOME/gnome-logs>
- GTK4 `GtkColumnView`：<https://docs.gtk.org/gtk4/>
