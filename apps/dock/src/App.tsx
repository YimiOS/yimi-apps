import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { Badge, Button, Divider } from '@douyinfe/semi-ui'
import {
  IconAppCenter,
  IconApps,
  IconDelete,
  IconDesktop,
  IconFolder,
  IconGlobe,
  IconSearch,
  IconSetting,
  IconTerminal,
} from '@douyinfe/semi-icons'
import { useEffect, useMemo, useRef, useState } from 'react'
import type { MouseEvent, ReactNode } from 'react'
import './styles.css'

interface NiriWindow {
  id: number
  title: string
  app_id: string
  workspace_id: number
  is_focused: boolean
}

interface DockApp {
  key: string
  label: string
  icon: ReactNode
  /** niri 的 app_id（小写匹配）；launcher 不参与运行检测 */
  appIds: string[]
  /** 用户从运行区固定到 Dock 的应用 */
  custom?: boolean
}

interface OpenDockApp {
  key: string
  appId: string
  label: string
  icon: ReactNode
  windowId: number
  focused: boolean
}

const PINNED_APPS: DockApp[] = [
  { key: 'launchpad', label: '启动台', icon: <IconApps />, appIds: [] },
  { key: 'launcher', label: '搜索', icon: <IconSearch />, appIds: [] },
  { key: 'terminal', label: '终端', icon: <IconTerminal />, appIds: ['alacritty'] },
  {
    key: 'browser',
    label: '网页',
    icon: <IconGlobe />,
    appIds: ['firefox', 'firefox-esr'],
  },
  {
    key: 'files',
    label: '文件',
    icon: <IconFolder />,
    appIds: ['nautilus', 'org.gnome.nautilus'],
  },
  {
    key: 'settings',
    label: '设置',
    icon: <IconSetting />,
    appIds: ['yimi-settings', 'dev.yimi.settings'],
  },
]

const BASE_PINNED_APP_IDS = new Set(PINNED_APPS.flatMap((app) => app.appIds))
const SHELL_APP_IDS = new Set([
  'yimi-panel',
  'yimi-dock',
  'yimi-control',
  'yimi-menu',
  'yimi-launcher',
  'yimi-launchpad',
])
const APP_META: Record<string, { label: string; icon: ReactNode }> = {
  'cc-switch': { label: 'CC Switch', icon: <IconAppCenter /> },
  'clash-verge': { label: 'Clash Verge', icon: <IconGlobe /> },
  'clash-verge-rev': { label: 'Clash Verge', icon: <IconGlobe /> },
  'wlroots': { label: 'GitHub Desktop', icon: <IconDesktop /> },
  'org.kde.konsole': { label: 'Konsole', icon: <IconTerminal /> },
  'firefox-esr': { label: 'Firefox', icon: <IconGlobe /> },
}

function humanizeAppId(appId: string) {
  return appId
    .replace(/[-_.]+/g, ' ')
    .replace(/\b\w/g, (char) => char.toUpperCase())
}

function openAppMeta(appId: string) {
  return (
    APP_META[appId.toLowerCase()] ?? {
      label: humanizeAppId(appId),
      icon: <IconAppCenter />,
    }
  )
}

export function App() {
  const [windows, setWindows] = useState<NiriWindow[]>([])
  const [icons, setIcons] = useState<Record<string, string>>({})
  const [extraPinned, setExtraPinned] = useState<string[]>([])
  const dockRef = useRef<HTMLDivElement>(null)
  const lastWidth = useRef(0)

  useEffect(() => {
    let disposed = false
    let unlisten: (() => void) | undefined

    const refresh = async () => {
      try {
        const ids = await invoke<string[]>('dock_pinned')
        if (!disposed) setExtraPinned(ids)
      } catch (err) {
        if (!disposed) console.error('Dock 固定应用读取失败', err)
      }
    }

    void refresh()
    void listen('dock-pinned-changed', () => {
      void refresh()
    }).then((stop) => {
      if (disposed) stop()
      else unlisten = stop
    })

    return () => {
      disposed = true
      unlisten?.()
    }
  }, [])

  const pinnedApps = useMemo<DockApp[]>(() => {
    const seen = new Set(BASE_PINNED_APP_IDS)
    const extras: DockApp[] = []
    for (const appId of extraPinned) {
      const normalized = appId.toLowerCase()
      if (seen.has(normalized) || SHELL_APP_IDS.has(normalized)) continue
      seen.add(normalized)
      const meta = openAppMeta(appId)
      extras.push({
        key: `pinned-${normalized}`,
        label: meta.label,
        icon: meta.icon,
        appIds: [appId],
        custom: true,
      })
    }
    return [...PINNED_APPS, ...extras]
  }, [extraPinned])

  useEffect(() => {
    let disposed = false

    const refresh = async () => {
      try {
        const raw = await invoke<string>('niri_ipc', { args: ['windows'] })
        if (!disposed) setWindows(JSON.parse(raw) as NiriWindow[])
      } catch (err) {
        if (!disposed) console.error('niri windows 查询失败', err)
      }
    }

    void refresh()
    const id = window.setInterval(refresh, 1000)
    return () => {
      disposed = true
      window.clearInterval(id)
    }
  }, [])

  const running = useMemo(() => {
    const map = new Map<string, NiriWindow>()
    for (const app of pinnedApps) {
      if (app.appIds.length === 0) continue
      const appIds = new Set(app.appIds.map((id) => id.toLowerCase()))
      const matches = windows.filter((win) =>
        appIds.has(win.app_id.toLowerCase()),
      )
      const found = matches.find((win) => win.is_focused) ?? matches[0]
      if (found) map.set(app.key, found)
    }
    return map
  }, [pinnedApps, windows])

  const openApps = useMemo(() => {
    const groups = new Map<string, { appId: string; windows: NiriWindow[] }>()
    const pinnedAppIds = new Set(
      pinnedApps.flatMap((app) => app.appIds.map((id) => id.toLowerCase())),
    )

    for (const win of windows) {
      const appId = win.app_id.trim()
      const normalized = appId.toLowerCase()
      if (
        !appId ||
        SHELL_APP_IDS.has(normalized) ||
        pinnedAppIds.has(normalized)
      ) {
        continue
      }

      const group = groups.get(normalized) ?? { appId, windows: [] }
      group.windows.push(win)
      groups.set(normalized, group)
    }

    return Array.from(groups.values()).map<OpenDockApp>(({ appId, windows }) => {
      const focusedWindow = windows.find((win) => win.is_focused) ?? windows[0]
      const meta = openAppMeta(appId)
      return {
        key: `open-${appId.toLowerCase()}`,
        appId,
        label: meta.label,
        icon: meta.icon,
        windowId: focusedWindow.id,
        focused: windows.some((win) => win.is_focused),
      }
    })
  }, [pinnedApps, windows])

  const openAppIds = openApps.map((app) => app.appId)
  const openAppIdsKey = openAppIds.join('\n')
  const pinnedIconKey = Array.from(
    new Set(pinnedApps.flatMap((app) => app.appIds)),
  ).join('\n')

  useEffect(() => {
    const ids = Array.from(
      new Set([
        ...pinnedIconKey.split('\n').filter(Boolean),
        ...openAppIdsKey.split('\n').filter(Boolean),
      ]),
    )
    if (ids.length === 0) return

    let disposed = false
    void invoke<Record<string, string | null>>('app_icons', { appIds: ids })
      .then((result) => {
        if (disposed) return
        const next: Record<string, string> = {}
        for (const [id, data] of Object.entries(result)) {
          if (data) next[id] = data
        }
        setIcons(next)
      })
      .catch((err) => {
        if (!disposed) console.error('Dock 图标查询失败', err)
      })

    return () => {
      disposed = true
    }
  }, [openAppIdsKey, pinnedIconKey])

  useEffect(() => {
    const inner = dockRef.current?.querySelector<HTMLElement>('.dock__inner')
    if (!inner) return

    const update = () => {
      const width = Math.ceil(inner.getBoundingClientRect().width + 20)
      if (width <= 0 || width === lastWidth.current) return
      lastWidth.current = width
      void invoke('resize_dock', { width }).catch((err) => {
        console.error('Dock 宽度调整失败', err)
      })
    }

    update()
    const observer = new ResizeObserver(update)
    observer.observe(inner)
    return () => observer.disconnect()
  }, [openApps.length, extraPinned.length])

  const activate = async (app: DockApp) => {
    const existing = running.get(app.key)
    try {
      if (existing) {
        await invoke('focus_window', { id: existing.id })
      } else if (app.custom) {
        await invoke('launch_pinned_app', { appId: app.appIds[0] })
      } else {
        await invoke('launch_app', { app: app.key })
      }
    } catch (err) {
      console.error(`${app.label} 启动/聚焦失败`, err)
    }
  }

  const appIcon = (appIds: string[]) => {
    for (const appId of appIds) {
      const data = icons[appId]
      if (data) {
        return (
          <img
            className="dock__app-img"
            src={data}
            alt=""
            draggable={false}
          />
        )
      }
    }
    return null
  }

  const focusOpenApp = async (app: OpenDockApp) => {
    try {
      await invoke('focus_window', { id: app.windowId })
    } catch (err) {
      console.error(`${app.label} 聚焦失败`, err)
    }
  }

  const showDockMenu = (
    event: MouseEvent<HTMLButtonElement>,
    menu: {
      appId: string
      label: string
      key: string
      custom: boolean
      canPin: boolean
      running: boolean
      windowId: number | null
      x: number
      y: number
      clientX: number
      clientY: number
    },
  ) => {
    event.preventDefault()
    event.stopPropagation()
    void invoke('show_dock_menu', { menu }).catch((err) => {
      console.error(`${menu.label} 菜单打开失败`, err)
    })
  }

  const renderPinnedApp = (app: DockApp) => {
    const win = running.get(app.key)
    const icon = appIcon(app.appIds)
    return (
      <Badge
        key={app.key}
        className="dock__badge"
        dot={Boolean(win)}
        type={win?.is_focused ? 'success' : 'primary'}
      >
        <Button
          className={`dock__app dock__app--${app.custom ? 'custom' : app.key}`}
          theme="borderless"
          type="tertiary"
          icon={icon ?? app.icon}
          aria-label={app.label}
          title={`${app.label}（点击打开；右键显示菜单）`}
          onClick={() => void activate(app)}
          onContextMenu={(event) =>
            showDockMenu(event, {
              appId: app.appIds[0] ?? app.key,
              label: app.label,
              key: app.key,
              custom: Boolean(app.custom),
              canPin: false,
              running: Boolean(win),
              windowId: win?.id ?? null,
              x: event.screenX,
              y: event.screenY,
              clientX: event.clientX,
              clientY: event.clientY,
            })
          }
        />
      </Badge>
    )
  }

  const renderOpenApp = (app: OpenDockApp) => (
    <Badge
      key={app.key}
      className="dock__badge"
      dot
      type={app.focused ? 'success' : 'primary'}
    >
      <Button
        className="dock__app dock__app--open"
        theme="borderless"
        type="tertiary"
        icon={appIcon([app.appId]) ?? app.icon}
        aria-label={app.label}
        title={`${app.label}（点击聚焦；右键显示菜单）`}
        onClick={() => void focusOpenApp(app)}
        onContextMenu={(event) =>
          showDockMenu(event, {
            appId: app.appId,
            label: app.label,
            key: app.key,
            custom: false,
            canPin: true,
            running: true,
            windowId: app.windowId,
            x: event.screenX,
            y: event.screenY,
            clientX: event.clientX,
            clientY: event.clientY,
          })
        }
      />
    </Badge>
  )

  return (
    <div className="dock" ref={dockRef}>
      <div className="dock__inner">
        <div className="dock__section dock__section--pinned" aria-label="固定应用">
          {pinnedApps.map(renderPinnedApp)}
        </div>

        {openApps.length > 0 && (
          <>
            <Divider className="dock__separator" layout="vertical" />
            <div className="dock__section dock__section--open" aria-label="未固定应用">
              {openApps.map(renderOpenApp)}
            </div>
          </>
        )}

        <Divider className="dock__separator" layout="vertical" />
        <div className="dock__section dock__section--trash" aria-label="回收站">
          <Button
            className="dock__app dock__app--trash"
            theme="borderless"
            type="tertiary"
            icon={<IconDelete />}
            aria-label="回收站"
            title="打开回收站"
            onClick={() =>
              void invoke('open_trash').catch((err) => {
                console.error('回收站打开失败', err)
              })
            }
          />
        </div>
      </div>
    </div>
  )
}
