// Every call into Rust, typed. The song lives there: this side draws what it reads back.
import { invoke } from '@tauri-apps/api/core';

import type { Language } from './i18n/index.svelte';

export interface NoteView {
  id: number;
  pitch: number;
  start: number;
  len: number;
  strength: number;
}

export interface TrackView {
  id: number;
  name: string;
  kind: TrackKind;
  notes: NoteView[];
  /** What each setting really is, macros and all, in the order of `paramDefs`. */
  params: number[];
  automation: LaneView[];
  /** The sound last put on this track, as the project stores it: a starting sound's id, or the name
   *  a sound file gave it. */
  sound: string | null;
  /** That sound's name as it is shown, in the current language for a starting sound. */
  soundName: string | null;
}

export interface StartingSoundView {
  /** What a track stores and what choosing it sends, whatever the language. */
  id: string;
  name: string;
  description: string;
}

export type Waveform = 'Saw' | 'Square' | 'Triangle';

export interface LanePoint {
  tick: number;
  value: number;
}

/** A setting that changes over the song. */
export interface LaneView {
  setting: string;
  /** The setting's position in `paramDefs`. */
  index: number;
  points: LanePoint[];
}

/** What a track's automated settings are at the current position. */
export interface AutomatedView {
  track: number;
  /** [position in `paramDefs`, value]. */
  values: [number, number][];
}

export type TrackKind = 'Instrument' | 'Drums';

export interface ParamDef {
  id: string;
  label: string;
  term: string;
  description: string;
  /** A code the interface words, for example `cents` or `Hz`. */
  unit: string;
  min: number;
  max: number;
  default: number;
  exponential: boolean;
  /** The names of a stepped setting's values. Empty for one that moves smoothly. */
  options: string[];
  scope: 'Synth' | 'Drum' | 'Mix';
  level: number;
}

export interface DrumSoundView {
  pitch: number;
  name: string;
  /** Positions in `paramDefs`: pitch, length, tone, level. */
  params: number[];
}

export interface MeterView {
  tracks: { id: number; peak: number }[];
  song: number;
  over: boolean;
}

export interface MixView {
  /** The most the compressor has turned the track down since the last read, in dB. */
  reductionDb: number;
  /** The track's sound after its EQ: levels in dB, evenly across the picture from low to high. */
  spectrum: number[];
}

export interface KeyView {
  root: number;
  mode: 'Major' | 'Minor';
  name: string;
  inKey: boolean[];
  pitchNames: string[];
  /** The seven chords built on the notes of this key. */
  chords: ChordChoice[];
}

export type ChordQuality = 'Major' | 'Minor' | 'Diminished';

export interface ChordChoice {
  root: number;
  quality: ChordQuality;
  name: string;
}

export interface ChordView extends ChordChoice {
  start: number;
  /** For each pitch class, whether it's in the chord, and so stable over it. */
  tones: boolean[];
}

export interface SongView {
  bpm: number;
  key: KeyView;
  rate: number;
  endTick: number;
  trackOrder: number[];
  changedTracks: TrackView[];
  chords: ChordView[];
  canUndo: boolean;
  canRedo: boolean;
  saveError: string | null;
}

export interface AudioView {
  offMessage: string | null;
  buffer: number;
  rate: number;
  latencyMs: number;
  dropouts: number;
  projectRateDiffers: number | null;
}

export interface TransportView {
  playing: boolean;
  recording: boolean;
  metronome: boolean;
  tick: number;
  bar: number;
  beat: number;
  plays: string;
  audio: AudioView;
}

export interface EntryView {
  mode: 'keyLocked' | 'chromatic';
  octave: number;
  cursor: number;
  gridTicks: number;
  snap: boolean;
  previews: boolean;
}

export interface AppState {
  project: string | null;
  song: SongView;
  transport: TransportView;
  entry: EntryView;
}

export interface ExportReport {
  path: string;
  seconds: number;
  peak: number;
  peakDb: number;
  overFullScale: boolean;
}

export type ExportStatus =
  | { state: 'rendering'; progress: number }
  | { state: 'done'; report: ExportReport }
  | { state: 'failed'; message: string };

export interface LanguageView {
  /** What the interface speaks now. */
  language: Language;
  /** What the user chose. `null` follows the system. */
  choice: Language | null;
  system: Language;
}

/** Everything that carries text, after the language changes. */
export interface TextViews {
  language: LanguageView;
  paramDefs: ParamDef[];
  startingSounds: StartingSoundView[];
  drumSounds: DrumSoundView[];
  state: AppState;
}

export interface NoteFields {
  pitch: number;
  start: number;
  len: number;
  strength?: number;
}

export type NoteChange = Partial<Pick<NoteView, 'pitch' | 'start' | 'len' | 'strength'>>;

export const api = {
  recentProjects: () => invoke<string[]>('recent_projects'),
  pickFolder: () => invoke<string | null>('pick_folder'),
  createProject: (folder: string) => invoke<AppState>('create_project', { folder }),
  openProject: (folder: string) => invoke<AppState>('open_project', { folder }),
  closeProject: () => invoke<void>('close_project'),
  currentState: () => invoke<AppState>('current_state'),

  addNote: (track: number, note: NoteFields) => invoke<[number, SongView]>('add_note', { track, note }),
  changeNote: (track: number, note: number, change: NoteChange) =>
    invoke<SongView>('change_note', { track, note, change }),
  deleteNotes: (track: number, notes: number[]) => invoke<SongView>('delete_notes', { track, notes }),
  setTempo: (bpm: number) => invoke<SongView>('set_tempo', { bpm }),
  setKey: (root: number, minor: boolean) => invoke<SongView>('set_key', { root, minor }),
  addTrack: (kind: TrackKind) => invoke<[number, SongView]>('add_track', { kind }),
  renameTrack: (track: number, name: string) => invoke<SongView>('rename_track', { track, name }),
  moveTrack: (track: number, to: number) => invoke<SongView>('move_track', { track, to }),
  deleteTrack: (track: number) => invoke<SongView>('delete_track', { track }),
  setParam: (track: number, id: string, value: number) => invoke<SongView>('set_param', { track, id, value }),
  addLane: (track: number, setting: string) => invoke<SongView>('add_lane', { track, setting }),
  removeLane: (track: number, setting: string) => invoke<SongView>('remove_lane', { track, setting }),
  addLanePoint: (track: number, setting: string, tick: number, value: number) =>
    invoke<SongView>('add_lane_point', { track, setting, tick, value }),
  moveLanePoint: (track: number, setting: string, from: number, to: number, value: number) =>
    invoke<[number, SongView]>('move_lane_point', { track, setting, from, to, value }),
  deleteLanePoint: (track: number, setting: string, tick: number) =>
    invoke<SongView>('delete_lane_point', { track, setting, tick }),
  startingSounds: () => invoke<StartingSoundView[]>('starting_sounds'),
  /** `id` is the starting sound's id, from `StartingSoundView.id`. */
  chooseSound: (track: number, id: string) => invoke<SongView>('choose_sound', { track, id }),
  setWaveform: (track: number, shape: Waveform) => invoke<SongView>('set_waveform', { track, shape }),
  pickSoundFile: (saving: boolean) => invoke<string | null>('pick_sound_file', { saving }),
  saveSound: (track: number, path: string) => invoke<SongView>('save_sound', { track, path }),
  loadSound: (track: number, path: string) => invoke<SongView>('load_sound', { track, path }),
  paramDefs: () => invoke<ParamDef[]>('param_defs'),
  drumSounds: () => invoke<DrumSoundView[]>('drum_sounds'),
  language: () => invoke<LanguageView>('language'),
  /** `null` goes back to following the system. */
  setLanguage: (choice: Language | null) => invoke<TextViews>('set_language', { choice }),

  beginGesture: () => invoke<void>('begin_gesture'),
  endGesture: () => invoke<void>('end_gesture'),
  undo: () => invoke<SongView>('undo'),
  redo: () => invoke<SongView>('redo'),
  describePitch: (pitch: number, tick?: number) => invoke<string>('describe_pitch', { pitch, tick: tick ?? null }),
  setChord: (start: number, root: number, quality: ChordQuality) =>
    invoke<SongView>('set_chord', { start, root, quality }),
  removeChord: (start: number) => invoke<SongView>('remove_chord', { start }),

  transport: () => invoke<TransportView>('transport'),
  poll: () => invoke<[TransportView, MeterView, AutomatedView[]]>('poll'),
  watchTrack: (track: number | null) => invoke<void>('watch_track', { track }),
  mixView: () => invoke<MixView>('mix_view'),
  eqCurve: (track: number) => invoke<number[]>('eq_curve', { track }),
  play: () => invoke<TransportView>('play'),
  stop: () => invoke<[TransportView, SongView]>('stop'),
  record: () => invoke<TransportView>('record'),
  seek: (tick: number) => invoke<TransportView>('seek', { tick }),
  setMetronome: (on: boolean) => invoke<TransportView>('set_metronome', { on }),

  previewOn: (key: number, track: number, pitch: number) => invoke<void>('preview_on', { key, track, pitch }),
  previewOff: (key: number) => invoke<void>('preview_off', { key }),
  setPreviews: (on: boolean) => invoke<EntryView>('set_previews', { on }),
  setEntryMode: (chromatic: boolean) => invoke<EntryView>('set_entry_mode', { chromatic }),
  setGrid: (ticks: number, snap: boolean) => invoke<EntryView>('set_grid', { ticks, snap }),
  setCursor: (tick: number) => invoke<EntryView>('set_cursor', { tick }),
  moveCursor: (steps: number) => invoke<EntryView>('move_cursor', { steps }),
  keyDown: (track: number, code: string) => invoke<[SongView, EntryView] | null>('key_down', { track, code }),
  keyUp: (code: string) => invoke<[SongView, EntryView] | null>('key_up', { code }),
  releaseKeys: () => invoke<SongView>('release_keys'),

  pickExportFile: () => invoke<string | null>('pick_export_file'),
  startExport: (path: string) => invoke<void>('start_export', { path }),
  exportStatus: () => invoke<ExportStatus | null>('export_status'),
  clearExport: () => invoke<void>('clear_export'),
};
