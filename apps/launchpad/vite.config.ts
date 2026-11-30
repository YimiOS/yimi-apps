import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// Launchpad 的 dev server 与其他 Shell 应用错开
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1425,
    strictPort: true,
    host: false,
  },
  build: {
    target: 'safari13',
  },
})
