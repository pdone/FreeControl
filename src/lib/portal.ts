/**
 * 把模态遮罩搬到应用级模态层（`.modal-layer`）。
 *
 * 页面内的弹窗原来挂在 `.section` 里，而切页动画带 `transform: translateY(4px)`：
 * 动画期间它会成为 `position: fixed` 的包含块，动画结束移除变换时弹窗才回到视口居中，
 * 表现为打开后文本上移。搬到 `.app-layer` 内的常驻宿主后，fixed 始终相对视口。
 *
 * 节点不在这里摘除：关闭时 Svelte 先播完 outro，再按实际父节点卸载，动作随节点销毁。
 */
const TARGET = '.modal-layer';

export function portal(
  node: HTMLElement,
  enabled = true,
): { destroy(): void } {
  if (!enabled) return { destroy() {} };
  const host = document.querySelector<HTMLElement>(TARGET) ?? document.body;
  host.appendChild(node);
  return { destroy() {} };
}
