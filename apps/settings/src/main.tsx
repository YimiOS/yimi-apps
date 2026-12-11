import zhConfig from 'tdesign-react/es/locale/zh_CN'
import { ConfigProvider } from 'tdesign-react'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'

import 'tdesign-react/es/style/index.css'

import { App } from './App'
import './styles.css'

const savedTheme = localStorage.getItem('yimi.settings.theme')
const useDarkTheme = savedTheme === 'dark' || (
  savedTheme !== 'light' && window.matchMedia('(prefers-color-scheme: dark)').matches
)
document.documentElement.setAttribute('theme-mode', useDarkTheme ? 'dark' : 'light')

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ConfigProvider globalConfig={zhConfig}>
      <App />
    </ConfigProvider>
  </StrictMode>,
)
