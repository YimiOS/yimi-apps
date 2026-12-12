# Yimi Settings 开发计划

当前实现进度、验证记录及本机 KDE 功能对齐清单统一维护于 [设置开发进度](../../apps/settings/DEVELOPMENT.md)。本文保留架构与长期计划；历史勾选项不作为当前完成状态。

> **2026-11-29**：Tauri 应用 UI 从 Semi 改为 **TDesign**（`tdesign-react` / `tdesign-icons-react`）；本文中的 Semi 组件名按 TDesign 对应组件理解。
>
> 状态：已有基础，待扩模块
> 优先级：P0 / Wave 1（与 Terminal/Files/Screenshot/Archive 并行）
> 推荐技术：**Tauri 2（保留现有应用）+ Rust 后端 `yimi-settings-core`**
> 目录：`apps/settings/`（前端 `src/`，后端 `src-tauri/`）
> app_id：`yimi-settings`（Tauri identifier `dev.yimi.settings`）
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 通用与存储空间

- 左侧“通用”进入概览，右侧“存储空间”打开二级页面；保留 TDesign 风格与返回导航。
- 读取真实文件系统总量、已用、普通用户可用与系统保留空间；使用十进制容量单位。
- 异步命令 `storage_info` 在线程池内执行只读 `statvfs`，不遍历目录；系统盘与用户目录属于同一文件系统时只展示一次。
- 用户目录在独立文件系统时单独显示。提供加载、错误、刷新和低可用空间状态，未读取成功时不展示虚构容量。
- 已验证容量换算及边界测试、根文件系统实际读取、原生窗口中的页面导航与刷新、前端检查及 release 构建。

## 当前 UI（2026-12-08）

- 使用现有 Tauri 2 + React + TDesign；顶部页签改为固定左侧分类导航、右侧分组卡片，内容独立滚动。
- 导航含搜索、外观、键盘与输入法、应用管理、安全与隐私、会话、关于本机；保留现有后端操作。
- 设置窗口默认自动跟随系统，保留浅色、深色选项，偏好保存在本地；此主题只影响设置应用。
- 默认窗口 1040×740，最小 720×540。WebKit 实测六类页面切换与窄窗口无横向溢出，主题切换正常。
- typecheck、lint、前端生产构建与 Tauri release 构建通过。构建仍有前端单包超过 500kB 的提示。
- 提供 `scripts/package-settings.sh` 打包安装 `Settings.mapp`，默认 dry-run，`--apply` 用户安装，`--system` 系统安装，`--no-build` 使用已有 release；已安装的旧设置仍为 `/usr/local/bin/yimi-settings`，未自动替换。
- 应用图标为 TDesign 蓝底白色齿轮，与终端配套，源文件在 `src-tauri/icons/yimi-settings.png`。
- 已从源码构建打开真实 Tauri 窗口供预览，未覆盖 `/usr/local/bin/yimi-settings`。系统信息后端目前仍查询 niri，真实 Yimi 会话的合成器名称/显示器信息需要后续修正。

## 1. 结论

**不重写为 GTK4。** 现有 Tauri 设置已经能完成输入法、AppImage 应用管理、安全、会话、外观，缺的是 KDE 系统设置的模块：显示、声音、网络、蓝牙、电源、用户、日期时间、区域语言、默认应用、快捷键。

策略：

1. 把 `src-tauri` 里的系统查询/写入抽成 **`crates/settings-core`**（不依赖 Tauri/GTK），命令只做薄封装。
2. 前端从「6 个页签」改成「侧栏 + 分区」，保留现有页签。
3. 按模块补后端，每个模块先只读、再写；写操作必须真实生效、可回退。
4. 只有满足 §2.3 的触发条件，才评估原生 GTK4 前端；后端 crate 不变。

## 2. 目标与非目标

### 目标

- 替代 KDE 系统设置的日常模块：外观、显示、声音、网络、蓝牙、电源、日期时间、区域语言、键盘、默认应用、用户。
- 保留并强化现有：关于、输入法、应用（AppImage 生命周期/沙箱/文件访问/网络）、安全（信任公钥）、会话。
- 所有开关/滑块都接真实后端；设备/服务不存在时隐藏或显示“不可用”，不造假。
- 写操作有明确的成功/失败反馈；危险操作二次确认；需要权限时走 polkit。
- 启动 < 1.5s，常驻 < 350MB（Tauri/WebKit 的预算）。

### 非目标（本阶段不做）

- 重写为 GTK4/libadwaita 前端（除非触发 §2.3）。
- 分区管理、驱动管理、防火墙、VPN 细节、打印机、扫描仪（用专门工具或后续模块）。
- KDE KCM/KIO/Baloo 集成。
- 主题商店、图标包管理、全局菜单编辑。

## 3. 现状与复用

现有 `apps/settings`：

| 页签 | 现有能力 | 备注 |
| --- | --- | --- |
| 关于 | 主机名、OS、内核、会话、合成器、屏幕、输入法、键盘布局 | 只读 |
| 输入法 | 拼音/英文/切换 | `fcitx5-remote` |
| 应用 | AppImage 导入、更新、卸载、沙箱直通、目录授权、离线、版本/更新源 | 26 个 command 的主体 |
| 安全 | 信任公钥安装/列出/删除/吊销/解除吊销 | Ed25519 |
| 会话 | 会话信息、注销 | `niri msg action quit` |
| 外观 | 主题/壁纸等（基础） | 需确认实际持久化 |

可复用：

- `apps/settings/src-tauri` 的命令与 `crates/appimport`、`desktop-index`。
- `shell-core::sysinfo`、`indicators`（音量/网络/电池/输入法/通知）的读取逻辑。
- `yimi-appkit` 不适用（Tauri 前端用 TDesign）；但可以复用 `yimi-platform` 的路径/日志约定。

不能复用：

- `apps/desktop/src/apps/settings/SettingsApp.tsx` 的模拟 Wi-Fi/音量/亮度；只参考布局。

## 4. 技术方案

### 4.1 架构

```
apps/settings/src/            React + TDesign 前端（保留）
  App.tsx                     侧栏 + 分区路由
  sections/*.tsx              每个设置模块
  api.ts                      invoke 封装（类型化）

apps/settings/src-tauri/      Tauri 2 薄命令层
  lib.rs                      #[tauri::command] → settings-core
  capabilities/               最小权限

crates/settings-core/         无 Tauri/GTK
  display.rs                  niri outputs/output
  audio.rs                    wpctl/pactl
  network.rs                  nmcli/zbus
  bluetooth.rs                bluetoothctl/zbus
  power.rs                    logind/upower/power-profiles-daemon
  datetime.rs                 timedatectl
  locale.rs                   localectl + niri keyboard-layouts
  defaults.rs                 xdg-mime/gio mime
  users.rs                    accounts-service（P2）
  shortcuts.rs                niri config binds（P2）
  error.rs / command.rs       统一错误、argv 执行、超时
```

### 4.2 前端

- 布局：`AdwNavigationSplitView` 的 Web 等价物（TDesign `Layout` 侧栏 + 内容区），左侧分组：系统 / 硬件 / 网络 / 个人 / 应用 / 安全 / 关于。
- 保留现有页签的入口，不删除已有功能。
- 每个模块：
  - 加载态、错误态、空态（设备不存在）。
  - 保存按钮/自动保存二选一；危险操作二次确认。
  - 显示「当前值 / 默认值 / 应用后」。
- 不引入第二份 TDesign 副本；版本精确锁定 `tdesign-react@1.19.0` / `tdesign-icons-react@0.6.12`。

### 4.3 各模块后端

| 模块 | 读 | 写 | 优先级 |
| --- | --- | --- | --- |
| 外观 | 主题/壁纸/强调色/深色 | 写 `~/.config/yimi/theme.json`，通知 Shell 刷新 | P1 |
| 显示 | `niri msg --json outputs` | `niri msg output <name> mode/scale/transform/position/vrr`（临时）；持久化改 `~/.config/niri/config.kdl` 需备份 | P1 |
| 声音 | `wpctl status`/`wpctl get-volume` | `wpctl set-volume/set-mute/set-default`；输入设备 | P1 |
| 电源 | `/sys/class/power_supply`、`systemctl`、`powerprofilesctl` | 休眠/重启/关机（二次确认）、电源模式 | P1 |
| 默认应用 | `xdg-mime query default`、`.desktop` 列表 | `xdg-mime default` / `gio mime` | P1 |
| 网络 | `nmcli -t` 或 NetworkManager D-Bus | 连接/断开 Wi-Fi、启用/禁用、以太网 | P2 |
| 蓝牙 | `bluetoothctl` 或 BlueZ D-Bus | 扫描/配对/连接/移除 | P2 |
| 日期时间 | `timedatectl` | 时区/NTP/手动时间（polkit） | P2 |
| 区域语言 | `localectl`、`niri msg keyboard-layouts` | locale/键盘布局（写 niri config） | P2 |
| 用户 | accounts-service | 创建/删除/头像（polkit） | P3 |
| 快捷键 | 解析 niri `binds` | 写 niri config（备份 + 校验） | P3 |

**实现顺序**：先只读，确认数据正确；再写临时状态；最后写持久化配置。持久化写 niri 配置前必须备份、`niri validate`、失败回滚。

### 4.4 命令与安全

- 所有外部命令用 `argv` 数组，不拼 shell 字符串；设置超时（5s）；后台 `wait()` 防僵尸。
- `nmcli`/`bluetoothctl` 的输出解析放 `settings-core`，用 fixture 单测；不要把解析写在前端。
- 需要 root/polkit 的操作（时间、用户、系统级网络）用 `pkexec` 或 D-Bus polkit；失败要显示原因。
- Tauri `capabilities` 保持最小；不开放任意命令执行。
- 配置写入：临时文件 + `rename` 原子替换；权限 0600；写前备份 `.bak`。
- 不在前端保存密码；Wi-Fi 密码交给 NetworkManager/Secret Service。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| Tauri 2 | 应用壳 | MIT/Apache |
| React 19 + TDesign 1.19.0 | UI | MIT |
| `serde`/`serde_json` | 命令数据 | MIT/Apache |
| `zbus`（P2） | NetworkManager/BlueZ/logind | MIT |
| `toml`/`kdl`（P2） | 配置读写 | MIT |
| `yimi-settings-core` | 后端 | MIT |

## 5. 功能范围

### MVP（在现有基础上）

- 侧栏布局，保留关于/输入法/应用/安全/会话/外观。
- 显示：只读输出列表、当前模式/缩放；临时切换模式/缩放。
- 声音：输出/输入设备列表、音量、静音、默认设备。
- 电源：电池状态、休眠/重启/关机、电源模式（若可用）。
- 默认应用：浏览器/文件/终端/图片/视频/压缩包。
- 所有模块的错误/空态。

### P1

- 网络：Wi-Fi 扫描/连接/断开、以太网、飞行模式。
- 蓝牙：扫描/配对/连接。
- 日期时间：时区、NTP。
- 区域语言：locale、键盘布局。
- 外观：主题/壁纸/强调色持久化 + Shell 刷新。

### P2

- 用户管理、快捷键编辑、显示持久化写 niri 配置、颜色配置文件、打印机入口。

## 6. 里程碑

### M0：抽后端 + 布局（3–5 天）

- [ ] 新建 `crates/settings-core`，先搬 `system_info`/`set_input_method`/`logout` 的纯逻辑。
- [ ] `src-tauri` 命令改为调用 core；现有页签行为不变。
- [ ] 前端侧栏布局；现有页签全部可达。
- [ ] `cargo test` + `pnpm typecheck/lint/build`。
- **验收**：现有设置功能不回归；`niri msg windows` app_id 仍为 `yimi-settings`。

### M1：显示/声音/电源/默认应用（1.5–2 周）

- [ ] 显示只读 + 临时模式/缩放。
- [ ] 声音设备/音量/静音/默认。
- [ ] 电源状态/电源模式/危险操作确认。
- [ ] 默认应用读写。
- **验收**：在真实会话里改音量、切输出、改分辨率（临时）、设默认浏览器，均生效。

### M2：网络/蓝牙/日期/区域（1.5–2 周）

- [ ] Wi-Fi 扫描/连接/断开；以太网状态。
- [ ] 蓝牙扫描/配对/连接。
- [ ] 时区/NTP。
- [ ] locale/键盘布局。
- **验收**：连接真实 Wi-Fi（或 VM 网络）、配对蓝牙设备（若有）、改时区。

### M3：用户/快捷键/持久化/打磨（1–2 周）

- [ ] 用户列表/头像（P2）。
- [ ] 快捷键查看/编辑（写 niri config，备份 + validate）。
- [ ] 显示持久化。
- [ ] 性能、错误文案、无障碍、打包。
- **验收**：连续使用一周；无假开关；失败有明确提示。

## 7. 测试计划

- 单元：`nmcli`/`bluetoothctl`/`timedatectl`/`wpctl` 输出解析（fixture）；配置原子写/备份/回滚；命令 argv 校验。
- 集成：临时 XDG 目录写配置；`niri validate` 校验生成的配置；错误路径（设备不存在、权限拒绝）。
- GUI：真实 niri 会话逐模块点击；修改后重新打开确认持久化；注销/重登确认。
- 回归：`pnpm typecheck`/`lint`/`build`；`cargo test`/`clippy`。
- 安全：不执行前端传入的任意命令；密码不落盘；polkit 失败可见。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| Tauri/GTK3 与 GTK4 会话混用 | 设置是独立进程，不共享 GTK 主循环；实测无冲突 |
| WebKit 内存/启动 | 预算 350MB/1.5s；超了就评估原生前端（后端不变） |
| `nmcli` 文本解析脆弱 | 优先 D-Bus；MVP 用 `-t` 字段模式 + fixture 测试 |
| 蓝牙配对代理复杂 | MVP 用 `bluetoothctl`；P1 用 BlueZ Agent API |
| niri 配置写入风险 | 备份、`niri validate`、失败回滚；只改受控片段 |
| polkit 提示/失败 | 明确文案；不假设 agent 一定存在 |
| 模块范围失控 | 每波只做表格里的模块；P2 不提前 |

**备选**：如果 Tauri 在真机上性能不可接受，新建 `apps/native/yimi-settings` GTK4 前端，复用 `yimi-settings-core`；不重写后端。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认现有 `apps/settings` 可构建。
2. 新建 `crates/settings-core`，搬 `system_info`/输入法/注销的纯逻辑 + 单测。
3. `src-tauri` 命令改薄；跑通现有页签。
4. 前端改侧栏布局；保留 6 个页签。
5. 显示只读 → 临时写；声音；电源；默认应用。
6. 网络/蓝牙/日期/区域。
7. 每模块补 fixture 单测与错误态。
8. 性能与打包；更新本分册。

## 10. 参考

- 现有实现：`apps/settings/src/App.tsx`、`apps/settings/src-tauri/src/lib.rs`
- Tauri 2：<https://v2.tauri.app/>
- NetworkManager `nmcli`：<https://networkmanager.dev/docs/api/latest/nmcli.html>
- BlueZ：<https://git.kernel.org/pub/scm/bluetooth/bluez.git>
- niri IPC：`niri msg --json outputs`、`niri msg output --help`
- logind：`systemctl`/`busctl`；power-profiles-daemon：`powerprofilesctl`
