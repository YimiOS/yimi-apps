import { useEffect, useState } from 'react';

export interface Viewport {
  w: number;
  h: number;
}

/**
 * 视口尺寸。桌面布局全部按视口计算（顶栏、Dock 占位、贴靠区域），
 * 所以浏览器窗口缩放时要跟着更新，否则最大化/贴靠会算错。
 */
export function useViewport(): Viewport {
  const [size, setSize] = useState<Viewport>(() => ({
    w: window.innerWidth,
    h: window.innerHeight,
  }));

  useEffect(() => {
    const onResize = () => setSize({ w: window.innerWidth, h: window.innerHeight });
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  return size;
}
