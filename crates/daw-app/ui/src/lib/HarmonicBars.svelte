<script lang="ts">
  import { api } from './api';
  import AutomateButton from './AutomateButton.svelte';
  import { t } from './i18n/index.svelte';
  import { positionOf, showValue, valueAtPosition } from './paramFormat';
  import { report, store } from './store.svelte';

  /** The 16 harmonics as bars. Drag across them to draw a shape. Each is a real slider for the
   *  keyboard and for screen readers, and the one last touched is named below, with its Automate. */
  let { track }: { track: number } = $props();

  const COUNT = 16;
  const ids = Array.from({ length: COUNT }, (_, i) => `synth/harmonic.${String(i + 1).padStart(2, '0')}`);

  let area = $state<HTMLElement>();
  let touched = $state(0);
  let drawing = false;

  const owner = $derived(store.tracks.get(track));
  const defs = $derived(ids.map((id) => store.paramDefs.find((d) => d.id === id)));
  const touchedDef = $derived(defs[touched]);

  function valueOf(i: number): number {
    const def = defs[i];
    return owner && def ? store.param(owner, def.id) : 0;
  }

  // Moves come faster than settings can make the trip, so only the latest for each bar waits.
  const waiting = new Map<number, number>();
  let sending = false;

  async function send(i: number, value: number) {
    waiting.set(i, value);
    if (sending) return;
    sending = true;
    try {
      while (waiting.size > 0) {
        const [next, wanted] = waiting.entries().next().value as [number, number];
        waiting.delete(next);
        store.applySong(await api.setParam(track, ids[next], wanted));
      }
    } catch (e) {
      report(e);
    } finally {
      sending = false;
    }
  }

  function barAt(event: PointerEvent): { i: number; value: number } | null {
    if (!area) return null;
    const box = area.getBoundingClientRect();
    const i = Math.floor(((event.clientX - box.left) / box.width) * COUNT);
    const def = defs[Math.max(0, Math.min(COUNT - 1, i))];
    if (!def) return null;
    const position = 1 - (event.clientY - box.top) / box.height;
    return { i: Math.max(0, Math.min(COUNT - 1, i)), value: valueAtPosition(def, position) };
  }

  function apply(event: PointerEvent) {
    const hit = barAt(event);
    if (!hit) return;
    touched = hit.i;
    if (owner && !store.isAutomated(owner, ids[hit.i])) send(hit.i, hit.value);
  }

  function pointerDown(event: PointerEvent) {
    if (event.button !== 0) return;
    area?.setPointerCapture(event.pointerId);
    drawing = true;
    api.beginGesture();
    apply(event);
  }

  function pointerMove(event: PointerEvent) {
    if (drawing) apply(event);
  }

  function pointerUp() {
    if (!drawing) return;
    drawing = false;
    api.endGesture();
  }
</script>

<div
  class="bars"
  bind:this={area}
  role="group"
  aria-label={t.harmonicLevels}
  onpointerdown={pointerDown}
  onpointermove={pointerMove}
  onpointerup={pointerUp}
  onpointercancel={pointerUp}
>
  {#each ids as id, i (id)}
    {@const def = defs[i]}
    <div class="bar" class:touched={touched === i}>
      {#if def}
        <div class="fill" style:height={`${positionOf(def, valueOf(i)) * 100}%`}></div>
        <input
          type="range"
          min="0"
          max="1"
          step="0.01"
          value={positionOf(def, valueOf(i))}
          disabled={owner ? store.isAutomated(owner, id) : false}
          aria-label={`${def.label}. ${def.description}`}
          aria-valuetext={showValue(def, valueOf(i))}
          onfocus={() => (touched = i)}
          oninput={(e) => send(i, valueAtPosition(def, Number((e.target as HTMLInputElement).value)))}
        />
      {/if}
      <span class="number" aria-hidden="true">{i + 1}</span>
    </div>
  {/each}
</div>
{#if touchedDef}
  <p class="named">
    <span>{touchedDef.label}: {showValue(touchedDef, valueOf(touched))}</span>
    <AutomateButton {track} setting={touchedDef.id} name={touchedDef.label} />
  </p>
{/if}

<style>
  .bars {
    display: grid;
    grid-template-columns: repeat(16, 1fr);
    gap: 2px;
    height: 110px;
    touch-action: none;
    cursor: ns-resize;
  }

  .bar {
    position: relative;
    min-width: 0;
    background: var(--row-out-of-key);
    border: 1px solid var(--line);
    border-radius: 2px;
    overflow: hidden;
  }

  .fill {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    background: var(--accent);
  }

  .touched {
    border-color: var(--text);
  }

  /* There for the keyboard and screen readers: the mouse draws on the whole row of bars. */
  input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    pointer-events: none;
  }

  .bar:focus-within {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }

  .number {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 1px;
    text-align: center;
    font-size: 10px;
    color: var(--text);
    text-shadow: 0 0 2px var(--panel), 0 0 2px var(--panel);
    pointer-events: none;
  }

  .named {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: 0;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
</style>
