// The interface's text. Components read `t.someKey`, which always answers in the current language,
// so a change of language re-renders whatever read it, without reloading anything.
import { en, type Catalog } from './en';
import { es } from './es';
import { locale, type Language } from './locale.svelte';

export { num, locale, type Language } from './locale.svelte';
export type { Catalog } from './en';

const CATALOGS: Record<Language, Catalog> = { en, es };

/** Each language named in itself, so someone who can't read the current one still finds theirs. */
export const LANGUAGE_NAMES: Record<Language, string> = { en: 'English', es: 'Español' };

export const t: Catalog = new Proxy({} as Catalog, {
  get: (_, key) => CATALOGS[locale.current][key as keyof Catalog],
});

/** Switches every text, and tells screen readers which voice to use. */
export function setLocale(language: Language) {
  locale.current = language;
  document.documentElement.lang = language;
}
