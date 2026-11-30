import { useCallback, useEffect, useLayoutEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { flushSync } from 'react-dom';
import type { LayoutResult } from '../wm/geometry';

/*
 * 横向滚动条带。
 *
 * 核心取舍：**手势期间不进 React state**。这不是性能上的洁癖，是正确性问题 ——
 * 如果每个滚轮 tick 都 dispatch 一次、再由 reducer 驱动 `transition: left`，
 * 240ms 的过渡永远追不上输入，手感会变成一根橡皮筋，而且每帧重渲染整棵窗口树。
 * 所以这里照搬 usePointerDrag 已经确立的哲学（拖拽期间的几何不进 store）：
 *
 *   手势中   rAF 里直接写 `transform: translate3d(-d, 0, 0)`，绕开 React
 *   手势结束 去抖 120ms 后 dispatch 一次 SCROLL_SET，把最终值落进状态
 *
 * 于是 `transition` 只用来处理**离散**变化（聚焦揭示、开关窗口、改列宽），
 * 那些才是过渡该干的活。
 *
 * 为什么监听挂在桌面根节点而不是 window：挂在 window 上会连 Semi 弹层、
 * 甚至页面其它区域的横向滚动一起劫持。桌面根节点是全屏的，且窗口都是它的
 * 后代，覆盖范围已经够用，作用域又干净。
 */

/** 手势结束的判定：这么久没有新的滚轮事件就算停了 */
const SETTLE_MS = 120;
/** deltaMode 为单位换算。行 ≈ 16px；「页」没有横轴的合理解释，给个整数跳步 */
const LINE_PX = 16;
const PAGE_PX = 120;

export function useStripScroll(
  rootRef: RefObject<HTMLElement | null>,
  layout: LayoutResult,
  commit: (x: number) => void,
): void {
  const layoutRef = useRef(layout);
  /** 手势期间的实时偏移（绝对量，不是增量） */
  const live = useRef(layout.scrollX);
  const dragging = useRef(false);
  const frame = useRef(0);
  const timer = useRef(0);

  useLayoutEffect(() => {
    layoutRef.current = layout;
    // 手势进行中不能被外面的重渲染把实时值冲掉；提交之后正好借这里对齐到
    // 钳制后的真实值（请求值可能超出 maxScroll）
    if (!dragging.current) live.current = layout.scrollX;
  });

  /** 把「相对已提交几何的临时位移」写到所有平铺窗口上 */
  const shiftTo = useCallback(
    (offset: number) => {
      const els = rootRef.current?.querySelectorAll<HTMLElement>('.window--tiled');
      if (!els) return;
      const transform = offset === 0 ? '' : `translate3d(${offset}px, 0, 0)`;
      els.forEach((el) => {
        el.style.transform = transform;
      });
    },
    [rootRef],
  );

  const settle = useCallback(() => {
    timer.current = 0;
    if (frame.current !== 0) {
      window.cancelAnimationFrame(frame.current);
      frame.current = 0;
    }

    const target = live.current;
    dragging.current = false;

    /*
     * flushSync 是这里的关键。新几何必须**先**进 DOM，撤掉临时位移才是无缝的。
     * 不能改成「等下一次渲染的 layout effect 去清 transform」：SCROLL_SET 有可能
     * 被钳回原值，于是 reducer 返回同一个 state、React 直接 bail out，那个 effect
     * 永远不会跑，临时的 transform 就永久留在 DOM 上了。
     */
    flushSync(() => commit(target));

    shiftTo(0);
    document.body.classList.remove('wm-scrolling');
  }, [commit, shiftTo]);

  useEffect(() => {
    const root = rootRef.current;
    if (!root) return undefined;

    const onWheel = (e: WheelEvent) => {
      const l = layoutRef.current;
      if (l.maxScroll <= 0) return; // 条带放得下，没得滚
      if (e.ctrlKey) return; // 捏合缩放放行
      // 纵向留给应用内容。终端的 .term__scroll 是真的滚动容器，劫持它会毁掉它
      if (Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;

      let d = e.deltaX;
      if (e.deltaMode === 1) d *= LINE_PX;
      else if (e.deltaMode === 2) d *= PAGE_PX;

      const from = dragging.current ? live.current : l.scrollX;
      const next = Math.min(Math.max(from + d, 0), l.maxScroll);
      // 已经到头了：不 preventDefault，把事件让回去，免得连浏览器的横向手势一起吃掉
      if (next === from) return;

      e.preventDefault();
      live.current = next;
      dragging.current = true;
      document.body.classList.add('wm-scrolling');

      if (frame.current === 0) {
        frame.current = window.requestAnimationFrame(() => {
          frame.current = 0;
          // 位移是相对**已提交**的几何算的，那些 left 里已经烘进了 layout.scrollX
          shiftTo(layoutRef.current.scrollX - live.current);
        });
      }

      if (timer.current !== 0) window.clearTimeout(timer.current);
      timer.current = window.setTimeout(settle, SETTLE_MS);
    };

    root.addEventListener('wheel', onWheel, { passive: false });
    return () => {
      root.removeEventListener('wheel', onWheel);
      if (timer.current !== 0) window.clearTimeout(timer.current);
      if (frame.current !== 0) window.cancelAnimationFrame(frame.current);
      timer.current = 0;
      frame.current = 0;
      document.body.classList.remove('wm-scrolling');
      shiftTo(0);
    };
  }, [rootRef, shiftTo, settle]);
}
