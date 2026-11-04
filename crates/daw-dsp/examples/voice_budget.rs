//! The budget in design.md: 8 tracks of 8 voices must use under 50% of a 256-frame period.
//! Run with `cargo run --release -p daw-dsp --example voice_budget`.
//!
//! This is the worst case on purpose: low notes keep all 64 partials audible, the vibrato rebuilds
//! every partial on every control tick, and the filter moves all the time.

use std::sync::Arc;
use std::time::Instant;

use daw_dsp::denormals::enable_flush_to_zero;
use daw_dsp::{Renderer, compile};
use daw_model::registry::index;
use daw_model::time::TICKS_PER_BAR;
use daw_model::{Lane, LanePoint, Note, NoteId, Song, Track, TrackId, TrackKind};

const RATE: u32 = 48_000;
const PERIOD: usize = 256;
const BUDGET: f64 = 0.5;
const SECONDS: usize = 30;

fn song(modulated: bool, mixed: bool, automated: bool) -> Song {
    let mut tracks = Vec::new();
    for t in 0..8u32 {
        let mut track = Track::new(TrackId(t), format!("Track {t}"), TrackKind::Instrument);
        if modulated {
            track.params.set(index::LFO_PITCH, 30.0);
            track.params.set(index::LFO_FILTER, 1.0);
            track.params.set(index::LFO_AMP, 0.3);
            track.params.set(index::FILTER_CUTOFF, 2000.0);
            track.params.set(index::FILTER_ENV_AMOUNT, 2.0);
            track.params.set(index::NOISE_LEVEL, 0.2);
        }
        if mixed {
            for (setting, value) in [
                (index::EQ_LOW_CUT, 40.0),
                (index::EQ_LOW_SHELF_GAIN, 2.0),
                (index::EQ_PEAK1_GAIN, -3.0),
                (index::EQ_PEAK2_GAIN, 3.0),
                (index::EQ_HIGH_SHELF_GAIN, 2.0),
                (index::COMP_BYPASS, 0.0),
                (index::COMP_THRESHOLD, -30.0),
            ] {
                track.params.set(setting, value);
            }
        }
        if automated {
            // Always moving, so every control tick works out each setting again.
            let sweep = |low: f32, high: f32| -> Vec<LanePoint> {
                (0..2_000u64)
                    .map(|i| LanePoint { tick: i * 960, value: if i % 2 == 0 { low } else { high } })
                    .collect()
            };
            for (setting, low, high) in [
                ("synth/harmonic.05", 0.0, 1.0),
                ("synth/filter.cutoff", 500.0, 4_000.0),
                ("mix/eq.peak1.gain", -6.0, 6.0),
                ("mix/comp.threshold", -40.0, -20.0),
                ("mix/level", -6.0, 0.0),
            ] {
                track.automation.push(Lane { setting: setting.to_string(), points: sweep(low, high) });
            }
        }
        // Note 36 is about 65 Hz, so the 64th partial is about 4.2 kHz: all of them are audible.
        for v in 0..8u32 {
            track.notes.push(Note {
                id: NoteId(v as u64 + 1),
                pitch: 36 + v as u8,
                start: 0,
                len: TICKS_PER_BAR * 1000,
                strength: 0.8,
            });
        }
        tracks.push(Arc::new(track));
    }
    Song { tracks, ..Song::default() }
}

fn measure(name: &str, song: &Song) -> bool {
    let mut renderer = Renderer::new(Arc::new(compile(song, RATE)));
    renderer.play_from(0);
    let (mut l, mut r) = (vec![0.0; PERIOD], vec![0.0; PERIOD]);
    // Past the attack, so every voice is fully running.
    for _ in 0..200 {
        renderer.process(&mut l, &mut r);
    }
    // The number below means nothing unless the whole load is really running.
    assert_eq!(renderer.load(), (64, 64 * 64), "not every voice and partial is running");
    assert!(l.iter().any(|s| *s != 0.0), "no sound was produced");

    let periods = SECONDS * RATE as usize / PERIOD;
    let mut times = Vec::with_capacity(periods);
    for _ in 0..periods {
        let start = Instant::now();
        renderer.process(&mut l, &mut r);
        times.push(start.elapsed().as_secs_f64());
        std::hint::black_box(&l);
    }
    assert_eq!(renderer.load(), (64, 64 * 64), "voices stopped during the measurement");
    times.sort_by(f64::total_cmp);
    let period_seconds = PERIOD as f64 / RATE as f64;
    let share = |p: f64| times[((p * times.len() as f64) as usize).min(times.len() - 1)] / period_seconds;
    let mean = times.iter().sum::<f64>() / times.len() as f64 / period_seconds;
    let passed = share(0.99) < BUDGET;
    println!(
        "{name:<28} mean {:5.1}%   p50 {:5.1}%   p99 {:5.1}%   max {:5.1}%   {}",
        mean * 100.0,
        share(0.5) * 100.0,
        share(0.99) * 100.0,
        share(1.0) * 100.0,
        if passed { "within budget" } else { "OVER BUDGET" },
    );
    passed
}

fn main() {
    enable_flush_to_zero();
    println!("8 tracks of 8 voices, {PERIOD}-frame period at {RATE} Hz, budget {:.0}%", BUDGET * 100.0);
    let plain = measure("held notes", &song(false, false, false));
    let busy = measure("held notes, all modulated", &song(true, false, false));
    let mixed = measure("modulated, EQ, compressor", &song(true, true, false));
    let automated = measure("all that, and automation", &song(true, true, true));
    std::process::exit(if plain && busy && mixed && automated { 0 } else { 1 });
}
