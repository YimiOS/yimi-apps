# Yimi Calculator 开发计划

> 状态：计划，未开工
> 优先级：P1 / Wave 2（成本极低，可提前插队）
> 推荐技术：**原生 GTK4（Rust）**
> 目录：`apps/native/yimi-calculator/`
> app_id：`yimi-calculator`
> 依赖：`yimi-appkit`、`yimi-calc`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4** 做一个启动即用的计算器：基础四则运算 + 科学函数 + 历史 + 键盘操作。核心表达式解析抽到 **`yimi-calc`**，同时供 Search 的 `= ` 前缀使用，避免两套算法。

它是成本最低、最适合作为「第一个 GTK4 应用」的练手项目，但优先级排在 Wave 2，因为 KCalc 可过渡。

## 2. 目标与非目标

### 目标

- 基础：`+ - × ÷`、百分比、正负号、小数点、括号、退格、清除。
- 科学：`√`、`x²`、`1/x`、`sin/cos/tan`、`log/ln`、`π/e`、`DEG/RAD`（P1）。
- 记忆：`M+`、`M-`、`MR`、`MC`。
- 历史：最近 N 条，可点击复用；清空。
- 键盘：数字、运算符、Enter、Backspace、Esc、`Ctrl+C/V`。
- 复制结果；错误提示（除零/非法表达式）。
- 千分位显示；长数字/小数科学计数法。
- 安装为 `/usr/local/bin/yimi-calculator`；niri 窗口规则默认浮动。

### 非目标（本阶段不做）

- 单位/汇率/日期计算、程序员模式（进制/位运算）。
- 手写/自然语言输入、图形绘制。
- 云同步历史。
- 嵌入 Shell 控制中心（Search 已有 `= `）。

## 3. 现状与复用

- `packages/calculator/src/CalculatorApp.tsx` 是 React 原型：状态机、`format`/`group`、键盘处理，逻辑可参考/移植。
- `shell-core::search::evaluate` 是递归下降解析器（`+ - * / %`、括号、一元负号）；**抽到 `yimi-calc`**，Search 改为依赖该 crate。
- 复用 `yimi-appkit`（窗口/主题/配置/日志）。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ CalculatorWindow（AdwApplicationWindow）
      ├─ 显示区（当前值/表达式/错误）
      ├─ 记忆/历史按钮
      ├─ 键盘区（GtkGrid 按钮）
      └─ 历史 Popover（列表 + 清空）

yimi-calc（无 GTK）
  ├─ token.rs       词法
  ├─ parser.rs      递归下降（+ - * / % ^ 括号 一元 函数 常量）
  ├─ eval.rs        求值 + 错误类型
  ├─ format.rs      浮点格式化/千分位/科学计数法
  └─ history.rs     历史条目（可选）
```

### 4.2 两套输入，一个结果

- **键盘状态机**（像实体计算器）：`display/acc/op/fresh`，连续按运算符只替换运算符，不把中间结果当左操作数。
- **表达式模式**（P1）：允许输入 `2+3*4`，用 `yimi-calc` 求值；适合粘贴/复杂表达式。
- 两种模式共用 `format`/错误类型；不要让状态机和解析器给出不一致的结果。
- 百分比语义：`50 + 10%` = `50 + 5`（按当前 acc 的百分比），与主流计算器一致；在文档/测试里写清楚。

### 4.3 显示与格式

- 最多 12 位有效数字；超出用科学计数法（`1.234567e+12`）。
- 浮点噪声：`Number(n.toPrecision(12))` 的思路，Rust 用 `format!("{:.12}")` 后 trim，或 `rust_decimal`（P2）。
- 千分位只作用于整数部分；保留用户输入的结尾 `.`。
- 错误：`错误`/`无法计算`；下一次数字输入自动恢复。
- 除零：显示错误，不 panic。

### 4.4 UI

- 窗口约 320×480；`AdwApplicationWindow` + `AdwToolbarView`；可选 `AdwHeaderBar` 极简。
- 显示区右对齐、大字号；表达式小字在上方。
- 键盘 4×5 网格：`C ± % ÷`、`7 8 9 ×`、`4 5 6 −`、`1 2 3 +`、`0 . ⌫ =`。
- 科学模式可展开第二行（P1）。
- 历史 `GtkPopover`：结果 + 表达式，点击填入；清空。
- 主题：`yimi.css`；按钮 hover/active 用 GTK 原生。
- niri 浮动规则（写入 `session/niri.kdl`）：

```kdl
window-rule {
    match app-id="yimi-calculator"
    open-floating true
}
```

### 4.5 键盘

| 键 | 行为 |
| --- | --- |
| `0-9` `.` | 输入 |
| `+ - * /` | 运算符 |
| `Enter` / `=` | 求值 |
| `Backspace` | 退格 |
| `Esc` / `C` | 清除 |
| `Ctrl+C` | 复制结果 |
| `Ctrl+V` | 粘贴表达式（P1） |
| `%` | 百分比 |

- 窗口获得焦点时启用按键控制器；不要全局拦截。

### 4.6 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口 | MIT |
| `yimi-appkit` | 骨架/主题 | MIT |
| `yimi-calc` | 解析/格式化 | MIT |

## 5. 功能范围

### MVP

- 基础四则、百分比、正负、小数、括号、退格/清除。
- 键盘操作、复制结果。
- 历史（最近 20 条）。
- 千分位/科学计数法。
- `.desktop`、浮动规则。

### P1

- 科学函数、DEG/RAD、记忆键。
- 表达式模式、粘贴求值。
- 历史持久化（`~/.local/state/yimi/calculator/history.json`）。
- 主题/字号设置。

### P2

- 程序员模式（进制/位运算）、单位换算、汇率（离线）、`rust_decimal` 精确小数。

## 6. 里程碑

### M0：`yimi-calc` + 状态机（2–3 天）

- [ ] 从 `shell-core` 抽出 `evaluate`/`format_number` 到 `yimi-calc`；Search 改依赖；测试通过。
- [ ] 实现键盘状态机 + 单测（连续运算符、除零、格式化）。
- **验收**：`cargo test` 覆盖 20+ 用例；Search `= ` 行为不变。

### M1：窗口/键盘（2–3 天）

- [ ] 空窗口 + 显示区 + 键盘网格。
- [ ] 鼠标/键盘输入、求值、清除、复制。
- [ ] 千分位/科学计数法。
- **验收**：纯键盘完成 `(12+3)×4÷2`；结果可复制；启动 <150ms。

### M2：历史/记忆/科学（3–5 天）

- [ ] 历史 Popover/持久化。
- [ ] 记忆键。
- [ ] 科学函数/DEG-RAD。
- **验收**：历史可复用；`sin(30)=0.5`（DEG）；`√2` 正确。

### M3：打磨/打包（1–2 天）

- [ ] 性能、无障碍、错误文案。
- [ ] `.desktop`、图标、`--version`、niri 浮动规则。
- **验收**：用户用 Yimi Calculator 替代 KCalc。

## 7. 测试计划

- 单元：词法/解析/求值（优先级、括号、一元、除零、非法）；格式化（千分位、科学计数法、负零）；状态机（连续运算符、百分比）；历史序列化。
- 属性测试（P1）：`a+b == b+a`、`a*1 == a` 等。
- GUI：键盘全流程、复制、历史、缩放。
- 性能：冷启动、RSS、按键响应。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| 浮点精度（0.1+0.2） | 显示层 12 位裁剪；P2 用 `rust_decimal` |
| 百分比语义分歧 | 明确规则 + 测试；与原型一致 |
| 中文输入法拦截数字 | 计算器窗口默认英文输入；不强制；测试 fcitx |
| niri 平铺导致窗口被拉大 | `open-floating true` 窗口规则；默认尺寸 |
| 与 Search 计算器结果不一致 | 共用 `yimi-calc`；加对照测试 |
| 键盘焦点丢失 | 窗口级 `EventControllerKey`；点击按钮不抢焦点 |

**备选**：如果 `rust_decimal` 能满足全部场景，MVP 就用它替代 `f64`；但 `sin/cos` 仍需 `f64`，所以混合方案更现实。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 抽 `yimi-calc`，迁移 Search，跑 Shell 测试。
3. 建 `apps/native/yimi-calculator`，空窗口。
4. 显示区 + 键盘 + 状态机。
5. 格式化/错误/复制。
6. 历史/记忆/科学。
7. 测试、`.desktop`、浮动规则、文档。

## 10. 参考

- 现有原型（逻辑参考）：`packages/calculator/src/CalculatorApp.tsx`
- 现有解析器：`shell/shell-core/src/search.rs` 的 `evaluate`
- GTK4 `GtkGrid`/`GtkPopover`：<https://docs.gtk.org/gtk4/>
- niri 窗口规则：`session/niri.kdl`、niri 文档 `window-rule`
