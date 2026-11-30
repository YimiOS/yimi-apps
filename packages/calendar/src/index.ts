/*
 * 日历包的公开面。
 *
 * `MonthCalendar` 与 `CalendarApp` 都要出去：前者给顶栏弹层用（它只要月历，
 * 通知列表留在外壳），后者是窗口应用本体。
 *
 * 领域数据与格式化也导出 —— 消费方要按自己的口径筛日程时用得着，而且它们不
 * 依赖任何 JSX，导出不会把视图层拖过去。
 */
export { MonthCalendar } from './MonthCalendar';
export type { MonthCalendarProps } from './MonthCalendar';
export { CalendarApp } from './CalendarApp';
export { eventsForMonth, eventsOn } from './events';
export type { DayEvent, EventTone } from './events';
export { formatDateLong, formatMonth } from './dateFormat';
