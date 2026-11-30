import { createContext, useContext } from 'react';

/*
 * 托盘状态（Wi-Fi / 蓝牙 / 音量 / 亮度 / 勿扰 / 电量）。
 *
 * 顶栏要按它决定显示哪个图标，快速设置面板要读写它 —— 两处同时在用，
 * 所以提升成 context。与 theme/、wm/ 一样，这里只放 context 与 hook。
 */

export interface SystemController {
  wifi: boolean;
  setWifi: (value: boolean) => void;
  bluetooth: boolean;
  setBluetooth: (value: boolean) => void;
  /** 0–100 */
  volume: number;
  setVolume: (value: number) => void;
  /** 0–100 */
  brightness: number;
  setBrightness: (value: number) => void;
  /** 勿扰模式：打开后通知不再弹出 */
  dnd: boolean;
  setDnd: (value: boolean) => void;
  /** 0–1 的电量，演示环境里是个常量 */
  battery: number;
}

export const SystemContext = createContext<SystemController | null>(null);

export function useSystemContext(): SystemController {
  const ctx = useContext(SystemContext);
  if (!ctx) throw new Error('useSystemContext 必须在 SystemProvider 内部使用');
  return ctx;
}
