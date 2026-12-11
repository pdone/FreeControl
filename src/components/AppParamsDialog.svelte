<script lang="ts">
  // 应用参数弹窗（spec `app-launcher`「应用参数入口与弹窗」/ design D5）。
  //
  // 外壳复用设备参数弹窗：同样的三区结构，但没有启停开关与命令预览 ——
  // 应用参数只提供字段子集（虚拟显示器尺寸 / 密度 / 帧率 / 码率 / 编码 / 关闭保留内容），
  // 改动即写 `config.appParams`（去抖落盘），不重启会话。
  import { createEventDispatcher } from 'svelte';
  import {
    appParams,
    defaults,
    resetAppParams,
    setAppParamValue,
    setAppParamsEnabled,
  } from '../lib/store';
  import { validateOverrideValues, type ValidationMessage } from '../lib/validate';
  import { fieldOf, refKey, type FieldRef, type ParamField as Field } from '../lib/params';
  import { t, type MessageKey } from '../lib/i18n';
  import { tip } from '../lib/tooltip';
  import DialogShell from './DialogShell.svelte';
  import DialogToast from './DialogToast.svelte';
  import ParamField from './ParamField.svelte';
  import HelpTip from './HelpTip.svelte';
  import { Maximize2, Minimize2, SlidersHorizontal, RotateCcw } from 'lucide-svelte';

  export let packageName: string;
  export let appName: string;

  const dispatch = createEventDispatcher<{ close: void }>();
  let expanded = false;
  type ToastItem = { id: number; kind: 'success'; text: string; refresh: number };
  let toasts: ToastItem[] = [];
  let toastSeq = 0;

  function dismissToast(id: number): void {
    toasts = toasts.filter((item) => item.id !== id);
  }
  /** 帮助面板向上展开（同设备参数弹窗：体区滚动，向下展开会被下缘裁掉）。 */
  let panelUp = false;

  /** 应用参数只提供这一组字段子集（spec `app-launcher`），分组名只是呈现层归类。 */
  const SECTIONS: { titleKey: MessageKey; fields: FieldRef[] }[] = [
    {
      titleKey: 'appParams.group.display',
      fields: [
        { group: 'source', key: 'newDisplayRes' },
        { group: 'source', key: 'newDisplayDpi' },
        { group: 'source', key: 'displayImePolicy' },
        { group: 'source', key: 'noVdDestroy' },
      ],
    },
    {
      titleKey: 'appParams.group.video',
      fields: [
        { group: 'video', key: 'maxFps' },
        { group: 'video', key: 'bitrate' },
        { group: 'video', key: 'videoCodec' },
      ],
    },
  ];

  /**
   * 应用参数里「留空」= 沿用设备 / 全局，而不是直接由 scrcpy 决定。
   * 显示组的两条提示沿用全局口径会误导，这里单独覆盖；其它字段由作用域说明兜底。
   */
  const HINT_OVERRIDES: Record<string, MessageKey> = {
    'source.newDisplayRes': 'appParams.newDisplayRes.hint',
    'source.newDisplayDpi': 'appParams.newDisplayDpi.hint',
  };

  $: entry = $appParams[packageName];
  $: values = (entry?.values as Record<string, unknown>) ?? {};
  $: enabled = entry?.enabled === true;
  $: errors = validateOverrideValues(values);
  $: defaultsMap = $defaults as unknown as Record<string, Record<string, unknown>>;
  $: empty = Object.keys(values).length === 0;

  interface FieldRow {
    ref: FieldRef;
    field: Field;
    value: unknown;
    error: ValidationMessage | null;
  }

  /**
   * 要渲染的字段行：字段定义 + 当前取值 + 校验错误。
   *
   * 取值在这里一次性解析成响应式列表（模板不再调用读 `values` 的函数）：Svelte 只跟踪
   * 表达式里直接出现的变量，函数体里的读取不会被记账，改完会回显旧值。
   */
  $: rows = SECTIONS.map((section) => ({
    titleKey: section.titleKey,
    fields: section.fields.flatMap((ref): FieldRow[] => {
      const raw = fieldOf(ref.group, ref.key) as Field | undefined;
      if (!raw) return [];
      const hintOverride = HINT_OVERRIDES[refKey(ref.group, ref.key)];
      const field = hintOverride ? { ...raw, hintKey: hintOverride } : raw;
      const group = (values as Record<string, Record<string, unknown>>)[ref.group];
      const value = group && ref.key in group ? group[ref.key] : defaultsMap[ref.group]?.[ref.key];
      return [
        {
          ref,
          field,
          value,
          error: errors[refKey(ref.group, ref.key)] ?? null,
        },
      ];
    }),
  }));

  function reset(): void {
    resetAppParams(packageName);
    const text = $t('appParams.resetDone');
    const existing = toasts.find((item) => item.text === text);
    if (existing) {
      toasts = toasts.map((item) =>
        item.id === existing.id ? { ...item, refresh: item.refresh + 1 } : item,
      );
      return;
    }
    toastSeq += 1;
    toasts = [...toasts, { id: toastSeq, kind: 'success' as const, text, refresh: 0 }].slice(-3);
  }

  function onToggleEnabled(e: Event): void {
    setAppParamsEnabled(packageName, (e.target as HTMLInputElement).checked);
  }

  // ── 帮助面板择向（同设备参数弹窗）──
  const PANEL_ROOM = 220;

  function trackPanelSpace(e: Event): void {
    const body = e.currentTarget as HTMLElement;
    const field = (e.target as HTMLElement | null)?.closest?.('.field') as HTMLElement | null;
    if (!field) return;
    panelUp =
      body.getBoundingClientRect().bottom - field.getBoundingClientRect().bottom < PANEL_ROOM;
  }

  function resetPanelSpace(): void {
    panelUp = false;
  }

  function close(): void {
    dispatch('close');
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape') close();
  }

</script>

<svelte:window on:keydown={onKeydown} />

<DialogShell
  overlayClass="dp-overlay ap-overlay"
  modalClass="dp-modal ap-modal shell-w720"
  headClass="dp-head"
  titleClass="dp-title"
  actionsClass="dp-actions"
  ariaLabel={$t('appParams.dialogAria', { name: appName, package: packageName })}
  expanded={expanded}
  portalToLayer={false}
  closeLabel={$t('about.close')}
  on:close={close}
>
  <svelte:fragment slot="title">
    <SlidersHorizontal />
    <span class="dp-title-text">{$t('appParams.title', { name: appName })}</span>
    <HelpTip
      title={$t('appParams.title', { name: appName })}
      label={$t('common.fieldHelp', { field: $t('appParams.title') })}
    >
      <span class="fhelp-p">{$t('appParams.scope')}</span>
    </HelpTip>
  </svelte:fragment>

  <svelte:fragment slot="actions">
    <label class="switch dp-switch" use:tip={$t('appParams.enableTip')}>
      <input type="checkbox" checked={enabled} on:change={onToggleEnabled} />
      <span class="slider"></span>
    </label>

    <span
      class="tip-host"
      use:tip={expanded ? $t('device.params.collapse') : $t('device.params.expand')}
    >
      <button
        class="shell-icon-btn"
        type="button"
        aria-label={expanded ? $t('device.params.collapse') : $t('device.params.expand')}
        aria-pressed={expanded}
        on:click={() => (expanded = !expanded)}
      >
        {#if expanded}<Minimize2 />{:else}<Maximize2 />{/if}
      </button>
    </span>
  </svelte:fragment>

    {#if !enabled && !empty}
      <div class="dp-note">{$t('appParams.disabledNote')}</div>
    {/if}

    <div
      class="dp-body shell-body"
      class:panel-up={panelUp}
      on:pointerover={trackPanelSpace}
      on:focusin={trackPanelSpace}
      on:pointerleave={resetPanelSpace}
      on:focusout={resetPanelSpace}
    >
      <div class="dp-grid" class:ov-off={!enabled}>
        {#each rows as section (section.titleKey)}
          <section class="dp-card">
            <h3>{$t(section.titleKey)}</h3>
            {#each section.fields as item (item.ref.group + '.' + item.ref.key)}
              <ParamField
                field={item.field}
                value={item.value}
                error={item.error}
                on:change={(e) =>
                  setAppParamValue(packageName, item.ref.group, item.ref.key, e.detail)}
              />
            {/each}
          </section>
        {/each}
      </div>
    </div>

    <footer class="dp-foot ap-foot shell-foot">
      <button
        class="btn ghost sm"
        type="button"
        use:tip={$t('appParams.resetTip')}
        on:click={reset}
      >
        <RotateCcw />
        {$t('appParams.reset')}
      </button>
    </footer>

    <DialogToast {toasts} onDismiss={dismissToast} />
</DialogShell>
