# Tasks: add-daw-core

See design.md for the approach and ui-ux.md for the visible behaviour. Stages run in order; each ends with something that can be heard or measured. If the scope needs cutting, cut after stage 3 and move the rest to a new change (design.md → Riesgos).

## Implementation

### 0. Prerequisites

- [x] 0.1 Author commits the `tuned-record` working tree that holds `src/audio/engine/core.rs`, `jack.rs` and `mod.rs`; record the commit in design.md as the source for adapted code. If that hasn't happened, stop and ask: don't modify `tuned-record` from this change
- [x] 0.2 Fill in `openspec/project.md` (purpose, stack, constraints) and create the Cargo workspace with the crates in design.md → Shape
- [x] 0.3 Install what the test needs: `libwebkit2gtk-4.1-dev`, the Tauri CLI, and read access to `/dev/input` for the measurement

### 1. UI technology test (time-box: 2 days)

- [x] 1.1 Build `spikes/ui-tech/`: a minimal Tauri app, a Rust synth voice on JACK, and an 8-track canvas timeline at realistic note density
- [x] 1.2 Measure key press to sound over 200 presses, using the method in design.md
- [x] 1.3 Measure timeline frame rate and audio dropouts during playback
- [x] 1.4 Run the same key path in a bare native window, as the comparison
- [x] 1.5 Record the results in design.md and decide the UI technology by the thresholds there. If the measurements are close or the method proves unreliable, show the author before deciding

### 2. Engine and one voice

- [x] 2.1 `daw-model`: ticks, tempo, the frame conversion, notes and tracks, with tests for rounding over long songs
- [x] 2.2 `daw-model`: parameter registry with ids, ranges, curves, kinds, labels, descriptions and standard terms
- [x] 2.3 `daw-dsp`: split-invariant synth voice (partials, noise, filter, envelopes, LFO, unison) and voice allocation
- [x] 2.4 `daw-dsp`: benchmark 8 tracks of 8 voices against the budget in design.md, and resolve it before building on the voice
- [x] 2.5 `daw-dsp`: song renderer with control ticks on absolute frames, reset on play from stop, seeded noise, and matching flush-to-zero
- [x] 2.6 Property test: renders with 64-frame, 1024-frame and random buffers are identical within tolerance. It stays in the suite and grows with each processor added below
- [x] 2.7 `daw-engine`: adapt the JACK driver and cycle without the mic path; add commands, snapshot swap, off-thread drop, dropout count, audio-off and rate-mismatch states
- [x] 2.8 `daw-engine`: transport, preview bus and metronome. Check that a note preview meets the 30 ms requirement in the real app path

### 3. Write, keep and export a melody

- [x] 3.1 `daw-app`: `AppCore` API and shell: start screen, transport bar, song overview, track list, audio status
- [x] 3.2 Piano roll: mouse editing, grid, note preview, strength lane
- [x] 3.3 Keyboard entry: note-entry mode, key-locked and chromatic layouts, octave keys, step entry, played entry with snapping
- [x] 3.4 Key hints, and the note details line
- [x] 3.5 `song-project`: folder, atomic debounced saving, faithful reopen, format version, readable errors
- [x] 3.6 Undo and redo, with continuous drags as one step
- [x] 3.7 `audio-export`: worker, tails, peak report, export dialog; works with audio off and stays responsive during playback
- [x] 3.8 Checkpoint with the author: write an 8-bar melody by mouse and with the key-locked keyboard, save, reopen, export, and listen

### 4. Multiple tracks and drums

- [x] 4.1 Multiple tracks: add, name, reorder, delete with confirmation; level, mute, solo, meters
- [x] 4.2 Drum voices (kick, snare, closed and open hat with choke), with registry settings
- [x] 4.3 Drum grid and the drum sound panel
- [x] 4.4 Sync test: events at the same position across tracks start on the same sample through to the end of the song
- [x] 4.5 Optional chord row and stable/tense hints

### 5. EQ and compression

- [x] 5.1 EQ and compressor in `daw-dsp`, with registry settings, bypass, and coverage in the property test
- [x] 5.2 Per-track audio tap and analysis thread for the spectrum, and the reduction atomic
- [x] 5.3 Mix panel: EQ curve over spectrum, compressor display, plain-language descriptions
- [x] 5.4 Test: export equals a from-the-start render within tolerance, with EQ and compression active

### 6. Automation

- [x] 6.1 Automation data in the model and file format, compiled into curves
- [x] 6.2 Apply curves at control ticks with smoothing, stepped changes at exact frames, and correct values when starting mid-song
- [x] 6.3 Test by enumeration: every registered setting can be automated and takes effect, so the registry can't develop silent exceptions
- [x] 6.4 Automation lanes: "Automate" on every control, draw, move, delete, remove lane; controls move during playback
- [x] 6.5 Test: automation survives save and reopen, and appears in the export at the same positions

### 7. Layered sound controls (doesn't gate completion)

- [x] 7.1 Sound panel levels 0–3 and the shared control element with descriptions and standard terms
- [x] 7.2 Macro weight tables with the relative base rule; test that moving a macro and returning restores the settings, with deep edits kept
- [x] 7.3 A starting set of sounds, and saving and loading sound files
- [ ] 7.4 Tune macros and starting sounds by ear with the author

### 8. Sound-matching prototype (time-box: 3 days)

- [ ] 8.1 Headless rendering test: `sound-match`'s render of a note matches the app's within tolerance
- [ ] 8.2 CLI: read a passage, detect pitch or take `--midi`, seed from measured harmonics
- [ ] 8.3 Seeded CMA-ES over the core settings with parallel rendering and a multi-resolution spectral loss, with a repeatability test
- [ ] 8.4 Write the run's output folder, and check that `sound.json` loads onto a track in the app
- [ ] 8.5 Run on the bass (starting from the E♭2 at 2:17) and on a sound from the "other" stem in 2:24–3:04 of Bizarre Love Triangle '94
- [ ] 8.6 Author listens to both, and design.md records keep or rethink for each, with their reasons. Whatever the verdict, this is the author's call and not one to infer from the spectra

## Validation

- [ ] `cargo test --workspace` passes, including the render-equality, sync, enumeration and reopen tests
- [ ] `cargo clippy --workspace --all-targets` with no new warnings
- [ ] If the UI is Tauri: `npx tsc --noEmit` with no errors
- [ ] Automated check that the audio callback path doesn't allocate (for example an allocator that fails on the audio thread in a test build)
- [ ] Reopen test: export, close, reopen, export again; the WAV files are identical
- [ ] Hour-long playback with continuous editing, with no dropouts caused by editing
- [ ] Manual run of the main flow in ui-ux.md, on the real app with real audio
- [ ] Accessibility: every main flow works from the keyboard alone; focus is visible; AA contrast checked in both themes; hints are distinguishable without colour; live region announcements checked with Orca. Record anything the chosen UI technology can't deliver
- [ ] Walk through each acceptance criterion in proposal.md with the author
- [ ] `openspec validate add-daw-core --type change --strict`

## Post-archive

- [ ] `/documenter distill <dated-change-id>` — **auto-ejecutado por `/opsx:archive`**.
      Solo correr a mano si el auto-trigger falló (re-run con el id completo con fecha,
      ej. `2026-05-26-add-foo`). Sincroniza el use-case (knowledge/modules/<m>/use-cases/) con los deltas del change
      (spec narrativa, decisiones, lore). Humano revisa y acepta edits propuestos.
