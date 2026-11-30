import { Progress, Table, Tabs, Tag, Typography } from '@douyinfe/semi-ui';
import { useEffect, useMemo, useState } from 'react';
import { useCurrentWindow } from '../../wm/context';
import './MonitorApp.css';

const { Text, Title } = Typography;

/*
 * 系统监视器。
 *
 * 数据全是伪造的，但刷新节奏是真的：窗口失去焦点就停掉定时器 —— 桌面上同时
 * 开着六个应用时，一个「看不见的监视器」不该继续烧 CPU。
 *
 * 采样值与折线历史放在同一个 state 对象里，一次 updater 就全部推进，
 * 这样既不需要在 updater 里做副作用（StrictMode 会双调用），也不会出现
 * 折线和数字对不上的一帧。
 */

const CORES = 8;
const MEM_TOTAL = 16; // GB
const SWAP_TOTAL = 4; // GB
const HISTORY_LEN = 60;
const INTERVAL_MS = 1500;

interface Proc {
  pid: number;
  name: string;
  user: string;
  cpu: number;
  memMB: number;
  state: string;
}

interface Sample {
  cpu: number;
  cores: number[];
  memUsed: number;
  swapUsed: number;
  netDown: number;
  netUp: number;
  procs: Proc[];
}

interface MonitorState {
  sample: Sample;
  /** CPU 占用历史，用于折线图 */
  history: number[];
}

const PROC_SEED: Array<Pick<Proc, 'pid' | 'name' | 'user' | 'state'>> = [
  { pid: 1204, name: 'gnome-shell', user: 'yuany', state: '运行' },
  { pid: 1388, name: 'Xorg', user: 'root', state: '睡眠' },
  { pid: 2210, name: 'firefox', user: 'yuany', state: '运行' },
  { pid: 3391, name: 'node', user: 'yuany', state: '运行' },
  { pid: 3417, name: 'vite', user: 'yuany', state: '睡眠' },
  { pid: 1502, name: 'pipewire', user: 'yuany', state: '睡眠' },
  { pid: 986, name: 'systemd-journald', user: 'root', state: '睡眠' },
  { pid: 1176, name: 'NetworkManager', user: 'root', state: '睡眠' },
  { pid: 4021, name: 'code', user: 'yuany', state: '运行' },
  { pid: 2088, name: 'gnome-terminal-', user: 'yuany', state: '睡眠' },
  { pid: 3312, name: 'tracker-miner-f', user: 'yuany', state: '空闲' },
  { pid: 744, name: 'snapd', user: 'root', state: '睡眠' },
];

const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));

/** 围绕当前值小幅游走，比纯随机更像真实曲线。 */
const drift = (value: number, delta: number, min: number, max: number) =>
  clamp(value + (Math.random() - 0.5) * delta, min, max);

function makeSample(prev: Sample | null): Sample {
  const cpu = prev ? drift(prev.cpu, 22, 4, 96) : 24;
  const cores = Array.from({ length: CORES }, (_, i) =>
    prev ? drift(prev.cores[i], 58, 0, 100) : drift(cpu, 40, 0, 100),
  );
  const memUsed = prev ? drift(prev.memUsed, 0.5, 4.2, 13.5) : 6.8;
  const swapUsed = prev ? drift(prev.swapUsed, 0.16, 0.05, 2.4) : 0.62;
  // 网络是突发性的：偶尔给一个尖峰，其余时间低位游走
  const spike = Math.random() < 0.12;
  const netDown = prev ? drift(prev.netDown, spike ? 9 : 1.1, 0.02, 24) : 2.4;
  const netUp = prev ? drift(prev.netUp, 0.8, 0.01, 8) : 0.6;

  const procs = PROC_SEED.map((seed, i) => {
    const previous = prev?.procs[i];
    return {
      ...seed,
      cpu: previous ? drift(previous.cpu, 5.5, 0, cpu * 1.4 + 6) : drift(4, 8, 0, 20),
      memMB: previous
        ? clamp(drift(previous.memMB, 24, 18, 3200), 18, 3200)
        : clamp(Math.random() * 620 + 24, 18, 3200),
    };
  });

  return { cpu, cores, memUsed, swapUsed, netDown, netUp, procs };
}

function initialState(): MonitorState {
  const sample = makeSample(null);
  return {
    sample,
    history: Array.from({ length: HISTORY_LEN }, (_, i) =>
      i === HISTORY_LEN - 1 ? sample.cpu : drift(20, 16, 4, 60),
    ),
  };
}

/** 负载越高越红：颜色只用 Semi 的语义 token。 */
function loadColor(percent: number): string {
  if (percent >= 85) return 'var(--semi-color-danger)';
  if (percent >= 60) return 'var(--semi-color-warning)';
  return 'var(--semi-color-success)';
}

function Sparkline({ values }: { values: number[] }) {
  const width = 100;
  const height = 28;
  // 保底刻度，避免整体空闲时曲线被放大成剧烈抖动
  const max = Math.max(40, ...values);
  const step = width / Math.max(1, values.length - 1);
  const coords = values.map((v, i) => [i * step, height - (v / max) * height] as const);
  const line = coords.map(([x, y]) => `${x.toFixed(2)},${y.toFixed(2)}`).join(' ');
  const area = `0,${height} ${line} ${width},${height}`;

  return (
    <svg
      className="monitor__spark"
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <polygon className="monitor__spark-area" points={area} />
      <polyline className="monitor__spark-line" points={line} />
    </svg>
  );
}

interface Mount {
  device: string;
  mount: string;
  type: string;
  used: number;
  total: number;
}

const MOUNTS: Mount[] = [
  { device: '/dev/nvme0n1p2', mount: '/', type: 'ext4', used: 86.4, total: 234 },
  { device: '/dev/nvme0n1p3', mount: '/home', type: 'ext4', used: 178.2, total: 240 },
  { device: '/dev/nvme0n1p1', mount: '/boot/efi', type: 'vfat', used: 0.4, total: 0.5 },
  { device: 'tmpfs', mount: '/run', type: 'tmpfs', used: 1.2, total: 8 },
  { device: '/dev/loop4', mount: '/snap/core22/1122', type: 'squashfs', used: 0.07, total: 0.07 },
];

const TAB_LIST = [
  { itemKey: 'processes', tab: '进程' },
  { itemKey: 'resources', tab: '资源' },
  { itemKey: 'filesystem', tab: '文件系统' },
];

export function MonitorApp() {
  const { isFocused } = useCurrentWindow();
  const [tab, setTab] = useState('processes');
  const [state, setState] = useState<MonitorState>(initialState);

  useEffect(() => {
    // 失焦即停：这是「系统监视器」应有的自觉
    if (!isFocused) return;
    const id = window.setInterval(() => {
      setState((prev) => {
        const sample = makeSample(prev.sample);
        return { sample, history: [...prev.history.slice(1), sample.cpu] };
      });
    }, INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [isFocused]);

  const { sample, history } = state;

  const procColumns = useMemo(
    () => [
      { title: '进程名称', dataIndex: 'name', ellipsis: true },
      { title: 'PID', dataIndex: 'pid', width: 80 },
      { title: '用户', dataIndex: 'user', width: 90 },
      {
        title: 'CPU',
        dataIndex: 'cpu',
        width: 110,
        sorter: (a?: Proc, b?: Proc) => (a?.cpu ?? 0) - (b?.cpu ?? 0),
        render: (_: unknown, record: Proc) => `${record.cpu.toFixed(1)}%`,
      },
      {
        title: '内存',
        dataIndex: 'memMB',
        width: 120,
        sorter: (a?: Proc, b?: Proc) => (a?.memMB ?? 0) - (b?.memMB ?? 0),
        render: (_: unknown, record: Proc) => `${record.memMB.toFixed(1)} MB`,
      },
      {
        title: '状态',
        dataIndex: 'state',
        width: 96,
        render: (value: string) => (
          <Tag size="small" color={value === '运行' ? 'green' : value === '空闲' ? 'blue' : 'grey'}>
            {value}
          </Tag>
        ),
      },
    ],
    [],
  );

  const mountColumns = useMemo(
    () => [
      { title: '设备', dataIndex: 'device', ellipsis: true },
      { title: '挂载点', dataIndex: 'mount', ellipsis: true },
      { title: '类型', dataIndex: 'type', width: 110 },
      {
        title: '已用 / 总量',
        dataIndex: 'used',
        width: 190,
        render: (_: unknown, record: Mount) => `${record.used.toFixed(1)} GB / ${record.total} GB`,
      },
      {
        title: '使用率',
        dataIndex: 'percent',
        width: 180,
        render: (_: unknown, record: Mount) => {
          const percent = Math.round((record.used / record.total) * 100);
          return (
            <Progress
              percent={percent}
              showInfo
              size="small"
              stroke={loadColor(percent)}
              format={(p) => `${p}%`}
            />
          );
        },
      },
    ],
    [],
  );

  const memPercent = Math.round((sample.memUsed / MEM_TOTAL) * 100);
  const swapPercent = Math.round((sample.swapUsed / SWAP_TOTAL) * 100);

  return (
    <div className="monitor">
      <Tabs
        className="monitor__tabs"
        type="button"
        size="small"
        tabList={TAB_LIST}
        activeKey={tab}
        onChange={(key) => setTab(String(key))}
        // 正文自己渲染，不经过 Semi 的 pane 容器（与「文本编辑器」同一套做法）
        contentStyle={{ display: 'none' }}
      />

      <div className="monitor__body">
        {tab === 'processes' ? (
          <Table
            columns={procColumns}
            dataSource={sample.procs}
            pagination={false}
            size="small"
            rowKey="pid"
            className="monitor__table"
            onRow={(record) => ({
              // 让正在吃 CPU 的进程显眼一点，方便一眼扫到
              className: (record?.cpu ?? 0) > 30 ? 'monitor__row--hot' : '',
            })}
          />
        ) : null}

        {tab === 'resources' ? (
          <div className="monitor__grid">
            <section className="monitor__card monitor__card--wide">
              <header className="monitor__card-head">
                <Title heading={6} className="monitor__card-title">
                  处理器
                </Title>
                <Text type="tertiary" size="small">
                  AMD Ryzen 7 7840U · {CORES} 核
                </Text>
              </header>
              <div className="monitor__big">
                <span className="monitor__big-value" style={{ color: loadColor(sample.cpu) }}>
                  {sample.cpu.toFixed(1)}
                  <span className="monitor__big-unit">%</span>
                </span>
                <Sparkline values={history} />
              </div>
              <div className="monitor__cores">
                {sample.cores.map((load, i) => (
                  <div className="monitor__core" key={i}>
                    <Text size="small" type="tertiary">
                      CPU {i}
                    </Text>
                    <Progress
                      percent={Math.round(load)}
                      showInfo={false}
                      size="small"
                      stroke={loadColor(load)}
                    />
                    <Text size="small" type="tertiary">
                      {Math.round(load)}%
                    </Text>
                  </div>
                ))}
              </div>
            </section>

            <section className="monitor__card">
              <header className="monitor__card-head">
                <Title heading={6} className="monitor__card-title">
                  内存
                </Title>
                <Text type="tertiary" size="small">
                  {sample.memUsed.toFixed(1)} GB / {MEM_TOTAL} GB
                </Text>
              </header>
              <Progress percent={memPercent} showInfo={false} stroke={loadColor(memPercent)} />
              <dl className="monitor__stats">
                <div className="monitor__stat">
                  <dt>已用</dt>
                  <dd>{sample.memUsed.toFixed(2)} GB</dd>
                </div>
                <div className="monitor__stat">
                  <dt>缓存</dt>
                  <dd>{(MEM_TOTAL - sample.memUsed - 2.1).toFixed(2)} GB</dd>
                </div>
                <div className="monitor__stat">
                  <dt>可用</dt>
                  <dd>2.10 GB</dd>
                </div>
                <div className="monitor__stat">
                  <dt>交换分区</dt>
                  <dd>
                    {sample.swapUsed.toFixed(2)} GB / {SWAP_TOTAL} GB（{swapPercent}%）
                  </dd>
                </div>
              </dl>
            </section>

            <section className="monitor__card">
              <header className="monitor__card-head">
                <Title heading={6} className="monitor__card-title">
                  网络
                </Title>
                <Text type="tertiary" size="small">
                  Wi-Fi · Semi-Office-5G
                </Text>
              </header>
              <dl className="monitor__stats">
                <div className="monitor__stat">
                  <dt>下行</dt>
                  <dd>{sample.netDown.toFixed(2)} MB/s</dd>
                </div>
                <div className="monitor__stat">
                  <dt>上行</dt>
                  <dd>{sample.netUp.toFixed(2)} MB/s</dd>
                </div>
                <div className="monitor__stat">
                  <dt>本机地址</dt>
                  <dd>192.168.1.42</dd>
                </div>
                <div className="monitor__stat">
                  <dt>已接收</dt>
                  <dd>12.4 GB</dd>
                </div>
              </dl>
            </section>
          </div>
        ) : null}

        {tab === 'filesystem' ? (
          <Table
            columns={mountColumns}
            dataSource={MOUNTS}
            pagination={false}
            size="small"
            rowKey="device"
            className="monitor__table"
          />
        ) : null}
      </div>

      <div className="monitor__statusbar">
        <Text size="small" type="tertiary">
          每 {INTERVAL_MS / 1000} 秒刷新一次
          {isFocused ? '' : '（窗口未聚焦，已暂停）'}
        </Text>
      </div>
    </div>
  );
}
