# Tasks: add-windows-audio

See design.md for the approach and ui-ux.md for the messages. Stages 1–4 can be done and checked on Linux; stage 5 needs the author's Windows machine.

## Implementation

### 1. Separate the engine from JACK (Linux unchanged)

- [x] 1.1 Move the driver-free parts of `Engine` into `daw-engine/src/engine.rs`, behind the driver surface in design.md → Shape. `jack_driver.rs` keeps only the client, ports, `wpctl` and the PipeWire setup
- [x] 1.2 The "audio is off" and "audio stopped" messages come from the driver. `AppCore` shows the engine's message instead of its fixed JACK wording
- [x] 1.3 Check that Linux hasn't moved: `cargo test --workspace` passes, the app plays, and the audio status and messages read as before

### 2. Platform-free pieces of the Windows callback

- [x] 2.1 `interleave.rs`: render the cycle in chunks into an interleaved buffer of any size and channel count, with silence on extra channels. Tests: matches a planar render of the same song; 1, 2 and 6 channels; callback sizes from 1 to 10 000 frames
- [x] 2.2 `gaps.rs`: dropout detection from playback instants (design.md → Dropouts on Windows). Tests: steady callbacks count nothing, a gap counts once, jitter under half a period counts nothing
- [x] 2.3 Extend `tests/no_alloc.rs` to run the interleaver and gap detector inside the watched callback
- [x] 2.4 `monotonic_ns()` per platform (design.md → Clock)

### 3. Windows driver and Linux-only gating

- [x] 3.1 Target-specific dependencies in `daw-engine`, `daw-model` and `daw-app` (design.md → Dependencies)
- [x] 3.2 `wasapi_driver.rs`: default device, format choice, stream, latency, error callback, messages (design.md → Windows driver)
- [x] 3.3 Wrap `prepare_process()`, `wpctl` and the evdev probe in `cfg(target_os = "linux")`; `prepare_process()` is a no-op elsewhere
- [x] 3.4 Cross-check from Linux: `cargo check` and `cargo clippy --target x86_64-pc-windows-gnu` for `daw-model`, `daw-dsp`, `daw-engine`, and `daw-app` if it builds that way (design.md → Checking from Linux)

### 4. Saving, probe and installer

- [x] 4.1 `daw_model::file::replace()` with the Linux and Windows behaviour and retries; used by the project save, `sound.rs` and `export.rs`. Test the retry logic with a faked rename
- [x] 4.2 Windows probe: a low-level keyboard hook writing the existing log format (design.md → Key-press measurement on Windows)
- [x] 4.3a `tauri.windows.conf.json` with the NSIS bundle (per-user install, WebView2 bootstrapper)
- [ ] 4.3b Generate `icons/icon.ico` and sizes with `cargo tauri icon` from a real source image, which needs a picture from the author (at least 512×512, square). Until then `icons/icon.ico` is a stopgap made from the 32×32 placeholder `icon.png`, so Windows builds work but show the placeholder
- [x] 4.4 Update `openspec/project.md`: platforms, Windows build needs (MSVC build tools, Node, Rust), constraint lines

### 5. On the author's Windows machine

- [ ] 5.1 Build: `cargo test --workspace`, then `cargo tauri dev` from the repo root
- [ ] 5.2 Main flow with sound: write a melody, play, save, close, reopen, export
- [ ] 5.3 Audio states: no output device (all disabled), device unplugged during playback, a project at 44.1 kHz on a 48 kHz device
- [ ] 5.4 Saving while a program holds the project file (for example, open `project.json` in a program that locks it), and after an unexpected exit
- [ ] 5.5 Export the same project on Windows and Linux and compare with the render-equality tolerance. If it fails, show the author before changing the math (design.md → Riesgos)
- [ ] 5.6 Key press to sound over at least 200 presses with `DAW_PREVIEW_PROBE`; record median, p95, max, buffer and latency in design.md with the method's limits
- [ ] 5.7 Overload: make the song too heavy on purpose and check the dropout count rises
- [ ] 5.8 Build the installer with `cargo tauri build`, install on a machine or user without dev tools, run from the Start menu, then uninstall and check projects are untouched
- [ ] 5.9 Accessibility on Windows: keyboard-only main flow, focus visible under WebView2 and high-contrast mode, live-region messages read by Narrator (ui-ux.md → Accesibilidad)

## Validation

- [ ] `cargo test --workspace` passes on Linux and on Windows
- [x] `cargo clippy --workspace --all-targets` with no new warnings on Linux, and the Windows cross-check clean
- [x] `npx tsc --noEmit` (in `crates/daw-app/ui`) with no errors
- [ ] Linux unchanged: the main flow on this machine with real audio, and the key-press measurement still within the recorded Linux results
- [ ] Hour-long playback with editing on Windows; the dropout count read as a lower bound
- [ ] Walk through each acceptance criterion in proposal.md with the author
- [ ] After `add-daw-core` is archived: `openspec validate add-windows-audio --type change --strict`

## Post-archive

- [ ] `/documenter distill <dated-change-id>` — **auto-ejecutado por `/opsx:archive`**.
      Solo correr a mano si el auto-trigger falló (re-run con el id completo con fecha,
      ej. `2026-05-26-add-foo`). Sincroniza el use-case (knowledge/modules/<m>/use-cases/) con los deltas del change
      (spec narrativa, decisiones, lore). Humano revisa y acepta edits propuestos.
