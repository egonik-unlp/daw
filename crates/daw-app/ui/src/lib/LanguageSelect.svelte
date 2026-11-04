<script lang="ts">
  import { api } from './api';
  import { LANGUAGE_NAMES, t, type Language } from './i18n/index.svelte';
  import { report, store } from './store.svelte';

  /** Chooses the interface's language. Each option is named in its own language, and the first one
   *  follows the system, naming what the system gives now. Focus stays here while everything else
   *  switches. */
  let { id }: { id: string } = $props();

  const SYSTEM = 'system';
  const value = $derived(store.language.choice ?? SYSTEM);

  async function choose(event: Event) {
    const picked = (event.currentTarget as HTMLSelectElement).value;
    const choice = picked === SYSTEM ? null : (picked as Language);
    try {
      store.applyTexts(await api.setLanguage(choice));
      store.announcement = t.languageChanged;
    } catch (e) {
      report(e);
    }
  }
</script>

<label class="language" for={id}>
  <span>{t.language}</span>
  <!-- Each option says whether it's chosen: a select's own value can miss options from an each. -->
  <select {id} onchange={choose}>
    <option value={SYSTEM} selected={value === SYSTEM}>{t.followSystem(LANGUAGE_NAMES[store.language.system])}</option>
    {#each Object.entries(LANGUAGE_NAMES) as [code, name] (code)}
      <option value={code} lang={code} selected={value === code}>{name}</option>
    {/each}
  </select>
</label>

<style>
  .language {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
</style>
