// Where things go on the EQ picture. Across is frequency, evenly by ratio; up and down is how much a
// band changes the sound. The spectrum behind the curve has its own scale, from silence to full level.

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

export interface Region {
  name: string;
  term: string;
  from: number;
  to: number;
  says: string;
}

/** What each part of the sound does, in plain words. */
export const REGIONS: Region[] = [
  { name: 'Rumble', term: 'Sub-bass', from: 20, to: 60, says: 'Felt more than heard. Usually safe to remove, except on a kick or a bass.' },
  { name: 'Weight', term: 'Bass', from: 60, to: 250, says: 'What makes bass and kick feel big. Too much sounds boomy.' },
  { name: 'Body', term: 'Low mids', from: 250, to: 800, says: 'The warmth of most instruments. Too much sounds muddy or boxy.' },
  { name: 'Character', term: 'Mids', from: 800, to: 2500, says: 'What makes an instrument recognisable. Too much sounds nasal.' },
  { name: 'Presence', term: 'Upper mids', from: 2500, to: 6000, says: 'Makes a sound feel close and clear. Too much sounds harsh.' },
  { name: 'Air', term: 'Highs', from: 6000, to: 20000, says: 'Sparkle and openness. Too much sounds hissy.' },
];

export function regionAt(hz: number): Region {
  return REGIONS.find((r) => hz < r.to) ?? REGIONS[REGIONS.length - 1];
}

/** A band's handle on the picture. A low cut has no height of its own, so it only moves sideways. */
export interface Band {
  name: string;
  frequency: string;
  gain: string | null;
  says: string;
}

export const BANDS: Band[] = [
  { name: 'Remove lows', frequency: 'mix/eq.low_cut', gain: null, says: 'Drag sideways to remove everything lower than this.' },
  { name: 'Lows', frequency: 'mix/eq.low_shelf.freq', gain: 'mix/eq.low_shelf.gain', says: 'Drag up or down to change everything lower than this.' },
  { name: 'First band', frequency: 'mix/eq.peak1.freq', gain: 'mix/eq.peak1.gain', says: 'Drag to make one part of the sound louder or quieter.' },
  { name: 'Second band', frequency: 'mix/eq.peak2.freq', gain: 'mix/eq.peak2.gain', says: 'Drag to make another part of the sound louder or quieter.' },
  { name: 'Highs', frequency: 'mix/eq.high_shelf.freq', gain: 'mix/eq.high_shelf.gain', says: 'Drag up or down to change everything higher than this.' },
];
