import { APP_META } from './appMeta';
import {
  cascadeRect,
  clampProportion,
  columnLayout,
  columnIndexOf,
  revealForWindow,
} from './geometry';
import { readTilingConfig } from './settings';
import { Z_FLOAT_MAX, Z_FLOAT_MIN, Z_TILE_MAX, Z_TILE_MIN } from './types';
import type { Column, WindowModel, WmAction, WmState, WorkArea } from './types';

/*
 * 窗口管理器的 reducer。
 *
 * 两条必须守住的规矩：
 *
 *  1. **保持纯净。** 不取随机值、不取时间戳——`main.tsx` 开着 StrictMode，
 *     reducer 会被双调用。所有 id 都从 state.seq / state.colSeq 派生。
 *
 *  2. **保持对象身份。** 未被改动的窗口必须保持同一个引用，否则
 *     `memo(WindowFrame)` 会失效、每次操作都重渲染所有窗口。所有 map/filter
 *     都只替换命中的那个对象。
 *
 * 关于 config：它放在 `WmState` 里（`SET_CONFIG` 改），而不是塞进每个动作的
 * 载荷。两个理由 —— 一是本文件与 `columnLayout()` 必须共用同一份宽度数学，
 * 载荷式会让两边各写一份然后漂移；二是 `useWmActions` memo 在 `[dispatch]` 上、
 * 命令对象的身份必须稳定（Dock 的 activate、Desktop 的处理器都依赖它），载荷
 * 里多一个 config 依赖就会把那个保证毁掉。
 */

export const initialWmState: WmState = {
  windows: [],
  columns: [],
  focusedId: null,
  scrollX: 0,
  config: readTilingConfig(),
  seq: 0,
  colSeq: 0,
};

/* ── z 分带 ────────────────────────────────────────────────────────────── */

const bandOf = (floating: boolean) =>
  floating ? { min: Z_FLOAT_MIN, max: Z_FLOAT_MAX } : { min: Z_TILE_MIN, max: Z_TILE_MAX };

/**
 * 把窗口提到它所在那条带的顶部，并让它获得焦点。
 *
 * 浮窗永远盖在平铺之上，所以两条带各自维护 z，不能共用一个全局计数器：
 * 共用的话，一次「抬平铺窗口」可能把它的 z 抬进浮窗带里去。
 */
function raise(state: WmState, id: string): WmState {
  const target = state.windows.find((w) => w.id === id);
  if (!target) return state;

  const { min, max } = bandOf(target.floating);
  const inBand = state.windows.filter((w) => w.floating === target.floating);
  const maxZ = inBand.reduce((m, w) => Math.max(m, w.z), min - 1);

  let windows = state.windows;
  let z = maxZ + 1;

  if (z > max) {
    // 带内重编号。注意只在**带内**排序重编号，避免把两条带的次序颠倒。
    const sorted = [...inBand].sort((a, b) => a.z - b.z);
    const renumbered = new Map(sorted.map((w, i) => [w.id, min + i]));
    z = min + sorted.length;
    windows = windows.map((w) => {
      const next = renumbered.get(w.id);
      return next === undefined ? w : { ...w, z: next };
    });
  }

  return {
    ...state,
    focusedId: id,
    windows: windows.map((w) => (w.id === id ? { ...w, z } : w)),
  };
}

/* ── 列操作 ────────────────────────────────────────────────────────────── */

/** 把窗口从它所在的列里摘掉；列因此变空就直接消失（不变量：每列至少一个窗口） */
function detach(columns: Column[], id: string): Column[] {
  const out: Column[] = [];
  for (const c of columns) {
    if (!c.windowIds.includes(id)) {
      out.push(c); // 未受影响的列保持同一引用
      continue;
    }
    const ids = c.windowIds.filter((w) => w !== id);
    if (ids.length > 0) out.push({ ...c, windowIds: ids });
  }
  return out;
}

const visibleIn = (c: Column, byId: Map<string, WindowModel>): string | null =>
  c.windowIds.find((id) => !byId.get(id)?.minimized) ?? null;

/**
 * 焦点回落：优先右邻列，其次左邻列，最后才轮到浮窗。
 *
 * 刻意**不**用「z 最高的可见窗口」：在条带模型里那会跳到条带另一端的浮窗上，
 * 顺带把视野滚到一个毫不相干的位置。z 只在浮窗之间比较。
 */
function neighbourFocus(
  columns: Column[],
  windows: WindowModel[],
  fromIndex: number,
): string | null {
  const byId = new Map(windows.map((w) => [w.id, w]));

  for (let i = fromIndex; i < columns.length; i += 1) {
    const id = visibleIn(columns[i], byId);
    if (id) return id;
  }
  for (let i = Math.min(fromIndex, columns.length) - 1; i >= 0; i -= 1) {
    const id = visibleIn(columns[i], byId);
    if (id) return id;
  }

  let best: WindowModel | null = null;
  for (const w of windows) {
    if (!w.floating || w.minimized) continue;
    if (!best || w.z > best.z) best = w;
  }
  return best ? best.id : null;
}

/** 条带顺序：列从左到右，列内自上而下，最后是浮窗（按 z）。 */
function stripOrder(state: WmState): string[] {
  const byId = new Map(state.windows.map((w) => [w.id, w]));
  const out: string[] = [];
  for (const c of state.columns) {
    for (const id of c.windowIds) {
      if (!byId.get(id)?.minimized) out.push(id);
    }
  }
  for (const w of [...state.windows].sort((a, b) => a.z - b.z)) {
    if (w.floating && !w.minimized) out.push(w.id);
  }
  return out;
}

/** 结构变化之后重新算滚动量：把焦点那一列滚进视野。 */
function settled(state: WmState, workArea: WorkArea): WmState {
  const layout = columnLayout(
    state.columns,
    state.windows,
    state.config,
    workArea,
    state.scrollX,
  );
  const scrollX = revealForWindow(layout, workArea, state.columns, state.focusedId);
  return scrollX === state.scrollX ? state : { ...state, scrollX };
}

const withColumns = (state: WmState, columns: Column[]): WmState => ({ ...state, columns });

/** 找到焦点所在的列下标；焦点是浮窗或没有焦点时返回 -1。 */
const focusedColumnIndex = (state: WmState): number =>
  columnIndexOf(state.columns, state.focusedId);

/* ── reducer ───────────────────────────────────────────────────────────── */

export function wmReducer(state: WmState, action: WmAction): WmState {
  switch (action.type) {
    case 'OPEN': {
      const meta = APP_META[action.appId];

      if (meta.singleInstance) {
        const existing = state.windows.find((w) => w.appId === action.appId);
        if (existing) {
          // 已存在则只聚焦（必要时从最小化恢复），target 与所在列都不动
          const windows = state.windows.map((w) =>
            w.id === existing.id ? { ...w, minimized: false } : w,
          );
          return settled(raise({ ...state, windows }, existing.id), action.workArea);
        }
      }

      const seq = state.seq + 1;
      const colSeq = state.colSeq + 1;
      const id = `${action.appId}-${seq}`;

      const created: WindowModel = {
        id,
        appId: action.appId,
        title: meta.title,
        z: 0, // raise() 会按带赋值
        minimized: false,
        floating: false,
        rect: null,
        target: action.target,
      };

      // 新窗口永远在条带末尾新开一列，符合 niri 的「新窗口出现在最右侧」
      const column: Column = {
        id: `col-${colSeq}`,
        proportion: state.config.defaultProportion,
        restoreProportion: null,
        windowIds: [id],
      };

      return settled(
        raise(
          {
            ...state,
            windows: [...state.windows, created],
            columns: [...state.columns, column],
            seq,
            colSeq,
          },
          id,
        ),
        action.workArea,
      );
    }

    case 'CLOSE': {
      const target = state.windows.find((w) => w.id === action.id);
      if (!target) return state;

      const fromIndex = columnIndexOf(state.columns, action.id);
      const windows = state.windows.filter((w) => w.id !== action.id);
      const columns = detach(state.columns, action.id);

      const focusedId =
        state.focusedId === action.id
          ? neighbourFocus(columns, windows, fromIndex < 0 ? 0 : fromIndex)
          : state.focusedId;

      return settled({ ...state, windows, columns, focusedId }, action.workArea);
    }

    case 'FOCUS': {
      const target = state.windows.find((w) => w.id === action.id);
      if (!target) return state;
      if (state.focusedId === action.id) return state;
      return settled(raise(state, action.id), action.workArea);
    }

    case 'MINIMIZE': {
      const target = state.windows.find((w) => w.id === action.id);
      if (!target || target.minimized) return state;
      const windows = state.windows.map((w) =>
        w.id === action.id ? { ...w, minimized: true } : w,
      );
      const focusedId =
        state.focusedId === action.id
          ? neighbourFocus(state.columns, windows, Math.max(0, focusedColumnIndex(state)))
          : state.focusedId;
      return settled({ ...state, windows, focusedId }, action.workArea);
    }

    case 'TOGGLE_MINIMIZE': {
      const target = state.windows.find((w) => w.id === action.id);
      if (!target) return state;
      const windows = state.windows.map((w) =>
        w.id === action.id ? { ...w, minimized: !w.minimized } : w,
      );
      if (target.minimized) {
        // 恢复：回到原来的槽位（列成员关系一直保留着）
        return settled(raise({ ...state, windows }, action.id), action.workArea);
      }
      const focusedId =
        state.focusedId === action.id
          ? neighbourFocus(state.columns, windows, Math.max(0, focusedColumnIndex(state)))
          : state.focusedId;
      return settled({ ...state, windows, focusedId }, action.workArea);
    }

    case 'MINIMIZE_ALL': {
      // 只翻转标志位，**不动**列成员关系 —— 否则「最小化全部」会摧毁整个排列
      return {
        ...state,
        windows: state.windows.map((w) => ({ ...w, minimized: true })),
        focusedId: null,
        scrollX: 0,
      };
    }

    case 'SET_TITLE': {
      const target = state.windows.find((w) => w.id === action.id);
      if (!target || target.title === action.title) return state;
      return {
        ...state,
        windows: state.windows.map((w) =>
          w.id === action.id ? { ...w, title: action.title } : w,
        ),
      };
    }

    case 'COMMIT_RECT': {
      // 只有浮窗会派发它
      return {
        ...state,
        windows: state.windows.map((w) =>
          w.id === action.id ? { ...w, rect: action.rect } : w,
        ),
      };
    }

    case 'CYCLE_FOCUS': {
      const order = stripOrder(state);
      if (order.length < 2) return state;
      const idx = order.indexOf(state.focusedId ?? '');
      const next = order[(idx + action.direction + order.length) % order.length];
      return settled(raise(state, next), action.workArea);
    }

    case 'FOCUS_COLUMN': {
      const columns = state.columns;
      if (columns.length === 0) return state;
      const current = focusedColumnIndex(state);
      // 焦点在浮窗上（或还没有焦点）时，从左端/右端开始
      let idx = current < 0 ? (action.direction > 0 ? -1 : columns.length) : current;
      const byId = new Map(state.windows.map((w) => [w.id, w]));

      // 跳过整列都被最小化的列：它们塌陷成 0 宽，聚焦过去什么都看不到
      for (let step = 0; step < columns.length; step += 1) {
        idx += action.direction;
        if (idx < 0 || idx >= columns.length) return state;
        const id = visibleIn(columns[idx], byId);
        if (id) return settled(raise(state, id), action.workArea);
      }
      return state;
    }

    case 'FOCUS_WINDOW_IN_COLUMN': {
      const idx = focusedColumnIndex(state);
      if (idx < 0) return state;
      const byId = new Map(state.windows.map((w) => [w.id, w]));
      const visible = state.columns[idx].windowIds.filter((id) => !byId.get(id)?.minimized);
      if (visible.length < 2) return state;
      const cur = visible.indexOf(state.focusedId ?? '');
      const next = visible[(cur + action.direction + visible.length) % visible.length];
      return raise(state, next);
    }

    case 'MOVE_COLUMN': {
      const idx = focusedColumnIndex(state);
      if (idx < 0) return state;
      const to = idx + action.direction;
      if (to < 0 || to >= state.columns.length) return state;
      const columns = [...state.columns];
      [columns[idx], columns[to]] = [columns[to], columns[idx]];
      // 移动后焦点列换了位置，需要重新揭示
      return settled(withColumns(state, columns), action.workArea);
    }

    case 'SET_COLUMN_WIDTH': {
      const idx = focusedColumnIndex(state);
      if (idx < 0) return state;
      const proportion = clampProportion(action.proportion, action.workArea);
      const column = state.columns[idx];
      if (column.proportion === proportion && column.restoreProportion === null) return state;
      const columns = state.columns.map((c, i) =>
        i === idx ? { ...c, proportion, restoreProportion: null } : c,
      );
      return settled(withColumns(state, columns), action.workArea);
    }

    case 'CYCLE_COLUMN_WIDTH': {
      const idx = focusedColumnIndex(state);
      if (idx < 0) return state;
      const column = state.columns[idx];

      /*
       * 这里现排一遍。config.presets 刻意保持用户输入的顺序（设置页把三个预设绑在
       * 固定的下标上，排序会让下标指错值），但循环本身必须是升序的才有意义。
       * 三个元素，随便排。
       */
      const presets = [...state.config.presets].sort((a, b) => a - b);

      let proportion: number;
      const exact = presets.findIndex((p) => Math.abs(p - column.proportion) < 1e-3);
      if (exact >= 0) {
        proportion = presets[(exact + action.direction + presets.length) % presets.length];
      } else {
        // 比例不在预设里（被 ± 微调过、或刚取消最大化）：往该方向最近的一个靠
        const up = presets.find((p) => p > column.proportion);
        const down = [...presets].reverse().find((p) => p < column.proportion);
        proportion =
          action.direction > 0
            ? (up ?? presets[presets.length - 1])
            : (down ?? presets[0]);
      }

      const columns = state.columns.map((c, i) =>
        i === idx
          ? { ...c, proportion: clampProportion(proportion, action.workArea), restoreProportion: null }
          : c,
      );
      return settled(withColumns(state, columns), action.workArea);
    }

    case 'NUDGE_COLUMN_WIDTH': {
      const idx = focusedColumnIndex(state);
      if (idx < 0) return state;
      const column = state.columns[idx];
      const proportion = clampProportion(
        column.proportion + action.direction * state.config.step,
        action.workArea,
      );
      if (proportion === column.proportion && column.restoreProportion === null) return state;
      const columns = state.columns.map((c, i) =>
        i === idx ? { ...c, proportion, restoreProportion: null } : c,
      );
      return settled(withColumns(state, columns), action.workArea);
    }

    case 'TOGGLE_COLUMN_MAXIMIZE': {
      const idx = focusedColumnIndex(state);
      if (idx < 0) return state;
      const column = state.columns[idx];
      const maximized = Math.abs(column.proportion - 1) < 1e-3;

      const columns = state.columns.map((c, i) => {
        if (i !== idx) return c;
        if (!maximized) return { ...c, proportion: 1, restoreProportion: c.proportion };

        /*
         * 还原。`restoreProportion` 可能本身就是 1 —— 用 Alt+= 一路推到顶的列
         * 比例就是 1，此时「最大化」记下的是 1，再取消就会还原成 1、看起来像
         * 卡住了（必须连按两次）。这种没意义的还原值一律回落到默认列宽。
         */
        const back = c.restoreProportion;
        const usable = back !== null && Math.abs(back - 1) >= 1e-3;
        return {
          ...c,
          proportion: usable ? back : state.config.defaultProportion,
          restoreProportion: null,
        };
      });
      return settled(withColumns(state, columns), action.workArea);
    }

    case 'CONSUME_WINDOW': {
      const idx = focusedColumnIndex(state);
      if (idx < 0 || state.focusedId === null) return state;
      const to = idx + action.direction;
      if (to < 0 || to >= state.columns.length) return state;
      const id = state.focusedId;

      const columns: Column[] = [];
      state.columns.forEach((c, i) => {
        if (i === idx) {
          // 源列少一个成员；空了就消失
          const ids = c.windowIds.filter((w) => w !== id);
          if (ids.length > 0) columns.push({ ...c, windowIds: ids });
          return;
        }
        columns.push(i === to ? { ...c, windowIds: [...c.windowIds, id] } : c);
      });

      // 焦点跟着被搬走的窗口，所以 rise 一下
      return settled(raise(withColumns(state, columns), id), action.workArea);
    }

    case 'EXPEL_WINDOW': {
      const idx = focusedColumnIndex(state);
      if (idx < 0 || state.focusedId === null) return state;
      const id = state.focusedId;
      const source = state.columns[idx];
      if (source.windowIds.length < 2) return state; // 单窗口的列没什么可拆的

      // 宽度对半分，总和守恒 —— 条带长度不变，视野不会莫名其妙地跳
      const half = clampProportion(source.proportion / 2, action.workArea);
      const keep: Column = { ...source, windowIds: source.windowIds.filter((w) => w !== id) };
      const born: Column = {
        id: `col-${state.colSeq + 1}`,
        proportion: half,
        restoreProportion: null,
        windowIds: [id],
      };

      const columns = [...state.columns];
      columns.splice(idx, 1, keep);
      columns.splice(action.direction > 0 ? idx + 1 : idx, 0, born);
      // direction > 0 时新列插在源列右边；< 0 时插在源列原位（源列右移）

      return settled(
        raise({ ...state, columns, colSeq: state.colSeq + 1 }, id),
        action.workArea,
      );
    }

    case 'TOGGLE_FLOATING': {
      const target = state.windows.find((w) => w.id === action.id);
      if (!target) return state;

      if (target.floating) {
        // 浮窗 → 平铺：在条带末尾新开一列。不记「原来在哪一列」—— 那一列可能早就没了
        const colSeq = state.colSeq + 1;
        const column: Column = {
          id: `col-${colSeq}`,
          proportion: state.config.defaultProportion,
          restoreProportion: null,
          windowIds: [action.id],
        };
        const windows = state.windows.map((w) =>
          w.id === action.id ? { ...w, floating: false, rect: null } : w,
        );
        return settled(
          raise({ ...state, windows, columns: [...state.columns, column], colSeq }, action.id),
          action.workArea,
        );
      }

      // 平铺 → 浮窗：给它一个初始 rect
      const index = state.windows.filter((w) => w.floating).length;
      const rect = cascadeRect(APP_META[target.appId].defaultSize, action.workArea, index);
      const windows = state.windows.map((w) =>
        w.id === action.id ? { ...w, floating: true, rect, minimized: false } : w,
      );
      const columns = detach(state.columns, action.id);
      return settled(raise({ ...state, windows, columns }, action.id), action.workArea);
    }

    case 'SCROLL_SET': {
      const layout = columnLayout(
        state.columns,
        state.windows,
        state.config,
        action.workArea,
        action.x,
      );
      // 存钳制后的值：原始滚轮增量可能把请求值推到很远的地方，存原值会让
      // 之后条带变长时视野莫名其妙地跳过去
      return layout.scrollX === state.scrollX ? state : { ...state, scrollX: layout.scrollX };
    }

    case 'SET_CONFIG': {
      // 只影响**新**列。已有列的比例原样留着 —— 新默认值不该把用户已经摆好的
      // 排列重排一遍，那太惊悚了。已存的 proportion 也不需要在这里钳制：
      // columnLayout 的宽度公式下限是 max(WINDOW_MIN_W, minFromApps)，比例再小
      // 也只是收敛到最小宽度，不会算出负宽度。
      return { ...state, config: action.config };
    }

    default:
      return state;
  }
}
