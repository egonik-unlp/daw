<script lang="ts">
  import { onMount } from 'svelte';

  import { api, type AppState } from './api';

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
  <h1>Write a song</h1>
  <p>A project is a folder that keeps everything in one place. It saves itself as you work.</p>
  <div class="actions">
    <button class="primary" onclick={create}>New project…</button>
    <button onclick={open}>Open project…</button>
  </div>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  {#if recent.length > 0}
    <h2>Recent projects</h2>
    <ul>
      {#each recent as folder (folder)}
        <li><button class="link" onclick={() => attempt(() => api.openProject(folder))}>{folder}</button></li>
      {/each}
    </ul>
  {/if}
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
