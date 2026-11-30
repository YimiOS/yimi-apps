import { IconApps } from '@douyinfe/semi-icons';
import { Dropdown, Tooltip } from '@douyinfe/semi-ui';
import type { DropDownMenuItem } from '@douyinfe/semi-ui/lib/es/dropdown';
import { useCallback, useMemo } from 'react';
import { AppTile } from '../ui/AppIcon';
import { APP_META, DOCK_ORDER } from '../wm/appMeta';
import { useWmActions, useWmState } from '../wm/context';
import type { AppId, Column, WindowModel } from '../wm/types';
import './Dock.css';

export interface DockProps {
  overview: boolean;
  onToggleOverview: () => void;
}

/**
 * 按条带顺序排窗口：列从左到右、列内自上而下，浮窗垫底（按 z）。
 * 数组末尾即「最近用过的那一个」。
 *
 * 不再按 z 排序：z 只决定浮窗之间谁盖住谁，平铺窗口的 z 是带内重编号的产物，
 * 跟「哪个离用户更近」没有关系 —— 用它排序会挑出一个条带另一端的窗口。
 */
function stripOrder(windows: WindowModel[], columns: Column[]): WindowModel[] {
  const byId = new Map(windows.map((w) => [w.id, w]));
  const out: WindowModel[] = [];
  for (const column of columns) {
    for (const id of column.windowIds) {
      const w = byId.get(id);
      if (w) out.push(w);
    }
  }
  for (const w of [...windows].sort((a, b) => a.z - b.z)) {
    if (w.floating) out.push(w);
  }
  return out;
}

const lastOf = (list: WindowModel[]): WindowModel | null =>
  list.length > 0 ? list[list.length - 1] : null;

/**
 * 左侧 Dock。
 *
 * 点击语义对齐 GNOME：未运行则启动；已聚焦则最小化；已运行但不在前台则把它
 * 提到最前（全部最小化时改为恢复最近的一个）。运行中指示点是「有没有窗口」，
 * 聚焦态再把点拉宽一点，只用 --semi-color-white 与透明度表达。
 */
export function Dock({ overview, onToggleOverview }: DockProps) {
  const { windows, columns, focusedId } = useWmState();
  const actions = useWmActions();

  /** appId → 该应用的窗口列表，按条带顺序（末尾最近） */
  const byApp = useMemo(() => {
    const map = new Map<AppId, WindowModel[]>();
    for (const w of stripOrder(windows, columns)) {
      const list = map.get(w.appId);
      if (list) list.push(w);
      else map.set(w.appId, [w]);
    }
    return map;
  }, [windows, columns]);

  const focusedApp = useMemo(() => {
    const target = windows.find((w) => w.id === focusedId);
    return target && !target.minimized ? target.appId : null;
  }, [windows, focusedId]);

  const activate = useCallback(
    (appId: AppId) => {
      if (overview) onToggleOverview();

      const list = byApp.get(appId);
      if (!list || list.length === 0) {
        actions.openApp(appId);
        return;
      }

      const focused = list.find((w) => w.id === focusedId && !w.minimized);
      if (focused) {
        actions.minimize(focused.id);
        return;
      }

      const visible = lastOf(list.filter((w) => !w.minimized));
      if (visible) {
        actions.focus(visible.id);
        return;
      }

      const any = lastOf(list);
      if (any) actions.toggleMinimize(any.id);
    },
    [actions, byApp, focusedId, onToggleOverview, overview],
  );

  const menuFor = useCallback(
    (appId: AppId): DropDownMenuItem[] => {
      const list = byApp.get(appId) ?? [];
      return [
        { node: 'title', name: APP_META[appId].title },
        {
          node: 'item',
          name: '新建窗口',
          disabled: APP_META[appId].singleInstance && list.length > 0,
          onClick: () => actions.openApp(appId),
        },
        {
          node: 'item',
          name: '最小化全部窗口',
          disabled: list.length === 0,
          onClick: () => list.forEach((w) => actions.minimize(w.id)),
        },
        {
          node: 'item',
          name: '关闭全部窗口',
          disabled: list.length === 0,
          onClick: () => list.forEach((w) => actions.close(w.id)),
        },
        { node: 'divider' },
        { node: 'item', name: APP_META[appId].description, disabled: true },
      ];
    },
    [actions, byApp],
  );

  return (
    <div className="dock" role="toolbar" aria-orientation="vertical" aria-label="程序坞">
      <div className="dock__panel">
        {DOCK_ORDER.map((appId) => {
          const meta = APP_META[appId];
          const count = byApp.get(appId)?.length ?? 0;
          const running = count > 0;
          const active = focusedApp === appId;

          return (
            /*
             * 右键菜单挂在最外层的 div 上，而不是挂到 Tooltip 或 button 上：
             * Semi 的 Dropdown/Tooltip 都会 clone 直接子元素并注入 ref 与事件，
             * 中间隔一层真实 DOM 节点后，两者各管各的，不会互相覆盖处理器。
             */
            <Dropdown
              key={appId}
              trigger="contextMenu"
              position="right"
              menu={menuFor(appId)}
            >
              <div className="dock__slot">
                <Tooltip content={meta.title} position="right">
                  <button
                    type="button"
                    className={`dock__item${active ? ' dock__item--active' : ''}`}
                    aria-label={meta.title}
                    onClick={() => activate(appId)}
                  >
                    <AppTile appId={appId} size={40} />
                    <span
                      className={`dock__dot${running ? ' dock__dot--on' : ''}${active ? ' dock__dot--active' : ''}`}
                    />
                  </button>
                </Tooltip>
              </div>
            </Dropdown>
          );
        })}

        <span className="dock__separator" />

        <div className="dock__slot">
          <Tooltip content="显示应用程序" position="right">
            <button
              type="button"
              className={`dock__item dock__item--apps${overview ? ' dock__item--active' : ''}`}
              aria-label="显示应用程序"
              aria-pressed={overview}
              onClick={onToggleOverview}
            >
              <span className="dock__apps-glyph">
                <IconApps />
              </span>
              <span className="dock__dot" />
            </button>
          </Tooltip>
        </div>
      </div>
    </div>
  );
}
