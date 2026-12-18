import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Tauri expects a fixed dev server port and ignores Vite's clearScreen.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // 构建期调试标记：Tauri CLI 在 `tauri dev` / `tauri build --debug` 时为前后端命令设置
  // TAURI_ENV_DEBUG=true（发布构建不设）。`tauri build --debug` 走生产模式 Vite 构建，
  // import.meta.env.DEV 为 false，故由这里把构建档位带进界面（品牌行 dev 标识用）。
  define: {
    __APP_DEBUG__: JSON.stringify(process.env.TAURI_ENV_DEBUG === 'true'),
  },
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
  optimizeDeps: { entries: ['index.html', 'controller.html', 'test-harness.html'] },
  build: {
    target: 'esnext',
    rollupOptions: {
      input: {
        main: 'index.html',
        controller: 'controller.html',
      },
    },
    // Tauri 从本地 tauri:// 读取资源，没有网络传输，500 kB 这个 Web 场景的默认阈值对桌面端
    // 没有参考意义：当前单 chunk ≈ 587 kB（gzip 168 kB），且内容（Svelte 运行时、按需 lucide
    // 图标、i18n、scrcpy 参数表）几乎全是首屏必需。拆包只会增加本地请求次数，收益为负。
    chunkSizeWarningLimit: 800,
  },
});
