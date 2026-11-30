import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent as ReactKeyboardEvent } from 'react';
import { useCurrentWindow, useWmActions } from '../../wm/context';
import { APP_META } from '../../wm/appMeta';
import { APP_IDS } from '../../wm/types';
import { resolvePath } from '../shared/fs';
import { FILE_CONTENTS } from '../shared/fileContents';
import './TerminalApp.css';

/*
 * 终端是一个「假 shell」：有真实的命令解析、工作目录、历史记录，
 * 文件系统则复用「文件」应用的同一份假数据（resolvePath），
 * 所以在终端里 cd 到的目录，和「文件」里看到的是同一棵树。
 */

interface Line {
  id: number;
  kind: 'input' | 'output' | 'error' | 'accent';
  text: string;
}

const USER = 'yuany';
const HOST = 'ubuntu';

const NEOFETCH_LOGO = [
  '         .-/+oossssoo+/-.        ',
  '     `:+ssssssssssssssssss+:`    ',
  '   -+ssssssssssssssssssyyssss+-  ',
  ' .ossssssssssssssssssdMMMNysssso.',
  '/ssssssssssshdmmNNmmyNMMMMhssssss/',
  '+ssssssshmydMMMMMMMNddddyssssssss+',
  '/sssssshNMMMyhhyyyyhmNMMMNhssssss/',
  '.sssssshdMMNdsssssssssssssssssss.',
  ' +sssshhhyNMMNysssssssssssssssss+ ',
  ' `:+ssssssssssssssssssssssssss+:` ',
  '   .-/+oossssoo+/-.              ',
];

function promptLabel(cwd: string[]): string {
  const tail = cwd.length === 0 ? '/' : cwd[cwd.length - 1];
  const shown = cwd.length === 0 ? '/' : tail === USER ? '~' : `~/${cwd.slice(2).join('/')}`;
  return `${USER}@${HOST}:${shown}$`;
}

let lineSeq = 0;
const nextId = () => (lineSeq += 1);

export function TerminalApp() {
  const { isFocused, close } = useCurrentWindow();
  const actions = useWmActions();
  const inputRef = useRef<HTMLInputElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);

  const [cwd, setCwd] = useState<string[]>(['home', 'yuany']);
  const [input, setInput] = useState('');
  const [history, setHistory] = useState<string[]>([]);
  const [historyCursor, setHistoryCursor] = useState(-1);
  const [lines, setLines] = useState<Line[]>(() => [
    { id: nextId(), kind: 'output', text: 'Welcome to Ubuntu 24.04.1 LTS (GNU/Linux 6.8.0-45-generic x86_64)' },
    { id: nextId(), kind: 'output', text: '输入 help 查看可用命令。' },
    { id: nextId(), kind: 'accent', text: '' },
  ]);

  const push = useCallback((...items: Array<Omit<Line, 'id'>>) => {
    setLines((prev) => [...prev, ...items.map((item) => ({ ...item, id: nextId() }))]);
  }, []);

  // 输出变化时贴到底部
  useEffect(() => {
    const el = scrollRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [lines]);

  // 窗口获得焦点时把光标交回输入框，符合终端的使用直觉
  useEffect(() => {
    if (isFocused) inputRef.current?.focus();
  }, [isFocused]);

  const run = useCallback(
    (raw: string) => {
      const cmdline = raw.trim();
      push({ kind: 'input', text: `${promptLabel(cwd)} ${raw}` });
      if (cmdline === '') return;

      const [cmd, ...args] = cmdline.split(/\s+/);
      const folder = resolvePath(cwd);
      const arg = args[0] ?? '';

      switch (cmd) {
        case 'help':
          push(
            { kind: 'output', text: '可用命令：' },
            { kind: 'output', text: '  ls [目录]        列出目录内容' },
            { kind: 'output', text: '  cd <目录>        切换目录（.. 返回上级，/ 回到根）' },
            { kind: 'output', text: '  pwd              显示当前路径' },
            { kind: 'output', text: '  cat <文件>       查看文件内容' },
            { kind: 'output', text: '  echo <文本>      输出文本' },
            { kind: 'output', text: '  open <应用>      打开桌面应用（files/terminal/editor/settings/monitor/calculator/calendar）' },
            { kind: 'output', text: '  neofetch         显示系统信息' },
            { kind: 'output', text: '  date / whoami / uname' },
            { kind: 'output', text: '  history          命令历史' },
            { kind: 'output', text: '  clear            清屏' },
            { kind: 'output', text: '  exit             关闭终端窗口' },
          );
          break;

        case 'ls': {
          const target = arg ? folder.children?.find((c) => c.name === arg && c.kind === 'folder') : folder;
          if (arg && !target) {
            push({ kind: 'error', text: `ls: 无法访问 '${arg}': 没有那个文件或目录` });
            break;
          }
          const items = target?.children ?? [];
          if (items.length === 0) break;
          // 目录带斜杠并着色，模仿 ls --color
          push({
            kind: 'accent',
            text: items.map((c) => (c.kind === 'folder' ? `${c.name}/` : c.name)).join('   '),
          });
          break;
        }

        case 'cd': {
          if (!arg || arg === '~') {
            setCwd(['home', USER]);
            break;
          }
          if (arg === '/') {
            setCwd([]);
            break;
          }
          if (arg === '..') {
            setCwd((prev) => prev.slice(0, -1));
            break;
          }
          if (arg === '.') break;
          const next = folder.children?.find((c) => c.name === arg && c.kind === 'folder');
          if (next) setCwd((prev) => [...prev, next.name]);
          else push({ kind: 'error', text: `cd: ${arg}: 没有那个文件或目录` });
          break;
        }

        case 'pwd':
          push({ kind: 'output', text: cwd.length === 0 ? '/' : `/${cwd.join('/')}` });
          break;

        case 'cat': {
          if (!arg) {
            push({ kind: 'error', text: 'cat: 缺少文件参数' });
            break;
          }
          const file = folder.children?.find((c) => c.name === arg && c.kind === 'file');
          if (!file) {
            push({ kind: 'error', text: `cat: ${arg}: 没有那个文件` });
            break;
          }
          const content = FILE_CONTENTS[file.name];
          if (content) {
            content.split('\n').forEach((t) => push({ kind: 'output', text: t }));
          } else {
            push({ kind: 'output', text: `（${file.name} 是二进制或未提供预览的内容）` });
          }
          break;
        }

        case 'echo':
          push({ kind: 'output', text: args.join(' ') });
          break;

        case 'date':
          push({ kind: 'output', text: new Date().toLocaleString('zh-CN', { hour12: false }) });
          break;

        case 'whoami':
          push({ kind: 'output', text: USER });
          break;

        case 'uname':
          push({
            kind: 'output',
            text: args.includes('-a') ? 'Linux ubuntu 6.8.0-45-generic #45-Ubuntu SMP x86_64 GNU/Linux' : 'Linux',
          });
          break;

        case 'open': {
          if (!arg) {
            push({ kind: 'error', text: 'open: 请指定应用，例如 open files' });
            break;
          }
          const target = APP_IDS.find((id) => id === arg);
          if (target) {
            actions.openApp(target);
            push({ kind: 'output', text: `正在启动 ${APP_META[target].title}…` });
          } else {
            push({ kind: 'error', text: `open: 未找到应用 '${arg}'` });
          }
          break;
        }

        case 'neofetch':
          push(
            ...NEOFETCH_LOGO.map((logo, i) => ({
              kind: 'accent' as const,
              text: `${logo}  ${[
                `${USER}@${HOST}`,
                '-----------------',
                'OS: Ubuntu 24.04.1 LTS x86_64',
                'Kernel: 6.8.0-45-generic',
                'Shell: bash 5.2.21',
                'DE: GNOME 46 (Semi Desktop)',
                'Theme: Semi Design',
                'CPU: AMD Ryzen 7 7840U',
                'Memory: 4096MiB / 16384MiB',
              ][i] ?? ''}`,
            })),
          );
          break;

        case 'history':
          history.forEach((h, i) => push({ kind: 'output', text: `  ${i + 1}  ${h}` }));
          break;

        case 'clear':
          setLines([]);
          return;

        case 'exit':
          close();
          return;

        default:
          push({ kind: 'error', text: `${cmd}: 未找到命令` });
          break;
      }
    },
    [actions, close, cwd, history, push],
  );

  const handleKeyDown = useCallback(
    (e: ReactKeyboardEvent<HTMLInputElement>) => {
      if (e.key === 'Enter') {
        const raw = input;
        if (raw.trim()) {
          setHistory((prev) => [...prev, raw]);
        }
        setHistoryCursor(-1);
        setInput('');
        run(raw);
        return;
      }

      // ↑/↓ 翻历史，和真实 shell 一致
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        if (history.length === 0) return;
        const next = historyCursor === -1 ? history.length - 1 : Math.max(0, historyCursor - 1);
        setHistoryCursor(next);
        setInput(history[next]);
        return;
      }
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        if (historyCursor === -1) return;
        const next = historyCursor + 1;
        if (next >= history.length) {
          setHistoryCursor(-1);
          setInput('');
        } else {
          setHistoryCursor(next);
          setInput(history[next]);
        }
        return;
      }
      // Ctrl+L 清屏
      if (e.key === 'l' && e.ctrlKey) {
        e.preventDefault();
        setLines([]);
      }
    },
    [history, historyCursor, input, run],
  );

  const prompt = useMemo(() => promptLabel(cwd), [cwd]);

  return (
    <div className="term" onClick={() => inputRef.current?.focus()}>
      <div className="term__scroll" ref={scrollRef}>
        {lines.map((line) => (
          <div key={line.id} className={`term__line term__line--${line.kind}`}>
            {line.text || '\u00A0'}
          </div>
        ))}

        <div className="term__prompt-row">
          <span className="term__prompt">{prompt}</span>
          <input
            ref={inputRef}
            className="term__input"
            value={input}
            spellCheck={false}
            autoComplete="off"
            autoCapitalize="off"
            aria-label="终端输入"
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={handleKeyDown}
          />
        </div>
      </div>
    </div>
  );
}
