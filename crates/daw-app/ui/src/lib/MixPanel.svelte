<script lang="ts">
  import { onMount } from 'svelte';

  import { api } from './api';
  import AutomateButton from './AutomateButton.svelte';
  import Control from './Control.svelte';
  import EqGraph from './EqGraph.svelte';
  import { num, t } from './i18n/index.svelte';
  import { report, store } from './store.svelte';

  /** What Mix adds to a track: its tone and how even its loudness is. */
  const ANALYSIS_EVERY_MS = 33;
  /** How long the reduction display takes to fall by half once the turning-down stops. */
  const REDUCTION_HALF_LIFE_MS = 150;
  const REDUCTION_SHOWN_DB = 24;
  /** Below this it's not worth saying anything is happening. */
  const REDUCING_FROM_DB = 0.1;

  const EQ_GROUPS = [
    { key: 'lowCut', ids: ['mix/eq.low_cut'] },
    { key: 'lows', ids: ['mix/eq.low_shelf.gain', 'mix/eq.low_shelf.freq'] },
    { key: 'first', ids: ['mix/eq.peak1.gain', 'mix/eq.peak1.freq', 'mix/eq.peak1.width'] },
    { key: 'second', ids: ['mix/eq.peak2.gain', 'mix/eq.peak2.freq', 'mix/eq.peak2.width'] },
    { key: 'highs', ids: ['mix/eq.high_shelf.gain', 'mix/eq.high_shelf.freq'] },
  ] as const;
  const COMPRESSOR = ['mix/comp.threshold', 'mix/comp.ratio', 'mix/comp.attack', 'mix/comp.release', 'mix/comp.makeup'];

  const track = $derived(store.currentTrack());
  const trackId = $derived(track?.id ?? null);

  let curve = $state<number[]>([]);
  let spectrum = $state<number[]>([]);
  let reduction = $state(0);

  const eqBypassed = $derived(track ? store.param(track, 'mix/eq.bypass') >= 0.5 : false);
  const compBypassed = $derived(track ? store.param(track, 'mix/comp.bypass') >= 0.5 : true);
  const reducing = $derived(!compBypassed && reduction >= REDUCING_FROM_DB);
  const reductionText = $derived(
    compBypassed ? t.bypassed : reducing ? t.turningDown(num(reduction, 1)) : t.notTurningDown,
  );

  const def = (id: string) => store.paramDefs.find((d) => d.id === id);

  async function toggle(id: string, on: boolean) {
    if (trackId === null) return;
    try {
      store.applySong(await api.setParam(trackId, id, on ? 0 : 1));
    } catch (e) {
      report(e);
    }
  }

  // Looks at whichever track is selected, for as long as this panel is open.
  $effect(() => {
    const id = trackId;
    api.watchTrack(id).catch(report);
    curve = [];
    spectrum = [];
    reduction = 0;
    return () => {
      api.watchTrack(null).catch(report);
    };
  });

  // The curve is the filters' own answer, so it's asked for whenever the settings change.
  $effect(() => {
    if (!track) return;
    const id = track.id;
    void track.params;
    api.eqCurve(id).then(
      (points) => {
        if (id === trackId) curve = points;
      },
      report,
    );
  });

  onMount(() => {
    let pending = false;
    let last = performance.now();
    const timer = setInterval(() => {
      if (pending) return;
      pending = true;
      const now = performance.now();
      const fall = Math.pow(0.5, (now - last) / REDUCTION_HALF_LIFE_MS);
      last = now;
      api
        .mixView()
        .then((view) => {
          spectrum = view.spectrum;
          reduction = Math.max(view.reductionDb, reduction * fall);
          // A lane on the EQ moves the curve as the song plays.
          if (track?.automation.some((l) => l.setting.startsWith('mix/eq.')) && trackId !== null) {
            return api.eqCurve(trackId).then((points) => (curve = points));
          }
        })
        .catch(report)
        .finally(() => (pending = false));
    }, ANALYSIS_EVERY_MS);
    return () => clearInterval(timer);
  });
</script>

<div class="panel" aria-label={t.mixOf(track?.name ?? t.thisTrack)} role="region">
  {#if track}
    <section class="eq" aria-label={t.toneRegion}>
      <header>
        <div>
          <h3>{t.tone} <span class="term">{t.eq}</span></h3>
          <p>{t.toneIntro}</p>
        </div>
        <span class="state">{eqBypassed ? t.eqKept : t.active}</span>
        <span class="bypass">
          <button
            aria-pressed={eqBypassed}
            disabled={store.isAutomated(track, 'mix/eq.bypass')}
            title={def('mix/eq.bypass')?.description}
            onclick={() => toggle('mix/eq.bypass', eqBypassed)}
          >
            {t.bypass}
          </button>
          <AutomateButton track={track.id} setting="mix/eq.bypass" name={t.eqBypassName} />
        </span>
      </header>
      <EqGraph track={track.id} {curve} {spectrum} bypassed={eqBypassed} />
      <div class="groups">
        {#each EQ_GROUPS as group (group.key)}
          <fieldset>
            <legend>{t.eqGroups[group.key]}</legend>
            {#each group.ids as id (id)}
              {@const setting = def(id)}
              {#if setting}
                <Control def={setting} track={track.id} lowest={id === 'mix/eq.low_cut' ? t.off : undefined} />
              {/if}
            {/each}
          </fieldset>
        {/each}
      </div>
    </section>

    <section class="compressor" aria-label={t.compRegion}>
      <header>
        <div>
          <h3>{t.eveningOut} <span class="term">{t.compressor}</span></h3>
          <p>{t.compIntro}</p>
        </div>
        <span class="bypass">
          <button
            aria-pressed={compBypassed}
            disabled={store.isAutomated(track, 'mix/comp.bypass')}
            title={def('mix/comp.bypass')?.description}
            onclick={() => toggle('mix/comp.bypass', compBypassed)}
          >
            {t.bypass}
          </button>
          <AutomateButton track={track.id} setting="mix/comp.bypass" name={t.compBypassName} />
        </span>
      </header>
      <div
        class="reduction"
        role="meter"
        aria-label={t.reductionLabel}
        aria-valuemin={0}
        aria-valuemax={REDUCTION_SHOWN_DB}
        aria-valuenow={compBypassed ? 0 : Math.min(reduction, REDUCTION_SHOWN_DB)}
        aria-valuetext={reductionText}
      >
        <div class="bar" style:transform={`scaleX(${compBypassed ? 0 : Math.min(1, reduction / REDUCTION_SHOWN_DB)})`}></div>
      </div>
      <p class="reading">{reductionText}</p>
      <div class="settings">
        {#each COMPRESSOR as id (id)}
          {@const setting = def(id)}
          {#if setting}
            <Control def={setting} track={track.id} />
          {/if}
        {/each}
      </div>
    </section>
  {/if}
</div>

<style>
  .panel {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(240px, 300px);
    align-items: start;
    gap: 12px;
    padding: 12px;
    overflow-y: auto;
    background: var(--bg);
  }

  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    min-width: 0;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 6px;
  }

  header {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }

  header > div {
    flex: 1;
    min-width: 0;
  }

  h3 {
    margin: 0;
    font-size: 14px;
  }

  .term {
    font-weight: 400;
    font-size: 12px;
    color: var(--text-muted);
  }

  header p {
    margin: 2px 0 0;
    font-size: 13px;
    color: var(--text-muted);
  }

  .state {
    align-self: center;
    font-size: 12px;
    color: var(--text-muted);
  }

  .bypass {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 2px;
  }

  [aria-pressed='true'] {
    background: var(--accent);
    color: var(--accent-text);
    border-color: var(--accent);
  }

  .groups {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    gap: 8px;
  }

  fieldset {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 6px 8px;
    min-width: 0;
    border: 1px solid var(--line);
    border-radius: 4px;
  }

  legend {
    padding: 0 4px;
    font-size: 12px;
    color: var(--text-muted);
  }

  .reduction {
    position: relative;
    height: 12px;
    background: var(--row-out-of-key);
    border: 1px solid var(--line);
    border-radius: 2px;
    overflow: hidden;
  }

  /* It grows from the right, as turning down takes level away. */
  .bar {
    position: absolute;
    inset: 0;
    transform-origin: right;
    background: var(--meter);
  }

  .reading {
    margin: 0;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }

  .settings {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  @media (max-width: 900px) {
    .panel {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
