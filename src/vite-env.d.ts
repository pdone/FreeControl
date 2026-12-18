/// <reference types="svelte" />
/// <reference types="vite/client" />

/** 构建期调试标记：由 vite.config.ts 从 TAURI_ENV_DEBUG 注入（见 design D1）。 */
declare const __APP_DEBUG__: boolean;
