<script lang="ts">
  import { onMount } from 'svelte';

  import { api, type AppState } from './lib/api';
  import { t } from './lib/i18n/index.svelte';
  import AutomationPanel from './lib/AutomationPanel.svelte';
  import DrumGrid from './lib/DrumGrid.svelte';
  import DrumSoundPanel from './lib/DrumSoundPanel.svelte';
  import ExportDialog from './lib/ExportDialog.svelte';
  import MixPanel from './lib/MixPanel.svelte';
  import NoteEntryBanner from './lib/NoteEntryBanner.svelte';
  import PianoRoll from './lib/PianoRoll.svelte';
  import SettingsDialog from './lib/SettingsDialog.svelte';
  import SongOverview from './lib/SongOverview.svelte';
  import SoundPanel from './lib/SoundPanel.svelte';
  import StartScreen from './lib/StartScreen.svelte';
  import { report, store } from './lib/store.svelte';
  import TrackList from './lib/TrackList.svelte';
  import TransportBar from './lib/TransportBar.svelte';

  const STOPPED_POLL_MS = 500;
  /** Meters keep moving for this long after a stop, while the sound fades. */
  const TAIL_POLL_MS = 1500;

  let roll = $state<PianoRoll>();
  let grid = $state<DrumGrid>();

  const isDrums = $derived(store.currentTrack()?.kind === 'Drums');
  const panel = $derived(store.panel);

  // Keyboard entry writes notes of a scale, which a drum track doesn't have.
  $effect(() => {
    if (isDrums && store.noteEntry) {
      store.noteEntry = false;
      api.releaseKeys().then((song) => store.applySong(song));
    }
  });

  function stepCursor(steps: number) {
    return isDrums ? grid?.stepCursor(steps) : roll?.stepCursor(steps);
  }

  async function toggleTrackSetting(id: string) {
    const track = store.currentTrack();
    if (!track) return;
    const on = store.param(track, id) >= 0.5;
    store.applySong(await api.setParam(track.id, id, on ? 0 : 1));
  }

  function apply(state: AppState) {
    store.project = state.project;
    store.tracks = new Map();
    store.selectedTrack = null;
    store.applySong(state.song);
    store.transport = state.transport;
    store.entry = state.entry;
  }

  function isTyping(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    if (target.matches('input[type="range"]')) return false;
    return target.matches('input, select, textarea') || target.closest('dialog') !== null;
  }

  async function togglePlay() {
    if (store.transport?.playing) {
      const [t, s] = await api.stop();
      store.transport = t;
      store.applySong(s);
    } else {
      store.transport = await api.play();
    }
  }

  async function shortcut(event: KeyboardEvent): Promise<boolean> {
    const ctrl = event.ctrlKey || event.metaKey;
    if (ctrl && event.code === 'KeyZ') {
      store.applySong(await (event.shiftKey ? api.redo() : api.undo()));
      return true;
    }
    if (ctrl && event.code === 'KeyE') {
      store.exportOpen = true;
      return true;
    }
    if (ctrl || event.altKey) return false;
    switch (event.code) {
      case 'Space':
        await togglePlay();
        return true;
      case 'Home':
        store.transport = await api.seek(0);
        store.entry = await api.setCursor(0);
        return true;
      case 'ArrowLeft':
        await stepCursor(-1);
        return true;
      case 'ArrowRight':
        await stepCursor(1);
        return true;
    }
    if (store.noteEntry) return false;
    switch (event.code) {
      case 'KeyM':
        await toggleTrackSetting('mix/mute');
        return true;
      case 'KeyS':
        await toggleTrackSetting('mix/solo');
        return true;
      case 'Digit1':
        store.panel = 'notes';
        return true;
      case 'Digit2':
        store.panel = 'sound';
        return true;
      case 'Digit3':
        store.panel = 'mix';
        return true;
      case 'Digit4':
        store.panel = 'automation';
        return true;
      case 'KeyK':
        if (isDrums) {
          store.announcement = t.keyboardEntryOnDrums;
          return true;
        }
        if (event.shiftKey) store.entry = await api.setEntryMode(store.entry?.mode !== 'chromatic');
        store.noteEntry = true;
        return true;
      case 'KeyR':
        store.transport = await api.record();
        return true;
    }
    return false;
  }

  async function noteEntryKey(event: KeyboardEvent): Promise<boolean> {
    if (event.ctrlKey || event.altKey || event.metaKey) return false;
    if (event.code === 'Escape') {
      store.noteEntry = false;
      store.applySong(await api.releaseKeys());
      return true;
    }
    if (event.code === 'KeyK' && event.shiftKey) {
      store.entry = await api.setEntryMode(store.entry?.mode !== 'chromatic');
      return true;
    }
    if (event.code === 'KeyR' && !store.transport?.recording) {
      store.transport = await api.record();
      return true;
    }
    if (!event.code.startsWith('Key') || store.selectedTrack === null) return false;
    // Rust tracks which keys are held. This only saves a trip for the repeats it can recognise.
    if (!event.repeat) {
      const result = await api.keyDown(store.selectedTrack, event.code);
      if (result) {
        store.applySong(result[0]);
        store.entry = result[1];
        const key = store.song?.key;
        const notes = store.currentTrack()?.notes;
        const written = notes?.[notes.length - 1];
        if (written) store.announcement = t.written(key?.pitchNames[written.pitch] ?? '');
      }
    }
    return true;
  }

  /** A focused slider moves with these, so they aren't shortcuts while it has focus. */
  function belongsToSlider(event: KeyboardEvent): boolean {
    if (!(event.target instanceof HTMLInputElement) || event.target.type !== 'range') return false;
    return ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End', 'PageUp', 'PageDown'].includes(event.code);
  }

  async function keyDown(event: KeyboardEvent) {
    if (!store.project || store.exportOpen || store.settingsOpen || isTyping(event.target) || belongsToSlider(event)) return;
    // Letters go to note entry first, so they don't clash with shortcuts.
    const claim = () => {
      event.preventDefault();
      event.stopPropagation();
    };
    const isLetter = event.code.startsWith('Key') && !event.ctrlKey && !event.metaKey;
    if (store.noteEntry && (isLetter || event.code === 'Escape')) claim();
    if (['Space', 'Home', 'ArrowLeft', 'ArrowRight'].includes(event.code)) claim();
    try {
      if (store.noteEntry && (await noteEntryKey(event))) return;
      if (await shortcut(event)) claim();
    } catch (e) {
      report(e);
    }
  }

  async function keyUp(event: KeyboardEvent) {
    if (!store.project || !store.noteEntry) return;
    const result = await api.keyUp(event.code);
    if (result) {
      store.applySong(result[0]);
      store.entry = result[1];
    }
  }

  async function blur() {
    if (store.project && store.noteEntry) store.applySong(await api.releaseKeys());
  }

  /** The playhead needs fresh positions every frame while playing, and status checks otherwise. */
  function startPolling() {
    let pending = false;
    let lastPoll = 0;
    let lastPlaying = 0;
    let frame = requestAnimationFrame(function tick(now) {
      frame = requestAnimationFrame(tick);
      if (!store.project || pending) return;
      if (store.transport?.playing) lastPlaying = now;
      if (now - lastPlaying > TAIL_POLL_MS && now - lastPoll < STOPPED_POLL_MS) return;
      const elapsed = now - lastPoll;
      lastPoll = now;
      pending = true;
      api.poll()
        .then(([t, m, a]) => {
          store.transport = t;
          store.applyMeters(m, elapsed);
          store.applyAutomated(a);
        })
        .finally(() => (pending = false));
    });
    return () => cancelAnimationFrame(frame);
  }

  onMount(() => {
    api.language().then((view) => store.applyLanguage(view));
    api.paramDefs().then((defs) => (store.paramDefs = defs));
    api.drumSounds().then((sounds) => (store.drumSounds = sounds));
    api.startingSounds().then((sounds) => (store.startingSounds = sounds));
    api.currentState().then((state) => {
      if (state.project) apply(state);
    });
    return startPolling();
  });

  // Unsaved work is flushed by Rust whenever a project closes.
  function closeProject() {
    api.closeProject();
    store.reset();
  }
</script>

<svelte:window onkeydown={keyDown} onkeyup={keyUp} onblur={blur} />

{#if store.project}
  <div class="workspace">
    <TransportBar />
    {#if store.noteEntry}<NoteEntryBanner />{/if}
    {#if store.error}
      <p class="error" role="alert">
        {store.error}
        <button onclick={() => (store.error = null)}>{t.dismiss}</button>
      </p>
    {/if}
    <SongOverview />
    <div class="main">
      <TrackList />
      <div class="detail">
        {#if panel === 'automation'}
          <AutomationPanel />
        {:else if panel === 'mix'}
          <MixPanel />
        {:else if panel === 'sound' && isDrums}
          <DrumSoundPanel />
        {:else if panel === 'sound'}
          <SoundPanel />
        {:else if isDrums}
          <DrumGrid bind:this={grid} />
        {:else}
          <PianoRoll bind:this={roll} />
        {/if}
        <div class="tabs" role="tablist" aria-label={t.tabsLabel}>
          <button role="tab" aria-selected={panel === 'notes'} onclick={() => (store.panel = 'notes')}>
            {isDrums ? t.tabBeat : t.tabNotes}
          </button>
          <button role="tab" aria-selected={panel === 'sound'} onclick={() => (store.panel = 'sound')}>{t.tabSound}</button>
          <button role="tab" aria-selected={panel === 'mix'} onclick={() => (store.panel = 'mix')}>{t.tabMix}</button>
          <button role="tab" aria-selected={panel === 'automation'} onclick={() => (store.panel = 'automation')}>
            {t.tabAutomation}
          </button>
        </div>
      </div>
    </div>
    <footer>
      <button class="link" onclick={closeProject}>{t.closeProject}</button>
    </footer>
  </div>
  {#if store.exportOpen}<ExportDialog />{/if}
  {#if store.settingsOpen}<SettingsDialog />{/if}
{:else}
  <StartScreen onOpened={apply} />
{/if}

<div class="visually-hidden" aria-live="polite">{store.announcement}</div>

<style>
  .workspace {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .main {
    flex: 1;
    display: flex;
    min-height: 0;
  }

  .detail {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .tabs {
    display: flex;
    gap: 4px;
    padding: 4px 8px;
    background: var(--panel);
    border-top: 1px solid var(--line);
  }

  .tabs [aria-selected='true'] {
    background: var(--accent);
    color: var(--accent-text);
    border-color: var(--accent);
  }

  .error {
    margin: 0;
    padding: 6px 10px;
    background: var(--warning-bg);
    color: var(--warning-text);
  }

  footer {
    display: flex;
    justify-content: flex-end;
    padding: 2px 8px;
    background: var(--panel);
    border-top: 1px solid var(--line);
  }

  .link {
    background: none;
    border-color: transparent;
    color: var(--text-muted);
    font-size: 12px;
    min-height: 22px;
  }
</style>
