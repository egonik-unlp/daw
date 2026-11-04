# Tasks: add-spanish

See design.md for the approach and ui-ux.md for the visible parts. Claude drafts the Spanish; the author reviews it in stage 5.

## Implementation

### 1. Language in Rust

- [x] 1.1 `daw_model::text`: `Language` (serialised `en`/`es`) and `Message` with `render(language)` and `examples()` (design.md → One language value, Rust-owned text)
- [x] 1.2 Solfège names in `theory.rs`; `pitch_name`, key names, chord names, `describe` and `describe_over` take a `Language`. Tests: Do4 = 60, Fa♯4 in G major, Si♭ in F major, "La menor", "Lam", "Sidim", and the existing English sentences unchanged
- [x] 1.3 Registry: `ParamText` for Spanish in every declaration; `text(language)`. Draft every Spanish label, term and description
- [x] 1.4 Spanish names for macros, drum sounds, and starting sounds with their descriptions. A stored English starting sound name is shown in the current language (design.md → Language-free files)
- [x] 1.5 Messages: `file.rs`, `sound.rs`, export, both drivers' messages and `AppCore`'s errors return or store `Message`; `AppCore` renders in its language
- [x] 1.6 Completeness tests: every registry entry, name and `Message` variant in both languages, with the allow-list for identical text (design.md → Completeness checks)

### 2. Choosing and remembering

- [x] 2.1 `settings.rs`: `settings.json` next to `recent.json`, read on start and written through `file::replace`; a missing or broken file means following the system
- [x] 2.2 System language through `sys-locale`; any `es*` tag means Spanish. Test the tag rule
- [x] 2.3 Tauri command `set_language(choice)` returning every view that carries text; `param_defs` and `starting_sounds` in the current language. Test: switching keeps the song, the history and the selection

### 3. Interface text

- [x] 3.1 `i18n/en.ts`, `es.ts` typed `Catalog`, the language in the store, `<html lang>`, and the shared number formatter replacing `toFixed`
- [x] 3.2 Move every component's strings into the catalog, including titles, `aria-*` text and live-region announcements; draft the Spanish
- [x] 3.3 `LanguageSelect`, the settings dialog and the transport-bar button; the selector on the start screen (ui-ux.md → Componentes y flujos)
- [x] 3.4 `mock.ts` and `selftest.ts` follow the catalog; the self-test switches language and checks a Spanish note name, a Spanish setting label and that the song survived

### 4. Checks from here

- [x] 4.1 `cargo test --workspace`, `cargo clippy --workspace --all-targets`, and `npx tsc --noEmit` in `crates/daw-app/ui`
- [ ] 4.2 Run the app in Spanish at 900×600 and fix clipped or overflowing text (ui-ux.md → Wireframes)
- [x] 4.3 Grep the `.svelte` files for capitalised literals left outside the catalog
- [x] 4.4 An English project opened in Spanish and back is unchanged on disk, including a starting sound saved before this change

### 5. With the author

- [ ] 5.1 Review all Spanish text: plain style, vos, Spanish technical terms; settle the drafts in design.md → Spanish wording, and the drum sound names
- [ ] 5.2 Main flow in Spanish with no English left (start, melody, drums, mix, automation, save, export)
- [ ] 5.3 First start on a Spanish system and on an English one; override, close, reopen
- [ ] 5.4 Accessibility in Spanish: announcements and names with Orca on Linux, and with Narrator on Windows once `add-windows-audio` runs there; the settings dialog from the keyboard alone

## Validation

- [x] `cargo test --workspace` passes, including the completeness tests
- [x] `cargo clippy --workspace --all-targets` with no new warnings
- [x] `npx tsc --noEmit` (in `crates/daw-app/ui`) with no errors; it also enforces the Spanish catalog's completeness
- [ ] Test manual del flujo principal in both languages, on the real app
- [ ] Walk through each acceptance criterion in proposal.md with the author
- [ ] After `add-daw-core` is archived: `openspec validate add-spanish --type change --strict`

## Post-archive

- [ ] `/documenter distill <dated-change-id>` — **auto-ejecutado por `/opsx:archive`**.
      Solo correr a mano si el auto-trigger falló (re-run con el id completo con fecha,
      ej. `2026-05-26-add-foo`). Sincroniza el use-case (knowledge/modules/<m>/use-cases/) con los deltas del change
      (spec narrativa, decisiones, lore). Humano revisa y acepta edits propuestos.
