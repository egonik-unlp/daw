<script lang="ts">
  import { onMount } from 'svelte';

  import { api } from './api';
  import { fitCanvas, onThemeChange, readColors, type Colors } from './colors';
  import { t } from './i18n/index.svelte';
  import { TICKS_PER_BAR, barAndBeat, songLength, store } from './store.svelte';

  let canvas: HTMLCanvasElement;
  let colors: Colors;

  const length = $derived(songLength(store.song?.endTick ?? 0));
  const tick = $derived(store.transport?.tick ?? 0);

  function draw() {
    if (!canvas || !colors) return;
    const { width, height } = fitCanvas(canvas);
    const ctx = canvas.getContext('2d')!;
    ctx.fillStyle = colors.panel;
    ctx.fillRect(0, 0, width, height);

    const x = (t: number) => (t / length) * width;
    ctx.fillStyle = colors['panel-raised'];
    ctx.fillRect(x(store.viewStart), 0, Math.max(2, x(store.viewEnd) - x(store.viewStart)), height);

    const order = store.song?.trackOrder ?? [];
    const laneHeight = order.length ? height / order.length : height;
    ctx.fillStyle = colors.note;
    order.forEach((id, lane) => {
      for (const note of store.tracks.get(id)?.notes ?? []) {
        const row = 1 - note.pitch / 127;
        const y = lane * laneHeight + row * Math.max(1, laneHeight - 3);
        ctx.fillRect(x(note.start), y, Math.max(1, x(note.len)), 2);
      }
    });

    ctx.strokeStyle = colors.line;
    ctx.strokeRect(x(store.viewStart) + 0.5, 0.5, Math.max(2, x(store.viewEnd) - x(store.viewStart)) - 1, height - 1);
    ctx.fillStyle = colors.playhead;
    ctx.fillRect(x(tick), 0, 2, height);
  }

  $effect(() => {
    // Everything draw() reads, so it runs again when any of it changes.
    void [length, tick, store.viewStart, store.viewEnd, store.tracks, store.song];
    draw();
  });

  onMount(() => {
    colors = readColors();
    draw();
    const stopWatching = onThemeChange(() => {
      colors = readColors();
      draw();
    });
    const resize = new ResizeObserver(draw);
    resize.observe(canvas);
    return () => {
      stopWatching();
      resize.disconnect();
    };
  });

  async function jump(event: PointerEvent) {
    const box = canvas.getBoundingClientRect();
    const fraction = Math.min(1, Math.max(0, (event.clientX - box.left) / box.width));
    const target = Math.round((fraction * length) / TICKS_PER_BAR) * TICKS_PER_BAR;
    store.transport = await api.seek(target);
    store.entry = await api.setCursor(target);
  }

  function pointerDown(event: PointerEvent) {
    canvas.setPointerCapture(event.pointerId);
    jump(event);
  }

  function pointerMove(event: PointerEvent) {
    if (canvas.hasPointerCapture(event.pointerId)) jump(event);
  }

  async function key(event: KeyboardEvent) {
    const steps = { ArrowLeft: -1, ArrowRight: 1, PageUp: -4, PageDown: 4 }[event.key];
    if (steps === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    const target = Math.max(0, Math.min(length, tick + steps * TICKS_PER_BAR));
    store.transport = await api.seek(target);
    store.entry = await api.setCursor(target);
  }
</script>

<canvas
  bind:this={canvas}
  class="overview"
  tabindex="0"
  role="slider"
  aria-label={t.overviewLabel}
  aria-valuemin={0}
  aria-valuemax={length}
  aria-valuenow={tick}
  aria-valuetext={barAndBeat(tick)}
  onpointerdown={pointerDown}
  onpointermove={pointerMove}
  onkeydown={key}
></canvas>

<style>
  .overview {
    display: block;
    width: 100%;
    height: 44px;
    border-bottom: 1px solid var(--line);
    cursor: pointer;
    touch-action: none;
  }
</style>
