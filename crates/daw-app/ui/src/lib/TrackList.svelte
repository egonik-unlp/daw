<script lang="ts">
  import { tick } from 'svelte';

  import { api, type TrackKind, type TrackView } from './api';
  import { t } from './i18n/index.svelte';
  import AutomateButton from './AutomateButton.svelte';
  import Control from './Control.svelte';
  import Meter from './Meter.svelte';
  import { report, store } from './store.svelte';

  const order = $derived(store.song?.trackOrder ?? []);
  const defOf = (id: string) => store.paramDefs.find((d) => d.id === id);
  const levelDef = $derived(defOf('mix/level'));

  let renaming = $state<number | null>(null);
  let draftName = $state('');
  let deleting = $state<TrackView | null>(null);
  let confirm = $state<HTMLDialogElement>();

  async function attempt(action: () => Promise<void>) {
    try {
      await action();
    } catch (e) {
      report(e);
    }
  }

  const addTrack = (kind: TrackKind) =>
    attempt(async () => {
      const [id, song] = await api.addTrack(kind);
      store.applySong(song);
      store.selectedTrack = id;
      store.selectedNotes = new Set();
      store.announcement = t.trackAdded(store.tracks.get(id)?.name ?? '');
    });

  function select(id: number) {
    if (store.selectedTrack !== id) store.selectedNotes = new Set();
    store.selectedTrack = id;
  }

  const toggle = (track: TrackView, id: string) =>
    attempt(async () => store.applySong(await api.setParam(track.id, id, store.param(track, id) >= 0.5 ? 0 : 1)));

  const move = (track: TrackView, by: number) =>
    attempt(async () => {
      store.applySong(await api.moveTrack(track.id, order.indexOf(track.id) + by));
      store.announcement = t.trackMoved(track.name, by < 0);
    });

  async function startRename(track: TrackView) {
    draftName = track.name;
    renaming = track.id;
    await tick();
    const input = document.getElementById(`rename-${track.id}`) as HTMLInputElement | null;
    input?.focus();
    input?.select();
  }

  const finishRename = (track: TrackView) =>
    attempt(async () => {
      if (renaming !== track.id) return;
      renaming = null;
      if (draftName.trim() && draftName.trim() !== track.name) {
        store.applySong(await api.renameTrack(track.id, draftName));
      }
    });

  function renameKey(event: KeyboardEvent, track: TrackView) {
    if (event.key === 'Enter') finishRename(track);
    if (event.key === 'Escape') {
      event.stopPropagation();
      renaming = null;
    }
  }

  const remove = (track: TrackView) =>
    attempt(async () => {
      store.applySong(await api.deleteTrack(track.id));
      store.announcement = t.trackDeleted(track.name);
    });

  /** Only a track with something on it is worth asking about. */
  async function askToDelete(track: TrackView) {
    if (track.notes.length === 0) {
      await remove(track);
      return;
    }
    deleting = track;
    await tick();
    confirm?.showModal();
  }

  function closeConfirm() {
    confirm?.close();
    deleting = null;
  }

  async function confirmDelete() {
    const track = deleting;
    closeConfirm();
    if (track) await remove(track);
  }
</script>

<nav class="tracks" aria-label={t.tracks}>
  <h2>{t.tracks}</h2>
  {#if order.length === 0}
    <p>{t.noTracks}</p>
  {:else}
    <ul>
      {#each order as id, i (id)}
        {@const track = store.tracks.get(id)}
        {#if track}
          {@const selected = store.selectedTrack === id}
          <li class:selected>
            <div class="top">
              {#if renaming === id}
                <input
                  id={`rename-${id}`}
                  class="name-input"
                  aria-label={t.newNameFor(track.name)}
                  bind:value={draftName}
                  onblur={() => finishRename(track)}
                  onkeydown={(e) => renameKey(e, track)}
                />
              {:else}
                <button
                  class="name"
                  aria-current={selected}
                  onclick={() => select(id)}
                  ondblclick={() => startRename(track)}
                  title={t.selectTrackTitle}
                >
                  <span class="kind" aria-hidden="true">{track.kind === 'Drums' ? '🥁' : '♪'}</span>
                  {track.name}
                  <span class="visually-hidden">{track.kind === 'Drums' ? t.drumTrack : t.instrumentTrack}</span>
                </button>
              {/if}
              <button
                class="flag"
                aria-pressed={store.param(track, 'mix/mute') >= 0.5}
                aria-label={t.muteTrack(track.name)}
                title={t.muteTitle}
                disabled={store.isAutomated(track, 'mix/mute')}
                onclick={() => toggle(track, 'mix/mute')}>{t.muteFlag}</button
              >
              <button
                class="flag"
                aria-pressed={store.param(track, 'mix/solo') >= 0.5}
                aria-label={t.soloTrack(track.name)}
                title={t.soloTitle}
                disabled={store.isAutomated(track, 'mix/solo')}
                onclick={() => toggle(track, 'mix/solo')}>{t.soloFlag}</button
              >
            </div>
            {#if levelDef}
              <Control def={levelDef} track={id} label={t.levelOf(track.name)} compact />
            {/if}
            <Meter level={store.meters.get(id) ?? 0} label={t.levelNow(track.name)} />
            {#if selected}
              <div class="actions">
                <button onclick={() => startRename(track)}>{t.rename}</button>
                <button disabled={i === 0} aria-label={t.moveUp(track.name)} onclick={() => move(track, -1)}>↑</button>
                <button
                  disabled={i === order.length - 1}
                  aria-label={t.moveDown(track.name)}
                  onclick={() => move(track, 1)}>↓</button
                >
                <button class="delete" onclick={() => askToDelete(track)}>{t.delete}</button>
              </div>
              <div class="automate-flags">
                <span>{t.automate}</span>
                <AutomateButton track={id} setting="mix/mute" name={t.muteOf(track.name)} text={t.mute} automatedText={t.mute} />
                <AutomateButton track={id} setting="mix/solo" name={t.soloOf(track.name)} text={t.solo} automatedText={t.solo} />
              </div>
            {/if}
          </li>
        {/if}
      {/each}
    </ul>
  {/if}
  <div class="add">
    <button onclick={() => addTrack('Instrument')}>{t.addInstrument}</button>
    <button onclick={() => addTrack('Drums')}>{t.addDrums}</button>
  </div>
  <div class="song">
    <h3>{t.wholeSong}</h3>
    <Meter level={store.songMeter} over={store.songOver} label={t.songLevelNow} />
    {#if store.songOver}
      <p class="over-note" role="status">{t.songWentOver}</p>
    {/if}
  </div>
</nav>

{#if deleting}
  <dialog bind:this={confirm} aria-labelledby="delete-title" oncancel={closeConfirm}>
    <h2 id="delete-title">{t.deleteHeading(deleting.name)}</h2>
    <p>{t.deleteHolds(deleting.notes.length)}</p>
    <div class="dialog-actions">
      <button onclick={closeConfirm}>{t.keepIt}</button>
      <button class="danger" onclick={confirmDelete}>{t.deleteTrack}</button>
    </div>
  </dialog>
{/if}

<style>
  .automate-flags {
    display: flex;
    align-items: center;
    gap: 2px;
    font-size: 11px;
    color: var(--text-muted);
  }

  .tracks {
    width: 260px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    background: var(--panel);
    border-right: 1px solid var(--line);
    overflow-y: auto;
  }

  h2,
  h3 {
    margin: 0;
    font-size: 13px;
    color: var(--text-muted);
  }

  p {
    margin: 0;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  li {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px;
    border: 1px solid var(--line);
    border-left: 4px solid transparent;
    border-radius: 4px;
  }

  li.selected {
    background: var(--panel-raised);
    border-left-color: var(--accent);
  }

  .top,
  .actions,
  .add {
    display: flex;
    gap: 4px;
    align-items: center;
  }

  .name {
    flex: 1;
    min-width: 0;
    text-align: left;
    background: none;
    border-color: transparent;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  li.selected .name {
    font-weight: 600;
  }

  .name-input {
    flex: 1;
    min-width: 0;
  }

  .flag {
    flex: none;
    width: 28px;
    padding: 0;
    font-weight: 700;
  }

  .actions button {
    font-size: 12px;
    min-height: 24px;
    padding: 1px 6px;
  }

  .delete {
    margin-left: auto;
  }

  .add button {
    flex: 1;
  }

  .song {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }

  .over-note {
    font-size: 12px;
    color: var(--warning-text);
    background: var(--warning-bg);
    padding: 4px 6px;
    border-radius: 4px;
  }

  dialog {
    width: min(420px, 90vw);
    background: var(--panel);
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: 6px;
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.4);
  }

  dialog h2 {
    font-size: 17px;
    color: var(--text);
    margin-bottom: 8px;
  }

  .dialog-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }

  .danger {
    background: var(--danger);
    color: var(--panel);
    border-color: var(--danger);
  }
</style>
