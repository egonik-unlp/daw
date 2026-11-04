<script lang="ts">
  import { api } from './api';
  import { t } from './i18n/index.svelte';
  import { report, store } from './store.svelte';

  /** Opens a setting's lane, adding one if it has none. It says when the setting already has one,
   *  with a mark as well as a word. */
  let {
    track,
    setting,
    name,
    text,
    automatedText,
  }: { track: number; setting: string; name: string; text?: string; automatedText?: string } = $props();

  const automated = $derived.by(() => {
    const t = store.tracks.get(track);
    return t ? store.isAutomated(t, setting) : false;
  });

  async function open() {
    try {
      store.applySong(await api.addLane(track, setting));
      store.selectedTrack = track;
      store.panel = 'automation';
    } catch (e) {
      report(e);
    }
  }
</script>

<button
  class="automate"
  class:automated
  aria-label={automated ? t.automatedOpen(name) : t.automateThis(name)}
  title={automated ? t.laneDecidesTitle : t.automateTitle}
  onclick={open}
>
  {automated ? `◆ ${automatedText ?? t.automated}` : (text ?? t.automate)}
</button>

<style>
  .automate {
    min-height: 0;
    padding: 0 4px;
    font-size: 11px;
    line-height: 16px;
    white-space: nowrap;
    color: var(--text-muted);
    background: none;
    border-color: transparent;
  }

  .automate:hover,
  .automate:focus-visible {
    color: var(--text);
    border-color: var(--line);
  }

  .automated {
    color: var(--text);
    font-weight: 600;
  }
</style>
