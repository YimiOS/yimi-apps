import { invoke } from '@tauri-apps/api/core'
import { Banner, Button, Card, Space, Typography } from '@douyinfe/semi-ui'
import { IconClose, IconExit, IconRefresh } from '@douyinfe/semi-icons'
import { useState } from 'react'
import type { MouseEvent } from 'react'
import './control.css'

type PowerAction = 'logout' | 'reboot' | 'poweroff'

const LABELS: Record<PowerAction, string> = {
  logout: '注销',
  reboot: '重启',
  poweroff: '关机',
}

export function ControlCenter() {
  const [confirm, setConfirm] = useState<PowerAction | null>(null)
  const [error, setError] = useState<string | null>(null)

  const close = () => {
    void invoke('toggle_control_center').catch((err) => {
      console.error('关闭控制中心失败', err)
    })
  }

  const stop = (event: MouseEvent) => event.stopPropagation()

  const run = async (action: PowerAction) => {
    try {
      await invoke('power_action', { action })
    } catch (err) {
      setError(String(err))
      setConfirm(null)
    }
  }

  return (
    <div className="control-layer" onMouseDown={close}>
      <div className="control-card" onMouseDown={stop}>
        <Card
          className="control"
          title="控制中心"
          headerExtraContent={
            <Button
              theme="borderless"
              type="tertiary"
              size="small"
              icon={<IconClose />}
              aria-label="关闭"
              title="关闭"
              onClick={close}
            />
          }
        >
          {error && (
            <Banner
              className="control__error"
              type="danger"
              description={error}
              onClose={() => setError(null)}
            />
          )}

          {confirm ? (
            <div className="control__confirm">
              <Typography.Text>确认{LABELS[confirm]}？</Typography.Text>
              <Space className="control__confirm-actions">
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
            <Space className="control__actions" vertical>
              <Button
                block
                type="primary"
                theme="solid"
                icon={<IconExit />}
                onClick={() => setConfirm('logout')}
              >
                注销
              </Button>
              <Button
                block
                type="warning"
                theme="solid"
                icon={<IconRefresh />}
                onClick={() => setConfirm('reboot')}
              >
                重启
              </Button>
              <Button
                block
                type="danger"
                theme="solid"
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
