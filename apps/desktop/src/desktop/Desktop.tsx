import {
  IconDelete,
  IconDownload,
  IconFile,
  IconFolder,
  IconSetting,
  IconShrink,
  IconTerminal,
  IconTick,
} from '@douyinfe/semi-icons';
import { Dropdown, Toast } from '@douyinfe/semi-ui';
import type { DropDownMenuItem } from '@douyinfe/semi-ui/lib/es/dropdown';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { Activities } from '../panels/Activities';
import { Dock } from '../panels/Dock';
import { TopBar } from '../panels/TopBar';
import type { TrayPanel } from '../panels/types';
import { HOME_PATH } from '../system/paths';
import { useThemeContext } from '../theme/context';
import { WALLPAPER_LIST } from '../theme/wallpaper';
import { useWmActions, useWmState } from '../wm/context';
import { columnLayout, workAreaFromViewport } from '../wm/geometry';
import { AppId, openAtPath } from '../wm/types';
import { useViewport } from '../wm/useViewport';
import { AppRegistryContext } from '../window/context';
import { WindowLayer } from '../window/WindowLayer';
import { APP_COMPONENTS } from './appComponents';
import { useStripScroll } from './useStripScroll';
import { Wallpaper } from './Wallpaper';
import './Desktop.css';

/** 桌面上的快捷入口，双击在「文件」里打开对应目录 */
interface DesktopIconDef {
  key: string;
  label: string;
  path: string[];
  /** 磁贴底色，取 Semi 色阶 token */
  tile: string;
  glyph: ReactNode;
}

const FOLDER_ICONS: DesktopIconDef[] = [
  {
    key: 'home',
    label: '主目录',
    path: HOME_PATH,
    tile: 'var(--semi-blue-5)',
    glyph: <IconFolder />,
  },
  {
    key: 'docs',
    label: '文档',
    path: [...HOME_PATH, '文档'],
    tile: 'var(--semi-amber-5)',
    glyph: <IconFile />,
  },
  {
    key: 'downloads',
    label: '下载',
    path: [...HOME_PATH, '下载'],
    tile: 'var(--semi-teal-5)',
    glyph: <IconDownload />,
  },
];

/** 概览与条带布局需要的工作区，来自视口 */
function useWorkArea() {
  const viewport = useViewport();
  return useMemo(() => workAreaFromViewport(viewport.w, viewport.h), [viewport.w, viewport.h]);
}

/**
 * 桌面根节点。
 *
 * 负责四件事：
 *   1. 组装外壳（壁纸 / 桌面图标 / 窗口层 / Dock / 顶栏 / 概览）
 *   2. 持有**跨面板的 UI 状态**（概览是否展开、顶栏哪个弹层打开）
 *   3. 算一份条带布局，同时喂给窗口层和滚轮滚动
 *   4. 全局快捷键
 *
 * 窗口的几何与 z 序一概不在这里，全部归 wm/ 的 reducer —— 这一层只做编排。
 * 布局在这里算一次的而不是让 WindowLayer 自己算：滚轮滚动需要 maxScroll 才能
 * 判断「还能不能滚」，两处各算一份就会有两套真相。
 */
export function Desktop() {
  const { windows, columns, config, scrollX, focusedId } = useWmState();
  const actions = useWmActions();
  const { wallpaper, setWallpaper } = useThemeContext();
  const workArea = useWorkArea();

  const [overview, setOverview] = useState(false);
  const [panel, setPanel] = useState<TrayPanel>(null);
  const [selectedIcon, setSelectedIcon] = useState<string | null>(null);

  /*
   * 条带布局。滚动偏移烘在 rect 的 x 里，所以这份结果对窗口层和滚轮是同一份
   * 真相 —— 滚轮手势期间往 DOM 上叠的 transform 正是相对它算的差值。
   */
  const layout = useMemo(
    () => columnLayout(columns, windows, config, workArea, scrollX),
    [columns, windows, config, workArea, scrollX],
  );

  const rootRef = useRef<HTMLDivElement>(null);
  useStripScroll(rootRef, layout, actions.scrollSet);

  const toggleOverview = useCallback(() => {
    // 展开概览时顺手收起顶栏弹层，两者同时出现会互相遮挡
    setPanel(null);
    setOverview((prev) => !prev);
  }, []);

  const openFilesAt = useCallback(
    (path: string[]) => actions.openApp(AppId.Files, openAtPath(path)),
    [actions],
  );

  const openIcon = useCallback(
    (icon: DesktopIconDef) => {
      openFilesAt(icon.path);
      setSelectedIcon(null);
    },
    [openFilesAt],
  );

  /* ── 全局快捷键 ───────────────────────────────────────────────────── */
  // Meta 单独按下才算「打开活动」；只要中途按了别的键就作废
  const metaAlone = useRef(false);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Meta' || e.key === 'OS') {
        metaAlone.current = true;
        return;
      }
      metaAlone.current = false;

      if (e.key === 'Escape') {
        setPanel(null);
        setOverview(false);
        return;
      }
      // Alt+F1 是 GNOME 里「活动」的键盘等价物，浏览器不占用这个组合
      if (e.altKey && e.key === 'F1') {
        e.preventDefault();
        toggleOverview();
        return;
      }
      // Ubuntu 的开终端快捷键
      if (e.ctrlKey && e.altKey && e.code === 'KeyT') {
        e.preventDefault();
        actions.openApp(AppId.Terminal);
        return;
      }

      if (!e.altKey) return;

      /*
       * 用 Alt 作为窗口管理器修饰键，而不是 niri 的 Super：浏览器里
       * Command/Windows 组合大多被系统截走，Windows 上 Super+L 直接锁屏。
       * 语义与 niri 的默认键位一一对应，只是换了修饰键。
       *
       * 一律按 e.code 而不是 e.key 分派：Alt 组合下 e.key 会被平台的键盘布局
       * 改写（macOS 上 Alt+H 给出的是 '˙'），e.code 指的是物理按键，稳定得多。
       */
      switch (e.code) {
        // 焦点左右移列 / 列内上下移窗口
        case 'KeyH':
          e.preventDefault();
          if (e.shiftKey) actions.moveColumn(-1);
          else actions.focusColumn(-1);
          return;
        case 'KeyL':
          e.preventDefault();
          if (e.shiftKey) actions.moveColumn(1);
          else actions.focusColumn(1);
          return;
        case 'KeyJ':
          e.preventDefault();
          actions.focusWindowInColumn(1);
          return;
        case 'KeyK':
          e.preventDefault();
          actions.focusWindowInColumn(-1);
          return;

        // 列宽：循环预设 / 按步进微调
        case 'KeyR':
          e.preventDefault();
          actions.cycleColumnWidth(e.shiftKey ? -1 : 1);
          return;
        case 'Equal':
          e.preventDefault();
          actions.nudgeColumnWidth(1);
          return;
        case 'Minus':
          e.preventDefault();
          actions.nudgeColumnWidth(-1);
          return;

        // 吞入左邻列 / 从本列吐出到右侧（与 niri 的 Mod+, / Mod+. 一致）
        case 'Comma':
          e.preventDefault();
          actions.consumeWindow(-1);
          return;
        case 'Period':
          e.preventDefault();
          actions.expelWindow(1);
          return;

        case 'KeyF':
          e.preventDefault();
          actions.toggleColumnMaximize();
          return;
        case 'Space':
          if (e.shiftKey && focusedId) {
            e.preventDefault();
            actions.toggleFloating(focusedId);
          }
          return;
        case 'KeyW':
          e.preventDefault();
          if (focusedId) actions.close(focusedId);
          return;
        case 'KeyO':
          e.preventDefault();
          toggleOverview();
          return;

        // Alt+` 在窗口之间轮换焦点
        case 'Backquote':
          e.preventDefault();
          actions.cycleFocus(1);
          return;

        default:
          return;
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if ((e.key === 'Meta' || e.key === 'OS') && metaAlone.current) {
        metaAlone.current = false;
        toggleOverview();
      }
    };

    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
    };
  }, [actions, focusedId, toggleOverview]);

  /* ── 桌面右键菜单 ─────────────────────────────────────────────────── */
  const desktopMenu = useMemo<DropDownMenuItem[]>(() => {
    const papers: DropDownMenuItem[] = WALLPAPER_LIST.map((option) => ({
      node: 'item',
      name: option.label,
      icon: wallpaper === option.id ? <IconTick /> : undefined,
      onClick: () => setWallpaper(option.id),
    }));

    return [
      { node: 'title', name: '更换壁纸' },
      ...papers,
      { node: 'divider' },
      {
        node: 'item',
        name: '打开终端',
        icon: <IconTerminal />,
        onClick: () => actions.openApp(AppId.Terminal),
      },
      {
        node: 'item',
        name: '打开主目录',
        icon: <IconFolder />,
        onClick: () => openFilesAt(HOME_PATH),
      },
      {
        node: 'item',
        name: '系统设置',
        icon: <IconSetting />,
        onClick: () => actions.openApp(AppId.Settings),
      },
      { node: 'divider' },
      {
        node: 'item',
        name: '全部最小化',
        icon: <IconShrink />,
        disabled: windows.length === 0,
        onClick: () => actions.minimizeAll(),
      },
    ];
  }, [actions, openFilesAt, setWallpaper, wallpaper, windows.length]);

  return (
    /*
     * 应用注册表在这里注入。窗口层只认 window/context.ts 声明的那个 context
     * 端口，具体有哪些应用由外壳说了算 —— 这样 window/ 不会反向依赖 apps/。
     */
    <AppRegistryContext.Provider value={APP_COMPONENTS}>
      {/* rootRef 同时被 useStripScroll 用来挂横向滚轮监听 */}
      <div className="desktop" ref={rootRef}>
        <Wallpaper />

        {/* 桌面图标 */}
        <div className="desktop__icons">
          {FOLDER_ICONS.map((icon) => (
            <button
              key={icon.key}
              type="button"
              className={`desktop__icon${selectedIcon === icon.key ? ' desktop__icon--selected' : ''}`}
              onClick={() => setSelectedIcon(icon.key)}
              onDoubleClick={() => openIcon(icon)}
            >
              <span
                className="app-tile desktop__icon-tile"
                style={{ background: icon.tile }}
                aria-hidden="true"
              >
                {icon.glyph}
              </span>
              <span className="desktop__icon-label">{icon.label}</span>
            </button>
          ))}

          <button
            type="button"
            className={`desktop__icon${selectedIcon === 'trash' ? ' desktop__icon--selected' : ''}`}
            onClick={() => setSelectedIcon('trash')}
            onDoubleClick={() => Toast.info({ content: '回收站是空的', duration: 2 })}
          >
            <span
              className="app-tile desktop__icon-tile"
              style={{ background: 'var(--semi-grey-6)' }}
              aria-hidden="true"
            >
              <IconDelete />
            </span>
            <span className="desktop__icon-label">回收站</span>
          </button>
        </div>

        {/*
         * 空白桌面层。它铺满整个视口但层级最低，所以窗口、Dock、顶栏都能盖住它 ——
         * 右键菜单挂在它身上，窗口内的右键就不会误触到桌面菜单。
         */}
        <Dropdown trigger="contextMenu" position="bottomLeft" menu={desktopMenu}>
          <div
            className="desktop__surface"
            aria-hidden="true"
            onPointerDown={() => {
              setSelectedIcon(null);
              setOverview(false);
            }}
          />
        </Dropdown>

        <WindowLayer layout={layout} area={workArea} />

        <Dock overview={overview} onToggleOverview={toggleOverview} />
        <TopBar
          overview={overview}
          onToggleOverview={toggleOverview}
          panel={panel}
          onPanelChange={setPanel}
        />

        {/* 条件渲染：概览一关就卸载，搜索词之类的局部状态不需要手动清理 */}
        {overview && <Activities onClose={() => setOverview(false)} />}

        {/*
         * 拖拽期间的全屏挡板。指针捕获已经保证事件能回到被拖的窗口，这一层是
         * 保险：拖拽时它才开始吃事件，于是光标掠过的地方不会再触发 hover 或
         * 误点。显隐完全由 body.wm-dragging 驱动，不占 React 状态。
         */}
        <div className="desktop__shield" aria-hidden="true" />
      </div>
    </AppRegistryContext.Provider>
  );
}
