import { createContext, useContext } from 'react';
import type { ThemeController } from './useTheme';

/*
 * 主题需要被顶栏、快速设置面板和「设置」应用同时读写，因此提升到 context。
 * 与 wm/context.ts 一样，这里只放 context 与 hook，组件单独成文件。
 */
export const ThemeContext = createContext<ThemeController | null>(null);

export function useThemeContext(): ThemeController {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error('useThemeContext 必须在 ThemeProvider 内部使用');
  return ctx;
}
