import type { ReactNode } from 'react';
import { ThemeContext } from './context';
import { useTheme } from './useTheme';

export function ThemeProvider({ children }: { children: ReactNode }) {
  const controller = useTheme();
  return <ThemeContext.Provider value={controller}>{children}</ThemeContext.Provider>;
}
