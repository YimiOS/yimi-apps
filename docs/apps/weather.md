# Yimi Weather 开发计划

> **2026-11-29**：Tauri 应用 UI 从 Semi 改为 **TDesign**（`tdesign-react` / `tdesign-icons-react`）；本文中的 Semi 组件名按 TDesign 对应组件理解。
>
> 状态：计划，未开工
> 优先级：P3 / Wave 3
> 推荐技术：**Tauri 2 + Open-Meteo（Rust 后端代理/缓存）**
> 目录：`apps/weather/`
> app_id：`yimi-weather`（Tauri identifier `dev.yimi.weather`）
> 依赖：Tauri 2、React/Semi、`reqwest`
> 关联：[总计划](../native-apps-plan.md) · [应用分册索引](README.md) · [CLAUDE.md](../../CLAUDE.md)

## 1. 结论

用 **Tauri** 做天气应用：当前天气、逐小时、7 天预报、多地点、单位切换。数据用 **Open-Meteo**（无需 API key，适合开源桌面应用），地理编码用 Open-Meteo Geocoding；Rust 后端负责请求/缓存，避免前端 CORS 和 key 泄漏。

天气是内容型 UI，Tauri 的 WebView 足够；不需要原生。

## 2. 目标与非目标

### 目标

- 当前天气：温度/体感/天气/湿度/风/气压/日出日落。
- 逐小时（24–48h）；7 天预报（最高/最低/降水/风）。
- 地点：搜索城市/邮编；多地点；当前地点。
- 单位：°C/°F、km/h/mph、mm/in。
- 自动刷新/手动刷新；离线缓存（显示上次数据 + 时间）。
- 安装为 `/usr/local/bin/yimi-weather`；`.desktop`。

### 非目标（本阶段不做）

- 雷达图/卫星云图/地图。
- 灾害预警推送（P2，按 provider 支持）。
- 历史天气/气候分析。
- 账号/付费 API/广告。
- 与 KDE 天气组件集成。

## 3. 现状与复用

- 系统没有 Yimi 天气应用；网页/手机可过渡。
- 复用 `yimi-platform`（XDG/缓存）；Tauri 前端 Semi。
- 不依赖 KDE Plasma 天气引擎。

## 4. 技术方案

### 4.1 架构

```
apps/weather/src/             React + Semi
  App.tsx                     当前/小时/7 天/地点
  locations/                  搜索/管理
  api.ts                      invoke 封装

apps/weather/src-tauri/       Tauri 2
  lib.rs                      fetch_weather/fetch_geocode/recent
  cache.rs                    磁盘缓存（JSON + 时间）
  providers/open_meteo.rs     请求/解析
```

### 4.2 API

- Open-Meteo：
  - `https://api.open-meteo.com/v1/forecast?latitude=..&longitude=..&current=..&hourly=..&daily=..&timezone=auto`
  - 字段：`temperature_2m`、`apparent_temperature`、`relative_humidity_2m`、`weather_code`、`wind_speed_10m`、`surface_pressure`、`sunrise`、`sunset`、`precipitation_probability`。
- Geocoding：
  - `https://geocoding-api.open-meteo.com/v1/search?name=..&count=10&language=zh`
- 请求在 Rust 侧（`reqwest` + rustls）；超时/重试/错误分类。
- 缓存：`~/.cache/yimi/weather/<lat>_<lon>.json` + `fetched_at`；离线显示缓存 + “数据时间”。
- 刷新：打开时刷新；手动；每 10/30/60 分钟（可配）；窗口隐藏暂停（P1）。
- 速率限制：Open-Meteo 免费额度；不要高频轮询；多地点串行。

### 4.3 天气代码/图标

- WMO weather code → 中文描述 + 图标（内置映射表）；昼夜图标。
- 图标用 SVG/内置资源；不依赖远程图片。
- 单位转换在前端或 Rust 统一；默认 °C/km/h（中文用户）。
- 时间：API `timezone=auto`；显示当地时间；日出日落。

### 4.4 UI

- 顶部：地点切换/搜索/刷新/设置。
- 当前：大温度、天气图标/描述、体感、湿度/风/气压、日出日落。
- 逐小时：横向滚动卡片（时间/图标/温度/降水）。
- 7 天：列表/柱状（最高/最低/降水概率）。
- 地点管理：搜索/添加/删除/排序；当前地点。
- 空状态/错误/离线提示；深色主题。

### 4.5 依赖

| 依赖 | 用途 | 许可 |
| --- | --- | --- |
| Tauri 2 | 应用壳 | MIT/Apache |
| React 19 + Semi 2.104.0 | UI | MIT |
| `reqwest`（rustls） | HTTP | MIT/Apache |
| `serde`/`serde_json` | API/缓存 | MIT/Apache |
| `chrono`/`chrono-tz` | 时间 | MIT/Apache |

数据许可：Open-Meteo 数据来源（ECMWF/DWD 等）需在“关于”里署名；遵守其 attribution 要求。

## 5. 功能范围

### MVP

- 当前/逐小时/7 天；地点搜索/切换；单位；刷新。
- 缓存/离线提示；错误态。
- `.desktop`。

### P1

- 多地点管理；自动刷新间隔；窗口隐藏暂停。
- 天气预警（provider 支持时）；日出日落/月相。
- 托盘/面板小组件（P2）。

### P2

- 雷达/地图；历史；推送通知；桌面小组件。

## 6. 里程碑

### M0：API/当前天气（2–3 天）

- [ ] Rust 请求 Open-Meteo + 解析；缓存。
- [ ] 当前天气 UI；地点搜索。
- **验收**：显示本地天气；断网显示缓存/错误。

### M1：小时/7 天/单位（3–5 天）

- [ ] 逐小时/7 天；单位切换；图标映射。
- [ ] 刷新/错误/空态。
- **验收**：数据与网页一致；单位切换正确。

### M2：多地点/缓存/设置（3–5 天）

- [ ] 多地点/排序；自动刷新；设置。
- [ ] 离线/数据时间；关于/署名。
- **验收**：3 个地点切换；重启保留；离线可用。

### M3：打磨/打包（2–3 天）

- [ ] 性能：启动/请求/缓存。
- [ ] `.desktop`/`--version`/文档。
- **验收**：用户用 Yimi Weather 替代网页天气。

## 7. 测试计划

- 单元：API 响应解析（fixture）；单位转换；WMO 代码映射；缓存 key/过期；地理编码。
- 集成：真实 API（限流）；断网；错误 JSON；超时。
- GUI：地点搜索/切换/单位/刷新/离线。
- 性能：启动、请求延迟、缓存命中。

## 8. 风险与备选

| 风险 | 缓解 |
| --- | --- |
| API 限流/不可用 | 缓存/退避；可换 provider（抽象） |
| 数据许可/署名 | 关于页署名；遵守条款 |
| 地点隐私 | 只存坐标/城市；不传账号 |
| 网络错误 | 缓存 + 明确提示；不空白 |
| 图标/天气代码 | 内置映射；测试 |
| Tauri 包体 | 低频应用，可接受 |

**备选**：如果 Open-Meteo 不可用，抽象 `WeatherProvider`，换 wttr.in/自建 API；前端不变。

## 9. 开工清单

1. 读 `CLAUDE.md`、总计划、本分册。
2. 建 `apps/weather` Tauri 骨架。
3. Rust Open-Meteo 请求/解析/缓存 + 单测。
4. 当前天气/地点搜索。
5. 小时/7 天/单位。
6. 多地点/设置/离线。
7. `.desktop`/署名/文档。

## 10. 参考

- Open-Meteo：<https://open-meteo.com/>
- Open-Meteo Geocoding：<https://open-meteo.com/en/docs/geocoding-api>
- WMO weather codes：<https://open-meteo.com/en/docs>
- Tauri HTTP：<https://v2.tauri.app/plugin/http-client/>
