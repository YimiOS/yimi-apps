# Yimi Screen Recorder 开发计划

> 状态：计划，未开工
> 优先级：P2 / Wave 3
> 推荐技术：**原生 GTK4 + `yimi-capture` 录制后端（wf-recorder / gpu-screen-recorder / portal）**
> 目录：`apps/native/yimi-recorder/`
> app_id：`yimi-recorder`
> 依赖：`yimi-appkit`、`yimi-platform`、`yimi-capture`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4** 做录屏前端，录制交给成熟的命令行/Portal 后端：优先 `wf-recorder`（Wayland wlr-screencopy），不可用则 `gpu-screen-recorder` 或 `xdg-desktop-portal` ScreenCast + PipeWire。应用负责：模式选择、倒计时、开始/停止、音频、保存、最近录像。

**不自己实现编码/复用**；不在 MVP 做视频编辑/直播。

## 2. 目标与非目标

### 目标

- 录制：全屏/焦点窗口/区域（区域依赖 slurp 或自绘 overlay）。
- 音频：麦克风/系统音频/两者；静音。
- 参数：分辨率/帧率/码率/编码（h264/VP9/AV1，取决于后端）；输出 mp4/mkv/webm。
- 倒计时 0/3/5 秒；录制计时；暂停/继续（后端支持时）。
- 停止方式：应用按钮、`yimi-recorder --stop`、niri 快捷键。
- 保存到 `~/Videos/Screen Recordings`；最近录像；打开所在目录。
- 录制指示器（Panel 托盘/小窗）。
- 安装为 `/usr/local/bin/yimi-recorder`；`.desktop`。

### 非目标（本阶段不做）

- 直播/推流、摄像头画中画、视频编辑、剪辑/转码。
- 云上传/分享链接。
- 多轨音频混音/后期。
- 与 OBS/KDEnlive 集成。

## 3. 现状与复用

- 系统未装 wf-recorder/gpu-screen-recorder；niri 26.04 有 `casts`（列出 screencast）和 screencopy。
- `yimi-capture` 已规划截图捕获；录屏复用它的一部分（输出/区域/后端选择），但录制是长进程，需要单独的生命周期管理。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG/通知/单实例）。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ RecorderWindow（AdwApplicationWindow）
      ├─ 模式/音频/参数
      ├─ 开始/停止/倒计时
      ├─ 录制计时/指示
      └─ 最近录像

recorder.rs
  ├─ RecorderBackend trait
  │   ├─ WfRecorder
  │   ├─ GpuScreenRecorder
  │   └─ PortalRecorder（P1）
  ├─ detect.rs        可用后端/编码器/音频
  ├─ region.rs        区域选择（slurp/自绘）
  └─ session.rs       输出路径/进程管理/停止

history.rs / settings.rs
```

### 4.2 后端选择

| 后端 | 适用 | 备注 |
| --- | --- | --- |
| `wf-recorder` | wlroots/niri（wlr-screencopy） | MVP 首选；`-f` 输出、`-g` 区域、`--audio` |
| `gpu-screen-recorder` | 支持 PipeWire/DRM | 性能好；参数不同；备选 |
| portal ScreenCast | 沙箱/通用 | `org.freedesktop.portal.ScreenCast` + PipeWire；P1 |

- 启动时探测 `which wf-recorder`/`gpu-screen-recorder`；都不可用则显示“未安装录制后端”+ 安装提示。
- 录制进程由应用管理：`Command::spawn`，保存 PID；停止发 SIGINT（wf-recorder 正常收尾），超时 SIGTERM；`wait()` 回收。
- 不要让录制进程成为应用子进程后随应用退出而被杀；应用退出前必须停止/确认。
- 单实例：第二次启动显示已有窗口；`--stop` 停止当前录制。

### 4.3 录制参数

- 输出：`~/Videos/Screen Recordings/Yimi Record <timestamp>.mp4`；可配置。
- 帧率：30/60；码率：自动/5/10/20 Mbps；编码：h264/VP9/AV1（后端支持）。
- 音频：无/麦克风/系统/两者；设备选择；`wpctl`/PipeWire。
- 区域：`wf-recorder -g "$(slurp)"`；slurp 不可用时用焦点输出。
- 窗口：niri `focused-window` 几何；或全屏。
- 暂停：wf-recorder 支持 SIGUSR1/SIGUSR2？先不做；P2。

### 4.4 UI/交互

- 小窗（约 420×320）：模式、音频、参数、开始。
- 倒计时：3/5 秒，大数字 overlay；可取消。
- 录制中：窗口缩小为指示条/托盘图标；显示时长、停止按钮；`Esc` 不停止（防误触），需点击/快捷键。
- 停止后：通知“已保存”，按钮“打开/在 Files 中显示/复制路径”。
- 快捷键：`Ctrl+R` 开始/停止；niri 全局键绑定 `yimi-recorder --toggle`（P1）。
- 录制指示：Panel 托盘/StatusNotifier（P1）；MVP 窗口指示。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口 | MIT |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG/通知 | MIT |
| `wf-recorder`（运行时） | 录制 | GPL-3.0（**独立进程**，不链接） |
| `gpu-screen-recorder`（可选） | 录制 | GPL-3.0（独立进程） |
| `slurp`（可选） | 区域选择 | MIT |

> `wf-recorder`/`gpu-screen-recorder` 是 GPL 独立进程，通过命令行调用，不链接进 MIT 应用；分发时仍需确认镜像许可边界。

## 5. 功能范围

### MVP

- 全屏/焦点输出录制；开始/停止；倒计时。
- 无音频/麦克风；mp4；保存/最近/打开。
- 后端探测/错误提示。
- `.desktop`。

### P1

- 区域选择；系统音频；窗口录制；帧率/码率/编码选择。
- 托盘指示；全局快捷键；`--stop`/`--toggle`。
- 暂停（后端支持）；最近录像管理。

### P2

- Portal ScreenCast；多显示器选择；摄像头画中画；直播/推流；剪辑入口。

## 6. 里程碑

### M0：后端打通（3–5 天）

- [ ] 安装 `wf-recorder`；验证在 niri 上全屏录制 10s。
- [ ] `recorder.rs` 启动/停止/等待；输出文件可播放。
- **验收**：录制 10s mp4，音视频同步（无音频时纯视频）；停止不僵死。

### M1：UI/倒计时/最近（3–5 天）

- [ ] 窗口/参数/开始/停止；倒计时。
- [ ] 保存路径/最近/打开。
- **验收**：鼠标完成一次录制；文件在 Files 中可见。

### M2：区域/音频/指示（1 周）

- [ ] slurp 区域；麦克风/系统音频。
- [ ] 托盘指示/快捷键；`--stop`。
- **验收**：区域录制尺寸正确；音频可选；第二实例 stop 生效。

### M3：打磨/打包（3–5 天）

- [ ] 性能：1080p30 录制 CPU/磁盘；VM 测试。
- [ ] `.desktop`/`--version`/文档。
- **验收**：用户用 Yimi Recorder 替代 wf-recorder 命令行一周。

## 7. 测试计划

- 单元：参数构造；输出路径/命名；后端探测；最近列表。
- 集成：wf-recorder 10s 录制；SIGINT 停止；区域参数；音频设备缺失。
- GUI：倒计时/开始/停止/最近；第二实例 stop。
- 性能：1080p30/60 CPU、磁盘写入、文件可播放。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| wf-recorder 在 niri 不可用 | 先 spike；改用 gpu-screen-recorder/portal |
| 区域选择依赖 slurp | 检测；不可用则全屏/窗口；P1 自绘 |
| 系统音频路由复杂 | MVP 只麦克风；P1 PipeWire monitor |
| 录制进程僵死 | SIGINT→等待→SIGTERM；`wait()` 回收；退出确认 |
| GPL 后端分发 | 独立进程调用；文档记录许可边界 |
| VM 编码性能差 | 用 ultrafast/低分辨率测试；真机复测 |
| 文件损坏（异常退出） | 停止时等待封装完成；mkv 更耐崩溃（P1） |

**备选**：如果命令行后端都不可用，走 `xdg-desktop-portal` ScreenCast + GStreamer 自建管线（P1）；不要链接 GPL 编码器。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；安装 wf-recorder 测试。
2. 建 `apps/native/yimi-recorder`。
3. `recorder.rs` 启动/停止/等待 + 10s 录制验收。
4. UI/倒计时/最近。
5. 区域/音频/托盘/快捷键。
6. `.desktop`/性能/文档。

## 10. 参考

- wf-recorder：<https://github.com/ammen99/wf-recorder>
- gpu-screen-recorder：<https://git.dec05eba.com/gpu-screen-recorder>
- xdg-desktop-portal ScreenCast：<https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.ScreenCast.html>
- niri `casts`：`niri msg casts`
- slurp：<https://github.com/emersion/slurp>
