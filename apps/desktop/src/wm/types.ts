/*
 * 窗口管理器的类型定义。
 *
 * tsconfig 开了 `erasableSyntaxOnly`，所以不能用 `enum` —— 一律用 `as const`
 * 对象 + `keyof typeof` 派生联合类型。
 *
 * 几何模型是 niri 的**滚动平铺**：窗口排成一条无限横向条带上的「列」，每列
 * 占工作区宽度的某个比例，可以左右滚动。浮窗是例外，不是主模式。
 */

/** 桌面内置的应用。新增应用时同时更新 appMeta 与 desktop/appComponents。 */
export const AppId = {
  Files: 'files',
  Terminal: 'terminal',
  Editor: 'editor',
  Settings: 'settings',
  Calculator: 'calculator',
  Calendar: 'calendar',
  Monitor: 'monitor',
} as const;
export type AppId = (typeof AppId)[keyof typeof AppId];

export const APP_IDS = Object.values(AppId) as AppId[];

/** 缩放手把的方位。只有浮窗用得上。 */
export const ResizeDir = {
  N: 'n',
  S: 's',
  E: 'e',
  W: 'w',
  NE: 'ne',
  NW: 'nw',
  SE: 'se',
  SW: 'sw',
} as const;
export type ResizeDir = (typeof ResizeDir)[keyof typeof ResizeDir];

export const RESIZE_DIRS = Object.values(ResizeDir) as ResizeDir[];

/**
 * 打开窗口时携带的上下文，让应用能「落在」调用方期望的位置。
 *
 * 用窗口模型而不是模块级变量来传递：reducer 保持纯函数，应用拿到的是一份
 * 确定的数据，也不需要挂载后再用 effect 去补状态。
 */
export type OpenTarget =
  /** 在「文件」里打开某个目录 */
  | { kind: 'path'; path: string[] }
  /** 在「文本编辑器」里打开某个文件 */
  | { kind: 'file'; name: string };

/** 构造 OpenTarget 的小工具，调用点因此不必记具体的字段名 */
export const openAtPath = (path: string[]): OpenTarget => ({ kind: 'path', path: [...path] });
export const openAtFile = (name: string): OpenTarget => ({ kind: 'file', name });

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Size {
  w: number;
  h: number;
}

/** 桌面可用区域（已扣除顶栏与 Dock）。 */
export type WorkArea = Rect;

/**
 * 一条列。niri 的列是条带上的一个槽位，内部可以竖着堆叠多个窗口。
 *
 * 不变量：`windowIds` 永远非空。最小化**不**移除成员（见 WindowModel.minimized），
 * 所以列不会因为最小化而变空。
 */
export interface Column {
  /** `col-${colSeq}`。由 state.colSeq 派生，不能在 reducer 里取随机值 */
  id: string;
  /** 占工作区宽度的比例。写入端会钳制下界，见 geometry.ts 的 clampProportion */
  proportion: number;
  /** 最大化前的比例，取消最大化时还原。null 表示没被最大化过 */
  restoreProportion: number | null;
  /** 列内窗口，自上而下。至少一个 */
  windowIds: string[];
}

export interface WindowModel {
  /** `${appId}-${seq}`，稳定且可直接用作 React key */
  id: string;
  appId: AppId;
  /** 可变：编辑器保存后会把标题改成文件名 */
  title: string;
  /** 100–899 区间，但平铺与浮窗各占一个带，见下面的 Z_* 常量 */
  z: number;
  /**
   * 只是「隐藏」标志，**不**改变列成员关系。
   *
   * 这是对 niri 的有意偏离 —— niri 没有最小化。但本项目的 Dock 点击语义和
   * 窗口 chrome 都依赖它，而把最小化实现成「移出列」会让「最小化全部窗口」
   * 直接摧毁整个平铺布局。保留成员关系后，恢复时窗口回到原来的槽位。
   */
  minimized: boolean;
  /** 浮窗是例外；平铺是主模式 */
  floating: boolean;
  /** 仅浮窗有意义。平铺几何是算出来的，见 geometry.ts 的 columnLayout */
  rect: Rect | null;
  /** 打开时携带的上下文（初始目录 / 初始文件），见 OpenTarget */
  target?: OpenTarget;
}

/** 平铺布局的可调参数。持久化在 wm/settings.ts。 */
export interface TilingConfig {
  /** 窗口之间、以及窗口与工作区边缘之间的间距 */
  gap: number;
  /** 新列的默认宽度比例 */
  defaultProportion: number;
  /** `CYCLE_COLUMN_WIDTH` 依次循环的比例。niri 的默认是 1/3、1/2、2/3 */
  presets: number[];
  /** `SET_COLUMN_WIDTH` 的步进 */
  step: number;
}

export interface WmState {
  /** 顺序为创建顺序，元素身份（引用）有意义：未被改动的窗口保持同一引用 */
  windows: WindowModel[];
  /** 从左到右的列。条带顺序就是这个数组的顺序 */
  columns: Column[];
  focusedId: string | null;
  /**
   * **请求的**滚动偏移，单位像素。
   *
   * 真正生效的值由 `columnLayout()` 钳制后返回。之所以不在 reducer 里回写：
   * 视口 resize 不产生任何 action，reducer 没有机会重新钳制；而选择器每次都
   * 读活的 useViewport()，天然自洽。
   */
  scrollX: number;
  /** 平铺布局配置。放进 state 而不是动作载荷，见 reducer.ts 顶部注释 */
  config: TilingConfig;
  /*
   * 没有 zTop 计数器：平铺和浮窗各自占一个 z 带，取「带内最大值 + 1」比维护一个
   * 全局计数器更直接，也不会因为两个带交替抬升而互相挤压。
   */
  /** 窗口 id 计数器。在 reducer 内自增，保证确定性（StrictMode 会双调用 reducer） */
  seq: number;
  /** 列 id 计数器。同样必须确定性 */
  colSeq: number;
}

/*
 * 约定：凡是会改变「哪一列该被看见」的动作都带 `workArea` 载荷，reducer 靠它
 * 重算 scrollX（见 reducer.ts 的 settled）。reducer 本身不碰 DOM，所以几何必须
 * 由调用方递进来。`currentWorkArea()` 只是个读 innerWidth/innerHeight 的普通
 * 函数，`useWmActions` 里的命令自己填，调用点不必操心。
 */
export type WmAction =
  | { type: 'OPEN'; appId: AppId; workArea: WorkArea; target?: OpenTarget }
  | { type: 'CLOSE'; id: string; workArea: WorkArea }
  /** 抬升 + 聚焦，并把所在列滚进视野（Dock 点已运行的应用时窗口可能在条带外） */
  | { type: 'FOCUS'; id: string; workArea: WorkArea }
  | { type: 'MINIMIZE'; id: string; workArea: WorkArea }
  | { type: 'TOGGLE_MINIMIZE'; id: string; workArea: WorkArea }
  | { type: 'MINIMIZE_ALL' }
  | { type: 'SET_TITLE'; id: string; title: string }
  /** 仅浮窗 */
  | { type: 'COMMIT_RECT'; id: string; rect: Rect }
  /** 按条带顺序轮换焦点 */
  | { type: 'CYCLE_FOCUS'; direction: 1 | -1; workArea: WorkArea }
  | { type: 'FOCUS_COLUMN'; direction: 1 | -1; workArea: WorkArea }
  | { type: 'FOCUS_WINDOW_IN_COLUMN'; direction: 1 | -1 }
  | { type: 'MOVE_COLUMN'; direction: 1 | -1; workArea: WorkArea }
  /** 作用于聚焦列 */
  | { type: 'SET_COLUMN_WIDTH'; proportion: number; workArea: WorkArea }
  | { type: 'CYCLE_COLUMN_WIDTH'; direction: 1 | -1; workArea: WorkArea }
  /** 按 config.step 微调。步进与钳制都在 reducer 里，键位处理器不必自己做算术 */
  | { type: 'NUDGE_COLUMN_WIDTH'; direction: 1 | -1; workArea: WorkArea }
  | { type: 'TOGGLE_COLUMN_MAXIMIZE'; workArea: WorkArea }
  | { type: 'CONSUME_WINDOW'; direction: 1 | -1; workArea: WorkArea }
  | { type: 'EXPEL_WINDOW'; direction: 1 | -1; workArea: WorkArea }
  | { type: 'TOGGLE_FLOATING'; id: string; workArea: WorkArea }
  | { type: 'SCROLL_SET'; x: number; workArea: WorkArea }
  | { type: 'SET_CONFIG'; config: TilingConfig };

/*
 * z 分带。niri 里浮窗永远盖在平铺之上，所以两者各占一段；`raise()` 的重排
 * 路径必须在**带内**重编号，否则一次重排就会把两个带颠倒。
 * 1000+ 留给 Semi 自己的弹层。
 */
export const Z_TILE_MIN = 100;
export const Z_TILE_MAX = 549;
export const Z_FLOAT_MIN = 550;
export const Z_FLOAT_MAX = 899;
