// A setting's value as a control position and as words. Shared by everything that shows one.
import type { ParamDef } from './api';

export function positionOf(def: ParamDef, value: number): number {
  const clamped = Math.min(def.max, Math.max(def.min, value));
  return def.exponential
    ? Math.log(clamped / def.min) / Math.log(def.max / def.min)
    : (clamped - def.min) / (def.max - def.min);
}

export function valueAtPosition(def: ParamDef, position: number): number {
  const x = Math.min(1, Math.max(0, position));
  const value = def.exponential ? def.min * Math.pow(def.max / def.min, x) : def.min + x * (def.max - def.min);
  return def.options.length > 0 ? Math.round(value) : value;
}

/** In real units. `lowest` is what the value is called at the bottom of its range, if anything. */
export function showValue(def: ParamDef, value: number, lowest?: string): string {
  if (def.options.length > 0) return def.options[Math.round(value - def.min)] ?? String(value);
  if (lowest && value <= def.min) return lowest;
  const minus = value < 0 ? '−' : '';
  const size = Math.abs(value);
  switch (def.unit) {
    case 'dB':
      return `${minus}${size.toFixed(1)} dB`;
    case 'Hz':
      return size >= 1000 ? `${(size / 1000).toFixed(2)} kHz` : `${size.toFixed(0)} Hz`;
    case 's':
      if (size < 0.01) return `${(size * 1000).toFixed(1)} ms`;
      return size < 1 ? `${(size * 1000).toFixed(0)} ms` : `${size.toFixed(2)} s`;
    case ':1':
      return `${size.toFixed(1)}:1`;
    case 'Q':
      return size.toFixed(1);
    case '±': {
      const amount = Math.round(value * 100);
      return amount > 0 ? `+${amount}` : amount < 0 ? `−${-amount}` : '0';
    }
    case '':
      return `${Math.round(positionOf(def, value) * 100)}%`;
    default:
      return `${minus}${size.toFixed(1)} ${def.unit}`;
  }
}
