/*
 * React 19 适配器必须是最先被求值的导入。
 * React 19 移除了 ReactDOM.render 与 ReactDOM.findDOMNode，Semi 的
 * Modal/Toast/Notification 以及 Tooltip/Popover/Dropdown 依赖它们；
 * 这个适配器把 createRoot 注入给 Semi。顺序错了会在控制台报
 * "createRoot is not available"。
 */
import '@douyinfe/semi-ui/react19-adapter';

import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import './index.css';
import App from './App.tsx';
import { applyReduceMotion, readReduceMotion } from './theme/motion';

// 在首帧之前套用「减少动效」，避免外壳先播一遍动画再降级
applyReduceMotion(readReduceMotion());

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
