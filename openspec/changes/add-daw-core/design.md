# Design: add-daw-core

## Approach

Greenfield. This repo has no code or graph, so `graph://` references below point at `tuned-record`'s graph (Graphify MCP was unavailable; see context.md for the limits of that snapshot). Later changes should reference this repo's own graph.

### Shape

A Rust workspace in which everything that makes sound is free of UI and audio-driver dependencies:

```
crates/
  daw-model/    song, tracks, notes, automation, parameter registry, undo, file format
  daw-dsp/      synth voice, drum voices, EQ, compressor, song renderer (no I/O, no driver)
  daw-engine/   JACK driver, per-period cycle, commands, meters and spectrum taps
  daw-app/      thin UI layer over one Rust API (Tauri or egui, decided by the test)
  sound-match/  offline CLI: depends on daw-model and daw-dsp, never on the app
spikes/
  ui-tech/      the time-boxed Tauri test, kept with its measurements
```

The UI holds no song state. It sends edits to a Rust `AppCore` and draws what it reads back, so undo, saving and rendering behave the same whichever UI technology wins.

### Threads and data flow

```
 UI ──edits──▶ AppCore (owns Song, undo, autosave)
                 │ compile changed track
                 │ Arc<CompiledSong> + param changes        ┌───────────────┐
                 ▼             rtrb command ring            │ export worker │
        ┌────────────────────┐                              │ same Renderer │
        │ audio callback     │◀─────────────────────────────│ from a song   │
        │ Renderer + voices  │  retired Arcs dropped off-RT │ snapshot      │
        └─────────┬──────────┘                              └───────────────┘
                  │ rtrb tap: per-track audio (lossy), atomics: meters, reduction
                  ▼
        analysis thread (FFT at ~30 Hz) ──▶ UI
```

This keeps `tuned-record`'s model of immutable snapshots swapped through a lock-free ring and dropped off the audio thread (`graph://node:audio_mixer_playback`, `graph://node:audio_engine_command`). What changes is what the snapshot holds: compiled events and curves, not preloaded audio.

### Musical time

Positions are integer ticks at 960 per quarter note. One song has one constant tempo and 4/4 time. `frame = tick × 60 × rate / (960 × bpm)` is computed with exact 128-bit integer arithmetic on a tempo stored in thousandths of a BPM, from the tick itself each time, so rounding cannot accumulate.

- *Decision:* 4/4 only in this change. No other meter was asked for, and the model stores bars as a function of ticks, so a meter can be added without moving notes.
- *Decision:* a note's pitch is a MIDI number, rendered through a `tuning_a4_hz` value fixed at 440 in this change. The field exists in the file format but has no UI. This lets the reference stage add tuning (this song sits at about 443.3 Hz) without migrating notes.

### Rendering that does not depend on buffer size

This is the central engine rule, because "same in playback and export" is an acceptance criterion and buffer size differs between them.

- **Split-invariant DSP:** every processor advances one sample at a time, with no state tied to block boundaries. The renderer may split a buffer anywhere and the output is unchanged. Vectorization happens across partials or voices within a sample, never across time.
- **Control ticks on absolute frames:** automation and smoothing update when `song_frame % 32 == 0`, about every 0.67 ms at 48 kHz, regardless of how buffers fall. Events split the loop at their exact frame.
- **Reset on play from stop:** starting playback resets DSP state and noise generators, so a run from the start matches an export. Previews go to a separate bus that is never captured or exported.
- **Reproducible noise:** noise is seeded from a hash of track id, tick and lane or note.
- **Denormals:** flush-to-zero is set the same way on the audio thread and the export worker. Otherwise the two could differ on quiet tails.
- **Verification:** a property test renders a song using every feature with buffers of 64 and 1024 frames and with random sizes, and compares against a tolerance.

*Decision:* no block-based processing (lookahead, FFT, oversampling with framing) in the audio path in this change. It would break the rule unless framed on absolute frames.

### Parameter registry

"Any setting can be automated" is implemented by construction, not by a list of supported settings. Each synth, drum and mixer setting is declared once, with a stable id, range, response curve, stepped or continuous kind, label, plain-language description and standard term. That one declaration serves automation, UI controls, undo, file format and the sound-match search.

```
track/3/synth/filter.cutoff  →  dense index in the track's parameter block on the audio thread
```

Moving a control sends a parameter change through the ring and does not recompile anything. If a setting has an automation lane, the lane wins during playback. Continuous settings are smoothed at control ticks to avoid clicks. Stepped settings change at their exact frame, with a short crossfade where a change would otherwise click.

### Synth

One voice is `partials + noise → filter → amp`, with envelopes for amp and filter, one LFO, and unison of up to 3 per note.

- **Partials:** 64 sine partials per voice, computed by a recurrence and cut off at Nyquist. The first 16 amplitudes are the harmonic bars the user sees, and a tilt setting shapes the rest. "Waveform" at the oscillator level is a preset of these values (saw, square, triangle), so all levels stay views of one setting set.
- **Limits:** 8 notes per track by default, with unison counted against that limit. The oldest released note is stolen first, with a short fade.
- **Performance budget:** 8 tracks of 8 voices must use under 50% of a 256-frame period on the reference machine. This is measured by a benchmark when the voice exists, before UI work builds on it. If it fails, the first thing to reduce is the partial count at higher pitches.
- **Macros:** each macro has a weight table over normalized settings. `effective = clamp(base + Σ macro × weight)`. Deep edits write back `base = desired − Σ macro × weight`, so macros stay relative and moving a macro back restores the settings. Bright mainly affects tilt and cutoff; Body the low harmonics; Punch the amp and filter attack and decay; Motion the LFO depth and unison detune. The tables get tuned by ear.
- *Decision:* each partial is a true rotation, with its radius corrected on control ticks. The cheaper "magic circle" recurrence first used here overflowed to infinity when a fast, deep vibrato kept changing the angle near Nyquist, which the render-equality test found with random settings. A rotation's radius doesn't depend on the angle. It costs twice the multiplications, and the result below is measured with it.
- *Result, budget:* within it. `cargo run --release -p daw-dsp --example voice_budget` runs 8 tracks of 8 voices on low notes, which keeps all 64 partials audible. Share of a 256-frame period, mean / p99 / max: held notes 6.8 / 7.3 / 10.1%, and with vibrato, moving filter, tremolo and noise 7.8 / 8.5 / 11.1%, against a budget of 50%. Measured on one core of the reference machine with the default x86-64 target, so SSE2 only. There's no need to reduce the partial count.
- *Decision:* a macro is an ordinary registered setting from −1 to 1, stored, smoothed and automated like any other. `ParamBlock` adds the macros' push when it works out each value, so nothing else in the engine knows macros exist. `daw_model::macros::effective` is the same sum for everything off the audio thread. What's stored in a project is the base: moving a macro never writes to it, which is why coming back restores the settings exactly. A deep edit made while a macro is away from zero is written back as a new base. A base can't leave its setting's range, so with a macro up, the far end of a pushed control can be out of reach until the macro comes back.

*Decision:* a sound is every synth setting, by id, macros included, in its own file. It holds no mix or drum settings. Loading one replaces all synth settings on the track, with anything the file leaves out at its default, so the same file always makes the same sound. A file with a setting this version doesn't know is refused and says which. A lane on a synth setting stays when a sound is loaded, and keeps deciding that setting.

*Decision:* the panel's levels are views of the registry, and `level` on each setting says where it first shows: 0 the macros; 1 harmonics and the two envelopes in plain words; 2 oscillator, filter, LFO and unison, with every setting now going by its standard term, its hint still saying what it does; 3 what remains. How far a track is open lasts for the session and isn't saved. `Waveform` writes the harmonic settings, so it holds nothing of its own. A new track stays on `Plain`, because the author's project was written on that sound.

*Decision:* additive partials instead of a wavetable, because harmonic amplitudes can then be automated sample-accurately without rebuilding tables on the audio thread. They also match how the author thinks about timbre and give sound matching directly meaningful parameters.

### Drums, EQ, compressor

- **Drums:** a kick from a sine with a pitch envelope and click, a snare from two tones plus filtered noise, and hats from six detuned square oscillators plus high-passed noise. The closed hat chokes the open hat with a roughly 5 ms fade. No sample files are involved.
- **EQ:** low cut, low shelf, two peaks and high shelf, as transposed direct form II biquads, with coefficients updated at control ticks. Band gains and frequencies are ordinary registry settings.
- **Compressor:** feed-forward with no lookahead, soft knee, threshold, ratio, attack, release and makeup gain. Gain reduction is published through an atomic.
- **Stereo:** there is no track pan. Mono voices sit in the centre, and unison spreads to stereo in the patch itself.

*Decision:* a drum hit is an ordinary note whose pitch names its sound (General MIDI 36, 38, 42, 46), so hits edit, undo and save as notes do. Its length is ignored, because a hit rings for its sound's length setting. Only those four pitches are accepted on a drum track, and keyboard entry doesn't apply to one.

*Decision:* mute and solo are registry settings (`mix/mute`, `mix/solo`) and not separate track fields. The spec allows no list of settings excluded from automation, and this way they save, undo and automate like any other. Solo is worked out from live values on each chunk, so a soloed track leaving the song frees the others at once. A level change, mute or solo fades over 5 ms rather than clicking.

*Decision:* every track's runtime holds both a synth voice pool and a drum kit, and its current kind decides which one new notes reach. Reopening another project can give a track id a different kind, and this handles that with no special case on the audio thread.

*Decision:* each track's peak goes through an `Arc<MeterCell>` that the compiler keeps by track id, so it survives edits without a fixed table of tracks. The song's peak is taken before previews and clicks are added, so the meter matches what an export would hold. The song's "over" indicator stays lit until playing starts again.

*Decision:* the track list follows the specs and the ui-ux table, which ask for a song meter. The ui-ux sketch also draws a fader next to it, which isn't built, because no setting or requirement describes one.

*Decision:* a track's sound goes voices → EQ → compressor → level. A new track's EQ is flat and its compressor is bypassed, so nothing changes a track until someone asks. A flat band and a low cut at the bottom of its range are exact pass-throughs with no tail, not filters that happen to change little.

*Decision:* bypassing fades over 5 ms, sample by sample, rather than jumping. Once fully bypassed a processor stops running and clears its state, so bringing it back starts clean. Filter state and coefficients are in 64-bit floats, because a 20 Hz filter at 48 kHz loses precision in 32.

*Decision:* the compressor's knee is a fixed 6 dB, not a setting: design lists a soft knee as how it behaves, and it's one less control to explain. Its level detector reads each sample's peak, with both sides linked so a sound doesn't shift between them.

*Decision:* the spectrum tap is an atomic ring in each track's `TrackTaps`, in place of the rtrb ring in the diagram above. A tap needs no ownership on the audio thread, keeps the same identity across edits, and may lose or mix samples, which a picture doesn't mind. The audio thread writes and never waits. A reader only looks at the most recent 4096 samples, and one analysis thread runs only for the track the Mix panel is watching. It reads after the EQ and before the compressor, so the picture shows what the EQ did and isn't moved by level.

*Decision:* the curve on screen is computed in Rust from the same filter coefficients that process the sound, and a test checks it against measured tones. It isn't redrawn from a separate formula in the interface. Previews stay outside the EQ and compressor: they are for finding a note quickly, on their own bus, and don't belong to the song's sound.

*Result, budget with mixing:* `voice_budget` has a third case, the modulated load with a five-band EQ and a compressor on all 8 tracks: mean 9.4%, p99 13.4%, max 19.7% of a 256-frame period, against 50%. Runs vary by a few points with what else the machine is doing.

*Decision:* the Mix panel's handles and sliders change the same settings. The picture is for the mouse, and the sliders reach everything from the keyboard, with a plain list of what each part of the sound does in place of pointing. An instrument track has Notes and Mix tabs for now. Its Sound tab arrives with the layered controls in stage 7.

*Decision:* chords are triads (major, minor, diminished) placed on beats, each lasting until the next. The picker offers the key's own seven chords first. They affect only the hints and the note description: they make no sound and write no notes. Older project files simply have none.

### Automation

*Decision:* a lane is saved in the track by the setting's id, with real values, as `automation` in `project.json`. Older projects have none, so the format version doesn't change. A lane for a setting this version doesn't know makes the project refuse to open with a message naming it, rather than dropping it silently, as unknown settings already do.

*Decision:* a smooth setting moves in a straight line between points in control positions, so a frequency sweeps evenly by ear. A stepped one holds each point until the next. Before the first point and after the last, either holds the nearest value. A new lane starts with one point at the start of the song holding the setting's fixed value, so nothing changes until a point says so, and writing one point at bar 5 is then a change at bar 5.

*Decision:* smooth lanes update targets on control ticks and go through the same 5 ms smoothing as a moved control, so two points close together can't click. That is the "sample-accurate timing" of a smooth lane: on absolute frames, a few milliseconds behind a jump. Stepped lanes split the render at their exact frame and take effect before any note on that frame, so a note written on the same spot starts with the new value. Where a change would click, the setting's own fade starts on that frame (mute, solo, bypass).

*Decision:* while a lane has points it decides the setting, and its fixed value stays underneath, untouched. The control shows the lane's value and takes no edits, and `set_param` refuses with a message saying so. Removing the lane returns the setting to that fixed value. A live edit elsewhere re-reads the lanes for the same position, so an automated setting can't drift towards its fixed value in the meantime.

*Decision:* what Play says, the EQ curve and every control read lanes at the current position, through `Track::value_at` and `values_at`, so there's one answer to "what is this setting now".

*Decision:* a drag on empty lane space draws a point on each grid step it crosses, as one undo step. A dragged point stops short of its neighbours rather than swallowing them. From the keyboard, Left and Right choose a point, Shift moves it along the song, Up and Down change it, Enter adds one after it without landing on the next, and Delete removes it.

*Decision:* lanes are on their own tab, `Automation`, key 4, as the wireframe draws it, and scroll and zoom like the piano roll. `Automate` is on each control including the bypass buttons, and mute and solo have theirs in the selected track's row. The tab also lists every setting a track can use, so nothing needs its control on screen to be automated. A setting that can't make a sound on a kind of track (a synth setting on drums) isn't offered there, because it could only do nothing. The file format and engine would accept it.

*Result, budget with automation:* `voice_budget` adds automation on five settings, moving all the time, to the mixed load on all 8 tracks: mean 11.7%, p99 16.3%, max 21.8% of a 256-frame period, against 50%.

### Live editing and playback edge cases

- A swapped `CompiledSong` keeps voice state, because voices belong to the engine by stable track id, not to the snapshot.
- Starting mid-song: automation takes the value at that position. Notes that began earlier are not re-triggered.
- Deleting a track during playback fades it out quickly.
- A metronome and previews use a separate bus, excluded from export.

### Sample rate

- *Decision:* a project stores a rate, 48 kHz by default, and export always uses it. If the server runs at another rate, the song still plays at the server's rate and the app notes the mismatch. Unlike `tuned-record` there's no preloaded audio, so this doesn't need to block playback. Exact match between playback and export only applies when the rates are equal.

### Project and undo

- One `project.json` with `format_version` in a self-contained folder. Sounds are embedded, not referenced, so moving the folder is safe. Sound files are separate JSON with the same setting ids.
- Saved atomically (write temp + rename), debounced by about 300 ms, as in `tuned-record` (`graph://node:project_mod_project`). JSON is used because note lists don't suit TOML.
- Undo keeps a stack of `Arc<Song>` roots, with tracks behind their own `Arc`s so a step costs little. A continuous drag becomes one step. History lasts for the session.

### Interface checks

`crates/daw-app/selftest.sh` runs the real interface against the real Rust and audio engine in WebKitGTK, silently, using a build that exits with a report. A mock in `ui/src/lib/mock.ts` exists only for looking at the interface in a plain browser and proves nothing about behaviour.

*Decision:* `DAW_PREVIEW_PROBE=<folder>` makes the app log key press and preview timing in the format `spikes/ui-tech` analyzes, so the 30 ms requirement can be measured on the real app and not only on the test.

*Result:* in the release app, during about 94 minutes of the author's real use, 401 key presses matched a preview with p50 9.98, p95 12.88, p99 15.03, and max 18.25 ms, against the 30 ms limit, with 0 dropouts at 256 frames and 48 kHz. Of the 412 presses, 11 had no matching note. The output part of that time (5.33 ms) is what the driver reports, not a measurement at the speaker. Logs are in `spikes/ui-tech/results/app-preview-20261031-140805`. Overlapping notes joined 3 pairs of rows in its `rendered.csv`, so they were split in a copy before analyzing, leaving the logs as written. The probe now writes each row at once.

*Finding from the author's checkpoint:* everything worked, but an export ran about 8.7 minutes without the author expecting it. The export was right: the project holds recorded notes in bars 78–81 and 237–260 as well as the melody in bars 1–8. Stop keeps the position, Record continues from it, and playback doesn't stop after the last note, so recording can begin far past the song without that being obvious. The specs don't define what happens at the end of the song, so this was left unchanged for the author to decide. Asked whether playback should stop by itself after the last note, the author answered "it's ok". That is read here as keeping it the way it is: playback runs until Stop.

### Export

The worker takes the `Arc<Song>` from when export starts and runs the same `Renderer` in a loop, with no driver involved. It stops once all voices are idle and the output stays below −90 dBFS for a short time, capped at 30 s of tail. Output is a stereo 32-bit float WAV via `hound`, and the peak is reported.

### Computer keyboard input

Keys are read by physical position (`event.code` or the equivalent), so `A S D F G H J` stay in place on any layout. Auto-repeat is ignored. Many keyboards limit simultaneous keys, which is acceptable for melodies. Note-entry mode is a separate state so letters don't clash with shortcuts (see ui-ux.md).

### UI technology test

Time-boxed to 2 days, in `spikes/ui-tech/`, first in the build order. A minimal Tauri app with a Rust synth voice and an 8-track canvas timeline at realistic note density.

| Measure | Method | Pass |
|---|---|---|
| Key press to sound | Kernel `evdev` timestamp of the real key press against the first rendered sample's time plus reported port latency, both on `CLOCK_MONOTONIC`. Needs read access to `/dev/input`. Excludes keyboard scan and DAC time. | ≤ 30 ms, p95 over 200 presses |
| Timeline drawing | Frame intervals from `requestAnimationFrame` during playback, with the transport running | ≥ 55 fps, p95, no audio dropouts |
| Reference for comparison | Same voice and key path with a bare native window, to separate webview cost from everything else | Recorded, not gated |

Results are recorded below and set the UI technology for `daw-app`. If Tauri passes: Tauri with Svelte and TypeScript, and canvas for the timeline. If it fails either measure: egui.

- *Result:* run on 2026-10-31 and passed every gate. The logs are in `spikes/ui-tech/results/`.

| Run | Press to sound, p50 / p95 / max | Of which press to Rust, p50 / p95 | Dropouts |
|---|---|---|---|
| Tauri, song stopped (200 presses) | 9.61 / **11.98** / 14.53 ms | 1.40 / 1.68 ms | 0 |
| Tauri, song playing, timeline scrolling (201 presses) | 9.59 / **12.01** / 12.70 ms | 1.18 / 2.26 ms | 0 |
| Bare window, song stopped (200 presses), not gated | 8.67 / 10.77 / 11.03 ms | 0.33 / 0.53 ms | 0 |

| Timeline, 8 tracks, 1920×1011, about 75 notes per bar, 60 s | Result |
|---|---|
| Frame interval, p50 / p95 / p99 / max | 17 / 17 / 18 / 51 ms (limit 18.18 ms at p95) |
| Frame rate at p95 | 58.8 fps, which is the 60 Hz display's cap after WebKit's 1 ms rounding (limit 55 fps) |
| Frames over the limit | 4 of 3597 |
| Dropouts | 0 |

Machine: i5-12450H, Intel UHD, GNOME 46 on Wayland, WebKitGTK 2.52.6, PipeWire at 256 frames and 48 kHz, built-in analog output.

The webview adds about 1 ms over a bare window (0.85–1.07 ms at p50). The song playing adds no measurable cost at p95 of the total, and the wait for the audio period is the larger part of what remains.

Limits of these numbers: the output figure is the driver's report, not a measurement at the speaker, and frame intervals show how often the page got to draw, not what reached the screen. There are 18 ms of margin on the first, and nothing here measures the second.

- *Decision:* **Tauri with Svelte and TypeScript, and canvas for the timeline**, as the thresholds set. The results aren't close and the method held up, so this did not need the author's call under task 1.5.
- *Finding:* WebKitGTK can report an auto-repeat as a fresh key press. During the playing run, 5 notes arrived with no press of their own, each 500–730 ms after a press of the same key (the desktop's repeat delay is 500 ms), although the handler ignored `event.repeat`. This was not seen in the two other runs, and key-up times weren't logged, so the cause is inferred. They were left out of the timings and don't change the verdict.
- *Decision:* `daw-app` tracks held keys itself and ignores a key-down for a key already held, rather than relying on `event.repeat`. This applies to task 3.3.

### Sound-matching prototype

A CLI: `sound-match --input <wav> --start <t> --end <t> [--midi <note>] --seed <n> --out <dir>`.

1. Read the passage. Detect its pitch with MPM, adapted from `graph://node:pitch_mpm_mpm`, or take `--midi` where the passage has several notes at once.
2. Measure the harmonic amplitudes to seed the first 16 bars.
3. Search about 25 core settings with seeded CMA-ES, rendering candidates in parallel with `daw-dsp`. The loss is multi-resolution log-spectrum distance.
4. Write `sound.json`, `result.wav`, `target.wav`, `spectrum.png` and `run.json` (seed and inputs).

It works on the stems in `~/Music/separated/htdemucs/`, at their 44.1 kHz rate. Time-boxed to 3 days after the synth's settings are stable. The first target is the bass (for example the E♭2 at 2:17), then a sound from the "other" stem in 2:24–3:04.

The spectrum picture is a visual aid. The verdict comes from listening.

- *Verdict, bass:* _not yet judged._
- *Verdict, "other":* _not yet judged._

## Archivos a modificar

No existing file in this repo changes. `tuned-record` is not modified.

| Archivo | Cambio |
|---|---|
| `Cargo.toml` | New workspace |
| `crates/daw-model/` | New: song model, parameter registry, undo, file format |
| `crates/daw-dsp/` | New: synth, drums, EQ, compressor, renderer |
| `crates/daw-engine/` | New: adapted from `tuned-record` `src/audio/engine/core.rs`, `jack.rs` and `mod.rs`, without the mic path for now |
| `crates/daw-app/` | New: UI layer |
| `crates/sound-match/` | New: offline CLI |
| `spikes/ui-tech/` | New: Tauri test and its measurements |
| `openspec/project.md` | Fill in purpose, stack and constraints |

Copied or adapted from `tuned-record`: `src/pitch/note.rs`, and `db_to_gain` from `src/audio/mixer.rs` (`graph://node:pitch_note_hz_to_midi`, `graph://node:audio_mixer_db_to_gain`). The MPM code is adapted for the prototype.

## Alternativas consideradas

- **Depending on `tuned-record` as a library:** its library exposes `pub mod ui` and pulls in `eframe` and `egui` unconditionally, and its engine types would need heavy changes for synthesis. Copying and adapting the code now is cheaper. Extracting a shared crate is better done in the voice stage, when both sides of it are known.
- **Audio in the webview (Web Audio):** no real-time guarantees, and it can't share rendering with an offline Rust export. Rejected for all UI options.
- **Wavetable oscillators:** cheaper per voice, but automating a harmonic would mean rebuilding tables on the audio thread.
- **Fixed internal blocks with an output FIFO:** would also give determinism, but adds up to one block of latency to everything.
- **A full tempo map:** not needed for this change, and the tick model doesn't prevent adding one.
- **DSP crates (`fundsp` and similar):** block-oriented processing would make the split-invariant rule hard to guarantee, and the set of processors here is small.
- **Project format in TOML:** fine for `tuned-record`'s small manifest, poor for long lists of notes and automation points.
- **Neural sound matching:** needs a training set and more machinery than a prototype merits. CMA-ES works with any setting set and fits the time-box.

## Riesgos

- **Scope:** the build order gives natural split points. If the UI test or engine work runs long, cut after step 3 (a melody can be written, kept and exported) and split the rest into a new change. Nothing later should be started until step 3 works end to end.
- **Reuse source (resolved):** `core.rs` and the driver split are committed in `tuned-record` as `9b444597e359c9381877ee0fbb7b5d2fca21d04b`. That commit is the source for code adapted from `src/audio/engine/`.
- **Partial budget:** 64 partials across many voices might exceed the budget. It's measured early for that reason.
- **Tauri test method:** evdev needs `/dev/input` access. The test measures the path from the kernel to rendered sample plus reported latency, and real output can differ from what the driver reports.
- **Macros are subjective:** weight tables need tuning by ear. This is why layered controls don't gate completion.
- **Sound-match scope:** the search depends on the synth, so changing settings later can invalidate its findings. Its verdict applies to the synth as it stood.
- **Accessibility depends on the UI result:** see ui-ux.md.
