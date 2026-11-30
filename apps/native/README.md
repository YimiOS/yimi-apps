# apps/native

Yimi 原生 GTK4 应用的 Cargo workspace。它和 `shell/` 是两个独立 workspace：
Shell 不依赖应用，应用通过 `crates/*` 与 `shell/shell-core` 使用共享能力。

```
appkit/          yimi-appkit：窗口/主题/配置/日志/通用 UI + yimi-appkit-demo
yimi-terminal/   GTK4 + VTE4 终端（M0 基本完成，M1 部分）
yimi-files/      GTK4 + GIO 文件管理器（M0 浏览）
yimi-screenshot/ GTK4 截图（M0 屏幕捕获）
yimi-archive/    GTK4 归档管理器（M0 打开/列表/解压）
apps.list        安装清单（默认打成 .mapp；session/install-apps.sh 读取）
scripts/env.sh   libadwaita dev 头文件缺失时的本地构建环境
scripts/bootstrap-adw.sh  没有 root 时把 libadwaita-1-dev 解到 .tools/
```

## 快速开始

```bash
# 正常机器：
sudo apt install libadwaita-1-dev

# 没有 root 的开发机（本仓库沙箱）：
apps/native/scripts/bootstrap-adw.sh
source apps/native/scripts/env.sh

cd apps/native
cargo run -p yimi-appkit --bin yimi-appkit-demo
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

安装原生应用（默认 `.mapp`）：

```bash
./session/install-apps.sh --apply terminal             # ~/Applications/Terminal.mapp
sudo ./session/install-apps.sh --apply --system terminal  # /Applications/Terminal.mapp
```

`--version`/`--help` 不依赖显示环境；demo 在 niri 里的 Wayland app_id 是
`yimi-appkit-demo`，配置在 `~/.config/yimi/appkit-demo/config.toml`，日志在
`~/.local/state/yimi/appkit-demo/log`。

完整约定（新增应用、app_id、配置 schema、日志、安装）见
[docs/apps/appkit.md](../../docs/apps/appkit.md) 与
[docs/apps/wave-0-foundation.md](../../docs/apps/wave-0-foundation.md)。
