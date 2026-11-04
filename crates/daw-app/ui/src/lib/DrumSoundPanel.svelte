<script lang="ts">
  import { api } from './api';
  import Control from './Control.svelte';
  import { t } from './i18n/index.svelte';
  import { report, store } from './store.svelte';

  const PREVIEW_KEY = 3;
  const track = $derived(store.currentTrack());

  async function hear(pitch: number) {
    if (!track) return;
    try {
      await api.previewOn(PREVIEW_KEY, track.id, pitch);
      await api.previewOff(PREVIEW_KEY);
    } catch (e) {
      report(e);
    }
  }
</script>

<section class="panel" aria-label={t.soundOf(track?.name ?? t.thisTrack)}>
  {#if track}
    {#each store.drumSounds as sound (sound.pitch)}
      <section class="sound" aria-label={sound.name}>
        <header>
          <h3>{sound.name}</h3>
          <button aria-label={t.hearThe(sound.name)} onclick={() => hear(sound.pitch)}>{t.hear}</button>
        </header>
        {#each sound.params as position (position)}
          <Control def={store.paramDefs[position]} track={track.id} />
        {/each}
      </section>
    {/each}
  {/if}
</section>

<style>
  .panel {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    align-content: start;
    gap: 12px;
    padding: 12px;
    overflow-y: auto;
    background: var(--bg);
  }

  .sound {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 6px;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  h3 {
    margin: 0;
    font-size: 14px;
  }
</style>
