# Launchpad、`.mapp` 应用包与 AppImage / `.iapp`

> **2026-11-29 范围收窄**：Launchpad 只扫描 Applications 目录里**已安装的 bundle**（`appimport` 产出的 `.iapp` 和原生 `.mapp`），**不支持** deb/rpm、未解包 `.AppImage`、`.desktop`，也不在 Launchpad 内做导入/转换。AppImport 是独立产品，负责把 AppImage/deb/rpm 变成 `.iapp`。详见 [2026-11-29 重组决策](reorg-2026-11-29.md)。

状态：**M1/M2/M3a/M3b-CLI/M3b-UI（基础）/M4（基础）已实现**。M1 包含 Dock 启动台入口、`/Applications/Launchpad.mapp`、`layout.toml` 分页持久化；M2 包含文件夹、拖拽、重命名、删除和拖出；M3a 已扫描 `.mapp`/`.iapp` 并解析 `Info.toml`；M3b 已提供 `yimi-appimport` CLI，Settings 应用页已接入图形导入、用户/系统级卸载和替换式重新导入；M4 已保留增强元数据并显示版本/更新源，支持通过 `update_url` JSON 清单检查更新，以及**用户确认后下载、Ed25519 清单签名验证、SHA-256 校验并原子替换**，并支持签名清单内的 `next_key_id`/`next_public_key` 公钥轮换；Settings 已提供信任公钥的安装/列出/删除、批量检查与缓存；用户级 systemd timer 会定期后台检查（只检查，不自动下载）。`.iapp` 已默认通过 **bubblewrap** 沙箱启动；启动策略和宿主目录访问都由用户控制（Settings 应用页可显式允许直通、按目录授权），bundle 自己不能关闭沙箱或申请权限，见 §9。

## 1. 核心概念

### `.mapp` 是应用包，不是 Launchpad 文件夹

- `.mapp` 对应 macOS 的 `.app`：一个目录 bundle，包含可执行文件、资源、图标和元数据。
- `Applications/` 是存放 `.mapp` 的目录，对应 macOS 的 `/Applications`（系统）和 `~/Applications`（用户）。
- **Launchpad 本身就是一个系统应用包**：`/Applications/Launchpad.mapp`。
- `Launchpad` / “启动台”是同一个应用的英文/中文**显示名**，不是两个 bundle。
- Launchpad 里的**应用文件夹**是 UI 组织，不是 `.mapp`；数据在 `~/.local/share/yimi/launchpad/layout.toml`。

### `.iapp` 是 AppImage 解包后的集成应用包

- 通用 AppImage：单个 `.AppImage` 文件，便携，未集成。
- 增强 AppImage：AppImage + `yimi.toml` 元数据，可自动集成。
- `.iapp`：AppImage 解包后放进 `Applications/` 的集成应用包；和 `.mapp` 一样是应用包，用来区分“通用 AppImage”和“适配本系统的应用”。

### `.desktop`

`.desktop` 继续作为 Linux/旧应用兼容入口；新 Yimi 应用优先 `.mapp`，AppImage 集成后用 `.iapp`。

```text
/Applications/
  Launchpad.mapp/       # 系统级 Yimi 原生应用包，中文显示名“启动台”

~/Applications/
  Zed.iapp/             # 用户级 AppImage 解包后的集成应用
```

## 2. Applications 目录：系统 + 用户

Yimi 使用两个应用目录：

```text
/Applications/              # 系统级 .mapp/.iapp；root 所有，系统应用
~/Applications/             # 用户级 .mapp/.iapp；当前用户可写
```

**不再设 `~/AppImages/` 这类“原始 AppImage 存放目录”**：AppImage 不是放一个文件夹里长期运行的东西，双击即进入安装流程（见 §3.1），装完就以 `.iapp` 应用包的形式住在 `Applications/`。

Apple 的实际情况：

- `/Applications`：所有用户可用的主应用目录，位于根级；
- `~/Applications`：按用户安装目录，只对该用户可见；
- 现代 macOS 还有 `/System/Applications`，存放 Apple 自带系统应用。

Yimi 采用“系统 + 用户”两个 Applications，和 macOS 的 `/Applications` / `~/Applications` 对齐。Linux 侧不额外引入 `/System/Applications`，系统应用放在 `/Applications`；如果未来需要区分“OS 内置”和“系统级安装”，再增加内部只读层。

- `Applications/` 只放应用包（`.mapp`、`.iapp`），不放 Launchpad 布局。
- 文件管理器/Launchpad 可以按语言显示“应用程序”，但不重命名实际目录。
- **用户目录优先**：同一个 bundle ID 同时存在于 `~/Applications` 和 `/Applications` 时，用户版本覆盖系统版本。
- 用户应用导入默认写 `~/Applications`，不需要 root；系统级安装写 `/Applications`，由特权 helper/polkit 完成。
- 通用 AppImage 不保留存放目录；双击 `.AppImage` 调起安装器，拖到 `~/Applications` 安装成 `.iapp`。系统级安装只由管理员手动完成。
- 开发/测试可用 `YIMI_APPLICATIONS_DIRS`（冒号分隔）覆盖搜索路径；默认顺序：`~/Applications` → `/Applications`。

## 3.1 AppImage 安装流程（类 macOS dmg）

- 双击任意 `.AppImage` → 系统按 MIME 类型调起 **Yimi 安装器**（`shell/yimi-installer`，原生 GTK 小窗）。用户级关联由 `session/install-user-mime.sh` 安装：`session/mime/yimi-appimage.xml`（`application/x-appimage`）+ `session/apps/yimi-installer.desktop` + `xdg-mime default`；实测 `gio open foo.AppImage` 会拉开安装器而不是运行它。
- 安装器展示应用名/图标/版本/来源，用户把应用**拖到 `~/Applications`**（或点“安装”）即完成：解包成 `.iapp` 并写入 `Info.toml`；系统级安装需要管理员手动执行，普通用户不写 `/Applications`。
- **默认不再就地运行 AppImage**；只有用户在文件管理器里显式右键“运行”才执行原文件（不安装）。
- 卸载/更新沿用 `.iapp` 生命周期（`yimi-appimport --remove/--update`）。

## 3. `.mapp` 应用包结构

```text
/Applications/Launchpad.mapp/
  Info.toml
  bin/yimi-launchpad
  Resources/
    icon.png
```

`Info.toml`：

```toml
schema = 1

id = "org.yimi.Launchpad"
bundle_name = "Launchpad"
exec = "bin/yimi-launchpad"
icon = "Resources/icon.png"
kind = "native"

[names]
default = "Launchpad"
en = "Launchpad"
zh_CN = "启动台"
```

- `id` 稳定身份，不随文件名/语言变化。
- `bundle_name` 是磁盘 bundle 的规范名（不含 `.mapp`），采用 Apple 的 ASCII 稳定名。
- `[names]` 是显示名：中文显示“启动台”，英文显示“Launchpad”。
- `exec` 是相对 bundle 根的可执行路径；启动时 `cwd` 设为 bundle 根。
- `kind = "native"` 表示原生/Yimi 应用包。

### 3.1 磁盘名、显示名与系统语言（Apple 策略）

**磁盘 bundle 名固定，不随语言重命名；只切换显示名。**

| 系统语言 | 磁盘路径 | 显示名 |
| --- | --- | --- |
| 中文 | `/Applications/Launchpad.mapp` | 启动台 |
| 英文 | `/Applications/Launchpad.mapp` | Launchpad |

显示名解析：

```text
LC_ALL / LANGUAGE / LANG
  → zh_CN / zh → names.zh_CN
  → en → names.en
  → 其他 → names.default
```

- 语言切换由 Shell（Dock/Launchpad/Search/文件管理器）重新读取，不移动/重命名 bundle。
- 布局、桌面入口、日志都用 bundle ID `org.yimi.Launchpad` 定位。
- 磁盘路径是 ASCII，脚本、`.desktop` 的 `Exec`、日志都稳定。
- 之前讨论的 `启动台.mapp` 不再作为磁盘名；`启动台` 只作为中文显示名。这样才与 Apple 的策略一致。

### 3.2 Apple 是怎么做的

Apple 的核心是 **稳定 bundle 身份 + 本地化显示名**：

1. **Bundle ID 稳定**：例如 `com.apple.mail`，语言变化不影响身份。
2. **Info.plist** 声明 `CFBundleName`（短名）和 `CFBundleDisplayName`（Finder/Launchpad 显示名）。
3. **InfoPlist.strings** 按语言放在 `Resources/zh_CN.lproj/`、`en.lproj/` 等，写本地化的 `CFBundleDisplayName`。
4. **Finder / LaunchServices / NSFileManager** 使用 localized display name 展示；`ls` 看到的 bundle 文件名通常仍是英文规范名（如 `Mail.app`）。
5. **系统文件夹名**（Applications、Desktop、Documents 等）也由 Finder 本地化；实际路径不随语言改变。
6. 应用内部菜单/文案由 `.lproj` 资源和 `NSLocalizedString` 本地化。

所以中文 macOS 里 Finder 显示“邮件”“日历”“启动台”，但 shell 路径通常仍是 `Mail.app`、`Calendar.app`、`Launchpad.app`。**语言切换不会把 `.app` 改名。**

Yimi 的映射：

- 稳定 ID：`org.yimi.Launchpad`；
- `bundle_name` / 目录：`Launchpad`；
- `Info.toml [names]`：对应 `InfoPlist.strings`；
- Dock/Launchpad/Search/文件管理器：显示本地化名；
- `/Applications`：路径稳定，显示名可本地化为“应用程序”。

这与 Apple 一致：**磁盘路径不变，界面按语言显示**。

## 4. `.iapp` 应用包结构

```text
~/Applications/Zed.iapp/
  Info.toml
  AppRun
  zed.desktop
  .DirIcon
  usr/
    ...
```

`Info.toml`：

```toml
schema = 1

id = "dev.zed.Zed"
name = "Zed"
exec = "AppRun"
icon = ".DirIcon"
kind = "appimage"
# 可选；默认 true。仅对 .iapp 生效，false 时直接启动。
sandbox = true

source = "appimage"
source_path = "/home/user/AppImages/Zed.AppImage"
source_sha256 = "..."
enhanced = true
```

- `.iapp` 是应用包目录，放在 `/Applications`。
- 解包使用 AppImage 的 `--appimage-extract`，不依赖 FUSE。
- `kind = "appimage"` 表示来自 AppImage 集成。
- `enhanced = true` 表示源 AppImage 带 `yimi.toml` 元数据；`false` 表示通用 AppImage 解包后生成的最小元数据。
- 启动时 `cwd` 设为 bundle 根，执行 `AppRun`；`.iapp` 默认在 bubblewrap 沙箱里执行。
- `.mapp` 是 Yimi 信任的应用，直接启动；`.iapp` 默认沙箱启动，只有用户可在 Settings 或 `~/.config/yimi/sandbox/optout` 中显式允许直通（不建议）。
- `.mapp` 和 `.iapp` 共用 `Info.toml` 字段；区别在 `kind` 和内容来源。

## 5. 增强 AppImage

增强 AppImage 仍是标准 AppImage，额外带 Yimi 元数据，例如根目录 `yimi.toml`：

```toml
schema = 1
id = "dev.zed.Zed"
name = "Zed"
version = "0.200.0"
entry = "AppRun"
desktop = "zed.desktop"
icon = ".DirIcon"
update_url = "https://example.com/zed/update.json"
homepage = "https://zed.dev"
license = "GPL-3.0-or-later"
```

- 安装器读取元数据，不猜名称/图标/入口；`bundle_name`/`version`/`update_url`/`homepage`/`license` 会写入生成的 `Info.toml`；
- `entry`、`desktop` 和图标路径限制在 bundle 内，拒绝绝对路径与 `..`；
- 可以直接单文件运行，也可以导入为 `.iapp`；
- 推荐的应用发布格式；
- 通用 AppImage 也支持导入，只是需要从解包内容推断元数据，徽标显示“通用 AppImage”。

`update_url` 指向一个**小型 JSON 更新清单**，不是 AppImage 本体：

```json
{
  "version": "0.201.0",
  "download_url": "https://example.com/zed/zed-0.201.0-x86_64.AppImage",
  "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
  "notes": "修复 Wayland 输入法问题",
  "signature": "base64-ed25519-signature",
  "key_id": "yimi-release",
  "next_key_id": "yimi-release-2027",
  "next_public_key": "base64-ed25519-public-key-pem"
}
```

- `version` 必填，使用 SemVer（可带 `v` 前缀）；安装器用当前 `Info.toml` 的 `version` 比较；
- `download_url` 在检查时可省略；执行 `--update` 时必填，必须是 `http(s)` URL；
- `sha256` 在检查时可省略；执行 `--update` 时**必填**，必须是 64 位十六进制，下载后校验不匹配会删除临时文件并保留旧版本；
- `notes` 可选，显示在 Settings 的更新结果中；
- `signature` 是 Ed25519 签名的标准 base64（64 字节）；`key_id` 选择受信任公钥，两者必须同时提供或同时省略；
- `next_key_id` / `next_public_key` 可选，必须同时出现；`next_public_key` 是标准 base64 的 Ed25519 PEM 公钥。它们允许当前受信任密钥在签名清单中声明下一把公钥，更新成功安装后写入信任目录；旧公钥不会自动删除，确认新密钥生效后应手动 `--revoke-key` 旧 key_id。未签名的轮换清单会被拒绝；
- **检查更新**可以读取未签名清单并显示“未签名”，但 **`--update` 和 Settings 的“下载并更新”只接受签名已验证的清单**；签名缺失、公钥缺失或校验失败都会拒绝替换；
- 签名载荷是以下 UTF-8 文本，字段先去首尾空白，长度是 UTF-8 字节数；`signature`/`key_id` 本身不参与签名。没有轮换字段时载荷到 `notes` 为止；有轮换字段时追加最后两行：

```text
yimi-update-v1
version:<len>:<version>
download_url:<len>:<download_url>
sha256:<len>:<sha256>
notes:<len>:<notes>
next_key_id:<len>:<next_key_id>
next_public_key:<len>:<next_public_key>
```

- 受信任公钥路径：系统级 `/etc/yimi/trusted-keys/<key_id>.pem`；用户级 `~/.config/yimi/trusted-keys/<key_id>.pem`。系统级 `.iapp` 只使用 `/etc`，用户级 `.iapp` 先查用户目录，再回退 `/etc`；
- 公钥管理：`yimi-appimport --trust-key <pem> --key-id <id> [--system]` 安装/轮换（同 ID 覆盖），`--untrust-key <id> [--system]` 删除信任（之后可重新安装），`--revoke-key <id> [--system]` 持久吊销，`--unrevoke-key <id> [--system]` 解除吊销，`--list-trusted-keys` 列出用户与系统公钥及 `有效/已吊销` 状态；安装前用 `openssl pkey -pubin` 校验 PEM 且必须是 Ed25519，写入临时文件后原子替换，权限 0644；
- 吊销列表位于 `trusted-keys/revoked`（用户级 `~/.config/yimi/trusted-keys/revoked`，系统级 `/etc/yimi/trusted-keys/revoked`），每行一个 key_id；吊销状态优先于公钥存在性，被吊销的 key_id 即使公钥仍在或重新安装也会拒绝签名验证，直到 `--unrevoke-key`；`--trust-key` 不会自动解除吊销；
- 用户级公钥写入 `$XDG_CONFIG_HOME/yimi/trusted-keys` 或 `~/.config/yimi/trusted-keys`，无需 root；系统级写入 `/etc/yimi/trusted-keys`，需要 root（Settings 通过 `pkexec`）；
- 检查通过 `curl` 拉取，限制 HTTP(S)、1 MiB、20 秒和最多 3 次重定向；
- 下载通过 `curl` 拉取，限制 HTTP(S)、2 GiB、600 秒和最多 3 次重定向；不会执行清单里的任意命令。

## 6. Launchpad 文件夹与布局

Launchpad 的文件夹是 UI 组织，不占用 `.mapp`：

```text
~/.local/share/yimi/launchpad/
  layout.toml
```

`layout.toml`：

```toml
schema = 1

pages = [
  [
    "mapp:org.yimi.Settings",
    "iapp:dev.zed.Zed",
    "folder:dev",
  ],
  [
    "desktop:firefox-esr.desktop",
    "folder:games",
  ],
]

[[folders]]
id = "dev"
name = "开发"
icon = "applications-development"
apps = [
  "desktop:alacritty.desktop",
  "mapp:org.yimi.Settings",
]
```

- 文件夹不创建 `开发.mapp`；只是布局数据。
- 3×3 预览、打开、重命名、拖入/拖出、自动解散。
- 稳定 ID：
  - `mapp:<bundle-id>`
  - `iapp:<bundle-id>`
  - `desktop:<desktop-id>`
  - `folder:<folder-id>`
- 布局不存绝对路径；加载时移除已不存在的应用、空文件夹和失效的文件夹引用，不从页面崩溃。
- Launchpad 自身不出现在 Launchpad 网格里；通过 Dock 入口打开。

## 7. Dock 入口

Dock 左侧两个独立入口：

- **启动台 / Launchpad**：九宫格图标，解析 `org.yimi.Launchpad`，启动 `/Applications/Launchpad.mapp/bin/yimi-launchpad`；当前先用 `/usr/local/bin/yimi-launchpad` 过渡。
- **搜索 / Search**：放大镜图标，启动现有 `yimi-launcher`。

两者是两个独立应用，不互相替代；Launchpad 是短暂打开的全屏 overlay，不需要运行中圆点。Launchpad 使用单实例锁：再次点击 Dock 图标会关闭已打开的 overlay，不会叠加多个实例；从 Launchpad 启动应用后进程会自动退出。Dock 从 5 个固定项变成 6 个后重新量宽度，预计 300 → 340，底部 exclusive zone 仍为 68。

macOS 只作为交互参考：分页、拖拽、文件夹、3×3 预览；不复制图标、壁纸或商标资源。

## 8. 应用发现与桌面索引

`crates/desktop-index` 后续扩展为“应用目录”：

```text
扫描顺序：
  ~/Applications/*.mapp
  ~/Applications/*.iapp
  /Applications/*.mapp
  /Applications/*.iapp
  ~/.local/share/applications/*.desktop
  /usr/share/applications/*.desktop
```

合并规则：

- `.mapp` / `.iapp` 优先于同名 `.desktop`；
- 同一 bundle ID 用户目录优先，覆盖 `/Applications` 里的系统版本；
- `Info.toml` 解析失败不阻塞其他应用，记录错误并在设置里可见；
- `AppEntry` 增加 `kind`、`bundle_path`、`enhanced` 等字段；
- Launchpad/Search 共用同一目录服务，不各自扫描。Search 会读取 `~/.local/state/yimi/launcher/usage.json`，按最近启动时间和次数排序，空查询时先显示“最近使用”分组。

`.desktop` 保留给 deb/旧应用；新 Yimi 应用优先 `.mapp`。

## 9. AppImage 导入 / 卸载 / 更新

### 沙箱启动（`.iapp`）

`.iapp` 是第三方 AppImage 解包出来的应用，默认由 `crates/desktop-index` 通过 **bubblewrap**（`bwrap`）启动；`.mapp` 是 Yimi 信任的应用，直接启动。

- 私有持久 HOME：`~/.local/share/yimi/sandbox/<sanitized-id>/home`（0700），挂载为沙箱内 `/tmp/yimi-home`；
- 宿主根只读；宿主 `$HOME` 默认整体隐藏（仅把 `.iapp` bundle 自身只读绑定回去），`/tmp` 是私有 tmpfs，`/sys` 只读，`/proc`、`/dev`、`/dev/shm` 独立；
- 默认共享网络（桌面应用需要联网），但 unshare 进程/IPC/user/UTS 等命名空间；用户可在 Settings 应用页按应用关闭网络，关闭后 bwrap 不再传 `--share-net`，应用只能访问沙箱内的回环网络；`XDG_RUNTIME_DIR` 绑定进沙箱供 Wayland/pipewire/DBus 使用；
- 若存在 `/dev/dri`、`/dev/snd` 则绑定；
- 调用方（Launchpad/Search）启动后立即退出，因此沙箱不使用 `--die-with-parent`，应用生命周期独立；
- 沙箱策略由**用户**控制：Settings 应用页的“允许直通”会把 `iapp:<id>` 写入 `~/.config/yimi/sandbox/optout`；bundle 内的 `Info.toml` 不能关闭沙箱；
- 默认不暴露任何宿主个人目录；用户可在 Settings 应用页的“文件访问”中逐个授权**已存在的目录**，选择只读或读写。授权记录在 `~/.config/yimi/sandbox/permissions`，每行是 `iapp:<id><TAB>ro|rw<TAB><canonical path>`；
- 网络默认开启；用户可在 Settings 应用页关闭单个应用的网络。离线应用记录在 `~/.config/yimi/sandbox/network`，每行一个规范 `iapp:<id>`；这是用户级策略，bundle 不能自行关闭或申请网络权限；
- 授权路径在保存时 canonicalize（解析符号链接）；启动时重新检查，符号链接被换掉或目录消失就跳过该授权。拒绝 `/` 和整个宿主 `$HOME`，每个应用最多 32 个目录；包含 bundle 自身的授权会被跳过，避免应用获得自身可执行目录的写权限；
- 只授权目录，不做文件级白名单；读写授权会让应用修改该目录下的所有内容，请只选择确实需要的目录；
- 卸载应用会同时清除它的用户级直通标记、文件访问授权和离线标记；
- Settings 的更新/重新导入会先清除该应用的直通标记、文件访问授权和离线标记，避免新版本继承旧版本的权限；命令行 `yimi-appimport --update` / `--replace` 不经过 Settings，仍保留这些策略，使用前应确认新版本可信；
- 需要系统安装 `bubblewrap`；缺失时启动失败并返回明确错误。

AppImage 的显示后端与 XWayland 兜底：

- 一些 AppImage 自带的 `apprun-hooks/linuxdeploy-plugin-gtk.sh` 会强制 `GDK_BACKEND=x11`；如果机器没有可用的 X server，GTK 会直接启动失败。部分 bundle 还带旧 `libwayland-client`，系统 Mesa 需要更新符号。
- `Info.toml` 可选 `display = "auto" | "wayland" | "x11"`，默认 `auto`。`auto` 扫描 `apprun-hooks/*.sh`，发现 `GDK_BACKEND=x11` 或 `YIMI_GDK_BACKEND:-x11` 就走 X11；否则走 Wayland。`wayland`/`x11` 可显式覆盖。
- X11 走真实 XWayland：`desktop-index` 先复用可用的 `DISPLAY`；否则在空闲 socket 上启动 `xwayland-satellite <display> -ac`，等待 `xdpyinfo` 可用。沙箱内只读绑定 `/tmp/.X11-unix`、设置 `DISPLAY`；不会把整个宿主 X server 的授权文件暴露给应用。
- niri 26.04 在 `PATH` 中检测到 `xwayland-satellite`（>=0.7）后会自动创建 X11 socket，不需要 `niri.kdl` 的 `spawn-at-startup`；当前主机已安装到 `/usr/local/bin`。
- 导入时 `crates/appimport` 仍把 GTK hook 改为 `GDK_BACKEND="${YIMI_GDK_BACKEND:-x11}"`，让 `auto`/`x11` 能生效。只有显式 `display = "wayland"` 且 bundle 自带旧 `libwayland-client` 时，`desktop-index` 才设置 `YIMI_GDK_BACKEND=wayland` 并预加载系统 `/usr/lib/x86_64-linux-gnu/libwayland-client.so.0`；不再对每个 `.iapp` 全局预加载。
- 已用 CC-Switch（X11 hook + 旧 libwayland-client）实测：自动走 `xwayland-satellite :2 -ac`，窗口正常打开；仍可能出现 bundle 内 gio 模块的无害符号警告。

边界：这不是虚拟机，仍共享内核；网络默认共享，但可由用户按应用关闭；宿主 `$HOME` 默认整体不可见，`.iapp` bundle 自身只读绑定。用户显式授权目录后，应用只能访问这些目录；读写授权等于把该目录的修改能力交给应用，直通则完全放弃这层边界，二者都只应对可信应用使用。`Info.toml` 无法自行关闭沙箱或申请目录。目前没有 XDG portal/文件选择器集成，授权是直接路径能力；实测让沙箱内的非 Flatpak 应用调用 portal FileChooser 时，portal 返回的是宿主真实路径，而该路径在沙箱内不可读，因此不能直接把它当作沙箱文件授权，需要单独的 portal broker/文档门户方案；该方案已评估并暂缓，不作为近期项；X11 应用通过 XWayland 兜底，X11 的隔离面比 Wayland 大（共享 X server socket），仍应只用于可信应用；需要宿主配置/设备的应用可能需要调整或由用户显式允许直通。沙箱内应用数据在私有 HOME 中持久化，删除对应沙箱目录即可重置。

### 导入

已提供 CLI 与 Settings 应用页：

```bash
yimi-appimport ~/应用/Foo.AppImage
# 默认 -> ~/Applications/Foo.iapp
sudo yimi-appimport ~/应用/Foo.AppImage --system
# 系统级 -> /Applications/Foo.iapp
sudo yimi-appimport ~/应用/Foo.AppImage --system --replace
# 替换同 ID 的系统级 .iapp
```

Settings → 应用：

- “选择文件”调用 zenity 文件选择器；
- 默认导入到 `~/Applications/<id>.iapp`；
- 打开“安装到 /Applications”后通过 `pkexec yimi-appimport --system` 请求管理员权限；
- “替换同 ID 的已有 .iapp”对应 `--replace`；
- “重新导入”用已记录的 `source_path` 重新执行同 ID 替换；
- 列表读取 `~/Applications` 与 `/Applications` 的 `Info.toml`，用户目录优先；显示 `v<version>` 与“更新源”；
- “检查更新”对配置了 `update_url` 的 `.iapp` 拉取 JSON 清单，显示可更新版本、下载地址、SHA-256 和说明；
- 应用页顶部“全部检查”批量检查所有配置了 `update_url` 的 `.iapp`，结果写入 `~/.cache/yimi/updates/update-status.json`；打开 Settings 时直接显示上次检查时间与可更新数量，单个应用失败不会中断整批；
- 用户级 `yimi-update-check.timer` 在启动后约 2 分钟首次运行（最多 10 分钟随机延迟），之后每 6 小时执行 `yimi-appimport --check-updates`；只检查并写缓存，不下载、不安装；
- 检查后若清单带 `download_url`、`sha256` 且签名已验证，出现“下载并更新”；必须再次确认，才会下载、校验并替换同 ID 的 `.iapp`，不会静默更新；
- 更新包缓存在 `~/.cache/yimi/updates/`（系统级 root 调用时为 `/var/cache/yimi/updates/`），并作为新的 `source_path` 写入 `Info.toml`，供“重新导入”使用；若更新包的 `yimi.toml` 省略 `update_url`/`homepage`/`license`/`version`，安装器会继承旧 `Info.toml` 的值，避免更新后丢失更新源；
- 若签名清单带 `next_key_id`/`next_public_key`，安装成功后会安装下一把公钥并提示 `已轮换签名公钥`；旧 key_id 仍有效，必须手动吊销；轮换公钥失败不会回滚已完成的 `.iapp` 替换，会明确报错；
- 系统级更新由 Settings 调 `pkexec yimi-appimport --update <id>`；
- 系统级卸载由 Settings 调 `pkexec yimi-appimport --remove <id>`，仅删除 `/Applications` 下的 `.iapp`。

流程：

1. 选择 `.AppImage`（不自动执行）。
2. 检查文件类型、可执行位、SHA-256。
3. 在临时目录执行 `--appimage-extract`。
4. 查找 `AppRun`、`yimi.toml`、`.desktop`、`.DirIcon`。
5. 读取/推断 ID、名称、版本、图标、入口。
6. 默认目标目录：`~/Applications/<id>.iapp/`（无需 root）；系统级安装才写 `/Applications/<id>.iapp/`，通过特权 helper/polkit。
7. 写 `Info.toml`，保留入口、图标和增强元数据；入口/图标指向 bundle 内的相对路径。
8. 加入 `layout.toml` 最后一页，或用户指定文件夹。
9. 显示“通用 AppImage”或“增强 AppImage”/“Yimi 应用”徽标。

### 卸载

```bash
yimi-appimport --remove iapp:dev.zed.Zed
# 用户级直接删；系统级需要 root / pkexec
```

- Settings 对用户级 `.iapp` 直接删除，对系统级 `.iapp` 通过 `pkexec yimi-appimport --remove <id>`；
- 只删除 `~/Applications` 或 `/Applications` 下的 `.iapp`，不删除原始 AppImage；
- `.mapp` 是系统/用户应用包，不从 Settings 卸载；`.mapp` 的删除仍由系统包管理或用户手动处理；
- 生成的 `.desktop`、图标缓存清理仍在后续；Launchpad 加载 `layout.toml` 时会自动移除已不存在的应用、空文件夹和失效的文件夹引用。

### 更新

一期已做“重新导入并替换同 ID bundle”：Settings 会记录 `source_path`/`source_sha256`，用 `--replace` 原子替换；增强元数据的 `version`/`update_url` 已保留并显示。

更新检查和用户确认的下载/安装已接入：

```bash
yimi-appimport --check-update iapp:dev.zed.Zed
yimi-appimport --check-updates [--json]
yimi-appimport --update iapp:dev.zed.Zed
yimi-appimport --trust-key ~/keys/yimi-release.pem --key-id yimi-release
yimi-appimport --list-trusted-keys
yimi-appimport --untrust-key yimi-release
```

- 读取 `update_url` 指向的 JSON 清单，使用 SemVer 比较版本；
- `--check-update` 返回 `current_version` / `latest_version` / `download_url` / `sha256` / `notes` / `available` / `signature_verified` / `signature_key`；不下载或执行；
- `--check-updates` 批量检查所有配置了 `update_url` 的 `.iapp`，把结果写入 `~/.cache/yimi/updates/update-status.json`；`--json` 输出整个 `UpdateStatus`，供 Settings 或脚本读取；
- `--update` 要求清单带 `download_url`、`sha256`、`signature` 和受信任的 `key_id`；下载到缓存目录，先验证 Ed25519 清单签名，再校验 SHA-256，最后调用与“重新导入”相同的原子替换逻辑，包 ID 必须与当前应用一致；清单可携带 `next_key_id`/`next_public_key` 完成受签名保护的密钥轮换；
- 未签名清单可以检查但不能更新；Settings 会显示警告并隐藏“下载并更新”；
- 后台 timer 只做检查并写缓存，不下载、不安装；下载/安装仍必须用户确认；Settings 的“下载并更新”会先显示版本、来源和签名状态，再二次确认；
- 下载失败、签名失败、SHA-256 不匹配或包 ID 不匹配时保留旧版本；
- 手动轮换：用同一 `key_id` 重新 `--trust-key` 覆盖公钥；手动删除信任：`--untrust-key`；持久吊销：`--revoke-key`，解除吊销：`--unrevoke-key`。自动轮换策略和增量更新仍在后续；`.iapp` 沙箱已接入；后台批量检查已由 timer + 缓存实现；SHA-256 只保证下载内容与清单一致，Ed25519 签名证明清单由受信任私钥签发；签名清单中的 `next_key_id`/`next_public_key` 只完成“下一把公钥”的引导，不自动撤销旧公钥。

## 10. 应用分发策略

- 用户应用首选：**`.mapp`（Yimi 原生/适配应用）**，其次是 **增强 AppImage → `.iapp`**。
- 通用 AppImage：允许，作为便携来源；导入后变 `.iapp`。
- deb：用于系统组件、驱动、基础库、兼容旧软件；**不作为用户应用首选**。
- Yimi 自己要发布的桌面组件可以走 `.mapp`；系统会话/驱动/库仍走 Debian 包。
- 不自动把 deb 转成 `.mapp`，也不要求用户应用都从 apt 安装。

## 11. 安全与信任

- AppImage 是用户下载的可执行文件；导入前显示路径和 SHA-256。
- 用户导入默认写 `~/Applications`，无需 root；系统级安装才通过特权 helper/polkit 写 `/Applications`。
- 解包阶段在用户临时目录完成；不执行安装脚本，启动入口固定为 `AppRun`/`exec`。
- `.iapp` 默认用 bubblewrap 沙箱启动：宿主根只读、隐藏宿主 HOME、私有 HOME 和 `/tmp`、默认共享网络但隔离进程/IPC/user 命名空间；用户可在 Settings 显式允许直通或关闭单个应用网络；`.mapp` 直接启动，可信度更高。
- `entry`、`desktop`、图标路径必须是 bundle 内相对路径；绝对路径、`..` 和符号链接逃逸会被拒绝。
- 更新下载先验证清单 Ed25519 签名，再校验 SHA-256；SHA-256 只防止下载损坏/被替换，签名才证明清单发布者；
- 签名公钥必须在 `/etc/yimi/trusted-keys/` 或 `~/.config/yimi/trusted-keys/`；没有受信任公钥的清单不能安装更新；
- 更新缓存保留在 `~/.cache/yimi/updates/` 或 `/var/cache/yimi/updates/`，当前不自动清理；
- 发布者生成 Ed25519 密钥并离线保存私钥；将公钥安装到受信任目录，按上面的载荷格式签名，把 base64 写入 `signature`、`key_id` 写入清单：

```bash
openssl genpkey -algorithm ED25519 -out private.pem
openssl pkey -in private.pem -pubout -out public.pem
# payload.txt 必须严格按上面的 UTF-8 字节长度格式生成
openssl pkeyutl -sign -inkey private.pem -rawin -in payload.txt -out signature.bin
base64 -w0 signature.bin   # 写入清单 signature
```

- `key_id` 只允许 ASCII 字母数字、`-`、`_`、`.`，且不能以 `.` 开头或包含 `..`；它只用于选择公钥文件，不参与签名；
- `Info.toml` 不是签名证明；`.iapp` 已默认用 bubblewrap 沙箱启动，且 bundle 不能自行关闭或申请权限（见 §9）；按目录的只读/读写授权已由用户在 Settings 中管理；自动撤销旧公钥、增量更新仍在后续；XDG portal 集成已评估并暂缓；吊销/解除吊销已可用。
- Settings “安全”页可安装/列出/删除信任公钥；用户级直接写 `~/.config/yimi/trusted-keys`，系统级通过 `pkexec yimi-appimport --trust-key ... --system`。删除公钥会立即使其签名的更新不可安装。
- `/Applications` 中的系统 `.mapp` 由系统镜像/安装器管理；系统 `.iapp` 卸载需要 root/polkit。

## 12. 里程碑

### M1：Launchpad 应用包 + Dock 入口 + 布局读写（已完成）

- Launchpad 已打包为 `/Applications/Launchpad.mapp`；
- Dock 已有独立“启动台”入口；
- `~/.local/share/yimi/launchpad/layout.toml` 已读写；
- 分页顺序持久化；
- 不做拖拽/文件夹动画。

### M2：macOS 风格文件夹（已完成）

- 拖到应用上创建文件夹、拖到文件夹加入；
- 文件夹 overlay、重命名、删除；
- 3×3 预览，超过 9 个显示 `+N`；
- 拖出文件夹到页面；
- 文件夹写入 `layout.toml`，不生成 `.mapp`。

### M3：`.mapp` / `.iapp` 应用目录 + AppImage 导入（已完成）

- ✅ 扫描 `/Applications/*.mapp` / `*.iapp`；
- ✅ `Info.toml` 解析、`[names]` 本地化名称；
- ✅ 规范 ID（`desktop:` / `mapp:` / `iapp:`）与 Search 徽标；
- ✅ CLI：AppImage 解包为 `.iapp`（`yimi-appimport`）；
- ✅ Settings 应用页：选择 AppImage、用户/系统目标、替换式导入；
- ✅ 用户/系统级 `.iapp` 卸载、替换式重新导入；
- ✅ Launchpad 加载时清理已卸载应用与空文件夹；
- ✅ `update_url` JSON 清单更新检查（CLI + Settings）；
- ✅ 用户确认后的下载、Ed25519 清单签名验证、SHA-256 校验、同 ID 原子替换（CLI + Settings）；
- ✅ 信任公钥安装/列出/删除（CLI + Settings 安全页），以及持久吊销/解除吊销（CLI + Settings 安全页）；
- ✅ 批量检查、缓存、用户级 systemd timer 后台检查；
- ✅ 签名清单内的 `next_key_id`/`next_public_key` 公钥轮换（旧公钥保留，需手动吊销）；
- ✅ `.iapp` 默认 bubblewrap 沙箱（私有 HOME/`/tmp`、只读根、隐藏宿主 HOME、默认共享网络）；用户级直通、按目录的只读/读写授权和按应用离线需在 Settings 显式开启，bundle 不能自行关闭或申请权限。

### M4：增强 AppImage + 更新（基础已完成）

- ✅ `yimi.toml` 元数据规范（version/update_url/homepage/license）；
- ✅ 导入时保留增强元数据并显示版本/更新源；
- ✅ 重新导入/替换；
- ✅ `update_url` 清单更新检查、SemVer 比较；
- ✅ 用户确认后的下载、Ed25519 清单签名验证、SHA-256 校验和原子替换；
- ✅ 批量/后台检查（`--check-updates` + systemd user timer + 缓存）；
- ✅ 签名清单内的 `next_key_id`/`next_public_key` 公钥轮换；
- ⏳ 增量更新、自动撤销旧公钥策略；`.iapp` 沙箱与目录授权已接入，XDG portal/文件选择器集成已评估并暂缓。

## 13. 待确认

1. **Launchpad 文件名**：采用 Apple 策略固定为 `/Applications/Launchpad.mapp`；中文显示名“启动台”由 `Info.toml [names]` 切换，不移动目录、不创建第二个 bundle。
2. **Applications 根目录**：系统级 `/Applications` + 用户级 `~/Applications`；用户目录优先。Apple 的主路径是 `/Applications`，`~/Applications` 是按用户安装位置；Yimi 采用这两个。
3. **`.iapp` 是否放在 Applications**：当前设计放；用户安装写 `~/Applications`，系统安装通过 helper 写 `/Applications`。
4. 文件夹上限：3×3 预览 9 个，是否限制最多 9 个应用，还是允许更多并显示 `+N`。
5. 通用 AppImage 的托管目录：当前推荐 `~/AppImages/`，是否强制。
6. 增强 AppImage 元数据文件：当前用 `yimi.toml`（`schema = 1`）；M4 基础已接入 `version`/`update_url`/`homepage`/`license`；签名字段冻结为 `signature` + `key_id`（Ed25519）。

## 14. 与 macOS 的对应关系

| macOS | Yimi |
| --- | --- |
| `.app` | `.mapp` |
| `/Applications` | `/Applications`（系统级） |
| `~/Applications` | `~/Applications`（用户级，优先） |
| `/System/Applications` | 当前不单独建；系统应用放 `/Applications` |
| App Store / 外部 App | `.mapp` / 增强 AppImage / `.iapp` |
| Launchpad | `/Applications/Launchpad.mapp`（显示名随语言） |
| Launchpad 文件夹 | `layout.toml`，不生成 `.app` |

**`.mapp` 是应用；`/Applications` 与 `~/Applications` 是系统/用户应用目录；Launchpad 文件夹只是启动台的组织视图。**

## 15. Apple 参考

- Apple File System Overview, *Where to Put Application Files*：应用放在 `/Applications` 或 `~/Applications`；`/Applications` 对所有用户可用，`~/Applications` 只对当前用户可用。
- Finder/Launchpad 显示本地化应用名，磁盘 bundle 路径保持规范名。
- 来源：<https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPFileSystem/Articles/WhereToPutFiles.html>
