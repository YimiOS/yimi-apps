import { invoke } from '@tauri-apps/api/core'
import { Alert, Button, Card, Slider, Switch, Tag } from 'tdesign-react'
import { useEffect, useRef, useState } from 'react'

interface AudioDevice {
  name: string
  description: string
  muted: boolean
  state: string
  is_default: boolean
  channels: { name: string; percent: number }[]
}
interface AudioInfo { outputs: AudioDevice[]; inputs: AudioDevice[] }
type State = { kind: 'loading' } | { kind: 'error'; message: string } | { kind: 'ready'; data: AudioInfo }

type Direction = 'output' | 'input'
type Action = { type: 'volume'; channel: string; percent: number } | { type: 'mute'; muted: boolean } | { type: 'default' }
type Change = (direction: Direction, name: string, action: Action) => void

function VolumeControl({ channel, disabled, change }: { channel: AudioDevice['channels'][number]; disabled: boolean; change: (percent: number) => void }) {
  const [draft, setDraft] = useState(Math.round(channel.percent))
  return <div className="settings__audio-volume">
    <Slider
      min={0} max={100} step={1} value={Math.min(100, draft)} disabled={disabled}
      label="${value}%"
      onChange={(value) => { if (typeof value === 'number') setDraft(value) }}
      onChangeEnd={(value) => {
        if (typeof value === 'number' && value !== Math.round(channel.percent)) change(value)
      }}
    />
    <span className="settings__audio-percent">{draft}%</span>
  </div>
}

function Devices({ title, devices, direction, busy, change }: { title: string; devices: AudioDevice[]; direction: Direction; busy: boolean; change: Change }) {
  return (
    <Card className="settings__card" title={title}>
      {devices.length === 0 ? <p role="status">没有可用的{title}设备。</p> : devices.map((device) => (
        <div key={device.name} className="settings__audio-device">
          <div className="settings__audio-heading">
            <strong>{device.description}</strong>
            {device.is_default && <Tag theme="primary" variant="light">默认设备</Tag>}
          </div>
          <p className="settings__audio-name">{device.name}</p>
          <dl className="settings__audio-details">
            <div><dt>静音</dt><dd><Switch aria-label={`${device.description}静音`} value={device.muted} disabled={busy} onChange={(muted) => change(direction, device.name, { type: 'mute', muted: Boolean(muted) })} /></dd></div>
            <div><dt>状态</dt><dd>{{ RUNNING: '正在使用', IDLE: '空闲', SUSPENDED: '待机' }[device.state] ?? device.state}</dd></div>
            {device.channels.length === 0 ? <div><dt>音量</dt><dd>暂不可用</dd></div> : device.channels.map((channel) => (
              <div key={channel.name}><dt>{channel.name === 'front-left' ? '左声道' : channel.name === 'front-right' ? '右声道' : channel.name === 'mono' ? '单声道' : channel.name}</dt><dd><VolumeControl key={`${device.name}:${channel.name}:${channel.percent}`} channel={channel} disabled={busy} change={(percent) => change(direction, device.name, { type: 'volume', channel: channel.name, percent })} /></dd></div>
            ))}
          </dl>
          {!device.is_default && <Button variant="outline" disabled={busy} onClick={() => change(direction, device.name, { type: 'default' })}>设为默认{title}设备</Button>}
        </div>
      ))}
    </Card>
  )
}

export function AudioSettings({ onLoadingChange }: { onLoadingChange: (loading: boolean) => void }) {
  const mounted = useRef(false)
  const pending = useRef(false)
  const [busy, setBusy] = useState(false)
  const [revision, setRevision] = useState(0)
  const [message, setMessage] = useState<{ error: boolean; text: string } | null>(null)
  const [state, setState] = useState<State>({ kind: 'loading' })
  useEffect(() => {
    let disposed = false
    mounted.current = true
    onLoadingChange(true)
    invoke<AudioInfo>('audio_info')
      .then((data) => { if (!disposed) setState({ kind: 'ready', data }) })
      .catch((e: unknown) => { if (!disposed) setState({ kind: 'error', message: String(e) }) })
      .finally(() => { if (!disposed) onLoadingChange(false) })
    return () => { disposed = true; mounted.current = false }
  }, [onLoadingChange])
  const change: Change = (direction, name, action) => {
    if (pending.current) return
    pending.current = true
    setBusy(true)
    setMessage(null)
    onLoadingChange(true)
    void invoke<AudioInfo>('change_audio', { direction, name, action })
      .then((data) => {
        if (!mounted.current) return
        setState({ kind: 'ready', data })
        setMessage({ error: false, text: '操作完成，已读取最新声音状态。' })
      })
      .catch((e: unknown) => { if (mounted.current) setMessage({ error: true, text: String(e) }) })
      .finally(() => {
        pending.current = false
        if (mounted.current) { setRevision((value) => value + 1); setBusy(false); onLoadingChange(false) }
      })
  }
  if (state.kind === 'loading') return <Card className="settings__card"><p role="status">正在读取声音设备…</p></Card>
  if (state.kind === 'error') return <Alert theme="error" title="无法读取声音设备" message={`${state.message}。请点击右上角“刷新”重试。`} />
  return <>
    {message && <Alert theme={message.error ? 'error' : 'success'} message={message.text} />}
    <Devices key={`output:${revision}`} title="输出" devices={state.data.outputs} direction="output" busy={busy} change={change} />
    <Devices key={`input:${revision}`} title="输入" devices={state.data.inputs} direction="input" busy={busy} change={change} />
    <p className="settings__storage-note">音量调整范围为 0–100%，逐声道应用。默认设备用于后续音频播放或录音，现有应用可能继续使用原设备。</p>
  </>
}
