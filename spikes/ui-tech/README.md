# UI technology test

Measures Tauri on this machine against the thresholds in `openspec/changes/add-daw-core/design.md`. This code is throwaway: nothing in `crates/` depends on it. Results are kept in `results/`.

| Part | What it is |
|---|---|
| `core/` | JACK engine, test voice, 8-track test song, evdev reader, log analysis. Shared by both apps |
| `src-tauri/`, `ui/` | Tauri app: key presses go through the webview and IPC, and the timeline is a canvas |
| `native/` | Bare window with the same voice and key path, as the comparison |

## Build

```
(cd src-tauri && cargo tauri build --no-bundle)
cargo build --release -p ui-tech-native -p ui-tech-core
```

## Run

```
./run.sh <tauri|native> <keys|frames> <stopped|playing> [count]
```

- `keys` waits for real key presses of `A S D F G H J` (default 200). Click the window first so it has focus, and press one key at a time.
- `frames` needs no input. It runs the timeline for the given number of seconds (default 60). Keep the window visible, because a hidden window stops drawing.

`keys` needs read access to the keyboard you press. One keyboard can expose several interfaces, so grant all of them:

```
sudo setfacl -m u:$USER:r /dev/input/eventN /dev/input/eventM
```

This lasts until reboot, or until the keyboard is unplugged. The app reads every keyboard it can open and warns about the ones it can't. `SPIKE_KBD=/dev/input/eventN` limits it to one. Only presses of the seven test keys are logged.

## What each run records

| File | Contents |
|---|---|
| `env.txt` | Date, kernel, session, CPU, GPU, WebKitGTK version |
| `stats.txt` | Buffer, reported latency, dropouts, callback time, peak level, output port |
| `presses.csv` | Kernel timestamps of test key presses, on `CLOCK_MONOTONIC` |
| `rendered.csv` | For each note: when Rust received it, when its first period began, reported latency |
| `frames.csv`, `timeline.png` | Frame intervals and draw times, and a picture of the canvas at the end |

## Limits of the method

- Press to sound is measured from the kernel's timestamp to the start of the note's first period plus the port's reported latency. It excludes keyboard scan and DAC time, and real output can differ from what the driver reports.
- WebKit rounds `requestAnimationFrame` timestamps to whole milliseconds, so frame intervals are good to about 1 ms. The 55 fps limit is 18.18 ms.
- `requestAnimationFrame` shows how often the page got to draw, not how often the compositor put a new frame on screen.
