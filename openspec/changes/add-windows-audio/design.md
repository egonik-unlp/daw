# Design: add-windows-audio

## Approach

The engine already splits cleanly: `Cycle::process(out_l, out_r)` is platform-free, takes buffers of any length, and is what the no-allocation test exercises. Everything Linux-specific sits around it, in `jack_driver.rs` and two helpers. This change keeps `Cycle` as it is and makes the code around it per-platform.

Graph references are missing: the Graphify MCP server failed to connect while this was written, and context.md's snapshot is pending. The structure below comes from reading the code.

### Shape

```
daw-engine/src/
  lib.rs           Shared, monotonic_ns(), re-exports Engine/AudioStatus/prepare_process
  engine.rs        NEW  Engine: compiler, Control, spectrum, current tracks, status. Holds a `driver::Output`
  jack_driver.rs   Linux: JACK client, ports, wpctl, PipeWire libjack loading      cfg(target_os = "linux")
  wasapi_driver.rs NEW  Windows: cpal stream on the default output                 cfg(windows)
  interleave.rs    NEW  platform-free: planar Cycle output into an interleaved buffer of any size and channel count
  gaps.rs          NEW  platform-free: dropout detection from playback timestamps
```

- *Decision:* **`Engine` moves into `engine.rs` and holds a driver chosen at compile time.** Its public methods (`start`, `rate`, `status`, `housekeeping`, `send`, `install_song`, meters, spectrum) stay the same, so `AppCore` doesn't change. Most of today's `Engine` (compiler, control rings, spectrum thread, current tracks) doesn't depend on JACK and is shared. Each driver module provides the same small surface:
  - `open() -> Result<Opened, String>`, which reports the rate before anything is built, because `Compiler::new(rate)` and `Cycle::new` need it.
  - `Opened::start(cycle, shared) -> Result<Output, String>`, which hands the cycle to the audio thread.
  - `Output::latency_frames()`, plus the plain-language messages for "audio is off" and "audio stopped".
- *Decision:* **compile-time selection (`cfg`), not a trait object.** Each OS has exactly one driver, so a runtime choice would only add dynamic dispatch and a second build path to test.
- *Decision:* **`interleave.rs` and `gaps.rs` are platform-free and built on Linux.** The code that runs inside the Windows callback is tested on this machine, including by the no-allocation test, and the `cpal` callback shrinks to a few lines that call them.

### Windows driver

- `cpal` with its WASAPI host, on the default output device, in shared mode.
- **Format:** pick the device's default config if it is `f32` (shared-mode WASAPI mixes in float, so this is the normal case). Otherwise use another supported `f32` config at the default rate, and if there is none, audio is off with a message. Any channel count works: left and right go to the first two channels, and the rest are written as silence.
- **Buffer:** `BufferSize::Default`. Shared mode runs at the engine's period, typically 10 ms. The frames of the last callback are shown as the buffer size, because WASAPI's callback size can vary.
- **Callback:** `interleave::Interleaver` holds two planar scratch buffers of 4096 frames, allocated when the stream is built. Each callback renders through `Cycle::process` in chunks of at most 4096 frames, then interleaves into cpal's buffer. Chunking is safe because rendering doesn't depend on buffer size (render-equality test).
- **Latency:** each callback's `OutputCallbackInfo` gives the callback and playback instants. Their difference, in frames, is stored in an atomic and shown as the output latency.
- **Errors:** the stream's error callback sets `server_gone` on `DeviceNotAvailable`, and counts other stream errors as dropouts. The error callback isn't on the audio path's hot loop, but it still only touches atomics.
- **Rate:** the device's rate is the engine rate, as with JACK. A project at a different rate is already shown by `project_rate_differs`.

### Dropouts on Windows

WASAPI doesn't report underruns to `cpal`. `gaps::GapDetector` infers them: each callback's playback instant should follow on from the previous callback's frames at the rate. If it is later by more than half of the previous callback, the device played audio the app didn't deliver, and that counts as one dropout. See "Decisions made while implementing" for how the expected time is kept. A stream error also counts. The count can be lower than the real number. For example, a glitch inside the audio engine that doesn't move the timestamps isn't seen.

- *Decision:* **show the inferred count with the same label as on Linux.** The spec says the count can be lower; a separate "approximate" marker on Windows would add a UI state for little benefit.

### Clock

`monotonic_ns()` keeps its meaning: nanoseconds on one monotonic clock shared by the audio thread and the probe. On Linux it stays `clock_gettime(CLOCK_MONOTONIC)`. On Windows it is `QueryPerformanceCounter` scaled by its frequency, which is read once at startup and cached. That is the clock WASAPI's timestamps and `cpal`'s instants use.

### Saving on Windows

`daw_model::file::save` flushes the folder with `File::open(folder)?.sync_all()`. Windows can't open a directory that way, so every save fails there.

- *Decision:* **one helper, `daw_model::file::replace(temporary, destination)`, used by the project save, `sound.rs` and `export.rs`.**
  - On Linux it does what `save` does today: rename, then sync the folder.
  - On Windows it renames with `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` and doesn't sync the folder (NTFS journals the rename). If the rename fails with access denied or a sharing violation, it retries 5 times, waiting 20, 40, 80, 160 and 320 ms. Only then does the error reach the user.
- The temporary file is still synced with `sync_all()` before the rename, on both systems.

### Key-press measurement on Windows

`probe.rs` reads evdev's kernel timestamps on Linux. Windows has no equivalent that user code can read.

- *Decision:* **on Windows the probe installs a low-level keyboard hook (`WH_KEYBOARD_LL`) on its own thread and timestamps each test key with `monotonic_ns()` inside the hook.** It writes the same log format, so `ui-tech-analyze` reads it unchanged.
  - This starts the clock when Windows delivers the key to user mode, not at the hardware interrupt, so it leaves out the kernel input path that the Linux number includes. The recorded result states that.
  - The hook's own `time` field has only millisecond resolution and the tick clock's granularity, so it isn't used.
- The probe stays opt-in through `DAW_PREVIEW_PROBE`, as on Linux.

### Dependencies

| Crate | Linux | Windows |
|---|---|---|
| `jack`, `libloading` | yes | no |
| `libc` | yes | no |
| `cpal` (Apache-2.0) | no | yes |
| `windows-sys` (MIT/Apache-2.0): `Win32_System_Performance`, `Win32_Storage_FileSystem`, `Win32_UI_WindowsAndMessaging` | no | yes |

All of them go in `[target.'cfg(...)'.dependencies]`, so Linux builds no Windows code and the reverse. No GPL dependency is added.

### Installer

`crates/daw-app/tauri.windows.conf.json` is merged by Tauri only on Windows. It turns bundling on with the NSIS target, a per-user install, and WebView2's bootstrapper for machines that lack it. Linux keeps `"bundle": { "active": false }` in `tauri.conf.json`, so nothing changes there. Windows needs `icons/icon.ico`, generated with `cargo tauri icon` from a real source image; today's `icon.png` is a 104-byte placeholder.

### Checking from Linux

The author's Windows machine is the real test. Before that, from this machine:

- `cargo check` and `cargo clippy --target x86_64-pc-windows-gnu` for `daw-model`, `daw-dsp` and `daw-engine`. The target is already installed.
- `daw-app` is checked the same way if `tauri-build`'s resource step allows it; if not, it is checked only on Windows.
- Unit tests for `interleave.rs`, `gaps.rs` and `replace()`'s retry logic (with the OS call faked) run on Linux.

### Specs

The approved proposal described the Linux audio requirement as modified to cover both systems. The specs instead add separate Windows requirements ("Windows audio output", "Note response on Windows is recorded", "Same sound on every platform") and leave "Linux audio output" and "Immediate note response" untouched. Only "Real-time safety" (dropout reporting) and "Continuous saving" are modified. The intent is the same, and Linux's requirements stay word for word.

### Decisions made while implementing

- *Decision:* **the gap detector follows a smoothed timeline instead of the previous callback alone.** Comparing each callback only with the one before counts timestamp jitter twice. Re-anchoring on every callback would also turn clock drift between the device and the performance counter into a false gap every minute or two, at 100 ppm with 10 ms callbacks. The expected time moves a sixteenth of the way toward each timestamp. A callback counts as late when it is more than half the previous callback late, and never for less than 1 ms (`gaps::MIN_GAP_NS`). Tests cover ±4.5 ms jitter, an hour at 100 ppm drift, and a gap after drift.
- *Finding:* `cpal` 0.18.2, the version resolved, opens the default output through Windows' virtual default-device interface. When the default changes, it reports `StreamInvalidated`, and `DeviceNotAvailable` when no output is left. Both are treated as "audio stopped". Any other stream error counts as a dropout. Its playback timestamp is the audio clock's time plus what is buffered plus the stream latency. An underrun empties the buffer and makes the callback late, so the timestamp moves later, which is what the gap detector needs.
- *Follow-up:* because `cpal` already reports a default-device change, reconnecting automatically would mean rebuilding the engine from `AppCore` on `server_gone`. That is out of this change's scope.
- *Decision:* **`replace()` syncs the temporary file itself.** The project save, sound files and exports all go through it, so on Linux sound files and exports now also reach the disk before the rename, and their folder is synced after it. The visible behaviour is unchanged; a save of either can take slightly longer.
- *Decision:* **a one-channel output gets the average of left and right.** Outputs with more than two channels get left and right on the first two and silence on the rest.
- *Decision:* **the Windows probe ignores auto-repeat and injected keys.** The hook sees a key-down for every auto-repeat, so it tracks which test keys are held and logs only the first press. Keys injected by software are ignored. It logs scan codes, which for A–J are the same numbers as evdev's codes (30–36), so `ui-tech-analyze` needs no change. The hook hands presses to a writer thread, because Windows drops a low-level hook that is slow to return.
- *Finding:* `tauri-build` for a Windows target needs `icons/icon.ico`. Until there is a real icon, the cross-check from Linux passes a throwaway one through `TAURI_CONFIG={"bundle":{"icon":["<path>.ico"]}}`. The repo's config still names `icons/icon.ico`.

## Archivos a modificar

| Archivo | Cambio |
|---|---|
| `crates/daw-engine/Cargo.toml` | Dependencies per target |
| `crates/daw-engine/src/lib.rs` | `monotonic_ns()` per platform; module selection; re-exports unchanged |
| `crates/daw-engine/src/engine.rs` | New: the shared `Engine`, moved out of `jack_driver.rs` |
| `crates/daw-engine/src/jack_driver.rs` | Keeps only the JACK client, ports and PipeWire setup; Linux only |
| `crates/daw-engine/src/wasapi_driver.rs` | New: Windows driver |
| `crates/daw-engine/src/interleave.rs` | New: planar to interleaved in fixed chunks |
| `crates/daw-engine/src/gaps.rs` | New: dropout detection from timestamps |
| `crates/daw-engine/tests/no_alloc.rs` | Also runs `Interleaver` and `GapDetector` in the watched callback |
| `crates/daw-model/src/file.rs` | `replace()`; `save` uses it |
| `crates/daw-model/src/sound.rs` | Uses `replace()` |
| `crates/daw-model/Cargo.toml` | `windows-sys` on Windows |
| `crates/daw-app/src/export.rs` | Uses `replace()` |
| `crates/daw-app/src/probe.rs` | Linux evdev reader and Windows keyboard hook behind `cfg` |
| `crates/daw-app/src/core.rs` | Takes the "audio stopped" message from the engine instead of a fixed JACK wording |
| `crates/daw-app/Cargo.toml` | `libc` Linux-only; `windows-sys` on Windows |
| `crates/daw-app/tauri.windows.conf.json` | New: NSIS bundle |
| `crates/daw-app/icons/` | `icon.ico` and sizes from `cargo tauri icon` |
| `openspec/project.md` | Platforms, Windows build needs, constraint lines |

## Alternativas consideradas

- **A trait `AudioDriver` with `Box<dyn>`:** no second driver on any one OS, so the indirection buys nothing. It can be added if a platform ever needs two.
- **JACK on Windows (JACK2 for Windows):** this would keep one driver, but it needs users to install and run a JACK server, which almost no Windows user has. Rejected.
- **`cpal` on Linux too, replacing JACK:** one driver everywhere, but it loses JACK's xrun reports and the PipeWire 256-frame path that the 12 ms result was measured on. Linux would change, which the proposal rules out.
- **Exclusive-mode WASAPI or ASIO for lower latency:** out of scope by the proposal. The driver shape leaves room for it.
- **Raw Input (`WM_INPUT`) for the probe:** its timestamp also comes from `GetMessageTime` in milliseconds, so it's no better than the hook, and it needs a window to receive messages.
- **`std::fs::rename` as it is on Windows:** it may already replace the file, depending on the Rust version and Windows build, but it doesn't retry on sharing violations or ask for write-through. An explicit `MoveFileExW` makes the behaviour the same on every Windows build.

## Riesgos

- **Device change:** WASAPI streams don't follow a change of default device. Unplugging headphones stops audio with a message, and the user reopens the app. Automatic reconnection is a likely follow-up, but it isn't in the approved scope.
- **Dropout count:** inferred from timestamps, so it undercounts. The hour-long playback check on Windows reads it as a lower bound.
- **Latency:** shared-mode WASAPI's period (typically 10 ms) plus the device's buffering could put key press to sound near or over 30 ms on some machines. It's recorded, not gated.
- **Cross-system render tolerance:** `sin`, `exp` and `tanh` from the MSVC runtime can differ in the last bits from glibc's. The render-equality tolerance is 1e-6. If Windows and Linux exports differ by more than that, the fix is to use the same pure-Rust math (`libm`) on both, which would change Linux's output slightly and needs the author's call.
- **Windows-only code isn't built here:** `wasapi_driver.rs` and the hook can only be type-checked by cross-checking from Linux, and they only run on the author's machine. Keeping the callback logic in platform-free modules limits how much of it is untested here.
- **Order against `add-daw-core`:** the MODIFIED requirements need `add-daw-core` archived before this change validates against main specs.
- **ARM Windows:** `daw-dsp`'s flush-to-zero covers x86_64 only. ARM64 Windows isn't a target of this change.
