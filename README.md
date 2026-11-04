# DAW

A digital audio workstation for writing and shaping original songs, made for someone with no
production background. The interface explains every setting in plain words, in English or Spanish.
It runs on Linux and Windows.

## What's in the repo

| Path | What it is |
|---|---|
| `crates/daw-model` | The song, tracks, notes, automation, settings, undo, file format and every text in both languages |
| `crates/daw-dsp` | Synth and drum voices, EQ, compressor, the song renderer. No audio driver |
| `crates/daw-engine` | The audio engine: JACK (through PipeWire) on Linux, WASAPI on Windows |
| `crates/daw-app` | The app: a Tauri window, with the interface in `ui/` (Svelte) |
| `crates/sound-match` | A planned command-line tool that searches synth settings to imitate a recorded sound. Empty for now |
| `openspec/` | Specs and planned changes. `knowledge/` holds design notes when present |

## Getting the code

```sh
git clone -b add-spanish git@github.com:egonik-unlp/daw.git
```

`add-spanish` has everything so far: the app, Windows audio, the icon and the Spanish interface.
`main` doesn't have the last two yet.

## Building on Linux

You need:

- Rust (stable, through [rustup](https://rustup.rs)), Node.js with npm, and the Tauri CLI:
  `cargo install tauri-cli --version "^2"`
- To build: WebKitGTK and JACK headers. On Debian or Ubuntu:
  ```sh
  sudo apt install build-essential libwebkit2gtk-4.1-dev libssl-dev librsvg2-dev libxdo-dev \
    libayatana-appindicator3-dev libjack-jackd2-dev
  ```
- To hear sound: `pipewire-jack`. Without it the app still opens and you can still write, but
  audio stays off.

Then:

```sh
cd crates/daw-app/ui
npm ci
cd ..
cargo tauri build --no-bundle    # the program: target/release/daw
```

Linux needs no installer: run `target/release/daw`. If you want packages, build them with:

```sh
cargo tauri build --bundles deb,rpm,appimage
```

They land in `target/release/bundle/`. Use `cargo tauri build`, not `cargo tauri bundle`: the
second one only packages whatever binary is already in `target/release`, which may be an old one.

## Building on Windows

You need:

- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with
  "Desktop development with C++"
- Rust through [rustup](https://rustup.rs), with the default MSVC toolchain
- Node.js with npm
- The Tauri CLI: `cargo install tauri-cli --version "^2"`

WebView2 comes with Windows 10 and 11. Nothing else is needed to run the app.

Then, in PowerShell:

```powershell
cd daw\crates\daw-app\ui
npm ci
cd ..
cargo tauri build
```

The installer lands in `target\release\bundle\nsis\`, as `daw_0.1.0_x64-setup.exe`. It installs for
the current user, adds the app to the Start menu, and fetches WebView2 on a machine that lacks it.

## Working on it

| What | Command |
|---|---|
| Rust tests | `cargo test --workspace` |
| Lints | `cargo clippy --workspace --all-targets` |
| Interface type check, which also checks the Spanish text is complete | `npm run check` in `crates/daw-app/ui` |
| Run the app while editing | `cargo tauri dev` in `crates/daw-app` |
| The interface alone in a browser, with a stand-in for Rust | `npm run dev:mock` in `crates/daw-app/ui` |
| The real interface against the real engine, on Linux | `crates/daw-app/selftest.sh` |

The self-test leaves a test build of the interface in `ui/dist`. `cargo tauri build` replaces it, so
build normally afterwards.

The app icon is drawn by code. To change it, see
[`crates/daw-app/icons/source/README.md`](crates/daw-app/icons/source/README.md).

## Not in git

- `target/`, `node_modules/` and `crates/daw-app/ui/dist/` are rebuilt by the steps above.
- `graphify-out/` is a code graph that a local git hook rebuilds on each commit. It isn't needed
  to build.
- Your own data stays outside the repo. Projects are folders wherever you save them. The language
  choice and the recent projects list live in the user's config folder, in `daw/settings.json` and
  `daw/recent.json`: `~/.config/daw/` on Linux, `%APPDATA%\daw\` on Windows.
