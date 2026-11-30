import { useThemeContext } from '../theme/context';
import './Wallpaper.css';

/*
 * 壁纸。
 *
 * 每套壁纸是一个 CSS 渐变类（见 Wallpaper.css），颜色全部来自 Semi 的色阶
 * token。Semi 的色阶在暗色下整体翻转，所以低序号 token 在亮色下是淡彩、
 * 在暗色下是深色，一套类名同时适配两种主题。
 *
 * 类名同时被「设置 → 外观」的色板复用，所以渐变必须定义在类上而不是内联样式里。
 */
export function Wallpaper() {
  const { wallpaper } = useThemeContext();

  return (
    <div className={`wallpaper wallpaper--${wallpaper}`} aria-hidden="true">
      {/* 一层极淡的暗角，让顶栏与 Dock 上的白色文字在浅色壁纸上也读得清 */}
      <div className="wallpaper__vignette" />
    </div>
  );
}
