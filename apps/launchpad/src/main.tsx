import zhConfig from 'tdesign-react/es/locale/zh_CN'
import { ConfigProvider } from 'tdesign-react'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'

import 'tdesign-react/es/style/index.css'

import { App } from './App'
import './styles.css'

document.documentElement.setAttribute('theme-mode', 'dark')

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ConfigProvider globalConfig={zhConfig}>
      <App />
    </ConfigProvider>
  </StrictMode>,
)
