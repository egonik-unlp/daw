// The drum grid's coordinates, kept apart from drawing and events so both agree on them.
import type { NoteView } from './api';

export const RULER_HEIGHT = 24;
export const STRENGTH_HEIGHT = 64;
export const GUTTER_WIDTH = 104;
/** A hit this close to a click counts as clicked when there's no grid to go by. */
const FREE_HIT_PIXELS = 6;

export interface GridView {
  width: number;
  height: number;
  startTick: number;
  ticksPerPixel: number;
  lanes: number;
}

export const lanesBottom = (v: GridView) => v.height - STRENGTH_HEIGHT;
export const laneHeight = (v: GridView) => (lanesBottom(v) - RULER_HEIGHT) / Math.max(1, v.lanes);
export const xOfTick = (v: GridView, tick: number) => GUTTER_WIDTH + (tick - v.startTick) / v.ticksPerPixel;
export const tickOfX = (v: GridView, x: number) => v.startTick + (x - GUTTER_WIDTH) * v.ticksPerPixel;
export const yOfLane = (v: GridView, lane: number) => RULER_HEIGHT + lane * laneHeight(v);
export const ticksInView = (v: GridView) => (v.width - GUTTER_WIDTH) * v.ticksPerPixel;

export function laneOfY(v: GridView, y: number): number {
  return Math.max(0, Math.min(v.lanes - 1, Math.floor((y - RULER_HEIGHT) / laneHeight(v))));
}

export type GridRegion = 'ruler' | 'gutter' | 'lanes' | 'strength';

export function gridRegionAt(v: GridView, x: number, y: number): GridRegion {
  if (y < RULER_HEIGHT) return 'ruler';
  if (y >= lanesBottom(v)) return 'strength';
  return x < GUTTER_WIDTH ? 'gutter' : 'lanes';
}

/** The cell a tick falls in, which is where a click there means. */
export function cellOf(tick: number, grid: number, snap: boolean): number {
  const t = Math.max(0, tick);
  return snap ? Math.floor(t / grid) * grid : Math.round(t);
}

/** The hit in this lane at this tick: in the same cell, or near it with no grid to go by. */
export function hitAt(
  hits: NoteView[],
  pitch: number,
  tick: number,
  grid: number,
  snap: boolean,
  ticksPerPixel: number,
): NoteView | undefined {
  const cell = cellOf(tick, grid, snap);
  const inLane = hits.filter((n) => n.pitch === pitch);
  return snap
    ? inLane.find((n) => cellOf(n.start, grid, true) === cell)
    : inLane.find((n) => Math.abs(n.start - tick) <= FREE_HIT_PIXELS * ticksPerPixel);
}
