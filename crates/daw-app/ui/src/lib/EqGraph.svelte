<script lang="ts">
  import { onMount } from 'svelte';

  import { api, type ParamDef } from './api';
  import { fitCanvas, onThemeChange, readColors, type Colors } from './colors';
  import {
    BANDS,
    GUTTER_LEFT,
    GUTTER_RIGHT,
    HIGHEST_HZ,
    LOWEST_HZ,
    REGIONS,
    frequencyToX,
    gainToY,
    levelToY,
    positionToX,
    regionAt,
    xToFrequency,
    yToGain,
    type Band,
    type Plot,
    type Region,
  } from './eqGeometry';
  import { report, store } from './store.svelte';

  /** The EQ curve over the live spectrum, with handles to drag. Every handle's settings also have a
   *  slider below, which is the way to reach them from the keyboard. */
  let {
    track,
    curve,
    spectrum,
    bypassed,
  }: { track: number; curve: number[]; spectrum: number[]; bypassed: boolean } = $props();

  const GRAB_RADIUS = 14;
  const HANDLE_RADIUS = 6;
  const SIDEWAYS_ONLY_DB = 0;
  const LABELS = [50, 100, 200, 500, 1000, 2000, 5000, 10000];
  const HEARD_DB = -85;
  const POINTING_PROMPT = 'Point at any part of the picture to read what it does.';

  let canvas = $state<HTMLCanvasElement>();
  let colors: Colors | null = null;
  let plot: Plot = { width: 1, height: 1 };
  let dragging = $state<Band | null>(null);
  let hovered = $state<Band | null>(null);
  let pointedRegion = $state<Region | null>(null);

  const silent = $derived(spectrum.every((level) => level < HEARD_DB));

  const line = $derived.by(() => {
    const band = dragging ?? hovered;
    if (band) return `${band.name}: ${band.says} Double-click it to put it back.`;
    const region = pointedRegion;
    if (region) return `${region.name} (${region.term}): ${region.says}`;
    return POINTING_PROMPT;
  });

  function defOf(id: string): ParamDef | undefined {
    return store.paramDefs.find((d) => d.id === id);
  }

  function value(id: string): number {
    const t = store.tracks.get(track);
    return t ? store.param(t, id) : 0;
  }

  function handleOf(band: Band): { x: number; y: number } {
    return {
      x: frequencyToX(plot, value(band.frequency)),
      y: gainToY(plot, band.gain ? value(band.gain) : SIDEWAYS_ONLY_DB),
    };
  }

  /** Spoken in place of the picture: what's different from a flat EQ. */
  const summary = $derived.by(() => {
    if (store.paramDefs.length === 0) return 'EQ';
    const changes = BANDS.flatMap((band) => {
      if (!band.gain) {
        const def = defOf(band.frequency);
        const at = value(band.frequency);
        return def && at > def.min ? [`${band.name} below ${Math.round(at)} hertz`] : [];
      }
      const gain = value(band.gain);
      if (gain === 0) return [];
      const direction = gain > 0 ? 'up' : 'down';
      return [`${band.name} ${direction} ${Math.abs(gain).toFixed(1)} decibels at ${Math.round(value(band.frequency))} hertz`];
    });
    const state = bypassed ? 'Bypassed. ' : '';
    return `${state}EQ curve over the track's sound. ${changes.length ? changes.join(', ') : 'Flat: nothing is changed.'}`;
  });

  function draw() {
    if (!canvas || !colors) return;
    const size = fitCanvas(canvas);
    plot = size;
    const c = colors;
    const ctx = canvas.getContext('2d')!;
    const { width, height } = size;
    const bottom = height - 18;
    const left = GUTTER_LEFT;
    const right = width - GUTTER_RIGHT;

    ctx.fillStyle = c['row-in-key'];
    ctx.fillRect(0, 0, width, height);

    // Spectrum, furthest back.
    if (spectrum.length > 1) {
      ctx.fillStyle = c.spectrum;
      ctx.beginPath();
      ctx.moveTo(left, bottom);
      spectrum.forEach((level, i) => {
        ctx.lineTo(positionToX(plot, i / (spectrum.length - 1)), levelToY(plot, level));
      });
      ctx.lineTo(right, bottom);
      ctx.closePath();
      ctx.fill();
    }

    // Where each part of the sound begins, and the frequencies across the bottom.
    ctx.font = '11px system-ui, sans-serif';
    ctx.textBaseline = 'alphabetic';
    ctx.textAlign = 'center';
    for (const hz of LABELS) {
      const x = frequencyToX(plot, hz);
      ctx.strokeStyle = c['grid-beat'];
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, bottom);
      ctx.stroke();
      ctx.fillStyle = c['text-muted'];
      ctx.fillText(hz >= 1000 ? `${hz / 1000}k` : String(hz), x, height - 5);
    }

    // The curve's scale, in the left gutter.
    ctx.textAlign = 'right';
    for (const db of [18, 12, 6, 0, -6, -12, -18]) {
      const y = gainToY(plot, db);
      ctx.strokeStyle = db === 0 ? c['grid-bar'] : c['grid-step'];
      ctx.beginPath();
      ctx.moveTo(left, y);
      ctx.lineTo(right, y);
      ctx.stroke();
      ctx.fillStyle = c['text-muted'];
      // Clear of the low cut's handle, which sits on the zero line at the edge.
      ctx.fillText(db > 0 ? `+${db}` : db < 0 ? `−${-db}` : '0', left - 8, y + 4);
    }

    // The curve. Dashed when bypassed, so the state doesn't depend on colour.
    if (curve.length > 1) {
      ctx.lineWidth = 2;
      ctx.strokeStyle = bypassed ? c['text-muted'] : c.accent;
      ctx.setLineDash(bypassed ? [6, 5] : []);
      ctx.save();
      ctx.beginPath();
      ctx.rect(left, 0, right - left, bottom);
      ctx.clip();
      ctx.beginPath();
      curve.forEach((db, i) => {
        const x = positionToX(plot, i / (curve.length - 1));
        const y = gainToY(plot, db);
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      });
      ctx.stroke();
      ctx.restore();
      ctx.setLineDash([]);
      ctx.lineWidth = 1;
    }

    // Handles, on top. A low cut's is a square because it only moves sideways.
    if (store.paramDefs.length > 0) {
      for (const band of BANDS) {
        const { x, y } = handleOf(band);
        const active = band === dragging || band === hovered;
        ctx.fillStyle = active ? c['note-selected'] : bypassed ? c['text-muted'] : c.accent;
        ctx.strokeStyle = c.text;
        ctx.beginPath();
        if (band.gain) ctx.arc(x, y, HANDLE_RADIUS, 0, Math.PI * 2);
        else ctx.rect(x - HANDLE_RADIUS, y - HANDLE_RADIUS, HANDLE_RADIUS * 2, HANDLE_RADIUS * 2);
        ctx.fill();
        ctx.stroke();
      }
    }
  }

  $effect(() => {
    // Everything that changes the picture.
    void [curve, spectrum, bypassed, dragging, hovered, store.tracks, store.paramDefs];
    draw();
  });

  function pointerAt(event: PointerEvent): { x: number; y: number } {
    const box = canvas!.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }

  function bandAt(x: number, y: number): Band | null {
    let nearest: Band | null = null;
    let distance = GRAB_RADIUS;
    for (const band of BANDS) {
      const handle = handleOf(band);
      const d = Math.hypot(handle.x - x, handle.y - y);
      if (d <= distance) {
        nearest = band;
        distance = d;
      }
    }
    return nearest;
  }

  // Moves come faster than settings can make the trip, so only the latest waiting one goes.
  let waiting: { id: string; value: number }[] | null = null;
  let sending = false;

  async function send(changes: { id: string; value: number }[]) {
    waiting = changes;
    if (sending) return;
    sending = true;
    try {
      while (waiting) {
        const next: { id: string; value: number }[] = waiting;
        waiting = null;
        for (const change of next) {
          store.applySong(await api.setParam(track, change.id, change.value));
        }
      }
    } catch (e) {
      report(e);
    } finally {
      sending = false;
    }
  }

  /** A setting with a lane is the lane's to decide, so a handle only moves what's fixed. */
  function onlyFixed(changes: { id: string; value: number }[]) {
    const t = store.tracks.get(track);
    return changes.filter(({ id }) => !t || !store.isAutomated(t, id));
  }

  function moveBand(band: Band, x: number, y: number) {
    const def = defOf(band.frequency);
    if (!def) return;
    const hz = Math.min(def.max, Math.max(def.min, xToFrequency(plot, x)));
    const changes = [{ id: band.frequency, value: hz }];
    const gainDef = band.gain ? defOf(band.gain) : undefined;
    if (band.gain && gainDef) {
      changes.push({ id: band.gain, value: Math.min(gainDef.max, Math.max(gainDef.min, yToGain(plot, y))) });
    }
    send(onlyFixed(changes));
  }

  function pointerDown(event: PointerEvent) {
    if (event.button !== 0) return;
    const { x, y } = pointerAt(event);
    const band = bandAt(x, y);
    if (!band) return;
    canvas!.setPointerCapture(event.pointerId);
    dragging = band;
    api.beginGesture();
  }

  function pointerMove(event: PointerEvent) {
    const { x, y } = pointerAt(event);
    if (dragging) {
      moveBand(dragging, x, y);
      return;
    }
    hovered = bandAt(x, y);
    pointedRegion = regionAt(xToFrequency(plot, x));
  }

  function pointerUp() {
    if (!dragging) return;
    dragging = null;
    api.endGesture();
  }

  function pointerLeave() {
    hovered = null;
    pointedRegion = null;
  }

  function doubleClick(event: MouseEvent) {
    const box = canvas!.getBoundingClientRect();
    const band = bandAt(event.clientX - box.left, event.clientY - box.top);
    if (!band) return;
    const changes = [band.frequency, band.gain]
      .filter((id): id is string => id !== null)
      .map((id) => ({ id, value: defOf(id)!.default }));
    send(onlyFixed(changes));
  }

  /** How wide a region is across the picture, as a share. */
  function share(region: Region): number {
    return Math.log(region.to / region.from) / Math.log(HIGHEST_HZ / LOWEST_HZ);
  }

  onMount(() => {
    colors = readColors();
    const stopWatchingTheme = onThemeChange(() => {
      colors = readColors();
      draw();
    });
    const resize = new ResizeObserver(draw);
    if (canvas) resize.observe(canvas);
    return () => {
      stopWatchingTheme();
      resize.disconnect();
    };
  });
</script>

<div class="graph">
  <!-- The list under the picture says the same for keyboards and screen readers. -->
  <div class="regions" aria-hidden="true" style:padding-left={`${GUTTER_LEFT}px`} style:padding-right={`${GUTTER_RIGHT}px`}>
    {#each REGIONS as region (region.name)}
      <span
        role="presentation"
        style:flex-grow={share(region)}
        onpointerenter={() => (pointedRegion = region)}
        onpointerleave={() => (pointedRegion = null)}
      >
        {region.name}
      </span>
    {/each}
  </div>
  <div class="surface">
    <canvas
      bind:this={canvas}
      aria-hidden="true"
      onpointerdown={pointerDown}
      onpointermove={pointerMove}
      onpointerup={pointerUp}
      onpointercancel={pointerUp}
      onpointerleave={pointerLeave}
      ondblclick={doubleClick}
      class:grabbable={hovered !== null}
      class:grabbing={dragging !== null}
    ></canvas>
    <p class="visually-hidden">{summary}</p>
    {#if silent}
      <p class="quiet">No sound on this track right now. Press Play to see it here.</p>
    {/if}
  </div>
  <p class="says">{line}</p>
  <details>
    <summary>What each part of the sound does</summary>
    <dl>
      {#each REGIONS as region (region.name)}
        <dt>{region.name} <span>({region.term}, {region.from} to {region.to} Hz)</span></dt>
        <dd>{region.says}</dd>
      {/each}
    </dl>
  </details>
</div>

<style>
  .graph {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .regions {
    display: flex;
    font-size: 12px;
    color: var(--text-muted);
  }

  .regions span {
    flex-basis: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: center;
    padding: 1px 0;
    border-left: 1px solid var(--line);
  }

  .regions span:last-child {
    border-right: 1px solid var(--line);
  }

  .regions span:hover {
    color: var(--text);
    background: var(--panel-raised);
  }

  .surface {
    position: relative;
    height: 240px;
  }

  canvas {
    display: block;
    width: 100%;
    height: 100%;
    border: 1px solid var(--line);
    border-radius: 3px;
    touch-action: none;
  }

  .grabbable {
    cursor: grab;
  }

  .grabbing {
    cursor: grabbing;
  }

  .quiet {
    /* It covers part of the picture, whose handles must stay reachable. */
    pointer-events: none;
    position: absolute;
    left: 50%;
    bottom: 26px;
    transform: translateX(-50%);
    margin: 0;
    padding: 2px 8px;
    font-size: 12px;
    white-space: nowrap;
    color: var(--text-muted);
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 3px;
  }

  .says {
    margin: 0;
    min-height: 18px;
    font-size: 13px;
    color: var(--text-muted);
  }

  details {
    font-size: 13px;
  }

  summary {
    cursor: pointer;
    color: var(--text-muted);
  }

  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px 12px;
    margin: 6px 0 0;
  }

  dt {
    font-weight: 600;
  }

  dt span {
    font-weight: 400;
    color: var(--text-muted);
  }

  dd {
    margin: 0;
  }
</style>
