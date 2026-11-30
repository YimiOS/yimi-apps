import {
  IconAppCenter,
  IconColorPalette,
  IconColumnsStroked,
  IconExit,
  IconInfoCircle,
  IconMoon,
  IconSun,
  IconVolume2,
  IconWifi,
} from '@douyinfe/semi-icons';
import {
  Banner,
  Button,
  Descriptions,
  Input,
  InputNumber,
  Nav,
  Progress,
  Radio,
  RadioGroup,
  Slider,
  Switch,
  Tag,
  Typography,
} from '@douyinfe/semi-ui';
import { useCallback, useState } from 'react';
import type { ReactNode } from 'react';
import { useThemeContext } from '../../theme/context';
import { applyReduceMotion, readReduceMotion, systemPrefersReducedMotion } from '../../theme/motion';
import { ThemeMode } from '../../theme/useTheme';
import { WALLPAPER_LIST } from '../../theme/wallpaper';
import { useWmActions, useWmState } from '../../wm/context';
import { DEFAULT_TILING } from '../../wm/settings';
import type { TilingConfig } from '../../wm/types';
import './SettingsApp.css';

const { Text, Title } = Typography;

/*
 * 「设置」应用。
 *
 * 侧边栏用 Semi 的 Nav，正文是若干「一行一个设置项」的卡片。
 * 外观一节里的主题与壁纸直接写进 ThemeProvider，改完立刻反映到整个桌面。
 */

type Section = 'appearance' | 'windows' | 'network' | 'sound' | 'power' | 'about';

interface SectionMeta {
  key: Section;
  label: string;
  icon: ReactNode;
}

const SECTIONS: SectionMeta[] = [
  { key: 'appearance', label: '外观', icon: <IconColorPalette /> },
  { key: 'windows', label: '窗口管理', icon: <IconColumnsStroked /> },
  { key: 'network', label: '网络', icon: <IconWifi /> },
  { key: 'sound', label: '声音', icon: <IconVolume2 /> },
  { key: 'power', label: '电源', icon: <IconExit /> },
  { key: 'about', label: '关于', icon: <IconInfoCircle /> },
];

/** 百分比 ↔ 比例。Slider / InputNumber 都按整数百分比工作，配置里存 0–1 的比例。 */
const toPercent = (proportion: number) => Math.round(proportion * 100);
const fromPercent = (percent: number | string | undefined) =>
  (typeof percent === 'number' ? percent : 0) / 100;

const KEYBINDINGS: Array<[string, string]> = [
  ['Alt+H / Alt+L', '焦点移到左 / 右列'],
  ['Alt+J / Alt+K', '同一列内上 / 下切换窗口'],
  ['Alt+Shift+H / Alt+Shift+L', '把整列左 / 右移动'],
  ['Alt+R', '在预设列宽之间循环'],
  ['Alt+= / Alt+-', '列宽按步进增减'],
  ['Alt+, / Alt+.', '把窗口并进左邻列 / 从本列吐出到右侧'],
  ['Alt+F', '最大化 / 还原当前列'],
  ['Alt+Shift+Space', '平铺 ⇄ 浮窗'],
  ['Alt+W', '关闭当前窗口'],
  ['触控板横扫 / Shift+滚轮', '横向滚动整条窗口条带'],
  ['Alt+F1 或 Alt+O', '打开活动概览'],
];

/** 一行设置项：左侧标题 + 说明，右侧控件。 */
function Row({ title, description, children }: { title: string; description?: string; children: ReactNode }) {
  return (
    <div className="settings__row">
      <div className="settings__row-text">
        <Text strong>{title}</Text>
        {description ? (
          <Text type="tertiary" size="small" className="settings__row-desc">
            {description}
          </Text>
        ) : null}
      </div>
      <div className="settings__row-control">{children}</div>
    </div>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="settings__group">
      <Title heading={6} className="settings__group-title">
        {title}
      </Title>
      <div className="settings__card">{children}</div>
    </section>
  );
}

/** Slider 的值类型是 number | number[] | undefined，这里只关心单值场景。 */
const asNumber = (value: number | number[] | undefined) =>
  Array.isArray(value) ? (value[0] ?? 0) : (value ?? 0);

const WIFI_NETWORKS = [
  { name: 'Semi-Office-5G', signal: '强', connected: true },
  { name: 'Semi-Office', signal: '强', connected: false },
  { name: 'Neighbour_2.4G', signal: '中', connected: false },
  { name: 'Cafe_Guest', signal: '弱', connected: false },
];

export function SettingsApp() {
  const { theme, setTheme, wallpaper, setWallpaper } = useThemeContext();

  const [section, setSection] = useState<Section>('appearance');
  const [reduceMotion, setReduceMotionState] = useState(readReduceMotion);
  const [nightLight, setNightLight] = useState(false);
  const [deviceName, setDeviceName] = useState('ubuntu');

  const [wifi, setWifi] = useState(true);
  const [airplane, setAirplane] = useState(false);

  const [volume, setVolume] = useState(62);
  const [micVolume, setMicVolume] = useState(40);
  const [muted, setMuted] = useState(false);

  const [brightness, setBrightness] = useState(78);
  const [powerMode, setPowerMode] = useState('balanced');
  const [autoSuspend, setAutoSuspend] = useState('15');

  const onReduceMotionChange = useCallback((checked: boolean) => {
    setReduceMotionState(checked);
    applyReduceMotion(checked);
  }, []);

  const systemReduced = systemPrefersReducedMotion();

  /*
   * 平铺配置直接读写窗口管理器的 state（见 wm/context.ts 的 setConfig），
   * 不走本组件自己的 useState —— 「新开的窗口立刻用新的默认列宽」这件事必须
   * 由 reducer 那一份配置说了算，而且它还要落盘。
   */
  const { config } = useWmState();
  const wmActions = useWmActions();

  const patchConfig = useCallback(
    (patch: Partial<TilingConfig>) => {
      wmActions.setConfig({ ...config, ...patch });
    },
    [config, wmActions],
  );

  const setPreset = useCallback(
    (index: number, percent: number | string | undefined) => {
      if (typeof percent !== 'number' || !Number.isFinite(percent)) return;
      const presets = config.presets.map((p, i) => (i === index ? fromPercent(percent) : p));
      patchConfig({ presets });
    },
    [config.presets, patchConfig],
  );

  /*
   * 下面三个预设框是**非受控**的（defaultValue），只在挂载时读一次配置。
   * 原因：Semi 的 InputNumber 每敲一个字符就 onChange，如果让它受控于 config，
   * 输入「67」的中途会出现 6 → 被钳成 10 → 框里的文字被改掉、光标乱跳。
   * 非受控就不会有这个问题：显示始终是用户敲的内容，配置拿到的是最终值。
   * 代价是外部改配置（「恢复默认」）时框里不会跟着变，所以那里把 epoch 加一，
   * 用 key 让它们重挂一次。
   */
  const [presetEpoch, setPresetEpoch] = useState(0);
  const resetPresets = useCallback(() => {
    patchConfig({ presets: [...DEFAULT_TILING.presets] });
    setPresetEpoch((n) => n + 1);
  }, [patchConfig]);

  return (
    <div className="settings">
      <Nav
        className="settings__nav"
        mode="vertical"
        selectedKeys={[section]}
        onSelect={({ itemKey }) => setSection(String(itemKey) as Section)}
        items={SECTIONS.map((s) => ({ itemKey: s.key, text: s.label, icon: s.icon }))}
      />

      <div className="settings__content">
        {section === 'appearance' ? (
          <>
            <Group title="主题">
              <Row title="外观模式" description="深色模式下所有界面改用 Semi 的暗色 token">
                <RadioGroup
                  type="button"
                  buttonSize="middle"
                  value={theme}
                  onChange={(e) => setTheme(e.target.value as ThemeMode)}
                >
                  <Radio value={ThemeMode.Light}>
                    <span className="settings__inline">
                      <IconSun /> 浅色
                    </span>
                  </Radio>
                  <Radio value={ThemeMode.Dark}>
                    <span className="settings__inline">
                      <IconMoon /> 深色
                    </span>
                  </Radio>
                </RadioGroup>
              </Row>

              <Row title="壁纸" description="除「湖畔」为风景照片外，渐变均由 Semi 的色阶派生">
                <div className="settings__swatches">
                  {WALLPAPER_LIST.map((option) => (
                    <button
                      type="button"
                      key={option.id}
                      className={`settings__swatch wallpaper--${option.id}${
                        wallpaper === option.id ? ' settings__swatch--active' : ''
                      }`}
                      onClick={() => setWallpaper(option.id)}
                      aria-label={option.label}
                      title={option.label}
                    />
                  ))}
                </div>
              </Row>

              <Row title="夜间模式" description="降低屏幕色温，减少夜间蓝光">
                <Switch checked={nightLight} onChange={setNightLight} />
              </Row>
            </Group>

            <Group title="动效">
              <Row
                title="减少动效"
                description={
                  systemReduced
                    ? '系统已要求减少动效，此开关默认打开'
                    : '关闭窗口开合、吸附与概览的过渡动画'
                }
              >
                <Switch checked={reduceMotion} onChange={onReduceMotionChange} />
              </Row>
            </Group>

            <Banner
              type="info"
              fullMode={false}
              closeIcon={null}
              title="强调色沿用 Semi 默认蓝"
              description="本演示不覆盖 --semi-color-primary，Ubuntu 的观感来自顶栏、Dock、窗口与概览的布局和交互。"
            />
          </>
        ) : null}

        {section === 'windows' ? (
          <>
            <Group title="平铺布局">
              <Row
                title="默认列宽"
                description={`新开的窗口占工作区宽度的 ${toPercent(config.defaultProportion)}%`}
              >
                <Slider
                  className="settings__slider"
                  min={25}
                  max={100}
                  step={5}
                  value={toPercent(config.defaultProportion)}
                  onChange={(v) => patchConfig({ defaultProportion: fromPercent(asNumber(v)) })}
                />
              </Row>

              <Row title="预设列宽" description="Alt+R 在这几个宽度之间循环">
                <div className="settings__presets">
                  {config.presets.map((p, i) => (
                    <InputNumber
                      key={`${presetEpoch}-${i}`}
                      className="settings__preset"
                      defaultValue={toPercent(p)}
                      min={10}
                      max={100}
                      step={1}
                      suffix="%"
                      onChange={(v) => setPreset(i, v)}
                    />
                  ))}
                  <Button theme="borderless" onClick={resetPresets}>
                    恢复默认
                  </Button>
                </div>
              </Row>

              <Row
                title="列宽调整步进"
                description={`Alt+= / Alt+- 每次增减 ${toPercent(config.step)}%`}
              >
                <Slider
                  className="settings__slider"
                  min={5}
                  max={25}
                  step={1}
                  value={toPercent(config.step)}
                  onChange={(v) => patchConfig({ step: fromPercent(asNumber(v)) })}
                />
              </Row>

              <Row
                title="预览"
                description="按当前预设从左到右排开，放不下的部分需要横向滚动"
              >
                <div className="settings__tiling" aria-hidden="true">
                  {config.presets.map((p, i) => (
                    <span
                      key={`${presetEpoch}-${i}`}
                      className="settings__tiling-col"
                      style={{ flexBasis: `${p * 100}%` }}
                    />
                  ))}
                </div>
              </Row>
            </Group>

            <Group title="操作">
              <ul className="settings__keys">
                {KEYBINDINGS.map(([keys, what]) => (
                  <li key={keys} className="settings__key-row">
                    <code className="settings__key">{keys}</code>
                    <Text size="small">{what}</Text>
                  </li>
                ))}
              </ul>
            </Group>

            <Banner
              type="info"
              fullMode={false}
              closeIcon={null}
              title="这是 niri 的滚动平铺模型"
              description="窗口排成一条无限横向条带上的「列」，每列占工作区的一个比例。浮窗是例外，不是主模式。本演示只做单工作区，工作区切换未实现。"
            />
          </>
        ) : null}

        {section === 'network' ? (
          <>
            <Group title="连接">
              <Row title="Wi-Fi" description="已连接到 Semi-Office-5G">
                <Switch checked={wifi} onChange={setWifi} />
              </Row>
              <Row title="飞行模式" description="关闭全部无线连接">
                <Switch checked={airplane} onChange={setAirplane} />
              </Row>
              <Row title="有线连接" description="Ethernet · 1000 Mb/s">
                <Tag color="green" size="large">
                  已连接
                </Tag>
              </Row>
            </Group>

            <Group title="可用网络">
              {WIFI_NETWORKS.map((network) => (
                <div className="settings__row" key={network.name}>
                  <div className="settings__row-text">
                    <Text strong={network.connected}>{network.name}</Text>
                    <Text type="tertiary" size="small" className="settings__row-desc">
                      信号{network.signal}
                      {network.connected ? ' · 使用中' : ''}
                    </Text>
                  </div>
                  <div className="settings__row-control">
                    {network.connected ? (
                      <Tag color="blue">当前网络</Tag>
                    ) : (
                      <Button theme="borderless" type="primary" disabled={!wifi || airplane}>
                        连接
                      </Button>
                    )}
                  </div>
                </div>
              ))}
            </Group>
          </>
        ) : null}

        {section === 'sound' ? (
          <>
            <Group title="输出">
              <Row title="输出音量" description={`${muted ? 0 : volume}%`}>
                <Slider
                  className="settings__slider"
                  value={muted ? 0 : volume}
                  disabled={muted}
                  onChange={(v) => setVolume(asNumber(v))}
                />
              </Row>
              <Row title="静音">
                <Switch checked={muted} onChange={setMuted} />
              </Row>
              <Row title="输出设备" description="内置扬声器 · 立体声">
                <Text type="tertiary">默认</Text>
              </Row>
            </Group>

            <Group title="输入">
              <Row title="输入音量" description={`${micVolume}%`}>
                <Slider
                  className="settings__slider"
                  value={micVolume}
                  onChange={(v) => setMicVolume(asNumber(v))}
                />
              </Row>
              <Row title="输入设备" description="内置麦克风">
                <Text type="tertiary">默认</Text>
              </Row>
            </Group>
          </>
        ) : null}

        {section === 'power' ? (
          <>
            <Group title="电池">
              <Row title="电量" description="剩余约 4 小时 12 分钟">
                <div className="settings__battery">
                  <Progress percent={68} stroke="var(--semi-color-success)" showInfo={false} />
                  <Text strong>68%</Text>
                </div>
              </Row>
              <Row title="电源模式" description="影响处理器性能与风扇转速">
                <RadioGroup
                  type="button"
                  value={powerMode}
                  onChange={(e) => setPowerMode(String(e.target.value))}
                >
                  <Radio value="saver">节能</Radio>
                  <Radio value="balanced">平衡</Radio>
                  <Radio value="performance">性能</Radio>
                </RadioGroup>
              </Row>
            </Group>

            <Group title="屏幕">
              <Row title="亮度" description={`${brightness}%`}>
                <Slider
                  className="settings__slider"
                  value={brightness}
                  onChange={(v) => setBrightness(asNumber(v))}
                />
              </Row>
              <Row title="自动挂起" description="无操作一段时间后关闭屏幕">
                <RadioGroup
                  type="button"
                  value={autoSuspend}
                  onChange={(e) => setAutoSuspend(String(e.target.value))}
                >
                  <Radio value="5">5 分钟</Radio>
                  <Radio value="15">15 分钟</Radio>
                  <Radio value="30">30 分钟</Radio>
                  <Radio value="never">从不</Radio>
                </RadioGroup>
              </Row>
            </Group>
          </>
        ) : null}

        {section === 'about' ? (
          <>
            <Group title="设备">
              <Row title="设备名称" description="用于在局域网中标识这台电脑">
                <Input className="settings__input" value={deviceName} onChange={setDeviceName} />
              </Row>
            </Group>

            <Group title="系统信息">
              <Descriptions
                column={1}
                size="medium"
                align="left"
                className="settings__descriptions"
                data={[
                  { key: '操作系统', value: 'Ubuntu 24.04.1 LTS' },
                  { key: '桌面环境', value: 'Semi Desktop（演示）' },
                  { key: '设计系统', value: '@douyinfe/semi-ui 2.104.0' },
                  { key: '内核', value: 'Linux 6.8.0-45-generic' },
                  { key: '处理器', value: 'AMD Ryzen 7 7840U · 8 核 16 线程' },
                  { key: '内存', value: '16 GB LPDDR5' },
                  { key: '显卡', value: 'AMD Radeon 780M' },
                  { key: '磁盘', value: '512 GB NVMe SSD' },
                ]}
              />
            </Group>

            <div className="settings__actions">
              <Button icon={<IconAppCenter />} theme="borderless">
                查看更新
              </Button>
              <Button theme="borderless" type="danger">
                恢复默认设置
              </Button>
            </div>
          </>
        ) : null}
      </div>
    </div>
  );
}
