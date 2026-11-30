import { createContext, useContext } from 'react';
import type { ComponentType } from 'react';
import type { AppId } from '../wm/types';

/*
 * 窗口层向应用层声明的「端口」：AppId → 组件。
 *
 * 这里刻意只有类型和一个空的默认值 —— 具体注册表由外壳（desktop/）在运行时
 * 填进来。窗口层因此不必知道究竟存在哪些应用，`window/ → apps/` 这条反向依赖
 * 就不会再长回来。
 *
 * 用 context 而不是 prop：WindowFrame 挂了 memo，它的 arePropsEqual 只比较
 * model / isFocused / columnMaximized / rect 四个标量。把注册表当 prop 传会被
 * 比较器静默忽略 —— 这里恰好安全（注册表是模块级常量，引用永不变化），但会给
 * 后人埋雷。context 直接绕开比较器。
 */
export type AppRegistry = Partial<Record<AppId, ComponentType>>;

export const AppRegistryContext = createContext<AppRegistry>({});

/** 取某个应用的组件；未注册时返回 undefined，调用方需自行守卫 */
export function useAppComponent(id: AppId): ComponentType | undefined {
  return useContext(AppRegistryContext)[id];
}
