<script lang="ts">
  import { api, type ParamDef } from './api';
  import AutomateButton from './AutomateButton.svelte';
  import { t } from './i18n/index.svelte';
  import { positionOf, showValue, valueAtPosition } from './paramFormat';
  import { report, store } from './store.svelte';

  /** The shared control: a name, a value in real units, and what it does on hover or focus. */
  let {
    def,
    track,
    label,
    compact = false,
    lowest,
  }: {
    def: ParamDef;
    track: number;
    label?: string;
    compact?: boolean;
    /** What the value is called at the bottom of its range, if that means something on its own. */
    lowest?: string;
  } = $props();

  const value = $derived.by(() => {
    const t = store.tracks.get(track);
    return t ? store.param(t, def.id) : def.default;
  });
  const stepped = $derived(def.options.length > 0);
  const automated = $derived.by(() => {
    const t = store.tracks.get(track);
    return t ? store.isAutomated(t, def.id) : false;
  });
  const hintId = $derived(`hint-${track}-${def.id}`);

  const shown = (v: number) => showValue(def, v, lowest);

  async function send(v: number) {
    try {
      store.applySong(await api.setParam(track, def.id, v));
    } catch (e) {
      report(e);
    }
  }
</script>

<div class="control" class:compact class:automated>
  <span class="action">
    <AutomateButton
      {track}
      setting={def.id}
      name={label ?? def.label}
      text={compact ? t.automateShort : t.automate}
      automatedText={compact ? t.automateShort : t.automated}
    />
  </span>
  <label>
    <span class="name">{label ?? def.label}</span>
    {#if stepped}
      <select
        value={Math.round(value)}
        disabled={automated}
        aria-describedby={hintId}
        onchange={(e) => send(Number((e.target as HTMLSelectElement).value))}
      >
        {#each def.options as option, i (option)}
          <option value={def.min + i}>{option}</option>
        {/each}
      </select>
    {:else}
      <input
        type="range"
        min="0"
        max="1"
        step="0.001"
        value={positionOf(def, value)}
        disabled={automated}
        aria-valuetext={shown(value)}
        aria-describedby={hintId}
        onpointerdown={() => api.beginGesture()}
        onpointerup={() => api.endGesture()}
        onpointercancel={() => api.endGesture()}
        oninput={(e) => send(valueAtPosition(def, Number((e.target as HTMLInputElement).value)))}
        ondblclick={() => send(def.default)}
      />
      <output>{shown(value)}</output>
    {/if}
  </label>
  <span class="hint" id={hintId} role="tooltip">
    {def.description} ({def.term}){automated ? t.laneDecides : ''}
  </span>
</div>

<style>
  .control {
    position: relative;
    display: block;
  }

  label {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 2px 6px;
    align-items: center;
  }

  .name {
    grid-column: 1 / -1;
    font-size: 13px;
  }

  input[type='range'] {
    width: 100%;
    min-width: 0;
    min-height: 24px;
    padding: 0;
    accent-color: var(--accent);
    background: none;
    border: none;
  }

  output {
    min-width: 62px;
    text-align: right;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }

  .action {
    position: absolute;
    z-index: 1;
    top: 0;
    right: 0;
  }

  /* Room beside a long name, which wraps rather than running under the button. */
  .name {
    padding-right: 64px;
  }

  .automated .name {
    padding-right: 84px;
  }

  .automated input[type='range'] {
    opacity: 1;
  }

  .compact {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .compact label {
    flex: 1;
    min-width: 0;
  }

  .compact .action {
    position: static;
    order: 1;
  }

  .compact .name {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .compact output {
    min-width: 54px;
  }

  .hint {
    display: none;
    /* It covers whatever is below it, which must stay clickable. */
    pointer-events: none;
    position: absolute;
    z-index: 10;
    top: 100%;
    left: 0;
    width: max(220px, 100%);
    padding: 6px 8px;
    font-size: 12px;
    color: var(--text);
    background: var(--panel-raised);
    border: 1px solid var(--line);
    border-radius: 4px;
  }

  .control:hover .hint,
  .control:focus-within .hint {
    display: block;
  }
</style>
