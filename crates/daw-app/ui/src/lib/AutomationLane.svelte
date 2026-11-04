<script lang="ts">
  import { onMount } from 'svelte';

  import { api, type LanePoint, type LaneView, type ParamDef } from './api';
  import { fitCanvas, onThemeChange, readColors, type Colors } from './colors';
  import { GUTTER_WIDTH, snapTick, tickOfX, xOfTick } from './geometry';
  import { positionOf, showValue, valueAtPosition } from './paramFormat';
  import { barAndBeat, report, store, TICKS_PER_BAR, TICKS_PER_BEAT } from './store.svelte';

  /** One setting's lane: a line through points, on the song's bars and beats. Click or drag on empty
   *  space to draw, drag a point to move it, right-click it to delete it. It all works from the
   *  keyboard too. */
  let {
    track,
    lane,
    def,
    startTick,
    ticksPerPixel,
  }: { track: number; lane: LaneView; def: ParamDef; startTick: number; ticksPerPixel: number } = $props();

  const RULER = 16;
  const PAD = 6;
  const POINT_RADIUS = 5;
  const GRAB_RADIUS = 9;
  /** Up and Down move a point by this share of the range, and by ten times that with Shift. */
  const KEY_STEP = 0.01;

  let canvas = $state<HTMLCanvasElement>();
  let colors: Colors | null = null;
  let width = $state(1);
  let height = $state(1);
  /** The tick of the point last touched, which the keyboard acts on. */
  let selected = $state<number | null>(null);
  let dragging: { tick: number } | null = null;
  let drawingFrom: number | null = null;
  let lastDrawn: number | null = null;

  const stepped = $derived(def.options.length > 0);
  const view = $derived({ width, height, startTick, ticksPerPixel, scrollY: 0, top: 0 });
  const grid = $derived(store.entry?.gridTicks ?? TICKS_PER_BEAT / 4);
  const snap = $derived(store.entry?.snap ?? true);
  const selectedPoint = $derived(lane.points.find((p) => p.tick === selected) ?? null);

  const lowest = $derived(def.id === 'mix/eq.low_cut' ? 'Off' : undefined);
  const say = (value: number) => showValue(def, value, lowest);
  /** Points can sit between beats, so this says how far between. */
  function place(tick: number): string {
    const between = (tick % TICKS_PER_BEAT) / TICKS_PER_BEAT;
    if (between === 0) return barAndBeat(tick);
    const bar = Math.floor(tick / TICKS_PER_BAR) + 1;
    const beat = Math.floor((tick % TICKS_PER_BAR) / TICKS_PER_BEAT) + 1;
    return `bar ${bar} beat ${(beat + between).toFixed(2)}`;
  }
  const describe = (p: LanePoint) => `${place(p.tick)}: ${say(p.value)}`;

  function yOfValue(value: number): number {
    return RULER + PAD + (1 - positionOf(def, value)) * (height - RULER - PAD * 2);
  }

  function valueOfY(y: number): number {
    return valueAtPosition(def, 1 - (y - RULER - PAD) / (height - RULER - PAD * 2));
  }

  function draw() {
    if (!canvas || !colors) return;
    const size = fitCanvas(canvas);
    width = size.width;
    height = size.height;
    const c = colors;
    const ctx = canvas.getContext('2d')!;
    const v = { ...view, width, height };

    ctx.fillStyle = c['row-in-key'];
    ctx.fillRect(0, 0, width, height);

    // Bars and beats, the same as above the notes.
    ctx.font = '11px system-ui, sans-serif';
    ctx.textBaseline = 'alphabetic';
    const first = Math.floor(startTick / TICKS_PER_BEAT) * TICKS_PER_BEAT;
    const lastTick = tickOfX(v, width);
    const beatsVisible = TICKS_PER_BEAT / ticksPerPixel >= 6;
    for (let tick = first; tick <= lastTick; tick += TICKS_PER_BEAT) {
      const onBar = tick % TICKS_PER_BAR === 0;
      if (!onBar && !beatsVisible) continue;
      const x = xOfTick(v, tick);
      if (x < GUTTER_WIDTH) continue;
      ctx.strokeStyle = onBar ? c['grid-bar'] : c['grid-beat'];
      ctx.beginPath();
      ctx.moveTo(x + 0.5, onBar ? 0 : RULER);
      ctx.lineTo(x + 0.5, height);
      ctx.stroke();
      if (onBar) {
        ctx.fillStyle = c['text-muted'];
        ctx.textAlign = 'left';
        ctx.fillText(String(tick / TICKS_PER_BAR + 1), x + 3, RULER - 4);
      }
    }

    // The setting's range, or its named values, in the gutter.
    ctx.fillStyle = c.panel;
    ctx.fillRect(0, 0, GUTTER_WIDTH, height);
    ctx.fillStyle = c['text-muted'];
    ctx.textAlign = 'right';
    const scale = stepped
      ? def.options.map((name, i) => [name, def.min + i] as const)
      : ([[say(def.max), def.max], [say(def.min), def.min]] as const);
    for (const [name, value] of scale) {
      const y = Math.min(height - 2, Math.max(RULER + 9, yOfValue(value) + 4));
      ctx.fillText(name, GUTTER_WIDTH - 4, y, GUTTER_WIDTH - 6);
    }

    ctx.save();
    ctx.beginPath();
    // A little into the gutter, so a point at the very start of the song shows whole.
    ctx.rect(GUTTER_WIDTH - POINT_RADIUS - 2, 0, width - GUTTER_WIDTH + POINT_RADIUS + 2, height);
    ctx.clip();

    // The line: it holds before the first point and after the last. A stepped setting holds between
    // points too, which shows in its corners.
    const points = lane.points;
    if (points.length > 0) {
      ctx.strokeStyle = c.accent;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(GUTTER_WIDTH, yOfValue(points[0].value));
      for (let i = 0; i < points.length; i++) {
        const x = xOfTick(v, points[i].tick);
        if (stepped && i > 0) ctx.lineTo(x, yOfValue(points[i - 1].value));
        ctx.lineTo(x, yOfValue(points[i].value));
      }
      ctx.lineTo(width, yOfValue(points[points.length - 1].value));
      ctx.stroke();
      ctx.lineWidth = 1;
    }

    // Points, with the selected one larger and square, so that doesn't rest on colour alone.
    for (const p of points) {
      const x = xOfTick(v, p.tick);
      const y = yOfValue(p.value);
      const isSelected = p.tick === selected;
      ctx.fillStyle = isSelected ? c['note-selected'] : c.accent;
      ctx.strokeStyle = c.text;
      ctx.beginPath();
      if (isSelected) ctx.rect(x - POINT_RADIUS - 1, y - POINT_RADIUS - 1, POINT_RADIUS * 2 + 2, POINT_RADIUS * 2 + 2);
      else ctx.arc(x, y, POINT_RADIUS, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
    }

    // Playhead.
    const playhead = store.transport?.tick ?? 0;
    const px = xOfTick(v, playhead);
    ctx.strokeStyle = c.playhead;
    ctx.beginPath();
    ctx.moveTo(px + 0.5, 0);
    ctx.lineTo(px + 0.5, height);
    ctx.stroke();
    ctx.restore();
  }

  $effect(() => {
    void [lane, startTick, ticksPerPixel, selected, store.transport?.tick, def];
    draw();
  });

  function at(event: { clientX: number; clientY: number }) {
    const box = canvas!.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }

  function pointAt(x: number, y: number): LanePoint | null {
    let nearest: LanePoint | null = null;
    let distance = GRAB_RADIUS;
    for (const p of lane.points) {
      const d = Math.hypot(xOfTick(view, p.tick) - x, yOfValue(p.value) - y);
      if (d <= distance) {
        nearest = p;
        distance = d;
      }
    }
    return nearest;
  }

  function tickAtX(x: number): number {
    return snapTick(tickOfX(view, Math.max(GUTTER_WIDTH, x)), grid, snap);
  }

  async function attempt(work: () => Promise<void>) {
    try {
      await work();
    } catch (e) {
      report(e);
    }
  }

  // Edits go one at a time and in order. While one is on its way, only the newest move waits.
  let queue: (() => Promise<void>)[] = [];
  let working = false;

  function enqueue(work: () => Promise<void>, replaceable = false) {
    if (replaceable && queue.length > 0) queue[queue.length - 1] = work;
    else queue.push(work);
    if (working) return;
    working = true;
    (async () => {
      while (queue.length > 0) await attempt(queue.shift()!);
      working = false;
    })();
  }

  const addPoint = (tick: number, value: number) =>
    enqueue(async () => {
      store.applySong(await api.addLanePoint(track, lane.setting, tick, value));
      selected = tick;
    });

  /** Moves the point `dragging` follows, which may land short of where it was asked to go. */
  function movePoint(held: { tick: number }, tick: number, value: number) {
    enqueue(async () => {
      const [landed, song] = await api.moveLanePoint(track, lane.setting, held.tick, tick, value);
      held.tick = landed;
      selected = landed;
      store.applySong(song);
    }, true);
  }

  function pointerDown(event: PointerEvent) {
    if (event.button !== 0) return;
    const { x, y } = at(event);
    if (x < GUTTER_WIDTH || y < RULER) return;
    canvas!.setPointerCapture(event.pointerId);
    api.beginGesture();
    const hit = pointAt(x, y);
    if (hit) {
      selected = hit.tick;
      dragging = { tick: hit.tick };
      return;
    }
    const tick = tickAtX(x);
    drawingFrom = tick;
    lastDrawn = tick;
    addPoint(tick, valueOfY(y));
  }

  function pointerMove(event: PointerEvent) {
    const { x, y } = at(event);
    if (dragging) {
      movePoint(dragging, tickAtX(x), valueOfY(y));
    } else if (drawingFrom !== null) {
      // A drag on empty space draws: a new point each time it reaches a new step of the grid.
      const tick = tickAtX(x);
      if (tick !== lastDrawn) {
        lastDrawn = tick;
        addPoint(tick, valueOfY(y));
      }
    }
  }

  function pointerUp() {
    if (!dragging && drawingFrom === null) return;
    dragging = null;
    drawingFrom = null;
    lastDrawn = null;
    enqueue(() => api.endGesture());
  }

  function contextMenu(event: MouseEvent) {
    event.preventDefault();
    const { x, y } = at(event);
    const hit = pointAt(x, y);
    if (hit) deletePoint(hit.tick);
  }

  function deletePoint(tick: number) {
    const i = lane.points.findIndex((p) => p.tick === tick);
    const neighbour = lane.points[i + 1] ?? lane.points[i - 1] ?? null;
    enqueue(async () => {
      store.applySong(await api.deleteLanePoint(track, lane.setting, tick));
      selected = neighbour?.tick ?? null;
    });
  }

  function announce(point: LanePoint | null) {
    if (point) store.announcement = `${def.label}, ${describe(point)}`;
  }

  /** The keyboard's way to do everything the mouse does. Keeps the keys it uses from the app. */
  function keyDown(event: KeyboardEvent) {
    const points = lane.points;
    const i = points.findIndex((p) => p.tick === selected);
    const current = i >= 0 ? points[i] : null;
    const stepValue = (direction: number) => {
      if (!current) return;
      if (stepped) return current.value + direction;
      const position = positionOf(def, current.value) + direction * (event.shiftKey ? KEY_STEP * 10 : KEY_STEP);
      return valueAtPosition(def, position);
    };
    const move = (tick: number, value: number) => {
      if (!current) return;
      const held = { tick: current.tick };
      movePoint(held, tick, value);
      announce({ tick, value });
    };
    switch (event.code) {
      case 'ArrowLeft':
      case 'ArrowRight': {
        const direction = event.code === 'ArrowLeft' ? -1 : 1;
        if (event.shiftKey && current) {
          move(Math.max(0, current.tick + direction * grid), current.value);
        } else {
          const next = points[i < 0 ? 0 : Math.min(points.length - 1, Math.max(0, i + direction))] ?? null;
          selected = next?.tick ?? null;
          announce(next);
        }
        break;
      }
      case 'ArrowUp':
      case 'ArrowDown': {
        const value = stepValue(event.code === 'ArrowUp' ? 1 : -1);
        if (current && value !== undefined) move(current.tick, Math.min(def.max, Math.max(def.min, value)));
        break;
      }
      case 'Enter':
      case 'Insert': {
        const after = current ? (points[i + 1] ?? null) : (points[0] ?? null);
        const start = current?.tick ?? 0;
        // One grid step on, or halfway to the next point if that's closer: never onto it.
        const wanted = current ? start + grid : 0;
        const tick = after && wanted >= after.tick ? Math.floor((start + after.tick) / 2) : wanted;
        if (after && tick === after.tick) break;
        if (current && tick === current.tick) {
          store.announcement = 'There is no room for another point here.';
          break;
        }
        const value = current?.value ?? store.tracks.get(track)?.params[lane.index] ?? def.default;
        addPoint(tick, value);
        announce({ tick, value });
        break;
      }
      case 'Delete':
      case 'Backspace':
        if (current) {
          deletePoint(current.tick);
          store.announcement = `Point at ${place(current.tick)} deleted`;
        }
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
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

<div class="lane">
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="surface"
    tabindex="0"
    role="application"
    aria-label={`Lane for ${def.label}. Left and Right choose a point, Shift moves it along the song, Up and Down change it, Enter adds one, Delete removes it.`}
    onkeydown={keyDown}
  >
    <canvas
      bind:this={canvas}
      aria-hidden="true"
      onpointerdown={pointerDown}
      onpointermove={pointerMove}
      onpointerup={pointerUp}
      onpointercancel={pointerUp}
      oncontextmenu={contextMenu}
    ></canvas>
  </div>
  <p class="point" aria-hidden="true">{selectedPoint ? describe(selectedPoint) : ' '}</p>
</div>

<style>
  .lane {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  canvas {
    display: block;
    width: 100%;
    height: 110px;
    border: 1px solid var(--line);
    border-radius: 3px;
    touch-action: none;
  }

  .surface:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }

  .point {
    margin: 0;
    min-height: 16px;
    padding-left: 52px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-muted);
  }
</style>
