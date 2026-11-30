import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useEffect, useState } from 'react'
import type { MouseEvent } from 'react'

interface DockMenuPayload {
  appId: string
  label: string
  key: string
  custom: boolean
  canPin: boolean
  running: boolean
  windowId: number | null
  left: number
  top: number
  bottom: number | null
}

interface DockMenuAction {
  action: 'open' | 'pin' | 'unpin' | 'close'
  appId: string
  key: string
  custom: boolean
  windowId: number | null
}

export function DockMenu() {
  const [menu, setMenu] = useState<DockMenuPayload | null>(null)

  useEffect(() => {
    let disposed = false
    let unlisten: (() => void) | undefined

    const load = async () => {
      try {
        const payload = await invoke<DockMenuPayload | null>('dock_menu_payload')
        if (!disposed) {
          // 菜单 WebView 第一次显示时可能错过 dock-menu-open；轮询保证首次也能取到状态。
          setMenu((prev) =>
            JSON.stringify(prev) === JSON.stringify(payload) ? prev : payload,
          )
        }
      } catch (err) {
        if (!disposed) console.error('Dock 菜单状态读取失败', err)
      }
    }

    void load()
    const timer = window.setInterval(() => void load(), 250)
    void listen<DockMenuPayload>('dock-menu-open', (event) => {
      if (!disposed) setMenu(event.payload)
    }).then((stop) => {
      if (disposed) stop()
      else unlisten = stop
    })

    return () => {
      disposed = true
      window.clearInterval(timer)
      unlisten?.()
    }
  }, [])

  const close = () => {
    setMenu(null)
    void invoke('close_dock_menu').catch((err) => {
      console.error('Dock 菜单关闭失败', err)
    })
  }

  useEffect(() => {
    if (!menu) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault()
        close()
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [menu])

  if (!menu) return null

  const run = (action: DockMenuAction['action']) => {
    const request: DockMenuAction = {
      action,
      appId: menu.appId,
      key: menu.key,
      custom: menu.custom,
      windowId: menu.windowId,
    }
    setMenu(null)
    void invoke('dock_menu_action', { action: request }).catch((err) => {
      console.error('Dock 菜单动作失败', err)
    })
  }

  const stop = (event: MouseEvent) => event.stopPropagation()

  return (
    <div
      className="dock-menu-layer"
      onMouseDown={close}
      onContextMenu={(event) => event.preventDefault()}
    >
      <div
        className="dock-menu"
        role="menu"
        aria-label={`${menu.label} 操作`}
        style={{
          left: menu.left,
          top: menu.bottom === null ? menu.top : undefined,
          bottom: menu.bottom ?? undefined,
        }}
        onMouseDown={stop}
        onContextMenu={(event) => event.preventDefault()}
      >
        <div className="dock-menu__title">{menu.label}</div>
        <button
          type="button"
          className="dock-menu__item"
          role="menuitem"
          onClick={() => run('open')}
        >
          打开
        </button>
        {menu.canPin && (
          <button
            type="button"
            className="dock-menu__item"
            role="menuitem"
            onClick={() => run('pin')}
          >
            固定到 Dock
          </button>
        )}
        {menu.custom && (
          <button
            type="button"
            className="dock-menu__item"
            role="menuitem"
            onClick={() => run('unpin')}
          >
            从 Dock 移除
          </button>
        )}
        {menu.running && menu.windowId !== null && (
          <button
            type="button"
            className="dock-menu__item dock-menu__item--danger"
            role="menuitem"
            onClick={() => run('close')}
          >
            关闭窗口
          </button>
        )}
      </div>
    </div>
  )
}
