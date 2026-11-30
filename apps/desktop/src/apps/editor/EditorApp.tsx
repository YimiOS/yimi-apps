import { IconPlus, IconSave, IconUndo } from '@douyinfe/semi-icons';
import { Button, Tabs, TextArea, Toast, Typography } from '@douyinfe/semi-ui';
import { useCallback, useEffect, useMemo, useState } from 'react';
import type { KeyboardEvent as ReactKeyboardEvent } from 'react';
import { useCurrentWindow } from '../../wm/context';
import { contentForFile } from '../shared/fileContents';
import './EditorApp.css';

const { Text } = Typography;

/** 没指定文件时打开的默认文档 */
const DEFAULT_DOC = '项目说明.md';

/*
 * 一个多标签的文本编辑器。
 *
 * 标签条直接用 Semi 的 `Tabs` + `tabList`（而不是 `TabPane` 子节点）：这样
 * 文档内容由我们自己渲染，不必把高度从 Semi 的 pane 里一层层撑出来。
 * 换句话说，从 Semi 借的是「卡片式标签条」这套外观与键盘行为。
 */

interface Doc {
  /** 同时用作 Tabs 的 itemKey */
  name: string;
  content: string;
  /** 上次保存时的内容快照，用来算 dirty */
  saved: string;
}

function langOf(name: string): string {
  if (/\.md$/i.test(name)) return 'Markdown';
  if (/\.json$/i.test(name)) return 'JSON';
  if (/\.tsx?$/i.test(name)) return 'TypeScript';
  if (/\.ya?ml$/i.test(name)) return 'YAML';
  if (name.startsWith('.') || /\.sh$/i.test(name)) return 'Shell 脚本';
  return '纯文本';
}

const mkDoc = (name: string, content: string = contentForFile(name)): Doc => ({
  name,
  content,
  saved: content,
});

function nextUntitled(docs: Doc[]): string {
  let i = 1;
  while (docs.some((d) => d.name === `未命名 ${i}`)) i += 1;
  return `未命名 ${i}`;
}

export function EditorApp() {
  const { setTitle, target } = useCurrentWindow();

  /*
   * 初始标签来自「窗口模型」：「文件」里双击文本文件会用
   * openApp(AppId.Editor, openAtFile(name)) 把它带进来。直接在 useState 的
   * 惰性初值里读取即可，不需要挂载后的 effect 去补状态。
   */
  const initialName = target?.kind === 'file' ? target.name : DEFAULT_DOC;

  const [docs, setDocs] = useState<Doc[]>(() => [mkDoc(initialName)]);
  const [activeKey, setActiveKey] = useState(initialName);
  const [cursor, setCursor] = useState({ line: 1, col: 1 });

  const active = docs.find((d) => d.name === activeKey) ?? null;
  const dirty = active ? active.content !== active.saved : false;

  useEffect(() => {
    if (!active) {
      setTitle('文本编辑器');
      return;
    }
    setTitle(`${active.name}${active.content !== active.saved ? ' •' : ''} — 文本编辑器`);
  }, [active, setTitle]);

  const update = useCallback((name: string, content: string) => {
    setDocs((prev) => prev.map((d) => (d.name === name ? { ...d, content } : d)));
  }, []);

  const save = useCallback(() => {
    if (!active) return;
    if (active.content === active.saved) {
      Toast.info({ content: `${active.name} 没有改动`, duration: 2 });
      return;
    }
    setDocs((prev) => prev.map((d) => (d.name === active.name ? { ...d, saved: d.content } : d)));
    Toast.success({ content: `已保存 ${active.name}`, duration: 2 });
  }, [active]);

  const revert = useCallback(() => {
    if (!active) return;
    setDocs((prev) => prev.map((d) => (d.name === active.name ? { ...d, content: d.saved } : d)));
    Toast.info({ content: `已还原 ${active.name}`, duration: 2 });
  }, [active]);

  const createDoc = useCallback(() => {
    const name = nextUntitled(docs);
    setDocs((prev) => [...prev, mkDoc(name, '')]);
    setActiveKey(name);
  }, [docs]);

  const closeDoc = useCallback(
    (name: string) => {
      const index = docs.findIndex((d) => d.name === name);
      const next = docs.filter((d) => d.name !== name);
      setDocs(next);
      if (name === activeKey && next.length > 0) {
        // 关掉当前标签后落到右邻，没有右邻就落到左邻
        setActiveKey(next[Math.min(index, next.length - 1)].name);
      }
    },
    [activeKey, docs],
  );

  const tabList = useMemo(
    () =>
      docs.map((d) => ({
        itemKey: d.name,
        closable: true,
        tab: <span className="editor__tab">{d.content !== d.saved ? `• ${d.name}` : d.name}</span>,
      })),
    [docs],
  );

  const onKeyDown = useCallback(
    (e: ReactKeyboardEvent<HTMLTextAreaElement>) => {
      // Ctrl/Cmd+S 保存
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
        e.preventDefault();
        save();
      }
    },
    [save],
  );

  // 光标行列：只在状态栏展示，成本很低
  const trackCursor = useCallback((e: { currentTarget: HTMLTextAreaElement }) => {
    const el = e.currentTarget;
    const upto = el.value.slice(0, el.selectionStart);
    const lines = upto.split('\n');
    setCursor({ line: lines.length, col: lines[lines.length - 1].length + 1 });
  }, []);

  const lineCount = active ? active.content.split('\n').length : 0;

  return (
    <div className="editor">
      <Tabs
        className="editor__tabs"
        type="card"
        size="small"
        tabList={tabList}
        activeKey={activeKey}
        onChange={(key) => setActiveKey(String(key))}
        onTabClose={(key) => closeDoc(String(key))}
        tabBarExtraContent={
          <div className="editor__actions">
            <Button
              icon={<IconPlus />}
              theme="borderless"
              type="tertiary"
              size="small"
              onClick={createDoc}
              aria-label="新建文件"
            />
            <Button
              icon={<IconSave />}
              theme="borderless"
              type="tertiary"
              size="small"
              disabled={!dirty}
              onClick={save}
              aria-label="保存"
            />
            <Button
              icon={<IconUndo />}
              theme="borderless"
              type="tertiary"
              size="small"
              disabled={!dirty}
              onClick={revert}
              aria-label="撤销更改"
            />
          </div>
        }
        // 文档正文由下面自己渲染，这里不需要 Semi 的 pane 容器
        contentStyle={{ display: 'none' }}
      />

      {active ? (
        <div className="editor__body">
          <div className="editor__area">
            <TextArea
              value={active.content}
              showLineNumber
              onChange={(value) => update(active.name, value)}
              onKeyDown={onKeyDown}
              onSelect={trackCursor}
              onClick={trackCursor}
              onKeyUp={trackCursor}
              placeholder="开始输入…"
            />
          </div>

          <div className="editor__status">
            <Text size="small" type="tertiary">
              第 {cursor.line} 行，第 {cursor.col} 列
            </Text>
            <Text size="small" type="tertiary">
              共 {lineCount} 行 · {active.content.length} 个字符
            </Text>
            <Text size="small" type="tertiary">
              {langOf(active.name)} · UTF-8
            </Text>
            <Text size="small" type={dirty ? 'warning' : 'tertiary'}>
              {dirty ? '未保存' : '已保存'}
            </Text>
          </div>
        </div>
      ) : (
        <div className="editor__empty">
          <Text type="tertiary">没有打开的文档</Text>
          <Button icon={<IconPlus />} theme="light" onClick={createDoc}>
            新建文件
          </Button>
        </div>
      )}
    </div>
  );
}
