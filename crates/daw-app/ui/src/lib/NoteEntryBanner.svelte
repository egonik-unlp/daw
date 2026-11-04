<script lang="ts">
  import { api } from './api';
  import { store } from './store.svelte';

  const entry = $derived(store.entry);
  const chromatic = $derived(entry?.mode === 'chromatic');

  async function switchMode() {
    store.entry = await api.setEntryMode(!chromatic);
  }
</script>

<div class="banner" role="status">
  <strong>Keyboard entry is on.</strong>
  {#if chromatic}
    <span>Letter keys play like a piano: <kbd>A W S E D F T G Y H U J</kbd> from C. All twelve notes.</span>
  {:else}
    <span><kbd>A S D F G H J</kbd> play the seven notes of {store.song?.key.name}, from its root.</span>
  {/if}
  <span><kbd>Z</kbd> <kbd>X</kbd> octave down and up (now {entry?.octave})</span>
  <button onclick={switchMode} title="Shift+K">
    {chromatic ? 'Use only notes in the key' : 'Use all twelve notes'}
  </button>
  <button onclick={() => (store.noteEntry = false)}>Leave (Esc)</button>
</div>

<style>
  .banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 14px;
    padding: 6px 10px;
    background: var(--warning-bg);
    color: var(--warning-text);
    border-bottom: 1px solid var(--line);
  }

  kbd {
    font: inherit;
    font-weight: 600;
    white-space: nowrap;
  }

  button {
    color: inherit;
    background: transparent;
    border-color: currentColor;
  }
</style>
