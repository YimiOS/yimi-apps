# Yimi-apps

Yimi 的应用、共享 crate 与前端工作区。2026-11-30 从
[`Yimi-Desktop`](https://github.com/YimiOS/Yimi-Desktop) 拆出。

## 内容

```text
apps/
  desktop/       Tauri 2 Web 原型 / 旧桌面外壳
  settings/      Tauri 设置（TDesign）
  launchpad/     Launchpad
  panel/ dock/ launcher/   已冻结的 Tauri Shell 原型
  native/        GTK4 原生应用（yimi-appkit + terminal/files/screenshot/archive）
crates/
  platform/ calc/ fsearch/ capture/ archive/ desktop-index/ appimport/
packages/
  calculator/ calendar/ 以及 wm/theme/system/ui 骨架
scripts/install-apps.sh      原生应用 .mapp 安装
scripts/package-settings.sh  Tauri 设置 .mapp 打包与安装
session/apps/                 .desktop 模板与 AppImage MIME 注册
docs/apps/                    应用分册（从 Yimi-Desktop 复制）
```

## 构建

```bash
pnpm install

# 前端 / Tauri
pnpm typecheck
pnpm build
pnpm dev:settings

# 原生 GTK4 应用
cd apps/native
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# 安装原生应用（默认 dry-run）
./scripts/install-apps.sh --dry-run
./scripts/install-apps.sh --apply
```

`.mapp` 安装到 `~/Applications`；`--system` 写 `/Applications`。
自研 Shell、合成器与桌面会话在 `Yimi-shell` 仓库开发，保留 niri 回退适配。

## 边界

- Tauri 应用 UI 统一 **TDesign**（`tdesign-react` / `tdesign-icons-react`）；不再新增 Semi。
- GTK 应用继续 `yimi-appkit`。
- 已冻结的 Tauri Shell（`apps/panel`、`apps/dock`、`apps/launcher`）不迁移。
- Launchpad 只消费 Applications 里已安装的 `.iapp`/`.mapp`，不处理 deb/rpm/未解包 AppImage。
