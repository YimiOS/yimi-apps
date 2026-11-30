/*
 * 计算器应用的公开面。
 *
 * 只导出组件与其 props 类型 —— 计算器没有需要外泄的状态、store 或工具函数，
 * 内部那些纯函数（compute / format / group 与各按键 action）都锁在
 * CalculatorApp.tsx 里，属于实现细节。
 */
export { CalculatorApp } from './CalculatorApp';
export type { CalculatorAppProps } from './CalculatorApp';
