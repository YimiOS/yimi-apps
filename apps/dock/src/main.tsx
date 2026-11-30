/*
 * React 19 适配器必须最先求值；Semi 的 popup 组件依赖它。
 */
import '@douyinfe/semi-ui/react19-adapter'

import zh_CN from '@douyinfe/semi-ui/lib/es/locale/source/zh_CN'
import { ConfigProvider } from '@douyinfe/semi-ui'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'

import { App } from './App'
import { DockMenu } from './DockMenu'
import './styles.css'

document.body.setAttribute('theme-mode', 'dark')

// WebKit 在 layer-shell 上打开原生右键菜单会尝试创建 xdg_popup，导致协议错误；
// Dock 自己的菜单由 Rust/Semi 绘制，所以全局屏蔽原生菜单。
document.addEventListener('contextmenu', (event) => event.preventDefault(), {
  capture: true,
})

const isMenu = new URLSearchParams(window.location.search).has('menu')

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ConfigProvider locale={zh_CN}>
      {isMenu ? <DockMenu /> : <App />}
    </ConfigProvider>
  </StrictMode>,
)
