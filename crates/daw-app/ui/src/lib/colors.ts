// Canvas drawing needs real colour values, so it reads the same tokens the page's CSS uses.
const TOKENS = [
  'panel',
  'panel-raised',
  'line',
  'text',
  'text-muted',
  'row-in-key',
  'row-out-of-key',
  'row-pattern',
  'row-stable',
  'grid-bar',
  'grid-beat',
  'grid-step',
  'note',
  'note-edge',
  'note-selected',
  'playhead',
  'cursor',
  'accent',
  'spectrum',
] as const;

export type Colors = Record<(typeof TOKENS)[number], string>;

export function readColors(): Colors {
  const style = getComputedStyle(document.documentElement);
  const colors = {} as Colors;
  for (const token of TOKENS) colors[token] = style.getPropertyValue(`--${token}`).trim();
  return colors;
}

/** Calls back whenever the system's light or dark theme changes. */
export function onThemeChange(callback: () => void): () => void {
  const query = window.matchMedia('(prefers-color-scheme: dark)');
  query.addEventListener('change', callback);
  return () => query.removeEventListener('change', callback);
}

/** Fits a canvas to its element at device resolution. Returns its size in CSS pixels. */
export function fitCanvas(canvas: HTMLCanvasElement): { width: number; height: number } {
  const scale = window.devicePixelRatio || 1;
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  const w = Math.round(width * scale);
  const h = Math.round(height * scale);
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  canvas.getContext('2d')!.setTransform(scale, 0, 0, scale, 0, 0);
  return { width, height };
}
