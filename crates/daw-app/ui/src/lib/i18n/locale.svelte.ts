// The language the interface speaks, and numbers written its way: "5.3 ms" in English, "5,3 ms" in
// Spanish. Kept apart from the catalogs so they can use it without importing each other.

export type Language = 'en' | 'es';

class Locale {
  current = $state<Language>('en');
}

export const locale = new Locale();

const formats = new Map<string, Intl.NumberFormat>();

/** `value` with exactly `digits` decimals, in the current language, without thousands separators. */
export function num(value: number, digits = 0): string {
  const id = `${locale.current}/${digits}`;
  let format = formats.get(id);
  if (!format) {
    format = new Intl.NumberFormat(locale.current, {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
      useGrouping: false,
    });
    formats.set(id, format);
  }
  return format.format(value);
}
