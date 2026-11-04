//! Shared by the Tauri and bare-window test apps, so the only difference between them is the path
//! a key press takes to reach `Spike::note_on`.

pub mod analysis;
pub mod config;
pub mod engine;
pub mod keyboard;
pub mod song;
pub mod voice;

pub use config::{Config, Mode, Transport};
pub use engine::Spike;

/// `CLOCK_MONOTONIC` in nanoseconds. Goes through the vDSO, so it is safe on the audio thread.
pub fn monotonic_ns() -> i64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid out-pointer for the duration of the call.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec * 1_000_000_000 + ts.tv_nsec
}

/// The seven keys the test plays, by Linux key code, with the C major note each one sounds.
pub const KEYS: [(u16, u8); 7] = [
    (30, 60), // A
    (31, 62), // S
    (32, 64), // D
    (33, 65), // F
    (34, 67), // G
    (35, 69), // H
    (36, 71), // J
];

pub fn code_of_midi(midi: u8) -> Option<u16> {
    KEYS.iter().find(|(_, m)| *m == midi).map(|(c, _)| *c)
}
