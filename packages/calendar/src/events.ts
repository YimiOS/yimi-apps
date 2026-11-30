/*
 * 日历的事件数据。
 *
 * 全是假的 —— 真实日历要接系统日历 / CalDAV，那是 OS 集成，按项目约定归 Linux 侧。
 * 这里只保证一件事：随便翻到哪个月，都有东西可看。
 *
 * 刻意只回**纯数据**、不碰 JSX：事件条的类名与配色是视图层的事，由 MonthCalendar
 * 在往 Semi 的 EventObject 上转换时渲染。这样这个文件可以被当成领域数据来测。
 */

/** 事件条的语义色。对应 CSS 里的 .cal-event--<tone>。 */
export type EventTone = 'primary' | 'warning';

export interface DayEvent {
  /** 该月内的第几天（1 起） */
  day: number;
  title: string;
  /**
   * 展示用的时间范围文案。
   *
   * 存的是文案而不是两个 Date —— 数据本身就是假的，把它造成 Date 只会在
   * 视图层再格式化回来，多一次往返。
   */
  time: string;
  tone: EventTone;
}

function daysInMonth(year: number, month: number): number {
  // 第 0 天 = 上个月的最后一天
  return new Date(year, month + 1, 0).getDate();
}

/**
 * 给「正在看的这个月」编两个日程。
 *
 * 当月锚在**今天 / 明天**，别的月份锚在 12 号 / 20 号。这两个锚点的分工是有原因的：
 * 顶栏弹层只显示当月，于是它的两个标记落在今天 / 明天，和抽包之前一模一样；
 * 日历应用能翻月，锚在固定日子才不至于一翻过去就一片空白。
 *
 * @param view  正在显示的月份（只取年月，日忽略）
 * @param today 今天，用来判断 view 是不是当月
 */
export function eventsForMonth(view: Date, today: Date): DayEvent[] {
  const last = daysInMonth(view.getFullYear(), view.getMonth());
  const isCurrentMonth =
    view.getFullYear() === today.getFullYear() && view.getMonth() === today.getMonth();

  const anchors = isCurrentMonth ? [today.getDate(), today.getDate() + 1] : [12, 20];
  // 当月最后一天打开时「明天」会溢出到下个月，夹回本月末尾（与原实现一致）
  const [first, second] = anchors.map((day) => Math.min(day, last));

  return [
    { day: first, title: '项目评审', time: '09:00 – 10:00', tone: 'primary' },
    { day: second, title: '发布检查', time: '14:00 – 15:30', tone: 'warning' },
  ];
}

/** 某个日期落在哪些事件上。跨月时一律没有 —— 调用方不必自己判断月份。 */
export function eventsOn(events: DayEvent[], day: Date, month: Date): DayEvent[] {
  const sameMonth =
    day.getFullYear() === month.getFullYear() && day.getMonth() === month.getMonth();
  return sameMonth ? events.filter((event) => event.day === day.getDate()) : [];
}
