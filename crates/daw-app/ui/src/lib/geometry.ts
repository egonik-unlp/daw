// The piano roll's coordinates, kept apart from drawing and events so both agree on them.
import type { NoteView } from './api';

export const RULER_HEIGHT = 24;
export const CHORD_ROW_HEIGHT = 24;
export const STRENGTH_HEIGHT = 56;
export const GUTTER_WIDTH = 52;
export const ROW_HEIGHT = 14;
export const TOP_PITCH = 127;
export const RESIZE_EDGE = 6;
const MIN_NOTE_PIXELS = 3;

export interface View {
  width: number;
  height: number;
  /** The tick at the left edge of the notes. */
  startTick: number;
  ticksPerPixel: number;
  /** How far the rows are scrolled, in pixels. */
  scrollY: number;
  /** Where the rows of notes begin: below the ruler, and below the chord row when it shows. */
  top: number;
}

export const notesBottom = (v: View) => v.height - STRENGTH_HEIGHT;
export const xOfTick = (v: View, tick: number) => GUTTER_WIDTH + (tick - v.startTick) / v.ticksPerPixel;
export const tickOfX = (v: View, x: number) => v.startTick + (x - GUTTER_WIDTH) * v.ticksPerPixel;
export const yOfPitch = (v: View, pitch: number) => v.top + (TOP_PITCH - pitch) * ROW_HEIGHT - v.scrollY;
export const pitchOfY = (v: View, y: number) =>
  Math.max(0, Math.min(TOP_PITCH, TOP_PITCH - Math.floor((y - v.top + v.scrollY) / ROW_HEIGHT)));
export const ticksInView = (v: View) => (v.width - GUTTER_WIDTH) * v.ticksPerPixel;

export type Region = 'gutter' | 'ruler' | 'chords' | 'notes' | 'strength';

export function regionAt(v: View, x: number, y: number): Region {
  if (y < RULER_HEIGHT) return 'ruler';
  if (y < v.top) return 'chords';
  if (y >= notesBottom(v)) return 'strength';
  if (x < GUTTER_WIDTH) return 'gutter';
  return 'notes';
}

export interface NoteHit {
  note: NoteView;
  /** On the note's right edge, so a drag there changes its length. */
  onEnd: boolean;
}

/** The note under a point, the topmost one if several overlap. */
export function noteAt(v: View, notes: NoteView[], x: number, y: number): NoteHit | null {
  const pitch = pitchOfY(v, y);
  for (let i = notes.length - 1; i >= 0; i--) {
    const note = notes[i];
    if (note.pitch !== pitch) continue;
    const left = xOfTick(v, note.start);
    const right = Math.max(left + MIN_NOTE_PIXELS, xOfTick(v, note.start + note.len));
    if (x >= left && x <= right) {
      return { note, onEnd: x >= right - RESIZE_EDGE && right - left > RESIZE_EDGE };
    }
  }
  return null;
}

/** The nearest grid line, or the tick itself with snapping off. */
export function snapTick(tick: number, grid: number, snap: boolean): number {
  const t = Math.max(0, tick);
  return snap ? Math.round(t / grid) * grid : Math.round(t);
}

/** The grid line at or before a tick, which is where a click in a cell means. */
export function floorTick(tick: number, grid: number, snap: boolean): number {
  const t = Math.max(0, tick);
  return snap ? Math.floor(t / grid) * grid : Math.round(t);
}
