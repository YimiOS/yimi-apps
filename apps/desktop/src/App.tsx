import zh_CN from '@douyinfe/semi-ui/lib/es/locale/source/zh_CN';
import { ConfigProvider } from '@douyinfe/semi-ui';
import { Desktop } from './desktop/Desktop';
import { SystemProvider } from './system/SystemProvider';
import { ThemeProvider } from './theme/ThemeProvider';
import { WindowManagerProvider } from './wm/WindowManagerProvider';

/*
 * Provider 的嵌套顺序：
 *   ThemeProvider        主题与壁纸要最先就位，首帧就该是对的颜色
 *   ConfigProvider       Semi 的中文文案与全局配置
 *   SystemProvider       顶栏托盘状态（Wi-Fi / 音量 / 亮度…）
 *   WindowManagerProvider 窗口表
 * Desktop 是唯一被渲染的东西，其余都是外壳。
 */
export default function App() {
  return (
    <ThemeProvider>
      <ConfigProvider locale={zh_CN}>
        <SystemProvider>
          <WindowManagerProvider>
            <Desktop />
          </WindowManagerProvider>
        </SystemProvider>
      </ConfigProvider>
    </ThemeProvider>
  );
}
