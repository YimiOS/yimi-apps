/*
 * 顶栏两个弹层是互斥的，用一个联合类型表达比两个 boolean 更难写错。
 * 单独放 .ts 文件，避免同文件「既导出组件又导出类型」触发
 * react-refresh/only-export-components。
 */
export type TrayPanel = 'quick' | 'calendar' | null;
