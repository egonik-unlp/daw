<script lang="ts">
  import { api } from './api';
  import { num, t } from './i18n/index.svelte';
  import { SETTINGS_OPENER_ID } from './SettingsDialog.svelte';
  import { report, store } from './store.svelte';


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

<header class="bar" aria-label={t.transport}>
  <strong class="name">{store.project}</strong>

  <div class="group" role="group" aria-label={t.playControls}>
    <button
      onclick={togglePlay}
      disabled={audioOff}
      aria-pressed={transport?.playing ?? false}
      title={t.playTitle}
    >
      {transport?.playing ? t.stop : t.play}
    </button>
    <button
      onclick={record}
      disabled={audioOff || transport?.recording}
      aria-pressed={transport?.recording ?? false}
      title={t.recordTitle}
    >
      {t.record}
    </button>
    <button onclick={toStart} title={t.toStartTitle} aria-label={t.toStart}>⏮</button>
  </div>

  <output class="position" aria-label={t.position}>{t.barDotBeat(transport?.bar ?? 1, transport?.beat ?? 1)}</output>

  <label>
    {t.speed}
    <input
      class="tempo"
      type="number"
      min="20"
      max="400"
      step="1"
      value={song?.bpm}
      onchange={setTempo}
      aria-label={t.speedLabel}
    />
    {t.bpm}
  </label>

  <label>
    {t.key}
    <select
      value={song?.key.root}
      onchange={(e) => setKey(Number(e.currentTarget.value), song?.key.mode === 'Minor')}
      aria-label={t.keyRootLabel}
    >
      {#each t.rootNames as name, root (root)}
        <option value={root}>{name}</option>
      {/each}
    </select>
    <select
      value={song?.key.mode}
      onchange={(e) => setKey(song?.key.root ?? 0, e.currentTarget.value === 'Minor')}
      aria-label={t.keyModeLabel}
    >
      <option value="Major">{t.major}</option>
      <option value="Minor">{t.minor}</option>
    </select>
  </label>

  <button
    aria-pressed={transport?.metronome ?? false}
    onclick={async () => (store.transport = await api.setMetronome(!transport?.metronome))}
    title={t.clickTitle}
  >
    {t.click}
  </button>

  <span class="plays">{transport?.plays}</span>

  <div class="group right">
    <button
      onclick={async () => store.applySong(await api.undo())}
      disabled={!song?.canUndo}
      title={t.undoTitle}
    >
      {t.undo}
    </button>
    <button
      onclick={async () => store.applySong(await api.redo())}
      disabled={!song?.canRedo}
      title={t.redoTitle}
    >
      {t.redo}
    </button>
    <button onclick={() => (store.exportOpen = true)} title={t.exportTitle}>{t.exportButton}</button>
    <button id={SETTINGS_OPENER_ID} onclick={() => (store.settingsOpen = true)} title={t.settingsTitle}>
      {t.settingsButton}
    </button>
  </div>

  <span class="audio" title={t.audioTitle}>
    {#if audio && !audioOff}
      {audio.buffer} · {num(audio.rate / 1000, audio.rate % 1000 === 0 ? 0 : 1)} kHz · {num(audio.latencyMs, 1)} ms
      {#if audio.dropouts > 0}
        <strong class="dropouts">{t.dropouts(audio.dropouts)}</strong>
      {/if}
    {/if}
  </span>
</header>

{#if audio?.offMessage}
  <p class="banner" role="status">{audio.offMessage}</p>
{/if}
{#if audio?.projectRateDiffers}
  <p class="banner" role="status">{t.rateDiffers(String(audio.projectRateDiffers), String(audio.rate))}</p>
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
