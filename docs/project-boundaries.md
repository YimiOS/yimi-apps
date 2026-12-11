# 项目边界与开发约定

## 仓库职责

- **Yimi-apps**：原生与 Tauri 应用、共享 crate、应用打包与安装脚本。
- **Yimi-shell**：自研 Shell、Smithay 合成器、桌面会话与集成；保留 niri 回退适配。
- 共享 crate 的权威源码在 `Yimi-apps/crates/`；Shell 仓库中的副本是构建快照，修改后需明确同步范围。
- 应用不导入 Shell 的 UI 代码；合成器能力通过适配层调用。

## 应用与 UI

- 当前原生应用使用 GTK4 + libadwaita，公共 UI 由 `yimi-appkit` 提供。
- Tauri 应用使用 TDesign React，依赖与图标版本保持一致。
- `apps/panel`、`apps/dock`、`apps/launcher` 是冻结的 Tauri Shell 原型；当前自研 Shell 在 Yimi-shell 中开发。
- GPUI 目前处于选型评估阶段，尚未替换现有 GTK 应用。

## 应用包与启动

- 原生应用由 `scripts/install-apps.sh` 打包为 `.mapp`；默认安装到 `~/Applications`，`--system` 安装到 `/Applications`。
- Launchpad 展示并启动应用程序目录中已安装的 `.iapp`/`.mapp`，读取 `Info.toml`、图标与入口。
- Launchpad 不负责 deb/rpm 转换、AppImage 解包或依赖解析；导入能力由 AppImport 提供。
- `.desktop` 是兼容入口，不作为 Launchpad 的应用包输入。
- AppImage 安装默认关闭 Yimi 应用沙箱，安装后默认直接运行；实现状态需分别核对导入与启动代码。

## 验收

- 以真实 Yimi Compositor + Yimi Shell 会话为主要集成环境，niri 用于回退兼容性验证。
- 原生应用执行 `cargo fmt`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`。
- GUI、输入法、剪贴板、拖放和性能需真实会话验收；单测通过不代表桌面集成已完成。
