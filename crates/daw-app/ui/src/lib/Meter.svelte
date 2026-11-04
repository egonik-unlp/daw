<script lang="ts">
  import { t } from './i18n/index.svelte';
  import { decibels } from './store.svelte';

  /** A level as a bar. Going over full scale is said in words, never only by colour. */
  let { level, over = false, label }: { level: number; over?: boolean; label: string } = $props();

  const FLOOR_DB = -60;
  const CEILING_DB = 6;

  const fraction = $derived.by(() => {
    if (level <= 0) return 0;
    const db = 20 * Math.log10(level);
    return Math.max(0, Math.min(1, (db - FLOOR_DB) / (CEILING_DB - FLOOR_DB)));
  });
  const fullScale = (0 - FLOOR_DB) / (CEILING_DB - FLOOR_DB);
  const hot = $derived(over || level > 1);
</script>

<div
  class="meter"
  role="meter"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={1}
  aria-valuenow={fraction}
  aria-valuetext={over ? t.wentOver(decibels(level)) : decibels(level)}
>
  <div class="bar" class:hot style:transform={`scaleX(${fraction})`}></div>
  <div class="mark" style:left={`${fullScale * 100}%`}></div>
  {#if over}<span class="over">{t.over}</span>{/if}
</div>

<style>
  .meter {
    position: relative;
    height: 10px;
    background: var(--row-out-of-key);
    border: 1px solid var(--line);
    border-radius: 2px;
    overflow: hidden;
  }

  .bar {
    position: absolute;
    inset: 0;
    transform-origin: left;
    background: var(--meter);
  }

  .bar.hot {
    background: var(--meter-over);
  }

  .mark {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1px;
    background: var(--text);
  }

  .over {
    position: absolute;
    right: 2px;
    top: -3px;
    font-size: 10px;
    font-weight: 700;
    color: var(--text);
  }
</style>
