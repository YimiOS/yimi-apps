import { APP_META } from '../wm/appMeta';
import { useWmState } from '../wm/context';
import { cascadeRect, columnIndexOf } from '../wm/geometry';
import type { LayoutResult } from '../wm/geometry';
import type { WindowModel, WorkArea } from '../wm/types';
import { WindowFrame } from './WindowFrame';

export interface WindowLayerProps {
  /** Desktop 算好的一份条带布局，全层共用（见 desktop/Desktop.tsx） */
  layout: LayoutResult;
  /** 只用于兜底几何，见下面的 fallbackRect */
  area: WorkArea;
}

/*
 * 两种形态在正常路径下都必定有几何：平铺的来自 columnLayout（它给每个成员都发
 * rect，包括被最小化的），浮窗的 rect 在 TOGGLE_FLOATING 里赋值。
 *
 * 兜底不是装饰性的防御 —— 缺了几何的窗口会变成 0×0，既看不见也点不到，用户
 * 只能刷新页面。宁可让它出现在屏幕中间，至少还能拖、还能关。
 */
function fallbackRect(model: WindowModel, area: WorkArea) {
  return cascadeRect(APP_META[model.appId].defaultSize, area, 0);
}

/**
 * 把窗口列表映射成窗口外壳。
 *
 * **所有窗口渲染在一个扁平列表里，同一个父节点下。** 这是硬约束，也是整个
 * 设计存在的唯一理由：WindowFrame 在平铺 ⇄ 浮窗切换时**绝不能更换父节点**，
 * 否则 React 会卸载重挂，终端里的命令历史、编辑器的标签页会全部丢掉。
 * 任何 `{tiled.map()}{floating.map()}` 式的条件分组都会毁掉它 —— 想按平铺/浮窗
 * 分组时请先回到这里看这段注释。
 *
 * WindowFrame 是 memo 的（比较器比的是 rect 的四个标量，不是对象引用），且
 * reducer 保证「未被改动的窗口保持同一对象引用」，所以拖动一个窗口、滚动条带
 * 时其余窗口不会被重渲染 —— 这是本项目不引入选择器库的底气。
 * 比较器必须比标量：columnLayout 每次都会造全新的 Rect 对象，比引用会让 memo
 * 彻底失效。
 */
export function WindowLayer({ layout, area }: WindowLayerProps) {
  const { windows, columns, focusedId } = useWmState();

  if (windows.length === 0) return null;

  return (
    <>
      {windows.map((model) => {
        // 最大化 = 所在列的比例是 1。浮窗没有这个概念
        const colIndex = columnIndexOf(columns, model.id);
        const columnMaximized =
          !model.floating && colIndex >= 0 && Math.abs(columns[colIndex].proportion - 1) < 1e-3;

        const rect = model.floating
          ? (model.rect ?? fallbackRect(model, area))
          : (layout.rects.get(model.id) ?? fallbackRect(model, area));

        return (
          <WindowFrame
            key={model.id}
            model={model}
            rect={rect}
            isFocused={model.id === focusedId}
            columnMaximized={columnMaximized}
          />
        );
      })}
    </>
  );
}
