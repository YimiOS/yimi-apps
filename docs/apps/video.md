# Yimi Video 开发计划

> 状态：计划，未开工
> 优先级：P2 / Wave 3
> 推荐技术：**原生 GTK4 + GStreamer（`playbin3` + `gtk4paintablesink`）**
> 目录：`apps/native/yimi-video/`
> app_id：`yimi-video`
> 依赖：`yimi-appkit`、`yimi-platform`、`gstreamer`、`gstreamer-video`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4 + GStreamer** 做视频播放器：`playbin3` 负责解复用/解码，`gtk4paintablesink` 把视频帧变成 `GdkPaintable` 交给 GTK4 绘制；应用自己画播放控制条、播放列表、字幕/音轨菜单。

**不用 libmpv**（默认构建是 GPL，见总计划 §1.3）；**不用 HTML5 video**（编解码/字幕/硬解不可控）。

## 2. 目标与非目标

### 目标

- 打开本地视频文件/URL；拖放；最近播放。
- 播放/暂停、精确 seek、音量/静音、倍速、全屏。
- 字幕：内嵌/外挂 SRT/ASS；字幕延迟/字号（P1）。
- 音轨/视频轨切换。
- 播放列表：添加文件/文件夹、上一首/下一首、随机/循环。
- 记忆播放位置；截图当前帧（P2）。
- 硬件解码（VA-API）可用时启用；VM 无硬解时软件解码。
- 安装为 `/usr/local/bin/yimi-video`；MIME 关联常见视频格式。

### 非目标（本阶段不做）

- DRM/流媒体（Netflix 等）、直播、投屏。
- 视频编辑、转码、剪辑。
- 字幕编辑/时间轴调整。
- 蓝光菜单、HDR 色调映射（P2）。
- 与 KDE Haruna/Phonon 集成。

## 3. 现状与复用

- 系统未装 mpv/VLC；当前用 Firefox 或 KDE 播放器过渡。
- `apps/desktop` 没有视频原型。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG/最近文件/通知）。
- GStreamer 运行时 1.26.2 已装；`gstreamer1.0-gtk4`（`gtk4paintablesink`）候选 0.13.5，需安装。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ VideoWindow（AdwApplicationWindow）
      ├─ VideoArea（GtkPicture + gtk4paintablesink 的 GdkPaintable）
      ├─ ControlsOverlay（自动隐藏：播放/进度/音量/字幕/音轨/全屏）
      ├─ PlaylistSidebar（AdwNavigationSplitView，可折叠）
      └─ OSD（ seek/音量/倍速提示）

player.rs（无 GTK 依赖尽量少）
  ├─ build_pipeline()    playbin3 + subtitleoverlay + gtk4paintablesink
  ├─ state.rs            Null/Ready/Paused/Playing + EOS/错误
  ├─ seek.rs             position/duration/seek flags
  ├─ tracks.rs           音轨/视频轨/字幕轨
  └─ playlist.rs         队列/随机/循环
```

### 4.2 管线

```
playbin3
  ├─ video-sink = subtitleoverlay
  │                 └─ video-sink = gtk4paintablesink
  └─ audio-sink = autoaudiosink（PipeWire）
```

- `gtk4paintablesink` 的 `paintable` 属性给 `GtkPicture`；不要用 `GtkDrawingArea` 手动画视频帧。
- `subtitleoverlay` 把字幕烧进视频帧，再交给 sink；避免 GTK4 sink 不支持 `GstVideoOverlay` 的问题。
- 用 `gst::ElementFactory::make("gtk4paintablesink")` 运行时加载，不编译链接 `gst-plugin-gtk4`（它依赖 gtk4 0.9，会和应用的 0.11 冲突）。
- `playbin3` 的 bus 处理：`Error`、`Warning`、`EOS`、`StateChanged`、`StreamCollection`、`Buffering`。
- 硬件解码：让 `playbin3` 自动选择；可设置 `GST_PLUGIN_FEATURE_RANK` 或 `playbin3` 的 `video-filter`；VA-API 不可用时自动软解。
- 音量：`playbin3` 的 `volume`/`mute`；与系统音量区分。

### 4.3 控制

- 播放/暂停：`gst::State::Playing/Paused`。
- Seek：`SeekFlags::FLUSH | ACCURATE`；拖动时先 `Paused` 预览（P1），松开再 seek。
- 倍速：`seek(rate)`；音频变速用 `scaletempo`（playbin 自动）。
- 全屏：`GtkWindow::fullscreen()`；控制条自动隐藏；Esc 退出。
- 键盘：空格播放/暂停、←/→ 5s、Shift+←/→ 1s、↑/↓ 音量、F 全屏、M 静音、S 字幕、Ctrl+O 打开。
- 控制条：`GtkOverlay` 底部；鼠标移动显示，2.5s 后淡出；不要阻挡视频点击。

### 4.4 字幕/音轨

- 字幕：`playbin3` 的 `subtitle-uri`；外挂 SRT/ASS；`subtitleoverlay` 渲染。
- 字幕延迟：`subtitleoverlay` 的 `subtitle-ts-offset`（P1）。
- 字幕字号/字体：`subtitleoverlay` 的 `font-desc`（P1）。
- 音轨/视频轨：`playbin3` 的 `current-audio`/`current-video`；`StreamCollection` 更新菜单。
- 字幕编码：UTF-8/GBK 自动检测（P2）。

### 4.5 播放列表与状态

- 播放列表：内存 + M3U 导入/导出（P1）；添加文件/文件夹；拖放排序。
- 最近播放：`~/.local/state/yimi/video/recent.json`，最多 20 条。
- 记忆位置：`~/.local/state/yimi/video/positions.json`，key = canonical path + size + mtime；恢复时提示/自动。
- 配置：`~/.config/yimi/video/config.toml`：默认音量、字幕字号、硬解开关、截图目录、是否自动播放。

### 4.6 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI/视频显示 | MIT |
| `libadwaita` | 窗口/侧栏 | MIT |
| `gstreamer` 0.23/0.24 | 管线 | MIT |
| `gstreamer-video` | 视频信息/截图 | MIT |
| `yimi-appkit` | 骨架/主题 | MIT |
| `yimi-platform` | XDG/最近文件 | MIT |

系统包：

- `libgstreamer1.0-dev`、`libgstreamer-plugins-base1.0-dev`
- `gstreamer1.0-gtk4`（`gtk4paintablesink`）
- `gstreamer1.0-plugins-good/bad/ugly`、`gstreamer1.0-libav`（编解码）
- 硬件解码：`gstreamer1.0-vaapi`（若真机支持）

## 5. 功能范围

### MVP

- 打开本地文件/拖放；播放/暂停/停止。
- 进度条/seek、音量/静音、全屏。
- 播放列表（添加文件、上一首/下一首）。
- 字幕自动加载（同名字幕）。
- 记忆位置；最近播放。
- MIME 关联、`.desktop`。

### P1

- 音轨/视频轨/字幕轨切换。
- 字幕延迟/字号、外挂字幕选择。
- 倍速、逐帧（P2）。
- 播放列表 M3U、随机/循环。
- 截图当前帧。

### P2

- 硬件解码开关/诊断、HDR、色彩管理、画中画、投屏、章节、AB 循环。

## 6. 里程碑

### M0：管线打通（3–5 天）

- [ ] 建 `apps/native/yimi-video`；安装 `gstreamer1.0-gtk4`。
- [ ] `playbin3` + `subtitleoverlay` + `gtk4paintablesink` 播放测试视频。
- [ ] 窗口显示视频，Esc 退出。
- **验收**：mp4/mkv/webm 能播放；无黑屏/崩溃；音频正常。

### M1：控制/全屏（1 周）

- [ ] 播放/暂停、seek、音量、全屏、键盘。
- [ ] 控制条自动隐藏；OSD。
- [ ] 错误提示（不支持格式/文件不存在）。
- **验收**：连续播放/seek 20 次不崩；全屏切换正常；音量与系统一致。

### M2：播放列表/字幕/音轨（1–1.5 周）

- [ ] 播放列表/最近播放/记忆位置。
- [ ] 字幕自动加载/选择/延迟。
- [ ] 音轨/视频轨切换。
- **验收**：多音轨 MKV 切换；外挂 SRT 正确；播放列表连续播放。

### M3：打磨与打包（3–5 天）

- [ ] 性能：1080p 软解 CPU、RSS、seek 延迟。
- [ ] MIME/`.desktop`、`--version`、默认视频播放器。
- [ ] 已知限制（DRM/HDR/VM 无硬解）。
- **验收**：用户用 Yimi Video 替代 Haruna/VLC 一周。

## 7. 测试计划

- 单元：播放列表/随机/循环；位置记忆 key；时间格式化；字幕路径匹配。
- 集成：`videotestsrc` + `fakesink` 测状态机；真实文件播放（mp4/mkv/webm）；seek/EOS。
- GUI：全屏、控制条、拖放、字幕、音轨。
- 性能：1080p/4K 软解 CPU、RSS、seek 延迟；硬解（真机）。
- 兼容：H.264/H.265/VP9/AV1（视插件）、AAC/Opus/FLAC。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| `gtk4paintablesink` 未装/版本不匹配 | 运行时检测；错误提示；安装 `gstreamer1.0-gtk4` |
| 字幕 overlay 与 GTK4 sink 不兼容 | 用 `subtitleoverlay` 包住 sink；先 spike 验证 |
| 硬解不可用/花屏 | 默认自动；提供关闭硬解开关；VM 只测软解 |
| 编解码专利/插件许可 | 用 Debian 的 GStreamer 插件；不捆绑 ffmpeg 二进制 |
| DRM/流媒体 | 明确不支持；用浏览器 |
| 播放列表/状态复杂 | MVP 只做文件队列；M3U/随机 P1 |
| VM 性能不代表真机 | 记录软解数据；真机复测硬解 |

**备选**：如果 `gtk4paintablesink` 在目标环境不可用，退回 `gtksink`（GStreamer GTK3）或 `glimagesink` + `GtkGLArea`；不要改用 libmpv（GPL）。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；安装 GStreamer dev + `gstreamer1.0-gtk4`。
2. 建 `apps/native/yimi-video`；spike `playbin3` + `gtk4paintablesink`。
3. 视频窗口 + `GtkPicture` + paintable。
4. 播放/暂停/seek/音量/全屏。
5. 播放列表/最近/位置记忆。
6. 字幕/音轨。
7. 性能/MIME/`.desktop`/文档。

## 10. 参考

- GStreamer `playbin3`：<https://gstreamer.freedesktop.org/documentation/playback/playbin3.html>
- `gtk4paintablesink`：<https://gitlab.freedesktop.org/gstreamer/gst-plugins-rs/-/tree/main/video/gtk4>
- `subtitleoverlay`：<https://gstreamer.freedesktop.org/documentation/subparse/subtitleoverlay.html>
- GTK4 `GtkPicture`：<https://docs.gtk.org/gtk4/class.Picture.html>
- Haruna（仅 UX）：<https://apps.kde.org/haruna/>
