# Context: add-spanish

## Entrevista de intención

### Q&A

| Pregunta | Respuesta |
|---|---|
| Does the project have a Spanish option? (answered by Claude from the code) | No. All text is English and hard-coded in the Svelte components, in messages composed in Rust (`AppCore`, file and export errors, driver messages, note and key descriptions in `theory.rs`) and in the parameter registry's labels, descriptions and standard terms. The user asked for a change to add it. |
| In Spanish, how are notes named (piano roll, keys, chords)? | Do Re Mi: Do, Re, Mi, Fa, Sol, La, Si, with chords like "Do mayor" and "Lam". |
| How do standard production terms appear in Spanish? | The Spanish technical term beside the plain Spanish label, for example "(ataque)". |
| Which variety of Spanish? | Rioplatense, with vos: "podés seguir escribiendo", "elegí". |
| How does the app choose its language? | It follows the system language on first start, with a setting to change it that is remembered. |
| In Spanish, which octave number does middle C (MIDI 60) get? | Do4, the same numbers as the English names. |

### Intent brief

**Intención:** The author, a Spanish speaker, and the people they want to hand the app to should be able to use it in Spanish. The app is built for people with no production background, and an English-only interface puts a second barrier in front of them.

**Alcance:**
- Every text the app shows, in English and in Spanish: interface labels, buttons, hints, dialogs, messages composed in Rust, setting labels, descriptions and standard terms, macros, starting sounds and drum sounds.
- Musical names in Spanish: Do, Re, Mi, Fa, Sol, La, Si; keys like "La menor"; chords like "Lam"; octaves numbered as in English, so middle C is Do4.
- Standard production terms in Spanish beside the plain label.
- Rioplatense Spanish with vos.
- Language from the system language on first start, plus a setting that overrides it and is remembered.
- Screen-reader announcements and accessible names in the chosen language.

**Comportamiento observable:**
- On a system set to Spanish, the app opens in Spanish. On any other language, it opens in English.
- Changing the language setting switches the whole interface right away, without reopening the project or losing anything, and it stays that way the next time the app opens.
- In Spanish, the piano roll, key and chord names use Do Re Mi.
- Projects and sound files don't change with the language. A project saved in Spanish opens unchanged in English, and the other way round.

**Non-goals:**
- Languages other than English and Spanish, though the design should make a third language a matter of adding text.
- Translating what the user typed: track names, sound names, project folders.
- A separate choice of note names apart from the language.
- Translating the documentation, OpenSpec artifacts or code comments.

**Criterios de aceptación:**
- The author goes through the main flow in Spanish and finds no English text, apart from proper names.
- In Spanish, every note, key and chord shown or announced uses Do Re Mi.
- The language follows the system on first start; the setting overrides it and is remembered.
- Switching language keeps the song, the selection, the undo history and the playback state.
- A project saved under one language opens identically under the other.
- A test fails if any text has an English version without a Spanish one, or the other way round.
- The author reviews the Spanish text, including the setting descriptions, for plain style and vos.

**Incertidumbres abiertas:**
- Which setting labels have a settled Spanish technical term and which don't (for example "cutoff" → "frecuencia de corte", but "unison" or "LFO").

## Nodos afectados

_Pendiente — correr /opsx:explore add-spanish para consolidar el snapshot técnico._

## Archivos relevantes

_Pendiente — correr /opsx:explore add-spanish para consolidar el snapshot técnico._

## Contexto knowledge

_Pendiente — correr /opsx:explore add-spanish para consolidar el snapshot técnico._

## Riesgos identificados

_Pendiente — correr /opsx:explore add-spanish para consolidar el snapshot técnico._
