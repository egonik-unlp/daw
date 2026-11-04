<script lang="ts">
  import { onMount } from 'svelte';

  import { api, type NoteView } from './api';
  import { fitCanvas, onThemeChange, readColors, type Colors } from './colors';
  import {
    GUTTER_WIDTH,
    RULER_HEIGHT,
    STRENGTH_HEIGHT,
    cellOf,
    gridRegionAt,
    hitAt,
    laneHeight,
    laneOfY,
    lanesBottom,
    tickOfX,
    ticksInView,
    xOfTick,
    yOfLane,
    type GridView,
  } from './drumGeometry';
  import { DEFAULT_BARS, TICKS_PER_BAR, TICKS_PER_BEAT, barAndBeat, report, store } from './store.svelte';

  const PREVIEW_KEY = 2;
  const MIN_TICKS_PER_PIXEL = 0.5;
  const MAX_TICKS_PER_PIXEL = 60;
  const STRENGTH_STEP = 0.1;
  const HELP =
    'Click a cell to add or remove a hit. Right-click also removes. With this area focused: arrows move, Enter adds or removes, minus and equals change how hard the hit is.';

  let canvas: HTMLCanvasElement;
  let colors: Colors;

  let width = $state(800);
  let height = $state(400);
  let startTick = $state(0);
  let ticksPerPixel = $state(8);
  /** The lane the keyboard is on and the strength row shows. */
  let lane = $state(store.drumSounds.length - 1);

  const lanes = $derived(store.drumSounds);
  const view = $derived<GridView>({ width, height, startTick, ticksPerPixel, lanes: lanes.length });
  const track = $derived(store.currentTrack());
  const hits = $derived(track?.notes ?? []);
  const grid = $derived(store.entry?.gridTicks ?? TICKS_PER_BEAT / 4);
  const snap = $derived(store.entry?.snap ?? true);
  const cursor = $derived(store.entry?.cursor ?? 0);
  const playhead = $derived(store.transport?.tick ?? 0);
  const lanePitch = $derived(lanes[lane]?.pitch ?? 0);
  const laneName = $derived(lanes[lane]?.name ?? '');

  // ---- Drawing ----

  function drawGridLines(ctx: CanvasRenderingContext2D, v: GridView) {
    const bottom = lanesBottom(v);
    const end = v.startTick + ticksInView(v);
    const pixelsPerGrid = grid / v.ticksPerPixel;
    const step = pixelsPerGrid >= 6 ? grid : pixelsPerGrid * 4 >= 6 ? TICKS_PER_BEAT : TICKS_PER_BAR;
    for (let t = Math.floor(v.startTick / step) * step; t <= end; t += step) {
      const x = Math.round(xOfTick(v, t));
      if (x < GUTTER_WIDTH) continue;
      const isBar = t % TICKS_PER_BAR === 0;
      const isBeat = t % TICKS_PER_BEAT === 0;
      ctx.fillStyle = isBar ? colors['grid-bar'] : isBeat ? colors['grid-beat'] : colors['grid-step'];
      ctx.fillRect(x, RULER_HEIGHT, 1, bottom - RULER_HEIGHT);
    }
  }

  function drawLanes(ctx: CanvasRenderingContext2D, v: GridView) {
    const h = laneHeight(v);
    lanes.forEach((sound, i) => {
      const y = yOfLane(v, i);
      ctx.fillStyle = i % 2 === 0 ? colors['row-in-key'] : colors['row-out-of-key'];
      ctx.fillRect(GUTTER_WIDTH, y, v.width - GUTTER_WIDTH, h);
      ctx.fillStyle = i === lane ? colors['panel-raised'] : colors.panel;
      ctx.fillRect(0, y, GUTTER_WIDTH, h);
      ctx.fillStyle = colors.text;
      ctx.font = `${i === lane ? '700 ' : ''}12px system-ui, sans-serif`;
      ctx.textBaseline = 'middle';
      ctx.fillText(sound.name, 6, y + h / 2);
      ctx.fillStyle = colors.line;
      ctx.fillRect(0, y + h - 1, v.width, 1);
    });
    ctx.fillStyle = colors.line;
    ctx.fillRect(GUTTER_WIDTH - 1, RULER_HEIGHT, 1, lanesBottom(v) - RULER_HEIGHT);
  }

  function drawHits(ctx: CanvasRenderingContext2D, v: GridView) {
    const h = laneHeight(v);
    const cell = Math.max(6, grid / v.ticksPerPixel - 2);
    ctx.save();
    ctx.beginPath();
    ctx.rect(GUTTER_WIDTH, RULER_HEIGHT, v.width - GUTTER_WIDTH, lanesBottom(v) - RULER_HEIGHT);
    ctx.clip();
    for (const hit of hits) {
      const i = lanes.findIndex((s) => s.pitch === hit.pitch);
      if (i < 0) continue;
      const x = xOfTick(v, hit.start) + 1;
      if (x + cell < GUTTER_WIDTH || x > v.width) continue;
      const y = yOfLane(v, i) + 3;
      // Harder hits are taller, so strength can be read without looking at the row below.
      const full = h - 7;
      const tall = Math.max(6, full * (0.35 + 0.65 * hit.strength));
      ctx.fillStyle = colors.note;
      ctx.fillRect(x, y + (full - tall) / 2, cell, tall);
      ctx.strokeStyle = colors['note-edge'];
      ctx.lineWidth = 1;
      ctx.strokeRect(x + 0.5, y + (full - tall) / 2 + 0.5, cell - 1, tall - 1);
    }
    ctx.restore();
  }

  function drawRuler(ctx: CanvasRenderingContext2D, v: GridView) {
    ctx.fillStyle = colors['panel-raised'];
    ctx.fillRect(0, 0, v.width, RULER_HEIGHT);
    ctx.fillStyle = colors.text;
    ctx.font = '12px system-ui, sans-serif';
    ctx.textBaseline = 'middle';
    const end = v.startTick + ticksInView(v);
    for (let t = Math.floor(v.startTick / TICKS_PER_BAR) * TICKS_PER_BAR; t <= end; t += TICKS_PER_BAR) {
      const x = xOfTick(v, t);
      if (x >= GUTTER_WIDTH) ctx.fillText(String(t / TICKS_PER_BAR + 1), x + 4, RULER_HEIGHT / 2);
    }
    ctx.fillStyle = colors.line;
    ctx.fillRect(0, RULER_HEIGHT - 1, v.width, 1);
  }

  function drawStrength(ctx: CanvasRenderingContext2D, v: GridView) {
    const top = lanesBottom(v);
    ctx.fillStyle = colors.panel;
    ctx.fillRect(0, top, v.width, STRENGTH_HEIGHT);
    ctx.fillStyle = colors.line;
    ctx.fillRect(0, top, v.width, 1);
    ctx.fillStyle = colors['text-muted'];
    ctx.font = '11px system-ui, sans-serif';
    ctx.textBaseline = 'middle';
    ctx.fillText('How hard:', 6, top + STRENGTH_HEIGHT / 2 - 8);
    ctx.fillText(laneName, 6, top + STRENGTH_HEIGHT / 2 + 8);
    ctx.fillStyle = colors.note;
    for (const hit of hits) {
      if (hit.pitch !== lanePitch) continue;
      const x = xOfTick(v, hit.start);
      if (x < GUTTER_WIDTH || x > v.width) continue;
      const h = hit.strength * (STRENGTH_HEIGHT - 8);
      ctx.fillRect(x + 1, v.height - 2 - h, 5, h);
    }
  }

  function drawMarkers(ctx: CanvasRenderingContext2D, v: GridView) {
    const cursorX = xOfTick(v, cursor);
    if (cursorX >= GUTTER_WIDTH) {
      ctx.fillStyle = colors.cursor;
      ctx.fillRect(cursorX - 1, RULER_HEIGHT, 2, lanesBottom(v) - RULER_HEIGHT);
      ctx.beginPath();
      ctx.moveTo(cursorX - 6, RULER_HEIGHT - 8);
      ctx.lineTo(cursorX + 6, RULER_HEIGHT - 8);
      ctx.lineTo(cursorX, RULER_HEIGHT);
      ctx.fill();
      ctx.strokeStyle = colors.cursor;
      ctx.lineWidth = 2;
      ctx.strokeRect(cursorX, yOfLane(v, lane) + 1, Math.max(6, grid / v.ticksPerPixel), laneHeight(v) - 3);
    }
    const playX = xOfTick(v, playhead);
    if (playX >= GUTTER_WIDTH) {
      ctx.fillStyle = colors.playhead;
      ctx.fillRect(playX, 0, 2, v.height);
    }
  }

  function draw() {
    if (!canvas || !colors) return;
    const size = fitCanvas(canvas);
    if (size.width !== width || size.height !== height) {
      width = size.width;
      height = size.height;
    }
    const ctx = canvas.getContext('2d')!;
    const v = { ...view, width: size.width, height: size.height };
    ctx.clearRect(0, 0, v.width, v.height);
    drawLanes(ctx, v);
    drawGridLines(ctx, v);
    drawHits(ctx, v);
    drawRuler(ctx, v);
    drawStrength(ctx, v);
    drawMarkers(ctx, v);
  }

  let frameRequested = false;
  function requestDraw() {
    if (frameRequested) return;
    frameRequested = true;
    requestAnimationFrame(() => {
      frameRequested = false;
      draw();
    });
  }

  $effect(() => {
    void [view, hits, cursor, playhead, grid, lane, lanes];
    requestDraw();
  });

  $effect(() => {
    store.viewStart = startTick;
    store.viewEnd = startTick + ticksInView(view);
  });

  // While playing, the view turns the page when the playhead reaches its edge.
  $effect(() => {
    if (!store.transport?.playing) return;
    if (playhead < startTick || playhead >= startTick + ticksInView(view)) {
      startTick = Math.floor(playhead / TICKS_PER_BAR) * TICKS_PER_BAR;
    }
  });

  $effect(() => {
    const inView = ticksInView(view);
    if (cursor < startTick || cursor >= startTick + inView - TICKS_PER_BEAT) {
      startTick = Math.floor(cursor / TICKS_PER_BAR) * TICKS_PER_BAR;
    }
  });

  onMount(() => {
    colors = readColors();
    const { width: w, height: h } = fitCanvas(canvas);
    width = w;
    height = h;
    ticksPerPixel = (DEFAULT_BARS * TICKS_PER_BAR) / 2 / Math.max(1, w - GUTTER_WIDTH);
    draw();
    const stopWatching = onThemeChange(() => {
      colors = readColors();
      requestDraw();
    });
    const resize = new ResizeObserver(requestDraw);
    resize.observe(canvas);
    return () => {
      stopWatching();
      resize.disconnect();
    };
  });

  // ---- Writing ----

  async function hear(pitch: number) {
    await api.previewOn(PREVIEW_KEY, track!.id, pitch);
    await api.previewOff(PREVIEW_KEY);
  }

  /** Adds a hit at this place, or removes the one that's there. */
  async function toggleHit(tick: number, laneIndex: number) {
    if (!track) return;
    const sound = lanes[laneIndex];
    const existing = hitAt(hits, sound.pitch, tick, grid, snap, ticksPerPixel);
    if (existing) {
      store.applySong(await api.deleteNotes(track.id, [existing.id]));
      store.announcement = `${sound.name} removed at ${barAndBeat(existing.start)}`;
      return;
    }
    const start = cellOf(tick, grid, snap);
    const [, song] = await api.addNote(track.id, { pitch: sound.pitch, start, len: grid });
    store.applySong(song);
    store.announcement = `${sound.name} added at ${barAndBeat(start)}`;
    await hear(sound.pitch);
  }

  async function setStrengthAt(x: number, y: number) {
    if (!track) return;
    const inLane = hits.filter((n) => n.pitch === lanePitch);
    const tick = tickOfX(view, x);
    const nearest = inLane.reduce<NoteView | null>(
      (best, n) => (best === null || Math.abs(n.start - tick) < Math.abs(best.start - tick) ? n : best),
      null,
    );
    if (!nearest || Math.abs(xOfTick(view, nearest.start) - x) > 12) return;
    const top = lanesBottom(view) + 4;
    const strength = Math.max(0, Math.min(1, 1 - (y - top) / (STRENGTH_HEIGHT - 8)));
    store.applySong(await api.changeNote(track.id, nearest.id, { strength }));
  }

  // ---- Mouse ----

  type Drag = 'strength' | 'ruler' | null;
  let drag: Drag = null;

  function point(event: MouseEvent) {
    const box = canvas.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }

  async function moveTo(tick: number) {
    const target = Math.max(0, Math.round(tick / grid) * grid);
    store.entry = await api.setCursor(target);
    store.transport = await api.seek(target);
  }

  async function pointerDown(event: PointerEvent) {
    if (!track || event.button !== 0) return;
    canvas.setPointerCapture(event.pointerId);
    const { x, y } = point(event);
    try {
      switch (gridRegionAt(view, x, y)) {
        case 'ruler':
          drag = 'ruler';
          await moveTo(tickOfX(view, x));
          break;
        case 'strength':
          drag = 'strength';
          await api.beginGesture();
          await setStrengthAt(x, y);
          break;
        case 'gutter':
          lane = laneOfY(view, y);
          await hear(lanes[lane].pitch);
          break;
        case 'lanes':
          lane = laneOfY(view, y);
          await toggleHit(tickOfX(view, x), lane);
          break;
      }
    } catch (e) {
      report(e);
    }
  }

  async function pointerMove(event: PointerEvent) {
    const { x, y } = point(event);
    if (drag === 'ruler') await moveTo(tickOfX(view, x));
    if (drag === 'strength') await setStrengthAt(x, y);
  }

  async function pointerUp() {
    if (drag === 'strength') await api.endGesture();
    drag = null;
  }

  async function contextMenu(event: MouseEvent) {
    event.preventDefault();
    if (!track) return;
    const { x, y } = point(event);
    if (gridRegionAt(view, x, y) !== 'lanes') return;
    const sound = lanes[laneOfY(view, y)];
    const hit = hitAt(hits, sound.pitch, tickOfX(view, x), grid, snap, ticksPerPixel);
    if (hit) store.applySong(await api.deleteNotes(track.id, [hit.id]));
  }

  function wheel(event: WheelEvent) {
    event.preventDefault();
    if (event.ctrlKey) {
      const { x } = point(event);
      const anchor = tickOfX(view, x);
      const next = ticksPerPixel * Math.exp(event.deltaY * 0.002);
      ticksPerPixel = Math.max(MIN_TICKS_PER_PIXEL, Math.min(MAX_TICKS_PER_PIXEL, next));
      startTick = Math.max(0, anchor - (x - GUTTER_WIDTH) * ticksPerPixel);
    } else {
      const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
      startTick = Math.max(0, startTick + delta * ticksPerPixel);
    }
  }

  // ---- Keyboard ----

  export async function stepCursor(steps: number) {
    store.entry = await api.moveCursor(steps);
    const here = store.entry.cursor;
    const under = hitAt(hits, lanePitch, here, grid, snap, ticksPerPixel);
    store.announcement = `${laneName}, ${barAndBeat(here)}${under ? ', has a hit' : ''}`;
    if (!store.transport?.playing) store.transport = await api.seek(here);
  }

  function changeLane(by: number) {
    lane = Math.max(0, Math.min(lanes.length - 1, lane + by));
    const under = hitAt(hits, lanePitch, cursor, grid, snap, ticksPerPixel);
    store.announcement = `${laneName}${under ? ', has a hit' : ''}`;
  }

  async function changeStrength(by: number) {
    const hit = track && hitAt(hits, lanePitch, cursor, grid, snap, ticksPerPixel);
    if (!track || !hit) return;
    const strength = Math.max(0, Math.min(1, hit.strength + by));
    store.applySong(await api.changeNote(track.id, hit.id, { strength }));
    store.announcement = `${laneName} strength ${Math.round(strength * 100)}%`;
  }

  async function keyDown(event: KeyboardEvent) {
    if (!track) return;
    let handled = true;
    try {
      switch (event.key) {
        case 'ArrowUp':
          changeLane(-1);
          break;
        case 'ArrowDown':
          changeLane(1);
          break;
        case 'Enter':
          await toggleHit(cursor, lane);
          break;
        case 'Delete':
        case 'Backspace': {
          const hit = hitAt(hits, lanePitch, cursor, grid, snap, ticksPerPixel);
          if (hit) store.applySong(await api.deleteNotes(track.id, [hit.id]));
          break;
        }
        case '-':
          await changeStrength(-STRENGTH_STEP);
          break;
        case '=':
          await changeStrength(STRENGTH_STEP);
          break;
        default:
          handled = false;
      }
    } catch (e) {
      report(e);
    }
    if (handled) {
      event.preventDefault();
      event.stopPropagation();
    }
  }

  async function setGrid(event: Event) {
    const value = Number((event.target as HTMLSelectElement).value);
    store.entry = value === 0 ? await api.setGrid(grid, false) : await api.setGrid(value, true);
  }
</script>

<section class="grid" aria-label="Drum grid">
  <div class="tools">
    <label>
      Grid
      <select value={snap ? grid : 0} onchange={setGrid} aria-label="Grid that hits snap to">
        <option value={TICKS_PER_BEAT}>1/4</option>
        <option value={TICKS_PER_BEAT / 2}>1/8</option>
        <option value={TICKS_PER_BEAT / 4}>1/16</option>
        <option value={TICKS_PER_BEAT / 8}>1/32</option>
        <option value={0}>Off</option>
      </select>
    </label>
    <button
      aria-pressed={store.entry?.previews ?? true}
      onclick={async () => (store.entry = await api.setPreviews(!store.entry?.previews))}
      title="Hear each hit as you add it"
    >
      Hear hits
    </button>
    <p class="hint" id="grid-help">{HELP}</p>
  </div>
  <!-- As with the piano roll: a focusable surface that handles its own keys. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="surface"
    tabindex="0"
    role="application"
    aria-label={`Drum grid for ${track?.name ?? 'no track'}. ${hits.length} hits.`}
    aria-describedby="grid-help"
    onkeydown={keyDown}
  >
    <canvas
      bind:this={canvas}
      onpointerdown={pointerDown}
      onpointermove={pointerMove}
      onpointerup={pointerUp}
      onpointercancel={pointerUp}
      oncontextmenu={contextMenu}
      onwheel={wheel}
    ></canvas>
  </div>
</section>

<style>
  .grid {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .tools {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 8px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
  }

  label {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--text-muted);
  }

  .hint {
    margin: 0 0 0 auto;
    color: var(--text-muted);
    font-size: 12px;
    max-width: 62ch;
  }

  .surface {
    flex: 1;
    min-height: 0;
    position: relative;
  }

  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    display: block;
    touch-action: none;
  }
</style>
