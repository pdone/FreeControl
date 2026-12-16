<script lang="ts">
  import { defaults, defaultsErrors, config, scheduleSave } from '../lib/store';
  import { t } from '../lib/i18n';
  import { PARAM_GROUPS, refKey } from '../lib/params';
  import { openExternalLink } from '../lib/api';
  import { errorTextOf } from '../lib/message';
  import ParamField from './ParamField.svelte';
  import { ExternalLink } from 'lucide-svelte';

  export let groupKey: string;
  $: group = PARAM_GROUPS.find((g) => g.key === groupKey);

  // 「控制」页卡片网格下方的外链入口（spec parameter-configuration「控制页的 scrcpy 快捷键文档入口」）。
  let linkError: unknown = null;
  $: linkErrorText = linkError ? errorTextOf(linkError, $t) : '';

  async function openShortcuts(): Promise<void> {
    linkError = null;
    try {
      await openExternalLink('shortcuts');
    } catch (e) {
      linkError = e;
    }
  }

  // 本地克隆该组的默认参数用于绑定；变更后写回 config.defaults 并去抖落盘。
  type GroupValues = Record<string, unknown>;
  type GroupMap = Record<string, GroupValues>;

  let vals: GroupValues = {};
  $: {
    const d = $defaults as unknown as GroupMap;
    if (d && d[groupKey]) vals = { ...d[groupKey] };
  }

  function update(key: string, v: unknown) {
    vals = { ...vals, [key]: v };
    config.update((c) => {
      if (!c) return c;
      const cur = (c.defaults as unknown as GroupMap) ?? {};
      const nextDefaults = { ...cur, [groupKey]: { ...vals } } as unknown as typeof c.defaults;
      return { ...c, defaults: nextDefaults };
    });
    scheduleSave();
  }
</script>

{#if group}
  <div class="sec-head">
    <h2>{$t(group.titleKey)}</h2>
    <p>{$t(group.subtitleKey)}</p>
  </div>
  <div class="grid">
    {#each group.cards as card}
      {#if !card.showWhen || card.showWhen(vals)}
        <div class="card" class:col2={card.span2}>
          <h3>{$t(card.titleKey)}</h3>
          {#each card.fields as f}
            {#if !f.showWhen || f.showWhen(vals)}
              <ParamField
                field={f}
                value={vals[f.key]}
                error={$defaultsErrors[refKey(groupKey, f.key)] ?? null}
                on:change={(e) => update(f.key, e.detail)}
              />
            {/if}
          {/each}
        </div>
      {/if}
    {/each}
  </div>
  {#if groupKey === 'control'}
    <div class="doc-footer">
      <button class="doc-link" type="button" on:click={openShortcuts}>
        <ExternalLink size={12} />
        <span>{$t('param.control.shortcuts.link')}</span>
      </button>
      {#if linkErrorText}<span class="doc-link-error">{linkErrorText}</span>{/if}
    </div>
  {/if}
{/if}

<style>
  .doc-footer {
    margin-top: 12px;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .doc-link {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-dim);
    font-size: 12.5px;
    cursor: pointer;
  }
  .doc-link:hover {
    color: var(--accent-text);
    text-decoration: underline;
  }
  .doc-link :global(svg) {
    transform: translateY(-0.5px);
  }
  .doc-link-error {
    color: var(--danger);
    font-size: 12px;
  }
</style>
