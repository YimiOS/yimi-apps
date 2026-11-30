# Yimi Archive 开发计划

> 状态：M0 + CLI 已落地（打开、列表、解压、`--extract`/`--create`；子目录/GUI 创建/MIME 待补）
> 优先级：P0 / Wave 1
> 推荐技术：**原生 GTK4 + yimi-archive-core**（Wave 0 已切到系统 libarchive 后端）
> 目录：`apps/native/yimi-archive/`（源码 crate 可保留 yimi- 前缀）
> app_id：`archive`（安装标识不带 yimi 前缀）
> 依赖：`yimi-appkit`、`yimi-platform`、`yimi-archive-core`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

> 现状（2026-11-14）：`crates/archive` 已提供 `Archive::open/entries/extract`，使用系统 libarchive 解码，支持 zip、tar、tar.gz、tar.xz、7z，带路径穿越/符号链接/zip bomb 防护；RAR、加密归档、编码探测与创建归档仍未做（libarchive 后端为这些留了空间）。

## 1. 结论

用 **GTK4 + libarchive** 做压缩包管理器：打开/浏览/解压/创建 zip、tar、tar.gz、tar.xz、7z（读），支持密码、编码、冲突处理和路径穿越防护。它是 Wave 1 里成本最低、替代对象最明确的应用（Ark），适合快速补齐。

第一版不做压缩包内编辑、分卷、RAR 写入、自研压缩算法。

## 2. 目标与非目标

### 目标

- 打开常见归档：zip、tar、tar.gz、tar.bz2、tar.xz、7z；RAR 只读（若 libarchive 支持）。
- 列表：名称、原始大小、压缩后大小、修改时间、权限。
- 解压全部/选中到指定目录；创建 zip/tar.gz/tar.xz（7z 写视 libarchive 能力）。
- 密码：读取加密 zip/7z；创建加密 zip（P1）。
- 编码：UTF-8、CP437、手动指定；中文文件名正确。
- 冲突：覆盖/跳过/重命名/保留两者；可应用于全部。
- 路径穿越/绝对路径/符号链接/设备节点防护；zip bomb 限制。
- 进度、取消、错误逐项报告。
- 与 Files 集成：右键“压缩/解压”；MIME 关联为默认归档管理器。
- 安装为 `/Applications/Archive.mapp`，二进制 `bin/archive`，app_id `archive`。

### 非目标（本阶段不做）

- 压缩包内直接编辑/删除单个条目（P2）。
- 分卷、恢复记录、RAR 写入、ISO 制作。
- 自研压缩算法；不链接非自由 RAR 实现。
- 云存储/网络归档。
- 与 Ark/KIO 的 KParts 集成。

## 3. 现状与复用

- Ark 可作过渡；系统已装。
- `apps/desktop` 没有归档原型。
- 复用 `yimi-appkit`（窗口/主题/配置/进度）、`yimi-platform`（XDG/通知/临时目录）。
- `yimi-archive-core` 同时给 Files 右键菜单和 CLI 使用。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ ArchiveWindow（AdwApplicationWindow）
      ├─ AdwToolbarView + AdwHeaderBar（打开/解压/新建/刷新）
      ├─ ArchiveList（GtkColumnView：名称/大小/压缩后/时间/权限）
      ├─ 路径面包屑（进入子目录）
      └─ 状态栏（条目数/总大小/进度/取消）

yimi-archive-core（无 GTK）
  ├─ open.rs        打开归档、格式识别、密码回调
  ├─ list.rs        条目枚举、路径规范化、编码
  ├─ extract.rs     解压、冲突策略、进度、取消
  ├─ create.rs      创建归档、压缩级别
  ├─ safety.rs      路径穿越/符号链接/zip bomb/权限
  └─ error.rs       统一错误
```

### 4.2 libarchive 接入

- 优先 `compress-tools`（MIT，封装 libarchive）或直接 `libarchive` FFI；先做 30 分钟 spike 验证：
  - 读取 zip/tar.gz/7z；
  - 写入 zip/tar.gz；
  - 密码回调；
  - 条目流式读取（不整包进内存）。
- 大文件必须流式复制（`ArchiveRead` → `ArchiveWrite`），不要 `read_to_end`。
- 进度：按已处理字节/条目数回调；取消用原子标志。
- 编码：libarchive 的 `hdrcharset`；ZIP 非 UTF-8 标志时按 CP437/用户指定转换（`encoding_rs`）。
- 密码：`passphrase` 回调；不要日志打印密码；错误区分“需要密码/密码错误/不支持加密”。

### 4.3 安全

- 解压前规范化每个条目路径：
  - 拒绝绝对路径、`..`、空路径、Windows 盘符、NUL。
  - 目标路径必须在用户选定目录内（canonicalize + prefix 检查）。
- 符号链接/硬链接：默认不创建；需要时提示（P2）。
- 设备/管道/套接字条目：拒绝。
- Zip bomb：
  - 最大条目数（默认 100k，可配）。
  - 最大解压总大小（默认 100GB 或磁盘剩余空间的 90%）。
  - 单文件最大（默认 20GB）。
  - 压缩比阈值（如 >1000:1 警告）。
- 覆盖：默认询问；不静默覆盖。
- 权限：解压后按 umask 修正；不保留 setuid/setgid（P2 可选）。

### 4.4 UI

- 打开：文件选择器 + 拖放；最近归档。
- 列表：`GtkColumnView` + 虚拟化；目录条目可进入；排序。
- 解压：目标目录选择；全部/选中；冲突策略；密码。
- 创建：选择文件/目录；格式（zip/tar.gz/tar.xz）；压缩级别；输出路径；密码（P1）。
- 进度：`GtkProgressBar` + 取消；完成后 `AdwToast`/通知。
- 错误：汇总对话框（成功 N/失败 M）+ 详情日志。
- 预览：文本/图片条目（P2）。

### 4.5 集成

- `.desktop` `MimeType=application/zip;application/x-tar;application/x-compressed-tar;application/x-7z-compressed;...`。
- CLI：
  ```
  archive <archive>
  archive --extract <archive> --dest <dir> [--password]   # 后续
  archive --create <output> <paths...>                    # 后续
  ```
- Files 右键：压缩（调用 `--create`）、解压到此处（调用 `--extract`）。
- 默认归档管理器：`xdg-mime default yimi-archive.desktop application/zip` 等。

### 4.6 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口 | MIT |
| `yimi-appkit` | 骨架/主题 | MIT |
| `yimi-archive-core` | 归档逻辑 | MIT |
| libarchive | 格式读写 | BSD-2-Clause |
| `encoding_rs` | CP437/文件名 | MIT/Apache |
| `tempfile` | 临时目录 | MIT/Apache |

系统包：`libarchive-dev`。

## 5. 功能范围

### MVP

- 打开 zip/tar/tar.gz/tar.xz/7z；列表；进入子目录。
- 解压全部/选中；目标目录；冲突询问；进度/取消。
- 创建 zip/tar.gz。
- 路径穿越防护。
- `.desktop` + MIME；CLI `--extract`。

### P1

- 密码读取/创建；编码选择。
- 7z 写入（若 libarchive 支持）。
- Files 右键集成；最近归档。
- 错误汇总/日志。
- 大文件/zip bomb 限制配置。

### P2

- 压缩包内编辑/删除；预览；分卷；RAR 写入（不做，除非有自由实现）；ISO。

## 6. 里程碑

### M0：打开/列表/解压（3–5 天，基础已完成）

- [x] workspace、窗口、app_id `archive`、日志。
- [x] `yimi-archive-core` 打开 zip/tar/tar.gz/tar.xz/7z，枚举条目（7z fixture 实测）。
- [~] 列表显示名称/大小/类型；尚未做修改时间列和进入子目录。
- [x] 解压全部到用户选择目录；后台线程；`overwrite=false` 冲突安全报错，完成显示条目/字节/跳过数。
- [ ] 冲突策略选择、可取消进度、逐项错误汇总。
- **验收**：7z fixture 列表通过；解压核心 12 tests 覆盖 zip/tar/tar.gz/tar.xz/7z 与恶意路径。GUI 解压对话框待人工验收。

### M1：创建/集成（3–5 天，CLI 已完成）

- [x] CLI `--extract <archive> --dest <dir> [--overwrite]`。
- [x] CLI `--create <output> <paths...>`，用系统 `zip`/`tar`/`7z` 创建 zip/tar/tar.gz/tar.xz/7z（共同父目录写入，避免绝对路径）。
- [ ] GUI 创建归档/压缩级别。
- [ ] `.desktop`/MIME；`xdg-open` 进入 Yimi Archive。
- [ ] Files 右键调用。
- **验收**：CLI 已实测 tar.gz/zip 创建并解压内容正确；GUI/MIME/Files 集成待完成。

### M2：密码/编码/安全（3–5 天）

- [ ] 加密 zip/7z 读取；密码错误提示。
- [ ] 编码选择（UTF-8/CP437/自动）。
- [ ] zip bomb/符号链接/设备节点防护 + 单测。
- **验收**：中文 ZIP（CP437）正确；加密 ZIP 可解；恶意归档不越界。

### M3：打磨与打包（2–3 天）

- [ ] 性能：100k 条目列表、1GB 文件解压、内存。
- [ ] 错误汇总、通知、最近归档。
- [ ] 文档、`.desktop`、默认归档管理器。
- **验收**：用户用 Yimi Archive 替代 Ark 一周。

## 7. 测试计划

- 单元：路径规范化/穿越；冲突策略；编码转换；压缩比/大小限制；条目排序。
- 集成：fixture 归档（zip/tar.gz/7z/加密/CP437/符号链接/恶意路径）；解压到临时目录；取消。
- GUI：打开/列表/解压/创建/拖放/密码。
- 性能：100k 条目、1GB 文件、内存峰值。
- 安全：zip slip、绝对路径、设备节点、zip bomb。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| `compress-tools` 维护/FFI 稳定性 | 先 spike；不行直接 libarchive FFI；封装在 core |
| 7z 写入支持不确定 | MVP 只读 7z；写入 zip/tar；P1 验证 |
| 加密 zip 兼容性 | 用 fixture 测 7z/zip 加密；错误区分 |
| 文件名编码混乱 | 自动 + 手动编码；测试 CP437/GBK/UTF-8 |
| zip bomb/恶意归档 | 限制 + 拒绝 + 测试；默认安全 |
| 大文件内存 | 流式复制；不整包读入 |
| 进度/取消实现复杂 | 按字节回调 + 原子取消；MVP 可先按条目 |

**备选**：如果 libarchive 的加密/7z 不够，读取用 libarchive，写入调用 `7z`/`zip` CLI（可选依赖）；不要把非自由 RAR 链接进来。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认 `libarchive-dev` 已装。
2. 建 `apps/native/yimi-archive` 和 `crates/archive`。
3. `yimi-archive-core` spike：打开/枚举/解压 zip/tar.gz/7z。
4. `safety.rs` 路径穿越防护 + 单测（先写测试）。
5. 列表 UI + 解压对话框 + 进度。
6. 创建归档。
7. 密码/编码/冲突。
8. CLI/`.desktop`/Files 集成。
9. 性能与安全测试；文档。

## 10. 参考

- libarchive：<https://libarchive.org/>、`archive_read(3)`/`archive_write(3)`
- `compress-tools`：<https://docs.rs/compress-tools>
- ZIP 规范/编码：APPNOTE 4.6.9；CP437
- Ark 功能参考（仅 UX）：<https://apps.kde.org/ark/>
- 路径穿越（Zip Slip）：<https://security.snyk.io/research/zip-slip-vulnerability>
