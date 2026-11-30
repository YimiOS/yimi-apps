# Yimi Disk Usage 开发计划

> 状态：计划，未开工
> 优先级：P2 / Wave 3
> 推荐技术：**原生 GTK4（Rust，自研扫描器）**
> 目录：`apps/native/yimi-disk-usage/`
> app_id：`yimi-disk-usage`
> 依赖：`yimi-appkit`、`yimi-platform`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4** 做磁盘占用分析器（类似 baobab）：选择目录，扫描后显示**矩形树图（treemap）** + 最大文件/目录列表，可打开/移到回收站。扫描器自己写，支持硬链接去重、符号链接不跟随、取消和进度。

它是 Wave 3 的小工具，1 周可完成 MVP。

## 2. 目标与非目标

### 目标

- 选择目录/挂载点；扫描；显示总大小/文件数/目录数。
- Treemap：按大小面积占比；点击进入子目录/选中；面包屑返回。
- 列表：最大文件/目录；排序；大小人类可读。
- 打开、在 Files 中显示、移到回收站（二次确认）。
- 扫描进度/取消；跳过权限错误并汇总。
- 挂载点列表 + 剩余空间（`statvfs`）。
- 安装为 `/usr/local/bin/yimi-disk-usage`；`.desktop`。

### 非目标（本阶段不做）

- 删除系统文件/root 操作；不做“一键清理”。
- 重复文件检测/相似图片（P2）。
- 磁盘健康/SMART/分区（用 `gnome-disks`）。
- 实时监控（用 Monitor）。
- 云盘/网络位置。

## 3. 现状与复用

- 系统没有 baobab；可用 `du`/`ncdu` 过渡。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG/回收站/打开）。
- 扫描逻辑独立，便于单测；不放 GTK 依赖。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ DiskUsageWindow（AdwApplicationWindow）
      ├─ 路径/面包屑/扫描/取消
      ├─ Treemap（GtkDrawingArea + Cairo）
      ├─ 列表（GtkColumnView）
      └─ 状态栏（总大小/文件数/进度）

scanner.rs（无 GTK）
  ├─ scan(root, options, cancel, progress) -> Node
  ├─ Node { name, path, size, children, is_dir, errors }
  ├─ hardlink 去重（dev+ino）
  ├─ 跳过伪文件系统/权限错误
  └─ 取消/预算
```

### 4.2 扫描

- `walkdir` 或 `std::fs::read_dir` 递归；不跟随符号链接（默认）。
- 硬链接去重：`(dev, ino)` 集合；只在同一扫描内去重。
- 跳过的文件系统：`/proc`、`/sys`、`/dev`、`/run`、`/tmp`（可配置）；默认从 `$HOME` 或用户选择的挂载点开始。
- 权限错误：记录数量/路径，不中断；UI 汇总。
- 进度：已扫描条目/字节；每 N 条发一次；可取消（原子标志）。
- 内存：只保留树节点（路径/大小/子节点）；超大目录（百万文件）限制节点数/深度，或按目录聚合（P1）。
- 并行：单线程扫描通常够；P1 可按顶层目录并行。

### 4.3 Treemap

- Squarified treemap 算法；按大小排序；最小面积阈值合并为“其他”。
- Cairo 绘制矩形 + 文本（目录名/大小）；颜色按深度/哈希；选中高亮。
- 点击：进入子目录（重新布局）或选中；双击打开；右键菜单。
- 大图性能：只画可见/前 N 个；避免每帧重算；缓存布局。
- 列表与 treemap 联动：选中同步。

### 4.4 挂载/剩余空间

- `/proc/mounts` 过滤伪文件系统；`statvfs` 取 total/free/available。
- 侧栏/下拉选择挂载点；显示剩余空间。
- 不扫描整个 `/` 除非用户明确选择；提示时间/权限。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI/画布 | MIT |
| `libadwaita` | 窗口 | MIT |
| `walkdir` | 遍历 | MIT/Apache |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG | MIT |

## 5. 功能范围

### MVP

- 选择目录/挂载点；扫描/取消/进度。
- Treemap + 最大列表；面包屑；打开/在 Files 中显示。
- 移到回收站（二次确认）。
- 权限错误汇总；`.desktop`。

### P1

- 挂载点剩余空间；排除规则；并行扫描。
- 导出 CSV；重复文件检测（P2）。
- 保存扫描结果/对比（P2）。

### P2

- 重复文件/相似图片；按类型统计；清理建议；快照对比。

## 6. 里程碑

### M0：扫描器（2–3 天）

- [ ] `scanner.rs` + Node 模型 + 单测（fixture 目录/硬链接/符号链接/权限）。
- [ ] 扫描 `$HOME` 子目录，输出总大小。
- **验收**：与 `du -sb` 对比误差 <1%（硬链接场景说明差异）；可取消。

### M1：Treemap/列表（3–5 天）

- [ ] Treemap 绘制/点击/面包屑。
- [ ] 最大文件/目录列表；打开/在 Files 中显示。
- **验收**：10 万文件目录 treemap 可交互；点击进入子目录。

### M2：回收站/挂载/排除（2–3 天）

- [ ] 移到回收站；挂载点/剩余空间；排除规则。
- [ ] 错误汇总/进度。
- **验收**：删除测试文件到回收站并可恢复；挂载点正确。

### M3：打磨/打包（2–3 天）

- [ ] 性能：100 万文件扫描时间/内存；treemap 帧率。
- [ ] `.desktop`/`--version`/文档。
- **验收**：用户用 Yimi Disk Usage 替代 baobab/ncdu。

## 7. 测试计划

- 单元：Node 聚合；硬链接去重；符号链接；权限错误；排除规则；大小格式化。
- 集成：临时目录树（已知大小）；大目录；取消；回收站。
- GUI：treemap/列表/面包屑/右键/删除。
- 性能：10 万/100 万文件；内存；treemap 布局。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| 百万文件内存/时间 | 限制节点/深度；聚合；并行 P1 |
| 权限错误多 | 汇总；不中断；提示 |
| 硬链接重复计算 | `(dev, ino)` 去重；文档说明 |
| Treemap 布局性能 | 缓存/只画前 N；简化文本 |
| 误删风险 | 只移到回收站；二次确认；不提供 root 删除 |
| 扫描 `/` 卡死 | 默认不扫；提示；可取消 |

**备选**：如果自研 treemap 成本高，先用列表 + 简单条形图；treemap P1。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 建 `apps/native/yimi-disk-usage`；`scanner.rs` + 单测。
3. 扫描 UI/进度/取消。
4. Treemap + 列表/面包屑。
5. 回收站/挂载/排除。
6. `.desktop`/性能/文档。

## 10. 参考

- baobab（仅 UX）：<https://gitlab.gnome.org/GNOME/baobab>
- Squarified treemap：<https://www.win.tue.nl/~vanwijk/stm.pdf>
- `walkdir`：<https://docs.rs/walkdir>
- GTK4 `GtkDrawingArea`/Cairo：<https://docs.gtk.org/gtk4/>
