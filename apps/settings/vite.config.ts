import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// Settings 的 dev server 与原型 (1420)、顶栏 (1421)、Dock (1422)、Launcher (1423) 错开
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1424,
    strictPort: true,
    host: false,
  },
  build: {
    target: 'safari13',
  },
})
