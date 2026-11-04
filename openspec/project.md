# Project Context

## Purpose

A digital audio workstation for writing and shaping original songs, built for someone with no production background and limited music theory. It is for its author first and should be usable by other people, so the interface assumes no production knowledge. It runs on Linux and Windows. Linux has no installer; Windows has one.

## Tech Stack

Rust (edition 2024) in a Cargo workspace. Everything that makes sound is free of UI and audio-driver dependencies.

| Crate | Role |
|---|---|
| `crates/daw-model` | Song, tracks, notes, automation, parameter registry, undo, file format |
| `crates/daw-dsp` | Synth voice, drum voices, EQ, compressor, song renderer. No I/O, no driver |
| `crates/daw-engine` | Per-period cycle, commands, meters and spectrum taps; JACK driver on Linux, WASAPI driver (through `cpal`) on Windows |
| `crates/daw-app` | Thin UI layer over one Rust API. UI technology is set by `spikes/ui-tech/` (see `openspec/changes/add-daw-core/design.md`) |
| `crates/sound-match` | Offline CLI. Depends on `daw-model` and `daw-dsp`, never on the app |

Audio: the `jack` crate over PipeWire (`pipewire-jack`) on Linux, and `cpal` over shared-mode WASAPI on Windows, chosen at build time; lock-free rings with `rtrb`. Project files: `serde` JSON. WAV export: `hound`.

`spikes/` holds time-boxed tests. They are excluded from the workspace and nothing in `crates/` depends on them.

## Documentation & Spec Stack

Este repo usa el harness SDD de tres capas — **consultar en este orden antes de explorar código**:

1. **Graphify** (`<package>/graphify-out/`) — grafo vivo del código. Query vía MCP `graphify`
   (`query_graph`, `get_node`, `get_neighbors`, `shortest_path`; configurado en `.mcp.json`); fallback `GRAPH_REPORT.md`.
2. **OpenSpec** (`openspec/specs/<capability>/spec.md`) — contrato funcional actual. Los changes pasan por
   `openspec/changes/<id>/` con el schema `sdd-with-knowledge` (6 artefactos).
3. **`knowledge/`** — contexto humano (decisiones, lore, convenciones), organizado en 3 capas:
   `knowledge/INDEX.md` (índice de módulos, entry point) → `knowledge/modules/<m>/INDEX.md` (navegación por
   intención: tabla "¿Qué quiero hacer?" intent→flow) → `knowledge/modules/<m>/use-cases/<capability>/`
   (contenido: spec/flow/decisions/notes; 1:1 con `openspec/specs/<capability>/`, resuelto por glob).

Regla divisoria: lo que Graphify responde (estructura) **no** se escribe en `knowledge/`.
Flujo completo en `openspec/README.md`; reglas duras en `openspec/CONVENTIONS.md`.

## Project Conventions

- The UI holds no song state: it sends edits to the Rust `AppCore` and draws what it reads back.
- Every setting is declared once in the parameter registry, which serves automation, UI controls, undo, the file format and sound matching. There are no per-setting exceptions.
- Validation: `cargo test --workspace` and `cargo clippy --workspace --all-targets`.

## Domain Context

- Positions are integer ticks at 960 per quarter note, in 4/4, at one constant tempo per song. Frames are computed from the tick each time, so rounding cannot accumulate.
- A note's pitch is a MIDI number rendered through `tuning_a4_hz`, fixed at 440 for now. The field exists so tuning can be added without migrating notes.
- UI text leads with plain language and shows the standard term alongside it. It does not assume production vocabulary or use physics terms.

## Important Constraints

- The audio callback must stay real-time safe: no allocation, locks or I/O in the app's code. Commands and audio cross threads through lock-free rings, and retired snapshots are dropped off the audio thread.
- Rendering must not depend on buffer size or on whether it runs live or offline. All DSP advances one sample at a time, control ticks fall on absolute frames, and no block-based processing runs in the audio path.
- Linux needs `pipewire-jack` at runtime and `libjack-jackd2-dev` to build.
- Windows needs the MSVC build tools, Node and Rust to build, and nothing extra at runtime (WebView2 comes with Windows 10 and 11, and the installer fetches it where missing). `cargo tauri build` there makes an NSIS installer.
- No GPL dependencies in the shipped binary. Rubber Band was avoided in `tuned-record` for this reason.
- `tuned-record` is a read-only source of adapted code. Changes here do not modify it.
