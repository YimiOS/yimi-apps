import type { DragSurfaceProps } from '../wm/usePointerDrag';
import { RESIZE_DIRS } from '../wm/types';
import type { ResizeDir } from '../wm/types';

export interface ResizeHandlesProps {
  handleProps: (dir: ResizeDir) => DragSurfaceProps;
}

/**
 * 8 向缩放手把。
 *
 * 手把放在窗口外框（.window）而不是视觉表面（.window__surface）里，这样
 * surface 上的 overflow: hidden 不会把它们裁掉。CSS 里四条边只有 6px 宽，
 * 四个角 14px 且层级更高，因此角落优先命中。
 */
export function ResizeHandles({ handleProps }: ResizeHandlesProps) {
  return (
    <>
      {RESIZE_DIRS.map((dir) => (
        <div
          key={dir}
          className={`window__resize window__resize--${dir}`}
          data-dir={dir}
          {...handleProps(dir)}
        />
      ))}
    </>
  );
}
