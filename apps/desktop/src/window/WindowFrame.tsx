import {
  IconClose,
  IconLayers,
  IconMaximize2,
  IconMinimize,
  IconRestore,
} from '@douyinfe/semi-icons';
import { ConfigProvider, Tooltip } from '@douyinfe/semi-ui';
import { memo, useCallback, useLayoutEffect, useMemo, useRef } from 'react';
import { AppTile } from '../ui/AppIcon';
import { APP_META } from '../wm/appMeta';
import { WindowInstanceContext, useWmActions, useWmDispatch } from '../wm/context';
import type { WindowInstance } from '../wm/context';
import { workAreaFromViewport } from '../wm/geometry';
import { useWindowInteract } from '../wm/usePointerDrag';
import { useViewport } from '../wm/useViewport';
import type { Rect, WindowModel } from '../wm/types';
import { useAppComponent } from './context';
import { ResizeHandles } from './ResizeHandles';
import './WindowFrame.css';

export interface WindowFrameProps {
  model: WindowModel;
  /**
   * 平铺窗口由 `columnLayout` 算出，浮窗用 `model.rect`。
   * 两者对每个窗口都必有值 —— 包括被最小化的平铺窗口，它的 rect 是「原本那一格」，
   * 这样最小化/恢复都是就地淡入淡出，见 geometry.ts 的 columnLayout。
   */
  rect: Rect;
  isFocused: boolean;
  /** 所在列的比例是不是 1。浮窗恒为 false */
  columnMaximized: boolean;
}

function WindowFrameImpl({ model, rect, isFocused, columnMaximized }: WindowFrameProps) {
  const nodeRef = useRef<HTMLDivElement>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  const dispatch = useWmDispatch();
  const actions = useWmActions();

  const { id, appId, floating } = model;
  const meta = APP_META[appId];
  const viewport = useViewport();
  const workArea = useMemo(
    () => workAreaFromViewport(viewport.w, viewport.h),
    [viewport.w, viewport.h],
  );

  /*
   * 几何完全由这个 effect 写 DOM，而不是走 React 的 style prop。
   * 原因：拖拽/缩放期间 useWindowInteract 会直接改写节点的 left/top/width/height，
   * 若同时还有 React 受控的 style，React 的 diff 会以为「值没变」而不再回写，
   * 于是手动写入的值就留在了 DOM 上。让 effect 独占几何写入即可彻底避开。
   *
   * 这个 effect 也是「平铺窗口能平滑移动」的实现：`.window--tiled` 上声明了
   * left/top/width/height 的过渡，所以这里写新值时浏览器会补间过去。反过来，
   * 滚轮手势期间每帧写的是 transform，不在过渡属性里，因此仍然跟手。
   */
  useLayoutEffect(() => {
    const el = nodeRef.current;
    if (!el) return;
    el.style.left = `${rect.x}px`;
    el.style.top = `${rect.y}px`;
    el.style.width = `${rect.w}px`;
    el.style.height = `${rect.h}px`;
  }, [rect]);

  const bounds = useMemo(
    () => ({ workArea, minSize: meta.minSize }),
    [workArea, meta.minSize],
  );

  const handleCommit = useCallback((next: Rect) => actions.commitRect(id, next), [actions, id]);
  const handleFocus = useCallback(() => actions.focus(id), [actions, id]);

  /** 平铺窗口双击标题栏 = 最大化/还原所在列。浮窗不做 —— niri 的浮窗没有最大化态 */
  const handleTitleBarDoubleClick = useCallback(() => {
    if (!floating) actions.toggleColumnMaximize();
  }, [actions, floating]);

  const handleToggleFloating = useCallback(() => {
    actions.toggleFloating(id);
  }, [actions, id]);

  const { titleBarProps, handleProps } = useWindowInteract({
    nodeRef,
    rect,
    bounds,
    // 平铺窗口不可拖：它的几何是算出来的，拖了只会让 DOM 与状态分叉
    enabled: floating,
    onCommit: handleCommit,
    onFocusRequest: handleFocus,
    onTitleBarDoubleClick: handleTitleBarDoubleClick,
  });

  /*
   * 应用组件在窗口内部解析，而不是由父级作为 children 传入。
   * 因为 children 每次渲染都是新的 React 元素对象，会让下面的 memo 彻底失效 ——
   * 传 model 这种可保持引用的 props，未被触碰的窗口才能真正跳过重渲染。
   *
   * 注册表来自 context（见 window/context.ts），不是直接 import 应用层：
   * 窗口层不该知道有哪些应用存在，否则 window/ → apps/ 这条反向依赖会重新长出来。
   */
  const AppComponent = useAppComponent(appId);

  /** 传给应用的能力集合 */
  const instance = useMemo<WindowInstance>(
    () => ({
      windowId: id,
      setTitle: (title: string) => dispatch({ type: 'SET_TITLE', id, title }),
      close: () => actions.close(id),
      minimize: () => actions.minimize(id),
      isFocused,
      target: model.target ?? null,
    }),
    [actions, dispatch, id, isFocused, model.target],
  );

  const windowClass = [
    'window',
    floating ? 'window--floating' : 'window--tiled',
    isFocused ? 'window--active' : 'window--inactive',
    model.minimized ? 'window--minimized' : '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <div
      ref={nodeRef}
      className={windowClass}
      data-window-id={id}
      style={{ zIndex: model.z }}
      role="dialog"
      aria-label={model.title}
      aria-hidden={model.minimized}
    >
      <div className="window__surface">
        <header className="window__titlebar" {...titleBarProps}>
          <AppTile appId={appId} size={20} />
          <span className="window__title">{model.title}</span>

          {/* 阻止事件冒泡，否则点击按钮会被当成拖拽标题栏 */}
          <div className="window__controls" onPointerDown={(e) => e.stopPropagation()}>
            <Tooltip content="最小化" position="bottom">
              <button
                type="button"
                className="window__control"
                aria-label="最小化"
                onClick={() => actions.minimize(id)}
              >
                <IconMinimize />
              </button>
            </Tooltip>

            <Tooltip content={floating ? '落回条带' : '浮起为浮窗'} position="bottom">
              <button
                type="button"
                className="window__control"
                aria-label={floating ? '落回条带' : '浮起为浮窗'}
                aria-pressed={floating}
                onClick={handleToggleFloating}
              >
                <IconLayers />
              </button>
            </Tooltip>

            {/* 浮窗没有「最大化列」可言，整颗按钮都不出现 */}
            {!floating && (
              <Tooltip content={columnMaximized ? '还原列' : '最大化列'} position="bottom">
                <button
                  type="button"
                  className="window__control"
                  aria-label={columnMaximized ? '还原列' : '最大化列'}
                  aria-pressed={columnMaximized}
                  onClick={actions.toggleColumnMaximize}
                >
                  {columnMaximized ? <IconRestore /> : <IconMaximize2 />}
                </button>
              </Tooltip>
            )}

            <Tooltip content="关闭" position="bottom">
              <button
                type="button"
                className="window__control window__control--close"
                aria-label="关闭"
                onClick={() => actions.close(id)}
              >
                <IconClose />
              </button>
            </Tooltip>
          </div>
        </header>

        <div className="window__body" ref={bodyRef}>
          {/*
           * 只把应用内容包进 ConfigProvider：弹层挂到窗口 body 上，随窗口一起移动
           * 并被窗口圆角裁剪。标题栏的 Tooltip 保持挂在 document.body 上，否则
           * 会被窗口边界裁掉。
           *
           * 这里不需要给弹层单独设 zIndex：.window 自身有 z-index，已经是一个
           * 层叠上下文，挂在它内部的弹层天然只和同窗口的元素竞争。
           */}
          <ConfigProvider getPopupContainer={() => bodyRef.current ?? document.body}>
            <WindowInstanceContext.Provider value={instance}>
              {/* eslint-disable-next-line react-hooks/static-components -- 规则看不透 useAppComponent
                  这层间接，误报了。AppComponent 取自模块级常量 APP_COMPONENTS，是既有组件、
                  不是渲染期新建的函数组件，引用跨渲染稳定，不会重置状态。 */}
              {AppComponent ? <AppComponent /> : null}
            </WindowInstanceContext.Provider>
          </ConfigProvider>
        </div>
      </div>

      {/* 缩放手柄只有浮窗才有；平铺窗口的尺寸由条带决定 */}
      {floating && <ResizeHandles handleProps={handleProps} />}
    </div>
  );
}

/**
 * 比标量，不比引用。
 *
 * `columnLayout` 每次都返回全新的 Rect 对象，默认的浅比较会把每个窗口的每次
 * 布局重算都判成「变了」，memo 就白挂了。model 反过来是可以比引用的 ——
 * reducer 承诺未被改动的窗口保持同一对象。
 */
function arePropsEqual(a: WindowFrameProps, b: WindowFrameProps): boolean {
  if (a.model !== b.model) return false;
  if (a.isFocused !== b.isFocused) return false;
  if (a.columnMaximized !== b.columnMaximized) return false;

  const x = a.rect;
  const y = b.rect;
  if (x === y) return true;
  if (!x || !y) return false;
  return x.x === y.x && x.y === y.y && x.w === y.w && x.h === y.h;
}

export const WindowFrame = memo(WindowFrameImpl, arePropsEqual);
