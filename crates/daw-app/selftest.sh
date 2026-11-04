#!/usr/bin/env bash
# Runs the real interface against the real Rust and audio engine, in WebKitGTK. A window opens for a
# few seconds and it stays silent. Afterwards, rebuild normally with `cargo tauri build --no-bundle`,
# because this leaves a test build of the interface in ui/dist.
set -euo pipefail

cd "$(dirname "$0")"
npm --prefix ui run build -- --mode selftest
cargo run --features selftest --bin daw
