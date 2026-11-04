<script lang="ts" module>
  /** The button that opens this dialog, which gets focus back when it closes. */
  export const SETTINGS_OPENER_ID = 'settings-button';
</script>

<script lang="ts">
  import { onDestroy, onMount } from 'svelte';

  import { t } from './i18n/index.svelte';
  import LanguageSelect from './LanguageSelect.svelte';
  import { store } from './store.svelte';

  /** Settings for the whole app, not for a project. For now, only its language. Like the export
   *  dialog: modal, closed with Escape, and focus goes back to the button that opened it. */

  let dialog: HTMLDialogElement;

  function close() {
    store.settingsOpen = false;
  }

  onMount(() => dialog.showModal());
  onDestroy(() => document.getElementById(SETTINGS_OPENER_ID)?.focus());
</script>

<dialog bind:this={dialog} oncancel={(e) => (e.preventDefault(), close())} aria-labelledby="settings-title">
  <h2 id="settings-title">{t.settings}</h2>
  <LanguageSelect id="settings-language" />
  <div class="actions">
    <button onclick={close}>{t.close}</button>
  </div>
</dialog>

<style>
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

  h2 {
    margin: 0 0 12px;
    font-size: 17px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 16px;
  }
</style>
