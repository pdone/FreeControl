/**
 * 弹窗垂直落位取整。
 *
 * 分区壳的高度常带 0.5px（行高取整），在视口里居中后顶边落在 x.5 / x.75 这类分数位置。
 * 入场缩放结束、`transform` 被移除时，文字会在分数位置重新栅格化并向整像素取整，
 * 表现为打开后标题与控件上跳约 1px；顶边本来就落在整像素的弹窗没有这个现象。
 * 这里用 `position: relative` 的整数补偿把顶边落到整像素：只挪绘制位置 ≤0.5px，
 * 不改尺寸、不残留 transform。窗口尺寸变化或内容高度变化时重算。
 */
export function snapY(node: HTMLElement): { destroy(): void } {
  const fit = (): void => {
    node.style.top = '';
    const rect = node.getBoundingClientRect();
    const transform = getComputedStyle(node).transform;
    const scale = transform === 'none' ? 1 : new DOMMatrixReadOnly(transform).a;
    // 还原未被缩放影响的布局高度与顶边；transform 只围绕中心缩放。
    const height = rect.height / scale;
    const naturalTop = rect.top + rect.height / 2 - height / 2;
    const delta = Math.round(naturalTop) - naturalTop;
    node.style.top = Math.abs(delta) < 0.01 ? '' : `${+delta.toFixed(3)}px`;
  };
  // 等同一轮挂载里的动作（尤其是把遮罩搬到 .modal-layer 的 portal）完成后再量，
  // 否则量到的是搬动前的静态位置；微任务仍在首帧绘制前。
  queueMicrotask(fit);
  const observer = new ResizeObserver(fit);
  observer.observe(node);
  const onResize = (): void => fit();
  window.addEventListener('resize', onResize);
  return {
    destroy(): void {
      observer.disconnect();
      window.removeEventListener('resize', onResize);
    },
  };
}
