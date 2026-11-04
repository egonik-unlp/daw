# Proposal: DAW core: write, shape and export a song

**Change ID:** add-daw-core
**Date:** 2026-10-31
**Author:** Eduardo Gonik
**Estado:** Aprobado — 2026-10-31

## Why

The author has no production background and limited music theory, and wants to write their own songs, and sometimes learn from or borrow from existing ones. Conventional DAWs assume the production vocabulary they don't have. `tuned-record` covers singing against a reference, but it can't create instruments or write notes. The app is for the author first and should also be usable by other people. The interview did not establish a reason for the timing, and no deadline was stated.

This first change delivers a working DAW for writing and shaping music, without a reference song. It also answers two questions that later stages depend on: which UI technology to use, and whether sound matching is worth building into the app. Later changes add the reference layer (including the melody view) and voice recording.

## Scope

**Comunidades afectadas:** none in this repo, which has no code yet (see context.md → Nodos afectados). `tuned-record` is a read-only source of reuse: communities `graph://community:1`, `graph://community:3`, `graph://community:5`, `graph://community:6` and `graph://community:7`.

**Archivos principales:** none existing here. Reuse candidates are in context.md → Archivos relevantes. Everything in this change is new: an application and `openspec/specs/` for the capabilities below.

New capabilities (flat slugs, all ADDED):

| Capability | What it covers |
|---|---|
| `audio-engine` | Real-time audio on Linux (JACK API over PipeWire), transport, musical time (one constant tempo, bars and beats), live rendering of notes, and rendering that is identical in playback and export |
| `note-editor` | Piano roll with mouse entry, key-locked and chromatic computer keyboard entry, immediate note preview, and hints from the key plus an optional chord row |
| `instrument-synth` | The melodic synth with layered controls: macros first, deeper levels on demand, all views of the same settings |
| `drum-synth` | Synthesized drum sounds and a way to write a drum part |
| `track-mixing` | Multiple instrument tracks, per-track level, EQ and compression |
| `parameter-automation` | Every synth and mixing setting can change over time, and those changes are saved and exported |
| `song-project` | Save and reopen a project exactly as it was |
| `audio-export` | Render a song to a WAV |
| `sound-match-prototype` | An offline tool, outside the app, that searches the synth's settings to approximate a sound from a stem |

Two time-boxed tests shape the rest:

- **UI technology test:** Tauri is measured on this machine at the start. The result is recorded and sets the UI technology.
- **Sound-matching prototype:** it runs on the Bizarre Love Triangle '94 stems against the real synth settings, and ends in a keep-or-rethink verdict by ear.

Suggested build order, so that each step can be heard before the next:

1. UI technology test.
2. Engine and one synth voice, with note preview.
3. Piano roll, project saving and export (a melody can be written, kept and exported).
4. Multiple tracks and drums.
5. EQ and compression.
6. Automation.
7. Layered synth controls and hints, refined by hands-on use.
8. Sound-matching prototype, once the synth's settings are stable enough to search.

## Impact

- **Consumers:** none. There is no existing code in this repo.
- **Dependency on `tuned-record`:** the platform-free engine cycle exists only as uncommitted work in that repo (HEAD `d7ac7eb`). It should be committed there before being reused. This change doesn't modify `tuned-record`. Its library also pulls in `eframe` and `egui` unconditionally, so the sharing method (copy, or a split into a shared crate) is decided in design.
- **Files reused or adapted:** `src/audio/engine/core.rs`, `src/audio/engine/jack.rs`, `src/audio/engine/mod.rs` (working tree only), `src/audio/mixer.rs`, `src/project/mod.rs`, `src/project/export.rs`, `src/project/audio_io.rs`, `src/pitch/note.rs`. See context.md for their roles and the limits of the graph snapshot.
- **New engine work:** the `tuned-record` engine only plays preloaded audio. Synthesis, EQ, compression and sample-accurate automation run inside the audio callback under the same real-time rules (context.md → Riesgos identificados).
- **System setup on this machine:** `pipewire-jack` and `libjack-jackd2-dev` as in `tuned-record`. The Tauri test also needs `libwebkit2gtk-4.1-dev` and the Tauri CLI, which aren't installed.
- **Size:** large, and not estimated. It may need to be split after design, in which case the build order above gives the split points.
- **Related use-cases:** none, because `knowledge/` does not exist yet.

### Assumptions to confirm at approval

These were proposed during exploration but never explicitly confirmed. Approving this text accepts them.

- **Chromatic keyboard mode is in**, alongside the key-locked mode, so out-of-key notes can be played from the keyboard.
- **Phrase tools are out** of this change (repeat a phrase, move it within the key, vary its ending).
- **A project tuning setting is out** of this change, but the note model must not prevent adding it. The reference stage needs it: Bizarre Love Triangle '94 sits about 13 cents sharp of A440.
- **If Tauri fails its test, the UI uses egui.**
- **Tauri's pass thresholds** are: note preview from key press to sound within 30 ms, and an 8-track timeline scrolling at 55 fps or better without audio dropouts. Both are measured on this machine. The numbers are proposals, not established limits.
- **Every track sits at the centre of the stereo image**, as a consequence of pan being out. A synth patch may still be stereo in itself.

## Non-goals

- Plugins (VST3, CLAP) and MIDI hardware.
- Generated or suggested melodies, and humming as note input.
- Sample-based drums.
- Reverb and delay, pan and buses.
- The reference layer, including the melody view and key and tempo detection.
- Voice recording and pitch feedback.
- Sound matching inside the app.
- Rebuilding existing songs. An approximate sound is enough.
- Windows builds and installers. The engine stays portable, but only Linux is built and tested.
- Tempo changes within a song.

## Criterios de aceptación

- An 8-bar melody can be written by mouse and with the key-locked keyboard, with each note sounding immediately through the synth.
- A song with a melody, drums and a second instrument plays in sync and exports correctly.
- A project reopens exactly as it was saved and exports a WAV.
- EQ and compression sound the same in playback and in the export.
- Automated changes play back, survive save and reopen, and appear in the export.
- The sound-matching prototype gets a keep-or-rethink verdict, judged by ear, for the bass and for a sound from 2:24–3:04. An approximate match is acceptable.
- The Tauri test has a recorded result, and that result sets the UI technology.

Layered synth controls are built, and the interface assumes no production knowledge, but rough edges in the layered controls don't block completion.

## Conflictos con decisiones existentes

Ninguno. `knowledge/decisions.md` and use-case decisions don't exist yet. Open risks that don't contradict prior decisions are in context.md → Riesgos identificados.

One departure from `tuned-record` is deliberate: its design keeps DSP out of the audio callback, and this change puts synthesis and mixing there, because notes have to respond live. Its real-time safety rules (no allocation, locks or I/O in the app's callback code) still apply.
