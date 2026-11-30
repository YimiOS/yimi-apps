import { IconClose, IconSearch } from '@douyinfe/semi-icons';
import { Empty, Input, Typography } from '@douyinfe/semi-ui';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { PointerEvent as ReactPointerEvent } from 'react';
import { AppGlyph, AppTile } from '../ui/AppIcon';
import { APP_META, DOCK_ORDER } from '../wm/appMeta';
import { useWmActions, useWmState } from '../wm/context';
import type { AppId, WindowModel } from '../wm/types';
import './Activities.css';

const { Text } = Typography;

export interface ActivitiesProps {
  onClose: () => void;
}

interface WindowCardProps {
  model: WindowModel;
  onActivate: (id: string) => void;
  onClose: (id: string) => void;
}

function WindowCard({ model, onActivate, onClose }: WindowCardProps) {
  return (
    /*
     * 用 div 而不是 button：卡片里还要放一个「关闭」按钮，button 里嵌 button
     * 是无效 HTML，浏览器会把内层拆出去。这里用 role/tabIndex 补回键盘可达性。
     */
    <div
      className="activities__win"
      role="button"
      tabIndex={0}
      aria-label={model.title}
      onClick={() => onActivate(model.id)}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          onActivate(model.id);
        }
      }}
    >
      <div className="activities__win-head">
        <AppTile appId={model.appId} size={20} />
        <span className="activities__win-title">{model.title}</span>
        <button
          type="button"
          className="activities__win-close"
          aria-label={`关闭 ${model.title}`}
          onClick={(e) => {
            // 关窗口不能顺带把卡片也激活了
            e.stopPropagation();
            onClose(model.id);
          }}
        >
          <IconClose />
        </button>
      </div>
      <div className="activities__win-body">
        <AppGlyph appId={model.appId} size={40} />
      </div>
    </div>
  );
}

/**
 * 活动概览（Super 键 / Alt+F1 / 点「活动」）。
 *
 * 由 Desktop **条件渲染**（关掉就卸载），所以搜索词、滚动位置这些局部状态
 * 天然每次打开都是全新的，不需要「关闭时清空」的 effect。
 *
 * 窗口缩略图刻意**不渲染真实的应用内容**：那意味着把每个应用再实例化一遍，
 * 开销大且会和窗口里的那个实例状态分叉。这里用「应用色 + 字形」的抽象缩略图，
 * 交互语义（点一下回到那个窗口、右上角关掉）完全一致。
 */
export function Activities({ onClose }: ActivitiesProps) {
  const { windows } = useWmState();
  const actions = useWmActions();
  const [query, setQuery] = useState('');
  const searchRef = useRef<HTMLInputElement>(null);

  // 挂载后把焦点放到搜索框（等一帧，让浮层先完成布局）
  useEffect(() => {
    const id = window.setTimeout(() => searchRef.current?.focus(), 30);
    return () => window.clearTimeout(id);
  }, []);

  const apps = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return DOCK_ORDER;
    return DOCK_ORDER.filter((id) => {
      const meta = APP_META[id];
      return meta.title.toLowerCase().includes(q) || meta.description.toLowerCase().includes(q);
    });
  }, [query]);

  const activateWindow = useCallback(
    (id: string) => {
      actions.focus(id);
      onClose();
    },
    [actions, onClose],
  );

  const openApp = useCallback(
    (appId: AppId) => {
      actions.openApp(appId);
      onClose();
    },
    [actions, onClose],
  );

  /*
   * 点空白处退回桌面。判断写在「目标就是背景容器本身」上 —— 卡片、搜索框、
   * 工作区条自己会吃掉事件，所以只有真正点在背景上才会命中。
   */
  const handleBackdrop = useCallback(
    (e: ReactPointerEvent<HTMLDivElement>) => {
      const el = e.target as HTMLElement;
      if (el.classList.contains('activities') || el.classList.contains('activities__scroll')) {
        onClose();
      }
    },
    [onClose],
  );

  return (
    <div
      className="activities"
      role="dialog"
      aria-modal="true"
      aria-label="活动概览"
      onPointerDown={handleBackdrop}
    >
      <div className="activities__search">
        <Input
          ref={searchRef}
          size="large"
          prefix={<IconSearch />}
          placeholder="搜索应用"
          value={query}
          onChange={setQuery}
          showClear
          onKeyDown={(e) => {
            if (e.key === 'Enter' && apps.length > 0) openApp(apps[0]);
          }}
        />
      </div>

      <div className="activities__scroll" onPointerDown={handleBackdrop}>
        <section className="activities__section">
          <h2 className="activities__heading">窗口</h2>
          {windows.length === 0 ? (
            <Text type="tertiary" size="small">
              当前没有打开的窗口
            </Text>
          ) : (
            <div className="activities__wins">
              {windows.map((model) => (
                <WindowCard
                  key={model.id}
                  model={model}
                  onActivate={activateWindow}
                  onClose={actions.close}
                />
              ))}
            </div>
          )}
        </section>

        <section className="activities__section">
          <h2 className="activities__heading">
            应用
            <span className="activities__count">{apps.length}</span>
          </h2>
          {apps.length === 0 ? (
            <Empty title="没有匹配的应用" description="试试「文件」「终端」或「设置」" />
          ) : (
            <div className="activities__apps">
              {apps.map((appId) => (
                <button
                  key={appId}
                  type="button"
                  className="activities__app"
                  onClick={() => openApp(appId)}
                >
                  <AppTile appId={appId} size={52} />
                  <span className="activities__app-name">{APP_META[appId].title}</span>
                </button>
              ))}
            </div>
          )}
        </section>
      </div>

    </div>
  );
}
