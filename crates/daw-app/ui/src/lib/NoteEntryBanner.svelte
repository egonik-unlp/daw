<script lang="ts">
  import { api } from './api';
  import { t } from './i18n/index.svelte';
  import { store } from './store.svelte';

  const entry = $derived(store.entry);
  const chromatic = $derived(entry?.mode === 'chromatic');

  async function switchMode() {
    store.entry = await api.setEntryMode(!chromatic);
  }
</script>

<div class="banner" role="status">
  <strong>{t.entryOn}</strong>
  <!-- The keys are shown as they sit on a US layout. Entry reads physical keys, so it works on any. -->
  {#if chromatic}
    <span>{t.entryChromaticBefore} <kbd>A W S E D F T G Y H U J</kbd> {t.entryChromaticAfter}</span>
  {:else}
    <span><kbd>A S D F G H J</kbd> {t.entryInKey(store.song?.key.name ?? '')}</span>
  {/if}
  <span><kbd>Z</kbd> <kbd>X</kbd> {t.entryOctave(entry?.octave ?? 0)}</span>
  <button onclick={switchMode} title="Shift+K">
    {chromatic ? t.useKeyNotes : t.useAllNotes}
  </button>
  <button onclick={() => (store.noteEntry = false)}>{t.leaveEntry}</button>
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
