<script lang="ts">
  import { api, type ParamDef, type Waveform } from './api';
  import Control from './Control.svelte';
  import EnvelopeShape from './EnvelopeShape.svelte';
  import HarmonicBars from './HarmonicBars.svelte';
  import { report, store } from './store.svelte';

  /** A synth's sound. It opens on the starting sound and four macros, and each "More" shows another
   *  view of the same settings. How far it's open is remembered per track for the session. */
  const DEEPEST = 3;
  const MORE_SAYS = [
    'Harmonics, and how loudness and brightness change over time',
    'Oscillator, filter, wobble and layers, by their usual names',
    'Everything else',
  ];
  const MACROS = ['synth/macro.bright', 'synth/macro.body', 'synth/macro.punch', 'synth/macro.motion'];
  const LOUDNESS = ['synth/amp.attack', 'synth/amp.decay', 'synth/amp.sustain', 'synth/amp.release'];
  const BRIGHTNESS = [
    'synth/filter.env_amount',
    'synth/filter_env.attack',
    'synth/filter_env.decay',
    'synth/filter_env.sustain',
    'synth/filter_env.release',
  ];
  const WAVEFORMS: { value: Waveform; name: string }[] = [
    { value: 'Saw', name: 'Saw' },
    { value: 'Square', name: 'Square' },
    { value: 'Triangle', name: 'Triangle' },
  ];
  const OSCILLATOR = ['synth/harmonic.tilt', 'synth/noise.level'];
  const FILTER = ['synth/filter.cutoff', 'synth/filter.resonance'];
  const LFO = ['synth/lfo.rate', 'synth/lfo.shape', 'synth/lfo.pitch', 'synth/lfo.filter', 'synth/lfo.amp'];
  const LAYERS = ['synth/unison.count', 'synth/unison.detune', 'synth/unison.spread'];

  const track = $derived(store.currentTrack());
  const level = $derived(track ? (store.soundLevels.get(track.id) ?? 0) : 0);
  const remaining = $derived(store.paramDefs.filter((d) => d.scope === 'Synth' && d.level === DEEPEST));
  const inFile = $derived(track?.sound && !store.startingSounds.some((s) => s.name === track.sound));

  const def = (id: string) => store.paramDefs.find((d) => d.id === id);

  function setLevel(next: number) {
    if (!track) return;
    const levels = new Map(store.soundLevels);
    levels.set(track.id, Math.max(0, Math.min(DEEPEST, next)));
    store.soundLevels = levels;
  }

  /** From the second level on, settings go by their usual names. Their hint still says what they do. */
  const labelOf = (setting: ParamDef) => (level >= 2 ? setting.term : setting.label);

  async function attempt(work: () => Promise<void>) {
    try {
      await work();
    } catch (e) {
      report(e);
    }
  }

  const choose = (event: Event) =>
    attempt(async () => {
      const name = (event.target as HTMLSelectElement).value;
      if (track && name) store.applySong(await api.chooseSound(track.id, name));
    });

  const waveform = (shape: Waveform) =>
    attempt(async () => {
      if (track) store.applySong(await api.setWaveform(track.id, shape));
    });

  const save = () =>
    attempt(async () => {
      if (!track) return;
      const path = await api.pickSoundFile(true);
      if (!path) return;
      store.applySong(await api.saveSound(track.id, path));
      store.announcement = 'Sound saved';
    });

  const load = () =>
    attempt(async () => {
      if (!track) return;
      const path = await api.pickSoundFile(false);
      if (!path) return;
      store.applySong(await api.loadSound(track.id, path));
      store.announcement = `${store.currentTrack()?.sound ?? 'Sound'} loaded`;
    });
</script>

{#snippet controls(ids: string[])}
  {#each ids as id (id)}
    {@const setting = def(id)}
    {#if setting && track}
      <Control def={setting} track={track.id} label={labelOf(setting)} />
    {/if}
  {/each}
{/snippet}

<div class="panel" role="region" aria-label={`Sound of ${track?.name ?? 'this track'}`}>
  {#if track}
    <header>
      <label class="choice">
        <span>Sound</span>
        <select value={inFile ? '' : (track.sound ?? 'Plain')} onchange={choose}>
          {#if inFile}<option value="" disabled>{track.sound} (from a file)</option>{/if}
          {#each store.startingSounds as sound (sound.name)}
            <option value={sound.name}>{sound.name}</option>
          {/each}
        </select>
      </label>
      <span class="says">{store.startingSounds.find((s) => s.name === track.sound)?.description ?? ''}</span>
      <button onclick={save}>Save…</button>
      <button onclick={load}>Load…</button>
    </header>

    <section class="macros" aria-label="Macros">
      {@render controls(MACROS)}
    </section>

    {#if level >= 1}
      <div class="levels">
        <section aria-label="Harmonics">
          <h3>Harmonics</h3>
          <p>The higher tones inside each note, from the note itself upward. They give it its character.</p>
          <HarmonicBars track={track.id} />
        </section>
        <section aria-label="Loudness over time">
          <h3>Loudness over time <span class="term">Amplitude envelope</span></h3>
          <EnvelopeShape
            attack={store.param(track, 'synth/amp.attack')}
            decay={store.param(track, 'synth/amp.decay')}
            sustain={store.param(track, 'synth/amp.sustain')}
            release={store.param(track, 'synth/amp.release')}
          />
          {@render controls(LOUDNESS)}
        </section>
        <section aria-label="Brightness over time">
          <h3>Brightness over time <span class="term">Filter envelope</span></h3>
          <EnvelopeShape
            attack={store.param(track, 'synth/filter_env.attack')}
            decay={store.param(track, 'synth/filter_env.decay')}
            sustain={store.param(track, 'synth/filter_env.sustain')}
            release={store.param(track, 'synth/filter_env.release')}
          />
          {@render controls(BRIGHTNESS)}
        </section>
      </div>
    {/if}

    {#if level >= 2}
      <div class="levels">
        <section aria-label="Oscillator">
          <h3>Oscillator</h3>
          <div class="shapes" role="group" aria-label="Set the harmonics to a basic waveform">
            {#each WAVEFORMS as shape (shape.value)}
              <button onclick={() => waveform(shape.value)}>{shape.name}</button>
            {/each}
          </div>
          {@render controls(OSCILLATOR)}
        </section>
        <section aria-label="Filter">
          <h3>Filter</h3>
          {@render controls(FILTER)}
        </section>
        <section aria-label="LFO">
          <h3>LFO</h3>
          {@render controls(LFO)}
        </section>
        <section aria-label="Unison">
          <h3>Unison</h3>
          {@render controls(LAYERS)}
        </section>
      </div>
    {/if}

    {#if level >= 3}
      <div class="levels">
        <section aria-label="Everything else">
          <h3>Everything else</h3>
          {@render controls(remaining.map((d) => d.id))}
        </section>
      </div>
    {/if}

    <footer>
      {#if level < DEEPEST}
        <button aria-expanded="false" onclick={() => setLevel(level + 1)}>More ▾</button>
        <span class="says">{MORE_SAYS[level]}</span>
      {/if}
      {#if level > 0}
        <button aria-expanded="true" onclick={() => setLevel(level - 1)}>Less ▴</button>
      {/if}
    </footer>
  {/if}
</div>

<style>
  .panel {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px;
    overflow-y: auto;
    background: var(--bg);
  }

  header,
  footer {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .choice {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
  }

  .says {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    color: var(--text-muted);
  }

  footer .says {
    flex: initial;
  }

  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    padding: 10px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 6px;
  }

  .macros {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 16px;
  }

  .levels {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    align-items: start;
    gap: 12px;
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

  section p {
    margin: 0;
    font-size: 13px;
    color: var(--text-muted);
  }

  .shapes {
    display: flex;
    gap: 4px;
  }
</style>
