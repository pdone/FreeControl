<script lang="ts">
  // 分区工具弹窗的共享外壳：overlay / backdrop / 面板 / 头部 / 关闭键。
  // 体区、说明行与底栏由调用方作为默认插槽提供 —— 它们各自的类名、事件与滚动结构不同。
  import { createEventDispatcher } from 'svelte';
  import { fade } from 'svelte/transition';
  import { DIALOG_FADE, DIALOG_SCALE, dialogScale } from '../lib/motion';
  import { backdropClose } from '../lib/backdrop';
  import { portal } from '../lib/portal';
  import { snapY } from '../lib/snapY';
  import { X } from 'lucide-svelte';

  export let overlayClass = '';
  export let modalClass = '';
  export let headClass = '';
  export let titleClass = '';
  export let titleId: string | null = null;
  export let actionsClass = '';
  export let ariaLabel: string | null = null;
  export let labelledBy: string | null = null;
  export let expanded = false;
  export let dragging = false;
  export let portalToLayer = true;
  export let closeLabel: string;
  export let closeButtonClass = '';
  export let closeButton: HTMLButtonElement | null = null;

  const dispatch = createEventDispatcher<{ close: void }>();
  function close(): void {
    dispatch('close');
  }
</script>

<div
  class="overlay show {overlayClass}"
  class:is-dragging={dragging}
  use:portal={portalToLayer}
  transition:fade={DIALOG_FADE}
>
  <div class="overlay-backdrop" role="presentation" use:backdropClose={close} />

  <div
    class="modal {modalClass} shell-sectioned"
    class:expanded
    role="dialog"
    aria-modal="true"
    aria-label={ariaLabel ?? undefined}
    aria-labelledby={labelledBy ?? undefined}
    use:snapY
    transition:dialogScale={DIALOG_SCALE}
  >
    <header class="{headClass} shell-head" data-tauri-drag-region="deep">
      <span class={titleClass} id={titleId ?? undefined}>
        <slot name="title" />
      </span>

      {#if actionsClass}
        <span class={actionsClass}>
          <slot name="actions" />
          <button
            bind:this={closeButton}
            class="{closeButtonClass} shell-icon-btn"
            type="button"
            aria-label={closeLabel}
            on:click={close}
          >
            <X />
          </button>
        </span>
      {:else}
        <button
          bind:this={closeButton}
          class="{closeButtonClass} shell-icon-btn"
          type="button"
          aria-label={closeLabel}
          on:click={close}
        >
          <X />
        </button>
      {/if}
    </header>

    <slot />
  </div>

  <slot name="overlay" />
</div>
