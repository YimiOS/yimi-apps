# Yimi Camera 开发计划

> 状态：计划，未开工
> 优先级：P3 / Wave 4
> 推荐技术：**原生 GTK4 + GStreamer（PipeWire / v4l2）**
> 目录：`apps/native/yimi-camera/`
> app_id：`yimi-camera`
> 依赖：`yimi-appkit`、`yimi-platform`、`gstreamer`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4 + GStreamer** 做摄像头应用：预览、拍照、录像、设备/分辨率选择、镜像、定时。优先 PipeWire camera（`pipewiresrc`）；没有则 v4l2（`v4l2src`）。**MVP 只做拍照**，录像放 P1。

它是 Wave 4 的长尾应用，VM 无摄像头时只能做设备缺失/错误路径测试。

## 2. 目标与非目标

### 目标

- 预览摄像头画面；设备选择；分辨率/帧率。
- 拍照（PNG/JPEG）；定时 3/5/10s；镜像/翻转。
- 录像（P1）：mp4/mkv；麦克风。
- 保存到 `~/Pictures/Camera` / `~/Videos/Camera`；最近。
- 设备缺失/权限拒绝/占用时明确提示。
- 安装为 `/usr/local/bin/yimi-camera`；`.desktop`。

### 非目标（本阶段不做）

- 视频会议/虚拟摄像头（用浏览器/会议软件）。
- 美颜/滤镜/背景替换。
- 多摄像头同时预览/合成。
- 专业曝光/白平衡/RAW。
- 与 Cheese/Kamoso 集成。

## 3. 现状与复用

- 系统没有 Yimi 摄像头应用；Cheese 可过渡（若安装）。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG/最近）。
- GStreamer 运行时已装；`pipewiresrc`/`v4l2src` 取决于插件与设备。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ CameraWindow（AdwApplicationWindow）
      ├─ 预览（GtkPicture + gtk4paintablesink）
      ├─ 控制（拍照/录像/定时/镜像/设备/分辨率）
      └─ 最近照片/视频

camera.rs
  ├─ enumerate()          GstDeviceMonitor / PipeWire 节点
  ├─ preview(device)      pipewiresrc ! videoconvert ! gtk4paintablesink
  ├─ photo()              appsink → PNG/JPEG
  └─ record()             splitmuxsink/filesink（P1）
```

### 4.2 设备与管线

- 设备枚举：`gst::DeviceMonitor` 过滤 `Source/Video`；PipeWire camera 可能以 `pipewiresrc` 出现；v4l2 以 `v4l2src`。
- 预览：
  ```
  pipewiresrc path=<id> ! videoconvert ! gtk4paintablesink
  ```
  或 `v4l2src device=/dev/video0 ! ...`。
- 拍照：`appsink` 拉一帧 → `gst_video` 转 RGB → `image`/`png` 保存；或用 `gdk::Texture` 从 paintable 取当前帧（P1）。
- 录像：`tee` → 预览 + `x264enc ! mp4mux ! filesink`（P1）；或 `splitmuxsink` 分片。
- 分辨率/帧率：caps 过滤；设备支持列表。
- 镜像：`videoflip method=horizontal-flip`（预览 + 拍照一致）。
- 定时：应用内倒计时，结束后拍照。

### 4.3 UI

- 预览区 16:9/4:3；黑边；错误占位。
- 底部：拍照大按钮、录像（P1）、定时、镜像、设备下拉、分辨率。
- 拍照后闪现缩略图/通知；最近照片条。
- 键盘：空格拍照、`R` 录像、`M` 镜像、`Esc` 退出。
- 窗口尺寸/比例；全屏预览（P1）。

### 4.4 权限/Portal

- 直接访问 `/dev/video*` 需要用户有权限（通常 `video` 组）。
- 沙箱/Flatpak 场景用 `org.freedesktop.portal.Camera`（P1）；MVP 直接设备，失败提示权限。
- 不申请额外系统权限；不后台常开摄像头。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口 | MIT |
| `gstreamer` | 预览/拍照/录像 | MIT |
| `gstreamer-video` | 帧转换 | MIT |
| `image` | 保存 PNG/JPEG | MIT/Apache |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG | MIT |

系统包：GStreamer dev、`gstreamer1.0-gtk4`、`gstreamer1.0-plugins-good/bad`、PipeWire 插件。

## 5. 功能范围

### MVP

- 设备枚举/选择；预览。
- 拍照（PNG/JPEG）；定时；镜像。
- 保存/最近；错误提示。
- `.desktop`。

### P1

- 录像（含麦克风）；分辨率/帧率选择；全屏预览。
- Portal Camera；最近管理；快捷键。

### P2

- 滤镜/美颜、多摄像头、背景替换、虚拟摄像头输出、曝光/白平衡。

## 6. 里程碑

### M0：预览（3–5 天）

- [ ] 建 app；`GstDeviceMonitor` 枚举；预览管线。
- [ ] 设备缺失/权限错误提示。
- **验收**：有摄像头时预览；无摄像头时显示明确错误（VM 只能测后者）。

### M1：拍照/定时/镜像（3–5 天）

- [ ] appsink 拍照；保存 PNG/JPEG；定时；镜像。
- [ ] 最近照片。
- **验收**：拍照文件可打开；镜像方向一致；定时生效。

### M2：录像/分辨率（1 周）

- [ ] 录像 mp4/mkv + 麦克风；分辨率/帧率。
- [ ] 全屏预览；快捷键。
- **验收**：录像 10s 可播放；音视频同步；分辨率切换。

### M3：打磨/打包（3–5 天）

- [ ] 性能：预览 CPU/延迟；拍照延迟；RSS。
- [ ] `.desktop`/`--version`/文档。
- **验收**：有摄像头真机验收；用户用 Yimi Camera 替代 Cheese。

## 7. 测试计划

- 单元：设备过滤；caps 选择；文件名/保存；镜像参数。
- 集成：无设备/权限拒绝/设备占用；拍照/录像（真机/虚拟摄像头 `v4l2loopback`）。
- GUI：设备切换/定时/镜像/全屏。
- 性能：预览延迟、CPU、拍照时间。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| VM 无摄像头 | 用 `v4l2loopback`/测试视频；真机验收 |
| PipeWire camera 支持不一 | v4l2 兜底；Portal P1 |
| 权限/设备占用 | 明确错误；不重试风暴 |
| 录像音视频同步 | `splitmuxsink`/时间戳；测试 |
| 编码性能 | 低分辨率/ ultrafast；真机复测 |
| 预览卡顿 | `gtk4paintablesink`；避免多余转换 |

**备选**：如果 PipeWire camera 不可用，MVP 只用 v4l2；Portal 作为 P1。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认 GStreamer/PipeWire 插件。
2. 建 `apps/native/yimi-camera`。
3. 设备枚举 + 预览管线 + 错误态。
4. 拍照/保存/定时/镜像。
5. 录像/分辨率。
6. `.desktop`/性能/文档。

## 10. 参考

- GStreamer `pipewiresrc`/`v4l2src`：<https://gstreamer.freedesktop.org/documentation/>
- `gtk4paintablesink`：<https://gitlab.freedesktop.org/gstreamer/gst-plugins-rs/-/tree/main/video/gtk4>
- xdg-desktop-portal Camera：<https://flatpak.github.io/xdg-desktop-portal/docs/>
- `v4l2loopback`（测试）：<https://github.com/umlaeute/v4l2loopback>
- Cheese（仅 UX）：<https://gitlab.gnome.org/GNOME/cheese>
