<script lang="ts">
  import { api, type ParamDef } from './api';
  import AutomationLane from './AutomationLane.svelte';
  import { GUTTER_WIDTH } from './geometry';
  import { showValue } from './paramFormat';
  import { DEFAULT_BARS, report, store, TICKS_PER_BAR } from './store.svelte';

  /** Every setting on the track that changes over the song, one lane each, all on the same bars. */
  const MIN_TICKS_PER_PIXEL = 0.5;
  const MAX_TICKS_PER_PIXEL = 200;
  /** Settings a kind of track makes no sound with aren't offered, as they could do nothing. */
  const SCOPE_NAMES = { Synth: 'Sound', Drum: 'Drum sounds', Mix: 'Mix' } as const;

  const track = $derived(store.currentTrack());
  const lanes = $derived(track?.automation ?? []);
  const groups = $derived.by(() => {
    if (!track) return [];
    const usable = (d: ParamDef) =>
      d.scope === 'Mix' || (track.kind === 'Drums' ? d.scope === 'Drum' : d.scope === 'Synth');
    const free = store.paramDefs.filter((d) => usable(d) && !track.automation.some((l) => l.setting === d.id));
    return (['Mix', 'Synth', 'Drum'] as const)
      .map((scope) => ({ name: SCOPE_NAMES[scope], defs: free.filter((d) => d.scope === scope) }))
      .filter((g) => g.defs.length > 0);
  });

  let width = $state(800);
  let startTick = $state(store.viewStart);
  let ticksPerPixel = $state(
    (Math.max(store.viewEnd - store.viewStart, TICKS_PER_BAR) || DEFAULT_BARS * TICKS_PER_BAR) / 800,
  );

  $effect(() => {
    store.viewStart = startTick;
    store.viewEnd = startTick + (width - GUTTER_WIDTH) * ticksPerPixel;
  });

  // While playing, the view turns the page when the playhead reaches its edge.
  $effect(() => {
    if (!store.transport?.playing) return;
    const playhead = store.transport.tick;
    const inView = (width - GUTTER_WIDTH) * ticksPerPixel;
    if (playhead < startTick || playhead >= startTick + inView) {
      startTick = Math.floor(playhead / TICKS_PER_BAR) * TICKS_PER_BAR;
    }
  });

  function wheel(event: WheelEvent) {
    event.preventDefault();
    if (event.ctrlKey) {
      const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
      const x = Math.max(0, event.clientX - box.left - GUTTER_WIDTH);
      const anchor = startTick + x * ticksPerPixel;
      const next = ticksPerPixel * Math.exp(event.deltaY * 0.002);
      ticksPerPixel = Math.max(MIN_TICKS_PER_PIXEL, Math.min(MAX_TICKS_PER_PIXEL, next));
      startTick = Math.max(0, anchor - x * ticksPerPixel);
    } else {
      const delta = event.deltaX !== 0 ? event.deltaX : event.deltaY;
      startTick = Math.max(0, startTick + delta * ticksPerPixel);
    }
  }

  async function addLane(event: Event) {
    const select = event.target as HTMLSelectElement;
    const setting = select.value;
    select.value = '';
    if (!setting || !track) return;
    try {
      store.applySong(await api.addLane(track.id, setting));
    } catch (e) {
      report(e);
    }
  }

  async function removeLane(setting: string) {
    if (!track) return;
    try {
      store.applySong(await api.removeLane(track.id, setting));
    } catch (e) {
      report(e);
    }
  }

  const defOf = (id: string) => store.paramDefs.find((d) => d.id === id);
  const nowOf = (def: ParamDef) => {
    if (!track) return '';
    const lowest = def.id === 'mix/eq.low_cut' ? 'Off' : undefined;
    return showValue(def, store.param(track, def.id), lowest);
  };
</script>

<div class="panel" role="region" aria-label={`Automation of ${track?.name ?? 'this track'}`} bind:clientWidth={width} onwheel={wheel}>
  {#if track}
    <header>
      <div>
        <h3>Changes over the song <span class="term">Automation</span></h3>
        <p>Click or drag in a lane to draw a change. Drag a point to move it. Right-click a point to delete it.</p>
      </div>
      <label>
        <span>Add a lane</span>
        <select onchange={addLane} value="">
          <option value="" disabled>Choose a setting…</option>
          {#each groups as group (group.name)}
            <optgroup label={group.name}>
              {#each group.defs as def (def.id)}
                <option value={def.id}>{def.label} ({def.term})</option>
              {/each}
            </optgroup>
          {/each}
        </select>
      </label>
    </header>

    {#if lanes.length === 0}
      <p class="empty">
        Nothing on this track changes over the song yet. Choose a setting above, or press Automate on any control.
      </p>
    {/if}

    <ul class="lanes">
      {#each lanes as lane (lane.setting)}
        {@const def = defOf(lane.setting)}
        {#if def}
          <li>
            <div class="title">
              <h4>{def.label} <span class="term">{def.term}</span></h4>
              <output aria-label={`${def.label} now`}>{lane.points.length ? nowOf(def) : 'Fixed'}</output>
              <button aria-label={`Remove the lane for ${def.label}`} onclick={() => removeLane(lane.setting)}>
                Remove lane
              </button>
            </div>
            <AutomationLane track={track.id} {lane} {def} {startTick} {ticksPerPixel} />
          </li>
        {/if}
      {/each}
    </ul>
  {/if}
</div>

<style>
  .panel {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    overflow-y: auto;
    background: var(--bg);
  }

  header {
    display: flex;
    align-items: flex-end;
    gap: 16px;
  }

  header > div {
    flex: 1;
    min-width: 0;
  }

  h3 {
    margin: 0;
    font-size: 14px;
  }

  h4 {
    flex: 1;
    margin: 0;
    font-size: 13px;
  }

  .term {
    font-weight: 400;
    font-size: 12px;
    color: var(--text-muted);
  }

  header p {
    margin: 2px 0 0;
    font-size: 13px;
    color: var(--text-muted);
  }

  label {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
  }

  .empty {
    margin: 0;
    padding: 24px;
    text-align: center;
    color: var(--text-muted);
    background: var(--panel);
    border: 1px dashed var(--line);
    border-radius: 6px;
  }

  .lanes {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    padding: 8px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 6px;
  }

  .title {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 4px;
  }

  output {
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }

  .title button {
    min-height: 24px;
    font-size: 12px;
  }
</style>
