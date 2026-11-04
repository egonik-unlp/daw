//! The engine the app talks to. Everything here is the same on every platform: compiling songs,
//! the command and garbage rings, meters and the spectrum. The audio itself goes through the
//! platform's driver, chosen when building (see `lib.rs`).
//!
//! A driver module provides:
//! - `open() -> Result<Opened, Message>`: reaches the audio system and learns the rate, before
//!   anything rate-dependent is built. The error is shown to the user.
//! - `Opened::start(cycle, shared) -> Result<Output, Message>`: hands the cycle to the audio thread.
//! - `Output::refresh()` and `Output::latency_frames()`: the output latency, re-read off the audio
//!   thread.
//! - `STOPPED_MESSAGE`: what to say when audio goes away while the app runs, as a `Message`.

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use daw_dsp::{Compiler, SongUpdate};
use daw_model::{Message, Song, TrackId};

use crate::Shared;
use crate::cycle::{Command, Control, Cycle};
use crate::driver;
use crate::spectrum::SpectrumThread;

/// What the app shows about audio. Everything here can change while the app runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioStatus {
    pub buffer: u32,
    pub rate: u32,
    pub latency_frames: u32,
    pub dropouts: u32,
    pub server_gone: bool,
}

pub struct Engine {
    output: driver::Output,
    shared: Arc<Shared>,
    control: Control,
    rate: u32,
    compiler: Compiler,
    /// Tracks of the song most recently sent to the audio thread, which it is sure to have.
    current_tracks: Vec<TrackId>,
    spectrum: SpectrumThread,
    /// The track the spectrum is looking at. A track that left and came back has new taps.
    watched: Option<TrackId>,
}

impl Engine {
    /// Starts on the default output. The error is meant to be shown to the user.
    pub fn start(song: &Song) -> Result<Self, Message> {
        // Reads the clock once here, so anything it sets up first happens off the audio thread.
        crate::monotonic_ns();
        let opened = driver::open()?;
        let rate = opened.rate();
        let shared = Arc::new(Shared::default());
        let mut compiler = Compiler::new(rate);
        let compiled = compiler.compile(song);
        let current_tracks = compiled.tracks.iter().map(|t| t.id).collect();
        let (cycle, control) = Cycle::new(shared.clone(), compiled);
        let output = opened.start(cycle, shared.clone())?;
        Ok(Self {
            output,
            shared,
            control,
            rate,
            compiler,
            current_tracks,
            spectrum: SpectrumThread::start(rate),
            watched: None,
        })
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    /// What to tell the user when [`AudioStatus::server_gone`] is set.
    pub fn stopped_message(&self) -> Message {
        driver::STOPPED_MESSAGE
    }

    /// Re-reads what can change, and frees whatever the audio thread has finished with. Call this
    /// regularly, off the audio thread.
    pub fn housekeeping(&mut self) {
        self.output.refresh();
        while self.control.garbage.pop().is_ok() {}
    }

    pub fn status(&self) -> AudioStatus {
        AudioStatus {
            buffer: self.shared.buffer_size.load(Relaxed),
            rate: self.rate,
            latency_frames: self.output.latency_frames(),
            dropouts: self.shared.dropouts.load(Relaxed),
            server_gone: self.shared.server_gone.load(Relaxed),
        }
    }

    /// Each track's peak since this was last called, in song order.
    pub fn take_track_meters(&self) -> Vec<(TrackId, f32)> {
        self.compiler.taps().iter().map(|(id, taps)| (*id, taps.meter.take())).collect()
    }

    /// Starts looking at this track's spectrum, or stops looking.
    pub fn watch_spectrum(&mut self, track: Option<TrackId>) {
        self.watched = track;
        let taps = track.and_then(|id| self.compiler.taps().iter().find(|(t, _)| *t == id));
        self.spectrum.watch(taps.map(|(_, taps)| taps.clone()));
    }

    /// The watched track's spectrum, one level in dB for each band. Empty if nothing is watched.
    pub fn spectrum(&self) -> Vec<f32> {
        self.spectrum.latest()
    }

    /// The most the compressor has turned the watched track down since this was last called, in dB.
    pub fn take_reduction(&self) -> f32 {
        self.compiler
            .taps()
            .iter()
            .find(|(id, _)| Some(*id) == self.watched)
            .map_or(0.0, |(_, taps)| taps.reduction.take())
    }

    /// The song position in frames, at the output's rate.
    pub fn position(&self) -> u64 {
        self.shared.position.load(Relaxed)
    }

    pub fn is_playing(&self) -> bool {
        self.shared.playing.load(Relaxed)
    }

    /// Returns false if the ring was full. It only fills if the audio thread has stopped.
    pub fn send(&mut self, command: Command) -> bool {
        self.control.commands.push(command).is_ok()
    }

    /// Compiles `song` here and swaps it in on the audio thread. Sounding notes carry on.
    pub fn install_song(&mut self, song: &Song) -> bool {
        let compiled = self.compiler.compile(song);
        let ids: Vec<TrackId> = compiled.tracks.iter().map(|t| t.id).collect();
        let update = SongUpdate::prepare(compiled, &self.current_tracks);
        let sent = self.send(Command::InstallSong(update));
        if sent {
            self.current_tracks = ids;
        }
        self.watch_spectrum(self.watched);
        sent
    }
}
