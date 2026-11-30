import { IconVolume1, IconVolume2, IconVolumeSilentStroked, IconWifi } from '@douyinfe/semi-icons';
import { Popover } from '@douyinfe/semi-ui';
import { useEffect, useState } from 'react';
import { useSystemContext } from '../system/context';
import { BatteryGlyph } from '../ui/glyphs';
import { CalendarPanel } from './CalendarPanel';
import { QuickSettings } from './QuickSettings';
import { formatClock, formatDateShort } from './dateFormat';
import type { TrayPanel } from './types';
import './TopBar.css';

export interface TopBarProps {
  overview: boolean;
  onToggleOverview: () => void;
  panel: TrayPanel;
  onPanelChange: (panel: TrayPanel) => void;
}

/**
 * 顶栏时钟。
 *
 * 每秒醒一次但只在「分钟」变化时才 setState —— 顶栏的时钟没有秒，一分钟
 * 一次的刷新就够，也让这个 effect 的两个依赖都保持为空。
 */
function useNow(): Date {
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const id = window.setInterval(() => {
      setNow((prev) => {
        const next = new Date();
        return next.getMinutes() === prev.getMinutes() ? prev : next;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, []);

  return now;
}

/**
 * 顶栏。
 *
 * 布局贴近 GNOME/Ubuntu：左「活动」、中时钟、右托盘（网络 + 音量 + 电量）。
 * 表面是一层半透明黑（由 `rgba(var(--semi-black), α)` 派生，不写死 hex），
 * 顶栏上的白色文字因此在任意壁纸、任意主题下都读得清，也正好是 Ubuntu
 * 那种「深色玻璃条」的观感。
 *
 * 两个弹层都是**受控**的 Popover，trigger 必须是 `custom`：
 *   - `trigger="click"` 时 foundation 的点击分支只调 `show()`，而 `show()`
 *     在已展开时会直接 return，于是「再点一次按钮收起」永远不生效；
 *   - `trigger="custom"` 下 Semi 不接管触发元素，点击外部才会回调
 *     `onClickOutSide`（且会排除触发元素本身），于是可以放心地在按钮上挂
 *     自己的 onClick 做切换，两条路径不会互相打架。
 * Esc 由 Semi 的 closeOnEsc 与 Desktop 的全局快捷键共同兜住。
 */
export function TopBar({ overview, onToggleOverview, panel, onPanelChange }: TopBarProps) {
  const now = useNow();
  const system = useSystemContext();

  /** 点某个托盘按钮：已经开着就收起，否则换成它 */
  const toggle = (target: Exclude<TrayPanel, null>) => () =>
    onPanelChange(panel === target ? null : target);

  const volumeIcon =
    system.volume === 0 ? (
      <IconVolumeSilentStroked />
    ) : system.volume < 50 ? (
      <IconVolume1 />
    ) : (
      <IconVolume2 />
    );

  return (
    <nav className="topbar" aria-label="顶栏">
      <button
        type="button"
        className={`topbar__btn topbar__activities${overview ? ' topbar__btn--open' : ''}`}
        aria-pressed={overview}
        onClick={onToggleOverview}
      >
        活动
      </button>

      <Popover
        trigger="custom"
        position="bottom"
        showArrow={false}
        contentClassName="dsk-panel"
        visible={panel === 'calendar'}
        onClickOutSide={() => onPanelChange(null)}
        content={<CalendarPanel onClose={() => onPanelChange(null)} />}
      >
        <button
          type="button"
          className={`topbar__btn topbar__clock${panel === 'calendar' ? ' topbar__btn--open' : ''}`}
          aria-label="日期与通知"
          aria-expanded={panel === 'calendar'}
          onClick={toggle('calendar')}
        >
          <span className="topbar__clock-date">{formatDateShort(now)}</span>
          <span className="topbar__clock-time">{formatClock(now)}</span>
        </button>
      </Popover>

      <div className="topbar__tray">
        <Popover
          trigger="custom"
          position="bottomRight"
          showArrow={false}
          contentClassName="dsk-panel"
          visible={panel === 'quick'}
          onClickOutSide={() => onPanelChange(null)}
          content={<QuickSettings onClose={() => onPanelChange(null)} />}
        >
          <button
            type="button"
            className={`topbar__btn topbar__btn--pill${panel === 'quick' ? ' topbar__btn--open' : ''}`}
            aria-label="系统菜单"
            aria-expanded={panel === 'quick'}
            onClick={toggle('quick')}
          >
            {/* 关掉 Wi-Fi 时把图标压暗，而不是换一个语义不明的字形 */}
            <span className={`topbar__glyph${system.wifi ? '' : ' topbar__glyph--off'}`}>
              <IconWifi />
            </span>
            <span className="topbar__glyph">{volumeIcon}</span>
            <span className="topbar__glyph">
              <BatteryGlyph level={system.battery} />
            </span>
          </button>
        </Popover>
      </div>
    </nav>
  );
}
