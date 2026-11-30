import {
  IconArrowUp,
  IconChevronLeft,
  IconChevronRight,
  IconDesktop,
  IconDownload,
  IconFile,
  IconFolder,
  IconFolderOpen,
  IconGridView,
  IconHome,
  IconImage,
  IconList,
  IconMusic,
  IconSearch,
  IconServer,
  IconVideo,
} from '@douyinfe/semi-icons';
import { Breadcrumb, Button, ButtonGroup, Input, Table, Toast, Tree, Typography } from '@douyinfe/semi-ui';
import { useCallback, useEffect, useMemo, useState } from 'react';
import type { ReactNode } from 'react';
import { useCurrentWindow, useWmActions } from '../../wm/context';
import { AppId, openAtFile } from '../../wm/types';
import { formatBytes } from '../shared/format';
import { PLACES, resolvePath } from '../shared/fs';
import type { FsEntry } from '../shared/fs';
import { HOME_PATH } from '../../system/paths';
import './FilesApp.css';

const { Text } = Typography;

const PLACE_ICONS: Record<string, ReactNode> = {
  home: <IconHome />,
  docs: <IconFile />,
  downloads: <IconDownload />,
  pictures: <IconImage />,
  music: <IconMusic />,
  videos: <IconVideo />,
  desktop: <IconDesktop />,
  computer: <IconServer />,
};

const SIDEBAR_TREE = [
  {
    key: '__places',
    label: '位置',
    icon: <IconFolderOpen />,
    children: PLACES.filter((p) => p.key !== 'computer').map((p) => ({
      key: p.key,
      label: p.label,
      icon: PLACE_ICONS[p.key],
    })),
  },
  {
    key: '__other',
    label: '其他位置',
    icon: <IconServer />,
    children: PLACES.filter((p) => p.key === 'computer').map((p) => ({
      key: p.key,
      label: p.label,
      icon: PLACE_ICONS[p.key],
    })),
  },
];

/** 侧边栏 key → 路径 */
const PATH_BY_KEY = new Map(PLACES.map((p) => [p.key, p.path]));

export function FilesApp() {
  const actions = useWmActions();
  const { setTitle, target } = useCurrentWindow();

  /*
   * 简单的历史栈：一个数组 + 一个游标，后退/前进只挪游标。
   *
   * 初始目录来自「窗口模型」而不需要在挂载后用 effect 补写状态 —— 桌面图标和
   * 右键菜单都通过 openApp(AppId.Files, openAtPath(path)) 把目录带进来，这里
   * 直接作为 useState 的惰性初值即可，StrictMode 的双调用也完全安全。
   */
  const [history, setHistory] = useState<string[][]>(() => [
    target?.kind === 'path' ? target.path : HOME_PATH,
  ]);
  const [cursor, setCursor] = useState(0);
  const [selected, setSelected] = useState<string[]>([]);
  const [view, setView] = useState<'list' | 'grid'>('list');
  const [query, setQuery] = useState('');

  const path = history[cursor];
  const folder = resolvePath(path);

  const navigate = useCallback(
    (next: string[]) => {
      setHistory((prev) => [...prev.slice(0, cursor + 1), next]);
      setCursor((prev) => prev + 1);
      setSelected([]);
    },
    [cursor],
  );

  const goBack = useCallback(() => setCursor((c) => Math.max(0, c - 1)), []);
  const goForward = useCallback(
    () => setCursor((c) => Math.min(history.length - 1, c + 1)),
    [history.length],
  );
  const goUp = useCallback(() => {
    // 已经在根目录就什么都不做（否则会往历史里塞一条原地踏步的记录）
    if (path.length === 0) return;
    navigate(path.slice(0, -1));
  }, [navigate, path]);

  // 窗口标题跟着当前目录走，和 Nautilus 的行为一致
  useEffect(() => {
    const label = path.length === 0 ? '计算机' : path[path.length - 1];
    setTitle(`文件 — ${label}`);
  }, [path, setTitle]);

  const entries = useMemo(() => {
    const list = folder.children ?? [];
    const filtered = query
      ? list.filter((e) => e.name.toLowerCase().includes(query.toLowerCase()))
      : list;
    // 目录在前，再按名称排序
    return [...filtered].sort((a, b) => {
      if (a.kind !== b.kind) return a.kind === 'folder' ? -1 : 1;
      return a.name.localeCompare(b.name, 'zh-Hans-CN');
    });
  }, [folder, query]);

  const openEntry = useCallback(
    (entry: FsEntry) => {
      if (entry.kind === 'folder') {
        navigate([...path, entry.name]);
        return;
      }
      const isText = /文档|配置|JSON|TypeScript|Markdown|Shell/.test(entry.mime ?? '');
      if (isText) {
        actions.openApp(AppId.Editor, openAtFile(entry.name));
        Toast.success({ content: `已在文本编辑器中打开 ${entry.name}`, duration: 2 });
      } else {
        Toast.info({ content: `没有可打开 ${entry.name} 的应用`, duration: 2 });
      }
    },
    [actions, navigate, path],
  );

  const columns = useMemo(
    () => [
      {
        title: '名称',
        dataIndex: 'name',
        render: (_: unknown, record: FsEntry) => (
          <span className="files__name">
            {record.kind === 'folder' ? (
              <IconFolder className="files__icon files__icon--folder" />
            ) : (
              <IconFile className="files__icon" />
            )}
            <span className="files__filename">{record.name}</span>
          </span>
        ),
      },
      {
        title: '大小',
        dataIndex: 'size',
        width: 120,
        render: (_: unknown, record: FsEntry) =>
          record.kind === 'folder' ? `${record.children?.length ?? 0} 项` : formatBytes(record.size),
      },
      { title: '类型', dataIndex: 'mime', width: 180, render: (v: string) => v ?? '—' },
      { title: '修改时间', dataIndex: 'modified', width: 170 },
    ],
    [],
  );

  const canGoUp = path.length > 0;

  return (
    <div className="files">
      <aside className="files__sidebar">
        <Tree
          treeData={SIDEBAR_TREE}
          defaultExpandAll
          defaultSelectedKeys={['home']}
          onSelect={(key) => {
            const target = PATH_BY_KEY.get(String(key));
            if (target) navigate(target);
          }}
        />
      </aside>

      <div className="files__main">
        <div className="files__toolbar">
          <ButtonGroup>
            <Button
              icon={<IconChevronLeft />}
              theme="borderless"
              type="tertiary"
              disabled={cursor === 0}
              onClick={goBack}
              aria-label="后退"
            />
            <Button
              icon={<IconChevronRight />}
              theme="borderless"
              type="tertiary"
              disabled={cursor >= history.length - 1}
              onClick={goForward}
              aria-label="前进"
            />
            <Button
              icon={<IconArrowUp />}
              theme="borderless"
              type="tertiary"
              disabled={!canGoUp}
              onClick={goUp}
              aria-label="上一级"
            />
          </ButtonGroup>

          <Breadcrumb className="files__crumbs">
            <Breadcrumb.Item onClick={() => navigate([])}>计算机</Breadcrumb.Item>
            {path.map((segment, i) => (
              <Breadcrumb.Item key={`${segment}-${i}`} onClick={() => navigate(path.slice(0, i + 1))}>
                {segment}
              </Breadcrumb.Item>
            ))}
          </Breadcrumb>

          <div className="files__toolbar-end">
            <Input
              size="small"
              prefix={<IconSearch />}
              placeholder="搜索"
              value={query}
              onChange={setQuery}
              showClear
              className="files__search"
            />
            <ButtonGroup>
              <Button
                icon={<IconList />}
                theme={view === 'list' ? 'light' : 'borderless'}
                type="tertiary"
                onClick={() => setView('list')}
                aria-label="列表视图"
              />
              <Button
                icon={<IconGridView />}
                theme={view === 'grid' ? 'light' : 'borderless'}
                type="tertiary"
                onClick={() => setView('grid')}
                aria-label="图标视图"
              />
            </ButtonGroup>
          </div>
        </div>

        <div className="files__content">
          {entries.length === 0 ? (
            <div className="files__empty">
              <Text type="tertiary">{query ? '没有匹配的项目' : '此文件夹为空'}</Text>
            </div>
          ) : view === 'list' ? (
            <Table
              columns={columns}
              dataSource={entries}
              pagination={false}
              size="small"
              rowKey="name"
              onRow={(record) => ({
                onDoubleClick: () => {
                  if (record) openEntry(record);
                },
                onClick: () => {
                  if (record) setSelected([record.name]);
                },
              })}
              rowSelection={{
                selectedRowKeys: selected,
                onChange: (keys) => setSelected(keys as string[]),
              }}
            />
          ) : (
            <div className="files__grid">
              {entries.map((entry) => (
                <button
                  type="button"
                  key={entry.name}
                  className={`files__tile${selected.includes(entry.name) ? ' files__tile--selected' : ''}`}
                  onClick={() => setSelected([entry.name])}
                  onDoubleClick={() => openEntry(entry)}
                >
                  {entry.kind === 'folder' ? (
                    <IconFolder className="files__tile-icon files__icon--folder" />
                  ) : (
                    <IconFile className="files__tile-icon" />
                  )}
                  <span className="files__tile-name">{entry.name}</span>
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="files__statusbar">
          <Text size="small" type="tertiary">
            {entries.length} 个项目
            {selected.length > 0 ? `，已选中 ${selected.length} 项` : ''}
          </Text>
        </div>
      </div>
    </div>
  );
}
