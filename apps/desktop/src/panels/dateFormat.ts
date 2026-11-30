/*
 * 顶栏与时钟弹层共用的日期格式化。
 *
 * 刻意不用 Intl：中文环境下「周一 10月13日」这种混排格式各家实现细节不一致，
 * 而定死在这里只有几行，结果稳定可预期。
 *
 * 日历那一份（formatDateLong / formatMonth）已经跟着 @yimi/calendar 走了，
 * 这里只留外壳自己在用的：顶栏时钟、顶栏日期、通知的相对时间。
 */

const WEEKDAYS_SHORT = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'];

export function pad2(value: number): string {
  return value < 10 ? `0${value}` : String(value);
}

/** 顶栏中间的时钟：16:16 */
export function formatClock(date: Date): string {
  return `${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

/** 顶栏中间的日期：周一 10月13日 */
export function formatDateShort(date: Date): string {
  return `${WEEKDAYS_SHORT[date.getDay()]} ${date.getMonth() + 1}月${date.getDate()}日`;
}

/** 相对时间，用于通知列表 */
export function formatAgo(date: Date, now: Date): string {
  const minutes = Math.floor((now.getTime() - date.getTime()) / 60000);
  if (minutes < 1) return '刚刚';
  if (minutes < 60) return `${minutes} 分钟前`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} 小时前`;
  return `${Math.floor(hours / 24)} 天前`;
}
