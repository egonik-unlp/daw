# Context: add-daw-core

## Entrevista de intención

### Q&A

| Pregunta | Respuesta |
|---|---|
| What does the user want to build, and from what background? | A DAW for themselves that other people can also use. They have no production background and limited music theory (they know rhythm, phrases, melody, pitch and the role of harmonics), plus a PhD in photochemistry and photophysics, so they understand waves. `tuned-record` should be used for voices and can inform the way of working. Synthetic instruments should be intuitive and use progressive disclosure. Maybe Tauri. |
| Should humming be a way to enter notes? | No. "I want to create the melody." |
| What should the reference song give? | Definitely a view of its melody. |
| Is the tool for learning or for original music? | Both: it is not only for learning but also for their own songs. |
| How are notes entered? | Mouse or regular computer keyboard. |
| What is the melody written over, and what drives the note hints? | Accepted the default: anything or nothing; hints come from the key alone, and chords are an optional row that enables stable/tense hints. |
| Which sound should be matched first? | Named the song, Bizarre Love Triangle '94 (New Order), and pointed to its existing Demucs stems. The specific sound was not named. |
| Is an approximate match from the dense "other" stem a problem? | No. Approximate is fine; "I don't want to do the song all over again." |
| What should the first change cover? | Stage 1 (live synth + piano roll, with save/export) plus the Tauri test and an offline sound-matching prototype. Reference layer and voice are later changes. |
| What does "usable by others" require in the first change? | Linux only with no installer, but a UI that assumes no production knowledge. |
| What is explicitly out? | Plugins, MIDI hardware and generated melodies. |
| Are automation, detailed mixing, drums and multiple instruments in the first change? | Yes, all four. The recommendation to leave them out was declined. |
| How are drum sounds made? | Synthesized. |
| What does detailed mixing include? | EQ and compression. Reverb/delay and pan/buses were offered and not selected. |
| What can automation control? | Any setting. |
| What counts as done? | Write a melody and hear it; save, reopen, export; a sound-matching verdict; a multi-track song; mixing audible; automation working. |
| What happens with layered synth controls? | Build them, but do not gate completion on them. |
| Change name? | `add-daw-core`. |

### Intent brief

**Intención:** Someone with no production background and limited music theory wants to write their own songs, and sometimes learn from or borrow from existing ones. It's for the author first, and should also be usable by other people. The first change delivers a working DAW for writing and shaping music.

**Alcance:** Stage 1 plus two tests, on Linux:
- A piano roll with mouse and computer keyboard entry, including a key-locked keyboard mode, and hints based on the key plus an optional chord row.
- A live synth with layered controls.
- Synthesized drums and multiple instrument tracks.
- EQ and compression.
- Automation of any setting.
- Save, reopen and WAV export.
- A test of Tauri to decide the UI technology.
- An offline sound-matching prototype using stems of Bizarre Love Triangle '94.

**Comportamiento observable:**
- You write a melody by mouse or keyboard, and each note sounds immediately through the synth.
- You build a multi-track song with drums and more than one instrument, then shape it with EQ, compression and automation.
- You save it, reopen it unchanged and export a WAV.
- The interface assumes no production knowledge.
- The prototype runs apart from the app and produces a sound starting point from a stem.

**Non-goals:**
- Plugins and MIDI hardware.
- Generated or suggested melodies, and humming as note input.
- Sample-based drums, reverb and delay, pan and buses.
- The reference layer and voice recording, which are later changes.
- Sound matching inside the app.
- Rebuilding existing songs, since an approximate sound is enough.
- Windows builds and installers.

**Criterios de aceptación:**
- An 8-bar melody can be written by mouse and with the key-locked keyboard, with each note sounding immediately through the synth.
- A song with a melody, drums and a second instrument plays in sync and exports correctly.
- A project reopens exactly as it was saved and exports a WAV.
- EQ and compression sound the same in playback and in the export.
- Automated changes play back, survive save and reopen, and appear in the export.
- The sound-matching prototype gets a keep-or-rethink verdict, judged by ear, for the bass and for a sound from 2:24–3:04. An approximate match is acceptable.
- The Tauri test has a recorded result, and that result sets the UI technology.

**Incertidumbres abiertas:**
- Why now wasn't discussed.
- The Tauri test's pass thresholds aren't set, and the fallback to egui was my recommendation, not something you explicitly confirmed.
- I read pan and buses, and reverb and delay, as out because you didn't tick them. That leaves no stereo placement in the first version.
- Layered controls get built, but their quality doesn't block completion.
- The exact sound you most want to match hasn't been named.
- Chromatic keyboard mode, phrase tools and a project tuning setting were my proposals and weren't explicitly confirmed.
- Whether the app should eventually run Demucs itself is undecided, and so is public distribution.
- This scope is large, and the size hasn't been estimated.

## Nodos afectados

**Limitation:** the Graphify MCP server failed to connect, so this comes from `tuned-record/graphify-out/graph.json` and `GRAPH_REPORT.md`. This repo has no code and no graph, so there are no nodes to affect here; everything below is a candidate for reuse from the sibling repo. The graph was built from `tuned-record` commit `d7ac7eb3` and predates uncommitted work there (see Riesgos), so it still shows a single `src/audio/engine.rs`.

| Node | Community | Relevance |
|---|---|---|
| `graph://node:audio_engine_engine` | 1 | Audio driver entry. To extend. |
| `graph://node:audio_engine_command` | 1 | Lock-free command set: transport plus swapped snapshots. To extend. |
| `graph://node:audio_engine_shared` | 1 | State published by the audio thread. To extend. |
| `graph://node:audio_engine_request_low_latency` | 9 | Low-latency request to PipeWire. Reuse. |
| `graph://node:audio_mixer_playback` | 6 | Preloaded-audio mix, shared by the callback and export. Pattern to keep, implementation to replace. |
| `graph://node:audio_mixer_track` | 6 | One preloaded source on the song timeline. To replace. |
| `graph://node:audio_mixer_db_to_gain` | 6 | Utility. Reuse. |
| `graph://node:project_export_export` | 6 | Offline render. Pattern to keep, to rewrite for synthesis. |
| `graph://node:project_mod_manifest` | 7 | One backing, one stem, takes. To replace. |
| `graph://node:project_mod_project` | 7 | Self-contained project folder. Pattern to keep. |
| `graph://node:project_audio_io_decode`, `graph://node:project_audio_io_resample` | 3 | File decode and resampling. Reuse in later stages and the prototype. |
| `graph://node:pitch_note_hz_to_midi`, `graph://node:pitch_note_note_label` | 5 | Note conversions and naming. Reuse. |

For later stages, not this change: `graph://node:feedback_mod_notes` (community 4), `graph://node:pitch_contour_contour` (12), `graph://node:pitch_offline_analyse` (44), `graph://node:pitch_mpm_mpm` (27).

## Archivos relevantes

Paths are in `../tuned-record/`. All come from the graph except the ones marked as working tree.

| Archivo | Rol |
|---|---|
| `src/audio/engine/core.rs` | Platform-free per-period cycle. Working tree only, uncommitted. |
| `src/audio/engine/jack.rs` | Linux driver over PipeWire. Working tree; the graph has `src/audio/engine.rs`. |
| `src/audio/engine/mod.rs` | `Command`, `Shared` and the mic streams. Working tree only. |
| `src/audio/mixer.rs` | Preloaded-track mixing, shared with export. |
| `src/project/mod.rs` | Project folder and manifest. |
| `src/project/export.rs` | Offline render to WAV. |
| `src/project/audio_io.rs` | Decode and resample. |
| `src/pitch/note.rs` | Frequency, MIDI and note names. |
| `Cargo.toml` | `eframe` and `egui` are non-optional dependencies of the whole crate. |
| `openspec/changes/add-pitch-follow-recorder/ui-ux.md` | Navigation lessons from the first hands-on test. Applies whichever UI technology wins. |

Test material: `~/Music/separated/htdemucs/02. New Order - Bizarre Love Triangle-94 (2025 Remaster)/` holds the 4-stem separation at 44.1 kHz, and `~/Music/02. New Order - Bizarre Love Triangle-94 (2025 Remaster).flac` is the original.

## Contexto knowledge

`knowledge/` does not exist in this repo or in `tuned-record`, so there are no use-cases, module indexes or macro decisions to check. The closest human-intent sources are the `tuned-record` change artifacts and its `openspec/project.md`, whose constraints carry over:

- The audio callback stays real-time safe: no allocation, locks or I/O in the app's code. Commands and audio cross threads through lock-free rings, and retired buffers are dropped off-thread.
- Linux audio goes through the JACK API on PipeWire, with `pipewire-jack` at runtime and `libjack-jackd2-dev` to build.
- Rubber Band was avoided because it would make the binary GPL. The ASIO SDK licence applies only once Windows returns to scope.

Stem measurements for Bizarre Love Triangle '94, taken during exploration with throwaway scripts that were not kept. There is no ground-truth transcription and nobody listened to the stems as part of this:

| Measure | Result | Confidence |
|---|---|---|
| Tempo | About 118.97 BPM, no cumulative drift over 234.1 s | High for stability. A naive first pass said 178.45, a 1.5× multiple, and 59.48 also scored well. |
| Key | B♭ major 0.88, F major 0.84 | Medium. An earlier "D minor" was an artifact of coarse low-frequency bins. |
| Tuning | About +13 cents (A ≈ 443.3 Hz) | Medium, from the stems above 200 Hz. |
| Bass | Energy mostly at E♭2, F2 and D2; a real peak at 59.2 Hz (about B♭1) | High that real notes fall below 65 Hz. Readings near 29 Hz were tracker errors. |
| Bass timbre | Longest steady E♭2 at 2:17 (1.14 s): harmonics 1–5 at 0, −9, −22, −29, −41 dB | One note, and Demucs may have removed upper harmonics. |
| "Other" stem | Dense all the way through, no solo moment | Directional only. The counter read one too high on controls and stopped separating at about 3 notes. |
| Vocals in `~/Music/recordings/zwei` (appears to be this song; same length) | 479 notes, 25% under 100 ms, phantom notes near 4.4 s, D3–E5 jumps around 17–20 s | Relevant to the later melody view. |

## Riesgos identificados

No conflicts with `knowledge/decisions.md`, because the file does not exist.

- **Scope:** this change now holds a synth, drums, multi-track, a piano roll, EQ, compression, universal automation, persistence, export and two tests. It is likely to need ordered milestones, or a split, at proposal time.
- **Engine gap:** `tuned-record` only plays preloaded audio, and its design explicitly keeps DSP out of the callback. This change needs voices, drums, EQ, compression and sample-accurate automation inside the callback under real-time rules. It is new engine work, not an extension.
- **Reuse depends on uncommitted work:** the platform-free `core.rs` and the driver split exist only in `tuned-record`'s working tree (20 changed paths; HEAD is `d7ac7eb`). Copying or depending on it now takes an unstable base, and that repo's graph doesn't describe it.
- **Sharing mechanism undecided:** `pub mod ui` in the library and the non-optional `eframe`/`egui` dependencies mean depending on the crate as it stands brings in the GUI. It needs a split or feature gate, or a copy.
- **Tauri on Linux:** Tauri's docs warn that canvas and WebGL can silently fall onto a slow path under WebKitGTK; no measured comparison was found. The test must cover note-preview latency (key press through webview to sound) and timeline drawing. `tuned-record`'s 40 ms voice-to-screen target has about 2 ms of slack and matters for the later voice stage. On this machine the WebKitGTK runtime is present, but `libwebkit2gtk-4.1-dev` and the Tauri CLI are not.
- **Universal automation shapes the design early:** "any setting" requires every synth and mixer parameter to be addressable, smoothed and saved from the start. Retrofitting that later would be expensive.
- **Playback and export must match:** the acceptance criteria require identical EQ and compression in both. The shared mix path in `mixer.rs` is the pattern, but stateful DSP and synthesis make it harder: they need deterministic rendering whatever the buffer size.
- **Musical time is new:** `tuned-record` counts frames only, with no tempo, bars or notes. The time model chosen here must suit later reference alignment. A constant tempo plus offset held on the one song measured, but drifting recordings will slide off the grid.
- **Stereo without pan:** with pan and buses out, every track sits at the centre unless a synth patch is stereo itself. This is recorded as an open uncertainty.
- **Sound matching is ill-posed:** different settings can give the same sound, and the search depends on the synth's parameter set. The prototype should run against the real parameter set, which makes its timing relevant to synth design. Demucs artefacts and overlapping parts limit how close it can get, and the user has accepted approximate results.
- **Later-stage constraints:** the 65 Hz floor (`pitch/live.rs`) is too high for this song's bass, and the note segmentation needs a cleanup pass before it can be read as a melody. Neither blocks this change, but the note and tuning models should not make them harder.
- **Repo state:** this repo has no commits, `openspec/project.md` is still the template, and `openspec/specs/` doesn't exist.
