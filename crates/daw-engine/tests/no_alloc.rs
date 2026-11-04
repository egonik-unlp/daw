//! The audio path must not allocate. This counts every allocation and free made while a thread is
//! marked as being in the callback, and runs the cycle through everything the app can ask of it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use daw_dsp::{SongUpdate, compile};
use daw_engine::{Command, Cycle, GapDetector, Interleaver, Shared};
use daw_model::registry::{PARAMS, ParamKind, index};
use daw_model::time::{TICKS_PER_BAR, TICKS_PER_BEAT};
use daw_model::{DrumSound, Lane, LanePoint, Note, NoteId, Song, Tempo, Track, TrackId, TrackKind};

thread_local! {
    static IN_CALLBACK: Cell<bool> = const { Cell::new(false) };
}
static VIOLATIONS: AtomicUsize = AtomicUsize::new(0);

struct Watching;

fn note_call() {
    if IN_CALLBACK.try_with(Cell::get).unwrap_or(false) {
        VIOLATIONS.fetch_add(1, Relaxed);
    }
}

// SAFETY: every call goes straight to the system allocator with the same arguments.
unsafe impl GlobalAlloc for Watching {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note_call();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        note_call();
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note_call();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Watching = Watching;

const RATE: u32 = 48_000;
const N: usize = 256;

/// One smooth setting and one stepped one on the move, all through the song.
fn moving(track: &mut Track) {
    let points = |values: [f32; 2]| -> Vec<LanePoint> {
        (0..200u64).map(|i| LanePoint { tick: i * TICKS_PER_BEAT / 8, value: values[(i % 2) as usize] }).collect()
    };
    track.automation.push(Lane { setting: "mix/eq.peak1.gain".to_string(), points: points([-12.0, 12.0]) });
    track.automation.push(Lane { setting: "mix/comp.bypass".to_string(), points: points([0.0, 1.0]) });
    track.automation.push(Lane { setting: "synth/filter.cutoff".to_string(), points: points([300.0, 3_000.0]) });
    track.automation.push(Lane { setting: "synth/lfo.shape".to_string(), points: points([0.0, 2.0]) });
}

fn busy_track(id: u32) -> Track {
    let mut track = Track::new(TrackId(id), format!("Track {id}"), TrackKind::Instrument);
    track.params.set(index::UNISON_COUNT, 2.0);
    track.params.set(index::LFO_PITCH, 50.0);
    track.params.set(index::NOISE_LEVEL, 0.2);
    for i in 0..400u64 {
        track.notes.push(Note {
            id: NoteId(i + 1),
            pitch: 36 + (i % 60) as u8,
            start: i * TICKS_PER_BEAT / 4,
            len: TICKS_PER_BEAT,
            strength: 0.8,
        });
    }
    moving(&mut track);
    track
}

const DRUMS: u32 = 9;

fn drum_track() -> Track {
    let mut track = Track::new(TrackId(DRUMS), "Drums", TrackKind::Drums);
    for i in 0..400u64 {
        track.notes.push(Note {
            id: NoteId(i + 1),
            pitch: DrumSound::ALL[(i % 4) as usize].pitch(),
            start: i * TICKS_PER_BEAT / 8,
            len: TICKS_PER_BEAT / 4,
            strength: 0.8,
        });
    }
    moving(&mut track);
    track
}

fn song(ids: &[u32]) -> Song {
    Song {
        tracks: ids
            .iter()
            .map(|&id| Arc::new(if id == DRUMS { drum_track() } else { busy_track(id) }))
            .collect(),
        ..Song::default()
    }
}

/// What runs in the callback around the cycle.
enum Driver {
    /// Planar buffers, as JACK gives them.
    Planar { left: Vec<f32>, right: Vec<f32> },
    /// One interleaved buffer of varying size, with dropout detection, as WASAPI through `cpal` gives it.
    Interleaved { out: Vec<f32>, interleaver: Interleaver, gaps: GapDetector, period: usize },
}

/// Callback sizes for the interleaved driver, including one longer than a chunk.
const SIZES: [usize; 4] = [480, 441, 5_000, 1];

struct Rig {
    cycle: Cycle,
    control: daw_engine::Control,
    driver: Driver,
}

impl Rig {
    fn new(driver: Driver) -> Self {
        let shared = Arc::new(Shared::default());
        let compiled = Arc::new(compile(&song(&[1, 2, 3, DRUMS]), RATE));
        let (cycle, control) = Cycle::new(shared, compiled);
        Self { cycle, control, driver }
    }

    fn send(&mut self, command: Command) {
        assert!(self.control.commands.push(command).is_ok());
    }

    /// Runs periods with the watch on, and frees retired things afterwards with it off.
    fn run(&mut self, periods: usize) {
        for _ in 0..periods {
            IN_CALLBACK.with(|f| f.set(true));
            match &mut self.driver {
                Driver::Planar { left, right } => self.cycle.process(left, right),
                Driver::Interleaved { out, interleaver, gaps, period } => {
                    let frames = SIZES[*period % SIZES.len()];
                    let cycle = &mut self.cycle;
                    interleaver.fill(&mut out[..frames * 2], 2, |l, r| cycle.process(l, r));
                    let late = if *period % 7 == 0 { 50_000_000 } else { 0 };
                    gaps.check(*period as i64 * 10_000_000 + late, frames);
                    *period += 1;
                }
            }
            IN_CALLBACK.with(|f| f.set(false));
            while self.control.garbage.pop().is_ok() {}
        }
    }
}

#[test]
fn the_cycle_never_allocates_or_frees() {
    exercise(Rig::new(Driver::Planar { left: vec![0.0; N], right: vec![0.0; N] }));
}

#[test]
fn the_interleaved_callback_never_allocates_or_frees() {
    let out = vec![0.0; SIZES.iter().max().unwrap() * 2];
    exercise(Rig::new(Driver::Interleaved { out, interleaver: Interleaver::new(), gaps: GapDetector::new(RATE), period: 0 }));
}

/// Everything the app can ask of the audio thread.
fn exercise(mut rig: Rig) {
    // Idle, and a preview with the song stopped.
    rig.run(10);
    rig.send(Command::PreviewOn { key: 1, track: TrackId(1), pitch: 69, strength: 0.8 });
    rig.run(10);
    rig.send(Command::PreviewOff { key: 1 });
    rig.run(10);
    rig.send(Command::PreviewOn { key: 2, track: TrackId(DRUMS), pitch: DrumSound::Snare.pitch(), strength: 0.8 });
    rig.run(10);
    rig.send(Command::PreviewOff { key: 2 });

    // Playing, with the metronome, through enough notes to steal voices.
    rig.send(Command::SetMetronome(true));
    rig.send(Command::PlayFrom(0));
    rig.run(400);

    // Every setting moved at once, including stepped ones.
    for (i, def) in PARAMS.iter().enumerate() {
        let value = match def.kind {
            ParamKind::Continuous => def.denormalize(0.7),
            ParamKind::Stepped { .. } => def.max,
        };
        rig.send(Command::SetParam { track: TrackId(2), index: i, value });
        rig.send(Command::SetParam { track: TrackId(DRUMS), index: i, value });
    }
    rig.run(50);

    // The EQ and compressor brought in and out, with a moving setting, on both kinds of track.
    for track in [TrackId(2), TrackId(DRUMS)] {
        for (setting, value) in [
            (index::EQ_BYPASS, 0.0),
            (index::COMP_BYPASS, 0.0),
            (index::COMP_THRESHOLD, -40.0),
            (index::EQ_PEAK1_GAIN, -9.0),
        ] {
            rig.send(Command::SetParam { track, index: setting, value });
        }
    }
    rig.run(50);
    for track in [TrackId(2), TrackId(DRUMS)] {
        rig.send(Command::SetParam { track, index: index::EQ_BYPASS, value: 1.0 });
        rig.send(Command::SetParam { track, index: index::COMP_BYPASS, value: 1.0 });
    }
    rig.run(10);

    // Live edits: a changed song, a new track, a removed track, a new tempo.
    let current = [TrackId(1), TrackId(2), TrackId(3), TrackId(DRUMS)];
    let mut edited = song(&[1, 2, 3, 4, DRUMS]);
    edited.tempo = Tempo::from_bpm(97.5);
    rig.send(Command::InstallSong(SongUpdate::prepare(Arc::new(compile(&edited, RATE)), &current)));
    rig.run(50);
    let current = [TrackId(1), TrackId(2), TrackId(3), TrackId(4), TrackId(DRUMS)];
    let smaller = song(&[2]);
    rig.send(Command::InstallSong(SongUpdate::prepare(Arc::new(compile(&smaller, RATE)), &current)));
    rig.run(50);

    // Previews during playback, more than the bus can hold.
    for key in 0..40 {
        rig.send(Command::PreviewOn { key, track: TrackId(2), pitch: 60 + (key % 12) as u8, strength: 0.5 });
    }
    rig.run(20);
    for key in 0..40 {
        rig.send(Command::PreviewOff { key });
    }
    rig.run(20);

    // A jump, then a stop with its tail, then playing past the end of the song.
    rig.send(Command::PlayFrom(Tempo::default().tick_to_frame(TICKS_PER_BAR * 2, RATE)));
    rig.run(50);
    rig.send(Command::Stop);
    rig.run(100);
    rig.send(Command::Seek(1_000));
    rig.send(Command::PlayFrom(1 << 30));
    rig.run(50);

    assert_eq!(VIOLATIONS.load(Relaxed), 0, "allocations or frees on the audio path");
}

/// The test above is only worth something if it can catch an allocation.
#[test]
fn the_watch_catches_an_allocation() {
    // On its own thread, so it can't be counted against the test above.
    let caught = std::thread::spawn(|| {
        let before = VIOLATIONS.load(Relaxed);
        IN_CALLBACK.with(|f| f.set(true));
        let v = std::hint::black_box(vec![1u8; 64]);
        IN_CALLBACK.with(|f| f.set(false));
        drop(v);
        VIOLATIONS.fetch_sub(1, Relaxed);
        VIOLATIONS.load(Relaxed) + 1 - before
    });
    assert_eq!(caught.join().unwrap(), 1);
}
