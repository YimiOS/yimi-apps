import { IconChevronLeft, IconChevronRight } from '@douyinfe/semi-icons';
import { Button, Calendar } from '@douyinfe/semi-ui';
import { useMemo } from 'react';
import type { ComponentProps } from 'react';
import { formatMonth } from './dateFormat';
import type { DayEvent } from './events';
import './calendar.css';

/** Semi 的 EventObject，从组件 props 里取，避免深链到 semi-foundation 的构建产物 */
type SemiEvent = NonNullable<ComponentProps<typeof Calendar>['events']>[number];

export interface MonthCalendarProps {
  /** 显示哪个月。只取年月，日忽略。 */
  displayValue: Date;
  /** 该月要标出来的日程 */
  events?: DayEvent[];
  /** 用户点了某个格子。不传就只是展示。 */
  onSelect?: (date: Date) => void;
  /**
   * 换月。**不传就不渲染导航条** —— 顶栏弹层就是这样，它只需要当月。
   */
  onDisplayChange?: (date: Date) => void;
  /** 网格高度（px） */
  height?: number;
  /** 窄容器（顶栏弹层的 360px）下把字号收一档 */
  compact?: boolean;
}

function shiftMonth(view: Date, delta: number): Date {
  // 落到 1 号：否则 8 月 31 日 +1 个月会溢出成 10 月 1 日，直接跳月
  return new Date(view.getFullYear(), view.getMonth() + delta, 1);
}

/**
 * 月历。顶栏弹层与日历窗口共用这一个。
 *
 * 关于 `displayValue`：Semi 的 Calendar 在这个版本里**没有任何换月 UI**
 * （没有 Select、没有箭头、没有 setMonth），`displayValue` 只被拿来算
 * `startOfMonth` / `isSameMonth`，是纯粹的受控显示值。所以「受控会不会锁死
 * 月份导航」这个顾虑不成立 —— 根本没有导航可锁。换月要自己造，就是下面这条。
 */
export function MonthCalendar({
  displayValue,
  events,
  onSelect,
  onDisplayChange,
  height = 320,
  compact = false,
}: MonthCalendarProps) {
  const year = displayValue.getFullYear();
  const month = displayValue.getMonth();

  /*
   * Semi 只认 EventObject（children 是 ReactNode），我们对外只暴露纯数据的
   * DayEvent。转换就落在这一个地方：要换掉 Semi 或换成别的月历实现，只改这里。
   */
  const semiEvents = useMemo<SemiEvent[]>(
    () =>
      (events ?? []).map((event) => ({
        key: `${year}-${month}-${event.day}-${event.title}`,
        start: new Date(year, month, event.day, 9, 0, 0),
        end: new Date(year, month, event.day, 10, 0, 0),
        allDay: true,
        children: <div className={`cal-event cal-event--${event.tone}`}>{event.title}</div>,
      })),
    [events, year, month],
  );

  const classes = `cal-view${compact ? ' cal-view--compact' : ''}`;

  return (
    <div className={classes}>
      {onDisplayChange ? (
        <div className="cal-view__nav">
          <Button
            icon={<IconChevronLeft />}
            theme="borderless"
            type="tertiary"
            size="small"
            aria-label="上个月"
            onClick={() => onDisplayChange(shiftMonth(displayValue, -1))}
          />
          <span className="cal-view__nav-title">{formatMonth(displayValue)}</span>
          <Button
            icon={<IconChevronRight />}
            theme="borderless"
            type="tertiary"
            size="small"
            aria-label="下个月"
            onClick={() => onDisplayChange(shiftMonth(displayValue, 1))}
          />
          <span className="cal-view__spacer" />
          <Button
            theme="borderless"
            type="tertiary"
            size="small"
            onClick={() => onDisplayChange(new Date())}
          >
            今天
          </Button>
        </div>
      ) : null}

      <Calendar
        mode="month"
        displayValue={displayValue}
        events={semiEvents}
        markWeekend
        height={height}
        onClick={(_e, date) => onSelect?.(date)}
      />
    </div>
  );
}
