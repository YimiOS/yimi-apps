/*
 * React 19 适配器必须是最先被求值的导入。
 * Semi 的 Tooltip/Popover/Dropdown/Modal 依赖 ReactDOM.findDOMNode，
 * 适配器把 createRoot 注入给 Semi；顺序错了会报 createRoot 不可用。
 */
import '@douyinfe/semi-ui/react19-adapter'

import zh_CN from '@douyinfe/semi-ui/lib/es/locale/source/zh_CN'
import { ConfigProvider } from '@douyinfe/semi-ui'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'

import { App } from './App'
import './styles.css'
import './control.css'

// Semi 的暗色开关：token 定义在 body[theme-mode='dark'] 上
document.body.setAttribute('theme-mode', 'dark')

// layer-shell 上 WebKit 原生右键菜单会创建 xdg_popup；Panel 不使用原生菜单。
document.addEventListener('contextmenu', (event) => event.preventDefault(), {
  capture: true,
})

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ConfigProvider locale={zh_CN}>
      <App />
    </ConfigProvider>
  </StrictMode>,
)
