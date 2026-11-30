/*
 * 「减少动效」开关。
 *
 * 系统级的 `prefers-reduced-motion` 由 index.css 的媒体查询处理；这里额外提供
 * 一个应用内的开关，两者共用同一组降级声明（`body.dsk-reduce-motion`）。
 * 效果是全局的：覆盖的是 Semi 自己的动效 token，所以所有 Semi 组件一起降级。
 */

const STORAGE_KEY = 'semi-desktop-reduce-motion';

/** 应用内开关的类名，需与 index.css 中的选择器保持一致。 */
export const REDUCE_MOTION_CLASS = 'dsk-reduce-motion';

/** 读过内存里的值就记住，避免每次读 localStorage 都把系统偏好再问一遍。 */
let cached: boolean | null = null;

export function readReduceMotion(): boolean {
  if (cached !== null) return cached;
  const saved = window.localStorage.getItem(STORAGE_KEY);
  cached = saved === null ? window.matchMedia('(prefers-reduced-motion: reduce)').matches : saved === 'true';
  return cached;
}

export function applyReduceMotion(reduced: boolean): void {
  cached = reduced;
  document.body.classList.toggle(REDUCE_MOTION_CLASS, reduced);
  window.localStorage.setItem(STORAGE_KEY, String(reduced));
}

/** 系统是否本身就要求减少动效 —— 用于在设置里给出提示。 */
export function systemPrefersReducedMotion(): boolean {
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}
