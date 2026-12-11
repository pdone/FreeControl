<script lang="ts">
  import { fly } from 'svelte/transition';
  import { dismissToast, toasts } from '../lib/store';
</script>

<div class="toast-layer" aria-live="polite" aria-atomic="false">
  {#each $toasts as toast (toast.id)}
    <button
      type="button"
      class="toast"
      class:error={toast.kind === 'error'}
      transition:fly={{ y: 12, duration: 160 }}
      on:click={() => dismissToast(toast.id)}
    >
      {toast.text}
    </button>
  {/each}
</div>

<style>
  .toast-layer {
    position: fixed;
    left: 50%;
    bottom: 64px;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    z-index: 400;
    pointer-events: none;
  }

  .toast {
    max-width: min(560px, calc(100vw - 64px));
    padding: 9px 14px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--panel-2);
    color: var(--text);
    font: inherit;
    font-size: 13px;
    line-height: 1.5;
    text-align: left;
    box-shadow: var(--shadow);
    pointer-events: auto;
    cursor: pointer;
  }

  .toast.error {
    border-color: color-mix(in srgb, var(--danger) 45%, var(--border));
    color: var(--danger);
  }
</style>
