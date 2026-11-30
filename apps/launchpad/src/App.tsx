import { invoke } from '@tauri-apps/api/core'
import {
  Avatar,
  Button,
  Empty,
  Input,
  Typography,
} from '@douyinfe/semi-ui'
import { IconClose, IconSearch } from '@douyinfe/semi-icons'
import { useEffect, useMemo, useState } from 'react'
import type { DragEvent, KeyboardEvent } from 'react'
import './styles.css'

interface LaunchpadApp {
  id: string
  kind: string
  name: string
  comment: string
  terminal: boolean
  icon_data: string | null
}

interface NiriWindow {
  app_id: string
  is_focused: boolean
}

interface LayoutFolder {
  id: string
  name: string
  icon?: string | null
  apps: string[]
}

interface Layout {
  schema: number
  pages: string[][]
  folders: LayoutFolder[]
}

type PageItem =
  | { kind: 'app'; id: string; app: LaunchpadApp }
  | {
      kind: 'folder'
      id: string
      folder: LayoutFolder
      apps: LaunchpadApp[]
    }

interface DragState {
  kind: 'app' | 'folder'
  id: string
  source: 'page' | 'folder'
  folderId?: string
}

const PAGE_SIZE = 28

function initial(name: string): string {
  return name.trim().charAt(0).toUpperCase() || '?'
}

function baseId(id: string): string {
  return id
    .replace(/^(desktop|mapp|iapp):/, '')
    .replace(/\.desktop$/, '')
    .toLowerCase()
}

function newFolderId(): string {
  return `folder-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`
}

function cleanLayout(layout: Layout): Layout {
  const folders = layout.folders
    .map((folder) => ({
      ...folder,
      apps: Array.from(new Set(folder.apps)),
    }))
    .filter((folder) => folder.apps.length > 0)
  const validFolders = new Set(folders.map((folder) => `folder:${folder.id}`))
  let pages = layout.pages.map((page) =>
    page.filter((id) => !id.startsWith('folder:') || validFolders.has(id)),
  )
  pages = pages.filter((page) => page.length > 0)
  if (pages.length === 0) pages = [[]]
  return { schema: 1, pages, folders }
}

function removeAppFromLayout(layout: Layout, appId: string): Layout {
  let pages = layout.pages.map((page) => page.filter((id) => id !== appId))
  const folders: LayoutFolder[] = []
  const dissolved: string[] = []

  for (const folder of layout.folders) {
    const apps = folder.apps.filter((id) => id !== appId)
    if (apps.length <= 1) {
      if (apps.length === 1) {
        pages[0] = [...(pages[0] ?? []), apps[0]]
      }
      dissolved.push(`folder:${folder.id}`)
    } else {
      folders.push({ ...folder, apps })
    }
  }

  if (dissolved.length > 0) {
    const gone = new Set(dissolved)
    pages = pages.map((page) => page.filter((id) => !gone.has(id)))
  }

  return cleanLayout({ ...layout, pages, folders })
}

function removeFolderFromLayout(
  layout: Layout,
  folderId: string,
  returnApps: boolean,
): Layout {
  const folder = layout.folders.find((entry) => entry.id === folderId)
  if (!folder) return layout
  const pages = layout.pages.map((page) =>
    page.filter((id) => id !== `folder:${folderId}`),
  )
  const folders = layout.folders.filter((entry) => entry.id !== folderId)
  if (returnApps && folder.apps.length > 0) {
    pages[0] = [...(pages[0] ?? []), ...folder.apps]
  }
  return cleanLayout({ ...layout, pages, folders })
}

function AppTile({
  app,
  running,
  draggable,
  onClick,
  onDragStart,
  onDragEnd,
  onDropOnApp,
}: {
  app: LaunchpadApp
  running: boolean
  draggable: boolean
  onClick: () => void
  onDragStart: (event: DragEvent<HTMLElement>) => void
  onDragEnd: () => void
  onDropOnApp: (event: DragEvent<HTMLElement>) => void
}) {
  return (
    <button
      type="button"
      className="launchpad__app"
      title={app.comment || app.name}
      draggable={draggable}
      onDragStart={onDragStart}
      onDragEnd={onDragEnd}
      onDragOver={(event) => {
        if (!draggable) return
        event.preventDefault()
        event.stopPropagation()
      }}
      onDrop={onDropOnApp}
      onClick={onClick}
    >
      <span className="launchpad__icon">
        {app.icon_data ? (
          <img src={app.icon_data} alt="" draggable={false} />
        ) : (
          <Avatar className="launchpad__fallback" shape="square" size="large">
            {initial(app.name)}
          </Avatar>
        )}
        {running && <span className="launchpad__running" aria-hidden="true" />}
      </span>
      <span className="launchpad__name">{app.name}</span>
      {app.kind === 'mapp' && (
        <span className="launchpad__kind">Yimi 应用</span>
      )}
      {app.kind === 'iapp' && (
        <span className="launchpad__kind">AppImage</span>
      )}
      {app.kind === 'desktop' && app.terminal && (
        <span className="launchpad__terminal">终端</span>
      )}
    </button>
  )
}

function FolderTile({
  folder,
  apps,
  onOpen,
  onDragStart,
  onDragEnd,
  onDropOnFolder,
}: {
  folder: LayoutFolder
  apps: LaunchpadApp[]
  onOpen: () => void
  onDragStart: (event: DragEvent<HTMLElement>) => void
  onDragEnd: () => void
  onDropOnFolder: (event: DragEvent<HTMLElement>) => void
}) {
  const preview = apps.slice(0, 9)
  return (
    <button
      type="button"
      className="launchpad__app launchpad__folder"
      draggable
      onDragStart={onDragStart}
      onDragEnd={onDragEnd}
      onDragOver={(event) => {
        event.preventDefault()
        event.stopPropagation()
      }}
      onDrop={onDropOnFolder}
      onClick={onOpen}
      title={`${folder.name} · ${apps.length} 个应用`}
    >
      <span className="launchpad__folder-preview">
        {preview.map((app) => (
          <span className="launchpad__folder-mini" key={app.id}>
            {app.icon_data ? (
              <img src={app.icon_data} alt="" draggable={false} />
            ) : (
              <span className="launchpad__folder-initial">
                {initial(app.name)}
              </span>
            )}
          </span>
        ))}
        {apps.length > 9 && (
          <span className="launchpad__folder-more">+{apps.length - 9}</span>
        )}
      </span>
      <span className="launchpad__name">{folder.name}</span>
      <span className="launchpad__terminal">{apps.length} 个应用</span>
    </button>
  )
}

function FolderOverlay({
  folder,
  apps,
  running,
  onClose,
  onLaunch,
  onRename,
  onDelete,
  onDragStart,
  onDragEnd,
  onDropOut,
}: {
  folder: LayoutFolder
  apps: LaunchpadApp[]
  running: (app: LaunchpadApp) => boolean
  onClose: () => void
  onLaunch: (app: LaunchpadApp) => void
  onRename: (name: string) => void
  onDelete: () => void
  onDragStart: (event: DragEvent<HTMLElement>, app: LaunchpadApp) => void
  onDragEnd: () => void
  onDropOut: (event: DragEvent<HTMLElement>) => void
}) {
  return (
    <div
      className="launchpad__folder-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose()
      }}
    >
      <section className="launchpad__folder-panel">
        <header className="launchpad__folder-header">
          <Input
            key={folder.id}
            className="launchpad__folder-name"
            size="large"
            defaultValue={folder.name}
            onBlur={(event) => onRename(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter') {
                event.currentTarget.blur()
              }
            }}
          />
          <Typography.Text type="tertiary">
            {apps.length} 个应用
          </Typography.Text>
          <Button
            theme="borderless"
            type="danger"
            onClick={onDelete}
          >
            删除文件夹
          </Button>
          <Button
            theme="borderless"
            type="tertiary"
            icon={<IconClose />}
            aria-label="关闭文件夹"
            onClick={onClose}
          />
        </header>
        <div className="launchpad__grid launchpad__grid--folder">
          {apps.map((app) => (
            <AppTile
              key={app.id}
              app={app}
              running={running(app)}
              draggable
              onClick={() => onLaunch(app)}
              onDragStart={(event) => onDragStart(event, app)}
              onDragEnd={onDragEnd}
              onDropOnApp={(event) => event.preventDefault()}
            />
          ))}
        </div>
        <div
          className="launchpad__folder-drop"
          onDragOver={(event) => event.preventDefault()}
          onDrop={onDropOut}
        >
          拖到这里移出文件夹
        </div>
      </section>
    </div>
  )
}

export function App() {
  const [apps, setApps] = useState<LaunchpadApp[]>([])
  const [layout, setLayout] = useState<Layout | null>(null)
  const [windows, setWindows] = useState<NiriWindow[]>([])
  const [query, setQuery] = useState('')
  const [page, setPage] = useState(0)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [drag, setDrag] = useState<DragState | null>(null)
  const [openFolderId, setOpenFolderId] = useState<string | null>(null)

  useEffect(() => {
    let disposed = false
    invoke<LaunchpadApp[]>('list_apps')
      .then((next) => {
        if (!disposed) setApps(next)
      })
      .catch((err) => {
        if (!disposed) setError(String(err))
      })
      .finally(() => {
        if (!disposed) setLoading(false)
      })
    invoke<Layout>('load_layout')
      .then((next) => {
        if (!disposed) setLayout(next)
      })
      .catch((err) => {
        if (!disposed) setError(`布局读取失败：${String(err)}`)
      })
    return () => {
      disposed = true
    }
  }, [])

  useEffect(() => {
    let disposed = false
    const refresh = async () => {
      try {
        const raw = await invoke<string>('niri_ipc', { args: ['windows'] })
        if (!disposed) setWindows(JSON.parse(raw) as NiriWindow[])
      } catch {
        // Launchpad 仍可在没有 niri IPC 时使用
      }
    }
    void refresh()
    const id = window.setInterval(refresh, 1500)
    return () => {
      disposed = true
      window.clearInterval(id)
    }
  }, [])

  useEffect(() => {
    const input = document.querySelector<HTMLInputElement>(
      '.launchpad__search input',
    )
    input?.focus()
  }, [])

  const running = useMemo(() => {
    const ids = new Set(windows.map((win) => win.app_id.toLowerCase()))
    return (app: LaunchpadApp) => ids.has(baseId(app.id))
  }, [windows])

  const appsById = useMemo(() => {
    const map = new Map<string, LaunchpadApp>()
    for (const app of apps) {
      map.set(app.id, app)
    }
    return map
  }, [apps])

  const foldersById = useMemo(() => {
    const map = new Map<string, LayoutFolder>()
    for (const folder of layout?.folders ?? []) {
      map.set(folder.id, folder)
    }
    return map
  }, [layout])

  const fallbackPages = useMemo(() => {
    const pages: PageItem[][] = []
    for (let index = 0; index < apps.length; index += PAGE_SIZE) {
      pages.push(
        apps.slice(index, index + PAGE_SIZE).map((app) => ({
          kind: 'app',
          id: app.id,
          app,
        })),
      )
    }
    return pages.length > 0 ? pages : [[]]
  }, [apps])

  const resolvedPages = useMemo(() => {
    const resolvePage = (ids: string[]): PageItem[] => {
      const items: PageItem[] = []
      for (const id of ids) {
        if (id.startsWith('folder:')) {
          const folderId = id.slice('folder:'.length)
          const folder = foldersById.get(folderId)
          if (!folder) continue
          const folderApps = folder.apps
            .map((appId) => appsById.get(appId))
            .filter((app): app is LaunchpadApp => Boolean(app))
          items.push({ kind: 'folder', id, folder, apps: folderApps })
        } else {
          const app = appsById.get(id)
          if (app) items.push({ kind: 'app', id, app })
        }
      }
      return items
    }
    return layout ? layout.pages.map(resolvePage) : fallbackPages
  }, [appsById, fallbackPages, foldersById, layout])

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase()
    if (!needle) return apps
    return apps.filter((app) =>
      `${app.name} ${app.comment} ${app.id}`.toLowerCase().includes(needle),
    )
  }, [apps, query])

  const searching = query.trim().length > 0
  const searchPageCount = Math.max(1, Math.ceil(filtered.length / PAGE_SIZE))
  const pageCount = searching
    ? searchPageCount
    : Math.max(1, resolvedPages.length)
  const currentPage = Math.min(page, pageCount - 1)
  const visible: PageItem[] = searching
    ? filtered
        .slice(currentPage * PAGE_SIZE, currentPage * PAGE_SIZE + PAGE_SIZE)
        .map((app) => ({ kind: 'app', id: app.id, app }))
    : (resolvedPages[currentPage] ?? [])

  const openFolder = openFolderId
    ? (foldersById.get(openFolderId) ?? null)
    : null
  const openFolderApps = openFolder
    ? openFolder.apps
        .map((id) => appsById.get(id))
        .filter((app): app is LaunchpadApp => Boolean(app))
    : []

  const commit = (next: Layout) => {
    const cleaned = cleanLayout(next)
    setLayout(cleaned)
    setPage((value) => Math.min(value, Math.max(0, cleaned.pages.length - 1)))
    void invoke('save_layout', { layout: cleaned }).catch((err) => {
      setError(`布局保存失败：${String(err)}`)
    })
  }

  const close = () => {
    void invoke('close_launchpad')
  }

  const launch = async (app: LaunchpadApp) => {
    setError(null)
    try {
      await invoke('launch_app', { id: app.id })
    } catch (err) {
      setError(String(err))
    }
  }

  const startDrag = (
    event: DragEvent<HTMLElement>,
    next: DragState,
    label: string,
  ) => {
    event.dataTransfer.effectAllowed = 'move'
    event.dataTransfer.setData('text/plain', label)
    setDrag(next)
  }

  const dropOnApp = (targetPage: number, targetId: string) => {
    if (!layout || !drag || drag.kind !== 'app' || drag.id === targetId) {
      return
    }
    let next = removeAppFromLayout(layout, drag.id)
    next = removeAppFromLayout(next, targetId)
    const folder: LayoutFolder = {
      id: newFolderId(),
      name: '文件夹',
      apps: [targetId, drag.id],
    }
    next.folders = [...next.folders, folder]
    const target = Math.min(targetPage, next.pages.length - 1)
    next.pages[target] = [
      ...(next.pages[target] ?? []),
      `folder:${folder.id}`,
    ]
    commit(next)
    setDrag(null)
  }

  const dropOnFolder = (folderId: string) => {
    if (!layout || !drag || drag.kind !== 'app') return
    const target = layout.folders.find((folder) => folder.id === folderId)
    if (!target || target.apps.includes(drag.id)) {
      setDrag(null)
      return
    }
    let next = removeAppFromLayout(layout, drag.id)
    const stillThere = next.folders.find((folder) => folder.id === folderId)
    if (!stillThere) {
      setDrag(null)
      return
    }
    next = {
      ...next,
      folders: next.folders.map((folder) =>
        folder.id === folderId
          ? { ...folder, apps: [...folder.apps, drag.id] }
          : folder,
      ),
    }
    commit(next)
    setDrag(null)
  }

  const dropOnPage = (targetPage: number) => {
    if (!layout || !drag) return
    if (drag.kind === 'folder') {
      const folderId = `folder:${drag.id}`
      const pages = layout.pages.map((page) =>
        page.filter((id) => id !== folderId),
      )
      const target = Math.min(targetPage, pages.length - 1)
      pages[target] = [...(pages[target] ?? []), folderId]
      commit({ ...layout, pages })
    } else {
      const next = removeAppFromLayout(layout, drag.id)
      const target = Math.min(targetPage, next.pages.length - 1)
      next.pages[target] = [...(next.pages[target] ?? []), drag.id]
      commit(next)
    }
    setDrag(null)
  }

  const dropOutOfFolder = () => {
    if (!layout || !drag || drag.kind !== 'app' || !drag.folderId) return
    const next = removeAppFromLayout(layout, drag.id)
    next.pages[0] = [...(next.pages[0] ?? []), drag.id]
    commit(next)
    setDrag(null)
  }

  const renameFolder = (folderId: string, name: string) => {
    if (!layout) return
    const trimmed = name.trim()
    if (!trimmed) return
    commit({
      ...layout,
      folders: layout.folders.map((folder) =>
        folder.id === folderId ? { ...folder, name: trimmed } : folder,
      ),
    })
  }

  const deleteFolder = (folderId: string) => {
    if (!layout) return
    commit(removeFolderFromLayout(layout, folderId, true))
    setOpenFolderId(null)
  }

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Escape') {
      event.preventDefault()
      if (openFolderId) {
        setOpenFolderId(null)
      } else {
        close()
      }
    } else if (event.key === 'Enter') {
      event.preventDefault()
      if (visible[0]?.kind === 'app') {
        void launch(visible[0].app)
      }
    }
  }

  return (
    <div className="launchpad">
      <header className="launchpad__header">
        <div>
          <Typography.Title className="launchpad__title" heading={2}>
            启动台
          </Typography.Title>
          <Typography.Text type="tertiary">
            {filtered.length} 个应用
          </Typography.Text>
        </div>
        <div className="launchpad__search">
          <Input
            size="large"
            prefix={<IconSearch />}
            placeholder="搜索应用…"
            value={query}
            showClear
            onChange={(value) => {
              setQuery(value)
              setPage(0)
              setOpenFolderId(null)
            }}
            onKeyDown={onKeyDown}
          />
        </div>
        <Button
          theme="borderless"
          type="tertiary"
          icon={<IconClose />}
          aria-label="关闭启动台"
          title="关闭启动台"
          onClick={close}
        />
      </header>

      {error && (
        <div className="launchpad__error">
          <Typography.Text type="danger">{error}</Typography.Text>
        </div>
      )}

      <main className="launchpad__content">
        {loading ? (
          <Typography.Text type="tertiary">正在读取应用…</Typography.Text>
        ) : visible.length === 0 ? (
          <Empty description={query ? '没有匹配的应用' : '没有找到应用'} />
        ) : (
          <div
            className="launchpad__grid"
            onDragOver={(event) => event.preventDefault()}
            onDrop={(event) => {
              event.preventDefault()
              dropOnPage(currentPage)
            }}
          >
            {visible.map((item) =>
              item.kind === 'app' ? (
                <AppTile
                  key={item.id}
                  app={item.app}
                  running={running(item.app)}
                  draggable={!searching}
                  onClick={() => void launch(item.app)}
                  onDragStart={(event) =>
                    startDrag(
                      event,
                      { kind: 'app', id: item.id, source: 'page' },
                      item.app.name,
                    )
                  }
                  onDragEnd={() => setDrag(null)}
                  onDropOnApp={(event) => {
                    event.preventDefault()
                    event.stopPropagation()
                    dropOnApp(currentPage, item.id)
                  }}
                />
              ) : (
                <FolderTile
                  key={item.id}
                  folder={item.folder}
                  apps={item.apps}
                  onOpen={() => setOpenFolderId(item.folder.id)}
                  onDragStart={(event) =>
                    startDrag(
                      event,
                      { kind: 'folder', id: item.folder.id, source: 'page' },
                      item.folder.name,
                    )
                  }
                  onDragEnd={() => setDrag(null)}
                  onDropOnFolder={(event) => {
                    event.preventDefault()
                    event.stopPropagation()
                    dropOnFolder(item.folder.id)
                  }}
                />
              ),
            )}
          </div>
        )}
      </main>

      <footer className="launchpad__footer">
        <Button
          theme="borderless"
          type="tertiary"
          disabled={currentPage === 0}
          onClick={() => setPage((value) => Math.max(0, value - 1))}
        >
          上一页
        </Button>
        <div className="launchpad__pages">
          {Array.from({ length: pageCount }, (_, index) => (
            <button
              key={index}
              type="button"
              className={[
                'launchpad__page-dot',
                index === currentPage ? 'launchpad__page-dot--active' : '',
              ]
                .filter(Boolean)
                .join(' ')}
              aria-label={`第 ${index + 1} 页`}
              onClick={() => setPage(index)}
            />
          ))}
        </div>
        <Button
          theme="borderless"
          type="tertiary"
          disabled={currentPage >= pageCount - 1}
          onClick={() =>
            setPage((value) => Math.min(pageCount - 1, value + 1))
          }
        >
          下一页
        </Button>
      </footer>

      {openFolder && (
        <FolderOverlay
          folder={openFolder}
          apps={openFolderApps}
          running={running}
          onClose={() => setOpenFolderId(null)}
          onLaunch={(app) => void launch(app)}
          onRename={(name) => renameFolder(openFolder.id, name)}
          onDelete={() => deleteFolder(openFolder.id)}
          onDragStart={(event, app) =>
            startDrag(
              event,
              {
                kind: 'app',
                id: app.id,
                source: 'folder',
                folderId: openFolder.id,
              },
              app.name,
            )
          }
          onDragEnd={() => setDrag(null)}
          onDropOut={(event) => {
            event.preventDefault()
            dropOutOfFolder()
          }}
        />
      )}
    </div>
  )
}
