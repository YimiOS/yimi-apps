import { createContext, useContext, useMemo } from 'react';
import type { Dispatch } from 'react';
import { workAreaFromViewport } from './geometry';
import { writeTilingConfig } from './settings';
import type { AppId, OpenTarget, Rect, TilingConfig, WmAction, WmState, WorkArea } from './types';

/*
 * 状态与 dispatch 拆成两个 Context：
 * Dock 只关心「打开应用」，把 dispatch 单独暴露出去后，窗口几何变化不会
 * 连带重渲染 Dock。
 *
 * 本文件刻意只放 context 与 hook，不放组件 —— 组件放同文件会触发
 * react-refresh/only-export-components 规则。
 */

export const WmStateContext = createContext<WmState | null>(null);
export const WmDispatchContext = createContext<Dispatch<WmAction> | null>(null);

export function useWmState(): WmState {
  const ctx = useContext(WmStateContext);
  if (!ctx) throw new Error('useWmState 必须在 WindowManagerProvider 内部使用');
  return ctx;
}

export function useWmDispatch(): Dispatch<WmAction> {
  const ctx = useContext(WmDispatchContext);
  if (!ctx) throw new Error('useWmDispatch 必须在 WindowManagerProvider 内部使用');
  return ctx;
}

/**
 * 读取当下的工作区。动作触发的那一刻现算，而不是从 useViewport 的渲染值里取：
 * 键盘处理器与滚轮去抖回调都可能在任何一次渲染之后才跑，拿一个渲染期的闭包值
 * 只会让几何基于过期的视口。
 */
export function currentWorkArea(): WorkArea {
  return workAreaFromViewport(window.innerWidth, window.innerHeight);
}

export interface WmActions {
  /** `target` 让新窗口直接落在指定目录 / 指定文件上，见 OpenTarget */
  openApp: (appId: AppId, target?: OpenTarget) => void;
  focus: (id: string) => void;
  close: (id: string) => void;
  minimize: (id: string) => void;
  toggleMinimize: (id: string) => void;
  minimizeAll: () => void;

  /* ── niri 的条带操作。keybindings 见 desktop/Desktop.tsx ── */
  /** 按条带顺序轮换焦点（跨列也跨浮窗） */
  cycleFocus: (direction: 1 | -1) => void;
  focusColumn: (direction: 1 | -1) => void;
  /** 在当前列内上下移动焦点 */
  focusWindowInColumn: (direction: 1 | -1) => void;
  moveColumn: (direction: 1 | -1) => void;
  setColumnWidth: (proportion: number) => void;
  cycleColumnWidth: (direction: 1 | -1) => void;
  /** 按 config.step 微调当前列 */
  nudgeColumnWidth: (direction: 1 | -1) => void;
  toggleColumnMaximize: () => void;
  /** 把聚焦窗口并进相邻列 / 从当前列拆出新列 */
  consumeWindow: (direction: 1 | -1) => void;
  expelWindow: (direction: 1 | -1) => void;
  toggleFloating: (id: string) => void;

  /** 仅浮窗 */
  commitRect: (id: string, rect: Rect) => void;
  /** 提交条带滚动量。手势期间不回灌，见 desktop/useStripScroll.ts */
  scrollSet: (x: number) => void;
  /** 会一并写 localStorage，见 wm/settings.ts */
  setConfig: (config: TilingConfig) => void;
}

/**
 * 稳定的命令式 API。依赖只有 dispatch（恒定），所以这个对象永不变化 ——
 * 用它的事件处理器不会导致订阅者重渲染。
 *
 * 这也是 `TilingConfig` 留在 `WmState` 里、而不做成动作载荷的原因：载荷式会让
 * 这里的 memo 多出一个依赖，稳定性就没了。
 */
export function useWmActions(): WmActions {
  const dispatch = useWmDispatch();

  return useMemo(
    () => ({
      openApp: (appId, target) =>
        dispatch({ type: 'OPEN', appId, workArea: currentWorkArea(), target }),
      focus: (id) => dispatch({ type: 'FOCUS', id, workArea: currentWorkArea() }),
      close: (id) => dispatch({ type: 'CLOSE', id, workArea: currentWorkArea() }),
      minimize: (id) => dispatch({ type: 'MINIMIZE', id, workArea: currentWorkArea() }),
      toggleMinimize: (id) =>
        dispatch({ type: 'TOGGLE_MINIMIZE', id, workArea: currentWorkArea() }),
      minimizeAll: () => dispatch({ type: 'MINIMIZE_ALL' }),

      cycleFocus: (direction) =>
        dispatch({ type: 'CYCLE_FOCUS', direction, workArea: currentWorkArea() }),
      focusColumn: (direction) =>
        dispatch({ type: 'FOCUS_COLUMN', direction, workArea: currentWorkArea() }),
      focusWindowInColumn: (direction) =>
        dispatch({ type: 'FOCUS_WINDOW_IN_COLUMN', direction }),
      moveColumn: (direction) =>
        dispatch({ type: 'MOVE_COLUMN', direction, workArea: currentWorkArea() }),
      setColumnWidth: (proportion) =>
        dispatch({ type: 'SET_COLUMN_WIDTH', proportion, workArea: currentWorkArea() }),
      cycleColumnWidth: (direction) =>
        dispatch({ type: 'CYCLE_COLUMN_WIDTH', direction, workArea: currentWorkArea() }),
      nudgeColumnWidth: (direction) =>
        dispatch({ type: 'NUDGE_COLUMN_WIDTH', direction, workArea: currentWorkArea() }),
      toggleColumnMaximize: () =>
        dispatch({ type: 'TOGGLE_COLUMN_MAXIMIZE', workArea: currentWorkArea() }),
      consumeWindow: (direction) =>
        dispatch({ type: 'CONSUME_WINDOW', direction, workArea: currentWorkArea() }),
      expelWindow: (direction) =>
        dispatch({ type: 'EXPEL_WINDOW', direction, workArea: currentWorkArea() }),
      toggleFloating: (id) =>
        dispatch({ type: 'TOGGLE_FLOATING', id, workArea: currentWorkArea() }),

      commitRect: (id, rect) => dispatch({ type: 'COMMIT_RECT', id, rect }),
      scrollSet: (x) => dispatch({ type: 'SCROLL_SET', x, workArea: currentWorkArea() }),
      setConfig: (config) => {
        // writeTilingConfig 会先规范化再落盘，并把规范化后的值返回给我们 ——
        // 必须把**它**交给 reducer，否则 state 里存的是未排序/越界的原始输入，
        // 与下次冷启动读回来的值不一致
        dispatch({ type: 'SET_CONFIG', config: writeTilingConfig(config) });
      },
    }),
    [dispatch],
  );
}

/** 让应用知道自己身处哪个窗口，从而能改标题、关闭自己。 */
export interface WindowInstance {
  windowId: string;
  setTitle: (title: string) => void;
  close: () => void;
  minimize: () => void;
  isFocused: boolean;
  /** 打开窗口时带进来的上下文，没有就是 null */
  target: OpenTarget | null;
}

export const WindowInstanceContext = createContext<WindowInstance | null>(null);

export function useCurrentWindow(): WindowInstance {
  const ctx = useContext(WindowInstanceContext);
  if (!ctx) throw new Error('useCurrentWindow 必须在窗口内部使用');
  return ctx;
}
