import '@douyinfe/semi-ui/react19-adapter'

import zh_CN from '@douyinfe/semi-ui/lib/es/locale/source/zh_CN'
import { ConfigProvider } from '@douyinfe/semi-ui'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'

import { App } from './App'
import './styles.css'

document.body.setAttribute('theme-mode', 'dark')

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ConfigProvider locale={zh_CN}>
      <App />
    </ConfigProvider>
  </StrictMode>,
)
