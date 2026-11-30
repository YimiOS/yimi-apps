import type { TilingConfig } from './types';

/*
 * 平铺布局的持久化配置。
 *
 * 范式照抄 theme/motion.ts：一个不依赖 React 的模块，模块级缓存 + 一个带前缀的
 * localStorage key + 「读 / 写」一对函数。这样 reducer 和选择器都能读到同一份
 * 值，而「减少动效」已经证明这套写法在本项目里是可行的。
 *
 * 唯一与 motion.ts 不同的一点：那边把状态留在模块里、组件各持一份 useState；
 * 这边把 config 放进 `WmState`（通过 SET_CONFIG 改）。原因是 reducer 和
 * `columnLayout()` 必须用同一份宽度数学，而且 `useWmActions` 现在 memo 在
 * `[dispatch]` 上、命令对象的身份必须稳定 —— 把 config 塞进动作载荷会同时破坏
 * 这两件事。持久化仍然走这里，React 层只是顺带拿它当 useReducer 的初始值。
 */

const STORAGE_KEY = 'semi-desktop-tiling';

/** niri 的默认值：间距 16、预设 1/3 · 1/2 · 2/3、步进 10%。 */
export const DEFAULT_TILING: TilingConfig = {
  gap: 16,
  defaultProportion: 0.5,
  presets: [1 / 3, 1 / 2, 2 / 3],
  step: 0.1,
};

let cached: TilingConfig | null = null;

/** 把任意来源的值收敛成合法的 TilingConfig，坏字段逐个回落到默认值。 */
function sanitize(raw: unknown): TilingConfig {
  if (!raw || typeof raw !== 'object') return { ...DEFAULT_TILING };
  const o = raw as Partial<TilingConfig>;

  const num = (v: unknown, fallback: number, lo: number, hi: number): number =>
    typeof v === 'number' && Number.isFinite(v) ? Math.min(Math.max(v, lo), hi) : fallback;

  /*
   * 刻意**不排序**。设置页把三个预设分别绑在下标 0/1/2 上，写入时也会重新排序；
   * 如果这里再排一次，用户改完第二个框，数组顺序一变，第三个框对应的值就换人了。
   * 需要升序的地方（CYCLE_COLUMN_WIDTH 挑「下一个更大的预设」）自己现排，
   * 三个元素的排序不值得用一份全局顺序去换。
   */
  const presets =
    Array.isArray(o.presets) && o.presets.length > 0
      ? o.presets
          .filter((p): p is number => typeof p === 'number' && Number.isFinite(p))
          .map((p) => Math.min(Math.max(p, 0.1), 1))
      : [...DEFAULT_TILING.presets];

  return {
    gap: num(o.gap, DEFAULT_TILING.gap, 0, 64),
    // 下面两个区间与设置页的 Slider 范围特意保持一致（25%–100% / 5%–25%）：
    // 两边各写一个范围，早晚会出现「滑杆拉到底了，值和存储的却对不上」
    defaultProportion: num(o.defaultProportion, DEFAULT_TILING.defaultProportion, 0.25, 1),
    presets: presets.length > 0 ? presets : [...DEFAULT_TILING.presets],
    step: num(o.step, DEFAULT_TILING.step, 0.05, 0.25),
  };
}

function readRaw(): unknown {
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    return saved === null ? null : JSON.parse(saved);
  } catch {
    // 存的内容坏了就当没存过，不要让一个坏字符串把整个桌面卡住
    return null;
  }
}

export function readTilingConfig(): TilingConfig {
  if (cached) return cached;
  cached = sanitize(readRaw());
  return cached;
}

/**
 * 规范化后落盘，并**返回规范化的值**。
 *
 * 调用方必须把返回值交给 reducer，而不是原始入参：否则 state 里存的是用户刚敲
 * 进去的原始输入（可能越界、可能不是数字），而下次冷启动读回来的却是规范化过的，
 * 同一个配置在两次启动里表现不同。
 */
export function writeTilingConfig(config: TilingConfig): TilingConfig {
  const normalized = sanitize(config);
  cached = normalized;
  window.localStorage.setItem(STORAGE_KEY, JSON.stringify(normalized));
  return normalized;
}
