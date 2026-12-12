import { invoke } from '@tauri-apps/api/core'
import { Alert, Card } from 'tdesign-react'
import { HardDriveIcon } from 'tdesign-icons-react'
import { useEffect, useState } from 'react'

interface StorageVolume {
  name: string
  path: string
  total_bytes: number
  used_bytes: number
  available_bytes: number
  reserved_bytes: number
}
interface StorageInfo {
  volumes: StorageVolume[]
  warnings: string[]
  updated_at: number
}
type StorageState = { kind: 'loading' } | { kind: 'error'; message: string } | { kind: 'ready'; data: StorageInfo }

function formatBytes(bytes: number): string {
  const units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB']
  let value = bytes
  let unit = 0
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000
    unit += 1
  }
  return `${new Intl.NumberFormat('zh-CN', { maximumFractionDigits: 1 }).format(value)} ${units[unit]}`
}

function VolumeCard({ volume }: { volume: StorageVolume }) {
  const availablePercent = volume.available_bytes / volume.total_bytes * 100
  const segments = [
    { key: 'used', label: '已用', bytes: volume.used_bytes },
    { key: 'reserved', label: '系统保留', bytes: volume.reserved_bytes },
    { key: 'available', label: '可用', bytes: volume.available_bytes },
  ]
  return (
    <Card className="settings__card settings__storage-card">
      <div className="settings__storage-heading">
        <span className="settings__storage-icon"><HardDriveIcon /></span>
        <div>
          <h3>{volume.name}</h3>
          <p>{volume.path === '/' ? '系统与应用所在的磁盘' : '用户文件所在的独立磁盘'}</p>
        </div>
      </div>
      <div className="settings__storage-capacity">
        <div>
          <strong>{formatBytes(volume.available_bytes)}</strong>
          <span>可用空间</span>
        </div>
        <p>总容量 {formatBytes(volume.total_bytes)}</p>
      </div>
      <div className="settings__storage-bar" role="img" aria-label={segments.map((segment) => `${segment.label} ${formatBytes(segment.bytes)}`).join('，')}>
        {segments.map((segment) => (
          <span
            key={segment.key}
            className={`settings__storage-segment settings__storage-segment--${segment.key}`}
            style={{ width: `${segment.bytes / volume.total_bytes * 100}%` }}
            title={`${segment.label} ${formatBytes(segment.bytes)}`}
          />
        ))}
      </div>
      <dl className="settings__storage-legend">
        {segments.filter((segment) => segment.bytes > 0 || segment.key !== 'reserved').map((segment) => (
          <div key={segment.key}>
            <dt><i className={`settings__storage-segment--${segment.key}`} />{segment.label}</dt>
            <dd>{formatBytes(segment.bytes)}</dd>
          </div>
        ))}
      </dl>
      {availablePercent < 10 && (
        <Alert theme="warning" message="磁盘可用空间不足 10%，建议整理不再需要的文件。" />
      )}
      <div className="settings__storage-details">
        <span>磁盘位置</span><span>{volume.path}</span>
      </div>
      {volume.reserved_bytes > 0 && (
        <p className="settings__storage-note">系统保留的空间未计入当前用户可用空间。</p>
      )}
    </Card>
  )
}

export function StorageSettings({ onLoadingChange }: { onLoadingChange: (loading: boolean) => void }) {
  const [state, setState] = useState<StorageState>({ kind: 'loading' })
  useEffect(() => {
    let disposed = false
    invoke<StorageInfo>('storage_info')
      .then((data) => { if (!disposed) setState({ kind: 'ready', data }) })
      .catch((error: unknown) => { if (!disposed) setState({ kind: 'error', message: String(error) }) })
      .finally(() => { if (!disposed) onLoadingChange(false) })
    return () => { disposed = true }
  }, [onLoadingChange])

  if (state.kind === 'loading') {
    return <Card className="settings__card"><div className="settings__storage-loading" role="status">正在读取存储空间…</div></Card>
  }
  if (state.kind === 'error') {
    return <Alert theme="error" title="无法读取存储空间" message={`${state.message}。请点击右上角“刷新”重试。`} />
  }
  return (
    <>
      {state.data.warnings.map((warning) => <Alert key={warning} theme="warning" message={warning} />)}
      {state.data.volumes.map((volume) => <VolumeCard key={volume.path} volume={volume} />)}
      <p className="settings__storage-footer">
        更新于 {new Date(state.data.updated_at * 1000).toLocaleTimeString('zh-CN')} · 容量按十进制计算（1 GB = 10 亿字节）。
      </p>
    </>
  )
}
