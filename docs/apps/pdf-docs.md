# Yimi Docs 开发计划（PDF / 文档查看器）

> **2026-11-29**：Tauri 应用 UI 从 Semi 改为 **TDesign**（`tdesign-react` / `tdesign-icons-react`）；本文中的 Semi 组件名按 TDesign 对应组件理解。
>
> 状态：计划，未开工
> 优先级：P2 / Wave 3
> 推荐技术：**Tauri 2 + PDF.js**
> 目录：`apps/docs/`
> app_id：`yimi-docs`（Tauri identifier `dev.yimi.docs`）
> 依赖：Tauri 2、PDF.js、React/Semi
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **Tauri + PDF.js** 做 PDF/文档查看器，替代 Okular 的日常阅读。**不链接 Poppler**：Poppler 是 GPL-2.0+，会给 MIT 项目带来分发义务；PDF.js 是 Apache-2.0，渲染/文本层/搜索/大纲都成熟。

Tauri 的 WebView 在这里是优势：PDF.js 本来就是 Web 技术。Rust 后端只负责文件访问、最近文件、打印和窗口。

## 2. 目标与非目标

### 目标

- 打开本地 PDF；拖放；最近文件。
- 连续滚动/单页；页码跳转；缩放（适应宽度/页面/百分比）；旋转。
- 文本选择/复制；查找（区分大小写/全词）；大纲/书签；缩略图（P1）。
- 打印（调用系统打印对话框）；全屏。
- 密码保护的 PDF（PDF.js 支持）。
- 大文件按需渲染，不一次性把整本 PDF 画出来。
- 安装为 `/usr/local/bin/yimi-docs`；MIME `application/pdf`。

### 非目标（本阶段不做）

- PDF 编辑/合并/拆分/签名——用专门工具。
- 表单填写/注释（P2；PDF.js 有 annotation layer，但工作量大）。
- OCR、扫描、DRM/加密 ePub。
- EPUB/Office 文档（P2 可加 EPUB；Office 用 LibreOffice）。
- 与 Okular/KParts 集成。

## 3. 现状与复用

- 系统有 Okular；Firefox 也能看 PDF，可作过渡。
- `apps/settings` 是现有 Tauri 2 参考（命令、capabilities、Semi UI）。
- PDF.js 以静态资源打包进 Tauri `dist/`；不要从 CDN 加载（离线/CSP）。
- 复用 `yimi-platform`（XDG/最近文件/打印）、`yimi-appkit` 不适用（Tauri 前端用 Semi）。

## 4. 技术方案

### 4.1 架构

```
apps/docs/src/                React + Semi
  App.tsx                     工具栏 + 页面容器
  viewer/                     PDF.js 封装
    document.ts               getDocument/密码/元数据
    page.ts                   canvas + text layer
    search.ts                 PDFFindController
    outline.ts                大纲
  api.ts                      invoke 封装

apps/docs/src-tauri/          Tauri 2
  lib.rs                      open/recent/print 命令
  capabilities/               最小权限（asset 协议 scope）

public/pdfjs/                 PDF.js 静态资源（pdf.mjs/worker/viewer css）
```

### 4.2 PDF.js 集成

- 依赖 `pdfjs-dist`，锁定版本；把 `pdf.mjs`、`pdf.worker.mjs`、`pdf_viewer.mjs`/CSS 放 `public/pdfjs/`。
- `GlobalWorkerOptions.workerSrc = '/pdfjs/pdf.worker.mjs'`；不要用 CDN。
- 使用 `pdfjs-dist/web/pdf_viewer.mjs` 的 `PDFViewer`/`EventBus`/`PDFFindController`/`PDFLinkService`，自己写 Semi 工具栏；不要直接嵌完整 `viewer.html`（主题/布局不可控）。
- 页面渲染：`PDFViewer` 管理可见页 canvas；文本层启用；`textLayerMode` 按需。
- 查找：`PDFFindController` + 自定义搜索条；高亮所有匹配。
- 大纲：`getOutline()` 递归渲染侧栏；点击跳转。
- 缩略图：`page.render` 到小 canvas，懒加载。
- 密码：`getDocument` 的 `onPassword` 回调；错误提示。

### 4.3 文件访问

- 打开：Tauri 命令 `open_pdf(path)` 校验扩展名/存在/大小；返回路径 + 元数据。
- 读取：
  - MVP：Rust 读文件 → IPC 返回 `Vec<u8>`（限制 100MB）；PDF.js `getDocument({data})`。
  - P1：自定义 `pdf://` 协议或 `asset:` 协议流式读取，支持大文件/范围请求。
- 最近文件：`~/.local/state/yimi/docs/recent.json`，最多 20 条。
- 不在前端拼接任意 `file://` URL；路径由 Rust 校验。
- CSP：`script-src 'self'`、`worker-src 'self' blob:`、`img-src 'self' data: blob:`；不允许远程脚本。

### 4.4 打印/导出

- 打印：Tauri 命令调用系统打印（`gtk_print_operation` 或 `lp`？）——MVP 可用 PDF.js 的浏览器打印（WebView 打印支持有限），或 Rust 调用 `xdg-open` 交给系统 PDF 工具。
- 更稳妥：MVP 提供“用系统查看器打开/打印”，P1 再做内嵌打印。
- 导出图片/文本（P2）。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| Tauri 2 | 应用壳 | MIT/Apache |
| React 19 + Semi 2.104.0 | UI | MIT |
| `pdfjs-dist` | PDF 渲染 | Apache-2.0 |
| `serde`/`serde_json` | 命令数据 | MIT/Apache |

## 5. 功能范围

### MVP

- 打开/拖放 PDF；连续滚动；页码跳转。
- 缩放/适应宽度/旋转；文本选择/复制。
- 查找；大纲。
- 最近文件。
- `.desktop`/MIME。

### P1

- 缩略图；密码 PDF；全屏；双页；打印。
- 大文件流式读取；页面旋转记忆。
- 深色反转（不改变原文件）。

### P2

- 注释/高亮/表单/签名；EPUB；文档内搜索历史；多标签。

## 6. 里程碑

### M0：打开/渲染（3–5 天）

- [ ] Tauri 骨架 + PDF.js 资源；`getDocument` 渲染第一页。
- [ ] 打开文件对话框/拖放；错误提示。
- **验收**：打开 10 个 PDF；首页渲染正确；无 CDN 请求。

### M1：导航/缩放/搜索（1 周）

- [ ] 连续滚动/页码/缩放/适应/旋转。
- [ ] 文本层/选择/复制。
- [ ] 查找/高亮；大纲。
- **验收**：100 页 PDF 滚动流畅；搜索跳转正确。

### M2：最近/密码/缩略图（3–5 天）

- [ ] 最近文件；密码；缩略图。
- [ ] 全屏；深色反转。
- **验收**：加密 PDF 可打开；最近列表持久化。

### M3：打印/性能/打包（3–5 天）

- [ ] 打印/系统查看器；大文件（100MB）测试。
- [ ] `.desktop`/MIME/`--version`/默认 PDF 查看器。
- **验收**：用户用 Yimi Docs 替代 Okular 一周。

## 7. 测试计划

- 单元：路径/扩展名校验；最近文件；页码/缩放状态；CSP 配置。
- 集成：fixture PDF（文本/扫描/加密/大文件/旋转页）；PDF.js 渲染截图对比。
- GUI：滚动/缩放/搜索/大纲/复制/全屏。
- 性能：100MB/500 页 PDF 内存、首屏、滚动；worker 不阻塞 UI。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| PDF.js 大文件内存 | 按需渲染/销毁离屏 canvas；P1 流式 |
| Tauri asset/CSP 限制 | MVP IPC bytes + 100MB 限制；P1 自定义协议 |
| 打印支持弱 | MVP 交给系统查看器；P1 原生打印 |
| 注释/表单复杂 | P2；不阻塞阅读 |
| PDF.js 版本/worker 路径 | 锁定版本；构建时校验资源存在 |
| Poppler 许可 | 绝不链接；PDF.js 是刻意选择 |
| 加密 PDF 兼容 | PDF.js 支持标准加密；异常提示 |

**备选**：如果 PDF.js 在 Tauri WebView 里性能不可接受，改用原生 GTK4 + pdfium（BSD-3，但需打包大二进制）；不要改用 Poppler（GPL）。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 建 `apps/docs` Tauri 骨架；放 PDF.js 资源。
3. `getDocument` + 第一页 canvas。
4. 打开/拖放/最近。
5. 导航/缩放/搜索/大纲。
6. 密码/缩略图/全屏。
7. 打印/性能/`.desktop`/文档。

## 10. 参考

- PDF.js：<https://mozilla.github.io/pdf.js/>
- `pdfjs-dist`：<https://www.npmjs.com/package/pdfjs-dist>
- PDF.js viewer components：<https://github.com/mozilla/pdf.js/tree/master/web>
- Tauri CSP：<https://v2.tauri.app/security/csp/>
- Okular（仅 UX）：<https://apps.kde.org/okular/>
