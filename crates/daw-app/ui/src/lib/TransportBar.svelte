<script lang="ts">
  import { api } from './api';
  import { report, store } from './store.svelte';

  const NOTE_NAMES = ['C', 'C♯/D♭', 'D', 'D♯/E♭', 'E', 'F', 'F♯/G♭', 'G', 'G♯/A♭', 'A', 'A♯/B♭', 'B'];

  const song = $derived(store.song);
  const transport = $derived(store.transport);
  const audio = $derived(transport?.audio);
  const audioOff = $derived(audio?.offMessage != null);

  async function togglePlay() {
    try {
      if (transport?.playing) {
        const [t, s] = await api.stop();
        store.transport = t;
        store.applySong(s);
      } else {
        store.transport = await api.play();
      }
    } catch (e) {
      report(e);
    }
  }

  async function record() {
    store.transport = await api.record().catch((e) => (report(e), store.transport));
  }

  async function toStart() {
    store.transport = await api.seek(0);
    store.entry = await api.setCursor(0);
  }

  async function setTempo(event: Event) {
    const value = Number((event.target as HTMLInputElement).value);
    if (value > 0) store.applySong(await api.setTempo(value));
  }

  async function setKey(root: number, minor: boolean) {
    store.applySong(await api.setKey(root, minor));
  }
</script>

<header class="bar" aria-label="Transport">
  <strong class="name">{store.project}</strong>

  <div class="group" role="group" aria-label="Play controls">
    <button
      onclick={togglePlay}
      disabled={audioOff}
      aria-pressed={transport?.playing ?? false}
      title="Play or stop (Space)"
    >
      {transport?.playing ? '■ Stop' : '▶ Play'}
    </button>
    <button
      onclick={record}
      disabled={audioOff || transport?.recording}
      aria-pressed={transport?.recording ?? false}
      title="Play and write what you play on the keyboard (R)"
    >
      ● Record
    </button>
    <button onclick={toStart} title="Back to the start (Home)" aria-label="Back to the start">⏮</button>
  </div>

  <output class="position" aria-label="Position">Bar {transport?.bar ?? 1}.{transport?.beat ?? 1}</output>

  <label>
    Speed
    <input
      class="tempo"
      type="number"
      min="20"
      max="400"
      step="1"
      value={song?.bpm}
      onchange={setTempo}
      aria-label="Speed, in beats per minute (BPM)"
    />
    BPM
  </label>

  <label>
    Key
    <select
      value={song?.key.root}
      onchange={(e) => setKey(Number(e.currentTarget.value), song?.key.mode === 'Minor')}
      aria-label="Key: its root note"
    >
      {#each NOTE_NAMES as name, root (root)}
        <option value={root}>{name}</option>
      {/each}
    </select>
    <select
      value={song?.key.mode}
      onchange={(e) => setKey(song?.key.root ?? 0, e.currentTarget.value === 'Minor')}
      aria-label="Key: major or minor"
    >
      <option value="Major">major</option>
      <option value="Minor">minor</option>
    </select>
  </label>

  <button
    aria-pressed={transport?.metronome ?? false}
    onclick={async () => (store.transport = await api.setMetronome(!transport?.metronome))}
    title="A click on every beat while playing. It's never in the export."
  >
    ♩ Click
  </button>

  <span class="plays">{transport?.plays}</span>

  <div class="group right">
    <button
      onclick={async () => store.applySong(await api.undo())}
      disabled={!song?.canUndo}
      title="Undo (Ctrl+Z)"
    >
      Undo
    </button>
    <button
      onclick={async () => store.applySong(await api.redo())}
      disabled={!song?.canRedo}
      title="Redo (Ctrl+Shift+Z)"
    >
      Redo
    </button>
    <button onclick={() => (store.exportOpen = true)} title="Save the song as a WAV file (Ctrl+E)">Export…</button>
  </div>

  <span class="audio" title="Buffer size, sample rate and how long sound takes to leave the computer">
    {#if audio && !audioOff}
      {audio.buffer} · {(audio.rate / 1000).toFixed(audio.rate % 1000 === 0 ? 0 : 1)} kHz · {audio.latencyMs.toFixed(1)} ms
      {#if audio.dropouts > 0}
        <strong class="dropouts">{audio.dropouts} dropouts</strong>
      {/if}
    {/if}
  </span>
</header>

{#if audio?.offMessage}
  <p class="banner" role="status">{audio.offMessage}</p>
{/if}
{#if audio?.projectRateDiffers}
  <p class="banner" role="status">
    This project is set to {audio.projectRateDiffers} Hz and the audio server runs at {audio.rate} Hz. It plays
    fine, and the export uses {audio.projectRateDiffers} Hz, so the two can differ very slightly.
  </p>
{/if}
{#if song?.saveError}
  <p class="banner" role="alert">{song.saveError}</p>
{/if}

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 14px;
    padding: 6px 10px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
  }

  .name {
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .group {
    display: flex;
    gap: 4px;
  }

  .right {
    margin-left: auto;
  }

  .position {
    min-width: 72px;
    font-variant-numeric: tabular-nums;
    font-weight: 600;
  }

  label {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--text-muted);
  }

  .tempo {
    width: 68px;
  }

  .plays,
  .audio {
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .dropouts {
    color: var(--danger);
  }

  .banner {
    margin: 0;
    padding: 6px 10px;
    background: var(--warning-bg);
    color: var(--warning-text);
    border-bottom: 1px solid var(--line);
  }
</style>
