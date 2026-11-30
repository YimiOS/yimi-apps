/*
 * 日历自己的日期格式化。
 *
 * 和 panels/dateFormat.ts 长得像是有意的，但两者不共用：那份服务顶栏时钟与通知
 * 列表（HH:mm、"12 分钟前"），属于外壳；这份服务日历视图，随日历包走。为了两三个
 * 几行的纯函数去建一条「外壳 ↔ 日历包」的依赖，方向怎么定都别扭，不如各留一份。
 *
 * 刻意不用 Intl：中文环境下「周一 10月13日」这种混排各家实现细节不一致，
 * 而定死在这里只有几行，结果稳定可预期。
 */

const WEEKDAYS_LONG = [
  '星期日',
  '星期一',
  '星期二',
  '星期三',
  '星期四',
  '星期五',
  '星期六',
];

/** 日程列表的标题：2026 年 10 月 13 日 星期一 */
export function formatDateLong(date: Date): string {
  return `${date.getFullYear()} 年 ${date.getMonth() + 1} 月 ${date.getDate()} 日 ${WEEKDAYS_LONG[date.getDay()]}`;
}

/** 月历导航条上的月份：2026 年 10 月 */
export function formatMonth(view: Date): string {
  return `${view.getFullYear()} 年 ${view.getMonth() + 1} 月`;
}
