import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Tauri expects a fixed dev server port and ignores Vite's clearScreen.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: false,
    // cargo 的构建产物落在项目根内（`src-tauri/target` 已有 12 GB / 5500 多个目录），
    // 而 Vite 默认只忽略 `.git` / `node_modules` / `test-results`，于是每次启动都要把它
    // 递归遍历一遍去注册文件监听。首个请求（正是 Tauri 打开窗口时发的那一次）会被拖住
    // 数秒，表现为先白屏再出页面 —— 只排除构建产物，Rust 源码仍在监听范围内。
    watch: { ignored: ['**/src-tauri/target/**', '**/tmp/**'] },
  },
  // 默认的 `**/*.html` 会把 tmp/ 下的 Edge profile 快照和 src-tauri/target 里的
  // codegen 产物也当成入口扫描：它们引用的 Edge bundle 含 glob 动态 import
  // （`import(\`./json/i18n-ec/${t}/strings.json\`)`），esbuild 解析不到就整体报错。
  // 只保留真正的应用入口；harness 页单独打开时缺的依赖会按需优化。
  optimizeDeps: { entries: ['index.html', 'test-harness.html'] },
  build: {
    target: 'esnext',
  },
});
