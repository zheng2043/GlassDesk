import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  // 字体单独放一个文件：界面的安全规则不让用写在代码里的字体
  build: { target: 'chrome111', assetsInlineLimit: (file) => (file.endsWith('.woff2') ? false : undefined) },
  test: { include: ['src/**/*.test.ts'] },
})
