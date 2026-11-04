//! The audio engine: one cycle per audio period for rendering and transport.
//!
//! The per-period work lives in [`cycle`] and is platform-free. A driver feeds it each period's
//! output buffers: JACK on Linux, served by PipeWire through `pipewire-jack`, and WASAPI on Windows
//! through `cpal`. [`Engine`] is the same on both and holds whichever was built. The cycle never
//! allocates, locks or does I/O: commands arrive through a lock-free ring, and whatever it replaces
//! is handed back to be dropped elsewhere.
//!
//! Adapted from `tuned-record` at 9b44459 (`src/audio/engine/`), without the mic path.

pub mod cycle;
mod engine;
pub mod gaps;
pub mod interleave;
#[cfg(target_os = "linux")]
pub mod jack_driver;
pub mod spectrum;

#[cfg(windows)]
mod wasapi_driver;

#[cfg(target_os = "linux")]
use jack_driver as driver;
#[cfg(windows)]
use wasapi_driver as driver;

#[cfg(not(any(target_os = "linux", windows)))]
compile_error!("daw-engine has an audio driver for Linux and Windows only");

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64};

pub use cycle::{Command, Control, Cycle, Garbage};
pub use engine::{AudioStatus, Engine};
pub use gaps::GapDetector;
pub use interleave::Interleaver;
pub use driver::prepare_process;

/// State published by the audio thread, readable from any thread.
#[derive(Default)]
pub struct Shared {
    /// The song position, in frames.
    pub position: AtomicU64,
    pub playing: AtomicBool,
    pub dropouts: AtomicU32,
    pub buffer_size: AtomicU32,
    pub server_gone: AtomicBool,
    /// How many previews have started, and when the last one's first period began, on
    /// [`monotonic_ns`]'s clock. What the latency measurement reads.
    pub previews_started: AtomicU32,
    pub last_preview_ns: AtomicI64,
    /// The whole song's peak since last read, before previews and clicks.
    pub song_meter: daw_dsp::MeterCell,
}

/// `CLOCK_MONOTONIC` in nanoseconds. Goes through the vDSO, so it is safe on the audio thread.
#[cfg(target_os = "linux")]
pub fn monotonic_ns() -> i64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `ts` is a valid out-pointer for the duration of the call.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec * 1_000_000_000 + ts.tv_nsec
}

/// The performance counter in nanoseconds: the clock WASAPI timestamps with. Safe on the audio
/// thread once [`Engine::start`] has run, which reads the counter's frequency.
#[cfg(windows)]
pub fn monotonic_ns() -> i64 {
    use windows_sys::Win32::System::Performance::QueryPerformanceCounter;
    let mut count = 0i64;
    // SAFETY: `count` is a valid out-pointer for the duration of the call.
    unsafe { QueryPerformanceCounter(&mut count) };
    (count as i128 * 1_000_000_000 / performance_frequency() as i128) as i64
}

/// Counts per second of the performance counter, fixed at boot.
#[cfg(windows)]
fn performance_frequency() -> i64 {
    use std::sync::OnceLock;
    use windows_sys::Win32::System::Performance::QueryPerformanceFrequency;
    static FREQUENCY: OnceLock<i64> = OnceLock::new();
    *FREQUENCY.get_or_init(|| {
        let mut frequency = 0i64;
        // SAFETY: `frequency` is a valid out-pointer for the duration of the call.
        unsafe { QueryPerformanceFrequency(&mut frequency) };
        frequency.max(1)
    })
}
