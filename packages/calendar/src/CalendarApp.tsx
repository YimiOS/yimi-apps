import { useMemo, useState } from 'react';
import { MonthCalendar } from './MonthCalendar';
import { formatDateLong } from './dateFormat';
import { eventsForMonth, eventsOn } from './events';
import './calendar.css';

/*
 * 日历应用：左边月历，右边所选那天的日程。
 *
 * 左右分栏而不是上下堆叠：窗口默认 900×620，月历拉满这个宽度会让每个格子宽得
 * 离谱，而且上下堆叠时下方列表要跨满 900px，和上面一块方方正正的月历对不齐。
 *
 * 数据仍然是假的（见 events.ts）。不接真实日历是刻意的 —— 那属于 OS 集成。
 */

/** 选中的那一天，以及正在看的那个月，是两份**独立**的状态。 */
export function CalendarApp() {
  const today = useMemo(() => new Date(), []);
  const [cursor, setCursor] = useState(() => new Date());
  const [selected, setSelected] = useState(() => new Date());

  const events = useMemo(() => eventsForMonth(cursor, today), [cursor, today]);
  const dayEvents = useMemo(() => eventsOn(events, selected, cursor), [events, selected, cursor]);

  const handleDisplayChange = (next: Date) => {
    setCursor(next);
    /*
     * 换月之后原来的选中日已经不在视图里了，得把它挪进新月份，否则右栏会停在
     * 一个看不见的日期上。落点取最自然的那个：翻回当月就回今天，否则落到 1 号。
     */
    const isCurrentMonth =
      next.getFullYear() === today.getFullYear() && next.getMonth() === today.getMonth();
    setSelected(isCurrentMonth ? today : new Date(next.getFullYear(), next.getMonth(), 1));
  };

  return (
    <div className="cal-app">
      <div className="cal-app__calendar">
        <MonthCalendar
          displayValue={cursor}
          events={events}
          onSelect={setSelected}
          onDisplayChange={handleDisplayChange}
          height={376}
        />
      </div>

      <div className="cal-app__agenda">
        <div className="cal-app__agenda-title">{formatDateLong(selected)}</div>

        {dayEvents.length === 0 ? (
          <div className="cal-app__empty">这一天没有日程</div>
        ) : (
          <div className="cal-app__agenda-list">
            {dayEvents.map((event) => (
              <div className={`cal-app__event cal-app__event--${event.tone}`} key={event.title}>
                <span className="cal-app__event-dot" />
                <span className="cal-app__event-body">
                  <span className="cal-app__event-title">{event.title}</span>
                  <span className="cal-app__event-time">{event.time}</span>
                </span>
              </div>
            ))}
          </div>
        )}

        <div className="cal-app__hint">日程数据是示例，尚未接入系统日历</div>
      </div>
    </div>
  );
}
