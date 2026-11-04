<script lang="ts">
  import { onDestroy, onMount } from 'svelte';

  import { api, type ExportStatus } from './api';
  import { store } from './store.svelte';

  const POLL_MS = 150;

  let dialog: HTMLDialogElement;
  let status = $state<ExportStatus | null>(null);
  let startError = $state<string | null>(null);
  let timer: ReturnType<typeof setInterval> | undefined;

  function stopPolling() {
    clearInterval(timer);
    timer = undefined;
  }

  async function poll() {
    status = await api.exportStatus();
    if (status && status.state !== 'rendering') stopPolling();
  }

  async function choose() {
    startError = null;
    const path = await api.pickExportFile();
    if (!path) return;
    try {
      await api.startExport(path);
      status = { state: 'rendering', progress: 0 };
      timer = setInterval(poll, POLL_MS);
    } catch (e) {
      startError = String(e);
    }
  }

  async function close() {
    await api.clearExport();
    stopPolling();
    status = null;
    store.exportOpen = false;
  }

  onMount(() => {
    dialog.showModal();
    // An export still running from before: show it.
    poll().then(() => {
      if (status?.state === 'rendering') timer = setInterval(poll, POLL_MS);
    });
  });
  onDestroy(stopPolling);
</script>

<dialog bind:this={dialog} oncancel={(e) => (e.preventDefault(), close())} aria-labelledby="export-title">
  <h2 id="export-title">Export the song</h2>

  {#if status === null}
    <p>
      Saves the whole song as a stereo WAV file, from the start to the end of the last sound. You can keep working
      while it renders. Clicks and notes you're previewing aren't included.
    </p>
    {#if startError}<p class="problem" role="alert">{startError}</p>{/if}
    <div class="actions">
      <button onclick={close}>Cancel</button>
      <button class="primary" onclick={choose}>Choose a file…</button>
    </div>
  {:else if status.state === 'rendering'}
    <p>Rendering the song as it was when the export started.</p>
    <progress max="1" value={status.progress} aria-label="Export progress"></progress>
    <p role="status">{Math.round(status.progress * 100)}%</p>
    <div class="actions">
      <button onclick={() => (store.exportOpen = false)}>Keep working</button>
    </div>
  {:else if status.state === 'done'}
    <p role="status">Saved {status.report.path}, {status.report.seconds.toFixed(1)} seconds long.</p>
    {#if status.report.overFullScale}
      <p class="problem">
        The loudest moment is {status.report.peakDb.toFixed(1)} dB, over full scale. The file keeps those samples
        as they are, but they may distort when converted or played. Lowering a track's level fixes it.
      </p>
    {:else}
      <p>The loudest moment is {status.report.peakDb.toFixed(1)} dB, which is within full scale.</p>
    {/if}
    <div class="actions">
      <button class="primary" onclick={close}>Done</button>
    </div>
  {:else}
    <p class="problem" role="alert">{status.message}</p>
    <div class="actions">
      <button onclick={close}>Close</button>
    </div>
  {/if}
</dialog>

<style>
  dialog {
    width: min(480px, 90vw);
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

  progress {
    width: 100%;
  }

  .problem {
    color: var(--warning-text);
    background: var(--warning-bg);
    padding: 8px;
    border-radius: 4px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .primary {
    background: var(--accent);
    color: var(--accent-text);
    border-color: var(--accent);
  }
</style>
