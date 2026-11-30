import { IconDelete, IconHistory } from '@douyinfe/semi-icons';
import { Button, Typography } from '@douyinfe/semi-ui';
import { useCallback, useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import './CalculatorApp.css';

const { Text } = Typography;

/*
 * 计算器。
 *
 * 状态机是教科书式的四则运算模型：一个累积值 + 一个待执行运算符 + 当前输入串。
 * 「输入中」和「刚算完」用一个 fresh 标志区分，这样连续按运算符只会替换运算符，
 * 而不会把中间结果当成新的左操作数 —— 这是手写计算器最容易错的地方。
 *
 * 焦点态走 props 而不是 useCurrentWindow()：这个包不依赖窗口层。键击接管要知道
 * 自己是不是当前窗口，但「谁有焦点」是外壳的事，由外壳在 adapter 里查了传进来。
 * 反过来 import wm/context 会把整条传递闭包（appMeta 的全部应用元数据、
 * settings 的 localStorage）都拖进包，包就不再是自治的了。
 */

type Op = '+' | '−' | '×' | '÷';

interface CalcState {
  /** 当前显示的输入串（字符串，保留用户敲的 '3.' 这种中间态） */
  display: string;
  /** 累积值 */
  acc: number | null;
  op: Op | null;
  /** true 表示下一个数字要重新开始输入 */
  fresh: boolean;
}

const INITIAL: CalcState = { display: '0', acc: null, op: null, fresh: true };

const MAX_DIGITS = 12;

function compute(a: number, b: number, op: Op): number {
  switch (op) {
    case '+':
      return a + b;
    case '−':
      return a - b;
    case '×':
      return a * b;
    case '÷':
      return b === 0 ? NaN : a / b;
  }
}

/** 把浮点噪声削掉，并给过长/过小的数换成科学计数法。 */
function format(n: number): string {
  if (!Number.isFinite(n)) return '错误';
  const trimmed = Number(n.toPrecision(12));
  if (trimmed !== 0 && (Math.abs(trimmed) >= 1e12 || Math.abs(trimmed) < 1e-9)) {
    return trimmed.toExponential(6);
  }
  return String(trimmed);
}

/** 给整数部分加千分位；小数部分与结尾的点保持原样。 */
function group(display: string): string {
  if (display === '错误') return display;
  const negative = display.startsWith('-');
  const body = negative ? display.slice(1) : display;
  const [int, frac] = body.split('.');
  const grouped = int.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  const head = negative ? `-${grouped}` : grouped;
  if (body.includes('.')) return frac === undefined ? `${head}.` : `${head}.${frac}`;
  return head;
}

const digitCount = (display: string) => display.replace(/[-.]/g, '').length;

function inputDigit(state: CalcState, digit: string): CalcState {
  if (state.display === '错误') return { ...INITIAL, display: digit, fresh: false };
  if (state.fresh) return { ...state, display: digit, fresh: false };
  if (state.display === '0') return { ...state, display: digit };
  if (digitCount(state.display) >= MAX_DIGITS) return state;
  return { ...state, display: state.display + digit };
}

function inputDot(state: CalcState): CalcState {
  if (state.display === '错误') return { ...INITIAL, display: '0.', fresh: false };
  if (state.fresh) return { ...state, display: '0.', fresh: false };
  if (state.display.includes('.')) return state;
  return { ...state, display: `${state.display}.` };
}

function negate(state: CalcState): CalcState {
  if (state.display === '错误' || state.display === '0') return state;
  return {
    ...state,
    display: state.display.startsWith('-') ? state.display.slice(1) : `-${state.display}`,
  };
}

function percent(state: CalcState): CalcState {
  if (state.display === '错误') return state;
  return { ...state, display: format(Number(state.display) / 100), fresh: false };
}

function backspace(state: CalcState): CalcState {
  if (state.fresh || state.display === '错误') return state;
  const next = state.display.slice(0, -1);
  if (next === '' || next === '-') return { ...state, display: '0', fresh: false };
  return { ...state, display: next };
}

function applyOp(state: CalcState, op: Op): CalcState {
  const value = Number(state.display);
  // 还没有累积值：把当前数存起来，等下一个运算数
  if (state.acc === null) return { display: state.display, acc: value, op, fresh: true };
  // 刚按过运算符又按了一个：只换运算符，不动累积值
  if (state.fresh && state.op !== null) return { ...state, op };
  const result = compute(state.acc, value, state.op ?? op);
  return { display: format(result), acc: result, op, fresh: true };
}

function equals(state: CalcState): CalcState {
  if (state.op === null || state.acc === null) return { ...state, fresh: true };
  const value = Number(state.display);
  const result = compute(state.acc, value, state.op);
  return { display: format(result), acc: null, op: null, fresh: true };
}

/** 显示区上方那行小字，让用户看得见自己正在算什么。 */
function expressionOf(state: CalcState): string {
  if (state.acc === null || state.op === null) return '';
  return `${group(format(state.acc))} ${state.op}`;
}

interface Key {
  label: ReactNode;
  /** 键盘上的等效按键，用于提示（title） */
  hint?: string;
  /** 决定用 Semi 的哪套 Button 主题，从而不必自己写任何颜色 */
  variant?: 'digit' | 'fn' | 'op';
  /** 占两格，用于 0 键 */
  wide?: boolean;
  action: (state: CalcState) => CalcState;
}

export interface CalculatorAppProps {
  /** 窗口是否聚焦。键盘接管只在聚焦时生效，所以它是必填的。 */
  isFocused: boolean;
}

export function CalculatorApp({ isFocused }: CalculatorAppProps) {
  const [state, setState] = useState<CalcState>(INITIAL);
  const [history, setHistory] = useState<string[]>([]);
  const [showHistory, setShowHistory] = useState(false);

  const pressKey = useCallback((action: (s: CalcState) => CalcState) => {
    setState(action);
  }, []);

  const clearAll = useCallback(() => setState(INITIAL), []);

  /*
   * 历史记录必须在这里算，不能塞进 setState 的 updater 里：updater 在
   * StrictMode 下会被调用两次，那样每条记录都会写进历史两遍。
   */
  const doEquals = useCallback(() => {
    // 先把 acc/op 落到局部常量：TypeScript 不会把「属性」的收窄带进闭包，
    // 直接用 state.acc 写进 setHistory 的回调里会被判成 number | null。
    const { acc, op, display } = state;
    if (acc !== null && op !== null) {
      const value = Number(display);
      const result = compute(acc, value, op);
      setHistory((h) =>
        [`${format(acc)} ${op} ${format(value)} = ${format(result)}`, ...h].slice(0, 30),
      );
    }
    setState(equals);
  }, [state]);

  const KEYS: Key[] = [
    { label: 'AC', hint: 'Esc', variant: 'fn', action: () => INITIAL },
    { label: '±', variant: 'fn', action: negate },
    { label: '%', hint: '%', variant: 'fn', action: percent },
    { label: '÷', hint: '/', variant: 'op', action: (s) => applyOp(s, '÷') },

    { label: '7', action: (s) => inputDigit(s, '7') },
    { label: '8', action: (s) => inputDigit(s, '8') },
    { label: '9', action: (s) => inputDigit(s, '9') },
    { label: '×', hint: '*', variant: 'op', action: (s) => applyOp(s, '×') },

    { label: '4', action: (s) => inputDigit(s, '4') },
    { label: '5', action: (s) => inputDigit(s, '5') },
    { label: '6', action: (s) => inputDigit(s, '6') },
    { label: '−', hint: '-', variant: 'op', action: (s) => applyOp(s, '−') },

    { label: '1', action: (s) => inputDigit(s, '1') },
    { label: '2', action: (s) => inputDigit(s, '2') },
    { label: '3', action: (s) => inputDigit(s, '3') },
    { label: '+', hint: '+', variant: 'op', action: (s) => applyOp(s, '+') },

    { label: '0', wide: true, action: (s) => inputDigit(s, '0') },
    { label: '.', hint: '.', action: inputDot },
  ];

  // 键盘支持：只在窗口获得焦点时接管按键
  useEffect(() => {
    if (!isFocused) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const { key } = e;
      const handled = () => e.preventDefault();

      if (/^[0-9]$/.test(key)) {
        handled();
        pressKey((s) => inputDigit(s, key));
        return;
      }
      switch (key) {
        case '.':
        case ',':
          handled();
          pressKey(inputDot);
          break;
        case '+':
          handled();
          pressKey((s) => applyOp(s, '+'));
          break;
        case '-':
          handled();
          pressKey((s) => applyOp(s, '−'));
          break;
        case '*':
        case 'x':
          handled();
          pressKey((s) => applyOp(s, '×'));
          break;
        case '/':
          handled();
          pressKey((s) => applyOp(s, '÷'));
          break;
        case '%':
          handled();
          pressKey(percent);
          break;
        case 'Enter':
        case '=':
          handled();
          doEquals();
          break;
        case 'Escape':
        case 'c':
        case 'C':
          handled();
          clearAll();
          break;
        case 'Backspace':
          handled();
          pressKey(backspace);
          break;
        default:
          break;
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [clearAll, doEquals, isFocused, pressKey]);

  const expression = expressionOf(state);
  const isError = state.display === '错误';

  return (
    <div className="calc">
      <div className="calc__display" role="status" aria-live="polite">
        <div className="calc__expression">{expression || ' '}</div>
        <div className={`calc__value${isError ? ' calc__value--error' : ''}`} title={state.display}>
          {group(state.display)}
        </div>
      </div>

      <div className="calc__keypad">
        {KEYS.map((k) => (
          <Button
            key={String(k.label)}
            className={`calc__key${k.wide ? ' calc__key--wide' : ''}`}
            // 数字键是纯文字按钮，功能键是浅底，运算符用主色浅底 —— 全部交给 Semi
            theme={k.variant === undefined ? 'borderless' : 'light'}
            type={k.variant === 'op' ? 'primary' : 'tertiary'}
            size="large"
            title={k.hint ? `键盘 ${k.hint}` : undefined}
            onClick={() => pressKey(k.action)}
          >
            {k.label}
          </Button>
        ))}
        <Button
          className="calc__key"
          theme="solid"
          type="primary"
          size="large"
          title="键盘 Enter"
          onClick={doEquals}
        >
          =
        </Button>
      </div>

      <div className="calc__footer">
        <Button
          icon={<IconHistory />}
          theme="borderless"
          type="tertiary"
          size="small"
          onClick={() => setShowHistory((v) => !v)}
        >
          历史记录
        </Button>
        {history.length > 0 ? (
          <Button
            icon={<IconDelete />}
            theme="borderless"
            type="tertiary"
            size="small"
            onClick={() => setHistory([])}
            aria-label="清空历史记录"
          />
        ) : null}
        <Text size="small" type="tertiary" className="calc__hint">
          支持键盘输入
        </Text>
      </div>

      {showHistory ? (
        <div className="calc__history">
          {history.length === 0 ? (
            <Text size="small" type="tertiary">
              还没有计算记录
            </Text>
          ) : (
            history.map((item, i) => (
              <div className="calc__history-item" key={`${item}-${i}`}>
                {item}
              </div>
            ))
          )}
        </div>
      ) : null}
    </div>
  );
}
