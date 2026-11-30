# Yimi Color Picker 开发计划

> 状态：计划，未开工
> 优先级：P2 / Wave 3
> 推荐技术：**原生 GTK4 + layer-shell + niri `pick-color`**
> 目录：`apps/native/yimi-color/`
> app_id：`yimi-color`
> 依赖：`yimi-appkit`、`yimi-capture`、`gtk4-layer-shell`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4** 做取色器：全屏放大镜/准星，点击取像素颜色，显示 HEX/RGB/HSL，复制，保留历史。优先复用 niri 的 `niri msg pick-color`；自绘放大镜用 `gtk4-layer-shell`。它是一个小工具，1–3 天可完成 MVP。

## 2. 目标与非目标

### 目标

- 触发后全屏取色 overlay：放大镜 + 准星 + 坐标 + 颜色值。
- 点击取色；`Esc` 取消。
- 显示 HEX/RGB/HSL/HSV；复制当前格式。
- 历史（最近 10 个）；点击复制。
- 多显示器/HiDPI 正确（P1）。
- 安装为 `/usr/local/bin/yimi-color`；快捷键（P1）。

### 非目标（本阶段不做）

- 调色板管理/主题生成。
- 屏幕取色录制/批量。
- 颜色管理/ICC 转换（P2）。
- 取色后直接改应用颜色。

## 3. 现状与复用

- niri 26.04 提供 `niri msg pick-color`（鼠标取色，打印颜色）。
- 系统没有取色器；可用 `gpick`/GIMP 过渡。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-capture`（像素读取/坐标）。
- 自绘 overlay 需要 `gtk4-layer-shell`（已装 1.0.4）。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ PickerApp
      ├─ PickerOverlay（全屏 layer-shell：放大镜/准星/提示）
      └─ ResultPopover/Window（颜色值/格式/复制/历史）

capture.rs
  ├─ niri_pick_color()      niri msg pick-color，解析输出
  ├─ pixel_at(x, y)         grim/截屏 + 像素读取（兜底）
  └─ color.rs               HEX/RGB/HSL/HSV 转换
```

### 4.2 取色流程

```
运行 yimi-color / 快捷键
  → 全屏 overlay（layer-shell，键盘独占）
  → 鼠标移动：放大镜显示周围像素 + 中心颜色
  → 点击：取色 → 关闭 overlay → 显示结果窗口
  → 复制/历史
```

- MVP 可先直接调用 `niri msg pick-color`（niri 自己处理鼠标/取色），应用只负责结果展示/复制/历史；自绘 overlay 作为 P1。
- 自绘 overlay：
  - `gtk4-layer-shell` 四边 anchor、`Layer::Overlay`、`exclusive_zone(-1)`、`KeyboardMode::Exclusive`。
  - 全屏透明 `GtkDrawingArea`；用 `GdkTexture`/截图作为背景，画放大镜（8×8/16×16 像素块）和准星。
  - 鼠标移动事件更新；点击取当前中心像素；Esc 取消。
  - 多显示器：每个输出一个 overlay 或覆盖全部输出（P1）。
- 像素读取：`niri` 截图/`grim` 到临时 PNG，读像素；颜色空间按 sRGB（P2 ICC）。

### 4.3 颜色格式

- HEX：`#RRGGBB`；可切换 `#RGB`/带 alpha。
- RGB：`rgb(r, g, b)`；0–255。
- HSL/HSV：`hsl(h, s%, l%)`/`hsv(...)`；色相 0–360。
- 复制：当前格式；历史保存 HEX + 时间。
- 转换用标准公式；测试已知颜色（红/绿/蓝/灰/黑/白）。

### 4.4 UI

- 结果窗口小而简洁（约 320×360）：大色块、格式切换、值、复制按钮、历史列表。
- 历史：`~/.local/state/yimi/color/history.json`，最多 20 条。
- 配置：`~/.config/yimi/color/config.toml`：默认格式、放大镜倍率、是否复制后退出。
- 主题：深色；色块对比边框。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口 | MIT |
| `gtk4-layer-shell` | overlay | MIT |
| `yimi-appkit`/`yimi-capture` | 骨架/像素 | MIT |
| `image`（可选） | 读 PNG 像素 | MIT/Apache |

## 5. 功能范围

### MVP

- 调 niri `pick-color`；显示 HEX/RGB/HSL；复制；历史。
- 结果窗口；Esc 退出。
- `.desktop`。

### P1

- 自绘放大镜 overlay；多显示器/HiDPI；快捷键。
- 格式切换/历史持久化；取色后自动复制。
- ICC/颜色管理（P2）。

### P2

- 调色板/主题生成；批量取色；屏幕颜色分析；导出 ASE/GPL。

## 6. 里程碑

### M0：niri 取色（1 天）

- [ ] `yimi-capture::pick_color()` 调 `niri msg pick-color`，解析输出。
- [ ] 结果窗口显示 HEX；复制。
- **验收**：取红/绿/蓝像素，值正确；复制到剪贴板。

### M1：格式/历史（1–2 天）

- [ ] RGB/HSL/HSV 转换；格式切换；历史。
- [ ] 配置/主题。
- **验收**：已知颜色转换正确；历史重启保留。

### M2：自绘 overlay（3–5 天）

- [ ] layer-shell 全屏 overlay + 放大镜/准星。
- [ ] 点击取色/Esc；多显示器。
- **验收**：overlay 覆盖正确；HiDPI 坐标正确；不崩溃。

### M3：打磨/打包（1–2 天）

- [ ] `.desktop`/快捷键/`--version`。
- [ ] 性能：overlay 打开 <200ms；RSS。
- **验收**：用户用 Yimi Color 替代 gpick。

## 7. 测试计划

- 单元：HEX/RGB/HSL/HSV 转换；niri 输出解析；历史 JSON。
- 集成：真实取色 5 个已知像素；overlay 坐标。
- GUI：放大镜/点击/Esc/复制/多显示器。
- 性能：overlay 打开、拖动流畅度。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| `niri msg pick-color` 输出格式变化 | 宽松解析 + 错误提示；集成测试 |
| layer-shell 指针抓取限制 | 全屏透明窗口 + 事件控制器；先 spike |
| 多显示器坐标 | 每个输出 overlay 或全局坐标；测试 |
| 颜色管理 | 先 sRGB；P2 ICC |
| 放大镜性能 | 只画局部；缓存截图；限制帧率 |
| 快捷键冲突 | 让用户配置 niri bind；不抢全局 |

**备选**：如果自绘 overlay 在 niri 上指针事件不可靠，MVP 只用 `niri msg pick-color` + 结果窗口；overlay 延后。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；验证 `niri msg pick-color` 输出。
2. 建 `apps/native/yimi-color`。
3. 取色 + 结果窗口 + 复制。
4. 颜色转换/历史。
5. 自绘 overlay（P1）。
6. `.desktop`/快捷键/文档。

## 10. 参考

- niri `pick-color`：`niri msg pick-color --help`
- `gtk4-layer-shell`：<https://github.com/wmw/gtk4-layer-shell>
- 颜色转换：<https://www.w3.org/TR/css-color-4/>
- gpick（仅 UX）：<https://github.com/therning/gpick>
