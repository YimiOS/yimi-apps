# Yimi Font Viewer 开发计划

> 状态：计划，未开工
> 优先级：P3 / Wave 4
> 推荐技术：**原生 GTK4 + fontconfig + Pango**
> 目录：`apps/native/yimi-fonts/`
> app_id：`yimi-fonts`
> 依赖：`yimi-appkit`、`yimi-platform`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4 + Pango** 做字体查看器：列出系统/用户字体，按家族/样式预览，自定义示例文本和字号，查看字形/元数据，安装/删除用户字体。它是 Wave 4 的小工具，2–3 天可完成 MVP。

## 2. 目标与非目标

### 目标

- 列出字体家族/样式；搜索。
- 预览：自定义示例文本、字号、粗体/斜体；多行。
- 字体详情：家族/样式/版本/版权/文件路径/格式。
- 字形表（P1）；可变字体轴（P1）。
- 安装/删除用户字体（`~/.local/share/fonts`）；刷新 fontconfig。
- 打开字体文件；复制字体名称。
- 安装为 `/usr/local/bin/yimi-fonts`；`.desktop`。

### 非目标（本阶段不做）

- 字体编辑/设计/转换。
- 字体配对/推荐。
- 系统级安装（需要 root；P2）。
- 与 KDE 字体管理器集成。

## 3. 现状与复用

- 系统有 `fc-list`/`fc-match`；GNOME Fonts 可过渡。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG）。
- 用 Pango 渲染预览（GTK4 自带），不自己解析字体文件（元数据可用 `fontconfig`/`ttf-parser`）。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ FontsWindow（AdwApplicationWindow）
      ├─ 侧栏（家族列表/搜索）
      ├─ 预览（GtkLabel/Pango，可调字号/示例）
      └─ 详情（文件/版本/版权/字形 P1）

fontconfig.rs
  ├─ list_families()      fc-list / fontconfig crate
  ├─ match_font()         fc-match
  ├─ install(path)        ~/.local/share/fonts + fc-cache
  └─ remove(path)

preview.rs                Pango 属性/布局
```

### 4.2 字体枚举

- `fc-list --format` 或 `fontconfig` crate（若版本可用）；解析 family/style/file/index。
- 去重：按 family + style；同一家族多文件（Regular/Bold/Italic）。
- 排序：family 名称；搜索按 family/style。
- 用户字体目录：`~/.local/share/fonts`；系统：`/usr/share/fonts`、`/usr/local/share/fonts`。
- 安装：复制到用户字体目录；`fc-cache -f`；失败回滚。
- 删除：只允许删除用户字体目录内的文件；确认；`fc-cache`。
- 可变字体：`fontconfig` 可能只暴露默认实例；P1 用 `ttf-parser` 读轴。

### 4.3 预览

- `GtkLabel` + `PangoAttrList`：family、size、weight、style、sample text。
- 默认示例：`The quick brown fox jumps over the lazy dog` + `永字体测试 0123456789`。
- 字号滑块 8–96；粗体/斜体开关；行距。
- 多行/长文本；滚动。
- 字形表：Pango/Cairo 绘制 codepoint 网格（P1）；点击复制字符。
- 深色主题下字体渲染；抗锯齿设置。

### 4.4 详情

- 文件路径/格式（TTF/OTF/WOFF2）/index；版本/版权/设计者/许可（从 name table，P1 `ttf-parser`）。
- 字体文件“在 Files 中显示”；复制 family/style。
- 安装/删除按钮（用户字体）。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI/Pango | MIT |
| `libadwaita` | 窗口 | MIT |
| `fontconfig` 或 `fc-list` | 枚举 | MIT/LGPL |
| `ttf-parser`（P1） | 元数据/字形 | MIT/Apache |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG | MIT |

## 5. 功能范围

### MVP

- 字体列表/搜索；预览（示例/字号/粗斜体）。
- 详情（路径/格式）；复制名称；打开文件。
- 用户字体安装/删除 + 刷新。
- `.desktop`。

### P1

- 字形表；可变字体轴；版本/版权/许可；多语言示例。
- 字体对比/收藏；系统级安装（P2）。

### P2

- 字体配对/推荐；子集化/转换；打印样张。

## 6. 里程碑

### M0：列表/预览（1–2 天）

- [ ] `fc-list` 解析 + 家族列表/搜索。
- [ ] Pango 预览/字号/粗斜体。
- **验收**：列出系统字体；预览切换正确；中文示例显示。

### M1：详情/安装（1–2 天）

- [ ] 详情/复制/打开。
- [ ] 用户字体安装/删除 + `fc-cache`。
- **验收**：安装一个 TTF 后出现在列表；删除后消失。

### M2：字形/可变字体（3–5 天）

- [ ] 字形表/点击复制。
- [ ] 可变字体轴/元数据。
- **验收**：字形网格正确；可变字体可调。

### M3：打磨/打包（1–2 天）

- [ ] `.desktop`/`--version`/性能。
- **验收**：用户用 Yimi Fonts 替代 GNOME Fonts。

## 7. 测试计划

- 单元：`fc-list` 解析/去重/排序；安装路径/删除校验；示例文本。
- 集成：临时用户字体目录安装/删除；`fc-cache` 失败回滚。
- GUI：列表/搜索/预览/字形/安装。
- 性能：1000 字体列表/预览切换。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| fontconfig 输出差异 | `--format` 固定字段；fixture；crate 兜底 |
| 安装/删除误操作 | 只限用户字体目录；确认；回滚 |
| 大字体文件预览慢 | 懒加载；Pango 缓存；限制字号 |
| 可变字体 | P1 `ttf-parser`；先默认实例 |
| 许可/版权 | 只展示；不重新分发字体 |

**备选**：如果 `fc-list` 解析不稳，用 `fontconfig` crate；仍不自己解析所有字体。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 建 `apps/native/yimi-fonts`。
3. `fc-list` 解析 + 列表/搜索。
4. Pango 预览/字号。
5. 详情/安装/删除。
6. 字形/可变字体（P1）。
7. `.desktop`/文档。

## 10. 参考

- fontconfig：<https://www.freedesktop.org/wiki/Software/fontconfig/>
- Pango：<https://docs.gtk.org/Pango/>
- `ttf-parser`：<https://docs.rs/ttf-parser>
- GNOME Fonts（仅 UX）：<https://gitlab.gnome.org/GNOME/gnome-font-viewer>
