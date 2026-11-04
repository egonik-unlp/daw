// A stand-in for the Rust side, for looking at the interface in a plain browser. It keeps just enough
// of a song to draw and edit. Nothing in a real build loads this file, and no behaviour is proven by
// it: what the song actually does is tested in Rust. It speaks both languages where it words things
// itself; its setting labels stay in English, since the real ones come from Rust.
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';

import type {
  AutomatedView,
  ChordQuality,
  ChordView,
  DrumSoundView,
  EntryView,
  LaneView,
  MeterView,
  MixView,
  ParamDef,
  SongView,
  TextViews,
  TrackView,
  TransportView,
} from './api';
import type { Language } from './i18n/index.svelte';

const SYSTEM: Language = navigator.language.toLowerCase().startsWith('es') ? 'es' : 'en';
let language: Language = SYSTEM;
let choice: Language | null = null;
const es = () => language === 'es';
const say = (english: string, spanish: string) => (es() ? spanish : english);

const NOTE_NAMES = {
  en: ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'],
  es: ['Do', 'Do♯', 'Re', 'Re♯', 'Mi', 'Fa', 'Fa♯', 'Sol', 'Sol♯', 'La', 'La♯', 'Si'],
};
const names = () => NOTE_NAMES[language];
const OPTIONS_ES: Record<string, string> = { Off: 'Apagado', On: 'Encendido', Smooth: 'Suave', Triangle: 'Triangular', Square: 'Cuadrada' };
const SCALES = { major: [0, 2, 4, 5, 7, 9, 11], minor: [0, 2, 3, 5, 7, 8, 10] };

// A few settings shaped like the real list, enough for the controls to draw. The real ones are in Rust.
function def(id: string, label: string, unit: string, min: number, max: number, value: number, options: string[] = []): ParamDef {
  return {
    id,
    label,
    term: label,
    description: `What ${label.toLowerCase()} does, in plain words.`,
    unit,
    min,
    max,
    default: value,
    exponential: unit === 's' || unit === 'Hz',
    options,
    scope: id.startsWith('drum/') ? 'Drum' : 'Mix',
    level: 1,
  };
}

const DRUMS = [
  { pitch: 46, name: 'Open hi-hat', es: 'Hi-hat abierto', key: 'open_hat' },
  { pitch: 42, name: 'Closed hi-hat', es: 'Hi-hat cerrado', key: 'closed_hat' },
  { pitch: 38, name: 'Snare', es: 'Redoblante', key: 'snare' },
  { pitch: 36, name: 'Kick', es: 'Bombo', key: 'kick' },
];

const DEFS: ParamDef[] = [
  def('mix/level', 'Level', 'dB', -60, 12, 0),
  def('mix/mute', 'Mute', '', 0, 1, 0, ['Off', 'On']),
  def('mix/solo', 'Solo', '', 0, 1, 0, ['Off', 'On']),
  ...DRUMS.flatMap(({ name, key }) => [
    def(`drum/${key}.pitch`, `${name} pitch`, 'Hz', 30, 600, 100),
    def(`drum/${key}.length`, `${name} length`, 's', 0.01, 2, 0.2),
    def(`drum/${key}.tone`, `${name} tone`, '', 0, 1, 0.5),
    def(`drum/${key}.level`, `${name} level`, '', 0, 1, 0.7),
  ]),
  ...['bright', 'body', 'punch', 'motion'].map((m) => ({
    ...def(`synth/macro.${m}`, m[0].toUpperCase() + m.slice(1), '±', -1, 1, 0),
    scope: 'Synth' as const,
    level: 0,
  })),
  ...Array.from({ length: 16 }, (_, i) => ({
    ...def(`synth/harmonic.${String(i + 1).padStart(2, '0')}`, `Harmonic ${i + 1}`, '', 0, 1, 1 / (i + 1)),
    scope: 'Synth' as const,
  })),
  ...(
    [
      ['synth/harmonic.tilt', 'Upper harmonics fall-off', 'dB/oct', -24, 0, -6, 2],
      ['synth/noise.level', 'Breath', '', 0, 1, 0, 2],
      ['synth/pitch.fine', 'Fine pitch', 'cents', -100, 100, 0, 3],
      ['synth/level', 'Sound level', '', 0, 1, 0.25, 3],
      ['synth/filter.cutoff', 'Clearness', 'Hz', 20, 20000, 20000, 2],
      ['synth/filter.resonance', 'Ring', '', 0, 1, 0, 2],
      ['synth/filter.env_amount', 'Brightness change', 'oct', -6, 6, 0, 1],
      ['synth/filter_env.attack', 'Brightness rise', 's', 0.001, 5, 0.005, 1],
      ['synth/filter_env.decay', 'Brightness settle', 's', 0.001, 10, 0.3, 1],
      ['synth/filter_env.sustain', 'Brightness hold', '', 0, 1, 0.5, 1],
      ['synth/filter_env.release', 'Brightness fade', 's', 0.001, 10, 0.2, 1],
      ['synth/amp.attack', 'Fade in', 's', 0.001, 5, 0.005, 1],
      ['synth/amp.decay', 'Settle', 's', 0.001, 10, 0.2, 1],
      ['synth/amp.sustain', 'Hold', '', 0, 1, 0.8, 1],
      ['synth/amp.release', 'Fade out', 's', 0.001, 10, 0.15, 1],
      ['synth/lfo.rate', 'Wobble speed', 'Hz', 0.05, 30, 5, 2],
      ['synth/lfo.pitch', 'Pitch wobble', 'cents', 0, 200, 0, 2],
      ['synth/lfo.filter', 'Brightness wobble', 'oct', 0, 4, 0, 2],
      ['synth/lfo.amp', 'Loudness wobble', '', 0, 1, 0, 2],
      ['synth/unison.detune', 'Layer spread in pitch', 'cents', 0, 50, 8, 2],
      ['synth/unison.spread', 'Layer width', '', 0, 1, 0.5, 2],
    ] as const
  ).map(([id, label, unit, min, max, value, level]) => ({
    ...def(id, label, unit, min, max, value),
    term: `${label} term`,
    scope: 'Synth' as const,
    level,
  })),
  { ...def('synth/lfo.shape', 'Wobble shape', '', 0, 2, 0, ['Smooth', 'Triangle', 'Square']), scope: 'Synth' as const, level: 2 },
  { ...def('synth/unison.count', 'Layers', '', 0, 2, 0, ['1', '2', '3']), scope: 'Synth' as const, level: 2 },
  def('mix/eq.bypass', 'Skip the tone shaping', '', 0, 1, 0, ['Off', 'On']),
  def('mix/eq.low_cut', 'Remove lows below', 'Hz', 20, 1000, 20),
  def('mix/eq.low_shelf.freq', 'Lows up to', 'Hz', 40, 800, 120),
  def('mix/eq.low_shelf.gain', 'Lows', 'dB', -18, 18, 0),
  def('mix/eq.peak1.freq', 'First band at', 'Hz', 60, 4000, 400),
  def('mix/eq.peak1.gain', 'First band', 'dB', -18, 18, 0),
  def('mix/eq.peak1.width', 'First band narrowness', 'Q', 0.3, 8, 1),
  def('mix/eq.peak2.freq', 'Second band at', 'Hz', 400, 16000, 2500),
  def('mix/eq.peak2.gain', 'Second band', 'dB', -18, 18, 0),
  def('mix/eq.peak2.width', 'Second band narrowness', 'Q', 0.3, 8, 1),
  def('mix/eq.high_shelf.freq', 'Highs from', 'Hz', 1000, 18000, 8000),
  def('mix/eq.high_shelf.gain', 'Highs', 'dB', -18, 18, 0),
  def('mix/comp.bypass', 'Skip evening out', '', 0, 1, 1, ['Off', 'On']),
  def('mix/comp.threshold', 'Turn down above', 'dB', -60, 0, -18),
  def('mix/comp.ratio', 'How firmly', ':1', 1, 20, 3),
  def('mix/comp.attack', 'Reacts in', 's', 0.0001, 0.2, 0.01),
  def('mix/comp.release', 'Recovers in', 's', 0.01, 2, 0.15),
  def('mix/comp.makeup', 'Add back', 'dB', 0, 24, 0),
];

const drumSounds = (): DrumSoundView[] =>
  DRUMS.map(({ pitch, name, es: spanish }, i) => ({
    pitch,
    name: say(name, spanish),
    params: [3 + i * 4, 4 + i * 4, 5 + i * 4, 6 + i * 4],
  }));

const paramDefs = (): ParamDef[] =>
  DEFS.map((d) => ({ ...d, options: es() ? d.options.map((o) => OPTIONS_ES[o] ?? o) : d.options }));

const STARTING = [
  { id: 'Plain', name: 'Plain', es: 'Simple', description: 'The synth with nothing changed.', esDescription: 'El sintetizador sin cambios.' },
  { id: 'Warm pluck', name: 'Warm pluck', es: 'Pulsado cálido', description: 'Starts bright and quickly mellows.', esDescription: 'Arranca brillante y se suaviza rápido.' },
  { id: 'Soft pad', name: 'Soft pad', es: 'Colchón suave', description: 'Fades in slowly.', esDescription: 'Entra despacio.' },
];
const startingSounds = () =>
  STARTING.map((s) => ({ id: s.id, name: say(s.name, s.es), description: say(s.description, s.esDescription) }));
/** A stored starting sound reads in the current language; a sound from a file reads as it was named. */
const shownSound = (stored: string | null) => {
  const sound = STARTING.find((s) => s.id === stored);
  return sound ? say(sound.name, sound.es) : stored;
};

const copyTracks = (tracks: TrackView[]) =>
  tracks.map((t) => ({
    ...t,
    notes: t.notes.map((n) => ({ ...n })),
    params: [...t.params],
    automation: t.automation.map((l) => ({ ...l, points: l.points.map((p) => ({ ...p })) })),
  }));

/** Only roughly how a lane moves. The real thing is in Rust. */
function laneValue(lane: LaneView, at: number): number {
  const stepped = DEFS[lane.index].options.length > 0;
  const next = lane.points.findIndex((p) => p.tick > at);
  if (next === 0) return lane.points[0].value;
  if (next < 0) return lane.points[lane.points.length - 1].value;
  const [a, b] = [lane.points[next - 1], lane.points[next]];
  return stepped ? a.value : a.value + ((b.value - a.value) * (at - a.tick)) / (b.tick - a.tick);
}

export function installMock() {
  mockWindows('main');

  let project: string | null = null;
  let bpm = 120;
  let root = 0;
  let minor = false;
  const newTrack = (id: number, name: string, kind: TrackView['kind']): TrackView => ({
    id,
    name,
    kind,
    notes: [],
    params: DEFS.map((d) => d.default),
    automation: [],
    sound: null,
    soundName: null,
  });
  let tracks: TrackView[] = [newTrack(1, say('Melody', 'Melodía'), 'Instrument')];
  let nextId = 1;
  let nextTrack = 2;
  let chords: ChordView[] = [];
  const CHORD_SHAPES: Record<ChordQuality, [number[], string]> = {
    Major: [[0, 4, 7], ''],
    Minor: [[0, 3, 7], 'm'],
    Diminished: [[0, 3, 6], '°'],
  };
  const suffix = (quality: ChordQuality) => (es() && quality === 'Diminished' ? 'dim' : CHORD_SHAPES[quality][1]);
  const makeChord = (start: number, r: number, quality: ChordQuality): ChordView => ({
    start,
    root: r,
    quality,
    name: `${names()[r]}${suffix(quality)}`,
    tones: Array.from({ length: 12 }, (_, pc) => CHORD_SHAPES[quality][0].includes((pc + 12 - r) % 12)),
  });
  let history: TrackView[][] = [];
  let future: TrackView[][] = [];
  let tick = 0;
  let playing = false;
  let metronome = false;
  let lastChanged = true;
  let watched: number | null = null;
  const entry: EntryView = {
    mode: 'keyLocked',
    octave: 4,
    cursor: 0,
    gridTicks: 240,
    snap: true,
    previews: true,
  };

  const find = (id: number) => {
    const t = tracks.find((x) => x.id === id);
    if (!t) throw new Error(say('That track no longer exists.', 'Esa pista ya no existe.'));
    return t;
  };

  function songView(): SongView {
    const scale = minor ? SCALES.minor : SCALES.major;
    const view: SongView = {
      bpm,
      key: {
        root,
        mode: minor ? 'Minor' : 'Major',
        name: `${names()[root]} ${minor ? say('minor', 'menor') : say('major', 'mayor')}`,
        inKey: Array.from({ length: 12 }, (_, pc) => scale.includes((pc + 12 - root) % 12)),
        pitchNames: Array.from({ length: 128 }, (_, p) => `${names()[p % 12]}${Math.floor(p / 12) - 1}`),
        chords: scale.map((step, degree) => {
          const third = (scale[(degree + 2) % 7] + 12 - step) % 12;
          const fifth = (scale[(degree + 4) % 7] + 12 - step) % 12;
          const quality: ChordQuality = third === 4 ? 'Major' : fifth === 6 ? 'Diminished' : 'Minor';
          const r = (root + step) % 12;
          return { root: r, quality, name: `${names()[r]}${suffix(quality)}` };
        }),
      },
      rate: 48000,
      endTick: tracks.flatMap((t) => t.notes).reduce((end, n) => Math.max(end, n.start + n.len), 0),
      trackOrder: tracks.map((t) => t.id),
      changedTracks: lastChanged ? copyTracks(tracks).map((t) => ({ ...t, soundName: shownSound(t.sound) })) : [],
      chords: [...chords]
        .sort((a, b) => a.start - b.start)
        .map((c) => ({ ...c, name: `${names()[c.root]}${suffix(c.quality)}` })),
      canUndo: history.length > 0,
      canRedo: future.length > 0,
      saveError: null,
    };
    lastChanged = false;
    return view;
  }

  function transport(): TransportView {
    return {
      playing,
      recording: false,
      metronome,
      tick,
      bar: Math.floor(tick / 3840) + 1,
      beat: Math.floor((tick % 3840) / 960) + 1,
      plays: say('Plays: all tracks, from bar ', 'Va a sonar: todas las pistas, desde el compás ') + (Math.floor(tick / 3840) + 1),
      audio: { offMessage: null, buffer: 256, rate: 48000, latencyMs: 5.3, dropouts: 0, projectRateDiffers: null },
    };
  }

  const state = () => ({ project, song: songView(), transport: transport(), entry: { ...entry } });

  function edit(change: () => void) {
    history.push(copyTracks(tracks));
    future = [];
    change();
    lastChanged = true;
  }

  const handlers: Record<string, (a: any) => unknown> = {
    recent_projects: () => ['/home/me/songs/first-song', '/home/me/songs/second-song'],
    pick_folder: () => '/home/me/songs/my-song',
    create_project: ({ folder }) => {
      project = folder.split('/').pop();
      lastChanged = true;
      return state();
    },
    open_project: ({ folder }) => {
      project = folder.split('/').pop();
      lastChanged = true;
      return state();
    },
    close_project: () => {
      project = null;
    },
    current_state: () => {
      lastChanged = true;
      return state();
    },
    set_chord: ({ start, root: r, quality }) => {
      chords = chords.filter((c) => c.start !== start).concat(makeChord(start, r, quality));
      return songView();
    },
    remove_chord: ({ start }) => {
      chords = chords.filter((c) => c.start !== start);
      return songView();
    },
    starting_sounds: () => startingSounds(),
    choose_sound: ({ track, id }) => {
      edit(() => (find(track).sound = id));
      return songView();
    },
    set_waveform: ({ track, shape }) => {
      edit(() => {
        const t = find(track);
        for (let i = 0; i < 16; i++) {
          const n = i + 1;
          const odd = n % 2 === 1;
          const level = shape === 'Saw' ? 1 / n : shape === 'Square' ? (odd ? 1 / n : 0) : odd ? 1 / (n * n) : 0;
          t.params[DEFS.findIndex((d) => d.id === `synth/harmonic.${String(n).padStart(2, '0')}`)] = level;
        }
      });
      return songView();
    },
    pick_sound_file: () => '/home/me/my-sound.json',
    save_sound: ({ track }) => {
      edit(() => (find(track).sound = 'my-sound'));
      return songView();
    },
    load_sound: ({ track }) => {
      edit(() => (find(track).sound = 'my-sound'));
      return songView();
    },
    param_defs: () => paramDefs(),
    drum_sounds: () => drumSounds(),
    language: () => ({ language, choice, system: SYSTEM }),
    set_language: ({ choice: chosen }): TextViews => {
      choice = chosen;
      language = chosen ?? SYSTEM;
      lastChanged = true;
      return {
        language: { language, choice, system: SYSTEM },
        paramDefs: paramDefs(),
        startingSounds: startingSounds(),
        drumSounds: drumSounds(),
        state: state(),
      };
    },
    add_track: ({ kind }) => {
      const id = nextTrack++;
      const count = tracks.filter((t) => t.kind === kind).length;
      const base = kind === 'Drums' ? say('Drums', 'Batería') : say('Instrument', 'Instrumento');
      edit(() => tracks.push(newTrack(id, count ? `${base} ${count + 1}` : base, kind)));
      return [id, songView()];
    },
    rename_track: ({ track, name }) => {
      edit(() => (find(track).name = name.trim()));
      return songView();
    },
    move_track: ({ track, to }) => {
      edit(() => {
        const moved = find(track);
        tracks = tracks.filter((t) => t !== moved);
        tracks.splice(Math.min(to, tracks.length), 0, moved);
      });
      return songView();
    },
    delete_track: ({ track }) => {
      edit(() => (tracks = tracks.filter((t) => t.id !== track)));
      return songView();
    },
    set_param: ({ track, id, value }) => {
      // Only roughly what a macro does, enough to see controls move together.
      if (id === 'synth/macro.body') {
        edit(() => {
          const t = find(track);
          const before = t.params[DEFS.findIndex((d) => d.id === id)];
          for (const n of ['01', '02', '03', '04']) {
            const i = DEFS.findIndex((d) => d.id === `synth/harmonic.${n}`);
            t.params[i] = Math.min(1, Math.max(0, t.params[i] + (value - before) * 0.3));
          }
        });
      }
      if (find(track).automation.some((l) => l.setting === id && l.points.length > 0)) {
        throw new Error(say(`${id} is automated, so its lane decides.`, `${id} está automatizado, así que lo decide su carril.`));
      }
      edit(() => (find(track).params[DEFS.findIndex((d) => d.id === id)] = value));
      return songView();
    },
    add_note: ({ track, note }) => {
      const id = nextId++;
      edit(() => find(track).notes.push({ id, strength: 0.8, ...note }));
      return [id, songView()];
    },
    change_note: ({ track, note, change }) => {
      edit(() => {
        const n = find(track).notes.find((x) => x.id === note);
        if (n) Object.assign(n, change);
      });
      return songView();
    },
    delete_notes: ({ track, notes: ids }) => {
      edit(() => {
        const t = find(track);
        t.notes = t.notes.filter((n) => !ids.includes(n.id));
      });
      return songView();
    },
    set_tempo: ({ bpm: value }) => {
      bpm = value;
      return songView();
    },
    set_key: ({ root: r, minor: m }) => {
      root = r;
      minor = m;
      return songView();
    },
    begin_gesture: () => {},
    end_gesture: () => {},
    undo: () => {
      const previous = history.pop();
      if (previous) {
        future.push(tracks);
        tracks = previous;
        lastChanged = true;
      }
      return songView();
    },
    redo: () => {
      const next = future.pop();
      if (next) {
        history.push(tracks);
        tracks = next;
        lastChanged = true;
      }
      return songView();
    },
    describe_pitch: ({ pitch, tick: at }) => {
      const over = [...chords].sort((a, b) => b.start - a.start).find((c) => c.start <= (at ?? 0));
      const note = `${names()[pitch % 12]}${Math.floor(pitch / 12) - 1}: ${say('a note', 'una nota')}`;
      if (!over) return note;
      const name = `${names()[over.root]}${suffix(over.quality)}`;
      const stable = over.tones[pitch % 12];
      return `${note}, ${stable ? say('stable over', 'estable sobre') : say('tense over', 'tensa sobre')} ${name}`;
    },
    transport: () => {
      if (playing) tick += 16;
      return transport();
    },
    poll: (): [TransportView, MeterView, AutomatedView[]] => {
      if (playing) tick += 16;
      const peak = (i: number) => (playing ? 0.3 + 0.2 * Math.sin(tick / 200 + i) : 0);
      return [
        transport(),
        { tracks: tracks.map((t, i) => ({ id: t.id, peak: peak(i) })), song: peak(0) * 1.5, over: false },
        tracks
          .filter((t) => t.automation.length > 0)
          .map((t) => ({
            track: t.id,
            values: t.automation
              .filter((l) => l.points.length > 0)
              .map((l): [number, number] => [l.index, laneValue(l, tick)]),
          })),
      ];
    },
    add_lane: ({ track, setting }) => {
      const t = find(track);
      const index = DEFS.findIndex((d) => d.id === setting);
      if (!t.automation.some((l) => l.setting === setting)) {
        edit(() => find(track).automation.push({ setting, index, points: [{ tick: 0, value: find(track).params[index] }] }));
      }
      return songView();
    },
    remove_lane: ({ track, setting }) => {
      edit(() => {
        const t = find(track);
        t.automation = t.automation.filter((l) => l.setting !== setting);
      });
      return songView();
    },
    add_lane_point: ({ track, setting, tick: at, value }) => {
      edit(() => {
        const lane = find(track).automation.find((l) => l.setting === setting)!;
        lane.points = lane.points.filter((p) => p.tick !== at).concat({ tick: at, value });
        lane.points.sort((a, b) => a.tick - b.tick);
      });
      return songView();
    },
    move_lane_point: ({ track, setting, from, to, value }) => {
      let landed = to;
      edit(() => {
        const lane = find(track).automation.find((l) => l.setting === setting)!;
        const i = lane.points.findIndex((p) => p.tick === from);
        const lowest = i === 0 ? 0 : lane.points[i - 1].tick + 1;
        const highest = i + 1 < lane.points.length ? lane.points[i + 1].tick - 1 : Infinity;
        landed = Math.min(highest, Math.max(lowest, to));
        lane.points[i] = { tick: landed, value };
      });
      return [landed, songView()];
    },
    delete_lane_point: ({ track, setting, tick: at }) => {
      edit(() => {
        const lane = find(track).automation.find((l) => l.setting === setting)!;
        lane.points = lane.points.filter((p) => p.tick !== at);
      });
      return songView();
    },
    watch_track: ({ track }) => {
      watched = track;
    },
    mix_view: (): MixView => {
      if (watched === null || !playing) return { reductionDb: 0, spectrum: [] };
      const t = find(watched);
      const value = (id: string) => t.params[DEFS.findIndex((d) => d.id === id)];
      const cut = value('mix/eq.low_cut');
      const spectrum = Array.from({ length: 96 }, (_, i) => {
        const hz = 20 * Math.pow(1000, i / 95);
        const shape = -18 - i * 0.35 + 6 * Math.sin(i / 3 + tick / 300);
        return shape + (value('mix/eq.bypass') < 0.5 && hz < cut ? -24 : 0);
      });
      const on = value('mix/comp.bypass') < 0.5;
      return { reductionDb: on ? 4 + 3 * Math.sin(tick / 150) : 0, spectrum };
    },
    eq_curve: ({ track }) => {
      const t = find(track);
      const value = (id: string) => t.params[DEFS.findIndex((d) => d.id === id)];
      // Only roughly the shape. The real one is the filters' own response, in Rust.
      return Array.from({ length: 192 }, (_, i) => {
        const hz = 20 * Math.pow(1000, i / 191);
        const octavesFrom = (at: number) => Math.log2(hz / at);
        const bump = (at: number, gain: number) => gain * Math.exp(-(octavesFrom(at) ** 2));
        const shelf = (at: number, gain: number, side: number) => gain / (1 + Math.exp(side * 3 * octavesFrom(at)));
        const cut = value('mix/eq.low_cut');
        return (
          (cut > 20 && hz < cut ? 12 * octavesFrom(cut) : 0) +
          shelf(value('mix/eq.low_shelf.freq'), value('mix/eq.low_shelf.gain'), 1) +
          bump(value('mix/eq.peak1.freq'), value('mix/eq.peak1.gain')) +
          bump(value('mix/eq.peak2.freq'), value('mix/eq.peak2.gain')) +
          shelf(value('mix/eq.high_shelf.freq'), value('mix/eq.high_shelf.gain'), -1)
        );
      });
    },
    play: () => ((playing = true), transport()),
    stop: () => ((playing = false), [transport(), songView()]),
    record: () => transport(),
    seek: ({ tick: t }) => ((tick = t), transport()),
    set_metronome: ({ on }) => ((metronome = on), transport()),
    preview_on: () => {},
    preview_off: () => {},
    set_previews: ({ on }) => ((entry.previews = on), { ...entry }),
    set_entry_mode: ({ chromatic }) => ((entry.mode = chromatic ? 'chromatic' : 'keyLocked'), { ...entry }),
    set_grid: ({ ticks, snap }) => ((entry.gridTicks = ticks), (entry.snap = snap), { ...entry }),
    set_cursor: ({ tick: t }) => ((entry.cursor = t), { ...entry }),
    move_cursor: ({ steps }) => {
      entry.cursor = Math.max(0, entry.cursor + steps * entry.gridTicks);
      return { ...entry };
    },
    key_down: ({ track, code }) => {
      const degree = 'ASDFGHJ'.indexOf(code.replace('Key', ''));
      if (degree < 0) return null;
      const scale = minor ? SCALES.minor : SCALES.major;
      const pitch = (entry.octave + 1) * 12 + root + scale[degree];
      const id = nextId++;
      edit(() => find(track).notes.push({ id, pitch, start: entry.cursor, len: entry.gridTicks, strength: 0.8 }));
      entry.cursor += entry.gridTicks;
      return [songView(), { ...entry }];
    },
    key_up: () => null,
    release_keys: () => songView(),
    pick_export_file: () => '/home/me/song.wav',
    start_export: () => {},
    export_status: () => null,
    clear_export: () => {},
  };

  mockIPC((command, args) => {
    const handler = handlers[command];
    if (!handler) throw new Error(`the mock has no ${command}`);
    return handler(args);
  });
}
