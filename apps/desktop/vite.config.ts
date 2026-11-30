import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// Tauri 只在移动端调试时设置这个；桌面端为 undefined
const host = process.env.TAURI_DEV_HOST

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],

  // 不要让 vite 清屏——Tauri 打印的 Rust 编译错误会被擦掉
  clearScreen: false,

  server: {
    // 必须与 tauri.conf.json 的 build.devUrl 一致
    port: 1420,
    // 端口被占用时直接失败，而不是悄悄换一个端口让 Tauri 连到别处
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
    watch: {
      // cargo 写 src-tauri/target 会触发 HMR，进而又触发重新构建，形成死循环
      ignored: ['**/src-tauri/**'],
    },
  },

  // 只有带这些前缀的环境变量才会经 import.meta.env 暴露给源码
  envPrefix: ['VITE_', 'TAURI_ENV_*'],

  build: {
    // Windows 上 webview 是 WebView2（Chromium），Linux/macOS 上是 WebKit。
    // 这是个下限而非上限：给得低只是多转译一点。
    target: process.env.TAURI_ENV_PLATFORM === 'windows' ? 'chrome105' : 'safari13',
    minify: !process.env.TAURI_ENV_DEBUG,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },

  // 刻意不设 base，保持默认 '/'。
  // Wallpaper.css 用 url('/wallpapers/bled-dusk.jpg') 这种根绝对路径引用 public/
  // 资源，一旦把 base 改成 './'，这类引用就不再被重写，会指到错误的位置。
})
