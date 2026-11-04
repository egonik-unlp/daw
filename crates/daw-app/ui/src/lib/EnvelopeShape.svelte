<script lang="ts">
  import { t } from './i18n/index.svelte';

  /** A picture of how something moves during a note: up, settling to a held level, then fading after
   *  the note ends. Times are drawn on a compressed scale, so short and long ones both show. */
  let { attack, decay, sustain, release }: { attack: number; decay: number; sustain: number; release: number } =
    $props();

  const WIDTH = 240;
  const HEIGHT = 56;
  const PAD = 3;
  const HELD = 40;
  const LONGEST_SECONDS = 10;

  const seconds = (t: number) => Math.sqrt(Math.min(t, LONGEST_SECONDS) / LONGEST_SECONDS) * ((WIDTH - HELD) / 3);
  const line = $derived.by(() => {
    const y = (level: number) => PAD + (1 - level) * (HEIGHT - PAD * 2);
    const x1 = PAD + seconds(attack);
    const x2 = x1 + seconds(decay);
    const x3 = x2 + HELD;
    const x4 = x3 + seconds(release);
    return [
      [PAD, y(0)],
      [x1, y(1)],
      [x2, y(sustain)],
      [x3, y(sustain)],
      [x4, y(0)],
    ]
      .map(([x, yy]) => `${x.toFixed(1)},${yy.toFixed(1)}`)
      .join(' ');
  });
</script>

<svg viewBox={`0 0 ${WIDTH} ${HEIGHT}`} role="img" aria-label={t.envelopeShape}>
  <polyline points={line} />
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: 56px;
    background: var(--row-in-key);
    border: 1px solid var(--line);
    border-radius: 3px;
  }

  polyline {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
    vector-effect: non-scaling-stroke;
  }
</style>
