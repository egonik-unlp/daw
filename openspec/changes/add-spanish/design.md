# Design: add-spanish

## Approach

Text is written in two places today: the Svelte interface, and Rust (the setting registry, musical names in `theory.rs`, and messages composed in `AppCore`, `file.rs`, `sound.rs`, `export.rs` and the audio drivers). Each place keeps the text it already owns and gains a Spanish version beside the English one. The interface asks Rust for its text in the current language. Nothing in projects, sound files or the engine depends on the language.

Graph references are missing: the Graphify MCP server was unavailable, and context.md's snapshot is pending. The structure below comes from reading the code.

### One language value

`daw_model::Language { English, Spanish }`, serialised as `"en"` and `"es"`. `AppCore` holds the current one. Everything in Rust that produces visible text takes it as a parameter; nothing reads a global.

- *Decision:* **an explicit parameter, not a global or thread-local.** Tests can render both languages side by side, and the export worker and save thread, which compose messages off the main thread, can't pick up a language that changed while they ran.

### Rust-owned text

- **Registry:** each `ParamDef` keeps its English `label`, `term` and `description`, and gains `es: ParamText { label, term, description }`, declared in the same macro line. `def.text(language)` returns the right one. This keeps "every setting is declared once", because the Spanish sits in the same declaration.
- **Musical names:** `theory.rs` gets solfège tables beside `SHARP_NAMES` and `FLAT_NAMES` (`Do, Do♯, Re, …` and `Do, Re♭, Re, …`), chosen by language and spelled by the key as today. `pitch_name`, `Key::name`, chord names and `describe`/`describe_over` take a `Language`. Octaves are numbered as in English (Do4 = MIDI 60). Chord suffixes stay `m` and `dim`, so A minor is `Lam` and B diminished is `Sidim`.
- **Names:** macro names, drum sound names (`bombo`, `redoblante`, `hi-hat cerrado`, `hi-hat abierto`; final wording is reviewed with the author), starting sound names and descriptions, all with a Spanish version beside the English one.
- **Messages:** text composed in Rust becomes `daw_model::text::Message`, an enum with one variant per message and its details (paths, reasons, numbers). `Message::render(language)` words it. `file::open`, the sound loader, export, the drivers' "audio is off" and "audio stopped", and `AppCore`'s errors return or store a `Message`. `AppCore` renders it in the current language when it builds a view. So a message stored before a language switch reads in the new language on the next view.
  - *Decision:* **codes rendered in Rust, not in the interface.** The details are Rust values (paths, I/O errors, rates), and the sentences already live in Rust, so one Rust catalog keeps each message in one place. The interface just shows the string it gets.
  - I/O error details (`{e}`) come from the OS in its own language. They are shown as they are, after a sentence in the chosen language.
- **The CLI (`sound-match`)** stays English. It is a developer tool, and nothing in its output is part of the app's interface.

### Interface-owned text

- `ui/src/lib/i18n/en.ts` and `es.ts` hold every string the components show, as one flat object per language. Strings with values are functions, for example `dropouts: (n: number) => …`.
- `es.ts` is typed `Catalog = typeof en`, so `tsc --noEmit` fails if Spanish lacks a key or has an extra one. This is the interface half of the completeness check.
- A `$state` language in `store.svelte.ts` selects the catalog. Components read `t.someKey`, so switching re-renders them without reloading.
- Numbers go through `Intl.NumberFormat(language)`, so Spanish shows decimal commas ("5,3 ms"). The 18 `toFixed` calls become a shared formatter.
- `<html lang>` follows the language, so screen readers use the right voice.

### Choosing and remembering the language

- **System language:** the `sys-locale` crate (MIT/Apache-2.0) reads it on Linux (`LC_ALL`, `LC_MESSAGES`, `LANG`) and on Windows (the user's UI languages). Any tag starting with `es` means Spanish; anything else means English.
- **Remembered choice:** `settings.json` in the app's config folder, next to `recent.json`, holds `{"language": "es" | "en" | null}`. `null` or a missing file means "follow the system". The file goes through `daw_model::file::replace`. If it can't be read, the app follows the system and logs it. That's not worth a message.
- **Switching:** a Tauri command `set_language(choice)` stores the choice, writes the settings, and returns the views that carry text: setting definitions, starting sounds, key and entry views, transport. The interface swaps its catalog and replaces those views. The song, the selection, the history and the engine are untouched.

### Language-free files

Projects store `track.sound` as a string. Today a starting sound is stored by its English display name, for example `"Warm pluck"`.

- *Decision:* **the English name stays the stored key.** Every existing project already has it, so there is no migration and no format version change. At display time, a stored name equal to a starting sound's English name is shown in the current language. Any other name, from a sound file the user saved, is shown as typed.
  - The cost: a user sound file named exactly like a starting sound in English is shown with that starting sound's translated name. That's acceptable, and it is noted in the code.
- Sound files keep the user's chosen name and setting ids, so nothing in them changes.

### Completeness checks

- **Rust:** a test walks every `ParamDef`, macro, drum sound and starting sound, and checks that both languages are non-empty. Where Spanish equals English, the text must be on a short allow-list (for example `LFO`), so a forgotten copy is caught. Another test renders every `Message` variant, through `Message::examples()`, in both languages and checks they differ or are allow-listed.
- **Interface:** the `Catalog` type above, enforced by `tsc --noEmit`.
- **Musical names:** tests for Do4 = 60, key spelling in Spanish (F♯ in G major is `Fa♯4`, B♭ in F major is `Si♭`), `La menor`, `Lam` and `Sidim`.
- Existing English tests keep their sentences and pass `Language::English`.

### Spanish wording

Rioplatense with vos ("podés", "elegí", "seguí escribiendo"), with the same plain-language rule as English: a plain label first, then the Spanish technical term. Drafts to review: `ataque`, `caída` (decay), `sostenimiento`, `relajación` (release), `frecuencia de corte`, `resonancia`, `umbral`, `relación` (ratio). Where Spanish has no settled term, the common borrowing is used, for example `LFO`. The author reviews every Spanish text before the change is done; Claude drafts it.

## Archivos a modificar

| Archivo | Cambio |
|---|---|
| `crates/daw-model/src/text.rs` | New: `Language`, `Message` and its rendering |
| `crates/daw-model/src/registry.rs` | `ParamText` for Spanish beside each English text; `text(language)` |
| `crates/daw-model/src/theory.rs` | Solfège names; names and descriptions take a `Language` |
| `crates/daw-model/src/sound.rs`, `macros.rs`, `drums.rs` | Spanish names and descriptions; errors as `Message` |
| `crates/daw-model/src/file.rs` | Errors as `Message` |
| `crates/daw-engine/src/*_driver.rs`, `engine.rs` | "Audio is off" and "audio stopped" as `Message` |
| `crates/daw-app/src/core.rs`, `view.rs`, `export.rs` | Holds the language; renders messages and names into views |
| `crates/daw-app/src/settings.rs` | New: the remembered language, read and written like `recent.rs` |
| `crates/daw-app/src/main.rs` | `set_language` command; language-aware `param_defs` and `starting_sounds` |
| `crates/daw-app/Cargo.toml` | `sys-locale` |
| `crates/daw-app/ui/src/lib/i18n/en.ts`, `es.ts`, `index.ts` | New: catalogs, the `Catalog` type, number formatting |
| `crates/daw-app/ui/src/**/*.svelte`, `api.ts`, `store.svelte.ts`, `mock.ts`, `selftest.ts` | Strings from the catalog; language in the store; `<html lang>` |

## Alternativas consideradas

- **All text in the interface, with Rust sending only codes:** this would move the registry's descriptions out of the registry, breaking "every setting is declared once", and duplicate details Rust already has (paths, I/O errors).
- **A translation framework (Fluent, `i18next`, `svelte-i18n`):** pluralisation and fallback rules for two languages don't justify the dependency and the indirection. Typed catalogs give compile-time completeness, which those frameworks mostly check at run time. If a third language with harder plurals arrives, Fluent is the likely step.
- **Storing starting sounds by a new id:** cleaner, but it needs a format version bump and a migration for every existing project. Keeping the English name as the key does the same job without either.
- **A separate note-name setting:** a non-goal by the proposal.

## Riesgos

- **Text length:** Spanish runs about 20–30 % longer than English. Narrow places (the transport bar, setting labels in the sound panel, buttons) may wrap or clip. They are checked in Spanish at the minimum window size of 900×600.
- **Missed strings:** text built with template literals in components can slip past the catalog. The main-flow walk in Spanish is the backstop; grep for capitalised literals in `.svelte` files helps.
- **Keyboard hints:** note entry uses physical key codes, so a Spanish keyboard layout plays the same notes. But a hint that shows a key's English-layout character (for example `;`) is wrong on a layout where that key is `ñ`. WebKitGTK doesn't offer `navigator.keyboard.getLayoutMap()`, so hints keep showing the US characters, and this is noted in ui-ux.md.
- **OS-language error details** can mix languages within one message. Accepted.
- **Order against `add-daw-core` and `add-windows-audio`:** this change edits their text, so it should go in after them.

## Decisiones de implementación

Taken while applying the change, 2026-11-04.

- **Diminished chords:** this design said the suffixes "stay `m` and `dim`", but English already wrote `°` ("B°"). English keeps `°`, so its sentences and tests don't change. Spanish writes `dim` ("Sidim"), as the spec asks.
- **Stepped option names** ("Smooth", "Off"/"On") are visible text too. They get their Spanish beside the English in the same declaration: `ParamKind::Stepped { options, es }`, read through `def.options(language)`.
- **Problems inside messages:** `Song::problem()` and `Lane::problem()` return a `SongProblem`, and the sound reader returns a `SoundProblem`. Both nest inside `Message`, so a damaged project or sound file reads entirely in the chosen language, except the JSON reader's own detail.
- **Where messages are worded:** `AppCore` returns its errors already rendered, because the interface shows them at once. It keeps a `Message` only where the text outlives the moment: the save error, the audio-off message and an export's failure. Those reread in the new language after a switch. "What Play does" is a `Message` too (`Message::Plays`).
- **Names the app gives:** the first track ("Melodía"), new tracks ("Batería 2"), a sound saved without a name, and the file dialogs' filters and default file names are named in the language of the moment (`text::Name`). Once given, a track name is song data like any typed name, so it doesn't change with a later switch.
- **Starting sounds in views:** `StartingSoundView` carries `id` (the stored English name) beside the translated `name`. `choose_sound` takes the `id`. `TrackView` carries `sound` (as stored) and `soundName` (as shown). After a switch, the next song view carries every track again, for their sound names.
- **Units** stay codes in the registry (`cents`, `oct`, `dB/oct`). The interface's catalog words them.
- **Interface language state** lives in `i18n/locale.svelte.ts`, not in `store.svelte.ts`: runes need a `.svelte.ts` file, and the catalogs use the number formatter without importing the store. `t` is a proxy that reads the current catalog on every access, so templates re-render on a switch. Canvas drawings list `locale.current` among their redraw dependencies, since they redraw through `requestAnimationFrame`. The store keeps the language view (`store.language`) and `applyTexts()`.
- **Language commands:** `language()` returns what is spoken, the user's choice and the system's language, for the "Como el sistema (Español)" option. `set_language(choice)` returns `TextViews`: the language, setting definitions, starting sounds, drum sounds and the whole app state.
- **Self-test:** it always starts by choosing English, so its English checks hold on a Spanish machine. The self-test build never reads or writes `settings.json`.
- **Mock:** it speaks both languages wherever it words things itself. Its setting labels stay English, since the real ones come from Rust.
- **Narrow screens:** in Spanish, the "Add a lane" list grows to its longest setting name and squeezed the Automation heading at 900 px. The header now wraps, and the list moves under the heading when they don't fit side by side.
