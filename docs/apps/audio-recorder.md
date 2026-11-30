# Yimi Audio Recorder 开发计划

> 状态：计划，未开工
> 优先级：P3 / Wave 4
> 推荐技术：**原生 GTK4 + GStreamer（PipeWire / PulseAudio）**
> 目录：`apps/native/yimi-audio-recorder/`
> app_id：`yimi-audio-recorder`
> 依赖：`yimi-appkit`、`yimi-platform`、`gstreamer`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4 + GStreamer** 做录音机：选择输入设备、电平表、录音/停止、计时、保存 WAV/FLAC/OGG、回放。MVP 只做**麦克风录音**；系统音频/暂停/剪辑放 P1/P2。

它是 Wave 4 的小工具，1–2 周可完成。

## 2. 目标与非目标

### 目标

- 设备选择：麦克风/输入源（PipeWire/PulseAudio）。
- 电平表（实时）；录音/停止；计时。
- 格式：WAV（MVP）、FLAC/OGG（P1）；采样率/声道。
- 保存到 `~/Music/Recordings` 或 `~/Documents/Recordings`；最近录音。
- 回放录音（内置简单播放或交给 Music）。
- 设备缺失/权限拒绝/占用时明确提示。
- 安装为 `/usr/local/bin/yimi-audio-recorder`；`.desktop`。

### 非目标（本阶段不做）

- 多轨/混音/母带/降噪/剪辑。
- 系统音频内录（P1）。
- 音频转码/格式转换（P2）。
- 与 Audacity/Ardour 集成。

## 3. 现状与复用

- 系统没有 Yimi 录音机；GNOME Sound Recorder/Audacity 可过渡。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG/最近）。
- GStreamer 运行时已装；PipeWire `pipewiresrc`/PulseAudio `pulsesrc` + `wavenc`/`flacenc`/`vorbisenc`。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ RecorderWindow（AdwApplicationWindow）
      ├─ 设备/格式/采样率
      ├─ 电平表（GtkLevelBar/DrawingArea）
      ├─ 录音/停止/计时
      └─ 最近录音（播放/打开/删除）

recorder.rs
  ├─ enumerate()      GstDeviceMonitor（Audio/Source）
  ├─ pipeline()       src ! audioconvert ! audioresample ! level ! enc ! filesink
  ├─ start/stop       状态机 + EOS/错误
  └─ meter            level 消息 → UI
```

### 4.2 管线

```
pipewiresrc / pulsesrc
  ! audioconvert
  ! audioresample
  ! audio/x-raw,rate=48000,channels=2
  ! tee
      ├─ queue ! level ! fakesink（电平）
      └─ queue ! wavenc ! filesink location=...
```

- WAV：`wavenc`；FLAC：`flacenc`；OGG：`vorbisenc ! oggmux`。
- 电平：`level` 元素的 `post-messages=true`，读 `rms`/`peak`；UI 用 `GtkLevelBar` 或自绘。
- 计时：`glib::timeout_add_seconds` 或 GStreamer position；停止时以文件时长为准。
- 设备：`GstDeviceMonitor` 过滤 `Audio/Source`；`gst::Device::create_element`。
- 停止：发 EOS，等待 `EOS` 消息再关闭文件；避免截断。
- 错误：设备忙/权限/格式不支持；保留已录部分（P1）。

### 4.3 UI

- 窗口约 420×360：设备下拉、格式/采样率、电平表、计时、录音按钮、最近。
- 录音中：按钮变红/停止；计时；电平动画；窗口标题/托盘提示（P1）。
- 停止后：显示时长/大小；播放/在 Files 中显示/删除。
- 快捷键：空格开始/停止；`Esc` 停止并关闭（确认）。
- 配置：`~/.config/yimi/audio-recorder/config.toml`：设备、格式、采样率、保存目录。

### 4.4 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口 | MIT |
| `gstreamer` | 采集/编码 | MIT |
| `gstreamer-audio` | caps/格式 | MIT |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG | MIT |

系统包：GStreamer dev、`gstreamer1.0-pipewire`/`gstreamer1.0-pulseaudio`、`gstreamer1.0-plugins-good`。

## 5. 功能范围

### MVP

- 设备枚举/选择；电平表；录音/停止；计时。
- WAV 保存；最近；回放（简单）。
- 错误提示；`.desktop`。

### P1

- FLAC/OGG；采样率/声道；系统音频内录；暂停/继续。
- 托盘/最小化录音；最近管理；文件名模板。

### P2

- 剪辑/降噪/归一化；多轨；定时录音；上传/分享。

## 6. 里程碑

### M0：录音闭环（3–5 天）

- [ ] 建 app；设备枚举；`pulsesrc/pipewiresrc ! wavenc ! filesink`。
- [ ] 录音/停止/计时；WAV 可播放。
- **验收**：录 10s WAV，时长/内容正确；停止不截断。

### M1：电平/设备/最近（3–5 天）

- [ ] 电平表；设备切换；最近/回放。
- [ ] 错误态/配置。
- **验收**：电平随声音变化；设备切换生效。

### M2：格式/系统音频/暂停（3–5 天）

- [ ] FLAC/OGG；采样率/声道；系统音频（monitor）。
- [ ] 暂停/继续；托盘。
- **验收**：三种格式可播放；系统音频可录。

### M3：打磨/打包（2–3 天）

- [ ] 性能：录音 CPU/延迟/文件大小。
- [ ] `.desktop`/`--version`/文档。
- **验收**：用户用 Yimi Audio Recorder 替代 GNOME Sound Recorder。

## 7. 测试计划

- 单元：文件名/格式参数；电平转换；设备过滤；配置。
- 集成：录 10s 各格式；EOS/停止；设备缺失/占用；系统音频（有环境时）。
- GUI：电平/录音/停止/回放/设备切换。
- 性能：CPU、延迟、文件大小。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| PipeWire/Pulse 设备枚举差异 | 用 GstDeviceMonitor；两种 src 兜底 |
| 停止截断文件 | EOS 等待；测试时长 |
| 电平消息延迟 | `level` 参数；UI 限帧 |
| 系统音频路由复杂 | MVP 只麦克风；P1 monitor |
| 设备占用/权限 | 明确错误；不重试风暴 |
| 编码器缺失 | 检测；WAV 总是可用 |

**备选**：如果 GStreamer 设备枚举在 PipeWire 下不稳定，直接用 `pactl`/`wpctl` 列表 + `pulsesrc device=`；仍不引入 WebView。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认 GStreamer 音频插件。
2. 建 `apps/native/yimi-audio-recorder`。
3. 设备枚举 + WAV 录音/停止。
4. 电平/计时/最近。
5. FLAC/OGG/系统音频/暂停。
6. `.desktop`/性能/文档。

## 10. 参考

- GStreamer `level`：<https://gstreamer.freedesktop.org/documentation/level/index.html>
- `wavenc`/`flacenc`/`vorbisenc`：GStreamer 文档
- PipeWire：<https://pipewire.org/>
- GNOME Sound Recorder（仅 UX）：<https://gitlab.gnome.org/GNOME/gnome-sound-recorder>
