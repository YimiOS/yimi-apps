import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// 顶栏的 dev server 与原型 (1420) 错开，避免同时开发时抢端口
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1421,
    strictPort: true,
    host: false,
  },
  build: {
    // Linux WebKitGTK 的下限；与 Tauri 的 WebKitGTK 4.1 对齐
    target: 'safari13',
  },
})
