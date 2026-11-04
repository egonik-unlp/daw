# Proposal: Run the DAW on Windows

**Change ID:** add-windows-audio
**Date:** 2026-11-03
**Author:** Eduardo Gonik
**Estado:** Aprobado — 2026-11-03
<!-- Marca del gate de aprobación. La escribe SOLO /opsx:propose, y solo tras un Approve explícito
     del usuario en el gate: "Aprobado — <fecha>". Toda (re)generación de este archivo la resetea a
     "Pendiente de aprobación" — se aprueba un texto, no un archivo. -->

## Why

The DAW only runs on Linux. Its audio goes through the JACK API on PipeWire, and a few helpers call Linux directly. The author wants to use it on Windows, and to be able to hand it to people who use Windows. The sound-producing crates (`daw-model`, `daw-dsp`) are already free of OS code, so most of the work is a second audio driver and making the Linux-only pieces conditional.

Reading the code also turned up a bug that would surface on Windows: `daw_model::file::save` ends by opening the project folder as a file to flush it (`File::open(folder)?.sync_all()`). That call fails on Windows, so every save would report an error there.

## Scope

**Comunidades afectadas:** not derived from the graph. The Graphify MCP server failed to connect in this session, and context.md's technical snapshot is still pending (see context.md → Nodos afectados). The files below come from reading the code directly.

**Archivos principales:**

| File | Change |
|---|---|
| `crates/daw-engine/src/jack_driver.rs` | Stays the Linux driver; its public surface becomes the shared engine interface |
| `crates/daw-engine/src/` (new driver module) | Windows driver through `cpal` over shared-mode WASAPI |
| `crates/daw-engine/src/lib.rs` | `monotonic_ns()` without `libc::clock_gettime` on Windows; picks the driver per platform |
| `crates/daw-engine/Cargo.toml` | `jack`, `libloading` and `libc` for Linux only; `cpal` for Windows |
| `crates/daw-engine/tests/no_alloc.rs` | Also covers the Windows driver's callback path |
| `crates/daw-app/src/probe.rs`, `crates/daw-app/src/main.rs` | The evdev key-press probe is Linux-only; a Windows equivalent for the latency measurement |
| `crates/daw-model/src/file.rs`, `crates/daw-model/src/sound.rs`, `crates/daw-app/src/export.rs` | Saving that works and stays atomic on Windows |
| `crates/daw-app/tauri.conf.json` | Windows installer bundle |
| `openspec/project.md` | Platforms: Linux and Windows |

Capabilities (flat slugs):

| Capability | Delta |
|---|---|
| `audio-engine` | MODIFIED: "Linux audio output" becomes audio output on Linux and Windows; "Real-time safety" covers the Windows driver and approximate dropout reporting; "Immediate note response" stays gated on the Linux reference machine, and on Windows it is measured and recorded |
| `song-project` | MODIFIED: "Continuous saving" holds on Windows too |
| `app-install` | ADDED: a Windows installer |

## Impact

- **Linux:** no visible change. The JACK driver, PipeWire setup, the 256-frame buffer request and the evdev probe stay as they are, behind `cfg(target_os = "linux")`. Linux tests and the measured latency must not move.
- **Consumers of the engine:** `daw-app`'s `AppCore` uses `daw_engine::Engine`, `AudioStatus` and the `Shared` atomics. These keep their shape so `AppCore` doesn't need to know which driver it has. Not checked against the graph (see Scope).
- **Dependencies:** adds `cpal` (Apache-2.0), with no GPL dependency. `jack` and `libloading` are no longer built on Windows.
- **Dropouts:** JACK reports every dropout. WASAPI through `cpal` usually doesn't, so on Windows the count comes from what the driver can detect, such as a callback that ran late or a stream error. It can be lower than the real number, and the UI says so.
- **Latency:** shared-mode WASAPI typically has about a 10 ms period, against 5.3 ms on PipeWire at 256 frames. Key press to sound will be measured on Windows and recorded, but not gated.
- **Rendering:** the DSP is the same code on both systems. Math library functions (`sin`, `exp`, `tanh`) can differ slightly between glibc and the MSVC runtime, so exports are compared across systems with the existing tolerance, not byte for byte.
- **Build on Windows:** needs the MSVC build tools, Node and Rust. WebView2 comes with Windows 10 and 11. `selftest.sh` stays bash-only.

## Non-goals

- ASIO and WASAPI exclusive mode
- macOS, even though `cpal` would make CoreAudio close at hand
- Cross-platform CI
- Changes to how the app behaves or looks, beyond the audio states Windows needs
- Microphone input or any recording path

## Criterios de aceptación

- On a real Windows machine, the author writes a melody, plays it, saves, closes, reopens and exports, with sound.
- On Windows, the audio status shows the device, rate, buffer size and latency in use, and says plainly when no output device exists or the device was lost. Editing keeps working while audio is off.
- On Windows, saving succeeds, and an interrupted save leaves the last good version whole.
- Exporting the same project on Windows and on Linux gives WAV files that match within the existing render tolerance.
- Key press to sound on Windows is measured and recorded in design.md. It doesn't block completion.
- The no-allocation test runs against the Windows driver's callback path and passes.
- `cargo test --workspace` passes on Linux and on Windows.
- On Linux, behaviour, tests and measured latency are unchanged.
- `cargo tauri build` on Windows produces an installer, and the installed app runs.

## Conflictos con decisiones existentes

- **`add-daw-core` non-goal:** its proposal lists "Windows builds and installers" as out of scope, and `openspec/project.md` says "Linux only for now". This change reverses that on purpose and updates `project.md`.
- **Order against `add-daw-core`:** the `audio-engine` and `song-project` requirements this change modifies exist only as ADDED deltas in `add-daw-core`, which isn't archived yet (there is no `openspec/specs/`). Code can be written now, but this change can only be validated against main specs and archived after `add-daw-core` is archived.
- **Project constraint:** "Linux needs `pipewire-jack` at runtime and `libjack-jackd2-dev` to build" stays true for Linux. Windows has no equivalent runtime dependency.
- `knowledge/` doesn't exist yet, so there are no `knowledge/decisions.md` entries to check.
