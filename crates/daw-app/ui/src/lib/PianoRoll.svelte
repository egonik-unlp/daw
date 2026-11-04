<script lang="ts">
  import { onMount } from 'svelte';

  import { api, type ChordView, type NoteView } from './api';
  import ChordDialog from './ChordDialog.svelte';
  import { fitCanvas, onThemeChange, readColors, type Colors } from './colors';
  import {
    CHORD_ROW_HEIGHT,
    GUTTER_WIDTH,
    ROW_HEIGHT,
    RULER_HEIGHT,
    STRENGTH_HEIGHT,
    TOP_PITCH,
    floorTick,
    noteAt,
    notesBottom,
    pitchOfY,
    regionAt,
    snapTick,
    ticksInView,
    tickOfX,
    xOfTick,
    yOfPitch,
    type View,
  } from './geometry';
  import { DEFAULT_BARS, TICKS_PER_BAR, TICKS_PER_BEAT, barAndBeat, report, store } from './store.svelte';

  const MOUSE_PREVIEW_KEY = 1;
  const DEFAULT_LEN_BEATS = 1;
  const MIN_TICKS_PER_PIXEL = 0.5;
  const MAX_TICKS_PER_PIXEL = 60;

  let canvas: HTMLCanvasElement;
  let colors: Colors;
  let pattern: CanvasPattern | null = null;

  let width = $state(800);
  let height = $state(400);
  let startTick = $state(0);
  let ticksPerPixel = $state(8);
  let scrollY = $state(0);

  const chords = $derived(store.song?.chords ?? []);
  const chordRow = $derived(store.chordRowOpen || chords.length > 0);
  const top = $derived(RULER_HEIGHT + (chordRow ? CHORD_ROW_HEIGHT : 0));
  const view = $derived<View>({ width, height, startTick, ticksPerPixel, scrollY, top });
  const track = $derived(store.currentTrack());
  const notes = $derived(track?.notes ?? []);
  const grid = $derived(store.entry?.gridTicks ?? TICKS_PER_BEAT / 4);
  const snap = $derived(store.entry?.snap ?? true);
  const cursor = $derived(store.entry?.cursor ?? 0);
  const playhead = $derived(store.transport?.tick ?? 0);

  // ---- Drawing ----

  function makePattern(ctx: CanvasRenderingContext2D) {
    const tile = document.createElement('canvas');
    tile.width = 8;
    tile.height = 8;
    const t = tile.getContext('2d')!;
    t.fillStyle = colors['row-out-of-key'];
    t.fillRect(0, 0, 8, 8);
    t.strokeStyle = colors['row-pattern'];
    t.beginPath();
    t.moveTo(0, 8);
    t.lineTo(8, 0);
    t.stroke();
    pattern = ctx.createPattern(tile, 'repeat');
  }

  function drawRows(ctx: CanvasRenderingContext2D, v: View) {
    const key = store.song?.key;
    const bottom = notesBottom(v);
    const first = pitchOfY(v, v.top);
    const last = pitchOfY(v, bottom - 1);
    for (let pitch = first; pitch >= last; pitch--) {
      const y = yOfPitch(v, pitch);
      const inKey = key?.inKey[pitch % 12] ?? true;
      ctx.fillStyle = inKey ? colors['row-in-key'] : (pattern ?? colors['row-out-of-key']);
      ctx.fillRect(GUTTER_WIDTH, y, v.width - GUTTER_WIDTH, ROW_HEIGHT);
      ctx.fillStyle = colors['grid-step'];
      ctx.fillRect(GUTTER_WIDTH, y + ROW_HEIGHT - 1, v.width - GUTTER_WIDTH, 1);
    }
  }

  function drawGridLines(ctx: CanvasRenderingContext2D, v: View) {
    const bottom = notesBottom(v);
    const end = v.startTick + ticksInView(v);
    const pixelsPerGrid = grid / v.ticksPerPixel;
    const step = pixelsPerGrid >= 6 ? grid : pixelsPerGrid * 4 >= 6 ? TICKS_PER_BEAT : TICKS_PER_BAR;
    for (let t = Math.floor(v.startTick / step) * step; t <= end; t += step) {
      const x = Math.round(xOfTick(v, t));
      if (x < GUTTER_WIDTH) continue;
      const isBar = t % TICKS_PER_BAR === 0;
      const isBeat = t % TICKS_PER_BEAT === 0;
      ctx.fillStyle = isBar ? colors['grid-bar'] : isBeat ? colors['grid-beat'] : colors['grid-step'];
      ctx.fillRect(x, v.top, 1, bottom - v.top);
    }
  }

  /** The stretch of the song each chord covers: until the next one, or past the end of the view. */
  function chordSpans(v: View): { chord: ChordView; from: number; to: number }[] {
    const end = v.startTick + ticksInView(v);
    const spans = [];
    for (let i = 0; i < chords.length; i++) {
      const from = chords[i].start;
      const to = chords[i + 1]?.start ?? end;
      if (to > v.startTick && from < end) spans.push({ chord: chords[i], from, to });
    }
    return spans;
  }

  /** Chord tones get a tint and a diamond, and in-key notes that are tense get a dot, so neither
   *  depends on colour alone. Out-of-key rows keep their pattern and can still take notes. */
  function drawChordHints(ctx: CanvasRenderingContext2D, v: View) {
    const key = store.song?.key;
    const bottom = notesBottom(v);
    const first = pitchOfY(v, v.top);
    const last = pitchOfY(v, bottom - 1);
    ctx.save();
    ctx.beginPath();
    ctx.rect(GUTTER_WIDTH, v.top, v.width - GUTTER_WIDTH, bottom - v.top);
    ctx.clip();
    ctx.font = '9px system-ui, sans-serif';
    ctx.textBaseline = 'middle';
    for (const { chord, from, to } of chordSpans(v)) {
      const left = xOfTick(v, from);
      const right = xOfTick(v, to);
      for (let pitch = first; pitch >= last; pitch--) {
        const y = yOfPitch(v, pitch);
        const pc = pitch % 12;
        if (chord.tones[pc]) {
          ctx.fillStyle = colors['row-stable'];
          ctx.fillRect(left, y, right - left, ROW_HEIGHT - 1);
          ctx.fillStyle = colors.text;
          ctx.fillText('◆', Math.max(left, GUTTER_WIDTH) + 3, y + ROW_HEIGHT / 2);
        } else if (key?.inKey[pc]) {
          ctx.fillStyle = colors['text-muted'];
          ctx.fillText('·', Math.max(left, GUTTER_WIDTH) + 5, y + ROW_HEIGHT / 2);
        }
      }
    }
    ctx.restore();
  }

  function drawChordRow(ctx: CanvasRenderingContext2D, v: View) {
    ctx.fillStyle = colors.panel;
    ctx.fillRect(0, RULER_HEIGHT, v.width, CHORD_ROW_HEIGHT);
    ctx.font = '11px system-ui, sans-serif';
    ctx.textBaseline = 'middle';
    const middle = RULER_HEIGHT + CHORD_ROW_HEIGHT / 2;
    ctx.fillStyle = colors['text-muted'];
    ctx.fillText('Chords', 6, middle);
    ctx.save();
    ctx.beginPath();
    ctx.rect(GUTTER_WIDTH, RULER_HEIGHT, v.width - GUTTER_WIDTH, CHORD_ROW_HEIGHT);
    ctx.clip();
    ctx.font = '700 13px system-ui, sans-serif';
    for (const { chord, from } of chordSpans(v)) {
      const x = xOfTick(v, from);
      ctx.fillStyle = colors.line;
      ctx.fillRect(x, RULER_HEIGHT, 1, CHORD_ROW_HEIGHT);
      ctx.fillStyle = colors.text;
      ctx.fillText(chord.name, x + 4, middle);
    }
    ctx.restore();
    ctx.fillStyle = colors.line;
    ctx.fillRect(0, v.top - 1, v.width, 1);
  }

  function drawNotes(ctx: CanvasRenderingContext2D, v: View) {
    ctx.save();
    ctx.beginPath();
    ctx.rect(GUTTER_WIDTH, v.top, v.width - GUTTER_WIDTH, notesBottom(v) - v.top);
    ctx.clip();
    for (const note of notes) {
      const x = xOfTick(v, note.start);
      const w = Math.max(3, note.len / v.ticksPerPixel - 1);
      if (x + w < GUTTER_WIDTH || x > v.width) continue;
      const y = yOfPitch(v, note.pitch);
      const selected = store.selectedNotes.has(note.id);
      ctx.fillStyle = selected ? colors['note-selected'] : colors.note;
      ctx.fillRect(x, y + 1, w, ROW_HEIGHT - 2);
      ctx.strokeStyle = selected ? colors.text : colors['note-edge'];
      ctx.lineWidth = selected ? 2 : 1;
      ctx.strokeRect(x + 0.5, y + 1.5, w - 1, ROW_HEIGHT - 3);
    }
    ctx.restore();
  }

  function drawGutter(ctx: CanvasRenderingContext2D, v: View) {
    const bottom = notesBottom(v);
    ctx.fillStyle = colors.panel;
    ctx.fillRect(0, v.top, GUTTER_WIDTH, bottom - v.top);
    const key = store.song?.key;
    ctx.font = '11px system-ui, sans-serif';
    ctx.textBaseline = 'middle';
    const first = pitchOfY(v, v.top);
    const last = pitchOfY(v, bottom - 1);
    for (let pitch = first; pitch >= last; pitch--) {
      const inKey = key?.inKey[pitch % 12] ?? true;
      const isRoot = key?.root === pitch % 12;
      ctx.fillStyle = inKey ? colors.text : colors['text-muted'];
      ctx.font = `${isRoot ? '700 ' : ''}11px system-ui, sans-serif`;
      ctx.fillText(key?.pitchNames[pitch] ?? '', 6, yOfPitch(v, pitch) + ROW_HEIGHT / 2);
    }
    ctx.fillStyle = colors.line;
    ctx.fillRect(GUTTER_WIDTH - 1, v.top, 1, bottom - v.top);
  }

  function drawRuler(ctx: CanvasRenderingContext2D, v: View) {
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

  function drawStrength(ctx: CanvasRenderingContext2D, v: View) {
    const top = notesBottom(v);
    ctx.fillStyle = colors.panel;
    ctx.fillRect(0, top, v.width, STRENGTH_HEIGHT);
    ctx.fillStyle = colors.line;
    ctx.fillRect(0, top, v.width, 1);
    ctx.fillStyle = colors['text-muted'];
    ctx.font = '11px system-ui, sans-serif';
    ctx.textBaseline = 'middle';
    ctx.fillText('Strength', 4, top + STRENGTH_HEIGHT / 2);
    for (const note of notes) {
      const x = xOfTick(v, note.start);
      if (x < GUTTER_WIDTH || x > v.width) continue;
      const h = note.strength * (STRENGTH_HEIGHT - 8);
      ctx.fillStyle = store.selectedNotes.has(note.id) ? colors['note-selected'] : colors.note;
      ctx.fillRect(x, v.height - 2 - h, 4, h);
    }
  }

  function drawMarkers(ctx: CanvasRenderingContext2D, v: View) {
    const bottom = notesBottom(v);
    const cursorX = xOfTick(v, cursor);
    if (cursorX >= GUTTER_WIDTH) {
      ctx.fillStyle = colors.cursor;
      ctx.fillRect(cursorX - 1, v.top, store.noteEntry ? 3 : 2, bottom - v.top);
      // A triangle as well as a colour, so the cursor is never told apart by colour alone.
      ctx.beginPath();
      ctx.moveTo(cursorX - 6, RULER_HEIGHT - 8);
      ctx.lineTo(cursorX + 6, RULER_HEIGHT - 8);
      ctx.lineTo(cursorX, RULER_HEIGHT);
      ctx.fill();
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
    if (!pattern) makePattern(ctx);
    const v = { ...view, width: size.width, height: size.height };
    ctx.clearRect(0, 0, v.width, v.height);
    drawRows(ctx, v);
    drawChordHints(ctx, v);
    drawGridLines(ctx, v);
    drawNotes(ctx, v);
    drawGutter(ctx, v);
    drawRuler(ctx, v);
    if (chordRow) drawChordRow(ctx, v);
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
    void [view, notes, chords, cursor, playhead, grid, store.selectedNotes, store.noteEntry, store.song?.key];
    requestDraw();
  });

  // The overview marks what's shown here.
  $effect(() => {
    store.viewStart = startTick;
    store.viewEnd = startTick + ticksInView(view);
  });

  // While playing, the view turns the page when the playhead reaches its edge.
  $effect(() => {
    if (!store.transport?.playing) return;
    const inView = ticksInView(view);
    if (playhead < startTick || playhead >= startTick + inView) {
      startTick = Math.floor(playhead / TICKS_PER_BAR) * TICKS_PER_BAR;
    }
  });

  // The cursor stays visible while writing from the keyboard.
  $effect(() => {
    const inView = ticksInView(view);
    if (cursor < startTick) {
      startTick = Math.floor(cursor / TICKS_PER_BAR) * TICKS_PER_BAR;
    } else if (cursor >= startTick + inView - TICKS_PER_BEAT) {
      startTick = Math.floor(cursor / TICKS_PER_BAR) * TICKS_PER_BAR;
    }
  });

  onMount(() => {
    colors = readColors();
    const { width: w, height: h } = fitCanvas(canvas);
    width = w;
    height = h;
    ticksPerPixel = (DEFAULT_BARS * TICKS_PER_BAR) / Math.max(1, w - GUTTER_WIDTH);
    // Start around middle C: the row for the G above it near the top.
    scrollY = (TOP_PITCH - 79) * ROW_HEIGHT;
    draw();
    const stopWatching = onThemeChange(() => {
      colors = readColors();
      pattern = null;
      requestDraw();
    });
    const resize = new ResizeObserver(requestDraw);
    resize.observe(canvas);
    return () => {
      stopWatching();
      resize.disconnect();
    };
  });

  // ---- Mouse ----

  type Drag =
    | { kind: 'length'; id: number; start: number }
    | { kind: 'move'; id: number; grabOffset: number; pitch: number; start: number }
    | { kind: 'strength' }
    | { kind: 'ruler' };

  let drag: Drag | null = null;
  let previewing = false;

  function point(event: MouseEvent) {
    const box = canvas.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }

  function hearOn(pitch: number) {
    if (track) {
      api.previewOn(MOUSE_PREVIEW_KEY, track.id, pitch);
      previewing = true;
    }
  }

  function hearOff() {
    if (previewing) {
      api.previewOff(MOUSE_PREVIEW_KEY);
      previewing = false;
    }
  }

  function select(id: number, additive: boolean) {
    if (additive) {
      const next = new Set(store.selectedNotes);
      if (!next.delete(id)) next.add(id);
      store.selectedNotes = next;
    } else if (!store.selectedNotes.has(id)) {
      store.selectedNotes = new Set([id]);
    }
  }

  async function addNoteAt(tick: number, pitch: number) {
    if (!track) return;
    const start = floorTick(tick, grid, snap);
    const len = snap ? grid : DEFAULT_LEN_BEATS * TICKS_PER_BEAT;
    hearOn(pitch);
    await api.beginGesture();
    const [id, song] = await api.addNote(track.id, { pitch, start, len });
    store.applySong(song);
    store.selectedNotes = new Set([id]);
    drag = { kind: 'length', id, start };
    announceNote(pitch, start);
  }

  async function setStrengthAt(x: number, y: number) {
    if (!track) return;
    const tick = tickOfX(view, x);
    const nearest = notes.reduce<NoteView | null>((best, n) => {
      const distance = Math.abs(n.start - tick);
      return best === null || distance < Math.abs(best.start - tick) ? n : best;
    }, null);
    if (!nearest || Math.abs(xOfTick(view, nearest.start) - x) > 12) return;
    const top = notesBottom(view) + 4;
    const strength = Math.max(0, Math.min(1, 1 - (y - top) / (STRENGTH_HEIGHT - 8)));
    store.applySong(await api.changeNote(track.id, nearest.id, { strength }));
  }

  async function pointerDown(event: PointerEvent) {
    if (!track || event.button !== 0) return;
    canvas.setPointerCapture(event.pointerId);
    const { x, y } = point(event);
    try {
      switch (regionAt(view, x, y)) {
        case 'ruler': {
          drag = { kind: 'ruler' };
          await moveTo(tickOfX(view, x));
          break;
        }
        case 'strength': {
          drag = { kind: 'strength' };
          await api.beginGesture();
          await setStrengthAt(x, y);
          break;
        }
        case 'chords': {
          if (x >= GUTTER_WIDTH) editingChordAt = chordPlace(tickOfX(view, x));
          break;
        }
        case 'notes': {
          const hit = noteAt(view, notes, x, y);
          if (hit) {
            select(hit.note.id, event.shiftKey || event.ctrlKey);
            await api.beginGesture();
            hearOn(hit.note.pitch);
            describeSelection();
            drag = hit.onEnd
              ? { kind: 'length', id: hit.note.id, start: hit.note.start }
              : {
                  kind: 'move',
                  id: hit.note.id,
                  grabOffset: tickOfX(view, x) - hit.note.start,
                  pitch: hit.note.pitch,
                  start: hit.note.start,
                };
          } else {
            store.selectedNotes = new Set();
            await addNoteAt(tickOfX(view, x), pitchOfY(view, y));
          }
          break;
        }
        case 'gutter': {
          hearOn(pitchOfY(view, y));
          break;
        }
      }
    } catch (e) {
      report(e);
    }
  }

  async function pointerMove(event: PointerEvent) {
    const { x, y } = point(event);
    if (!drag) {
      const overNotes = regionAt(view, x, y) === 'notes';
      const hit = overNotes ? noteAt(view, notes, x, y) : null;
      canvas.style.cursor = hit?.onEnd ? 'ew-resize' : hit ? 'grab' : 'default';
      return;
    }
    if (!track) return;
    switch (drag.kind) {
      case 'ruler':
        await moveTo(tickOfX(view, x));
        break;
      case 'strength':
        await setStrengthAt(x, y);
        break;
      case 'length': {
        const end = snapTick(tickOfX(view, x), grid, snap);
        const len = Math.max(snap ? grid : 1, end - drag.start);
        store.applySong(await api.changeNote(track.id, drag.id, { len }));
        break;
      }
      case 'move': {
        const start = snapTick(tickOfX(view, x) - drag.grabOffset, grid, snap);
        const pitch = pitchOfY(view, y);
        if (pitch !== drag.pitch) {
          hearOff();
          hearOn(pitch);
        }
        if (pitch !== drag.pitch || start !== drag.start) {
          drag.pitch = pitch;
          drag.start = start;
          store.applySong(await api.changeNote(track.id, drag.id, { pitch, start }));
        }
        break;
      }
    }
  }

  async function pointerUp() {
    const finished = drag;
    drag = null;
    hearOff();
    if (finished && finished.kind !== 'ruler') {
      await api.endGesture();
      describeSelection();
    }
  }

  async function contextMenu(event: MouseEvent) {
    event.preventDefault();
    if (!track) return;
    const { x, y } = point(event);
    if (regionAt(view, x, y) === 'chords') {
      const here = tickOfX(view, x);
      const chord = [...chords].reverse().find((c) => c.start <= here);
      if (chord) store.applySong(await api.removeChord(chord.start));
      return;
    }
    const hit = regionAt(view, x, y) === 'notes' ? noteAt(view, notes, x, y) : null;
    if (hit) store.applySong(await api.deleteNotes(track.id, [hit.note.id]));
  }

  function wheel(event: WheelEvent) {
    event.preventDefault();
    if (event.ctrlKey) {
      const { x } = point(event);
      const anchor = tickOfX(view, x);
      const next = ticksPerPixel * Math.exp(event.deltaY * 0.002);
      ticksPerPixel = Math.max(MIN_TICKS_PER_PIXEL, Math.min(MAX_TICKS_PER_PIXEL, next));
      startTick = Math.max(0, anchor - (x - GUTTER_WIDTH) * ticksPerPixel);
    } else if (event.shiftKey || Math.abs(event.deltaX) > Math.abs(event.deltaY)) {
      const delta = event.shiftKey ? event.deltaY : event.deltaX;
      startTick = Math.max(0, startTick + delta * ticksPerPixel);
    } else {
      const rows = (TOP_PITCH + 1) * ROW_HEIGHT;
      const visible = notesBottom(view) - top;
      scrollY = Math.max(0, Math.min(rows - visible, scrollY + event.deltaY));
    }
  }

  // ---- Chords ----

  /** Where a chord placed here would start, or `null` while no chord is being edited. */
  let editingChordAt = $state<number | null>(null);

  /** A chord change falls on a beat, or on the start of the chord already covering this spot. */
  function chordPlace(tick: number): number {
    const beat = Math.floor(Math.max(0, tick) / TICKS_PER_BEAT) * TICKS_PER_BEAT;
    const sameBeat = chords.find((c) => Math.floor(c.start / TICKS_PER_BEAT) * TICKS_PER_BEAT === beat);
    return sameBeat?.start ?? beat;
  }

  function toggleChordRow() {
    store.chordRowOpen = !chordRow;
  }

  // ---- Keyboard ----

  async function moveTo(tick: number) {
    const target = snapTick(tick, grid, snap);
    store.entry = await api.setCursor(target);
    store.transport = await api.seek(target);
  }

  function announceNote(pitch: number, tick: number) {
    const key = store.song?.key;
    const inKey = key?.inKey[pitch % 12] ? 'in key' : 'out of key';
    store.announcement = `${key?.pitchNames[pitch]}, ${barAndBeat(tick)}, ${inKey}`;
  }

  export function selected(): NoteView[] {
    return notes.filter((n) => store.selectedNotes.has(n.id));
  }

  let description = $state('');
  async function describeSelection() {
    const chosen = selected();
    if (chosen.length === 0) {
      description = '';
    } else if (chosen.length === 1) {
      description = await api.describePitch(chosen[0].pitch, chosen[0].start);
    } else {
      description = `${chosen.length} notes selected`;
    }
    if (description) store.announcement = description;
  }

  $effect(() => {
    void store.selectedNotes;
    void store.song?.key;
    void chords;
    describeSelection();
  });

  /** Keyboard editing of what's selected, for doing everything without a mouse. */
  async function editSelected(change: (n: NoteView) => Partial<NoteView>) {
    if (!track) return;
    await api.beginGesture();
    for (const note of selected()) {
      store.applySong(await api.changeNote(track.id, note.id, change(note)));
    }
    await api.endGesture();
    describeSelection();
  }

  async function selectAtCursor() {
    const at = notes.filter((n) => n.start <= cursor && cursor < n.start + n.len);
    if (at.length === 0) {
      store.selectedNotes = new Set();
      store.announcement = `No note at ${barAndBeat(cursor)}`;
      return;
    }
    const index = at.findIndex((n) => store.selectedNotes.has(n.id));
    store.selectedNotes = new Set([at[(index + 1) % at.length].id]);
  }

  async function keyDown(event: KeyboardEvent) {
    if (!track) return;
    // In keyboard entry, the window's handler owns the keys, and Esc must always get there.
    if (store.noteEntry) return;
    let handled = true;
    const hasSelection = store.selectedNotes.size > 0;
    switch (event.key) {
      case 'ArrowUp':
        if (hasSelection) await editSelected((n) => ({ pitch: Math.min(127, n.pitch + 1) }));
        else scrollY = Math.max(0, scrollY - ROW_HEIGHT);
        break;
      case 'ArrowDown':
        if (hasSelection) await editSelected((n) => ({ pitch: Math.max(0, n.pitch - 1) }));
        else scrollY += ROW_HEIGHT;
        break;
      case 'ArrowLeft':
        if (event.shiftKey && hasSelection) await editSelected((n) => ({ start: Math.max(0, n.start - grid) }));
        else await stepCursor(-1);
        break;
      case 'ArrowRight':
        if (event.shiftKey && hasSelection) await editSelected((n) => ({ start: n.start + grid }));
        else await stepCursor(1);
        break;
      case 'Enter':
        await selectAtCursor();
        break;
      case ',':
        await editSelected((n) => ({ len: Math.max(grid, n.len - grid) }));
        break;
      case '.':
        await editSelected((n) => ({ len: n.len + grid }));
        break;
      case '-':
        await editSelected((n) => ({ strength: Math.max(0, n.strength - 0.1) }));
        break;
      case '=':
        await editSelected((n) => ({ strength: Math.min(1, n.strength + 0.1) }));
        break;
      case 'Delete':
      case 'Backspace':
        if (hasSelection) store.applySong(await api.deleteNotes(track.id, [...store.selectedNotes]));
        break;
      case 'Escape':
        store.selectedNotes = new Set();
        break;
      case 'c':
        store.chordRowOpen = true;
        editingChordAt = chordPlace(cursor);
        break;
      default:
        if (event.ctrlKey && event.key === 'a') {
          store.selectedNotes = new Set(notes.map((n) => n.id));
        } else {
          handled = false;
        }
    }
    if (handled) {
      event.preventDefault();
      event.stopPropagation();
    }
  }

  export async function stepCursor(steps: number) {
    store.entry = await api.moveCursor(steps);
    const here = store.entry.cursor;
    const under = notes.find((n) => n.start <= here && here < n.start + n.len);
    store.announcement = under
      ? `${store.song?.key.pitchNames[under.pitch]} at ${barAndBeat(here)}`
      : barAndBeat(here);
    if (!store.transport?.playing) store.transport = await api.seek(here);
  }

  async function setGrid(event: Event) {
    const value = Number((event.target as HTMLSelectElement).value);
    store.entry = value === 0 ? await api.setGrid(grid, false) : await api.setGrid(value, true);
  }
</script>

<section class="roll" aria-label="Piano roll">
  <div class="tools">
    <label>
      Grid
      <select value={snap ? grid : 0} onchange={setGrid} aria-label="Grid that notes snap to">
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
      title="Hear each note as you place or select it"
    >
      Hear notes
    </button>
    <button
      aria-pressed={store.noteEntry}
      onclick={() => (store.noteEntry = !store.noteEntry)}
      title="Write notes from the keyboard (K)"
    >
      Keyboard entry
    </button>
    <button
      aria-pressed={chordRow}
      disabled={chords.length > 0}
      onclick={toggleChordRow}
      title="Show a row for chords above the notes. It's optional, and chords never write notes."
    >
      Chords
    </button>
    <p class="hint" id="roll-help">
      Click to add a note, drag its end to resize, drag it to move, right-click to delete. With this area
      focused: arrows move the cursor, Enter selects the note there, up and down change its pitch.
    </p>
  </div>
  <!-- The rules below don't know that `application` is the right role for a focusable surface that
       handles its own keys. Everything on it can be reached with the arrows and Enter. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="surface"
    tabindex="0"
    role="application"
    aria-label={`Piano roll for ${track?.name ?? 'no track'}. ${notes.length} notes.`}
    aria-describedby="roll-help"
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
  <p class="details" aria-label="About the selection">
    <span>{description || 'Select a note to see what it is in this key.'}</span>
    {#if chordRow}
      <span class="legend">
        Click the chord row to place a chord, or press C. Right-click removes one.
        {#if chords.length > 0}◆ stable over this chord · · tense over it · striped: out of key, still allowed{/if}
      </span>
    {/if}
  </p>
</section>

{#if editingChordAt !== null}
  <ChordDialog start={editingChordAt} onClose={() => (editingChordAt = null)} />
{/if}

<style>
  .roll {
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

  .details {
    margin: 0;
    padding: 4px 10px;
    background: var(--panel);
    border-top: 1px solid var(--line);
    min-height: 28px;
    display: flex;
    justify-content: space-between;
    gap: 16px;
  }

  .legend {
    color: var(--text-muted);
    font-size: 12px;
  }
</style>
