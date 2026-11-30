# Yimi Music 开发计划

> 状态：计划，未开工
> 优先级：P2 / Wave 3
> 推荐技术：**原生 GTK4 + GStreamer + SQLite（Rust）**
> 目录：`apps/native/yimi-music/`
> app_id：`yimi-music`
> 依赖：`yimi-appkit`、`yimi-platform`、`gstreamer`、`lofty`、`rusqlite`、`zbus`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4 + GStreamer** 做本地音乐播放器/媒体库：扫描 `~/Music`，读标签/封面，SQLite 索引，播放列表/队列，MPRIS 媒体键。播放用 `playbin3`，封面/标签用 `lofty`，MPRIS 用 `zbus`。

第一版只做**本地文件**，不做流媒体/在线商店/歌词滚动/Last.fm。

## 2. 目标与非目标

### 目标

- 扫描 `~/Music`（可添加目录），读 MP3/FLAC/OGG/M4A/Opus/WAV 标签。
- 媒体库：歌曲/专辑/艺术家/流派；搜索；排序。
- 播放：播放/暂停、上一首/下一首、seek、音量、随机/循环。
- 队列：当前播放队列、下一首、拖拽排序（P1）。
- 播放列表：新建/重命名/删除、添加/移除、M3U 导入导出（P1）。
- 封面：内嵌封面/`cover.jpg`/`folder.jpg`，缓存。
- MPRIS：媒体键、桌面媒体控制、`PropertiesChanged`。
- 记忆播放位置/上次队列；最近播放。
- 安装为 `/usr/local/bin/yimi-music`；MIME 关联音频。

### 非目标（本阶段不做）

- 在线流媒体、播客、有声书（可后续拆）。
- 歌词滚动/卡拉 OK、Last.fm/ListenBrainz scrobble（P2）。
- 音频转码/CD 抓轨/标签编辑（P2）。
- 与 KDE Elisa/Phonon/Baloo 集成。
- 移动端同步。

## 3. 现状与复用

- 系统没有 Yimi 音乐应用；Elisa/Rhythmbox 可过渡（若安装）。
- `apps/desktop` 没有音乐原型。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG/MPRIS 基础/通知）。
- GStreamer 运行时已装；`gstreamer1.0-gtk4` 提供视频 sink，音乐只需要音频 sink（`autoaudiosink`/PipeWire）。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ MusicWindow（AdwApplicationWindow）
      ├─ AdwNavigationSplitView
      │   ├─ 侧栏：歌曲/专辑/艺术家/流派/播放列表/最近
      │   └─ 内容：列表/网格 + 搜索
      ├─ NowPlayingBar（封面/标题/艺术家/控制/进度/音量）
      └─ QueueDrawer（当前队列）

library.rs
  ├─ scan.rs        walkdir + 扩展名 + 并行读标签
  ├─ metadata.rs    lofty：title/artist/album/album_artist/track/disc/year/genre/duration/cover
  ├─ db.rs          SQLite schema/migrations/FTS5
  ├─ covers.rs      内嵌/文件夹封面 + 缓存
  └─ watch.rs       inotify 增量（P1）

player.rs
  ├─ playbin3       URI/state/seek/volume
  ├─ queue.rs       队列/随机/循环/下一首
  └─ position.rs    记忆位置/恢复

mpris.rs            org.mpris.MediaPlayer2（zbus）
playlists.rs        M3U/内部播放列表
```

### 4.2 媒体库

- 扫描目录：`~/Music` 默认；设置里可加/删。
- 扩展名：`mp3 flac ogg oga opus m4a aac wav`（按 GStreamer 插件能力）。
- 跳过隐藏目录、`.git`、缓存目录；跟随符号链接需防环（P2）。
- 并行读标签：`rayon`/固定线程池；每 100 条批量写 DB。
- 增量：按 `path + mtime + size` 判断；删除文件从 DB 移除（标记/清理）。
- 标签缺失：文件名回退（`Artist - Title`）；`album_artist` 回退 `artist`。
- 多碟：`disc_no`；专辑排序 `disc, track`。
- 封面：`lofty` 读内嵌 picture；否则同目录 `cover.jpg`/`folder.jpg`/`front.jpg`；缓存到 `~/.cache/yimi/music/covers/<sha>.jpg`。
- 大库（10k+）：分页查询 + `GtkColumnView` 虚拟化；不要一次加载全部封面。

### 4.3 数据库

`~/.local/share/yimi/music/library.db`（SQLite WAL）：

```sql
CREATE TABLE tracks (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  title TEXT, artist TEXT, album TEXT, album_artist TEXT,
  track_no INTEGER, disc_no INTEGER, year INTEGER, genre TEXT,
  duration_ms INTEGER, mtime INTEGER, size INTEGER,
  cover_path TEXT
);
CREATE TABLE playlists (id INTEGER PRIMARY KEY, name TEXT NOT NULL, created_at INTEGER);
CREATE TABLE playlist_items (playlist_id INTEGER, track_id INTEGER, position INTEGER);
CREATE TABLE play_history (track_id INTEGER, played_at INTEGER);
CREATE VIRTUAL TABLE tracks_fts USING fts5(title, artist, album, content='tracks', content_rowid='id');
```

- 迁移用 `user_version`；每次启动检查。
- 查询：歌曲列表分页；专辑/艺术家聚合；搜索 FTS5 + `LIKE` 回退。
- 不把音频文件 BLOB 存 DB。

### 4.4 播放

- `playbin3` + `uri=file://...`；`audio-sink` 用 `autoaudiosink`（PipeWire）。
- 状态：`Null/Ready/Paused/Playing`；EOS → 下一首（按循环模式）。
- 队列：`Vec<TrackId>` + 当前索引；随机用 Fisher-Yates；循环单曲/列表。
- 无缝播放：`about-to-finish` 预加载下一首（P1）；否则 EOS 切换有间隙。
- 音量：`playbin3` 的 `volume`；与系统音量分离。
- 位置记忆：`~/.local/state/yimi/music/positions.json`（track path + position）；启动恢复上次队列。
- 错误：解码失败跳过并提示；不中断整个队列。

### 4.5 MPRIS

- 总线名：`org.mpris.MediaPlayer2.yimi_music`（合法名，避免 `-`）。
- 接口：
  - `org.mpris.MediaPlayer2`：`Raise`、`Quit`、`CanQuit`、`CanRaise`、`HasTrackList`、`Identity`、`DesktopEntry`。
  - `org.mpris.MediaPlayer2.Player`：`Play/Pause/PlayPause/Stop/Next/Previous/Seek/SetPosition/OpenUri`；属性 `PlaybackStatus`、`LoopStatus`、`Rate`、`Shuffle`、`Metadata`、`Volume`、`Position`、`CanSeek/CanGoNext/...`；信号 `Seeked`。
- `Metadata`：`mpris:trackid`、`mpris:length`、`mpris:artUrl`、`xesam:title/artist/album`、`xesam:trackNumber`。
- 媒体键由桌面/MPRIS 客户端触发；Shell 控制中心可后续接。
- 测试：`dbus-run-session` + `playerctl`（若安装）或 `busctl`。

### 4.6 UI

- 侧栏：歌曲、专辑、艺术家、流派、播放列表、最近播放。
- 内容：
  - 歌曲：`GtkColumnView`（标题/艺术家/专辑/时长）。
  - 专辑：网格（封面 + 标题 + 艺术家）；点击进入曲目。
  - 艺术家：列表 → 专辑 → 曲目。
- Now Playing：封面、标题、艺术家、播放/上一首/下一首、进度、音量、随机/循环、队列按钮。
- 搜索：FTS5，输入即搜；结果高亮。
- 空状态：没有音乐时提示“添加目录/扫描”。
- 扫描进度：状态栏/Toast；可取消。

### 4.7 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口/侧栏 | MIT |
| `gstreamer` 0.23/0.24 | 播放 | MIT |
| `lofty` | 标签/封面 | MIT |
| `rusqlite`（bundled） | 媒体库 | MIT |
| `zbus` | MPRIS | MIT |
| `walkdir`/`rayon` | 扫描 | MIT/Apache |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG | MIT |

系统包：`libgstreamer1.0-dev`、`gstreamer1.0-plugins-good/bad/ugly`、`gstreamer1.0-libav`。

## 5. 功能范围

### MVP

- 扫描 `~/Music`，读标签，SQLite 索引。
- 歌曲/专辑/艺术家列表；搜索。
- 播放/暂停/上一首/下一首/seek/音量；随机/循环。
- 封面（内嵌/文件夹）。
- 队列；最近播放；记忆位置。
- MPRIS 基本控制。
- `.desktop`/MIME。

### P1

- 播放列表（内部 + M3U）。
- 队列拖拽排序；无缝播放。
- 扫描进度/取消；文件监视增量。
- 歌词（LRC，P2）。
- 最近播放/播放次数。

### P2

- Last.fm/ListenBrainz scrobble、标签编辑、CD 抓轨、播客/有声书、智能播放列表、ReplayGain。

## 6. 里程碑

### M0：扫描 + 播放（3–5 天）

- [ ] 建 app；`walkdir` 扫描 + `lofty` 读标签；SQLite 写入。
- [ ] `playbin3` 播放选中曲目；播放/暂停/停止。
- [ ] 简单列表显示。
- **验收**：扫描 1k 首 <30s；播放 MP3/FLAC/OGG；标签正确。

### M1：媒体库 UI（1–1.5 周）

- [ ] 侧栏 + 歌曲/专辑/艺术家视图；搜索。
- [ ] 封面缓存；Now Playing bar。
- [ ] 队列/随机/循环/位置记忆。
- **验收**：5k 首滚动不卡；封面显示；搜索 <200ms。

### M2：播放列表/MPRIS（1 周）

- [ ] 播放列表 CRUD + M3U。
- [ ] MPRIS 全套 + 媒体键。
- [ ] 扫描进度/取消。
- **验收**：`playerctl play/pause/next` 生效；播放列表重启保留。

### M3：打磨与打包（3–5 天）

- [ ] 性能：启动、扫描、RSS、播放 CPU。
- [ ] 文件监视增量；错误处理。
- [ ] `.desktop`/MIME/`--version`。
- **验收**：用户用 Yimi Music 替代 Elisa 一周。

## 7. 测试计划

- 单元：标签回退、文件名解析、专辑排序、队列/随机/循环、位置 key、DB 迁移、FTS 查询。
- 集成：fixture 音频（小文件）扫描/入库；删除/移动；播放 EOS 切歌。
- MPRIS：`dbus-run-session` + `playerctl`/`busctl`。
- GUI：5k 首滚动、搜索、封面、播放列表。
- 性能：扫描 5k/10k；启动；RSS；播放 CPU。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| 标签混乱/缺失 | 文件名回退；DB 存原始路径；UI 允许后续编辑（P2） |
| 封面缺失/格式多 | 内嵌 + 文件夹 + 缓存；缺省占位图 |
| GStreamer 编解码缺失 | 依赖 Debian 插件；错误提示；不支持格式跳过 |
| 大库扫描慢 | 并行 + 批量写 + 增量；进度/取消 |
| 无缝播放复杂 | P1；MVP EOS 切换 |
| MPRIS 总线名/属性错误 | 用 `playerctl` 验收；按规范实现 |
| 文件移动导致失效 | 按 path 检测；P2 用 inode/指纹 |
| 与 Elisa 抢媒体键 | 只在本应用播放时持有 MPRIS；退出释放 |

**备选**：如果 GStreamer 音频在 PipeWire 下不稳定，先用 `gst-play` 子进程验证，再回到内嵌管线；不要改用 libmpv（GPL）。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；安装 GStreamer dev + 插件。
2. 建 `apps/native/yimi-music`。
3. 扫描 + `lofty` 标签 + SQLite schema/迁移 + 单测。
4. `playbin3` 播放 + 队列。
5. 媒体库 UI（歌曲/专辑/艺术家/搜索）。
6. 封面/Now Playing/位置记忆。
7. 播放列表 + MPRIS。
8. 性能/打包/文档。

## 10. 参考

- GStreamer `playbin3`：<https://gstreamer.freedesktop.org/documentation/playback/playbin3.html>
- `lofty`：<https://docs.rs/lofty>
- MPRIS 规范：<https://specifications.freedesktop.org/mpris-spec/latest/>
- SQLite FTS5：<https://www.sqlite.org/fts5.html>
- Elisa（仅 UX）：<https://apps.kde.org/elisa/>
