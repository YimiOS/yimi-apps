import { invoke } from '@tauri-apps/api/core'
import { Alert, Button, Card, Select } from 'tdesign-react'
import { useEffect, useRef, useState } from 'react'

interface Application { id: string; name: string }
interface Association { mime: string; label: string; current: Application | null; applications: Application[] }
type State = { kind: 'loading' } | { kind: 'error'; message: string } | { kind: 'ready'; data: Association[] }

function AssociationRow({ item, busy, change }: { item: Association; busy: boolean; change: (id: string) => void }) {
  const [selected, setSelected] = useState(item.applications.some((app) => app.id === item.current?.id) ? item.current!.id : '')
  const options = item.applications.map((app) => ({ label: `${app.name} (${app.id})`, value: app.id }))
  return (
    <div className="settings__default-app">
      <div>
        <h3>{item.label}</h3>
        <p>当前：{item.current?.name ?? '未设置'}</p>
        <span>{item.mime}</span>
      </div>
      <div className="settings__default-app-controls">
        <Select
          aria-label={`${item.label}默认应用`}
          value={selected || undefined}
          options={options}
          placeholder={options.length > 0 ? '选择应用' : '没有已注册的应用'}
          disabled={busy || options.length === 0}
          onChange={(value) => setSelected(String(value))}
          filterable
        />
        <Button variant="outline" disabled={busy || !options.some((o) => o.value === selected) || selected === item.current?.id} onClick={() => change(selected)}>应用</Button>
      </div>
    </div>
  )
}

export function DefaultAppsSettings({ onLoadingChange }: { onLoadingChange: (value: boolean) => void }) {
  const [state, setState] = useState<State>({ kind: 'loading' })
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState<{ error: boolean; text: string } | null>(null)
  const [revision, setRevision] = useState(0)
  const mounted = useRef(false)
  const pending = useRef(false)
  useEffect(() => {
    let disposed = false
    mounted.current = true
    onLoadingChange(true)
    invoke<Association[]>('default_apps_info')
      .then((data) => { if (!disposed) setState({ kind: 'ready', data }) })
      .catch((e: unknown) => { if (!disposed) setState({ kind: 'error', message: String(e) }) })
      .finally(() => { if (!disposed) onLoadingChange(false) })
    return () => { disposed = true; mounted.current = false }
  }, [onLoadingChange])

  const change = (mime: string, id: string) => {
    if (pending.current) return
    pending.current = true
    setBusy(true)
    setMessage(null)
    onLoadingChange(true)
    void invoke<Association[]>('change_default_app', { mime, id })
      .then((data) => {
        if (!mounted.current) return
        setState({ kind: 'ready', data })
        setRevision((value) => value + 1)
        setMessage({ error: false, text: '默认应用已更新，已核对系统返回的默认程序。' })
      })
      .catch((e: unknown) => { if (mounted.current) setMessage({ error: true, text: String(e) }) })
      .finally(() => {
        pending.current = false
        if (mounted.current) { setBusy(false); onLoadingChange(false) }
      })
  }

  if (state.kind === 'loading') return <Card className="settings__card"><p role="status">正在读取默认应用…</p></Card>
  if (state.kind === 'error') return <Alert theme="error" title="无法读取默认应用" message={`${state.message}。请点击右上角“刷新”重试。`} />
  return <>
    {message && <Alert theme={message.error ? 'error' : 'success'} message={message.text} />}
    <Card className="settings__card">
      {state.data.map((item) => <AssociationRow key={`${revision}:${item.mime}`} item={item} busy={busy} change={(id) => change(item.mime, id)} />)}
    </Card>
    <p className="settings__storage-note">每次仅更改对应的链接或文件类型。HTTP 与 HTTPS 网页分别设置；更改一种图片或视频格式不会影响其他格式。仅列出已注册此类型的应用。</p>
  </>
}
