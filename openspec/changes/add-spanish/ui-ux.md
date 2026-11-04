# UI/UX: add-spanish

**Estado:** Aplica

**Justificación si "No aplica":** —

Every text the interface shows changes with the language. The layout doesn't, except for a new place to choose the language. Today the app has no settings screen, so the choice goes in two places: the start screen, where people first meet the app, and a small settings dialog reachable from the transport bar.

## Componentes y flujos

| Componente | Cambio | Estados |
|---|---|---|
| Start screen (`StartScreen.svelte`) | A language selector under the project buttons | following the system, English chosen, Spanish chosen |
| Transport bar (`TransportBar.svelte`) | A "Settings…" / "Ajustes…" button after Export, opening the settings dialog | — |
| Settings dialog (new, `SettingsDialog.svelte`) | One setting for now: language. Same pattern as the export dialog: a modal that closes with Escape and returns focus to its button | open, closed |
| Language selector (new, `LanguageSelect.svelte`, used in both places) | A `<select>` with three options, each named in its own language | — |
| Every other component | Strings from the catalog, numbers through the shared formatter | unchanged |
| Piano roll, chord row, key display, note details line | Note, key and chord names in the current language (Do Re Mi in Spanish) | unchanged |

The selector's options. Each language is named in its own language, so someone who can't read the current one can still find theirs:

| Option | Shown as |
|---|---|
| Follow the system | "Like the system (English)" in English, "Como el sistema (Español)" in Spanish, naming what the system currently gives |
| English | "English" |
| Spanish | "Español" |

Switching flow: the user picks an option, every text switches at once, and focus stays on the selector. A polite announcement says the new language in that language ("Interface in Spanish" / "Interfaz en español"). Nothing else on screen moves: the playhead keeps going, selections stay, and dialogs stay open.

Examples of Spanish wording, to set the style. Final text is reviewed with the author.

| English | Spanish |
|---|---|
| Write a song | Escribí una canción |
| New project… | Proyecto nuevo… |
| You can keep writing. | Podés seguir escribiendo. |
| Audio is off: no speakers or headphones were found. | El sonido está apagado: no se encontraron parlantes ni auriculares. |
| 3 dropouts | 3 cortes |
| How long the sound takes to start (attack) | Cuánto tarda en arrancar el sonido (ataque) |
| G4: the 5th of C major, stable over C | Sol4: la 5.ª de Do mayor, estable sobre Do |

## Wireframes / mockups

Sin mockup. Layout in prose and ASCII:

```
Start screen
  Escribí una canción
  [Proyecto nuevo…]  [Abrir proyecto…]
  Recientes: …
  Idioma: [Como el sistema (Español) ▾]

Transport bar, right end
  … [Exportar…] [Ajustes…]            256 · 48 kHz · 5,3 ms

Settings dialog
  ┌ Ajustes ───────────────────────┐
  │ Idioma  [Español ▾]            │
  │                     [Cerrar]   │
  └────────────────────────────────┘
```

Spanish text is about 20–30 % longer. Each screen is checked in Spanish at the minimum window size of 900×600. Where a label would clip, it wraps; text is never cut short with an ellipsis, because then the plain explanation is lost.

## Accesibilidad

| Aspecto | Decisión |
|---|---|
| Roles ARIA | The selector is a native `<select>` with a visible label ("Language" / "Idioma"). The settings dialog uses `role="dialog"`, `aria-modal` and `aria-labelledby`, like the export dialog. Accessible names and descriptions come from the catalog, so they switch with the language |
| Navegación por teclado | The settings button is in the transport bar's tab order, the dialog traps focus and closes on Escape, and the selector works with the arrow keys. Note-entry keys use physical codes, so they work on Spanish layouts. Hints keep showing US-layout characters, a known limit (design.md → Riesgos) |
| Foco visible | Unchanged; the new controls use the existing focus ring |
| Contraste | Unchanged, AA in both themes |
| Lectores de pantalla | `<html lang>` follows the language, so Orca and Narrator switch voice. Live-region announcements (notes written, messages, the language change itself) are in the chosen language, with notes named in Do Re Mi. Checked with Orca on Linux and Narrator on Windows |
