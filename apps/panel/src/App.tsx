/*
 * Yimi 顶栏 + Semi 控制中心。
 *
 * 三个 Tauri WebView 共用同一份前端：
 *   label = main     -> 顶栏 layer-shell
 *   label = control  -> 右上角控制中心 overlay
 *   label = menu     -> 左上角系统菜单 overlay
 */
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Button, Tag, Typography } from '@douyinfe/semi-ui'
import {
  IconBell,
  IconChevronDown,
  IconGlobe,
  IconLanguage,
  IconVolume2,
  IconVolumeSilentStroked,
  IconWifi,
} from '@douyinfe/semi-icons'
import { IconSlider, IconToken } from '@douyinfe/semi-icons-lab'
import { useEffect, useState, type MouseEvent } from 'react'
import { ControlCenter } from './ControlCenter'
import { SystemMenu } from './SystemMenu'
import './styles.css'

interface Workspace {
  id: number
  idx: number
  name: string | null
  is_active: boolean
  is_focused: boolean
}

interface FocusedWindow {
  id: number
  title: string
  app_id: string
  workspace_id: number
}

interface TrayItem {
  name: string
  id: string
  title: string
  status: string
  icon: string | null
  item_is_menu: boolean
}

interface VolumeIndicator {
  percent: number
  muted: boolean
}

interface NetworkIndicator {
  kind: 'ethernet' | 'wifi' | string
  label: string
}

interface BatteryIndicator {
  percent: number
  state: string
}

interface InputMethodIndicator {
  name: string
  label: string
  active: boolean
}

interface NotificationIndicator {
  count: number
}

interface SystemIndicators {
  volume: VolumeIndicator | null
  network: NetworkIndicator | null
  battery: BatteryIndicator | null
  input_method: InputMethodIndicator | null
  notifications: NotificationIndicator | null
}

/** 让 Rust 侧执行 `niri msg --json <args>` 并解析结果 */
async function niri<T>(...args: string[]): Promise<T> {
  const raw = await invoke<string>('niri_ipc', { args })
  return JSON.parse(raw) as T
}

function useClock(): Date {
  const [now, setNow] = useState(() => new Date())

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 1000)
    return () => window.clearInterval(id)
  }, [])

  return now
}

function formatTime(date: Date): string {
  return date.toLocaleTimeString('zh-CN', {
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  })
}

function formatDate(date: Date): string {
  return date.toLocaleDateString('zh-CN', {
    month: 'short',
    day: 'numeric',
    weekday: 'short',
  })
}

function BatteryGlyph({ percent }: { percent: number }) {
  return (
    <span className="panel__battery" aria-hidden="true">
      <span
        className="panel__battery-fill"
        style={{ width: `${Math.max(1, Math.min(100, percent))}%` }}
      />
    </span>
  )
}

function Panel() {
  const now = useClock()
  const [workspaces, setWorkspaces] = useState<Workspace[]>([])
  const [focused, setFocused] = useState<FocusedWindow | null>(null)
  const [trayItems, setTrayItems] = useState<TrayItem[]>([])
  const [indicators, setIndicators] = useState<SystemIndicators | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    let disposed = false

    const refresh = async () => {
      try {
        const [nextWorkspaces, nextFocused] = await Promise.all([
          niri<Workspace[]>('workspaces'),
          niri<FocusedWindow | null>('focused-window'),
        ])
        if (!disposed) {
          setWorkspaces(nextWorkspaces)
          setFocused(nextFocused)
          setError(null)
        }
      } catch (err) {
        if (!disposed) setError(String(err))
      }
    }

    void refresh()
    const id = window.setInterval(refresh, 1000)
    return () => {
      disposed = true
      window.clearInterval(id)
    }
  }, [])

  useEffect(() => {
    let disposed = false

    const refresh = async () => {
      try {
        const next = await invoke<TrayItem[]>('tray_items')
        if (!disposed) setTrayItems(next)
      } catch (err) {
        if (!disposed) console.warn('系统托盘暂不可用', err)
      }
    }

    void refresh()
    const id = window.setInterval(refresh, 2000)
    return () => {
      disposed = true
      window.clearInterval(id)
    }
  }, [])

  useEffect(() => {
    let disposed = false

    const refresh = async () => {
      try {
        const next = await invoke<SystemIndicators>('system_indicators')
        if (!disposed) setIndicators(next)
      } catch (err) {
        if (!disposed) console.warn('系统状态暂不可用', err)
      }
    }

    void refresh()
    const id = window.setInterval(refresh, 3000)
    return () => {
      disposed = true
      window.clearInterval(id)
    }
  }, [])

  const refreshIndicators = async () => {
    const next = await invoke<SystemIndicators>('system_indicators')
    setIndicators(next)
  }

  const toggleVolume = async () => {
    try {
      await invoke('toggle_mute')
      await refreshIndicators()
    } catch (err) {
      console.error('切换静音失败', err)
    }
  }

  const toggleInputMethod = async () => {
    try {
      await invoke('toggle_input_method')
      await refreshIndicators()
    } catch (err) {
      console.error('切换输入法失败', err)
    }
  }

  const activateTrayItem = async (
    item: TrayItem,
    event: MouseEvent<HTMLButtonElement>,
  ) => {
    const x = Math.round(event.clientX)
    const y = Math.round(event.clientY)
    try {
      await invoke(item.item_is_menu ? 'tray_context_menu' : 'activate_tray_item', {
        name: item.name,
        x,
        y,
      })
    } catch (err) {
      console.error('系统托盘交互失败', err)
    }
  }

  return (
    <div className="panel">
      <div className="panel__left">
        <button
          className="panel__brand"
          type="button"
          title="Yimi 系统菜单：系统信息 / 重启 / 关机"
          aria-label="打开 Yimi 系统菜单"
          aria-haspopup="menu"
          onClick={() => {
            void invoke('toggle_system_menu').catch((err) => {
              console.error('系统菜单打开失败', err)
            })
          }}
        >
          <IconToken className="panel__brand-logo" size="large" />
          <IconChevronDown className="panel__brand-chevron" size="extra-small" />
        </button>
        <div className="panel__workspaces" aria-label="工作区">
          {workspaces.map((workspace) => (
            <Tag
              key={workspace.id}
              className={[
                'panel__workspace',
                workspace.is_focused ? 'panel__workspace--focused' : '',
              ]
                .filter(Boolean)
                .join(' ')}
              size="small"
              shape="circle"
              color={workspace.is_active ? 'blue' : 'grey'}
              type={workspace.is_active ? 'solid' : 'ghost'}
            >
              {workspace.name ?? workspace.idx}
            </Tag>
          ))}
        </div>
        <Typography.Text
          className="panel__title"
          ellipsis={{ showTooltip: false }}
          title={focused?.title ?? ''}
        >
          {focused?.title ?? (error ? 'niri IPC 不可用' : '')}
        </Typography.Text>
      </div>

      <div className="panel__center">
        <Typography.Text className="panel__date" type="tertiary">
          {formatDate(now)}
        </Typography.Text>
        <Typography.Text className="panel__time" strong>
          {formatTime(now)}
        </Typography.Text>
      </div>

      <div className="panel__right">
        {trayItems.length > 0 && (
          <div className="panel__tray" aria-label="系统托盘">
            {trayItems.map((item) => (
              <button
                key={item.name}
                type="button"
                className={[
                  'panel__tray-item',
                  item.status === 'NeedsAttention' ? 'panel__tray-item--attention' : '',
                ]
                  .filter(Boolean)
                  .join(' ')}
                title={item.title || item.id}
                aria-label={item.title || item.id}
                onClick={(event) => void activateTrayItem(item, event)}
                onContextMenu={(event) => {
                  event.preventDefault()
                  void invoke('tray_context_menu', {
                    name: item.name,
                    x: Math.round(event.clientX),
                    y: Math.round(event.clientY),
                  }).catch((err) => console.error('系统托盘菜单失败', err))
                }}
              >
                {item.icon ? (
                  <img src={item.icon} alt="" />
                ) : (
                  <span aria-hidden="true">{(item.title || item.id).slice(0, 1)}</span>
                )}
              </button>
            ))}
          </div>
        )}
        {indicators && (
          <div className="panel__status" aria-label="系统状态">
            {indicators.input_method && (
              <button
                type="button"
                className={[
                  'panel__status-item',
                  'panel__status-button',
                  indicators.input_method.active ? '' : 'panel__status-item--muted',
                ]
                  .filter(Boolean)
                  .join(' ')}
                title={`输入法：${indicators.input_method.name}（${
                  indicators.input_method.active ? '已激活' : '未激活'
                }）`}
                aria-label="切换输入法"
                onClick={() => void toggleInputMethod()}
              >
                <IconLanguage size="small" />
                <span className="panel__ime-label">{indicators.input_method.label}</span>
              </button>
            )}
            {indicators.volume && (
              <button
                type="button"
                className="panel__status-item panel__status-button"
                title={`音量 ${indicators.volume.percent}%${indicators.volume.muted ? '（已静音）' : ''}`}
                aria-label="切换静音"
                onClick={() => void toggleVolume()}
              >
                {indicators.volume.muted ? (
                  <IconVolumeSilentStroked size="small" />
                ) : (
                  <IconVolume2 size="small" />
                )}
              </button>
            )}
            {indicators.network && (
              <span
                className="panel__status-item"
                title={`${indicators.network.kind === 'wifi' ? 'Wi-Fi' : '有线网络'}：${
                  indicators.network.label
                }`}
              >
                {indicators.network.kind === 'wifi' ? (
                  <IconWifi size="small" />
                ) : (
                  <IconGlobe size="small" />
                )}
              </span>
            )}
            {indicators.battery && (
              <span
                className="panel__status-item"
                title={`电池 ${indicators.battery.percent}%（${indicators.battery.state}）`}
              >
                <BatteryGlyph percent={indicators.battery.percent} />
              </span>
            )}
            {indicators.notifications && (
              <span
                className="panel__status-item panel__notification"
                title={`通知：${indicators.notifications.count} 条`}
              >
                <IconBell size="small" />
                {indicators.notifications.count > 0 && (
                  <span className="panel__notification-badge">
                    {indicators.notifications.count > 9 ? '9+' : indicators.notifications.count}
                  </span>
                )}
              </span>
            )}
          </div>
        )}
        <Button
          className="panel__control"
          theme="borderless"
          type="tertiary"
          size="small"
          icon={<IconSlider size="large" />}
          title="控制中心"
          aria-label="控制中心"
          onClick={() => {
            void invoke('toggle_control_center').catch((err) => {
              console.error('控制中心打开失败', err)
            })
          }}
        />
      </div>
    </div>
  )
}

function currentWindowLabel(): string {
  try {
    return getCurrentWindow().label
  } catch {
    return 'main'
  }
}

export function App() {
  const label = currentWindowLabel()
  if (label === 'control') return <ControlCenter />
  if (label === 'menu') return <SystemMenu />
  return <Panel />
}
