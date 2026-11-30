import { APP_META } from './appMeta';
import type { Column, Rect, ResizeDir, Size, TilingConfig, WindowModel, WorkArea } from './types';

/*
 * 几何。分两类：
 *
 *  1. **平铺**（niri 滚动平铺）—— `columnLayout()` 是唯一一份宽度数学，reducer
 *     和渲染层共用，避免两边各写一份然后慢慢漂移。
 *  2. **浮窗** —— `clampMove` / `resizeRect` / `cascadeRect`，只有浮窗用得上。
 */

/** 顶栏高度。与 index.css 的 `--dsk-topbar-h` 互为镜像，改一处必须改另一处。 */
export const TOP_BAR_H = 32;
/** 左侧 Dock 宽度。与 index.css 的 `--dsk-dock-w` 互为镜像。 */
export const DOCK_W = 72;
/** 窗口最小尺寸 */
export const WINDOW_MIN_W = 320;
export const WINDOW_MIN_H = 220;
/** 拖拽浮窗时至少留在桌面内的宽度，保证标题栏始终抓得回来 */
export const EDGE_KEEP = 72;
/** 标题栏下沿至少要保留的可见高度 */
export const TITLEBAR_KEEP = 40;

/** 桌面可用区域＝视口扣除顶栏与 Dock。 */
export function workAreaFromViewport(vw: number, vh: number): WorkArea {
  const w = Math.max(WINDOW_MIN_W, vw - DOCK_W);
  const h = Math.max(WINDOW_MIN_H, vh - TOP_BAR_H);
  return { x: DOCK_W, y: TOP_BAR_H, w, h };
}

/* ── 平铺 ──────────────────────────────────────────────────────────────── */

/**
 * 把比例钳到可用区间。
 *
 * 下界不是随便定的：`columnLayout` 里一列的宽度是 `proportion * (area.w - gap) - gap`，
 * 比例太小时这个值会变成负数。下界取「让宽度刚好为 0」的那个比例。
 * 上界取 1 —— 再宽也只是徒增滚动距离，而 1 正好就是「最大化列」。
 */
export function clampProportion(proportion: number, area: WorkArea): number {
  const avail = Math.max(1, area.w - PROPORTION_BASE_GAP);
  const min = PROPORTION_BASE_GAP / avail;
  if (!Number.isFinite(proportion)) return 0.5;
  return Math.min(Math.max(proportion, min), 1);
}

/*
 * `clampProportion` 需要一个 gap 才能算下界，但 gap 在 config 里。为避免把
 * config 一路传进来，这里用 niri 的默认间距作为基准 —— 它只影响「最小能到多小」
 * 这个极端情况的钳制点，不影响正常取值。
 */
const PROPORTION_BASE_GAP = 16;

/** 一条列在条带里的水平槽位（坐标相对工作区左边缘，即滚动量为 0 时的位置）。 */
export interface ColumnSlot {
  columnId: string;
  /** 相对工作区左边缘的偏移 */
  left: number;
  /** 窗口实际宽度 */
  w: number;
  /**
   * 该列是否「塌陷」——列内窗口全部最小化。
   * 塌陷的列不占宽度、不留空档，但保留 proportion 和成员顺序，恢复时回到原位。
   */
  collapsed: boolean;
}

export interface LayoutResult {
  /**
   * windowId → 该窗口最终的 rect。**每个平铺窗口都在这里，包括被最小化的** ——
   * 见 columnLayout 里关于最小化成员位置的说明。
   */
  rects: Map<string, Rect>;
  slots: ColumnSlot[];
  /** 条带内容总宽 */
  contentW: number;
  maxScroll: number;
  /** 钳制后的**生效**滚动量。调用方用这个值，不要用请求值 */
  scrollX: number;
}

/** 定位某个窗口在哪一列。找不到返回 -1。 */
export function columnIndexOf(columns: Column[], windowId: string | null): number {
  if (!windowId) return -1;
  return columns.findIndex((c) => c.windowIds.includes(windowId));
}

/**
 * 条带布局。
 *
 * 宽度数学（`g = config.gap`，`avail = area.w - g`）：
 *   nominal_i = proportion_i * avail
 *   w_i       = max(WINDOW_MIN_W, 列内成员最大 minSize.w, nominal_i - g)
 *   x_i       = area.x + g + Σ_{j<i} (w_j + g)
 *
 * 推进量用 `w_i + g` 而不是 `nominal_i`：宽度被最小宽度抬高时用 nominal 推进会
 * 让相邻列重叠。未被钳制时两者相等，与 niri 完全一致。
 *
 * `scrollX` 在这里钳制（存的是请求值）。放在这里而不是 reducer 里回写，是因为
 * 视口 resize 不产生任何 action，reducer 没机会重新钳制，而本函数每次都读到
 * 活的 workArea，天然自洽。
 */
export function columnLayout(
  columns: Column[],
  windows: WindowModel[],
  config: TilingConfig,
  area: WorkArea,
  requestedScrollX: number,
): LayoutResult {
  const g = config.gap;
  const byId = new Map(windows.map((w) => [w.id, w]));
  const rects = new Map<string, Rect>();
  const slots: ColumnSlot[] = [];

  const colH = Math.max(WINDOW_MIN_H, area.h - 2 * g);
  const y = area.y + g;

  /** 竖着均分 colH，返回第 i 个槽位（共 n 份） */
  const slot = (i: number, n: number): { top: number; h: number } => {
    const h = (colH - (n - 1) * g) / n;
    return { top: y + i * (h + g), h };
  };

  let cursor = g; // 相对工作区左边缘

  for (const column of columns) {
    const members = column.windowIds
      .map((id) => byId.get(id))
      .filter((w): w is WindowModel => w !== undefined);
    const visible = members.filter((w) => !w.minimized);
    const collapsed = visible.length === 0;

    /*
     * 宽度对塌陷的列也要算。塌陷的列不占宽度、不推进游标（所以下一列会紧贴
     * 过来），但它的成员仍然需要一个 rect：全部最小化时它们是隐形的，可是一旦
     * 有成员被恢复，它就会从「塌陷时算出来的位置」淡入。提前算成真实宽度，
     * 恢复时才是**就地**淡入，而不是先闪一下再展开。
     */
    const minFromApps = visible.reduce(
      (acc, w) => Math.max(acc, APP_META[w.appId].minSize.w),
      0,
    );
    const nominal = column.proportion * Math.max(1, area.w - g);
    // 列宽要同时满足两个下限：模块自己的最小尺寸，以及列内各应用要求的最小宽度。
    // 平铺模型不看 defaultSize，不钳的话 780px 的终端可以被压到 200px。
    const w = Math.max(WINDOW_MIN_W, minFromApps, nominal - g);

    slots.push({ columnId: column.id, left: cursor, w: collapsed ? 0 : w, collapsed });

    /*
     * 高度分配分两套，这不是笔误：
     *
     *   可见成员  按**可见数**均分 —— 同列有人最小化时，其余的要把腾出的高度
     *             吃掉，这正是「最小化一个窗口，同列其余重新均分」的行为。
     *   最小化成员 按**成员总数**均分，即保留它原本那一格。于是最小化时它是
     *             就地淡出（其余窗口长过来盖住它），恢复时也是就地淡入 ——
     *             如果改成给它整列的高度，它就会先缩一下再归位，很扎眼。
     *
     * 没有任何成员被最小化时两套分法完全一致。
     */
    visible.forEach((win, j) => {
      const s = slot(j, visible.length);
      rects.set(win.id, { x: area.x + cursor, y: s.top, w, h: s.h });
    });
    members.forEach((win, i) => {
      if (!win.minimized) return;
      const s = slot(i, members.length);
      rects.set(win.id, { x: area.x + cursor, y: s.top, w, h: s.h });
    });

    if (!collapsed) cursor += w + g;
  }

  const contentW = cursor > g ? cursor - g : 0;
  const maxScroll = Math.max(0, contentW - area.w);
  const scrollX = Math.min(Math.max(requestedScrollX, 0), maxScroll);

  // 把滚动量烘进 x，返回视口坐标
  if (scrollX !== 0) {
    for (const [id, r] of rects) {
      rects.set(id, { ...r, x: r.x - scrollX });
    }
  }

  return { rects, slots, contentW, maxScroll, scrollX };
}

/**
 * 揭示规则：算出把某一列滚进视野所需的滚动量。
 *
 * 列宽放得下就居中，放不下就左对齐（此时「居中」无解）。最后钳到 [0, maxScroll]。
 */
export function revealScrollX(layout: LayoutResult, area: WorkArea, columnIndex: number): number {
  const slot = layout.slots[columnIndex];
  if (!slot || slot.collapsed) return layout.scrollX;

  const raw =
    slot.w >= area.w ? slot.left : slot.left + slot.w / 2 - area.w / 2;

  return Math.min(Math.max(raw, 0), layout.maxScroll);
}

/** 便捷封装：直接按窗口 id 揭示它所在的列。找不到列时返回原滚动量。 */
export function revealForWindow(
  layout: LayoutResult,
  area: WorkArea,
  columns: Column[],
  windowId: string | null,
): number {
  const idx = columnIndexOf(columns, windowId);
  if (idx < 0) return layout.scrollX;
  return revealScrollX(layout, area, idx);
}

/* ── 浮窗 ──────────────────────────────────────────────────────────────── */

/** 把浮窗位置钳制在桌面内：沿用 GNOME 的「边缘至少留一部分」策略。 */
export function clampMove(
  x: number,
  y: number,
  rect: Size,
  area: WorkArea,
): { x: number; y: number } {
  const minX = area.x - (rect.w - EDGE_KEEP);
  const maxX = area.x + area.w - EDGE_KEEP;
  // 标题栏不允许跑到顶栏之上，否则窗口就抓不住了
  const minY = area.y;
  const maxY = area.y + area.h - TITLEBAR_KEEP;
  return {
    x: Math.min(Math.max(x, minX), maxX),
    y: Math.min(Math.max(y, minY), maxY),
  };
}

/**
 * 缩放：按方位调整矩形，并在触达最小尺寸时钳制 —— 关键是钳制时**不能移动被
 * 拖拽的对边**，否则窗口会在到达最小尺寸时整体漂移。
 */
export function resizeRect(
  base: Rect,
  dir: ResizeDir,
  dx: number,
  dy: number,
  minW: number,
  minH: number,
): Rect {
  let { x, y, w, h } = base;

  if (dir.includes('e')) w = base.w + dx;
  if (dir.includes('s')) h = base.h + dy;
  if (dir.includes('w')) {
    w = base.w - dx;
    x = base.x + dx;
  }
  if (dir.includes('n')) {
    h = base.h - dy;
    y = base.y + dy;
  }

  if (w < minW) {
    if (dir.includes('w')) x = base.x + base.w - minW;
    w = minW;
  }
  if (h < minH) {
    if (dir.includes('n')) y = base.y + base.h - minH;
    h = minH;
  }

  return { x, y, w, h };
}

/**
 * 平铺窗口切浮窗时的初始位置：工作区居中，再按已有浮窗数逐层偏移，避免完全重叠。
 * `index` 用当前浮窗数，天然确定（不在 reducer 里取随机值）。
 */
export function cascadeRect(size: Size, area: WorkArea, index: number): Rect {
  const w = Math.min(size.w, area.w - 48);
  const h = Math.min(size.h, area.h - 48);
  const step = (index % 6) * 28;
  const baseX = area.x + Math.round((area.w - w) / 2);
  const baseY = area.y + Math.round((area.h - h) / 2);
  const pos = clampMove(baseX + step, baseY + step, { w, h }, area);
  return { x: pos.x, y: pos.y, w, h };
}
