import { IconBell, IconRefresh, IconServer, IconSetting } from '@douyinfe/semi-icons';
import { Button } from '@douyinfe/semi-ui';
import { MonthCalendar, eventsForMonth, formatDateLong } from '@yimi/calendar';
import { useMemo } from 'react';
import type { ReactNode } from 'react';
import { useWmActions } from '../wm/context';
import { AppId } from '../wm/types';
import { formatAgo } from './dateFormat';
import './panels.css';

interface Notice {
  key: string;
  icon: ReactNode;
  title: string;
  /** 距今多少分钟 */
  minutes: number;
  appId?: AppId;
}

const NOTICES: Notice[] = [
  {
    key: 'n1',
    icon: <IconRefresh />,
    title: '软件更新已就绪：共 4 个更新可安装',
    minutes: 12,
    appId: AppId.Settings,
  },
  {
    key: 'n2',
    icon: <IconServer />,
    title: '系统监视器：内存占用已超过 70%',
    minutes: 47,
    appId: AppId.Monitor,
  },
  {
    key: 'n3',
    icon: <IconBell />,
    title: '文本编辑器：待办.txt 尚未保存',
    minutes: 96,
    appId: AppId.Editor,
  },
  {
    key: 'n4',
    icon: <IconSetting />,
    title: '已连接到网络 semi-net-5G',
    minutes: 180,
  },
];

export interface CalendarPanelProps {
  onClose: () => void;
}

/**
 * 时钟弹层：月历 + 通知列表。
 *
 * 这个弹层以后要改成小组件容器，所以只保留「弹层外壳 + 通知列表」这两件属于外壳
 * 的事；月历本身从 @yimi/calendar 拿。不给 onDisplayChange，于是不渲染导航条 ——
 * 弹层只显示当月，翻月是日历窗口的事。
 */
export function CalendarPanel({ onClose }: CalendarPanelProps) {
  const actions = useWmActions();
  const now = useMemo(() => new Date(), []);

  /** 当月锚在「今天 / 明天」，保证任何日子打开都能看到事件 */
  const events = useMemo(() => eventsForMonth(now, now), [now]);

  const openApp = (appId: AppId) => {
    actions.openApp(appId);
    onClose();
  };

  return (
    <div className="dsk-panel__body">
      <div className="dsk-panel__title">{formatDateLong(now)}</div>

      <div className="dsk-panel__calendar">
        <MonthCalendar displayValue={now} events={events} height={252} compact />
      </div>

      <div className="dsk-panel__title">通知</div>
      <div className="notice-list">
        {NOTICES.map((notice) => (
          <div
            key={notice.key}
            className="notice"
            role={notice.appId ? 'button' : undefined}
            tabIndex={notice.appId ? 0 : undefined}
            onClick={notice.appId ? () => openApp(notice.appId as AppId) : undefined}
            onKeyDown={
              notice.appId
                ? (e) => {
                    if (e.key === 'Enter' || e.key === ' ') openApp(notice.appId as AppId);
                  }
                : undefined
            }
          >
            <span className="notice__icon">{notice.icon}</span>
            <span className="notice__text">
              <span className="notice__title">{notice.title}</span>
              <span className="notice__meta">
                {formatAgo(new Date(now.getTime() - notice.minutes * 60000), now)}
              </span>
            </span>
          </div>
        ))}
      </div>

      <div className="qs__footer">
        <Button theme="borderless" type="tertiary" onClick={onClose}>
          全部清除
        </Button>
        <span className="qs__footer-spacer" />
        <Button
          theme="borderless"
          type="tertiary"
          icon={<IconSetting />}
          onClick={() => openApp(AppId.Settings)}
        >
          通知设置
        </Button>
      </div>
    </div>
  );
}
