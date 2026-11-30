# Yimi Image Viewer 开发计划

> 状态：计划，未开工
> 优先级：P1 / Wave 2
> 推荐技术：**原生 GTK4 + glycin（Rust）**
> 目录：`apps/native/yimi-images/`
> app_id：`yimi-images`
> 依赖：`yimi-appkit`、`yimi-platform`、`glycin`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4 + glycin** 做图片查看器，替代 Gwenview 的日常用途：打开图片、缩放/平移、旋转、上一张/下一张、幻灯片、全屏、EXIF、设为壁纸。解码交给 glycin 的沙箱 loader，格式覆盖好，应用不直接链接一堆图像库。

## 2. 目标与非目标

### 目标

- 打开 PNG/JPEG/WebP/AVIF/HEIF/GIF/SVG/TIFF（取决于 glycin loaders）。
- 缩放：适应窗口/100%/滚轮/快捷键；平移；双指手势（P1）。
- 旋转/翻转；上一张/下一张（同目录图片）；幻灯片。
- 全屏；隐藏 UI；暗色背景。
- EXIF/元数据（尺寸/相机/时间/GPS 只读）。
- 设为壁纸（写 Yimi 主题配置）；复制图片；在文件管理器中显示。
- 安装为 `/usr/local/bin/yimi-images`；MIME 关联常见图片。

### 非目标（本阶段不做）

- 图片编辑（裁剪/调色/滤镜）——用 GIMP/Krita。
- RAW 专业处理（P2 可看，不做编辑）。
- 相册管理/人脸识别/云同步。
- 图片格式转换/批量重命名（P2 可选）。
- 与 Gwenview/KIPI 集成。

## 3. 现状与复用

- 系统有 Gwenview；可作过渡。
- `apps/desktop` 没有图片查看器原型。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG/最近文件/壁纸配置）。
- glycin 1.2.1 可在 trixie 安装（`libglycin-gtk4-1-dev` + `glycin-loaders`）。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ ImageWindow（AdwApplicationWindow）
      ├─ 图片区（GtkPicture / GtkDrawingArea + 缩放/平移）
      ├─ 顶部/底部覆盖栏（文件名/序号/缩放/旋转/幻灯片）
      ├─ 缩略图条（P1）
      └─ EXIF/信息侧栏（P1）

image.rs      加载/缓存/方向/EXIF
navigation.rs 同目录列表/上一张/下一张
zoom.rs       缩放/平移/适应窗口
slideshow.rs  定时/循环/暂停
wallpaper.rs  写 Yimi 壁纸配置
```

### 4.2 加载与显示

- 用 `glycin` 的 `Loader` 异步加载；支持沙箱 loader；错误区分“格式不支持/文件损坏/权限”。
- 显示用 `gtk4::Picture`（`GdkPaintable`）；缩放/平移用 `GtkScrolledWindow` + `GtkPicture` 的 `content-fit`，或自定义 `GtkDrawingArea` 做精确缩放（推荐）。
- 自动应用 EXIF Orientation；旋转/翻转叠加。
- 大图：限制解码尺寸（按窗口大小降采样）以避免 100MP 图片吃内存；P1 原图查看。
- 动画 GIF/WebP：`GdkTexture` 支持动画？用 `gtk4::Picture` + `gdk::Paintable` 的动画接口；P1。
- 颜色配置：嵌入 ICC 时用 `GdkTexture`/glycin 处理；P2。

### 4.3 缩放/平移

- 适应窗口（默认）：保持比例，居中。
- 100%：1 图像像素 = 1 逻辑像素（HiDPI 需乘以 scale factor；测试 2x）。
- 滚轮：以鼠标位置为中心缩放；Ctrl+滚轮也可。
- 拖动平移：`GtkGestureDrag`；双击切换适应/100%。
- 键盘：`+/-/0`、方向键平移、`R` 旋转、`F` 全屏、`Esc` 退出。
- 边界：不把图片拖出窗口；缩放范围 1%–3200%。

### 4.4 导航/幻灯片

- 同目录扫描图片扩展名；按名称排序；上一张/下一张循环。
- 幻灯片：间隔 3/5/10s；空格暂停；全屏；Esc 退出。
- 删除到回收站（P1）；重命名（P1）；在 Files 中显示。
- 最近文件：`~/.local/state/yimi/images/recent.json`。

### 4.5 壁纸

- 写 `~/.config/yimi/theme.json`（与 Shell 共用）或调用 Shell 的 D-Bus/命令；需要先确认 Shell 的壁纸配置格式。
- 复制到 `~/.local/share/yimi/wallpapers/`（可选），避免原文件被移动后壁纸失效。
- 通知 Shell 刷新（D-Bus/nudge）。

### 4.6 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口 | MIT |
| `glycin` | 图片解码 | LGPL-2.1+（复核） |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG | MIT |
| `kamadak-exif`（可选） | EXIF | MIT |

系统包：`libglycin-gtk4-1-dev`、`glycin-loaders`。

## 5. 功能范围

### MVP

- 打开图片；适应/100%/滚轮缩放；拖动平移。
- 旋转/翻转；上一张/下一张；全屏。
- EXIF 基本信息；复制；设为壁纸。
- `.desktop`/MIME。

### P1

- 幻灯片；缩略图条；删除到回收站；在 Files 中显示。
- 动画 GIF/WebP；HiDPI 校准；颜色配置。
- 最近文件/恢复上次图片。

### P2

- RAW 预览、简单裁剪/旋转保存、批量转换、打印、从扫描仪导入。

## 6. 里程碑

### M0：打开/显示（2–3 天）

- [ ] workspace、窗口、app_id、日志。
- [ ] glycin 加载 PNG/JPEG/WebP；`GtkPicture` 显示。
- [ ] 适应窗口/100%；打开文件参数。
- **验收**：打开 10 种格式；大图不崩；错误提示。

### M1：缩放/导航（3–5 天）

- [ ] 滚轮缩放/平移/旋转/翻转。
- [ ] 同目录上一张/下一张；全屏。
- [ ] EXIF；复制。
- **验收**：键盘/鼠标操作流畅；2x HiDPI 正确。

### M2：幻灯片/壁纸/缩略图（3–5 天）

- [ ] 幻灯片；缩略图条。
- [ ] 设为壁纸 + Shell 刷新。
- [ ] 最近文件。
- **验收**：幻灯片循环；壁纸切换生效。

### M3：打磨/打包（2–3 天）

- [ ] 性能：100MP 图片内存、启动、切换。
- [ ] `.desktop`/MIME/`--version`/默认图片查看器。
- **验收**：用户用 Yimi Image Viewer 替代 Gwenview 一周。

## 7. 测试计划

- 单元：缩放/平移数学；旋转/翻转；EXIF orientation；导航排序；壁纸配置。
- 集成：fixture 图片（各格式/损坏/超大/动画）；临时目录。
- GUI：滚轮/拖动/键盘/全屏/幻灯片；2x 缩放。
- 性能：100MP 图片、快速切换、RSS。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| glycin loader 缺失格式 | 提示；P1 加 gdk-pixbuf/image 兜底 |
| 大图内存 | 降采样解码；限制缓存；P1 原图 |
| 动画图片 | 先静态首帧；P1 动画 |
| HiDPI 坐标 | 用 scale factor 换算；2x 测试 |
| 壁纸配置格式变化 | 与 Shell 共用模块/接口；失败提示 |
| 颜色管理 | P2；先 sRGB |
| 幻灯片耗电 | 定时器暂停/停止；隐藏时暂停 |

**备选**：如果 glycin 不可用，用 `gdk-pixbuf` + `image` crate；仍不引入 WebView。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；安装 glycin。
2. 建 `apps/native/yimi-images`；空窗口。
3. glycin 加载 + `GtkPicture` 显示。
4. 缩放/平移/旋转/翻转。
5. 导航/全屏/EXIF。
6. 幻灯片/壁纸/最近。
7. `.desktop`/MIME/性能/文档。

## 10. 参考

- glycin：<https://gitlab.gnome.org/GNOME/glycin>
- GTK4 `GtkPicture`：<https://docs.gtk.org/gtk4/class.Picture.html>
- EXIF 规范：<https://www.cipa.jp/std/documents/e/DC-008-Translation-2019-E.pdf>
- Gwenview（仅 UX）：<https://apps.kde.org/gwenview/>
