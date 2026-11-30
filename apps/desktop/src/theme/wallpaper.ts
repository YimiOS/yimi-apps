/*
 * 壁纸只是「哪一套背景」的标识符，真正的绘制在 desktop/Wallpaper.css 里。
 *
 * 之所以把它放在主题模块而不是桌面模块：桌面右键菜单和「设置 → 外观」都要
 * 读写它，跟着主题一起提升到 ThemeProvider 是最省事也最自然的位置。
 *
 * 前四套是纯 CSS 渐变，颜色全部由 Semi 的色阶派生（见 Wallpaper.css），
 * 不引入新色值。`Photo` 是唯一一张位图，因此也是唯一不随主题自动翻转的
 * 壁纸 —— 它在暗色下的处理见 Wallpaper.css 里的 `.wallpaper--photo`。
 */

export const Wallpaper = {
  Aurora: 'aurora',
  Dusk: 'dusk',
  Ink: 'ink',
  Mint: 'mint',
  Photo: 'photo',
} as const;
export type Wallpaper = (typeof Wallpaper)[keyof typeof Wallpaper];

export interface WallpaperOption {
  id: Wallpaper;
  label: string;
}

export const WALLPAPER_LIST: WallpaperOption[] = [
  { id: Wallpaper.Photo, label: '湖畔' },
  { id: Wallpaper.Aurora, label: '极光' },
  { id: Wallpaper.Dusk, label: '暮色' },
  { id: Wallpaper.Ink, label: '墨色' },
  { id: Wallpaper.Mint, label: '薄荷' },
];
