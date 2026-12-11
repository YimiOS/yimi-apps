# yimi-appkit：原生应用骨架

> 状态：Wave 0 已落地（2026-11-14）
> 代码：`apps/native/appkit/`
> 关联：[Wave 0 计划](wave-0-foundation.md) · [总计划](../native-apps-plan.md)

## 1. 它解决什么

新应用只写业务，窗口/主题/配置/日志/单实例/关于/文件选择都由 appkit 提供。
appkit **不包含任何业务逻辑**，也不认识 niri、Shell 或具体应用。

```rust
use yimi_appkit::prelude::*;

fn main() {
    YimiApp::new("hello", "Hello")
        .version(env!("CARGO_PKG_VERSION"))
        .run(|app| {
            let window = YimiWindow::new(app, "Yimi Hello");
            let label = gtk::Label::new(Some("你好，Yimi"));
            window.set_content(&label);
            window.present();
        });
}
```

## 2. 依赖与构建

需要 GTK4 开发包与 libadwaita 开发包：

```bash
sudo apt install libadwaita-1-dev
```

Wave 0 开发机已安装 `libadwaita-1-dev`，直接 `cargo build` 走系统 pkg-config
即可。若在无 root 的机器上只有运行时库，可以用仓库内 `.tools/` 的本地头文件兜底：

```bash
apps/native/scripts/bootstrap-adw.sh   # 一次性：apt-get download + 解包到 .tools/
source apps/native/scripts/env.sh       # 每次构建前（bash）
```

`env.sh` 在系统 dev 包存在时会自动 no-op。

构建与测试：

```bash
source apps/native/scripts/env.sh
cd apps/native
cargo build -p yimi-appkit --bin yimi-appkit-demo
cargo run   -p yimi-appkit --bin yimi-appkit-demo
cargo test  -p yimi-appkit
cargo clippy --workspace --all-targets -- -D warnings
```

`--version` / `--help` 在 GTK 初始化前处理，没有显示环境也能用：

```text
$ yimi-appkit-demo --version
yimi-appkit-demo 0.1.0
```

## 3. app_id 与单实例

- **安装标识不带 yimi 前缀**：app_id 用短名 `<name>`（如 `terminal`），Wayland 的
  `xdg_toplevel.app_id` 也是它，Dock/Search 按这个匹配。源码 crate 仍可叫
  `yimi-terminal`，但安装出来的二进制/`.mapp` 用 `terminal`/`Terminal.mapp`。
- GApplication 的 D-Bus id 必须是反向域名，appkit 自动从短名派生：
  `terminal` → `dev.yimi.Terminal`。应用不需要关心。
- GTK 默认会让 Wayland app_id 等于 D-Bus id；`YimiWindow` 在 `realize`/`map`
  时用 GDK 的 `gdk_wayland_toplevel_set_application_id` 覆盖回短名。
- GApplication 自带单实例：第二次启动会激活已有进程，appkit 只 `present()`
  已有窗口，不新建。

演示验证（真实 niri 会话）：

```bash
cargo run -p yimi-appkit --bin yimi-appkit-demo &
niri msg --json windows   # app_id = "yimi-appkit-demo"
```

## 4. 配置

路径：`~/.config/yimi/<name>/config.toml`，`<name>` 是 app_id 去掉 `yimi-`
（`terminal` → `terminal`）。文件结构：

```toml
schema_version = 1

[config]
counter = 3
```

```rust
#[derive(Default, Serialize, Deserialize)]
struct Settings { counter: u64 }

let mut config = Config::<Settings>::open("hello", 1)?;
config.value_mut().counter += 1;
config.save()?;
```

- 文件不存在：使用 `Default`，**不写盘**；`config.existed()` 可判断首次运行。
- schema 版本不匹配：返回 `Error::SchemaMismatch`，不会静默丢配置。
- 旧版本迁移：`Config::open_with_migration(...)`，迁移函数拿到旧的
  `toml::Value`；确认后再 `save()`。
- 保存走 `yimi-platform` 的原子写：同目录临时文件、`fsync`、`rename`、0600。

## 5. 日志

- 初始化：`YimiApp::run` 自动调用 `logging::init`；也可以单独
  `yimi_appkit::logging::init("hello")`。
- 路径：`~/.local/state/yimi/<name>/log`，追加写、0600，>2 MiB 轮转为 `log.1`。
- 环境变量：`YIMI_LOG` 优先，其次 `RUST_LOG`，默认 `info`，例如
  `YIMI_LOG=debug cargo run ...`。
- 同时写 stderr；日志文件打不开只警告，不影响应用启动。
- 代码里用 `tracing::{info, warn, error}`，不要 `println!` 记日志。

## 6. UI 小件

`yimi_appkit::ui`：

| API | 用途 |
| --- | --- |
| `empty_state(title, description)` | `AdwStatusPage` 空状态 |
| `error_banner(message)` | 已展开的 `AdwBanner` |
| `confirm(parent, heading, body, label, cb)` | 二次确认 |
| `open_file(parent, title, cb)` | 文件选择，回调拿到 `PathBuf` |
| `show_about(parent, name, version, icon, website)` | 关于对话框（MIT） |
| `add_app_action(app, name, accel, cb)` | 应用级动作/快捷键 |
| `add_window_action(window, name, accel, cb)` | 窗口级动作/快捷键 |

主题：`yimi.css` 映射 Semi 深色 token（背景 `#16161b`、卡片、8px 圆角、
强调色 `#3d7eff`）；`YimiApp` 启动时加载并设置 `PreferDark`。宽/窄断点、
gettext 多语言还没有实现（`i18n::tr` 当前原样返回）。

## 7. 新增一个原生应用

1. `apps/native/Cargo.toml` 的 `members` 加 `"yimi-<name>"`。
2. 新建 `apps/native/yimi-<name>/Cargo.toml`：
   ```toml
   [package]
   name = "yimi-<name>"
   version.workspace = true
   edition.workspace = true
   license.workspace = true
   rust-version.workspace = true

   [dependencies]
   yimi-appkit = { path = "../appkit" }
   ```
3. `src/main.rs` 用 `YimiApp`/`YimiWindow`（见 §1），app_id 用 `<name>`；
   二进制/`.mapp`/桌面入口也不加 `yimi-` 前缀。
4. 依赖共享 crate 时用 `path = "../../../crates/..."`（例如
   `yimi-fsearch`、`yimi-capture`、`yimi-archive-core`）。
5. 在 `apps/native/apps.list` 加一行（含 `bundle_id`/`bundle_name`）；原生应用默认由
   `scripts/install-apps.sh` 打成 `.mapp`，旧式 `.desktop` 仅 `--desktop` 使用。
6. 图标放 `apps/native/yimi-<name>/data/icons/`；先做空窗口，再写业务。
7. 验收：`cargo fmt`、`cargo clippy -- -D warnings`、`cargo test`；
   在 niri 里跑起来，`niri msg windows` 的 app_id 正确；配置/日志路径生成。

## 8. 边界

- appkit 里不要出现 `niri msg`、`wpctl`、文件系统业务；这些放共享 crate 或应用。
- 应用之间不互相 import；共享逻辑进 `crates/`。
- GTK/Adw 只用 appkit re-export 的版本（`yimi_appkit::gtk` / `adw`），避免版本漂移。
- 当前没有 MPRIS/keyring 封装（`yimi-platform` 只做 XDG/config/spawn/notify），
  Music/Mail 需要时再补，不要假装可用。
