# Yimi Character Map 开发计划

> 状态：计划，未开工
> 优先级：P3 / Wave 4
> 推荐技术：**原生 GTK4 + Unicode 数据（Rust）**
> 目录：`apps/native/yimi-charmap/`
> app_id：`yimi-charmap`
> 依赖：`yimi-appkit`、`yimi-platform`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4** 做字符映射表：按 Unicode 区块浏览、按名称搜索、查看码点/UTF-8、复制字符、最近/收藏、emoji。它是 Wave 4 的 2–3 天小工具。

## 2. 目标与非目标

### 目标

- 按 Unicode 区块浏览（基本拉丁/希腊/西里尔/CJK/符号/emoji 等）。
- 搜索：字符名称/码点（`U+1F600`）/字符本身。
- 详情：码点、UTF-8/UTF-16、名称、区块、类别。
- 复制字符/码点；最近使用；收藏。
- 字体覆盖：不可显示的字符灰显/提示。
- 安装为 `/usr/local/bin/yimi-charmap`；`.desktop`。

### 非目标（本阶段不做）

- 字体安装/编辑（用 Font Viewer）。
- 输入法/组合键编辑。
- 全文 Unicode 数据库编辑/导入。
- 与 KDE 字符选择器集成。

## 3. 现状与复用

- 系统有 `gucharmap`/GNOME Characters 可过渡。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG）。
- Unicode 名称数据用 crate（`unicode_names2`）或系统 `UnicodeData.txt`；区块表自己维护/用 crate。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ CharsWindow（AdwApplicationWindow）
      ├─ 侧栏：区块/收藏/最近
      ├─ 搜索
      ├─ 字符网格（GtkGridView，按字体覆盖渲染）
      └─ 详情（码点/名称/UTF-8/复制）

unicode.rs
  ├─ blocks()            区块表（名称/范围）
  ├─ name(cp)            unicode_names2
  ├─ category(cp)        类别（P1）
  └─ format(cp)          U+/UTF-8/UTF-16
coverage.rs              Pango/fontconfig 覆盖检查
```

### 4.2 数据

- 区块表：`unicode-blocks` crate 或内置静态表（约 300 个区块）；每个区块 name/start/end。
- 名称：`unicode_names2` 查 `char` 名称；无名称显示 `<control>`/`<unassigned>`。
- 类别：`unicode-general-category` crate（P1）。
- Emoji：按区块 + 名称搜索；ZWJ 序列/肤色修饰（P1）。
- 不把整个 Unicode 表加载为 widget；按区块懒加载。

### 4.3 UI

- 左侧区块列表（可搜索）；顶部搜索框；中间网格（每行 16/32 个）；右侧/底部详情。
- 网格：`GtkGridView` + 自定义 item；每个格子显示字符；不可显示灰显。
- 搜索：名称/码点/字符；结果网格 + 计数。
- 详情：大字符预览、名称、`U+XXXX`、UTF-8 字节、HTML 实体、复制按钮。
- 最近/收藏：`~/.local/state/yimi/charmap/recent.json`、`favorites.json`。
- 键盘：方向键移动、Enter 复制、`Ctrl+F` 搜索。

### 4.4 字体覆盖

- Pango `FontDescription` + `GtkFontChooser` 选择预览字体（P1）。
- 覆盖检查：`pango::Context::has_char` 或 `fontconfig` charset；不可显示灰显。
- 字体缺失提示：安装 Noto/符号字体。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口 | MIT |
| `unicode_names2` | 字符名称 | MIT/Apache |
| `unicode-blocks`（或内置表） | 区块 | MIT/Apache |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG | MIT |

## 5. 功能范围

### MVP

- 区块浏览；字符网格；详情；复制。
- 名称/码点搜索；最近。
- 字体覆盖灰显；`.desktop`。

### P1

- 收藏；类别/HTML 实体；字体选择；键盘导航。
- Emoji 变体/ZWJ 序列（P2）。

### P2

- 组合字符/序列编辑器；自定义区块；导出字符集。

## 6. 里程碑

### M0：区块/网格（1–2 天）

- [ ] 区块表 + 网格；点击详情。
- [ ] 复制字符/码点。
- **验收**：浏览基本拉丁/CJK/emoji；复制到编辑器。

### M1：搜索/详情/最近（1–2 天）

- [ ] 名称/码点搜索；详情格式；最近。
- [ ] 覆盖灰显。
- **验收**：搜索“snowman”找到 ☃；搜索 `U+1F600` 找到 😀。

### M2：收藏/字体/键盘（2–3 天）

- [ ] 收藏；字体选择；键盘导航。
- [ ] HTML 实体/类别。
- **验收**：收藏持久化；字体切换预览。

### M3：打磨/打包（1 天）

- [ ] `.desktop`/`--version`/性能。
- **验收**：用户用 Yimi Character Map 替代 gucharmap。

## 7. 测试计划

- 单元：区块边界；名称查找；码点/UTF-8/UTF-16 格式；搜索；收藏 JSON。
- 集成：真实 Unicode 区块渲染；字体覆盖。
- GUI：网格/搜索/详情/复制/收藏。
- 性能：emoji 区块滚动；搜索。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| 字体缺失 | 灰显 + 提示安装 Noto |
| Unicode 版本差异 | crate 版本固定；名称缺失回退 |
| 网格性能 | 懒加载/虚拟化；每区块分页 |
| Emoji 渲染 | Pango/字体；ZWJ P2 |
| 搜索慢 | 名称索引/按需；限制结果 |

**备选**：如果 `unicode_names2` 数据太大，按需查表/只索引常用区块。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 建 `apps/native/yimi-charmap`。
3. 区块表 + 网格 + 详情/复制。
4. 搜索/最近/覆盖。
5. 收藏/字体/键盘。
6. `.desktop`/文档。

## 10. 参考

- Unicode：<https://unicode.org/>
- `unicode_names2`：<https://docs.rs/unicode_names2>
- Pango `has_char`：<https://docs.gtk.org/Pango/>
- gucharmap（仅 UX）：<https://gitlab.gnome.org/GNOME/gucharmap>
