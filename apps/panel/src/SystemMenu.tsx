import { invoke } from '@tauri-apps/api/core'
import { Banner, Button, Card, Space, Typography } from '@douyinfe/semi-ui'
import {
  IconClose,
  IconExit,
  IconInfoCircle,
  IconRefresh,
} from '@douyinfe/semi-icons'
import { useState } from 'react'
import type { MouseEvent } from 'react'
import './system-menu.css'

type SystemAction = 'reboot' | 'poweroff'

const LABELS: Record<SystemAction, string> = {
  reboot: '重启',
  poweroff: '关机',
}

export function SystemMenu() {
  const [confirm, setConfirm] = useState<SystemAction | null>(null)
  const [error, setError] = useState<string | null>(null)

  const close = () => {
    void invoke('toggle_system_menu').catch((err) => {
      console.error('关闭系统菜单失败', err)
    })
  }

  const stop = (event: MouseEvent) => event.stopPropagation()

  const openSettings = async () => {
    try {
      // Settings 是普通应用窗口；已打开时优先聚焦，避免系统信息菜单叠出多个实例。
      const raw = await invoke<string>('niri_ipc', { args: ['windows'] })
      const windows = JSON.parse(raw) as { id: number; app_id: string }[]
      const existing = windows.find((window) => window.app_id === 'yimi-settings')
      if (existing) {
        await invoke('focus_window', { id: existing.id })
      } else {
        await invoke('open_settings')
      }
      close()
    } catch (err) {
      setError(String(err))
    }
  }

  const run = async (action: SystemAction) => {
    try {
      await invoke('power_action', { action })
      close()
    } catch (err) {
      setError(String(err))
      setConfirm(null)
    }
  }

  return (
    <div className="system-menu-layer" onMouseDown={close}>
      <div className="system-menu-card" onMouseDown={stop}>
        <Card
          className="system-menu"
          title="Yimi"
          headerExtraContent={
            <Button
              theme="borderless"
              type="tertiary"
              size="small"
              icon={<IconClose />}
              aria-label="关闭系统菜单"
              title="关闭"
              onClick={close}
            />
          }
        >
          {error && (
            <Banner
              className="system-menu__error"
              type="danger"
              description={error}
              onClose={() => setError(null)}
            />
          )}

          {confirm ? (
            <div className="system-menu__confirm">
              <Typography.Text>确认{LABELS[confirm]}？</Typography.Text>
              <Space className="system-menu__confirm-actions">
                <Button onClick={() => setConfirm(null)}>取消</Button>
                <Button
                  type={confirm === 'poweroff' ? 'danger' : 'warning'}
                  theme="solid"
                  onClick={() => void run(confirm)}
                >
                  确认{LABELS[confirm]}
                </Button>
              </Space>
            </div>
          ) : (
            <Space className="system-menu__actions" vertical>
              <Button
                block
                theme="borderless"
                type="tertiary"
                icon={<IconInfoCircle />}
                onClick={() => void openSettings()}
              >
                系统信息
              </Button>
              <Button
                block
                theme="borderless"
                type="tertiary"
                icon={<IconRefresh />}
                onClick={() => setConfirm('reboot')}
              >
                重启
              </Button>
              <Button
                block
                theme="borderless"
                type="danger"
                icon={<IconExit />}
                onClick={() => setConfirm('poweroff')}
              >
                关机
              </Button>
            </Space>
          )}
        </Card>
      </div>
    </div>
  )
}
