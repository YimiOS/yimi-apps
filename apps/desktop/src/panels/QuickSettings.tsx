import {
  IconBell,
  IconBulb,
  IconExit,
  IconLock,
  IconMoon,
  IconSetting,
  IconSun,
  IconVolume1,
  IconVolume2,
  IconVolumeSilentStroked,
  IconWifi,
} from '@douyinfe/semi-icons';
import { Button, Slider, Tooltip } from '@douyinfe/semi-ui';
import type { ReactNode } from 'react';
import { useSystemContext } from '../system/context';
import { useThemeContext } from '../theme/context';
import { useWmActions } from '../wm/context';
import { AppId } from '../wm/types';
import { BluetoothGlyph } from '../ui/glyphs';
import './panels.css';

/**
 * Slider 的值类型是 `number | number[] | undefined`，这里只关心单值场景。
 */
function asNumber(value: number | number[] | undefined): number {
  if (Array.isArray(value)) return value[0] ?? 0;
  return value ?? 0;
}

interface TileProps {
  icon: ReactNode;
  label: string;
  desc: string;
  on: boolean;
  onToggle: () => void;
}

/** 快速设置里的开关磁贴。打开态用 Semi 的 primary 浅色底表达。 */
function Tile({ icon, label, desc, on, onToggle }: TileProps) {
  return (
    <button
      type="button"
      className={`qs__tile${on ? ' qs__tile--on' : ''}`}
      aria-pressed={on}
      onClick={onToggle}
    >
      <span className="qs__tile-icon">{icon}</span>
      <span className="qs__tile-text">
        <span className="qs__tile-label">{label}</span>
        <span className="qs__tile-desc">{desc}</span>
      </span>
    </button>
  );
}

export interface QuickSettingsProps {
  onClose: () => void;
}

/**
 * 快速设置面板。
 *
 * 内容全部是演示状态（见 system/SystemProvider.tsx），只有「深色模式」一项
 * 真的改到了应用本身 —— 它和「设置 → 外观」共用同一份主题状态。
 */
export function QuickSettings({ onClose }: QuickSettingsProps) {
  const system = useSystemContext();
  const { isDark, toggleTheme } = useThemeContext();
  const actions = useWmActions();

  const volumeIcon =
    system.volume === 0 ? (
      <IconVolumeSilentStroked />
    ) : system.volume < 50 ? (
      <IconVolume1 />
    ) : (
      <IconVolume2 />
    );

  const openSettings = () => {
    actions.openApp(AppId.Settings);
    onClose();
  };

  return (
    <div className="dsk-panel__body">
      <div className="qs__grid">
        <Tile
          icon={<IconWifi />}
          label="Wi-Fi"
          desc={system.wifi ? 'semi-net-5G' : '已关闭'}
          on={system.wifi}
          onToggle={() => system.setWifi(!system.wifi)}
        />
        <Tile
          icon={<BluetoothGlyph />}
          label="蓝牙"
          desc={system.bluetooth ? '已开启' : '已关闭'}
          on={system.bluetooth}
          onToggle={() => system.setBluetooth(!system.bluetooth)}
        />
        <Tile
          icon={isDark ? <IconMoon /> : <IconSun />}
          label="深色模式"
          desc={isDark ? '已开启' : '已关闭'}
          on={isDark}
          onToggle={toggleTheme}
        />
        <Tile
          icon={<IconBell />}
          label="勿扰"
          desc={system.dnd ? '通知静音' : '接收通知'}
          on={system.dnd}
          onToggle={() => system.setDnd(!system.dnd)}
        />
      </div>

      <div className="dsk-panel__section">
        <div className="qs__slider">
          <span className="qs__slider-icon">{volumeIcon}</span>
          <div className="qs__slider-track">
            <Slider value={system.volume} onChange={(v) => system.setVolume(asNumber(v))} />
          </div>
        </div>
        <div className="qs__slider">
          <span className="qs__slider-icon">
            <IconBulb />
          </span>
          <div className="qs__slider-track">
            <Slider value={system.brightness} onChange={(v) => system.setBrightness(asNumber(v))} />
          </div>
        </div>
      </div>

      <div className="qs__footer">
        <Button theme="borderless" type="tertiary" icon={<IconSetting />} onClick={openSettings}>
          设置
        </Button>
        <span className="qs__footer-spacer" />
        <Tooltip content="锁定屏幕" position="top">
          <Button
            theme="borderless"
            type="tertiary"
            icon={<IconLock />}
            aria-label="锁定屏幕"
            onClick={onClose}
          />
        </Tooltip>
        <Tooltip content="关机" position="top">
          <Button
            theme="borderless"
            type="danger"
            icon={<IconExit />}
            aria-label="关机"
            onClick={onClose}
          />
        </Tooltip>
      </div>
    </div>
  );
}
