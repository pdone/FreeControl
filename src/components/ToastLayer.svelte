<script lang="ts">
  import { fly } from 'svelte/transition';
  import { dismissToast, pauseToast, resumeToast, toasts } from '../lib/store';
</script>

<div class="toast-layer" aria-live="polite" aria-atomic="false">
  {#each $toasts as toast (toast.id)}
    <button
      type="button"
      class="toast app-toast"
      class:error={toast.kind === 'error'}
      transition:fly={{ y: 12, duration: 160 }}
      on:click={() => dismissToast(toast.id)}
      on:mouseenter={() => pauseToast(toast.id)}
      on:mouseleave={() => resumeToast(toast.id)}
      on:focusin={() => pauseToast(toast.id)}
      on:focusout={() => resumeToast(toast.id)}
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
    text-align: left;
    pointer-events: auto;
    cursor: pointer;
  }
</style>
