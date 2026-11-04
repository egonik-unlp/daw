# Proposal: Spanish interface

**Change ID:** add-spanish
**Date:** 2026-11-04
**Author:** Eduardo Gonik
**Estado:** Aprobado — 2026-11-04
<!-- Marca del gate de aprobación. La escribe SOLO /opsx:propose, y solo tras un Approve explícito
     del usuario en el gate: "Aprobado — <fecha>". Toda (re)generación de este archivo la resetea a
     "Pendiente de aprobación" — se aprueba un texto, no un archivo. -->

## Why

The app is for people with no production background, and its interface teaches as it goes: plain labels, a standard term beside each one, descriptions of what every setting does. All of that is English only. For the author and the people around them, who speak Spanish, that is a second barrier in front of the first. This change offers the whole interface in Spanish as well, chosen from the system language and changeable in a setting.

## Scope

**Comunidades afectadas:** not derived from the graph. The Graphify MCP server was unavailable, and context.md's technical snapshot is pending. The places below come from reading the code.

**Where the text lives today:**

| Place | What | Size, roughly |
|---|---|---|
| `crates/daw-model/src/registry.rs` | Each setting's label, standard term and description | ~190 strings |
| `crates/daw-model/src/theory.rs` | Note, key and chord names; "stable over…" and "tense over…" descriptions | sentence builders |
| `crates/daw-model/src/sound.rs`, `macros.rs`, `drums.rs` | Starting sound names, macro names, drum sound names, sound-file errors | ~15 |
| `crates/daw-model/src/file.rs`, `crates/daw-app/src/export.rs`, `crates/daw-app/src/core.rs`, `crates/daw-engine/src/*_driver.rs` | Error and status messages composed in Rust | ~25 |
| `crates/daw-app/ui/src/**` | Labels, buttons, titles, hints, dialogs, live-region announcements | ~250 |

Capabilities (flat slugs):

| Capability | Delta |
|---|---|
| `interface-language` | ADDED: language choice (system on first start, setting that overrides it), complete English and Spanish text, Spanish musical names, Spanish standard terms, switching without losing work |

The existing requirements about plain language (in `note-editor`, `instrument-synth` and the others from `add-daw-core`) aren't reworded. They apply to both languages as they stand.

## Impact

- **Every visible text gets a home per language.** Interface text goes into catalogs, one per language. The setting texts stay in the registry, which gains a Spanish label, term and description beside each English one, so that "every setting is declared once" still holds. Where Rust composes sentences today, design.md decides whether it keeps doing so in the chosen language or sends codes for the interface to word.
- **Musical names depend on the language.** `Key::pitch_name`, key names and chord names take the language; Spanish uses Do Re Mi. Notes are still stored as MIDI numbers, so nothing in the file format changes.
- **Files stay language-free.** Projects and sound files keep ids, never displayed text. Starting sounds are stored by an id and shown by their translated name. Today a track's sound is stored by its English display name ("Warm pluck"), so this needs a compatible reading of existing projects.
- **A remembered setting.** The language choice is saved with the app's settings, next to the recent-projects list, not in projects.
- **Tests:** a test fails when a text exists in one language and not the other. The existing tests that compare English sentences keep passing in English.
- **Windows and Linux both:** system language from `LANG`/`LC_*` on Linux and from the user's UI language on Windows.

## Non-goals

- Languages beyond English and Spanish, although adding one should only mean adding text
- Translating what the user typed: track names, sound names, project folders
- A note-name setting separate from the language
- Translating documentation, OpenSpec artifacts or code comments

## Criterios de aceptación

- The author goes through the main flow in Spanish and finds no English, apart from proper names.
- In Spanish, every note, key and chord shown or announced uses Do Re Mi, with middle C as Do4, in Rioplatense Spanish with vos throughout.
- Each setting shows a plain Spanish label with its Spanish technical term beside it.
- On first start the language follows the system; the setting overrides it and is remembered.
- Switching language keeps the song, the selection, the undo history and the playback state.
- A project saved under one language opens identically under the other, including its starting sounds.
- A test fails if any text has one language and not the other.
- The author reviews and accepts the Spanish text.

## Conflictos con decisiones existentes

- **Plain-language rule:** `openspec/project.md` says UI text leads with plain language and shows the standard term alongside it. In Spanish the standard term shown is the Spanish technical one, as the author chose. Someone who later reads English production material won't see the English term in the Spanish interface.
- **Order against `add-daw-core` and `add-windows-audio`:** this change touches text those two changes added. Code can be written now; archiving comes after them.
- **Sound names in projects:** projects from before this change store the English display name of a starting sound. Opening them must still find the right sound.
- `knowledge/` doesn't exist yet, so there are no `knowledge/decisions.md` entries to check.
