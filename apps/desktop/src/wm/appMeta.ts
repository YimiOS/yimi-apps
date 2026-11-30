import { AppId } from './types';
import type { Size } from './types';

/**
 * 应用元数据。
 *
 * 刻意保持为**纯数据**（不含 JSX、不 import 任何组件），这样 reducer 可以
 * 安全地引用它，而组件映射留在 registry/appComponents.tsx 里。
 */
export interface AppMeta {
  id: AppId;
  /** 窗口标题与 Dock 提示文案 */
  title: string;
  defaultSize: Size;
  minSize: Size;
  /** 单实例应用再次点击时只聚焦已有窗口，而不是再开一个 */
  singleInstance: boolean;
  /** Dock 与概览里的说明文案 */
  description: string;
}

export const APP_META: Record<AppId, AppMeta> = {
  [AppId.Files]: {
    id: AppId.Files,
    title: '文件',
    defaultSize: { w: 920, h: 580 },
    minSize: { w: 560, h: 340 },
    singleInstance: false,
    description: '浏览与管理文件',
  },
  [AppId.Terminal]: {
    id: AppId.Terminal,
    title: '终端',
    defaultSize: { w: 780, h: 470 },
    minSize: { w: 440, h: 260 },
    singleInstance: false,
    description: '命令行终端',
  },
  [AppId.Editor]: {
    id: AppId.Editor,
    title: '文本编辑器',
    defaultSize: { w: 840, h: 580 },
    minSize: { w: 500, h: 340 },
    singleInstance: false,
    description: '编辑纯文本文件',
  },
  [AppId.Settings]: {
    id: AppId.Settings,
    title: '设置',
    defaultSize: { w: 900, h: 620 },
    minSize: { w: 680, h: 460 },
    singleInstance: true,
    description: '系统设置',
  },
  [AppId.Calculator]: {
    id: AppId.Calculator,
    title: '计算器',
    defaultSize: { w: 360, h: 540 },
    minSize: { w: 300, h: 460 },
    singleInstance: true,
    description: '进行数学计算',
  },
  [AppId.Calendar]: {
    id: AppId.Calendar,
    title: '日历',
    defaultSize: { w: 900, h: 620 },
    minSize: { w: 620, h: 460 },
    singleInstance: true,
    description: '查看月历与日程',
  },
  [AppId.Monitor]: {
    id: AppId.Monitor,
    title: '系统监视器',
    defaultSize: { w: 840, h: 580 },
    minSize: { w: 600, h: 400 },
    singleInstance: true,
    description: '查看资源占用与进程',
  },
};

/** Dock 的固定顺序 */
export const DOCK_ORDER: AppId[] = [
  AppId.Files,
  AppId.Terminal,
  AppId.Editor,
  AppId.Settings,
  AppId.Monitor,
  AppId.Calculator,
  AppId.Calendar,
];
