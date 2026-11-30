# Yimi Dictionary 开发计划

> 状态：计划，未开工
> 优先级：P4（已选，长尾）
> 推荐技术：**原生 GTK4 + 离线词典数据（Rust）**
> 目录：`apps/native/yimi-dictionary/`
> app_id：`yimi-dictionary`
> 依赖：`yimi-appkit`、`yimi-platform`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **GTK4** 做离线词典：搜索单词/汉字，显示释义/例句/词性，历史/生词本。数据用 **StarDict/dictd** 格式，由用户提供或随应用分发（必须先解决词典数据许可）。第一版不做在线翻译/发音/爬虫。

## 2. 目标与非目标

### 目标

- 搜索：英文单词/中文词/前缀/模糊（P1）。
- 释义：词性/多义项/例句/音标（数据有则显示）。
- 词典选择：英汉/汉英/英英（安装多个）。
- 历史；生词本/收藏。
- 离线可用；数据缺失时明确提示。
- 安装为 `/usr/local/bin/yimi-dictionary`；`.desktop`。

### 非目标（本阶段不做）

- 在线翻译/API（P2 可接 LibreTranslate/DeepL，但默认离线）。
- 发音/TTS（P1 可读本地音频）。
- 句子翻译/OCR/划词翻译（P2）。
- 词典编辑/制作工具。
- 与 KDE 词典集成。

## 3. 现状与复用

- 系统有 `dictd`/`sdcv` 可过渡（若安装）。
- 复用 `yimi-appkit`（窗口/主题/配置）、`yimi-platform`（XDG）。
- 数据格式：StarDict（`.ifo/.idx/.dict[.dz]`）优先；dictd（`.index/.dict`）P1。
- **数据许可**：不能直接捆绑版权词典；优先用自由词典（如 Wiktionary 导出、CC-CEDICT、WordNet），在“关于”里署名/遵守许可。

## 4. 技术方案

### 4.1 架构

```
main.rs
  └─ DictionaryWindow（AdwApplicationWindow）
      ├─ 搜索框
      ├─ 结果列表（词条/词典）
      ├─ 释义视图（HTML/文本）
      └─ 历史/生词本侧栏

dict-core（无 GTK）
  ├─ stardict.rs     .ifo/.idx/.dict 解析/索引
  ├─ dictd.rs        dictd 格式（P1）
  ├─ search.rs       精确/前缀/模糊
  ├─ render.rs       释义 → 安全 HTML/文本
  └─ store.rs        历史/生词本 JSON/SQLite
```

### 4.2 StarDict 解析

- `.ifo`：`bookname`、`wordcount`、`idxfilesize`、`sametypesequence`、`description`。
- `.idx`：单词 + 偏移 + 大小；排序；二分查找/前缀。
- `.dict`/`.dict.dz`：按偏移读取；`sametypesequence` 类型（m=纯文本、h=HTML、x= xdxf 等）。
- 索引：启动时加载 `.idx` 到内存（几 MB–几十 MB）；大词典按需 mmap。
- 多词典：按顺序查询，合并结果；显示来源。
- 编码：UTF-8；旧词典可能 GBK（P1 检测）。
- 压缩 `.dict.dz`：用 `flate2` 流式解压按块读取（需要索引偏移映射；P1）。

### 4.3 搜索/渲染

- 精确匹配 → 前缀 → 模糊（Levenshtein，P1）。
- 中文：按词/字；分词不做，直接前缀/包含。
- HTML 释义：`ammonia` 清洗后显示（只允许排版标签）；纯文本保留换行。
- 音标/音频：数据有则显示/播放（P1）。
- 链接：词条内跳转（`<a href="entry://...">`）→ 应用内导航。
- 历史：`~/.local/state/yimi/dictionary/history.json`；生词本 `wordbook.json`。

### 4.4 数据安装

- 词典目录：`~/.local/share/yimi/dictionary/dicts/<id>/`；系统 `/usr/share/yimi/dictionary/dicts/`。
- 安装：用户选择 StarDict 目录/压缩包 → 复制 → 校验 `.ifo/.idx/.dict` → 加入配置。
- 删除：只删用户目录；确认。
- 不自动下载版权词典；提供“获取自由词典”的说明/链接（P1）。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| `gtk4` 0.11.x | UI | MIT |
| `libadwaita` | 窗口 | MIT |
| `flate2` | `.dict.dz` | MIT/Apache |
| `ammonia` | HTML 清洗 | MIT |
| `serde`/`serde_json` | 历史/生词本 | MIT/Apache |
| `yimi-appkit`/`yimi-platform` | 骨架/XDG | MIT |

## 5. 功能范围

### MVP

- 加载 StarDict 词典；精确/前缀搜索；释义显示。
- 多词典合并/来源；历史。
- 词典安装/删除（用户目录）。
- `.desktop`。

### P1

- 模糊搜索；生词本；HTML 词条跳转；`.dict.dz`；音标/音频。
- dictd 格式；词典排序/启用。

### P2

- 在线翻译（可选）、划词翻译、TTS、词典制作工具。

## 6. 里程碑

### M0：解析/搜索（3–5 天）

- [ ] StarDict `.ifo/.idx/.dict` 解析 + 单测（fixture 词典）。
- [ ] 精确/前缀搜索；释义文本。
- **验收**：加载一个自由词典，搜索 100 个词正确。

### M1：UI/历史/多词典（3–5 天）

- [ ] 搜索框/结果/释义；历史。
- [ ] 多词典合并；安装/删除。
- **验收**：两个词典结果合并；安装后重启可用。

### M2：HTML/生词本/压缩（3–5 天）

- [ ] HTML 清洗/词条跳转；生词本。
- [ ] `.dict.dz`；模糊搜索。
- **验收**：HTML 词典无 XSS；压缩词典可查。

### M3：打磨/打包（2–3 天）

- [ ] `.desktop`/`--version`/性能。
- **验收**：用户用 Yimi Dictionary 替代 sdcv。

## 7. 测试计划

- 单元：`.ifo/.idx` 解析；偏移读取；前缀/模糊；HTML 清洗；历史/生词本 JSON。
- 集成：fixture 词典（含 HTML/压缩/多词典）；损坏文件。
- GUI：搜索/结果/跳转/安装。
- 性能：10 万词条加载/搜索；内存。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| 词典数据许可 | 只支持用户导入自由词典；关于页署名；不捆绑版权数据 |
| 格式差异/编码 | 先 StarDict UTF-8；GBK/dictd P1 |
| `.dict.dz` 偏移 | 流式解压/块索引；P1 |
| 大词典内存 | mmap/按需；限制索引 |
| HTML XSS | ammonia 清洗；测试 |
| 中文分词 | 不做；前缀/包含；P2 |

**备选**：如果 StarDict 解析成本高，先支持纯文本/JSON 词典格式；StarDict P1。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册；确认自由词典数据来源。
2. 建 `apps/native/yimi-dictionary` + `dict-core`。
3. StarDict 解析 + 搜索 + 单测。
4. UI/历史/多词典。
5. HTML/生词本/压缩。
6. `.desktop`/文档/许可说明。

## 10. 参考

- StarDict 格式：<https://github.com/huzheng001/stardict-3/blob/master/dict/doc/StarDictFileFormat>
- CC-CEDICT：<https://cc-cedict.org/>
- Wiktionary dumps：<https://dumps.wikimedia.org/>
- WordNet：<https://wordnet.princeton.edu/>
- `sdcv`（仅 UX）：<https://github.com/Dushistov/sdcv>
