// The 8-track timeline and the key path under test. The song and its position live in Rust, as
// they would in daw-app: this page only draws what it reads back.
const { invoke } = window.__TAURI__.core;

const KEY_NOTES = { KeyA: 60, KeyS: 62, KeyD: 64, KeyF: 65, KeyG: 67, KeyH: 69, KeyJ: 71 };
const COLOURS = ['#7aa2f7', '#9ece6a', '#e0af68', '#f7768e', '#bb9af7', '#7dcfff', '#ff9e64', '#c0caf5'];
const VISIBLE_BARS = 8;
const RULER = 24;
const WARM_UP_MS = 3000;

const canvas = document.getElementById('timeline');
const ctx = canvas.getContext('2d', { alpha: false });
const statusEl = document.getElementById('status');

let width = 0;
let height = 0;

function resize() {
  const scale = window.devicePixelRatio || 1;
  width = canvas.clientWidth;
  height = canvas.clientHeight;
  canvas.width = Math.round(width * scale);
  canvas.height = Math.round(height * scale);
  ctx.setTransform(scale, 0, 0, scale, 0, 0);
}

function firstAtOrAfter(starts, value) {
  let lo = 0;
  let hi = starts.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (starts[mid] < value) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

function draw(tracks, position16ths) {
  const pxPer16th = width / (VISIBLE_BARS * 16);
  // The playhead holds mid-view, so every note moves on every frame.
  const viewStart = Math.max(0, position16ths - VISIBLE_BARS * 8);
  const viewEnd = viewStart + VISIBLE_BARS * 16;
  const laneHeight = (height - RULER) / tracks.length;
  const x = (s) => (s - viewStart) * pxPer16th;

  ctx.fillStyle = '#16181c';
  ctx.fillRect(0, 0, width, height);

  ctx.font = '12px system-ui, sans-serif';
  for (let s = Math.floor(viewStart / 4) * 4; s <= viewEnd; s += 4) {
    const isBar = s % 16 === 0;
    ctx.fillStyle = isBar ? '#3b4048' : '#24272c';
    ctx.fillRect(x(s), RULER, 1, height - RULER);
    if (isBar) {
      ctx.fillStyle = '#c8ccd4';
      ctx.fillText(String(s / 16 + 1), x(s) + 4, 16);
    }
  }

  tracks.forEach((track, t) => {
    const top = RULER + t * laneHeight;
    ctx.fillStyle = '#2a2d33';
    ctx.fillRect(0, top + laneHeight - 1, width, 1);
    ctx.fillStyle = COLOURS[t % COLOURS.length];
    const rowHeight = (laneHeight - 2) / 48;
    const from = Math.max(0, firstAtOrAfter(track.starts, viewStart) - 32);
    for (let i = from; i < track.starts.length && track.starts[i] < viewEnd; i++) {
      const start = track.starts[i];
      const len = track.lens[i];
      if (start + len < viewStart) continue;
      const row = (track.midis[i] - 24) % 48;
      ctx.fillRect(x(start), top + (47 - row) * rowHeight, Math.max(1, len * pxPer16th - 1), Math.max(2, rowHeight));
    }
    ctx.fillStyle = '#c8ccd4';
    ctx.fillText(`Track ${t + 1}`, 6, top + 14);
  });

  ctx.fillStyle = '#ffffff';
  ctx.fillRect(x(position16ths), 0, 2, height);
}

function splitTracks(flat, count) {
  const tracks = Array.from({ length: count }, () => ({ starts: [], lens: [], midis: [] }));
  for (let i = 0; i < flat.length; i += 4) {
    const track = tracks[flat[i]];
    track.midis.push(flat[i + 1]);
    track.starts.push(flat[i + 2]);
    track.lens.push(flat[i + 3]);
  }
  return tracks;
}

function listenForKeys() {
  window.addEventListener('keydown', (e) => {
    if (e.repeat) return;
    const midi = KEY_NOTES[e.code];
    if (midi !== undefined) invoke('note_on', { midi });
  });
  window.addEventListener('keyup', (e) => {
    const midi = KEY_NOTES[e.code];
    if (midi !== undefined) invoke('note_off', { midi });
  });
}

async function start() {
  const info = await invoke('run_info');
  const tracks = splitTracks(await invoke('song_notes'), info.tracks);
  const framesPer16th = (60 / info.bpm / 4) * info.rate;

  resize();
  window.addEventListener('resize', resize);
  listenForKeys();

  const measuringFrames = info.frameSeconds > 0;
  const samples = [];
  let last = 0;
  let warmUpEnd = 0;
  let measuring = false;
  let measureEnd = 0;
  let position = 0;
  let heard = 0;
  let pollPending = false;

  function pollEngine() {
    if (pollPending) return;
    pollPending = true;
    invoke('poll').then(([pos, , notes]) => {
      position = pos;
      heard = notes;
      pollPending = false;
    });
  }

  function showKeyProgress() {
    statusEl.textContent = `Press A S D F G H J, one at a time: ${heard} / ${info.keysTarget}`;
  }

  function frame(now) {
    pollEngine();
    const before = performance.now();
    draw(tracks, position / framesPer16th);
    const drawn = performance.now() - before;

    if (measuringFrames) {
      if (!warmUpEnd) warmUpEnd = now + WARM_UP_MS;
      if (!measuring && now >= warmUpEnd) {
        measuring = true;
        measureEnd = now + info.frameSeconds * 1000;
        invoke('measurement_started');
      } else if (measuring) {
        samples.push(now - last, drawn);
        if (now >= measureEnd) {
          statusEl.textContent = 'Writing results';
          // Taken after the last frame, so the read-back can't disturb the measurement.
          invoke('save_snapshot', { dataUrl: canvas.toDataURL('image/png') })
            .finally(() => invoke('finish_frames', { frames: samples }));
          return;
        }
      }
      statusEl.textContent = measuring
        ? `Measuring: ${Math.ceil((measureEnd - now) / 1000)} s left`
        : 'Warming up';
    } else {
      showKeyProgress();
    }
    last = now;
    requestAnimationFrame(frame);
  }

  if (info.playing) {
    requestAnimationFrame(frame);
  } else {
    // Stopped transport: nothing moves, so the page stays idle like the real app would.
    draw(tracks, 0);
    setInterval(() => {
      pollEngine();
      showKeyProgress();
    }, 100);
  }
}

start();
