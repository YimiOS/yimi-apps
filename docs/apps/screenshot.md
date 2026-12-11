# Yimi Screenshot 开发计划

> 状态：M0 已落地（屏幕截图闭环；区域/窗口模式与编辑器工具待验收）
> 优先级：P0 / Wave 1
> 推荐技术：**原生 GTK4 + layer-shell + `yimi-capture`**
> 目录：`apps/native/yimi-screenshot/`（源码 crate 可保留 yimi- 前缀）
> app_id：`screenshot`（安装标识不带 yimi 前缀）
> 依赖：`yimi-appkit`、`yimi-capture`（M0 未使用 layer-shell）
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 当前修订（2026-12-08）

- 修复点击截图失败：`yimi-capture` 优先识别当前 Yimi Compositor 的 Unix IPC，调用已有 `screenshot` 接口；保留 niri、grim 回退。
- 屏幕截图可预览、保存 PNG、复制图片；区域截图使用 slurp 选择，在单显示器下按显示器原点与像素比例裁剪 PNG，Esc 取消后恢复窗口。
- 当前 Yimi 后端尚无独立窗口捕获能力，窗口按钮禁用并显示原因，不使用整屏冒充窗口截图。
- 合成器截图 IPC 新增可选 `show_pointer` 参数；旧调用未传参时继续包含指针。应用默认不包含指针，需更新合成器并重新登录才能让该选项完整生效。
- 捕获任务断开或失败后恢复窗口与按钮；重新截图/关闭时清理临时 PNG；保存文件名加入微秒，避免同秒保存相互覆盖。
- 图标改为 TDesign 蓝底四角选区框与箭头，完全去除相机元素。安装脚本优先读取 `data/icons/screenshot.png`。
- 验证：capture 15 项测试通过，含 IPC 成功/失败、不覆盖目标和区域缩放裁剪；原生 workspace 测试、clippy 与 release 构建通过；合成器 50 项测试通过（1 项 GLES 默认忽略）。独立原生 Wayland 会话中实际验证屏幕捕获、PNG 保存、另一应用读回图片剪贴板、真实鼠标拖选区域、取消和后端失败后 UI 恢复。
- 安装入口：`sudo bash /tmp/yimi-install-screenshot.sh`，仅替换截图应用二进制、新图标和合成器，保留备份、失败回滚；不主动重启桌面。系统安装需用户终端提权。实际 DRM 会话待安装后验收。

## 1. 结论

截图应用分两层：

1. **捕获层**：优先复用 niri 26.04 自带的截图 UI/动作（区域、窗口、屏幕），通过 `yimi-capture` 适配；未来 Smithay 用 `ext-image-copy-capture` 实现同一接口。
2. **编辑层**：GTK4 窗口，裁剪、箭头、矩形、文字、高亮、模糊/马赛克、撤销/重做、另存/复制。

MVP 不做自绘区域选择 overlay——niri 的 UI 已经可用，重复实现会浪费时间；等捕获后端换到 Smithay 或 niri UI 不够用时再做。

## 2. 目标与非目标

### 目标

- 三种模式：区域、窗口、屏幕；延迟 0/3/5/10 秒；包含/排除指针。
- 捕获后进入编辑器；保存到 XDG 图片目录的 `Screenshots`（本机中文目录为 `~/图片/Screenshots`）；复制到剪贴板。
- 编辑器：裁剪、箭头、矩形、椭圆、画笔、文字、高亮、模糊/马赛克、撤销/重做、缩放、另存为 PNG/JPEG/WebP。
- 历史记录（最近 N 张）；从历史重新编辑/复制/删除。
- 多显示器/HiDPI 坐标正确（P1）。
- 安装为 `/usr/local/bin/yimi-screenshot`，绑定 `Mod+Shift+S`（Win+Shift+S）；带 `.desktop`。

### 非目标（本阶段不做）

- 录屏（单独 Screen Recorder）。
- OCR、贴图钉在桌面、上传图床、云同步。
- 滚动截图。
- 自绘区域选择 overlay（MVP 不做；P1 评估）。
- 注释的矢量持久化（导出即扁平化）。

## 3. 现状与复用

- 当前系统没有 grim/slurp，但有 niri 26.04：
  - `niri msg action screenshot` 打开截图 UI（区域/窗口/屏幕）。
  - `niri msg action screenshot-screen --path <abs>` 直接截当前屏幕。
  - `niri msg action screenshot-window --path <abs>` 直接截焦点窗口。
  - `niri msg action screenshot --path <abs>` 打开 UI 并保存到指定路径。
  - `screenshot-path` 配置默认 `~/Pictures/Screenshots/Screenshot from %Y-%m-%d %H-%M-%S.png`。
- `niri msg pick-color` 可用于取色应用，不属本应用。
- 复用 `yimi-appkit`（窗口/主题/配置/通知）和 `yimi-capture`（无 GTK 的捕获适配）。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ ScreenshotApp（appkit）
      ├─ CaptureBar（小窗口：区域/窗口/屏幕、延迟、指针、设置）
      ├─ CaptureService（yimi-capture）
      │   ├─ NiriCapture：niri msg action screenshot*/--path
      │   ├─ GrimCapture：grim/slurp 兜底（若安装）
      │   └─ 未来：SmithayCapture（ext-image-copy-capture）
      └─ EditorWindow（GTK4）
          ├─ ImageCanvas（GtkDrawingArea + Cairo）
          ├─ Toolbar（工具/颜色/线宽/撤销/重做）
          └─ Save/Copy/Close
```

### 4.2 捕获流程

```
用户按 Win+Shift+S / 运行 screenshot
  → CaptureBar（或直接区域 UI）
  → 选择模式/延迟/指针
  → yimi-capture 调用 niri：
       区域: niri msg action screenshot --path /tmp/yimi-shot-<ts>.png
       屏幕: niri msg action screenshot-screen --path ...
       窗口: niri msg action screenshot-window --path ...
  → 等待文件出现（inotify 或轮询，超时 30s）
  → 打开 EditorWindow 加载 PNG
  → 保存/复制/关闭
```

- `--path` 必须是绝对路径；用 `$XDG_RUNTIME_DIR` 或 `/tmp` 临时文件，编辑后另存到 Pictures。
- niri 的区域 UI 会同时写剪贴板；我们的编辑器复制会覆盖为编辑后的图。
- 如果 niri 不可用（未来 Smithay），`yimi-capture` 返回 `Unsupported`，应用显示明确错误，不崩溃。

### 4.3 编辑器

- `GtkDrawingArea` + Cairo：
  - 底图：`gdk::Texture`/`cairo::ImageSurface`。
  - 工具：选择/裁剪、箭头、矩形、椭圆、画笔、文字、高亮、模糊/马赛克。
  - 撤销/重做：命令栈（操作列表 + 重放），限制 50 步。
  - 缩放/平移：Ctrl+滚轮缩放，空格拖拽；适应窗口。
  - 裁剪：拖拽选框，Enter 应用，Esc 取消。
  - 文字：点击输入，Pango 渲染；可改字号/颜色。
  - 模糊/马赛克：对选区做 Gaussian blur 或像素化；注意性能，限制选区大小。
- 保存：PNG 默认；JPEG/WebP 可选质量。
- 复制：`GdkClipboard::set_texture`/`set_content` PNG；Wayland 下由 GTK 处理。
- 关闭未保存提示：保存/丢弃/取消。

### 4.4 历史与设置

- 历史：`~/.local/state/yimi/screenshot/history.json`（路径、时间、尺寸），最多 50 条；文件仍在 Pictures，删除历史不删文件。
- 设置：`~/.config/yimi/screenshot/config.toml`：保存目录、文件名模板、默认模式、延迟、是否含指针、图片格式/质量、快捷键。
- 文件名模板默认 `Screenshot from %Y-%m-%d %H-%M-%S.png`，与 niri 保持一致。

### 4.5 延迟与多显示器

- 延迟：应用内倒计时（`AdwToast`/小 overlay），结束后再调用捕获；不要在 niri 侧延迟。
- 屏幕模式：niri 的 `screenshot-screen` 截**焦点输出**；多显示器选择 P1（用 `niri msg outputs` + 焦点输出）。
- HiDPI：niri 返回物理像素；编辑器按逻辑像素显示，保存原图；坐标换算要测试 1x/2x。
- 指针：`--show-pointer true/false`。

### 4.6 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI/画布 | MIT |
| `libadwaita` | 窗口/工具栏 | MIT |
| `gtk4-layer-shell` | 未来自绘 overlay | MIT |
| `yimi-appkit` | 骨架/主题/配置 | MIT |
| `yimi-capture` | niri/grim 捕获适配 | MIT |
| `cairo`/`png` | 图像处理/保存 | MIT/LGPL |

系统包：`libadwaita-1-dev`；`grim`/`slurp` 可选兜底。

## 5. 功能范围

### MVP

- 屏幕/窗口/区域三种捕获（区域走 niri UI）。
- 延迟 0/3/5 秒；含/不含指针。
- 编辑器：裁剪、箭头、矩形、文字、撤销/重做。
- 保存到 XDG Pictures/Screenshots；复制到剪贴板。
- 设置、历史、`.desktop`、`Mod+Shift+S` 绑定说明。

### P1

- 椭圆/画笔/高亮/模糊/马赛克。
- 多显示器选择、HiDPI 校准。
- 历史面板（重新编辑/复制/删除）。
- 自绘区域 overlay 评估（layer-shell + 键盘独占）。
- 从 Files/其他应用接收“截取窗口”。

### P2

- 贴图/钉图、OCR、上传、滚动截图、录屏入口。
- 与 niri `screenshot-path` 配置同步。

## 6. 里程碑

### M0：捕获闭环（3–5 天，屏幕模式已验证）

- [x] workspace、窗口、app_id `screenshot`、日志。
- [x] 复用 `yimi-capture` 的 niri adapter：屏幕/窗口/区域 + `--path`。
- [x] 捕获后隐藏截图窗口并在内置预览页显示图片。
- [x] 保存到 XDG 图片目录的 `Screenshots`（本机中文目录为 `~/图片/Screenshots`）、复制 PNG 到剪贴板、重新截图/关闭。
- [x] 安装为 `/Applications/Screenshot.mapp`，`Mod+Shift+S` 绑定。
- [ ] 区域/窗口模式人工验收；剪贴板粘贴到 Firefox/聊天工具验收。
- **验收**：三种模式都能得到正确 PNG；保存路径正确；剪贴板可粘贴到 Firefox/聊天工具。

### M1：编辑器基础（1–1.5 周）

- [ ] 裁剪、箭头、矩形、文字。
- [ ] 撤销/重做；缩放/适应窗口。
- [ ] 未保存提示；PNG/JPEG 保存。
- **验收**：做一张带箭头/文字/裁剪的截图，保存后可正常查看。

### M2：体验补齐（3–5 天）

- [ ] 延迟、指针开关、历史、设置。
- [ ] 椭圆/画笔/高亮/模糊/马赛克。
- [ ] 多显示器/HiDPI 测试。
- **验收**：双屏（若可用）/2x 缩放下坐标正确；历史可重新编辑。

### M3：打磨与打包（2–3 天）

- [ ] 性能：冷启动 <250ms、捕获到编辑器 <1s（不含用户选择）、RSS <80MB。
- [ ] `.desktop`、图标、`Mod+Shift+S` 绑定说明。
- [ ] 已知问题与文档。
- **验收**：用户用 Yimi Screenshot 替代 Spectacle 一周。

## 7. 测试计划

- 单元：文件名模板、历史 JSON、坐标换算、撤销栈、设置解析。
- 集成：`yimi-capture` 调 niri 的三种动作（真实会话）；临时目录保存；超时/文件未出现。
- 图像：1x/2x 截图尺寸；裁剪边界；文字渲染；模糊性能。
- GUI：三模式、延迟、复制到 Firefox、保存后打开。
- 性能：捕获延迟、编辑器打开时间、大图（4K）内存。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| niri 截图 UI 的保存路径/行为变化 | `yimi-capture` 封装；集成测试；版本检查 |
| 区域 UI 无法自动进入编辑器 | 用 `--path` + 文件监听；超时提示；P1 自绘 overlay |
| 多显示器坐标/HiDPI | 先做焦点输出；记录缩放；P1 校准 |
| 剪贴板格式 | GTK `GdkClipboard` PNG；Wayland 下测试 Firefox/聊天工具 |
| 大图编辑卡顿 | Cairo 分层缓存；模糊/马赛克限制选区；必要时降采样预览 |
| 依赖 niri 专有动作 | 只在 `yimi-capture` adapter；Smithay 后换实现 |
| 与 Spectacle 快捷键冲突 | 绑定 `Mod+Shift+S`（Win+Shift+S）；不占用 `Meta+Shift+S` 等现有键 |

**备选**：如果 niri 截图 UI 无法满足（例如无法指定输出/区域），P1 用 `gtk4-layer-shell` 自绘选择 overlay + `ext-image-copy-capture`/`grim`；接口不变。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认 niri 版本与截图动作。
2. 建 `apps/native/yimi-screenshot` 和 `crates/capture`。
3. 写 `yimi-capture`：`CaptureRequest`/`CaptureResult`，niri 三种动作 + `--path` + 超时。
4. 空窗口 + 捕获按钮；捕获后显示图片。
5. 编辑器画布 + 裁剪/箭头/矩形/文字 + 撤销。
6. 保存/复制；设置/历史。
7. 延迟/指针/多显示器。
8. 性能、`.desktop`、`Mod+Shift+S` 绑定、文档。

## 10. 参考

- niri IPC：`niri msg action screenshot --help`、`screenshot-screen --help`、`screenshot-window --help`
- niri 配置：`screenshot-path`（`~/.config/niri/config.kdl`）
- GTK4 `GtkDrawingArea`/Cairo：<https://docs.gtk.org/gtk4/>
- `gtk4-layer-shell`：<https://github.com/wmww/gtk4-layer-shell>
- Spectacle 功能参考（仅 UX）：<https://apps.kde.org/spectacle/>
