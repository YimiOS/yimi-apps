import { invoke } from '@tauri-apps/api/core'
import { Alert, Card, Typography } from 'tdesign-react'
import { DesktopIcon } from 'tdesign-icons-react'
import { useEffect, useState } from 'react'

interface DisplayOutput {
  name: string
  x: number
  y: number
  width: number
  height: number
  scale: number
  transform: string
}

type DisplayState =
  | { kind: 'loading' }
  | { kind: 'error'; message: string }
  | { kind: 'ready'; outputs: DisplayOutput[] }

function orientation(transform: string): string {
  const labels: Record<string, string> = {
    normal: '正常', '90': '旋转 90°', '180': '旋转 180°', '270': '旋转 270°',
    flipped: '水平翻转', 'flipped-90': '翻转并旋转 90°',
    'flipped-180': '翻转并旋转 180°', 'flipped-270': '翻转并旋转 270°',
    _90: '旋转 90°', _180: '旋转 180°', _270: '旋转 270°',
    flipped90: '翻转并旋转 90°', flipped180: '翻转并旋转 180°', flipped270: '翻转并旋转 270°',
  }
  return labels[transform.toLowerCase()] ?? transform
}

function Detail({ label, value }: { label: string; value: string }) {
  return (
    <div className="settings__row">
      <Typography.Text className="settings__label" theme="secondary">{label}</Typography.Text>
      <Typography.Text className="settings__value">{value}</Typography.Text>
    </div>
  )
}

export function DisplaySettings({ onLoadingChange }: { onLoadingChange: (loading: boolean) => void }) {
  const [state, setState] = useState<DisplayState>({ kind: 'loading' })
  useEffect(() => {
    let disposed = false
    onLoadingChange(true)
    invoke<DisplayOutput[]>('display_info')
      .then((outputs) => { if (!disposed) setState({ kind: 'ready', outputs }) })
      .catch((error: unknown) => { if (!disposed) setState({ kind: 'error', message: String(error) }) })
      .finally(() => { if (!disposed) onLoadingChange(false) })
    return () => { disposed = true }
  }, [onLoadingChange])

  if (state.kind === 'loading') {
    return <Card className="settings__card"><div className="settings__storage-loading" role="status">正在读取显示器…</div></Card>
  }
  if (state.kind === 'error') {
    return <Alert theme="error" title="无法读取显示器" message={`${state.message}。请点击右上角“刷新”重试。`} />
  }
  if (state.outputs.length === 0) {
    return <Card className="settings__card"><p role="status">当前没有启用的显示器。</p></Card>
  }
  return (
    <>
      {state.outputs.map((output) => (
        <Card className="settings__card" key={output.name}>
          <div className="settings__display-heading">
            <DesktopIcon aria-hidden="true" />
            <h3>{output.name}</h3>
          </div>
          <div className="settings__rows">
            <Detail label="逻辑尺寸" value={`${output.width} × ${output.height}`} />
            <Detail label="缩放" value={`${new Intl.NumberFormat('zh-CN', { maximumFractionDigits: 2 }).format(output.scale * 100)}%`} />
            <Detail label="方向" value={orientation(output.transform)} />
            <Detail label="桌面位置" value={`X ${output.x}，Y ${output.y}`} />
          </div>
        </Card>
      ))}
      <p className="settings__storage-note">逻辑尺寸表示显示器在桌面布局中占用的大小。当前页面用于查看显示状态，分辨率、缩放和排列调整将在后续提供。</p>
    </>
  )
}
