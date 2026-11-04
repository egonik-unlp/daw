//! Everything one audio period does, independent of the audio API that drives it.

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use daw_dsp::render::Retired;
use daw_dsp::{CompiledSong, Metronome, PreviewBus, Renderer, SongUpdate};
use daw_dsp::controls::ParamBlock;
use daw_model::TrackId;
use daw_model::registry::ParamValues;

use crate::Shared;

const COMMAND_CAPACITY: usize = 1024;
const MAX_PREVIEWS: usize = 16;

pub enum Command {
    /// Starts from this frame. Sound state resets, so a run from the start matches an export.
    PlayFrom(u64),
    Stop,
    /// Moves the position while stopped.
    Seek(u64),
    InstallSong(SongUpdate),
    SetParam { track: TrackId, index: usize, value: f32 },
    /// `key` is whatever the sender will use to end the note later.
    PreviewOn { key: u32, track: TrackId, pitch: u8, strength: f32 },
    PreviewOff { key: u32 },
    SetMetronome(bool),
}

/// Anything replaced on the audio thread. Dropping it frees memory, so it has to go elsewhere.
pub enum Garbage {
    Song(Retired),
}

/// The other side of a [`Cycle`]: where commands go in and retired things come back.
pub struct Control {
    pub commands: rtrb::Producer<Command>,
    pub garbage: rtrb::Consumer<Garbage>,
}

pub struct Cycle {
    shared: Arc<Shared>,
    commands: rtrb::Consumer<Command>,
    garbage: rtrb::Producer<Garbage>,
    renderer: Renderer,
    preview: PreviewBus,
    /// Notes the preview bus is holding, as (key, bus note id).
    previews: [(u32, u64); MAX_PREVIEWS],
    preview_count: usize,
    metronome: Metronome,
    metronome_on: bool,
}

impl Cycle {
    /// A stopped cycle at the start of `song`. Off the audio thread.
    pub fn new(shared: Arc<Shared>, song: Arc<CompiledSong>) -> (Self, Control) {
        let (commands_in, commands) = rtrb::RingBuffer::new(COMMAND_CAPACITY);
        let (garbage, garbage_out) = rtrb::RingBuffer::new(COMMAND_CAPACITY);
        let block = ParamBlock::new(&ParamValues::default(), song.rate);
        let cycle = Self {
            shared,
            commands,
            garbage,
            preview: PreviewBus::new(block, song.rate, song.tuning_a4_hz),
            previews: [(0, 0); MAX_PREVIEWS],
            preview_count: 0,
            metronome: Metronome::new(song.rate),
            metronome_on: false,
            renderer: Renderer::new(song),
        };
        (cycle, Control { commands: commands_in, garbage: garbage_out })
    }

    fn preview_on(&mut self, key: u32, track: TrackId, pitch: u8, strength: f32) {
        let (Some(sound), Some(kind)) = (self.renderer.track_params(track), self.renderer.track_kind(track)) else {
            return;
        };
        let note = self.preview.play(kind, pitch, strength, sound);
        self.shared.last_preview_ns.store(crate::monotonic_ns(), Relaxed);
        self.shared.previews_started.fetch_add(1, Relaxed);
        if self.preview_count == MAX_PREVIEWS {
            // Forget the oldest: its release is the only thing lost, and the pool steals it anyway.
            self.previews.copy_within(1.., 0);
            self.preview_count -= 1;
        }
        self.previews[self.preview_count] = (key, note);
        self.preview_count += 1;
    }

    fn preview_off(&mut self, key: u32) {
        let mut kept = 0;
        for i in 0..self.preview_count {
            let (k, note) = self.previews[i];
            if k == key {
                self.preview.note_off(note);
            } else {
                self.previews[kept] = (k, note);
                kept += 1;
            }
        }
        self.preview_count = kept;
    }

    fn handle_commands(&mut self) {
        while let Ok(command) = self.commands.pop() {
            match command {
                Command::PlayFrom(frame) => {
                    self.renderer.play_from(frame);
                    self.metronome.reset();
                }
                Command::Stop => self.renderer.stop(),
                Command::Seek(frame) => self.renderer.seek(frame),
                Command::InstallSong(update) => {
                    let retired = self.renderer.install(update);
                    if let Err(rtrb::PushError::Full(g)) = self.garbage.push(Garbage::Song(retired)) {
                        // Never free on the audio thread; leaking is the lesser evil.
                        std::mem::forget(g);
                    }
                }
                Command::SetParam { track, index, value } => {
                    self.renderer.set_param(track, index, value);
                }
                Command::PreviewOn { key, track, pitch, strength } => {
                    self.preview_on(key, track, pitch, strength);
                }
                Command::PreviewOff { key } => self.preview_off(key),
                Command::SetMetronome(on) => self.metronome_on = on,
            }
        }
    }

    /// One period. Commands that arrived take effect on its first sample.
    pub fn process(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        self.handle_commands();
        let start = self.renderer.position();
        self.renderer.process(out_l, out_r);
        // Measured here, before anything that never reaches an export is added.
        let peak = out_l.iter().chain(out_r.iter()).fold(0f32, |p, s| p.max(s.abs()));
        self.shared.song_meter.record(peak);
        self.preview.add_to(out_l, out_r);
        if self.metronome_on && self.renderer.is_playing() {
            let tempo = self.renderer.song().tempo;
            self.metronome.add_to(start, tempo, out_l, out_r);
        }
        self.shared.position.store(self.renderer.position(), Relaxed);
        self.shared.playing.store(self.renderer.is_playing(), Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use daw_dsp::compile;
    use daw_model::time::TICKS_PER_BEAT;
    use daw_model::{Note, NoteId, Song, Track, TrackKind};

    use super::*;

    const N: usize = 256;
    const RATE: u32 = 48_000;

    fn melody() -> Song {
        let mut track = Track::new(TrackId(1), "Melody", TrackKind::Instrument);
        track.notes.push(Note {
            id: NoteId(1),
            pitch: 60,
            start: TICKS_PER_BEAT,
            len: TICKS_PER_BEAT,
            strength: 0.8,
        });
        Song { tracks: vec![Arc::new(track)], ..Song::default() }
    }

    struct Rig {
        cycle: Cycle,
        control: Control,
        shared: Arc<Shared>,
    }

    impl Rig {
        fn new(song: &Song) -> Self {
            let shared = Arc::new(Shared::default());
            let compiled = Arc::new(compile(song, RATE));
            let (cycle, control) = Cycle::new(shared.clone(), compiled);
            Self { cycle, control, shared }
        }

        fn send(&mut self, command: Command) {
            assert!(self.control.commands.push(command).is_ok());
        }

        fn period(&mut self) -> Vec<f32> {
            let (mut l, mut r) = ([0.0; N], [0.0; N]);
            self.cycle.process(&mut l, &mut r);
            l.to_vec()
        }

        fn position(&self) -> u64 {
            self.shared.position.load(Relaxed)
        }
    }

    fn peak(s: &[f32]) -> f32 {
        s.iter().fold(0.0, |p, v| p.max(v.abs()))
    }

    #[test]
    fn play_seek_stop() {
        let mut rig = Rig::new(&melody());
        rig.send(Command::Seek(1_000));
        rig.period();
        assert_eq!(rig.position(), 1_000, "a stopped song does not advance");
        rig.send(Command::PlayFrom(1_000));
        rig.period();
        assert_eq!(rig.position(), 1_000 + N as u64);
        assert!(rig.shared.playing.load(Relaxed));
        rig.send(Command::Stop);
        rig.period();
        assert_eq!(rig.position(), 1_000 + N as u64);
        assert!(!rig.shared.playing.load(Relaxed));
    }

    #[test]
    fn seeking_while_playing_is_ignored() {
        let mut rig = Rig::new(&melody());
        rig.send(Command::PlayFrom(0));
        rig.period();
        rig.send(Command::Seek(99_999));
        rig.period();
        assert_eq!(rig.position(), 2 * N as u64);
    }

    #[test]
    fn a_replaced_song_comes_back_to_be_dropped_elsewhere() {
        let mut rig = Rig::new(&melody());
        let compiled = Arc::new(compile(&melody(), RATE));
        let update = SongUpdate::prepare(compiled, &[TrackId(1)]);
        rig.send(Command::InstallSong(update));
        rig.period();
        assert!(rig.control.garbage.pop().is_ok());
    }

    #[test]
    fn a_preview_sounds_with_the_song_stopped() {
        let mut rig = Rig::new(&melody());
        assert_eq!(peak(&rig.period()), 0.0);
        rig.send(Command::PreviewOn { key: 7, track: TrackId(1), pitch: 69, strength: 0.8 });
        assert!(peak(&rig.period()) > 0.0, "heard in the very next period");
        rig.send(Command::PreviewOff { key: 7 });
        for _ in 0..200 {
            rig.period();
        }
        assert_eq!(peak(&rig.period()), 0.0, "and it ends");
    }

    #[test]
    fn a_preview_for_a_missing_track_is_ignored() {
        let mut rig = Rig::new(&melody());
        rig.send(Command::PreviewOn { key: 1, track: TrackId(99), pitch: 60, strength: 0.8 });
        assert_eq!(peak(&rig.period()), 0.0);
    }

    #[test]
    fn many_held_previews_cannot_overflow() {
        let mut rig = Rig::new(&melody());
        for key in 0..(MAX_PREVIEWS as u32 * 2) {
            rig.send(Command::PreviewOn { key, track: TrackId(1), pitch: 60, strength: 0.8 });
        }
        rig.period();
        rig.send(Command::PreviewOff { key: MAX_PREVIEWS as u32 * 2 - 1 });
        rig.period();
    }

    #[test]
    fn the_metronome_only_clicks_while_playing_and_only_when_on() {
        let mut rig = Rig::new(&Song::default());
        rig.send(Command::SetMetronome(true));
        assert_eq!(peak(&rig.period()), 0.0, "stopped");
        rig.send(Command::PlayFrom(0));
        assert!(peak(&rig.period()) > 0.0, "on beat 1");
        rig.send(Command::SetMetronome(false));
        rig.send(Command::PlayFrom(0));
        assert_eq!(peak(&rig.period()), 0.0, "turned off");
    }

    #[test]
    fn the_song_meter_reads_the_song_and_not_previews() {
        let mut rig = Rig::new(&melody());
        rig.send(Command::PreviewOn { key: 1, track: TrackId(1), pitch: 69, strength: 0.8 });
        rig.period();
        assert_eq!(rig.shared.song_meter.take(), 0.0, "a preview isn't the song");
        rig.send(Command::PreviewOff { key: 1 });
        rig.send(Command::PlayFrom(0));
        for _ in 0..200 {
            rig.period();
        }
        assert!(rig.shared.song_meter.take() > 0.0, "the note on beat 2");
    }

    /// The song's sound, without previews or clicks, is what an export hears.
    #[test]
    fn previews_and_clicks_do_not_disturb_the_song() {
        let song = melody();
        let mut plain = Renderer::new(Arc::new(compile(&song, RATE)));
        plain.play_from(0);
        let mut rig = Rig::new(&song);
        rig.send(Command::PlayFrom(0));
        rig.send(Command::SetMetronome(false));
        for _ in 0..200 {
            let (mut l, mut r) = ([0.0; N], [0.0; N]);
            plain.process(&mut l, &mut r);
            assert_eq!(rig.period(), l.to_vec());
        }
    }
}
