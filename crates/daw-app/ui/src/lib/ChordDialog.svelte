<script lang="ts">
  import { onMount } from 'svelte';

  import { api, type ChordQuality } from './api';
  import { barAndBeat, report, store } from './store.svelte';

  let { start, onClose }: { start: number; onClose: () => void } = $props();

  const QUALITIES: { value: ChordQuality; label: string }[] = [
    { value: 'Major', label: 'Major' },
    { value: 'Minor', label: 'Minor' },
    { value: 'Diminished', label: 'Diminished' },
  ];

  let dialog: HTMLDialogElement;
  const here = $derived(store.song?.chords.find((c) => c.start === start));
  const key = $derived(store.song?.key);
  let root = $state(0);
  let quality = $state<ChordQuality>('Major');

  async function place(r: number, q: ChordQuality) {
    try {
      store.applySong(await api.setChord(start, r, q));
      onClose();
    } catch (e) {
      report(e);
    }
  }

  async function remove() {
    try {
      store.applySong(await api.removeChord(start));
      onClose();
    } catch (e) {
      report(e);
    }
  }

  /** The note's own name without its octave. */
  const rootName = (pc: number) => key?.pitchNames[60 + pc].replace(/-?\d+$/, '') ?? '';

  onMount(() => {
    root = here?.root ?? key?.root ?? 0;
    quality = here?.quality ?? 'Major';
    dialog.showModal();
  });
</script>

<dialog bind:this={dialog} aria-labelledby="chord-title" oncancel={(e) => (e.preventDefault(), onClose())}>
  <h2 id="chord-title">Chord at {barAndBeat(start)}</h2>
  <p>It lasts until the next chord. Chords only change the hints: they make no sound and write no notes.</p>

  <h3>In {key?.name}</h3>
  <div class="choices">
    {#each key?.chords ?? [] as choice (choice.name)}
      <button
        aria-pressed={here?.root === choice.root && here?.quality === choice.quality}
        onclick={() => place(choice.root, choice.quality)}
      >
        {choice.name}
      </button>
    {/each}
  </div>

  <h3>Any other</h3>
  <div class="other">
    <label>
      Root
      <select bind:value={root}>
        {#each { length: 12 } as _, pc (pc)}
          <option value={pc}>{rootName(pc)}</option>
        {/each}
      </select>
    </label>
    <label>
      Type
      <select bind:value={quality}>
        {#each QUALITIES as q (q.value)}
          <option value={q.value}>{q.label}</option>
        {/each}
      </select>
    </label>
    <button onclick={() => place(root, quality)}>Place</button>
  </div>

  <div class="actions">
    {#if here}<button onclick={remove}>Remove this chord</button>{/if}
    <button onclick={onClose}>Cancel</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(460px, 90vw);
    background: var(--panel);
    color: var(--text);
    border: 1px solid var(--line);
    border-radius: 6px;
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.4);
  }

  h2 {
    margin: 0 0 8px;
    font-size: 17px;
  }

  h3 {
    margin: 12px 0 6px;
    font-size: 13px;
    color: var(--text-muted);
  }

  p {
    margin: 0;
    color: var(--text-muted);
    font-size: 13px;
  }

  .choices,
  .other,
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  .choices button {
    min-width: 48px;
    font-weight: 600;
  }

  label {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .actions {
    justify-content: flex-end;
    margin-top: 16px;
  }
</style>
