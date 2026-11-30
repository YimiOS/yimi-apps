import { useCallback, useLayoutEffect, useRef } from 'react';
import type { PointerEvent as ReactPointerEvent, RefObject } from 'react';
import { clampMove, resizeRect } from './geometry';
import type { Rect, ResizeDir, Size, WorkArea } from './types';

/*
 * 浮窗的拖拽 / 缩放。
 *
 * 为什么用 Pointer Events 而不是 mouse 事件：
 *   拖拽时如果光标划过 <iframe> 或挂在 document.body 上的 Semi 弹层，父级会
 *   停止收到 mousemove，拖拽直接卡死 —— 这是窗口系统里最经典的 bug。
 *   `setPointerCapture` 让浏览器把该 pointerId 之后的**所有**事件都投递给捕获
 *   元素，无论光标下面是什么，从根上绕开了这个问题。附带好处是一套代码同时
 *   覆盖鼠标/触摸/触控笔，且能拿到 pointercancel。
 *
 * 性能取向：拖拽过程中的几何**不进 React state**。pointermove 直接写 DOM，
 * 只在 pointerup 时提交一次。因此一次拖拽大约只触发一次重渲染，而不是 60 次/秒。
 *
 * 改造为平铺之后这里只服务**浮窗**：平铺窗口的几何是 columnLayout 算出来的，
 * 拖动它只会让 DOM 和状态分叉。平铺窗口通过 `enabled: false` 走同一条代码路径，
 * 只是不开始手势 —— 标题栏的双击（最大化列）仍然保留。
 * 贴靠（snap）整个退役：条带模型下没有「吸附到半屏」这回事。
 */

/** 一块可拖拽/缩放的区域需要挂的指针事件处理器 */
export interface DragSurfaceProps {
  onPointerDown: (e: ReactPointerEvent<HTMLElement>) => void;
  onPointerMove: (e: ReactPointerEvent<HTMLElement>) => void;
  onPointerUp: (e: ReactPointerEvent<HTMLElement>) => void;
  onPointerCancel: (e: ReactPointerEvent<HTMLElement>) => void;
  onLostPointerCapture: (e: ReactPointerEvent<HTMLElement>) => void;
}

/** 标题栏额外支持双击最大化 */
export interface TitleBarProps extends DragSurfaceProps {
  onDoubleClick: (e: ReactPointerEvent<HTMLElement>) => void;
}

export interface DragBounds {
  workArea: WorkArea;
  minSize: Size;
}

interface Session {
  kind: 'move' | 'resize';
  dir: ResizeDir | null;
  pointerId: number;
  startX: number;
  startY: number;
  /** 拖拽基准：所有增量都相对它计算 */
  base: Rect;
  latest: Rect;
}

/** 拖拽期间直接写 DOM，绕开 React 渲染。 */
function applyLive(node: HTMLElement | null, base: Rect, next: Rect, kind: 'move' | 'resize'): void {
  if (!node) return;
  if (kind === 'move') {
    // 移动只写 transform，left/top 仍由 React 状态的 layout effect 持有，
    // 两者不会互相打架。
    node.style.transform = `translate3d(${next.x - base.x}px, ${next.y - base.y}px, 0)`;
  } else {
    node.style.left = `${next.x}px`;
    node.style.top = `${next.y}px`;
    node.style.width = `${next.w}px`;
    node.style.height = `${next.h}px`;
  }
}

function clearLive(node: HTMLElement | null): void {
  if (!node) return;
  node.style.transform = '';
}

export interface UseWindowInteractOptions {
  nodeRef: RefObject<HTMLDivElement | null>;
  /** 当前几何。平铺窗口也要给（双击最大化之类不需要它，但基线需要） */
  rect: Rect;
  bounds: DragBounds;
  /** false 时标题栏不可拖动、缩放手柄无效，只剩双击 */
  enabled: boolean;
  /** 手势结束提交最终几何。只有浮窗会走到这里 */
  onCommit: (rect: Rect) => void;
  onFocusRequest: () => void;
  /**
   * 标题栏双击。平铺窗口 = 最大化/还原所在列；浮窗不做任何事 ——
   * niri 的浮窗没有最大化态，为它单开一份状态不划算，键位与按钮都不提供。
   */
  onTitleBarDoubleClick: () => void;
  onDragStateChange?: (dragging: boolean) => void;
}

export function useWindowInteract(options: UseWindowInteractOptions) {
  const { nodeRef } = options;

  const session = useRef<Session | null>(null);
  // 用 ref 持有最新 options，这样事件处理器可以一直从 ref 读取（而不是被
  // useCallback 的依赖捕获），避免 bounds / rect / enabled 变成陈旧闭包。
  const optsRef = useRef(options);
  useLayoutEffect(() => {
    optsRef.current = options;
  });

  const begin = useCallback(
    (e: ReactPointerEvent<HTMLElement>, kind: 'move' | 'resize', dir: ResizeDir | null) => {
      if (e.button !== 0) return; // 只响应左键
      const o = optsRef.current;
      if (!o.enabled) return; // 平铺窗口
      if (session.current) return; // 已有手势在进行
      if (e.detail > 1) return; // 双击由 onDoubleClick 处理，不进入拖拽

      e.currentTarget.setPointerCapture(e.pointerId);
      e.preventDefault(); // 抑制文本选中与原生拖放

      const base = o.rect;
      session.current = {
        kind,
        dir,
        pointerId: e.pointerId,
        startX: e.clientX,
        startY: e.clientY,
        base,
        latest: base,
      };

      o.onFocusRequest();
      o.onDragStateChange?.(true);
      // 拖拽期间禁用 iframe/窗口内容的指针事件与文本选中
      document.body.classList.add('wm-dragging');
    },
    [],
  );

  const handleMove = useCallback(
    (e: ReactPointerEvent<HTMLElement>) => {
      const s = session.current;
      if (!s || e.pointerId !== s.pointerId) return;

      const o = optsRef.current;
      const dx = e.clientX - s.startX;
      const dy = e.clientY - s.startY;
      const { workArea, minSize } = o.bounds;

      if (s.kind === 'move') {
        const pos = clampMove(s.base.x + dx, s.base.y + dy, s.base, workArea);
        s.latest = { ...s.base, ...pos };
      } else {
        s.latest = resizeRect(s.base, s.dir as ResizeDir, dx, dy, minSize.w, minSize.h);
        // 缩放时也要把窗口留在桌面内
        const pos = clampMove(s.latest.x, s.latest.y, s.latest, workArea);
        s.latest = { ...s.latest, ...pos };
      }

      applyLive(nodeRef.current, s.base, s.latest, s.kind);
    },
    [nodeRef],
  );

  const finish = useCallback(
    (e: ReactPointerEvent<HTMLElement>, commit: boolean) => {
      const s = session.current;
      if (!s || e.pointerId !== s.pointerId) return;
      session.current = null;

      const el = e.currentTarget;
      if (el.hasPointerCapture?.(e.pointerId)) {
        el.releasePointerCapture(e.pointerId);
      }
      document.body.classList.remove('wm-dragging');
      clearLive(nodeRef.current);

      optsRef.current.onDragStateChange?.(false);
      if (commit) optsRef.current.onCommit(s.latest);
    },
    [nodeRef],
  );

  const handleUp = useCallback((e: ReactPointerEvent<HTMLElement>) => finish(e, true), [finish]);

  /** 系统抢走了手势（例如系统级缩放）：仍提交当前几何，别把窗口丢在半路 */
  const handleCancel = useCallback((e: ReactPointerEvent<HTMLElement>) => finish(e, true), [finish]);

  /** 捕获被意外释放（例如被拖拽的节点被卸载）时也要收尾。 */
  const handleLostCapture = useCallback(
    (e: ReactPointerEvent<HTMLElement>) => finish(e, true),
    [finish],
  );

  const handleDoubleClick = useCallback((e: ReactPointerEvent<HTMLElement>) => {
    if (e.button !== 0) return;
    optsRef.current.onTitleBarDoubleClick();
  }, []);

  /** 标题栏区域要挂的处理器 */
  const titleBarProps: TitleBarProps = {
    onPointerDown: (e: ReactPointerEvent<HTMLElement>) => begin(e, 'move', null),
    onPointerMove: handleMove,
    onPointerUp: handleUp,
    onPointerCancel: handleCancel,
    onLostPointerCapture: handleLostCapture,
    onDoubleClick: handleDoubleClick,
  };

  /** 缩放手把要挂的处理器 */
  const handleProps = (dir: ResizeDir): DragSurfaceProps => ({
    onPointerDown: (e: ReactPointerEvent<HTMLElement>) => begin(e, 'resize', dir),
    onPointerMove: handleMove,
    onPointerUp: handleUp,
    onPointerCancel: handleCancel,
    onLostPointerCapture: handleLostCapture,
  });

  return { titleBarProps, handleProps };
}
