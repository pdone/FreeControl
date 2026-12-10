<script context="module" lang="ts">
  let seq = 0;
</script>

<script lang="ts">
  // 「锁定时机」单值下拉：视觉与展开/收起规则沿用参数下拉的 `.sel` 一组类，
  // 只承载一个取值，不引入方向箭头或参数模型（不改 `DeviceSortSelect` 的设备语义）。
  import { createEventDispatcher, tick } from 'svelte';
  import { ChevronDown } from 'lucide-svelte';
  import type { LockAfter } from '../lib/types';

  type LockOption = { value: LockAfter; label: string };

  export let value: LockAfter;
  export let options: LockOption[];
  export let label: string;
  export let disabled = false;

  const dispatch = createEventDispatcher<{ change: LockAfter }>();

  const uid = `lock-after-${++seq}`;
  const listId = `${uid}-list`;
  const GAP = 4;
  const M = 8;

  let open = false;
  let placed = false;
  let up = false;
  let maxHeight: number | null = null;
  let active = 0;
  let root: HTMLDivElement;
  let trigger: HTMLButtonElement;
  let list: HTMLDivElement | null = null;

  $: selected = options.findIndex((o) => o.value === value);
  $: current = selected >= 0 ? options[selected] : null;
  $: currentText = current?.label ?? '';
  $: if (disabled && open) close();

  function portRect(): { top: number; bottom: number } {
    let el: HTMLElement | null = root?.parentElement ?? null;
    while (el) {
      const oy = getComputedStyle(el).overflowY;
      if (oy !== 'visible') {
        const r = el.getBoundingClientRect();
        return { top: r.top, bottom: r.bottom };
      }
      el = el.parentElement;
    }
    return { top: 0, bottom: innerHeight };
  }

  function place(): void {
    if (!root || !list) return;
    const r = root.getBoundingClientRect();
    const port = portRect();
    const natural = list.scrollHeight;
    const below = port.bottom - r.bottom - GAP - M;
    const above = r.top - port.top - GAP - M;
    up = below < Math.min(natural, 160) && above > below;
    const available = up ? above : below;
    maxHeight = natural > available ? Math.min(natural, Math.max(76, available)) : null;
  }

  function reveal(): void {
    if (!list) return;
    const el = list.children[active] as HTMLElement | undefined;
    if (!el) return;
    const top = el.offsetTop;
    const bottom = top + el.offsetHeight;
    if (top < list.scrollTop) list.scrollTop = top;
    else if (bottom > list.scrollTop + list.clientHeight) {
      list.scrollTop = bottom - list.clientHeight;
    }
  }

  function close(restoreFocus = false): void {
    if (!open) return;
    open = false;
    placed = false;
    if (restoreFocus && trigger) trigger.focus();
  }

  async function openList(dir: 1 | -1 = 1): Promise<void> {
    if (open || disabled || !options.length) return;
    active = selected >= 0 ? selected : dir === 1 ? 0 : options.length - 1;
    open = true;
    placed = false;
    await tick();
    place();
    placed = true;
    reveal();
  }

  function choose(i: number): void {
    const opt = options[i];
    if (!opt) {
      close(true);
      return;
    }
    if (opt.value !== value) dispatch('change', opt.value);
    close(true);
  }

  function move(delta: number): void {
    if (!options.length) return;
    active = (active + delta + options.length) % options.length;
    reveal();
  }

  async function onKey(e: KeyboardEvent): Promise<void> {
    const k = e.key;
    if (disabled) return;
    if (!open) {
      if (
        k === 'Enter' ||
        k === ' ' ||
        k === 'ArrowDown' ||
        k === 'ArrowUp' ||
        k === 'Home' ||
        k === 'End'
      ) {
        e.preventDefault();
        e.stopPropagation();
        await openList(k === 'ArrowUp' || k === 'End' ? -1 : 1);
      }
      return;
    }
    switch (k) {
      case 'ArrowDown':
        e.preventDefault();
        move(1);
        break;
      case 'ArrowUp':
        e.preventDefault();
        move(-1);
        break;
      case 'Home':
        e.preventDefault();
        active = 0;
        reveal();
        break;
      case 'End':
        e.preventDefault();
        active = options.length - 1;
        reveal();
        break;
      case 'Enter':
      case ' ':
        e.preventDefault();
        choose(active);
        break;
      case 'Escape':
        e.preventDefault();
        close(true);
        break;
      case 'Tab':
        close();
        break;
    }
  }

  function onTriggerBlur(e: FocusEvent): void {
    if (open && !root.contains(e.relatedTarget as Node | null)) close();
  }

  function onDocPointer(e: PointerEvent): void {
    if (open && root && !root.contains(e.target as Node)) close();
  }
</script>

<svelte:document on:pointerdown={onDocPointer} />

<div class="sel lock-after" bind:this={root}>
  <button
    class="sel-trigger"
    bind:this={trigger}
    type="button"
    role="combobox"
    aria-label={`${label}: ${currentText}`}
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls={listId}
    aria-activedescendant={open ? `${uid}-opt-${active}` : undefined}
    {disabled}
    on:click={() => (open ? close(true) : openList())}
    on:keydown={onKey}
    on:blur={onTriggerBlur}
  >
    <span class="sel-text">{currentText}</span>
    <ChevronDown />
  </button>
  {#if open}
    <div
      class="sel-list"
      class:on={placed}
      class:up={up}
      id={listId}
      role="listbox"
      aria-label={label}
      style:max-height={maxHeight === null ? undefined : `${maxHeight}px`}
      bind:this={list}
    >
      {#each options as opt, i (opt.value)}
        <button
          type="button"
          class="sel-opt"
          class:active={i === active}
          id={`${uid}-opt-${i}`}
          role="option"
          aria-selected={opt.value === value}
          tabindex="-1"
          on:mousedown|preventDefault
          on:mouseenter={() => (active = i)}
          on:click={() => choose(i)}
        >
          {opt.label}
        </button>
      {/each}
    </div>
  {/if}
</div>
