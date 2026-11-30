import {
  IconCalendarStroked,
  IconEdit,
  IconFolder,
  IconMonitorStroked,
  IconSetting,
  IconTerminal,
} from '@douyinfe/semi-icons';
import type { ReactNode } from 'react';
import { AppId } from '../wm/types';
import './AppIcon.css';
import { CalculatorGlyph } from './glyphs';

/*
 * 应用图标。
 *
 * 颜色全部取 Semi 的色阶 token（--semi-<hue>-5），不引入新的十六进制色值；
 * 强调色保持 Semi 默认蓝，图标的多彩来自 Semi 自己的调色板。
 */

interface AppVisual {
  /** 图标字形 */
  glyph: ReactNode;
  /** 磁贴底色，消费 Semi 色阶 token */
  tile: string;
}

const APP_VISUALS: Record<AppId, AppVisual> = {
  [AppId.Files]: {
    glyph: <IconFolder />,
    tile: 'var(--semi-blue-5)',
  },
  [AppId.Terminal]: {
    glyph: <IconTerminal />,
    tile: 'var(--semi-grey-8)',
  },
  [AppId.Editor]: {
    glyph: <IconEdit />,
    tile: 'var(--semi-green-5)',
  },
  [AppId.Settings]: {
    glyph: <IconSetting />,
    tile: 'var(--semi-grey-6)',
  },
  [AppId.Monitor]: {
    glyph: <IconMonitorStroked />,
    tile: 'var(--semi-cyan-5)',
  },
  [AppId.Calculator]: {
    glyph: <CalculatorGlyph />,
    tile: 'var(--semi-violet-5)',
  },
  [AppId.Calendar]: {
    glyph: <IconCalendarStroked />,
    tile: 'var(--semi-red-5)',
  },
};

/** 只要字形（用于列表、菜单等不需要磁贴的地方） */
export function AppGlyph({ appId, size = 16 }: { appId: AppId; size?: number }) {
  return (
    <span className="app-glyph" style={{ fontSize: size, color: APP_VISUALS[appId].tile }}>
      {APP_VISUALS[appId].glyph}
    </span>
  );
}

export interface AppTileProps {
  appId: AppId;
  /** 磁贴边长（px） */
  size?: number;
}

/** 圆角磁贴 + 白色字形，用于 Dock 与概览的应用网格 */
export function AppTile({ appId, size = 44 }: AppTileProps) {
  const visual = APP_VISUALS[appId];
  return (
    <span
      className="app-tile"
      style={{
        width: size,
        height: size,
        background: visual.tile,
        // 大磁贴用 large 圆角，小磁贴退回 medium，保持光学一致
        borderRadius: size >= 40 ? 'var(--semi-border-radius-large)' : 'var(--semi-border-radius-medium)',
        fontSize: Math.round(size * 0.58),
      }}
    >
      {visual.glyph}
    </span>
  );
}
