import type { ComponentType } from 'react';
import { CalendarApp } from '@yimi/calendar';
import { CalculatorApp } from '@yimi/calculator';
import { useCurrentWindow } from '../wm/context';
import { AppId } from '../wm/types';
import { EditorApp } from '../apps/editor/EditorApp';
import { FilesApp } from '../apps/files/FilesApp';
import { MonitorApp } from '../apps/monitor/MonitorApp';
import { SettingsApp } from '../apps/settings/SettingsApp';
import { TerminalApp } from '../apps/terminal/TerminalApp';

/*
 * AppId → 应用组件。外壳在这里把具体应用注册给窗口层。
 *
 * 单独成文件是为了让 wm/reducer 这类纯逻辑模块永远不用碰 JSX。
 *
 * 依赖方向是「外壳 → 应用」单向的：窗口层不认识任何应用，它只消费
 * window/context.ts 声明的那个 context 端口，填表的动作发生在外壳
 * （见 Desktop.tsx 的 AppRegistryProvider）。若由窗口层反过来 import 这里，
 * window/ 就会反向依赖 apps/。
 *
 * 抽成工作区包的应用（现在是计算器，以后每个走这条路的应用同理）不认窗口层，
 * 它们要什么就从 props 要。外壳负责把「在这个窗口里」翻译成 props —— 也就是
 * 下面这些 adapter。这是 src/window/context.ts 那条依赖倒置的最小形态：
 * 消费方声明端口，外壳提供实现。
 */

/*
 * 必须是有名字的模块级组件，不能写成内联箭头函数：`[AppId.X]: () => …` 每次
 * 渲染都是新组件类型，React 会当成另一个组件把子树整个卸载重挂，计算器的历史
 * 记录会因此清零。具名声明还有一个好处 —— 它不会被 react-refresh 的
 * only-export-components 挑刺（不导出即非组件导出）。
 */
function CalculatorWindow() {
  const { isFocused } = useCurrentWindow();
  return <CalculatorApp isFocused={isFocused} />;
}

export const APP_COMPONENTS: Record<AppId, ComponentType> = {
  [AppId.Files]: FilesApp,
  [AppId.Terminal]: TerminalApp,
  [AppId.Editor]: EditorApp,
  [AppId.Settings]: SettingsApp,
  [AppId.Calculator]: CalculatorWindow,
  [AppId.Calendar]: CalendarApp,
  [AppId.Monitor]: MonitorApp,
};
