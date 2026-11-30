import { useCallback, useMemo, useState } from 'react';
import type { ReactNode } from 'react';
import { SystemContext } from './context';
import type { SystemController } from './context';

/**
 * 托盘状态的宿主。
 *
 * 会话级的开关（Wi-Fi / 蓝牙 / 勿扰 / 音量 / 亮度）刻意**不持久化**：
 * 它们是演示用的开关，刷新后回到默认值比留着一个半开的蓝牙更符合直觉。
 * 真正需要记住的偏好（主题、壁纸）都在 theme/useTheme.ts 里。
 */
export function SystemProvider({ children }: { children: ReactNode }) {
  const [wifi, setWifi] = useState(true);
  const [bluetooth, setBluetooth] = useState(false);
  const [volume, setVolumeState] = useState(64);
  const [brightness, setBrightnessState] = useState(80);
  const [dnd, setDnd] = useState(false);

  const setVolume = useCallback((value: number) => setVolumeState(clamp(value)), []);
  const setBrightness = useCallback((value: number) => setBrightnessState(clamp(value)), []);

  const value = useMemo<SystemController>(
    () => ({
      wifi,
      setWifi,
      bluetooth,
      setBluetooth,
      volume,
      setVolume,
      brightness,
      setBrightness,
      dnd,
      setDnd,
      battery: 0.82,
    }),
    [wifi, bluetooth, volume, brightness, dnd, setVolume, setBrightness],
  );

  return <SystemContext.Provider value={value}>{children}</SystemContext.Provider>;
}

function clamp(value: number): number {
  return Math.min(Math.max(Math.round(value), 0), 100);
}
