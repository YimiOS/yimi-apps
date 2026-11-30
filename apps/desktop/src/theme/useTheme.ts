import { useCallback, useEffect, useState } from 'react';
import { Wallpaper, WALLPAPER_LIST } from './wallpaper';

/**
 * 主题：通过 `body[theme-mode='dark']` 切换，这是 Semi 约定的暗色开关。
 * 自定义样式全部走 Semi token，因此这里只负责翻转属性，不需要切换任何类名。
 */
export const ThemeMode = {
  Light: 'light',
  Dark: 'dark',
} as const;
export type ThemeMode = (typeof ThemeMode)[keyof typeof ThemeMode];

const THEME_KEY = 'semi-desktop-theme';
const WALLPAPER_KEY = 'semi-desktop-wallpaper';

function readInitialTheme(): ThemeMode {
  if (typeof window === 'undefined') return ThemeMode.Dark;
  const saved = window.localStorage.getItem(THEME_KEY);
  if (saved === ThemeMode.Light || saved === ThemeMode.Dark) return saved;
  // Ubuntu 默认是深色风格的外壳，这里跟随系统偏好
  const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
  return prefersDark ? ThemeMode.Dark : ThemeMode.Light;
}

function readInitialWallpaper(): Wallpaper {
  if (typeof window === 'undefined') return Wallpaper.Photo;
  const saved = window.localStorage.getItem(WALLPAPER_KEY);
  // 存过就用存的：只有从未选过壁纸的首次访问才会落到默认值
  const known = WALLPAPER_LIST.some((w) => w.id === saved);
  return known ? (saved as Wallpaper) : Wallpaper.Photo;
}

export interface ThemeController {
  theme: ThemeMode;
  isDark: boolean;
  setTheme: (mode: ThemeMode) => void;
  toggleTheme: () => void;
  wallpaper: Wallpaper;
  setWallpaper: (wallpaper: Wallpaper) => void;
}

export function useTheme(): ThemeController {
  const [theme, setThemeState] = useState<ThemeMode>(readInitialTheme);
  const [wallpaper, setWallpaperState] = useState<Wallpaper>(readInitialWallpaper);

  useEffect(() => {
    const body = document.body;
    if (theme === ThemeMode.Dark) {
      body.setAttribute('theme-mode', ThemeMode.Dark);
    } else {
      body.removeAttribute('theme-mode');
    }
    // 让原生控件（滚动条等）也跟着切换
    body.style.colorScheme = theme;
    window.localStorage.setItem(THEME_KEY, theme);
  }, [theme]);

  useEffect(() => {
    window.localStorage.setItem(WALLPAPER_KEY, wallpaper);
  }, [wallpaper]);

  const setTheme = useCallback((mode: ThemeMode) => {
    setThemeState(mode);
  }, []);

  const toggleTheme = useCallback(() => {
    setThemeState((prev) => (prev === ThemeMode.Dark ? ThemeMode.Light : ThemeMode.Dark));
  }, []);

  const setWallpaper = useCallback((next: Wallpaper) => {
    setWallpaperState(next);
  }, []);

  return { theme, isDark: theme === ThemeMode.Dark, setTheme, toggleTheme, wallpaper, setWallpaper };
}
