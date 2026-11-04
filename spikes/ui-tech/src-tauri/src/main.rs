//! The Tauri run: key presses go through the webview and Tauri's IPC to the audio engine, and the
//! timeline is a canvas fed from Rust, as `daw-app` would do it.

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use base64::Engine;
use serde::Serialize;
use tauri::State;
use ui_tech_core::engine::prepare_process;
use ui_tech_core::song::{BPM, TRACKS};
use ui_tech_core::{Config, Mode, Spike, Transport};

type Shared<'a> = State<'a, Arc<Spike>>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RunInfo {
    keys_target: usize,
    frame_seconds: u32,
    playing: bool,
    rate: u32,
    bpm: f64,
    tracks: usize,
}

#[tauri::command]
fn run_info(spike: Shared) -> RunInfo {
    let (keys_target, frame_seconds) = match spike.config.mode {
        Mode::Keys(n) => (n, 0),
        Mode::Frames(s) => (0, s),
    };
    RunInfo {
        keys_target,
        frame_seconds,
        playing: spike.config.transport == Transport::Playing,
        rate: spike.rate,
        bpm: BPM,
        tracks: TRACKS,
    }
}

/// Flat `[track, midi, start, len, ...]`, in sixteenths: compact enough for 30 000 notes.
#[tauri::command]
fn song_notes(spike: Shared) -> Vec<u32> {
    let notes = &spike.song.notes;
    let mut out = Vec::with_capacity(notes.len() * 4);
    for n in notes {
        out.extend([n.track as u32, n.midi as u32, n.start, n.len]);
    }
    out
}

#[tauri::command]
fn note_on(spike: Shared, midi: u8) {
    spike.note_on(midi);
}

#[tauri::command]
fn note_off(spike: Shared, midi: u8) {
    spike.note_off(midi);
}

/// What the timeline reads every frame: position, dropouts, notes heard so far.
#[tauri::command]
fn poll(spike: Shared) -> (u64, u32, usize) {
    (
        spike.shared.pos.load(Relaxed),
        spike.shared.xruns.load(Relaxed),
        spike.rendered_count(),
    )
}

#[tauri::command]
fn measurement_started(spike: Shared) {
    spike.mark_measurement_start();
}

/// Keeps a picture of what the canvas drew, as a `data:image/png;base64,` URL.
#[tauri::command]
fn save_snapshot(spike: Shared, data_url: String) -> Result<(), String> {
    let encoded = data_url.split_once(',').ok_or("not a data URL")?.1;
    let png = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|e| e.to_string())?;
    std::fs::write(spike.config.out.join("timeline.png"), png).map_err(|e| e.to_string())
}

/// `[interval, draw, interval, draw, ...]` in ms. Ends the run.
#[tauri::command]
fn finish_frames(spike: Shared, frames: Vec<f64>) {
    let pairs: Vec<(f64, f64)> = frames.chunks_exact(2).map(|c| (c[0], c[1])).collect();
    spike.finish(&pairs);
}

fn main() {
    prepare_process();
    let config = match Config::from_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let spike = match Spike::start(config) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    tauri::Builder::default()
        .manage(spike)
        .invoke_handler(tauri::generate_handler![
            run_info,
            song_notes,
            note_on,
            note_off,
            poll,
            measurement_started,
            save_snapshot,
            finish_frames
        ])
        .run(tauri::generate_context!())
        .expect("run tauri");
}
