import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// Dock 的 dev server 与面板 (1421)、原型 (1420) 错开
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1422,
    strictPort: true,
    host: false,
  },
  build: {
    target: 'safari13',
  },
})
