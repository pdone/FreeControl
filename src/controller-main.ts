import './app.css';
import ControllerWindow from './components/ControllerWindow.svelte';
import { initFontStacks } from './lib/fonts';
import { initLanguage } from './lib/i18n';
import { applyUiScaleFromCache } from './lib/scale';

// 控制器窗口只加载外观初始化与按钮面板，不挂载应用外壳、侧边栏与完整 store。
initLanguage();
initFontStacks();
void applyUiScaleFromCache();

new ControllerWindow({
  target: document.getElementById('app')!,
});
