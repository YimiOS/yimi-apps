import { invoke } from '@tauri-apps/api/core'
import {
  Alert,
  Avatar,
  Button,
  Card,
  Dialog,
  Input,
  Menu,
  Radio,
  Popconfirm,
  Select,
  Space,
  Switch,
  Tag,
  Typography,
} from 'tdesign-react'
import {
  AppIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  HardDriveIcon,
  DesktopIcon,
  InfoCircleIcon,
  KeyboardIcon,
  PaletteIcon,
  PoweroffIcon,
  RefreshIcon,
  SearchIcon,
  SecuredIcon,
  SettingIcon,
  SoundIcon,
  InternetIcon,
} from 'tdesign-icons-react'
import { useCallback, useEffect, useState } from 'react'
import './styles.css'
import { StorageSettings } from './StorageSettings'
import { DisplaySettings } from './DisplaySettings'
import { AudioSettings } from './AudioSettings'
import { DefaultAppsSettings } from './DefaultAppsSettings'
import { PowerSettings } from './PowerSettings'
import { NetworkSettings } from './NetworkSettings'

// macOS-inspired hierarchy; only implemented categories are shown.
const sections = [
  { id: 'network', label: '网络', description: '查看有线、无线网络及当前连接信息', icon: InternetIcon, group: '网络与连接' },
  { id: 'general', label: '通用', description: '管理系统存储空间与通用选项', icon: SettingIcon, group: '系统与外观' },
  { id: 'appearance', label: '外观', description: '调整设置应用的主题与显示风格', icon: PaletteIcon, group: '系统与外观' },
  { id: 'security', label: '隐私与安全性', description: '管理应用更新的可信签名密钥', icon: SecuredIcon, group: '系统与外观' },
  { id: 'display', label: '显示器', description: '查看显示器的尺寸、缩放、方向与桌面位置', icon: DesktopIcon, group: '硬件' },
  { id: 'audio', label: '声音', description: '查看输出与输入设备、音量及静音状态', icon: SoundIcon, group: '硬件' },
  { id: 'power', label: '电源', description: '查看供电、电池状态并选择电源模式', icon: PoweroffIcon, group: '硬件' },
  { id: 'ime', label: '键盘与输入法', description: '管理输入法与中英文切换', icon: KeyboardIcon, group: '硬件' },
  { id: 'apps', label: '应用管理', description: '安装、更新和管理应用权限', icon: AppIcon, group: '应用与会话' },
  { id: 'defaults', label: '默认应用', description: '选择网页、邮件和常见文件的默认打开程序', icon: AppIcon, group: '应用与会话' },
  { id: 'session', label: '会话', description: '查看当前桌面会话与登录选项', icon: PoweroffIcon, group: '应用与会话' },
  { id: 'about', label: '关于本机', description: '查看设备信息与系统运行环境', icon: InfoCircleIcon, group: '应用与会话' },
] as const

type SectionId = (typeof sections)[number]['id']
type ThemeMode = 'system' | 'light' | 'dark'

interface SystemInfo {
  hostname: string
  os: string
  kernel: string
  session: string
  compositor: string
  screen: string
  input_method: string
  keyboard_layout: string
}

interface UpdateInfo {
  current_version: string
  latest_version: string
  download_url: string
  sha256: string
  notes: string
  available: boolean
  signature_verified: boolean
  signature_key: string
  next_key_id: string
  next_public_key: string
}

interface UpdateCheckResult {
  id: string
  name: string
  available: boolean
  update: UpdateInfo | null
  error: string | null
}

interface UpdateStatus {
  schema: number
  checked_at: number
  results: UpdateCheckResult[]
}

interface TrustedKey {
  key_id: string
  path: string
  system: boolean
  revoked: boolean
}

interface SandboxPermission {
  path: string
  read_only: boolean
}

interface InstalledApp {
  id: string
  name: string
  comment: string
  kind: string
  path: string
  system: boolean
  source_path: string
  source_sha256: string
  enhanced: boolean
  version: string
  update_url: string
  homepage: string
  license: string
}

function updatesFromStatus(
  status: UpdateStatus | null,
  apps: InstalledApp[],
): Record<string, UpdateInfo> {
  if (!status) return {}
  const byId = new Map(apps.map((app) => [app.id, app]))
  const updates: Record<string, UpdateInfo> = {}
  for (const result of status.results) {
    const app = byId.get(result.id)
    if (!result.update || !app) continue
    if (result.update.current_version !== app.version) continue
    updates[result.id] = result.update
  }
  return updates
}

function formatCheckedAt(value: number): string {
  if (!value) return '未知时间'
  return new Date(value * 1000).toLocaleString()
}

function InfoRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="settings__row">
      <Typography.Text className="settings__label" theme="secondary">
        {label}
      </Typography.Text>
      <Typography.Text className="settings__value">{value}</Typography.Text>
    </div>
  )
}

function InstalledAppRow({
  app,
  busy,
  sandboxed,
  sandboxBusy,
  networkDisabled,
  networkBusy,
  update,
  updateBusy,
  onCheckUpdate,
  onUpdate,
  onReimport,
  onRemove,
  onSetSandbox,
  onPermissions,
  onSetNetwork,
}: {
  app: InstalledApp
  busy: boolean
  sandboxed: boolean
  sandboxBusy: boolean
  networkDisabled: boolean
  networkBusy: boolean
  update?: UpdateInfo
  updateBusy: boolean
  onCheckUpdate: (app: InstalledApp) => void
  onUpdate: (app: InstalledApp) => void
  onReimport: (app: InstalledApp) => void
  onRemove: (app: InstalledApp) => void
  onSetSandbox: (app: InstalledApp, sandboxed: boolean) => void
  onPermissions: (app: InstalledApp) => void
  onSetNetwork: (app: InstalledApp, online: boolean) => void
}) {
  const kindLabel = app.kind === 'iapp' ? 'AppImage' : 'Yimi'
  return (
    <div className="settings__app">
      <Avatar className="settings__app-avatar" size="small">
        {app.name.slice(0, 1)}
      </Avatar>
      <div className="settings__app-main">
        <div className="settings__app-title">
          <Typography.Text strong>{app.name}</Typography.Text>
          <Tag theme={app.kind === 'iapp' ? 'primary' : 'default'}
            variant="light" size="small">
            {kindLabel}
          </Tag>
          {app.system && (
            <Tag theme="default" variant="light" size="small">
              系统
            </Tag>
          )}
          {app.kind === 'iapp' && (
            <Tag theme={sandboxed ? 'success' : 'warning'}
              variant="light" size="small">
              {sandboxed ? '沙箱' : '直通'}
            </Tag>
          )}
          {app.kind === 'iapp' && sandboxed && networkDisabled && (
            <Tag theme="warning" variant="light" size="small">
              离线
            </Tag>
          )}
          {app.enhanced && (
            <Tag theme="success" variant="light" size="small">
              增强
            </Tag>
          )}
          {app.version && (
            <Tag theme="default" variant="light" size="small">
              v{app.version}
            </Tag>
          )}
          {update?.available && (
            <Tag theme="warning" variant="light" size="small">
              可更新 v{update.latest_version}
            </Tag>
          )}
        </div>
        <Typography.Text theme="secondary" className="settings__app-comment">
          {app.comment || '没有描述'}
        </Typography.Text>
        {app.kind === 'iapp' && (
          <Typography.Text
            theme={sandboxed ? 'secondary' : 'warning'}
            className="settings__app-update-info"
          >
            {sandboxed
              ? '沙箱启动：使用私有 HOME 和临时目录，宿主 HOME 不可见。'
              : '直通启动：可访问宿主 HOME 和真实 /tmp；仅对可信应用使用。'}
          </Typography.Text>
        )}
        {app.update_url && (
          <Typography.Text theme="secondary" className="settings__app-update">
            更新源：{app.update_url}
          </Typography.Text>
        )}
        {update && (
          <Typography.Text theme="secondary" className="settings__app-update-info">
            {update.available
              ? `可更新：${update.current_version || '未标记'} → ${update.latest_version}`
              : `已是最新版本：${update.latest_version}`}
            {update.notes ? ` · ${update.notes}` : ''}
          </Typography.Text>
        )}
        {update?.available && update.download_url && (
          <Typography.Text theme="secondary" className="settings__app-update-info">
            下载地址：{update.download_url}
          </Typography.Text>
        )}
        {update?.available && !update.sha256 && (
          <Typography.Text theme="error" className="settings__app-update-info">
            更新清单缺少 sha256，已禁用自动下载。
          </Typography.Text>
        )}
        {update?.available && (
          <Typography.Text
            theme={update.signature_verified ? 'success' : 'error'}
            className="settings__app-update-info"
          >
            {update.signature_verified
              ? `更新签名已验证：${update.signature_key}`
              : '更新清单未签名，禁止下载更新。'}
          </Typography.Text>
        )}
        {update?.available && update.next_key_id && (
          <Typography.Text theme="warning" className="settings__app-update-info">
            将轮换签名公钥：{update.next_key_id}
          </Typography.Text>
        )}
        <Typography.Text theme="secondary" className="settings__app-path">
          {app.path}
        </Typography.Text>
      </div>
      <div className="settings__app-actions">
        {app.kind === 'iapp' && (
          <Button
            size="small"
            variant="text"
            disabled={busy || updateBusy || sandboxBusy || networkBusy}
            onClick={() => onPermissions(app)}
          >
            文件访问
          </Button>
        )}
        {app.kind === 'iapp' && sandboxed &&
          (networkDisabled ? (
            <Button
              size="small"
              variant="text"
              loading={networkBusy}
              disabled={busy || updateBusy || sandboxBusy}
              onClick={() => onSetNetwork(app, true)}
            >
              允许联网
            </Button>
          ) : (
            <Popconfirm
              content="禁止联网后，应用只能访问沙箱内的回环网络。确定？"
              onConfirm={() => onSetNetwork(app, false)}
            >
              <Button
                size="small"
                variant="text"
                loading={networkBusy}
                disabled={busy || updateBusy || sandboxBusy}
              >
                禁止联网
              </Button>
            </Popconfirm>
          ))}
        {app.kind === 'iapp' &&
          (sandboxed ? (
            <Popconfirm
              content="关闭沙箱后，应用可以直接读写宿主 HOME 和真实 /tmp。仅对可信应用使用，确定？"
              onConfirm={() => onSetSandbox(app, false)}
            >
              <Button
                size="small"
                theme="warning"
                loading={sandboxBusy}
                disabled={busy || updateBusy}
              >
                允许直通
              </Button>
            </Popconfirm>
          ) : (
            <Button
              size="small"
              loading={sandboxBusy}
              disabled={busy || updateBusy}
              onClick={() => onSetSandbox(app, true)}
            >
              恢复沙箱
            </Button>
          ))}
        {!app.system && app.update_url && (
          <Button
            size="small"
            loading={updateBusy}
            disabled={busy || sandboxBusy}
            onClick={() => onCheckUpdate(app)}
          >
            检查更新
          </Button>
        )}
        {!app.system &&
          update?.available &&
          update.download_url &&
          update.sha256 &&
          update.signature_verified && (
            <Popconfirm
              content={`签名已验证（${update.signature_key}）。将下载 v${update.latest_version}，校验 SHA-256 后替换当前 .iapp${update.next_key_id ? `，并把签名公钥轮换为 ${update.next_key_id}` : ''}。更新后会清除沙箱授权、文件访问和网络设置。确定？`}
              onConfirm={() => onUpdate(app)}
            >
              <Button
                size="small"
                theme="primary"
                loading={updateBusy}
                disabled={busy || sandboxBusy}
              >
                下载并更新
              </Button>
            </Popconfirm>
          )}
        {!app.system && app.source_path && (
          <Button
            size="small"
            disabled={busy || updateBusy || sandboxBusy}
            onClick={() => onReimport(app)}
          >
            重新导入
          </Button>
        )}
        {!app.system && (
          <Popconfirm
            content="会删除整个应用包目录，确定卸载？"
            onConfirm={() => onRemove(app)}
          >
            <Button
              size="small"
              theme="danger"
              disabled={busy || updateBusy || sandboxBusy}
            >
              卸载
            </Button>
          </Popconfirm>
        )}
      </div>
    </div>
  )
}

export function App() {
  const [activeSection, setActiveSection] = useState<SectionId>('general')
  const [networkRevision, setNetworkRevision] = useState(0)
  const [networkLoading, setNetworkLoading] = useState(false)
  const [powerRevision, setPowerRevision] = useState(0)
  const [powerLoading, setPowerLoading] = useState(false)
  const [defaultsRevision, setDefaultsRevision] = useState(0)
  const [defaultsLoading, setDefaultsLoading] = useState(false)
  const [audioRevision, setAudioRevision] = useState(0)
  const [audioLoading, setAudioLoading] = useState(false)
  const [displayRevision, setDisplayRevision] = useState(0)
  const [displayLoading, setDisplayLoading] = useState(false)
  const [search, setSearch] = useState('')
  const [generalPage, setGeneralPage] = useState<'overview' | 'storage'>('overview')
  const [storageRevision, setStorageRevision] = useState(0)
  const [storageLoading, setStorageLoading] = useState(false)
  const isStoragePage = activeSection === 'general' && generalPage === 'storage'
  const openStorage = () => {
    setStorageLoading(true)
    setStorageRevision((value) => value + 1)
    setGeneralPage('storage')
  }
  const [themeMode, setThemeMode] = useState<ThemeMode>(() => {
    const saved = localStorage.getItem('yimi.settings.theme')
    return saved === 'light' || saved === 'dark' ? saved : 'system'
  })
  const currentSection = sections.find((section) => section.id === activeSection)!
  const visibleSections = sections.filter((section) =>
    `${section.label} ${section.description}`.includes(search.trim()),
  )

  useEffect(() => {
    const preference = window.matchMedia('(prefers-color-scheme: dark)')
    const apply = () => {
      const dark = themeMode === 'dark' || (themeMode === 'system' && preference.matches)
      document.documentElement.setAttribute('theme-mode', dark ? 'dark' : 'light')
    }
    apply()
    localStorage.setItem('yimi.settings.theme', themeMode)
    preference.addEventListener('change', apply)
    return () => preference.removeEventListener('change', apply)
  }, [themeMode])

  const [info, setInfo] = useState<SystemInfo | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [imeBusy, setImeBusy] = useState(false)
  const [confirmLogout, setConfirmLogout] = useState(false)
  const [logoutBusy, setLogoutBusy] = useState(false)

  const [apps, setApps] = useState<InstalledApp[]>([])
  const [appsLoading, setAppsLoading] = useState(true)
  const [appPath, setAppPath] = useState('')
  const [appSystem, setAppSystem] = useState(false)
  const [appReplace, setAppReplace] = useState(false)
  const [appBusy, setAppBusy] = useState(false)
  const [pickBusy, setPickBusy] = useState(false)
  const [appMessage, setAppMessage] = useState<string | null>(null)
  const [updates, setUpdates] = useState<Record<string, UpdateInfo>>({})
  const [updateBusy, setUpdateBusy] = useState<string | null>(null)
  const [sandboxOptouts, setSandboxOptouts] = useState<Set<string>>(new Set())
  const [sandboxBusy, setSandboxBusy] = useState<string | null>(null)
  const [networkDisabled, setNetworkDisabled] = useState<Set<string>>(new Set())
  const [networkBusy, setNetworkBusy] = useState<string | null>(null)
  const [permissionsApp, setPermissionsApp] = useState<InstalledApp | null>(null)
  const [permissions, setPermissions] = useState<SandboxPermission[]>([])
  const [permissionPresets, setPermissionPresets] = useState<string[]>([])
  const [permissionsLoading, setPermissionsLoading] = useState(false)
  const [permissionBusy, setPermissionBusy] = useState(false)
  const [updateStatus, setUpdateStatus] = useState<UpdateStatus | null>(null)
  const [checkAllBusy, setCheckAllBusy] = useState(false)

  const [keys, setKeys] = useState<TrustedKey[]>([])
  const [keysLoading, setKeysLoading] = useState(true)
  const [keyPath, setKeyPath] = useState('')
  const [keyId, setKeyId] = useState('')
  const [keySystem, setKeySystem] = useState(false)
  const [keyBusy, setKeyBusy] = useState(false)
  const [keyPickBusy, setKeyPickBusy] = useState(false)
  const [keyMessage, setKeyMessage] = useState<string | null>(null)

  const refresh = useCallback(async () => {
    setLoading(true)
    setError(null)
    try {
      const next = await invoke<SystemInfo>('system_info')
      setInfo(next)
    } catch (err) {
      setError(String(err))
    } finally {
      setLoading(false)
    }
  }, [setError])

  const refreshApps = useCallback(async () => {
    setAppsLoading(true)
    setUpdates({})
    try {
      const [next, optedOut, offline] = await Promise.all([
        invoke<InstalledApp[]>('installed_apps'),
        invoke<string[]>('sandbox_optouts'),
        invoke<string[]>('network_disabled_apps'),
      ])
      setApps(next)
      setSandboxOptouts(new Set(optedOut))
      setNetworkDisabled(new Set(offline))
      try {
        const cached = await invoke<UpdateStatus | null>('update_status')
        setUpdateStatus(cached)
        setUpdates(updatesFromStatus(cached, next))
      } catch {
        setUpdateStatus(null)
      }
    } catch (err) {
      setError(String(err))
    } finally {
      setAppsLoading(false)
    }
  }, [setError])

  const refreshKeys = useCallback(async () => {
    setKeysLoading(true)
    try {
      setKeys(await invoke<TrustedKey[]>('trusted_keys'))
    } catch (err) {
      setError(String(err))
    } finally {
      setKeysLoading(false)
    }
  }, [setError])

  useEffect(() => {
    let disposed = false
    invoke<SystemInfo>('system_info')
      .then((next) => {
        if (!disposed) setInfo(next)
      })
      .catch((err) => {
        if (!disposed) setError(String(err))
      })
      .finally(() => {
        if (!disposed) setLoading(false)
      })
    invoke<InstalledApp[]>('installed_apps')
      .then(async (next) => {
        if (disposed) return
        setApps(next)
        try {
          const cached = await invoke<UpdateStatus | null>('update_status')
          if (disposed) return
          setUpdateStatus(cached)
          setUpdates(updatesFromStatus(cached, next))
        } catch {
          if (!disposed) setUpdateStatus(null)
        }
      })
      .catch((err) => {
        if (!disposed) setError(String(err))
      })
      .finally(() => {
        if (!disposed) setAppsLoading(false)
      })
    invoke<string[]>('sandbox_optouts')
      .then((next) => {
        if (!disposed) setSandboxOptouts(new Set(next))
      })
      .catch((err) => {
        if (!disposed) setError(String(err))
      })
    invoke<string[]>('network_disabled_apps')
      .then((next) => {
        if (!disposed) setNetworkDisabled(new Set(next))
      })
      .catch((err) => {
        if (!disposed) setError(String(err))
      })
    invoke<TrustedKey[]>('trusted_keys')
      .then((next) => {
        if (!disposed) setKeys(next)
      })
      .catch((err) => {
        if (!disposed) setError(String(err))
      })
      .finally(() => {
        if (!disposed) setKeysLoading(false)
      })
    return () => {
      disposed = true
    }
  }, [])

  const refreshAll = async () => {
    await Promise.all([refresh(), refreshApps(), refreshKeys()])
  }

  const setInputMethod = async (method: string) => {
    setImeBusy(true)
    setError(null)
    try {
      const current = await invoke<string>('set_input_method', { method })
      setInfo((prev) => (prev ? { ...prev, input_method: current } : prev))
    } catch (err) {
      setError(String(err))
    } finally {
      setImeBusy(false)
    }
  }

  const doLogout = async () => {
    setLogoutBusy(true)
    setError(null)
    try {
      await invoke('logout')
    } catch (err) {
      setError(String(err))
      setLogoutBusy(false)
    }
  }

  const chooseAppImage = async () => {
    setPickBusy(true)
    setError(null)
    try {
      const path = await invoke<string | null>('pick_appimage')
      if (path) {
        setAppPath(path)
        setAppMessage(null)
      }
    } catch (err) {
      setError(String(err))
    } finally {
      setPickBusy(false)
    }
  }

  const installSelected = async () => {
    if (!appPath) return
    setAppBusy(true)
    setError(null)
    setAppMessage(null)
    try {
      const result = await invoke<string>('install_app', {
        source: appPath,
        system: appSystem,
        replace: appReplace,
      })
      setAppMessage(result)
      setAppPath('')
      setAppReplace(false)
      await refreshApps()
    } catch (err) {
      setError(String(err))
    } finally {
      setAppBusy(false)
    }
  }

  const checkForUpdate = async (app: InstalledApp) => {
    setUpdateBusy(app.id)
    setError(null)
    try {
      const next = await invoke<UpdateInfo>('check_app_update', { id: app.id })
      setUpdates((prev) => ({ ...prev, [app.id]: next }))
      setAppMessage(
        next.available
          ? `${app.name} 可更新到 v${next.latest_version}`
          : `${app.name} 已是最新版本`,
      )
    } catch (err) {
      setError(String(err))
    } finally {
      setUpdateBusy(null)
    }
  }

  const checkAllUpdates = async () => {
    setCheckAllBusy(true)
    setError(null)
    setAppMessage(null)
    try {
      const status = await invoke<UpdateStatus>('check_all_app_updates')
      setUpdateStatus(status)
      setUpdates(updatesFromStatus(status, apps))
      const available = status.results.filter(
        (result) => result.update?.available,
      ).length
      const failed = status.results.filter((result) => result.error).length
      setAppMessage(
        `已检查 ${status.results.length} 个应用，${available} 个可更新${
          failed ? `，${failed} 个检查失败` : ''
        }`,
      )
    } catch (err) {
      setError(String(err))
    } finally {
      setCheckAllBusy(false)
    }
  }

  const installUpdate = async (app: InstalledApp) => {
    const update = updates[app.id]
    if (!update?.available || !update.signature_verified) return
    setUpdateBusy(app.id)
    setError(null)
    setAppMessage(null)
    try {
      const result = await invoke<string>('update_app', { id: app.id })
      setAppMessage(result)
      await refreshApps()
    } catch (err) {
      setError(String(err))
    } finally {
      setUpdateBusy(null)
    }
  }

  const reimportApp = (app: InstalledApp) => {
    setAppPath(app.source_path)
    setAppSystem(app.system)
    setAppReplace(true)
    setAppMessage(
      `已选择 ${app.name} 的来源文件；点击“导入”替换同 ID 的应用，并清除沙箱授权、文件访问和网络设置。`,
    )
  }

  const removeApp = async (app: InstalledApp) => {
    setAppBusy(true)
    setError(null)
    setAppMessage(null)
    try {
      await invoke('uninstall_app', { id: app.id })
      setAppMessage(`已卸载 ${app.name}`)
      await refreshApps()
    } catch (err) {
      setError(String(err))
    } finally {
      setAppBusy(false)
    }
  }

  const setAppSandbox = async (app: InstalledApp, sandboxed: boolean) => {
    setSandboxBusy(app.id)
    setError(null)
    setAppMessage(null)
    try {
      const result = await invoke<string>('set_app_sandbox', {
        id: app.id,
        sandboxed,
      })
      setAppMessage(result)
      await refreshApps()
    } catch (err) {
      setError(String(err))
    } finally {
      setSandboxBusy(null)
    }
  }

  const setAppNetwork = async (app: InstalledApp, online: boolean) => {
    setNetworkBusy(app.id)
    setError(null)
    setAppMessage(null)
    try {
      const result = await invoke<string>('set_app_network', {
        id: app.id,
        online,
      })
      setAppMessage(result)
      await refreshApps()
    } catch (err) {
      setError(String(err))
    } finally {
      setNetworkBusy(null)
    }
  }

  const loadPermissions = async (appId: string) => {
    const grants = await invoke<SandboxPermission[]>('app_permissions', {
      id: appId,
    })
    setPermissions(grants)
  }

  const openPermissions = async (app: InstalledApp) => {
    setPermissionsApp(app)
    setPermissions([])
    setPermissionsLoading(true)
    setError(null)
    try {
      const [grants, presets] = await Promise.all([
        invoke<SandboxPermission[]>('app_permissions', { id: app.id }),
        invoke<string[]>('sandbox_permission_presets'),
      ])
      setPermissions(grants)
      setPermissionPresets(presets)
    } catch (err) {
      setError(String(err))
    } finally {
      setPermissionsLoading(false)
    }
  }

  const closePermissions = () => {
    if (permissionBusy) return
    setPermissionsApp(null)
    setPermissions([])
  }

  const addPermission = async (path: string, readonly: boolean) => {
    if (!permissionsApp) return
    setPermissionBusy(true)
    setError(null)
    setAppMessage(null)
    try {
      await invoke('set_app_permission', {
        id: permissionsApp.id,
        path,
        readonly,
      })
      setAppMessage(
        `已允许 ${permissionsApp.name} 访问 ${path}（${readonly ? '只读' : '读写'}）`,
      )
      await loadPermissions(permissionsApp.id)
    } catch (err) {
      setError(String(err))
    } finally {
      setPermissionBusy(false)
    }
  }

  const removePermission = async (path: string) => {
    if (!permissionsApp) return
    setPermissionBusy(true)
    setError(null)
    setAppMessage(null)
    try {
      await invoke('remove_app_permission', {
        id: permissionsApp.id,
        path,
      })
      setAppMessage(`已撤销 ${permissionsApp.name} 对 ${path} 的访问`)
      await loadPermissions(permissionsApp.id)
    } catch (err) {
      setError(String(err))
    } finally {
      setPermissionBusy(false)
    }
  }

  const choosePermissionDirectory = async () => {
    setPermissionBusy(true)
    setError(null)
    try {
      const path = await invoke<string | null>('pick_directory')
      if (path) {
        await addPermission(path, true)
      }
    } catch (err) {
      setError(String(err))
    } finally {
      setPermissionBusy(false)
    }
  }

  const choosePublicKey = async () => {
    setKeyPickBusy(true)
    setError(null)
    try {
      const path = await invoke<string | null>('pick_public_key')
      if (path) {
        setKeyPath(path)
        setKeyMessage(null)
      }
    } catch (err) {
      setError(String(err))
    } finally {
      setKeyPickBusy(false)
    }
  }

  const trustSelectedKey = async () => {
    const id = keyId.trim()
    if (!keyPath || !id) return
    setKeyBusy(true)
    setError(null)
    setKeyMessage(null)
    try {
      const result = await invoke<string>('trust_key', {
        source: keyPath,
        keyId: id,
        system: keySystem,
      })
      setKeyMessage(result)
      setKeyPath('')
      setKeyId('')
      await refreshKeys()
    } catch (err) {
      setError(String(err))
    } finally {
      setKeyBusy(false)
    }
  }

  const removeTrustedKey = async (key: TrustedKey) => {
    setKeyBusy(true)
    setError(null)
    setKeyMessage(null)
    try {
      const result = await invoke<string>('untrust_key', {
        keyId: key.key_id,
        system: key.system,
      })
      setKeyMessage(result)
      await refreshKeys()
    } catch (err) {
      setError(String(err))
    } finally {
      setKeyBusy(false)
    }
  }

  const setKeyRevoked = async (key: TrustedKey, revoked: boolean) => {
    setKeyBusy(true)
    setError(null)
    setKeyMessage(null)
    try {
      const command = revoked ? 'revoke_key' : 'unrevoke_key'
      const result = await invoke<string>(command, {
        keyId: key.key_id,
        system: key.system,
      })
      setKeyMessage(result)
      await refreshKeys()
    } catch (err) {
      setError(String(err))
    } finally {
      setKeyBusy(false)
    }
  }

  const hasUpdatableApps = apps.some(
    (app) => !app.system && app.update_url.trim() !== '',
  )
  const cachedAvailable =
    updateStatus?.results.filter((result) => result.update?.available).length ??
    0
  const cachedErrors =
    updateStatus?.results.filter((result) => result.error).length ?? 0

  return (
    <div className="settings">
      <aside className="settings__sidebar" aria-label="设置分类">
        <div className="settings__brand">
          <span className="settings__brand-icon"><SettingIcon /></span>
          <div>
            <h1>设置</h1>
            <span>Yimi OS</span>
          </div>
        </div>
        <Input
          className="settings__search"
          aria-label="搜索设置分类"
          prefixIcon={<SearchIcon />}
          placeholder="搜索设置"
          value={search}
          onChange={setSearch}
          clearable
        />
        <nav className="settings__navigation" aria-label="设置导航">
          <Menu
            className="settings__menu"
            width="100%"
            value={activeSection}
            onChange={(value) => {
              setActiveSection(value as SectionId)
              if (value === 'general') setGeneralPage('overview')
            }}
          >
            {['网络与连接', '系统与外观', '硬件', '应用与会话'].map((group) => {
              const entries = visibleSections.filter((section) => section.group === group)
              return entries.length > 0 ? (
                <Menu.MenuGroup key={group} title={group}>
                  {entries.map(({ id, label, icon: Icon }) => (
                    <Menu.MenuItem key={id} value={id} icon={<Icon />}>
                      {label}
                    </Menu.MenuItem>
                  ))}
                </Menu.MenuGroup>
              ) : null
            })}
          </Menu>
          {visibleSections.length === 0 && (
            <div className="settings__search-empty">没有匹配的设置分类</div>
          )}
        </nav>
        <div className="settings__device">
          <span className="settings__device-icon"><DesktopIcon /></span>
          <div>
            <strong>{info?.hostname || '这台电脑'}</strong>
            <span>Yimi 桌面</span>
          </div>
        </div>
      </aside>

      <main className="settings__main">
        <header className="settings__header">
          <div>
            {isStoragePage && (
              <button className="settings__back" type="button" onClick={() => setGeneralPage('overview')}>
                <ChevronLeftIcon /> 通用
              </button>
            )}
            <h2 className="settings__title">{isStoragePage ? '存储空间' : currentSection.label}</h2>
            <p className="settings__description">{isStoragePage ? '查看磁盘容量与当前可用空间' : currentSection.description}</p>
          </div>
          <Button
            className="settings__refresh"
            variant="outline"
            icon={<RefreshIcon />}
            loading={activeSection === 'network' ? networkLoading : activeSection === 'power' ? powerLoading : activeSection === 'defaults' ? defaultsLoading : activeSection === 'audio' ? audioLoading : activeSection === 'display' ? displayLoading : isStoragePage ? storageLoading : loading || appsLoading || keysLoading}
            onClick={() => {
              if (activeSection === 'network') {
                setNetworkLoading(true)
                setNetworkRevision((value) => value + 1)
              } else if (activeSection === 'power') {
                setPowerLoading(true)
                setPowerRevision((value) => value + 1)
              } else if (activeSection === 'defaults') {
                setDefaultsLoading(true)
                setDefaultsRevision((value) => value + 1)
              } else if (activeSection === 'audio') {
                setAudioLoading(true)
                setAudioRevision((value) => value + 1)
              } else if (activeSection === 'display') {
                setDisplayLoading(true)
                setDisplayRevision((value) => value + 1)
              } else if (isStoragePage) {
                setStorageLoading(true)
                setStorageRevision((value) => value + 1)
              } else {
                void refreshAll()
              }
            }}
          >
            刷新
          </Button>
        </header>
        <div className="settings__content" key={activeSection}>
      {error && (
        <Alert
          className="settings__banner"
          theme="error"
          message={error}
          closeBtn
          onClose={() => setError(null)}
        />
      )}


        {activeSection === 'network' && (
          <section className="settings__section" aria-label="网络">
            <NetworkSettings key={networkRevision} onLoadingChange={setNetworkLoading} />
          </section>
        )}

        {activeSection === 'power' && (
          <section className="settings__section" aria-label="电源">
            <PowerSettings key={powerRevision} onLoadingChange={setPowerLoading} />
          </section>
        )}

        {activeSection === 'defaults' && (
          <section className="settings__section" aria-label="默认应用">
            <DefaultAppsSettings key={defaultsRevision} onLoadingChange={setDefaultsLoading} />
          </section>
        )}

        {activeSection === 'audio' && (
          <section className="settings__section" aria-label="声音">
            <AudioSettings key={audioRevision} onLoadingChange={setAudioLoading} />
          </section>
        )}

        {activeSection === 'display' && (
          <section className="settings__section" aria-label="显示">
            <DisplaySettings key={displayRevision} onLoadingChange={setDisplayLoading} />
          </section>
        )}

        {activeSection === 'general' && (
          <section className="settings__section" aria-label={isStoragePage ? '存储空间' : '通用'}>
            {generalPage === 'overview' ? (
              <Card className="settings__card settings__general-card">
                <button className="settings__general-link" type="button" onClick={openStorage}>
                  <span className="settings__general-icon"><HardDriveIcon /></span>
                  <span className="settings__general-copy">
                    <strong>存储空间</strong>
                    <span>查看系统磁盘的已用空间与剩余容量</span>
                  </span>
                  <ChevronRightIcon />
                </button>
              </Card>
            ) : (
              <StorageSettings key={storageRevision} onLoadingChange={setStorageLoading} />
            )}
          </section>
        )}

        {activeSection === 'about' && (
          <section className="settings__section" aria-label={currentSection.label}>
          <div className="settings__about-hero">
            <div className="settings__os-mark" aria-hidden="true">Y</div>
            <div>
              <h3>Yimi OS</h3>
              <p>让桌面回归简单与专注</p>
              <Tag variant="light" theme="primary">桌面系统</Tag>
            </div>
          </div>
          <Card className="settings__card" title="设备信息">
            {info ? (
              <div className="settings__rows">
                <InfoRow label="设备名称" value={info.hostname} />
                <InfoRow label="操作系统" value={info.os} />
                <InfoRow label="内核版本" value={info.kernel} />
                <InfoRow label="显示器" value={info.screen} />
              </div>
            ) : (
              <Typography.Text theme="secondary">
                {loading ? '正在读取设备信息…' : '暂时无法读取设备信息'}
              </Typography.Text>
            )}
          </Card>
          <Card className="settings__card" title="运行环境">
            <div className="settings__rows">
              <InfoRow label="桌面会话" value={info?.session ?? '—'} />
              <InfoRow label="合成器" value={info?.compositor ?? '—'} />
              <InfoRow label="键盘布局" value={info?.keyboard_layout ?? '—'} />
              <InfoRow label="当前输入法" value={info?.input_method ?? '—'} />
            </div>
          </Card>
          </section>
        )}

        {activeSection === 'ime' && (
          <section className="settings__section" aria-label={currentSection.label}>
          <Card className="settings__card" title="fcitx5">
            <Space direction="vertical" className="settings__stack">
              <div className="settings__ime-state">
                <Typography.Text theme="secondary">当前输入法</Typography.Text>
                <Tag
                  theme={info?.input_method === 'pinyin' ? 'primary' : 'default'}
                  size="large"
                >
                  {info?.input_method ?? '未知'}
                </Tag>
              </div>
              <Typography.Text theme="secondary">
                在 Yimi 会话里按 Ctrl+Space 也可以切换中英文。
              </Typography.Text>
              <Space>
                <Button
                  theme="primary"
                  loading={imeBusy}
                  onClick={() => void setInputMethod('pinyin')}
                >
                  切换到拼音
                </Button>
                <Button
                  loading={imeBusy}
                  onClick={() => void setInputMethod('keyboard')}
                >
                  切换到英文
                </Button>
                <Button
                  loading={imeBusy}
                  onClick={() => void setInputMethod('toggle')}
                >
                  切换
                </Button>
              </Space>
            </Space>
          </Card>
          </section>
        )}

        {activeSection === 'apps' && (
          <section className="settings__section" aria-label={currentSection.label}>
          <div className="settings__apps">
            <Card className="settings__card" title="导入 AppImage">
              <Space direction="vertical" className="settings__stack">
                <Typography.Text theme="secondary">
                  AppImage 会先解包，再安装为 ~/Applications/*.iapp；不依赖 FUSE。
                  系统级安装需要管理员权限。
                </Typography.Text>
                <div className="settings__import-row">
                  <Input
                    value={appPath}
                    readonly
                    placeholder="尚未选择 AppImage"
                  />
                  <Button loading={pickBusy} onClick={() => void chooseAppImage()}>
                    选择文件
                  </Button>
                </div>
                <div className="settings__switch-row">
                  <Switch
                    value={appSystem}
                    disabled={appBusy}
                    onChange={(value) => setAppSystem(Boolean(value))}
                  />
                  <Typography.Text>
                    安装到 /Applications（系统级）
                  </Typography.Text>
                </div>
                <div className="settings__switch-row">
                  <Switch
                    value={appReplace}
                    disabled={appBusy}
                    onChange={(value) => setAppReplace(Boolean(value))}
                  />
                  <Typography.Text>替换同 ID 的已有 .iapp</Typography.Text>
                </div>
                <Space>
                  <Button
                    theme="primary"
                    loading={appBusy}
                    disabled={!appPath}
                    onClick={() => void installSelected()}
                  >
                    导入
                  </Button>
                  {appPath && (
                    <Button
                      disabled={appBusy}
                      onClick={() => {
                        setAppPath('')
                        setAppReplace(false)
                      }}
                    >
                      清除
                    </Button>
                  )}
                </Space>
                {appMessage && (
                  <Alert
                    className="settings__banner"
                    theme="success"
                    message={appMessage}
                    closeBtn
                    onClose={() => setAppMessage(null)}
                  />
                )}
              </Space>
            </Card>

            <Card
              className="settings__card"
              title={`已安装应用 (${apps.length})`}
              actions={
                <Space>
                  <Button
                    size="small"
                    loading={checkAllBusy}
                    disabled={appsLoading || !hasUpdatableApps}
                    onClick={() => void checkAllUpdates()}
                  >
                    全部检查
                  </Button>
                  <Button
                    size="small"
                    loading={appsLoading}
                    onClick={() => void refreshApps()}
                  >
                    刷新
                  </Button>
                </Space>
              }
            >
              {updateStatus && (
                <Typography.Text
                  theme="secondary"
                  className="settings__update-status"
                >
                  最近检查：{formatCheckedAt(updateStatus.checked_at)}；
                  {cachedAvailable} 个可更新
                  {cachedErrors ? `，${cachedErrors} 个检查失败` : ''}
                </Typography.Text>
              )}
              {appsLoading && apps.length === 0 ? (
                <Typography.Text theme="secondary">
                  正在扫描 Applications…
                </Typography.Text>
              ) : apps.length === 0 ? (
                <Typography.Text theme="secondary">
                  还没有安装应用。选择 AppImage 导入后会出现在这里。
                </Typography.Text>
              ) : (
                <div className="settings__apps-list">
                  {apps.map((app) => (
                    <InstalledAppRow
                      key={app.id}
                      app={app}
                      busy={appBusy}
                      sandboxed={!sandboxOptouts.has(app.id)}
                      sandboxBusy={sandboxBusy === app.id}
                      networkDisabled={networkDisabled.has(app.id)}
                      networkBusy={networkBusy === app.id}
                      update={updates[app.id]}
                      updateBusy={updateBusy === app.id}
                      onCheckUpdate={(entry) => void checkForUpdate(entry)}
                      onUpdate={(entry) => void installUpdate(entry)}
                      onReimport={reimportApp}
                      onRemove={(entry) => void removeApp(entry)}
                      onSetSandbox={(entry, next) =>
                        void setAppSandbox(entry, next)
                      }
                      onPermissions={(entry) => void openPermissions(entry)}
                      onSetNetwork={(entry, next) =>
                        void setAppNetwork(entry, next)
                      }
                    />
                  ))}
                </div>
              )}
            </Card>
          </div>

          <Dialog
            header={
              permissionsApp
                ? `文件访问 — ${permissionsApp.name}`
                : '文件访问'
            }
            visible={permissionsApp !== null}
            onClose={closePermissions}
            footer={null}
            width={640}
          >
            <Typography.Text theme="secondary">
              默认只能访问沙箱私有 HOME。这里授权的宿主目录会直接 bind 到沙箱中的同一路径；只授予确实需要的目录。
            </Typography.Text>
            {permissionsLoading ? (
              <Typography.Text theme="secondary">正在读取权限…</Typography.Text>
            ) : (
              <>
                <div className="settings__grants">
                  {permissions.length === 0 ? (
                    <Typography.Text theme="secondary">
                      还没有文件访问授权。
                    </Typography.Text>
                  ) : (
                    permissions.map((grant) => (
                      <div className="settings__grant" key={grant.path}>
                        <Typography.Text
                          className="settings__grant-path"
                         
                        >
                          {grant.path}
                        </Typography.Text>
                        <Space className="settings__grant-actions">
                          <Select
                            size="small"
                            value={grant.read_only ? 'ro' : 'rw'}
                            disabled={permissionBusy}
                            style={{ width: 92 }}
                            options={[
                              { value: 'ro', label: '只读' },
                              { value: 'rw', label: '读写' },
                            ]}
                            onChange={(value) =>
                              void addPermission(
                                grant.path,
                                String(value) === 'ro',
                              )
                            }
                          />
                          <Button
                            size="small"
                            theme="danger"
                            variant="text"
                            disabled={permissionBusy}
                            onClick={() => void removePermission(grant.path)}
                          >
                            移除
                          </Button>
                        </Space>
                      </div>
                    ))
                  )}
                </div>
                <div className="settings__grant-presets">
                  {permissionPresets.map((path) => {
                    const name = path.split('/').filter(Boolean).pop() ?? path
                    return (
                      <Button
                        key={path}
                        size="small"
                        variant="text"
                        disabled={permissionBusy}
                        onClick={() => void addPermission(path, true)}
                      >
                        + {name}
                      </Button>
                    )
                  })}
                  <Button
                    size="small"
                    disabled={permissionBusy}
                    onClick={() => void choosePermissionDirectory()}
                  >
                    选择目录…
                  </Button>
                </div>
              </>
            )}
          </Dialog>
          </section>
        )}


        {activeSection === 'security' && (
          <section className="settings__section" aria-label={currentSection.label}>
          <div className="settings__apps">
            <Card
              className="settings__card"
              title="更新签名密钥"
              actions={
                <Button
                  size="small"
                  loading={keysLoading}
                  onClick={() => void refreshKeys()}
                >
                  刷新
                </Button>
              }
            >
              <Space direction="vertical" className="settings__stack">
                <Typography.Text theme="secondary">
                  更新清单只有用这里信任的 Ed25519 公钥签名后才能下载安装。
                  公钥导入后立即生效，删除即吊销；系统级公钥需要管理员权限。
                </Typography.Text>
                <div className="settings__import-row">
                  <Input
                    value={keyPath}
                    readonly
                    placeholder="尚未选择 Ed25519 公钥（PEM）"
                  />
                  <Button
                    loading={keyPickBusy}
                    disabled={keyBusy}
                    onClick={() => void choosePublicKey()}
                  >
                    选择公钥
                  </Button>
                </div>
                <div className="settings__import-row">
                  <Input
                    value={keyId}
                    placeholder="key_id，例如 yimi-release"
                    disabled={keyBusy}
                    onChange={setKeyId}
                  />
                </div>
                <div className="settings__switch-row">
                  <Switch
                    value={keySystem}
                    disabled={keyBusy}
                    onChange={(value) => setKeySystem(Boolean(value))}
                  />
                  <Typography.Text>
                    安装到 /etc/yimi/trusted-keys（系统级）
                  </Typography.Text>
                </div>
                <Space>
                  <Button
                    theme="primary"
                    loading={keyBusy}
                    disabled={!keyPath || !keyId.trim()}
                    onClick={() => void trustSelectedKey()}
                  >
                    信任公钥
                  </Button>
                  {(keyPath || keyId) && (
                    <Button
                      disabled={keyBusy}
                      onClick={() => {
                        setKeyPath('')
                        setKeyId('')
                      }}
                    >
                      清除
                    </Button>
                  )}
                </Space>
                {keyMessage && (
                  <Alert
                    className="settings__banner"
                    theme="success"
                    message={keyMessage}
                    closeBtn
                    onClose={() => setKeyMessage(null)}
                  />
                )}
                <div className="settings__keys">
                  {keysLoading && keys.length === 0 ? (
                    <Typography.Text theme="secondary">
                      正在读取信任公钥…
                    </Typography.Text>
                  ) : keys.length === 0 ? (
                    <Typography.Text theme="secondary">
                      还没有信任任何更新公钥。未签名的更新会被拒绝。
                    </Typography.Text>
                  ) : (
                    keys.map((key) => (
                      <div
                        className="settings__key"
                        key={`${key.system}-${key.key_id}`}
                      >
                        <div className="settings__key-main">
                          <div className="settings__key-title">
                            <Typography.Text strong>
                              {key.key_id}
                            </Typography.Text>
                            <Tag
                              theme={key.system ? 'default' : 'primary'}
                              size="small"
                            >
                              {key.system ? '系统' : '用户'}
                            </Tag>
                            {key.revoked && (
                              <Tag theme="danger" variant="light" size="small">
                                已吊销
                              </Tag>
                            )}
                          </div>
                          <Typography.Text
                            theme="secondary"
                            className="settings__key-path"
                          >
                            {key.path}
                          </Typography.Text>
                        </div>
                        <Space>
                          {key.revoked ? (
                            <Button
                              size="small"
                              theme="primary"
                              loading={keyBusy}
                              onClick={() => void setKeyRevoked(key, false)}
                            >
                              解除吊销
                            </Button>
                          ) : (
                            <Popconfirm
                              content={
                                key.system
                                  ? `吊销系统级公钥 ${key.key_id} 需要管理员权限。确定吊销？`
                                  : `吊销公钥 ${key.key_id} 后，直到解除吊销前，使用它签名的更新都会被拒绝。确定？`
                              }
                              onConfirm={() => void setKeyRevoked(key, true)}
                            >
                              <Button
                                size="small"
                                theme="warning"
                                loading={keyBusy}
                              >
                                吊销
                              </Button>
                            </Popconfirm>
                          )}
                          <Popconfirm
                            content={
                              key.system
                                ? `删除系统级公钥 ${key.key_id} 需要管理员权限。确定删除？`
                                : `删除公钥 ${key.key_id} 后，使用它签名的更新将无法安装。确定？`
                            }
                            onConfirm={() => void removeTrustedKey(key)}
                          >
                            <Button
                              size="small"
                              theme="danger"
                              loading={keyBusy}
                            >
                              删除
                            </Button>
                          </Popconfirm>
                        </Space>
                      </div>
                    ))
                  )}
                </div>
              </Space>
            </Card>
          </div>
          </section>
        )}

        {activeSection === 'session' && (
          <section className="settings__section" aria-label={currentSection.label}>
          <Card className="settings__card" title="当前会话">
            <Space direction="vertical" className="settings__stack">
              <InfoRow label="会话类型" value={info?.session ?? '未知'} />
              <InfoRow label="合成器" value={info?.compositor ?? '未知'} />
              <Typography.Text theme="secondary">
                注销后会回到 SDDM 或启动 Yimi 的 TTY。Plasma 仍然保留在
                SDDM 会话列表中。
              </Typography.Text>
              {confirmLogout ? (
                <Space>
                  <Button onClick={() => setConfirmLogout(false)}>取消</Button>
                  <Button
                    theme="danger"
                    loading={logoutBusy}
                    onClick={() => void doLogout()}
                  >
                    确认注销
                  </Button>
                </Space>
              ) : (
                <Button
                  theme="danger"
                  onClick={() => setConfirmLogout(true)}
                >
                  注销当前会话
                </Button>
              )}
            </Space>
          </Card>
          </section>
        )}

        {activeSection === 'appearance' && (
          <section className="settings__section" aria-label={currentSection.label}>
          <Card className="settings__card" title="主题模式">
            <p className="settings__card-description">选择适合你的显示风格，仅应用于设置窗口。</p>
            <div className="settings__theme-previews" aria-hidden="true">
              <div className={`settings__theme-preview settings__theme-preview--light ${themeMode === 'light' ? 'is-selected' : ''}`}>
                <div className="settings__mini-sidebar"><i /><i /><i /></div>
                <div className="settings__mini-content"><i /><i /><i /></div>
              </div>
              <div className={`settings__theme-preview settings__theme-preview--dark ${themeMode === 'dark' ? 'is-selected' : ''}`}>
                <div className="settings__mini-sidebar"><i /><i /><i /></div>
                <div className="settings__mini-content"><i /><i /><i /></div>
              </div>
              <div className={`settings__theme-preview settings__theme-preview--system ${themeMode === 'system' ? 'is-selected' : ''}`}>
                <div className="settings__mini-sidebar"><i /><i /><i /></div>
                <div className="settings__mini-content"><i /><i /><i /></div>
              </div>
            </div>
            <Radio.Group
              className="settings__theme-options"
              value={themeMode}
              onChange={(value) => setThemeMode(value as ThemeMode)}
              options={[
                { value: 'light', label: '浅色' },
                { value: 'dark', label: '深色' },
                { value: 'system', label: '自动' },
              ]}
            />
          </Card>
          <Card className="settings__card" title="桌面个性化">
            <div className="settings__preference-row">
              <div>
                <Typography.Text strong>壁纸与强调色</Typography.Text>
                <p className="settings__card-description">桌面个性化选项将在后续版本提供。</p>
              </div>
              <Tag variant="light">暂未开放</Tag>
            </div>
          </Card>
          </section>
        )}
        </div>
      </main>
    </div>
  )
}
