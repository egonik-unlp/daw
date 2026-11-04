<script lang="ts">
  import { onMount } from 'svelte';

  import { api, type AppState } from './api';
  import { t } from './i18n/index.svelte';
  import LanguageSelect from './LanguageSelect.svelte';

  let { onOpened }: { onOpened: (state: AppState) => void } = $props();

  let recent = $state<string[]>([]);
  let error = $state<string | null>(null);

  onMount(async () => {
    recent = await api.recentProjects();
  });

  async function attempt(action: () => Promise<AppState>) {
    error = null;
    try {
      onOpened(await action());
    } catch (e) {
      error = String(e);
    }
  }

  async function create() {
    const folder = await api.pickFolder();
    if (folder) attempt(() => api.createProject(folder));
  }

  async function open() {
    const folder = await api.pickFolder();
    if (folder) attempt(() => api.openProject(folder));
  }
</script>

<main class="start">
  <h1>{t.startTitle}</h1>
  <p>{t.startIntro}</p>
  <div class="actions">
    <button class="primary" onclick={create}>{t.newProject}</button>
    <button onclick={open}>{t.openProject}</button>
  </div>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  {#if recent.length > 0}
    <h2>{t.recentProjects}</h2>
    <ul>
      {#each recent as folder (folder)}
        <li><button class="link" onclick={() => attempt(() => api.openProject(folder))}>{folder}</button></li>
      {/each}
    </ul>
  {/if}
  <div class="settings">
    <LanguageSelect id="start-language" />
  </div>
</main>

<style>
  .start {
    max-width: 560px;
    margin: 12vh auto 0;
    padding: 0 16px;
  }

  h1 {
    margin: 0 0 8px;
    font-size: 26px;
  }

  h2 {
    margin: 28px 0 8px;
    font-size: 15px;
  }

  p {
    color: var(--text-muted);
  }

  .actions {
    display: flex;
    gap: 8px;
    margin-top: 16px;
  }

  .primary {
    background: var(--accent);
    color: var(--accent-text);
    border-color: var(--accent);
  }

  .error {
    color: var(--warning-text);
    background: var(--warning-bg);
    padding: 8px 12px;
    border-radius: 4px;
  }

  .settings {
    margin-top: 28px;
    color: var(--text-muted);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .link {
    width: 100%;
    text-align: left;
    background: none;
    border-color: transparent;
    overflow-wrap: anywhere;
  }
</style>
