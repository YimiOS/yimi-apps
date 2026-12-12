import { invoke } from '@tauri-apps/api/core'
import { Alert, Card } from 'tdesign-react'
import { useEffect, useState } from 'react'

interface Device { interface: string; kind: number; state: number; connection: string | null; addresses: string[]; gateways: string[] }
interface NetworkInfo { state: number; connectivity: number; enabled: boolean; wifi_enabled: boolean; wifi_hardware_enabled: boolean; devices: Device[]; warnings: string[] }
type State = { kind: 'loading' } | { kind: 'error'; message: string } | { kind: 'ready'; data: NetworkInfo }
const states: Record<number, string> = { 0: '未知', 10: '未托管', 20: '不可用', 30: '未连接', 40: '准备连接', 50: '配置中', 60: '等待身份验证', 70: '获取网络地址', 80: '检查连接', 90: '完成配置', 100: '已连接', 110: '正在断开', 120: '连接失败' }
const connectivity: Record<number, string> = { 0: '未知', 1: '未连接互联网', 2: '需要网页登录', 3: '连接受限', 4: '已连接互联网' }
function Detail({ label, value }: { label: string; value: string }) { return <div className="settings__row"><span className="settings__label">{label}</span><span className="settings__value">{value}</span></div> }
export function NetworkSettings({ onLoadingChange }: { onLoadingChange: (value: boolean) => void }) {
  const [state, setState] = useState<State>({ kind: 'loading' })
  useEffect(() => {
    let disposed = false
    onLoadingChange(true)
    invoke<NetworkInfo>('network_info')
      .then((data) => { if (!disposed) setState({ kind: 'ready', data }) })
      .catch((e: unknown) => { if (!disposed) setState({ kind: 'error', message: String(e) }) })
      .finally(() => { if (!disposed) onLoadingChange(false) })
    return () => { disposed = true }
  }, [onLoadingChange])
  if (state.kind === 'loading') return <Card className="settings__card"><p role="status">正在读取网络状态…</p></Card>
  if (state.kind === 'error') return <Alert theme="error" title="网络信息暂不可用" message={`${state.message}。请点击右上角“刷新”重试。`} />
  const data = state.data
  const wifi = data.devices.some((d) => d.kind === 2)
  return <>
    {data.warnings.map((warning, index) => <Alert key={`${index}:${warning}`} theme="warning" message={warning} />)}
    <Card className="settings__card" title="网络状态">
      <Detail label="网络服务" value={data.enabled ? '已启用' : '已关闭'} />
      <Detail label="连接状态" value={({ 0: '未知', 10: '休眠', 20: '未连接', 30: '正在断开', 40: '正在连接', 50: '已连接本地网络', 60: '已连接站点网络', 70: '已连接全局网络' } as Record<number, string>)[data.state] ?? `未知状态 (${data.state})`} />
      <Detail label="互联网" value={connectivity[data.connectivity] ?? `未知状态 (${data.connectivity})`} />
      <Detail label="无线网络" value={!wifi ? '未检测到 Wi-Fi 设备' : !data.wifi_hardware_enabled ? '硬件无线开关已关闭' : data.wifi_enabled ? '已启用' : '已关闭'} />
    </Card>
    {data.devices.length === 0 && <Card className="settings__card"><p role="status">未检测到可用网络接口。</p></Card>}
    {data.devices.map((device) => <Card className="settings__card" title={device.interface} key={device.interface}>
      <Detail label="类型" value={({ 1: '以太网', 2: 'Wi-Fi', 5: '蓝牙网络', 8: '移动宽带', 10: '绑定接口', 13: '网桥', 14: 'VLAN', 29: 'WireGuard' } as Record<number, string>)[device.kind] ?? `网络接口 (${device.kind})`} />
      <Detail label="状态" value={states[device.state] ?? `未知状态 (${device.state})`} />
      <Detail label="连接名称" value={device.connection ?? '无活动连接'} />
      <Detail label="IP 地址" value={device.addresses.join('；') || '未分配'} />
      <Detail label="网关" value={device.gateways.join('；') || '未提供'} />
    </Card>)}
    <p className="settings__storage-note">互联网状态来自系统最近一次检测。本页面仅查看网络信息，连接管理将在后续提供。</p>
  </>
}
