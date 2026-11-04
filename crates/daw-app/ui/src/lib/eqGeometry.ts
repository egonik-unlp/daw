// Where things go on the EQ picture. Across is frequency, evenly by ratio; up and down is how much a
// band changes the sound. The spectrum behind the curve has its own scale, from silence to full level.
import type { Catalog } from './i18n/en';

export const LOWEST_HZ = 20;
export const HIGHEST_HZ = 20_000;
export const GUTTER_LEFT = 34;
export const GUTTER_RIGHT = 10;
export const GUTTER_BOTTOM = 18;
/** The curve's range, in dB up or down from the middle. */
export const CURVE_RANGE_DB = 24;
export const SPECTRUM_FLOOR_DB = -90;

export interface Plot {
  width: number;
  height: number;
}

const plotWidth = (p: Plot) => p.width - GUTTER_LEFT - GUTTER_RIGHT;
const plotHeight = (p: Plot) => p.height - GUTTER_BOTTOM;

export function frequencyToX(p: Plot, hz: number): number {
  return GUTTER_LEFT + (Math.log(hz / LOWEST_HZ) / Math.log(HIGHEST_HZ / LOWEST_HZ)) * plotWidth(p);
}

export function xToFrequency(p: Plot, x: number): number {
  const across = Math.min(1, Math.max(0, (x - GUTTER_LEFT) / plotWidth(p)));
  return LOWEST_HZ * Math.pow(HIGHEST_HZ / LOWEST_HZ, across);
}

export function positionToX(p: Plot, across: number): number {
  return GUTTER_LEFT + across * plotWidth(p);
}

export function gainToY(p: Plot, db: number): number {
  return plotHeight(p) * (0.5 - db / (2 * CURVE_RANGE_DB));
}

export function yToGain(p: Plot, y: number): number {
  return (0.5 - y / plotHeight(p)) * 2 * CURVE_RANGE_DB;
}

export function levelToY(p: Plot, db: number): number {
  const height = plotHeight(p);
  return height * (Math.max(SPECTRUM_FLOOR_DB, Math.min(0, db)) / SPECTRUM_FLOOR_DB);
}

/** A part of the sound. What it is called and what it does are in the catalog, under `eqRegions`. */
export interface Region {
  id: keyof Catalog['eqRegions'];
  from: number;
  to: number;
}

export const REGIONS: Region[] = [
  { id: 'rumble', from: 20, to: 60 },
  { id: 'weight', from: 60, to: 250 },
  { id: 'body', from: 250, to: 800 },
  { id: 'character', from: 800, to: 2500 },
  { id: 'presence', from: 2500, to: 6000 },
  { id: 'air', from: 6000, to: 20000 },
];

export function regionAt(hz: number): Region {
  return REGIONS.find((r) => hz < r.to) ?? REGIONS[REGIONS.length - 1];
}

/** A band's handle on the picture. A low cut has no height of its own, so it only moves sideways. */
/** Its name is the catalog's `eqGroups[id]`, and what dragging it does is `eqBands[id]`. */
export interface Band {
  id: keyof Catalog['eqBands'];
  frequency: string;
  gain: string | null;
}

export const BANDS: Band[] = [
  { id: 'lowCut', frequency: 'mix/eq.low_cut', gain: null },
  { id: 'lows', frequency: 'mix/eq.low_shelf.freq', gain: 'mix/eq.low_shelf.gain' },
  { id: 'first', frequency: 'mix/eq.peak1.freq', gain: 'mix/eq.peak1.gain' },
  { id: 'second', frequency: 'mix/eq.peak2.freq', gain: 'mix/eq.peak2.gain' },
  { id: 'highs', frequency: 'mix/eq.high_shelf.freq', gain: 'mix/eq.high_shelf.gain' },
];
