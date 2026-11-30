# Wave 0：共享基础层开发计划

> 状态：已实现（2026-11-14，Gate A 基本通过；取色需人工点击复核）
> 优先级：P0 / Wave 0（所有应用的前置）
> 推荐技术：Rust + GTK4（appkit）、无 GTK core crates
> 目录：`apps/native/`、`crates/`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

在开任何应用对话之前，先用**一个对话**把共享层做出来：`apps/native` Cargo workspace、`yimi-appkit`、`yimi-platform`、`yimi-calc`、`yimi-fsearch`、`yimi-capture`、`yimi-archive-core`，以及 `.desktop`/安装/日志/配置约定。

理由：Terminal、Files、Screenshot、Archive 会同时开工；如果每个对话各自写窗口骨架、配置读写、日志、截图调用，四周后会出现四套不一致的实现。Wave 0 的目标不是功能，而是**让后续 28 个应用只写业务**。

**Gate A 通过后**，各应用对话才从 `main`/集成分支拉 `feat/app-<name>`。

## 2. 目标与非目标

### 目标

- `apps/native/Cargo.toml` workspace，成员可独立构建；不与 `shell/` workspace 混在一起。
- `yimi-appkit`：GTK4 应用骨架、主题、窗口、配置、日志、单实例、关于、错误 UI。
- `yimi-platform`：无 GTK 的 XDG 路径、配置原子写、通知、MPRIS、keyring、进程回收。
- `yimi-calc`：从 `shell-core` 抽出表达式解析/格式化；Search 改依赖，行为不变。
- `yimi-fsearch`：从 `shell-core` 抽出有界文件搜索；Search 改依赖，行为不变。
- `yimi-capture`：niri 截图/取色的无 GTK 适配；Screenshot/Color Picker/Recorder 共用。
- `yimi-archive-core`：libarchive 打开/枚举/解压 + 路径穿越防护；Archive/Files 共用。
- `.mapp` 打包（`Info.toml` + `bin/` + `Resources/`）、`install-apps.sh`、`--version` 约定；`.desktop` 仅 `--desktop` 兼容模式。
- 统一 `cargo fmt`/`clippy -D warnings`/`test`；一个 demo 应用能在 niri 里启动。

### 非目标（本阶段不做）

- 不实现任何完整应用 UI（Terminal/Files/...）。
- 不做 Settings 的模块扩展（Tauri 对话可并行）。
- 不做 Mail/PDF/Notes 等 Tauri 应用。
- 不做多显示器/HiDPI/主题切换的完整矩阵。
- 不建立根 Cargo workspace（`shell/` 保持独立）。

## 3. 交付物

### 3.1 `apps/native` workspace

```
apps/native/
  Cargo.toml
  appkit/                 # yimi-appkit + demo binary
  yimi-terminal/          # 之后由应用对话创建
  ...
```

- `Cargo.toml` 先只有 `appkit` 成员；应用对话自己加成员。
- 路径依赖：`crates/*`、`shell/shell-core`（只读）。
- `rust-version`/`edition` 与 `shell/` 一致；release LTO 可选。

### 3.2 `yimi-appkit`

- `YimiApp::new(app_id, title)`：`AdwApplication`、单实例、`--version`/`--help`、日志初始化。
- `YimiWindow`：`AdwApplicationWindow` + `AdwToolbarView` + `AdwHeaderBar`；窄/宽断点。
- `yimi.css`：Semi token 近值（背景/卡片/圆角 8px/间距/强调色/深色）。
- 配置：`Config<T>`（TOML、原子写、schema 版本、默认值、测试注入路径）。
- 日志：`tracing`/`log`，stderr + `~/.local/state/yimi/<app>/log`；`RUST_LOG`。
- 通用：空状态、错误横幅、确认对话框、文件选择、关于对话框、快捷键注册。
- i18n：gettext 初始化（可先中文硬编码，接口留好）。
- Demo binary：`yimi-appkit-demo`，显示窗口/按钮/配置读写/日志，用于 Gate A。

### 3.3 `yimi-platform`

- `xdg`：config/state/cache/data 路径；测试可注入 `XDG_*`。
- `config`：TOML/JSON 原子写、0600、迁移。
- `spawn`：后台 `wait()` 防僵尸；`open`/`xdg-open`；`gio`。
- `notify`：`org.freedesktop.Notifications`（zbus）。
- `mpris`：`org.mpris.MediaPlayer2` 基础 trait/类型（Music 用；Video 可选）。
- `keyring`：Secret Service 封装（Mail/Weather token）。
- `error`/`logging`：统一错误类型；禁止 `unwrap()`。

### 3.4 `yimi-calc` / `yimi-fsearch`

- 从 `shell/shell-core/src/search.rs` 抽出：
  - `evaluate(&str) -> Option<f64>`、`format_number(f64) -> String`。
  - `search_files(query, limit) -> Vec<PathBuf>`（保留预算/深度/跳过目录）。
- `shell-core` 改为依赖新 crate 并 re-export（或薄包装），Search 行为不变。
- 新增：计算器函数/百分比（`yimi-calc`）；搜索取消/回调（`yimi-fsearch`，P1）。
- 测试：迁移原有单测 + Shell 回归。

### 3.5 `yimi-capture`

- `CaptureRequest { mode: Screen|Window|Region, path, show_pointer }`。
- `NiriCapture`：
  - `niri msg action screenshot-screen --path <abs>`（屏幕）。
  - `niri msg action screenshot-window --path <abs>`（窗口）。
  - `niri msg action screenshot --path <abs>`（区域 UI）。
  - `niri msg pick-color`（取色）。
- `GrimCapture` 兜底（若安装 grim/slurp）。
- 超时/文件出现等待/错误类型；无 GTK 依赖，可单测参数构造。
- 未来 `SmithayCapture` 实现同一 trait。

### 3.6 `yimi-archive-core`

- 打开 zip/tar/tar.gz/tar.xz/7z；枚举条目；解压到目录；进度/取消。
- 路径穿越/绝对路径/符号链接/设备节点防护；zip bomb 限制。
- 先做 `open/list/extract`；创建归档 P1。
- 测试：fixture 归档 + 恶意路径。

### 3.7 打包/安装

- 旧式 `.desktop` 模板（仅 `--desktop`）：输出 `<name>.desktop`，`Exec=/usr/local/bin/<name>`；原生应用默认 `.mapp`：`/Applications/<Name>.mapp`。
- `session/install-apps.sh`：构建/安装原生应用（或扩展 `install-system.sh`）；先 dry-run。
- 图标：`apps/native/<app>/data/icons/`；安装到 `~/.local/share/icons` 或 `/usr/share/icons`。
- `--version` 输出 `yimi-<name> <version>`。
- 日志/配置路径约定写进 appkit 文档。

## 4. 里程碑

### M0：workspace + appkit demo（2–3 天）——已完成

- [x] `apps/native/Cargo.toml`；`appkit` 成员。
- [x] `yimi-appkit-demo` 能在 niri 启动，app_id 正确，显示窗口/按钮。
- [x] 配置读写 + 日志 + 关于 + 单实例。
- **验收**：`cargo run -p yimi-appkit-demo` 启动；`niri msg windows` 看到 app_id；配置文件生成。

### M1：platform + calc/fsearch 抽取（3–5 天）——已完成

- [x] `yimi-platform` XDG/config/spawn/notify + 单测。
- [x] `yimi-calc`/`yimi-fsearch` 从 shell-core 抽出；Search 改依赖。
- [x] `shell/` 全量测试通过；Search `= ` 与文件搜索行为不变。
- **验收**：`cargo test -p yimi-shell-core` + `cargo test` 新 crate 通过；Search 手工验证。

### M2：capture + archive-core（3–5 天）——已完成（取色待人工点击）

- [x] `yimi-capture` niri 三种截图 + pick-color；参数单测。
- [x] `yimi-archive-core` 打开/枚举/解压 + 安全单测。
- **验收**：在 niri 里截屏/取色；解压 fixture zip；恶意路径被拒绝。

### M3：打包/Gate A（2–3 天）——已完成

- [x] `.desktop` 模板/图标/安装脚本 dry-run；`--version`。
- [x] 文档：appkit 用法、配置/日志约定、新增应用步骤。
- [ ] Gate A 检查表全部通过（取色还需一次真实鼠标点击验证）。
- **验收**：一个新应用对话能照着文档在 30 分钟内跑起空窗口。

## 5. Gate A 检查表

- [x] `apps/native` workspace 可构建；demo 在 niri 启动。
- [x] `yimi-appkit` 配置/日志/主题可用。
- [x] `yimi-platform` 单测通过。
- [x] `yimi-calc`/`yimi-fsearch` 抽取后 Shell 回归通过。
- [ ] `yimi-capture` 截图/取色在真实 niri 会话可用（屏幕截图已实测并验证 PNG；取色的参数与 JSON 解析有单测，`niri msg pick-color` 需要人工点击，尚未做最后一次验收）。
- [x] `yimi-archive-core` 安全测试通过。
- [x] `.mapp`/安装脚本 dry-run 成功（`/Applications/Terminal.mapp` 已实际安装）。
- [x] 文档完成；应用对话可以开工。

## 6. 测试计划

- 单元：配置迁移/原子写；XDG 路径；calc/fsearch 原单测；capture 参数；archive 安全。
- 集成：demo 启动；niri 截图/取色；fixture 归档解压；Shell 回归。
- 手工：窗口/主题/日志/关于/单实例。
- 性能：demo 启动 <300ms、RSS <50MB（appkit 本身）。

## 7. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| 抽取 calc/fsearch 导致 Shell 回归 | 先加测试再改；Shell 全量回归；保留 re-export |
| GTK4/appkit 设计过度 | 只做所有应用都重复的最小集；业务不进 appkit |
| 应用对话各自改共享 crate | Wave 0 后共享 crate 改动需单独 PR；app 对话不复制 |
| libarchive FFI 复杂 | 先 `compress-tools`/spike；封装在 core |
| niri 截图行为变化 | 适配层 + 集成测试；参数化 |
| 安装脚本权限 | dry-run；不自动 sudo；文档说明 |
| Wave 0 拖太久 | 严格 M0–M3；不做应用 UI；Gate A 后立即开工 |

## 8. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认依赖已装（总计划 §8.1）。
2. 建 `apps/native/Cargo.toml` + `appkit`。
3. `YimiApp`/`YimiWindow`/CSS/配置/日志；demo。
4. `yimi-platform` + 单测。
5. 抽 `yimi-calc`/`yimi-fsearch`，改 Shell，回归。
6. `yimi-capture`/`yimi-archive-core` + 测试。
7. `.desktop`/安装脚本/文档。
8. Gate A 验收，通知各应用对话开工。

## 9. 参考

- [总计划 §5](../native-apps-plan.md)
- [原生 Shell 计划](../native-shell-plan.md)
- GTK4：<https://docs.gtk.org/gtk4/>
- libadwaita：<https://gnome.pages.gitlab.gnome.org/libadwaita/doc/>
- libarchive：<https://libarchive.org/>
- niri IPC：`niri msg action screenshot --help`、`niri msg pick-color`


## 10. 实现记录（2026-11-14）

已落地：

- `apps/native` workspace + `appkit`（`YimiApp`/`YimiWindow`/`Config`/`logging`/`ui`/
  `i18n` 接入点）+ `yimi-appkit-demo`；真实 niri 会话启动，app_id 为
  `yimi-appkit-demo`（GApplication 的 D-Bus id 自动派生为 `dev.yimi.AppkitDemo`），
  单实例第二次启动只激活已有窗口。
- `crates/platform`（XDG/config/spawn/notify）、`crates/calc`、`crates/fsearch`、
  `crates/capture`、`crates/archive`；`shell-core` 改为依赖 calc/fsearch 并保留
  `search::evaluate` / `search::format_number` / `search::search_files` re-export。
- `apps/native/apps.list`、`session/install-apps.sh`（默认 dry-run；原生应用默认打包成
  `.mapp`，`--system` 写 `/Applications`，`--desktop` 仅旧式兼容）；
  `session/apps/yimi-app.desktop.in` 保留给 `--desktop`；`--version`/`--help`。
- 文档：[appkit 用法](appkit.md)。

和原计划的偏差：

- **libadwaita dev 头文件（已解决）**：用户安装 `libadwaita-1-dev` 后，系统
  pkg-config 构建、测试与 clippy 均通过；`apps/native/scripts/bootstrap-adw.sh`
  与 `env.sh` 保留给没有 dev 包/没有 root 的环境做兜底。
- **archive 使用 libarchive**：`libarchive-dev` 已安装，`yimi-archive-core`
  已从纯 Rust 解码器切到系统 libarchive（只读取 header/数据，路径校验、权限、
  大小上限与落盘仍由本 crate 控制）；生产依赖只剩 `thiserror`，纯 Rust 解码器
  仅在测试里用于生成 fixture。
- **MPRIS/keyring 未实现**：Wave 0 的 M1 只要求 XDG/config/spawn/notify；
  MPRIS 与 Secret Service 属于 Music/Mail（Wave 3/4），等有应用时再补。
- **gettext 未接入**：`i18n::tr` 现在是原样返回，界面中文硬编码，不是“已支持多语言”。
- **窄/宽断点未做**：`YimiWindow` 目前只有 `AdwToolbarView` + `AdwHeaderBar`；
  断点等应用需要时再加，不在 Wave 0 验收里。
