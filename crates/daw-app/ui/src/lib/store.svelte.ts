// What the interface last read from Rust, plus state that's only about the view.
import type {
  AutomatedView,
  DrumSoundView,
  EntryView,
  LanguageView,
  MeterView,
  ParamDef,
  SongView,
  StartingSoundView,
  TextViews,
  TrackView,
  TransportView,
} from './api';
import { num, setLocale, t } from './i18n/index.svelte';

export const TICKS_PER_BEAT = 960;
export const TICKS_PER_BAR = TICKS_PER_BEAT * 4;
export const DEFAULT_BARS = 8;
/** How long a meter takes to fall by half once the sound has gone. */
const METER_HALF_LIFE_MS = 250;

class Store {
  project = $state<string | null>(null);
  song = $state<SongView | null>(null);
  tracks = $state<Map<number, TrackView>>(new Map());
  transport = $state<TransportView | null>(null);
  entry = $state<EntryView | null>(null);

  selectedTrack = $state<number | null>(null);
  selectedNotes = $state<Set<number>>(new Set());
  noteEntry = $state(false);
  /** Read out politely by screen readers. */
  announcement = $state('');
  error = $state<string | null>(null);
  /** The part of the song the piano roll shows, for the overview to mark. */
  viewStart = $state(0);
  viewEnd = $state(TICKS_PER_BAR * DEFAULT_BARS);
  exportOpen = $state(false);
  /** Showing the chord row although it's empty, because it was asked for. */
  chordRowOpen = $state(false);
  /** The language spoken, what the user chose, and what the system gives. */
  language = $state<LanguageView>({ language: 'en', choice: null, system: 'en' });
  settingsOpen = $state(false);
  /** Every setting there is. Only their wording changes while the app runs, with the language. */
  paramDefs = $state<ParamDef[]>([]);
  drumSounds = $state<DrumSoundView[]>([]);
  startingSounds = $state<StartingSoundView[]>([]);
  /** How far a track's sound panel is open. Tracks not in here are at the macros. */
  soundLevels = $state<Map<number, number>>(new Map());
  /** What each meter shows, by track id, and the whole song's. */
  meters = $state<Map<number, number>>(new Map());
  songMeter = $state(0);
  songOver = $state(false);
  /** Which panel shows under the song on a track that has more than notes. */
  panel = $state<'notes' | 'sound' | 'mix' | 'automation'>('notes');
  /** Settings a lane has moved from their fixed value now, by track and then position in the list. */
  automated = $state<Map<number, Map<number, number>>>(new Map());

  applyLanguage(view: LanguageView) {
    this.language = view;
    setLocale(view.language);
  }

  /** After a change of language: every text swaps, and nothing about the song or the view moves. */
  applyTexts(views: TextViews) {
    this.applyLanguage(views.language);
    this.paramDefs = views.paramDefs;
    this.startingSounds = views.startingSounds;
    this.drumSounds = views.drumSounds;
    if (this.project) {
      this.applySong(views.state.song);
      this.transport = views.state.transport;
      this.entry = views.state.entry;
    }
  }

  applySong(view: SongView) {
    const tracks = new Map(this.tracks);
    for (const id of tracks.keys()) {
      if (!view.trackOrder.includes(id)) tracks.delete(id);
    }
    for (const track of view.changedTracks) tracks.set(track.id, track);
    this.tracks = tracks;
    // What a lane says for these comes back with the next poll: until then, these are the truth.
    if (view.changedTracks.some((t) => this.automated.has(t.id))) {
      const automated = new Map(this.automated);
      for (const track of view.changedTracks) automated.delete(track.id);
      this.automated = automated;
    }
    this.song = view;
    if (this.selectedTrack === null || !tracks.has(this.selectedTrack)) {
      this.selectedTrack = view.trackOrder[0] ?? null;
    }
    const ids = new Set(this.currentTrack()?.notes.map((n) => n.id));
    if ([...this.selectedNotes].some((id) => !ids.has(id))) {
      this.selectedNotes = new Set([...this.selectedNotes].filter((id) => ids.has(id)));
    }
  }

  /** Peaks arrive as they are. Falling back slowly is what makes them readable. */
  applyMeters(view: MeterView, elapsedMs: number) {
    const fall = Math.pow(0.5, elapsedMs / METER_HALF_LIFE_MS);
    const next = new Map<number, number>();
    for (const { id, peak } of view.tracks) {
      next.set(id, Math.max(peak, (this.meters.get(id) ?? 0) * fall));
    }
    this.meters = next;
    this.songMeter = Math.max(view.song, this.songMeter * fall);
    this.songOver = view.over;
  }

  /** Controls move with their lanes. */
  applyAutomated(views: AutomatedView[]) {
    if (views.length === 0 && this.automated.size === 0) return;
    this.automated = new Map(views.map((v) => [v.track, new Map(v.values)]));
  }

  /** A setting's value on a track now, by its id: what its lane says if it has one. */
  param(track: TrackView, id: string): number {
    const index = this.paramDefs.findIndex((d) => d.id === id);
    return this.automated.get(track.id)?.get(index) ?? track.params[index] ?? 0;
  }

  isAutomated(track: TrackView, id: string): boolean {
    return track.automation.some((l) => l.setting === id && l.points.length > 0);
  }

  currentTrack(): TrackView | undefined {
    return this.selectedTrack === null ? undefined : this.tracks.get(this.selectedTrack);
  }

  reset() {
    this.project = null;
    this.song = null;
    this.tracks = new Map();
    this.transport = null;
    this.entry = null;
    this.selectedTrack = null;
    this.selectedNotes = new Set();
    this.noteEntry = false;
    this.panel = 'notes';
    this.automated = new Map();
    this.soundLevels = new Map();
    this.chordRowOpen = false;
    this.meters = new Map();
    this.songMeter = 0;
    this.songOver = false;
  }
}

export const store = new Store();

export function barAndBeat(tick: number): string {
  const bar = Math.floor(tick / TICKS_PER_BAR) + 1;
  const beat = Math.floor((tick % TICKS_PER_BAR) / TICKS_PER_BEAT) + 1;
  return t.barBeat(bar, String(beat));
}

/** The whole song's length for drawing: it always leaves room to write more. */
export function songLength(endTick: number): number {
  const bars = Math.max(DEFAULT_BARS, Math.ceil(endTick / TICKS_PER_BAR) + 4);
  return bars * TICKS_PER_BAR;
}

/** A linear level in decibels, spelled for reading and for screen readers. */
export function decibels(level: number): string {
  if (level <= 0.001) return t.silent;
  const db = 20 * Math.log10(level);
  return t.decibels(`${db < 0 ? '−' : ''}${num(Math.abs(db), 1)}`);
}

export function report(error: unknown) {
  store.error = String(error);
}
