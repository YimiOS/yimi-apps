import { invoke } from '@tauri-apps/api/core'
import {
  Avatar,
  Banner,
  Empty,
  Input,
  Tag,
  Typography,
} from '@douyinfe/semi-ui'
import {
  IconApps,
  IconCommand,
  IconExit,
  IconFile,
  IconFolder,
  IconGlobe,
  IconLayers,
  IconSearch,
  IconSetting,
  IconTerminal,
} from '@douyinfe/semi-icons'
import { useEffect, useMemo, useRef, useState } from 'react'
import type { KeyboardEvent, ReactNode } from 'react'
import './styles.css'

interface AppEntry {
  id: string
  kind: string
  name: string
  comment: string
  icon: string
  icon_data: string | null
  terminal: boolean
  enhanced: boolean
}

interface AppUsage {
  id: string
  count: number
  last_used: number
}

interface FileEntry {
  path: string
  name: string
  is_dir: boolean
  parent: string
}

interface FileState {
  query: string
  items: FileEntry[]
}

interface WindowEntry {
  id: number
  title: string
  app_id: string
  is_focused: boolean
}

interface CommandEntry {
  id: string
  label: string
  description: string
  keywords: string
  icon: 'settings' | 'launchpad' | 'terminal' | 'files' | 'browser' | 'logout' | 'reboot' | 'poweroff'
}

interface CalcState {
  expression: string
  result: string | null
  error: string | null
}

type ResultItem =
  | { kind: 'app'; app: AppEntry }
  | { kind: 'window'; window: WindowEntry }
  | { kind: 'command'; command: CommandEntry }
  | { kind: 'calc'; expression: string; result: string | null; error: string | null }
  | { kind: 'web'; query: string }
  | { kind: 'file'; file: FileEntry }

interface Section {
  title: string
  items: ResultItem[]
}

const COMMANDS: CommandEntry[] = [
  {
    id: 'settings',
    label: '打开设置',
    description: 'Yimi 设置：输入法、会话、外观',
    keywords: 'settings 设置 首选项',
    icon: 'settings',
  },
  {
    id: 'launchpad',
    label: '打开启动台',
    description: '全屏应用网格',
    keywords: 'launchpad 启动台 应用',
    icon: 'launchpad',
  },
  {
    id: 'terminal',
    label: '打开终端',
    description: '启动终端',
    keywords: 'terminal 终端 shell',
    icon: 'terminal',
  },
  {
    id: 'files',
    label: '打开文件',
    description: '启动 Nautilus',
    keywords: 'files 文件 文件管理器',
    icon: 'files',
  },
  {
    id: 'browser',
    label: '打开浏览器',
    description: '启动 Firefox',
    keywords: 'browser 浏览器 firefox 网页',
    icon: 'browser',
  },
  {
    id: 'logout',
    label: '注销',
    description: '退出当前 Yimi 会话',
    keywords: 'logout 注销 退出 会话',
    icon: 'logout',
  },
  {
    id: 'reboot',
    label: '重启',
    description: '重启这台机器',
    keywords: 'reboot 重启 重新启动',
    icon: 'reboot',
  },
  {
    id: 'poweroff',
    label: '关机',
    description: '关闭这台机器',
    keywords: 'poweroff shutdown 关机 关闭',
    icon: 'poweroff',
  },
]

function initial(name: string): string {
  return name.trim().charAt(0).toUpperCase() || '?'
}

function commandIcon(icon: CommandEntry['icon']): ReactNode {
  switch (icon) {
    case 'settings':
      return <IconSetting />
    case 'launchpad':
      return <IconApps />
    case 'terminal':
      return <IconTerminal />
    case 'files':
      return <IconLayers />
    case 'browser':
      return <IconGlobe />
    case 'logout':
      return <IconExit />
    case 'reboot':
      return <IconCommand />
    case 'poweroff':
      return <IconExit />
  }
}

function ResultRow({
  item,
  index,
  active,
  onHover,
  onActivate,
}: {
  item: ResultItem
  index: number
  active: boolean
  onHover: () => void
  onActivate: () => void
}) {
  let icon: ReactNode
  let title: ReactNode
  let description: ReactNode
  let tag: ReactNode = null

  if (item.kind === 'app') {
    icon = item.app.icon_data ? (
      <img
        className="launcher__icon-img"
        src={item.app.icon_data}
        alt=""
        draggable={false}
      />
    ) : (
      <Avatar className="launcher__icon" shape="square" size="small">
        {initial(item.app.name)}
      </Avatar>
    )
    title = item.app.name
    description = item.app.comment
    if (item.app.kind === 'mapp') {
      tag = (
        <Tag className="launcher__tag" size="small" color="green">
          Yimi 应用
        </Tag>
      )
    } else if (item.app.kind === 'iapp') {
      tag = (
        <Tag className="launcher__tag" size="small" color="blue">
          AppImage
        </Tag>
      )
    } else if (item.app.terminal) {
      tag = (
        <Tag className="launcher__tag" size="small" color="grey">
          终端
        </Tag>
      )
    }
  } else if (item.kind === 'window') {
    icon = (
      <span className="launcher__glyph">
        <IconLayers />
      </span>
    )
    title = item.window.title || '无标题窗口'
    description = item.window.app_id
    tag = (
      <Tag className="launcher__tag" size="small" color="grey">
        {item.window.is_focused ? '当前窗口' : '窗口'}
      </Tag>
    )
  } else if (item.kind === 'command') {
    icon = (
      <span className="launcher__glyph">
        {commandIcon(item.command.icon)}
      </span>
    )
    title = item.command.label
    description = item.command.description
    tag = (
      <Tag className="launcher__tag" size="small" color="grey">
        命令
      </Tag>
    )
  } else if (item.kind === 'calc') {
    icon = (
      <span className="launcher__glyph launcher__glyph--calc">=</span>
    )
    title = `= ${item.expression}`
    description = item.error
      ? item.error
      : item.result
        ? `结果：${item.result}`
        : '计算中…'
    tag = (
      <Tag className="launcher__tag" size="small" color="grey">
        计算器
      </Tag>
    )
  } else if (item.kind === 'file') {
    icon = (
      <span className="launcher__glyph">
        {item.file.is_dir ? <IconFolder /> : <IconFile />}
      </span>
    )
    title = item.file.name
    description = item.file.parent
    tag = (
      <Tag className="launcher__tag" size="small" color="grey">
        {item.file.is_dir ? '文件夹' : '文件'}
      </Tag>
    )
  } else {
    icon = (
      <span className="launcher__glyph">
        <IconGlobe />
      </span>
    )
    title = `搜索网页：${item.query}`
    description = '在 Firefox 中打开 DuckDuckGo'
    tag = (
      <Tag className="launcher__tag" size="small" color="grey">
        网页
      </Tag>
    )
  }

  return (
    <button
      type="button"
      role="option"
      aria-selected={active}
      data-index={index}
      className={[
        'launcher__item',
        active ? 'launcher__item--active' : '',
      ]
        .filter(Boolean)
        .join(' ')}
      onMouseEnter={onHover}
      onClick={onActivate}
    >
      {icon}
      <span className="launcher__meta">
        <Typography.Text className="launcher__name" strong>
          {title}
        </Typography.Text>
        {description && (
          <Typography.Text
            className="launcher__comment"
            type="tertiary"
            ellipsis={{ showTooltip: false }}
          >
            {description}
          </Typography.Text>
        )}
      </span>
      {tag}
    </button>
  )
}

export function App() {
  const [apps, setApps] = useState<AppEntry[]>([])
  const [usage, setUsage] = useState<Record<string, AppUsage>>({})
  const [windows, setWindows] = useState<WindowEntry[]>([])
  const [query, setQuery] = useState('')
  const [selected, setSelected] = useState(0)
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const [calc, setCalc] = useState<CalcState | null>(null)
  const [fileState, setFileState] = useState<FileState | null>(null)
  const calcSequence = useRef(0)
  const fileSequence = useRef(0)

  useEffect(() => {
    let disposed = false
    invoke<AppEntry[]>('list_apps')
      .then((next) => {
        if (!disposed) setApps(next)
      })
      .catch((err) => {
        if (!disposed) setError(String(err))
      })
      .finally(() => {
        if (!disposed) setLoading(false)
      })
    invoke<AppUsage[]>('app_usage')
      .then((rows) => {
        if (!disposed) {
          setUsage(Object.fromEntries(rows.map((row) => [row.id, row])))
        }
      })
      .catch(() => {
        // 使用记录是排序增强项；失败时按名称排序即可
      })
    return () => {
      disposed = true
    }
  }, [])

  useEffect(() => {
    const raw = query.trim()
    if (
      raw.length < 2 ||
      raw.startsWith('>') ||
      raw.startsWith('=') ||
      raw.startsWith('?')
    ) {
      fileSequence.current += 1
      return
    }

    const sequence = ++fileSequence.current
    const timer = window.setTimeout(() => {
      invoke<FileEntry[]>('search_files', { query: raw })
        .then((rows) => {
          if (sequence === fileSequence.current) {
            setFileState({ query: raw, items: rows })
          }
        })
        .catch(() => {
          if (sequence === fileSequence.current) {
            setFileState({ query: raw, items: [] })
          }
        })
    }, 180)
    return () => window.clearTimeout(timer)
  }, [query])

  useEffect(() => {
    let disposed = false
    const refresh = () => {
      invoke<string>('niri_ipc', { args: ['windows'] })
        .then((raw) => {
          if (!disposed) setWindows(JSON.parse(raw) as WindowEntry[])
        })
        .catch(() => {
          // 窗口 provider 是增强项；niri IPC 不可用时应用搜索仍然工作
        })
    }
    refresh()
    const id = window.setInterval(refresh, 2000)
    return () => {
      disposed = true
      window.clearInterval(id)
    }
  }, [])

  useEffect(() => {
    const input = document.querySelector<HTMLInputElement>(
      '.launcher__search input',
    )
    input?.focus()
  }, [])

  useEffect(() => {
    const item = document.querySelector<HTMLElement>(
      `.launcher__item[data-index="${selected}"]`,
    )
    item?.scrollIntoView({ block: 'nearest' })
  }, [selected])

  const rawQuery = query.trim()
  const fileSearchEligible =
    rawQuery.length >= 2 &&
    !rawQuery.startsWith('>') &&
    !rawQuery.startsWith('=') &&
    !rawQuery.startsWith('?')
  const filesLoading =
    fileSearchEligible && fileState?.query !== rawQuery

  const sections = useMemo<Section[]>(() => {
    const raw = query.trim()
    const files =
      fileSearchEligible && fileState?.query === rawQuery
        ? fileState.items
        : []
    const lowered = raw.toLowerCase()

    if (lowered.startsWith('>')) {
      const needle = lowered.slice(1).trim()
      const commands = COMMANDS.filter((command) => {
        if (!needle) return true
        const haystack =
          `${command.label} ${command.description} ${command.keywords}`.toLowerCase()
        return haystack.includes(needle)
      }).map<ResultItem>((command) => ({ kind: 'command', command }))
      return commands.length > 0 ? [{ title: '命令', items: commands }] : []
    }

    if (lowered.startsWith('=')) {
      const expression = raw.slice(1).trim()
      if (!expression) return []
      const current = calc?.expression === expression ? calc : null
      return [
        {
          title: '计算器',
          items: [
            {
              kind: 'calc',
              expression,
              result: current?.result ?? null,
              error: current?.error ?? null,
            },
          ],
        },
      ]
    }

    if (lowered.startsWith('?')) {
      const search = raw.slice(1).trim()
      return search
        ? [{ title: '网页搜索', items: [{ kind: 'web', query: search }] }]
        : []
    }

    const filteredApps = apps.filter((app) => {
      if (!lowered) return true
      return `${app.name} ${app.comment} ${app.id}`
        .toLowerCase()
        .includes(lowered)
    })
    const sortedApps = [...filteredApps].sort((left, right) => {
      const leftUsage = usage[left.id]
      const rightUsage = usage[right.id]
      if (leftUsage && !rightUsage) return -1
      if (!leftUsage && rightUsage) return 1
      if (leftUsage && rightUsage) {
        if (leftUsage.last_used !== rightUsage.last_used) {
          return rightUsage.last_used - leftUsage.last_used
        }
        if (leftUsage.count !== rightUsage.count) {
          return rightUsage.count - leftUsage.count
        }
      }
      return left.name.localeCompare(right.name, 'zh-CN')
    })

    const recentApps = lowered
      ? []
      : sortedApps.filter((app) => usage[app.id]).slice(0, 6)
    const recentIds = new Set(recentApps.map((app) => app.id))
    const remainingApps = lowered
      ? sortedApps
      : sortedApps.filter((app) => !recentIds.has(app.id))

    const windowItems =
      lowered.length > 0
        ? windows
            .filter((win) =>
              `${win.title} ${win.app_id}`.toLowerCase().includes(lowered),
            )
            .slice(0, 6)
            .map<ResultItem>((win) => ({ kind: 'window', window: win }))
        : []

    const result: Section[] = []
    if (recentApps.length > 0) {
      result.push({
        title: '最近使用',
        items: recentApps.map<ResultItem>((app) => ({ kind: 'app', app })),
      })
    }
    if (remainingApps.length > 0) {
      result.push({
        title: lowered ? '应用' : '所有应用',
        items: remainingApps.map<ResultItem>((app) => ({ kind: 'app', app })),
      })
    }
    if (windowItems.length > 0) {
      result.push({ title: '窗口', items: windowItems })
    }
    if (files.length > 0) {
      result.push({
        title: '文件',
        items: files.map<ResultItem>((file) => ({ kind: 'file', file })),
      })
    }
    return result
  }, [apps, calc, fileSearchEligible, fileState, query, rawQuery, usage, windows])

  const flat = useMemo(() => sections.flatMap((section) => section.items), [sections])

  const launch = async (item: ResultItem) => {
    setError(null)
    try {
      if (item.kind === 'app') {
        await invoke('launch_app', { id: item.app.id })
      } else if (item.kind === 'window') {
        await invoke('focus_window', { id: item.window.id })
        await invoke('close_launcher')
      } else if (item.kind === 'command') {
        await invoke('run_command', { id: item.command.id })
        await invoke('close_launcher')
      } else if (item.kind === 'calc') {
        if (!item.result) return
        await invoke('copy_text', { text: item.result })
        await invoke('close_launcher')
      } else if (item.kind === 'file') {
        await invoke('open_path', { path: item.file.path })
        await invoke('close_launcher')
      } else {
        const url = `https://duckduckgo.com/?q=${encodeURIComponent(item.query)}`
        await invoke('open_url', { url })
        await invoke('close_launcher')
      }
    } catch (err) {
      setError(String(err))
    }
  }

  const calculate = (value: string) => {
    const expression = value.startsWith('=') ? value.slice(1).trim() : ''
    if (!expression) {
      calcSequence.current += 1
      setCalc(null)
      return
    }
    const sequence = ++calcSequence.current
    setCalc({ expression, result: null, error: null })
    invoke<string>('calculate', { expression })
      .then((result) => {
        if (sequence === calcSequence.current) {
          setCalc({ expression, result, error: null })
        }
      })
      .catch((err) => {
        if (sequence === calcSequence.current) {
          setCalc({ expression, result: null, error: String(err) })
        }
      })
  }

  const close = () => {
    void invoke('close_launcher')
  }

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault()
      setSelected((index) =>
        flat.length === 0 ? 0 : (index + 1) % flat.length,
      )
    } else if (event.key === 'ArrowUp') {
      event.preventDefault()
      setSelected((index) =>
        flat.length === 0 ? 0 : (index - 1 + flat.length) % flat.length,
      )
    } else if (event.key === 'Enter') {
      event.preventDefault()
      const item = flat[selected]
      if (item) void launch(item)
    } else if (event.key === 'Escape') {
      event.preventDefault()
      close()
    }
  }

  const emptyDescription = loading
    ? '正在读取应用…'
    : query.trim().startsWith('>')
      ? '没有匹配的命令'
      : query.trim().startsWith('=')
        ? '输入 =1+2、=(1+2)*3 或 =10%4'
        : query.trim().startsWith('?')
          ? '输入 ?关键词 搜索网页'
          : filesLoading
            ? '正在搜索文件…'
            : query
              ? '没有匹配的应用、窗口或文件'
              : '没有找到 .desktop 应用'

  return (
    <div className="launcher">
      <div className="launcher__header">
        <Input
          className="launcher__search"
          size="large"
          prefix={<IconSearch />}
          placeholder="搜索应用、窗口、文件 · > 命令 · = 计算 · ? 网页"
          value={query}
          showClear
          onChange={(value) => {
            setQuery(value)
            setSelected(0)
            if (value.startsWith('=')) {
              calculate(value)
            } else {
              calcSequence.current += 1
              setCalc(null)
            }
          }}
          onKeyDown={onKeyDown}
        />
      </div>

      {error && (
        <Banner
          className="launcher__error"
          type="danger"
          description={error}
          onClose={() => setError(null)}
        />
      )}

      <div className="launcher__list" role="listbox">
        {loading ? (
          <Typography.Text className="launcher__loading" type="tertiary">
            正在读取应用…
          </Typography.Text>
        ) : flat.length === 0 ? (
          <Empty className="launcher__empty" description={emptyDescription} />
        ) : (
          sections.map((section) => (
            <div className="launcher__section" key={section.title}>
              <div className="launcher__section-title">{section.title}</div>
              {section.items.map((item) => {
                const index = flat.indexOf(item)
                return (
                  <ResultRow
                    key={`${item.kind}-${index}`}
                    item={item}
                    index={index}
                    active={index === selected}
                    onHover={() => setSelected(index)}
                    onActivate={() => void launch(item)}
                  />
                )
              })}
            </div>
          ))
        )}
      </div>

      <div className="launcher__footer">
        <Typography.Text type="tertiary">
          {flat.length} 个结果
        </Typography.Text>
        <Typography.Text type="tertiary">
          ↑↓ 选择 · Enter 执行 · Esc 关闭
        </Typography.Text>
      </div>
    </div>
  )
}
