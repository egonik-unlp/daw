# Context: add-windows-audio

## Entrevista de intención

### Q&A

| Pregunta | Respuesta |
|---|---|
| How hard would it be to run the project on Windows? (answered by Claude from the code) | Moderate: `daw-model` and `daw-dsp` are portable; the Linux-only code is the JACK driver and PipeWire setup in `daw-engine`, `clock_gettime`, and the evdev probe in `daw-app`. Estimated 2–4 days plus testing on Windows. The user replied "Do it." |
| Is there a Windows machine to test on? | Yes, the author will test there. Acceptance includes running the app on real Windows hardware with sound. |
| Which of these are non-goals: ASIO / exclusive mode, installer / bundle, macOS, cross-platform CI? | ASIO / exclusive mode, macOS and cross-platform CI are out. Installer / bundle was not selected, so a Windows installer is in scope. |
| What key-press-to-sound target should Windows meet? | Record, don't gate. Measure it on Windows and write it down; it doesn't block completion. |

### Intent brief

**Intención:** The DAW runs only on Linux because its audio goes through JACK on PipeWire. The author wants it to run on Windows as well, so it can be used, and handed to other people, on that system too.

**Alcance:**
- A Windows audio driver through `cpal` in shared-mode WASAPI, behind one engine interface shared with the existing JACK driver.
- Linux-only code (PipeWire's `libjack` loading, `wpctl`, `clock_gettime`, the evdev probe) made conditional so the workspace builds for Windows.
- Real-time and no-allocation guarantees kept on the new driver, and covered by the existing test.
- Dropout reporting on Windows, approximated where WASAPI gives no direct report.
- Saving that stays atomic and reliable on Windows.
- A Windows installer from `cargo tauri build`.
- A key-press-to-sound measurement on Windows, recorded.

**Comportamiento observable:**
- On Windows the app opens, plays the song, previews notes, shows meters, exports and saves as it does on Linux.
- The audio status shows Windows audio states (no output device, device lost, rate mismatch) in the same plain language as on Linux.
- On Linux nothing visible changes.

**Non-goals:** ASIO, WASAPI exclusive mode, macOS, cross-platform CI.

**Criterios de aceptación:**
- The author runs the main flow on a real Windows machine with sound: write, play, save, reopen, export.
- Exports of the same project are identical on Windows and Linux, within the existing tolerance.
- Key-press-to-sound latency on Windows is measured and recorded in design.md (not gated).
- `cargo test --workspace` passes on Linux and on Windows, including the no-allocation test running against the Windows driver.
- Linux behaviour, its tests and its measured latency are unchanged.
- A Windows installer is produced and installs the app.

**Incertidumbres abiertas:**
- How well dropouts can be detected on WASAPI through `cpal`.
- Whether the key-press measurement method has a usable equivalent on Windows (no evdev).
- Whether this change waits until `add-daw-core` is archived; `openspec/project.md` currently says "Linux only for now".

## Nodos afectados

_Pendiente — correr /opsx:explore add-windows-audio para consolidar el snapshot técnico._

## Archivos relevantes

_Pendiente — correr /opsx:explore add-windows-audio para consolidar el snapshot técnico._

## Contexto knowledge

_Pendiente — correr /opsx:explore add-windows-audio para consolidar el snapshot técnico._

## Riesgos identificados

_Pendiente — correr /opsx:explore add-windows-audio para consolidar el snapshot técnico._
