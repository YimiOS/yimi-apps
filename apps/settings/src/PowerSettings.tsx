import { invoke } from '@tauri-apps/api/core'
import { Alert, Button, Card } from 'tdesign-react'
import { useEffect, useRef, useState } from 'react'

interface Profiles { active: string; available: string[]; limited: string | null }
interface PowerInfo {
  batteries: { name: string; present: boolean | null; percent: number | null; status: string }[]
  supplies: { name: string; online: boolean | null }[]
  profiles: Profiles | null
  profile_error: string | null
  warnings: string[]
}
type State = { kind: 'loading' } | { kind: 'error'; message: string } | { kind: 'ready'; data: PowerInfo }
const labels: Record<string, string> = { 'power-saver': '节能', balanced: '平衡', performance: '性能' }
const statuses: Record<string, string> = { Charging: '正在充电', Discharging: '正在使用电池', Full: '已充满', 'Not charging': '未充电', Unknown: '未知' }

export function PowerSettings({ onLoadingChange }: { onLoadingChange: (value: boolean) => void }) {
  const [state, setState] = useState<State>({ kind: 'loading' })
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState<{ error: boolean; text: string } | null>(null)
  const mounted = useRef(false)
  const pending = useRef(false)
  useEffect(() => {
    let disposed = false
    mounted.current = true
    onLoadingChange(true)
    invoke<PowerInfo>('power_info')
      .then((data) => { if (!disposed) setState({ kind: 'ready', data }) })
      .catch((e: unknown) => { if (!disposed) setState({ kind: 'error', message: String(e) }) })
      .finally(() => { if (!disposed) onLoadingChange(false) })
    return () => { disposed = true; mounted.current = false }
  }, [onLoadingChange])
  const change = (profile: string) => {
    if (pending.current) return
    pending.current = true
    setBusy(true)
    setMessage(null)
    onLoadingChange(true)
    void invoke<PowerInfo>('change_power_profile', { profile })
      .then((data) => {
        if (!mounted.current) return
        setState({ kind: 'ready', data })
        setMessage({ error: false, text: '电源模式已更新并确认生效。' })
      })
      .catch((e: unknown) => { if (mounted.current) setMessage({ error: true, text: String(e) }) })
      .finally(() => {
        pending.current = false
        if (mounted.current) { setBusy(false); onLoadingChange(false) }
      })
  }
  if (state.kind === 'loading') return <Card className="settings__card"><p role="status">正在读取电源状态…</p></Card>
  if (state.kind === 'error') return <Alert theme="error" title="无法读取电源" message={`${state.message}。请点击右上角“刷新”重试。`} />
  const data = state.data
  return <>
    {message && <Alert theme={message.error ? 'error' : 'success'} message={message.text} />}
    {data.warnings.map((warning) => <Alert key={warning} theme="warning" message={warning} />)}
    <Card className="settings__card" title="供电状态">
      {data.supplies.length === 0 && <p>未检测到外接供电设备。</p>}
      {data.supplies.map((supply) => <div className="settings__row" key={supply.name}><span>{supply.name}</span><span>{supply.online === null ? '状态未知' : supply.online ? '已连接电源' : '未连接电源'}</span></div>)}
    </Card>
    <Card className="settings__card" title="电池">
      {data.batteries.length === 0 && <p role="status">未检测到系统电池。</p>}
      {data.batteries.map((battery) => <div className="settings__power-battery" key={battery.name}>
        <strong>{battery.name}</strong>
        <p>{battery.present === false ? '电池未安装' : `${battery.percent === null ? '电量未知' : `${battery.percent}%`} · ${statuses[battery.status] ?? battery.status}`}</p>
      </div>)}
    </Card>
    <Card className="settings__card" title="电源模式">
      {data.profiles ? <>
        <p>当前：{labels[data.profiles.active] ?? data.profiles.active}</p>
        <div className="settings__power-profiles">
          {data.profiles.available.map((profile) => <Button key={profile} theme={data.profiles?.active === profile ? 'primary' : 'default'} variant="outline" disabled={busy || profile === data.profiles?.active || !labels[profile]} onClick={() => change(profile)}>{labels[profile] ?? profile}</Button>)}
        </div>
        {data.profiles.available.length === 0 && <p>服务未提供可选电源模式。</p>}
        {data.profiles.limited && <Alert theme="warning" message={`当前性能受到限制：${data.profiles.limited}`} />}
        <p className="settings__storage-note">仅展示系统支持的模式。可用模式和实际效果取决于硬件及电源服务。</p>
      </> : <Alert theme="warning" title="电源模式暂不可用" message={data.profile_error ?? '系统未提供电源模式服务。'} />}
    </Card>
  </>
}
