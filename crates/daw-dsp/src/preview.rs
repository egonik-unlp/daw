//! Notes heard while writing. A separate bus with its own clock, so a preview works while the song
//! is stopped and can never reach an export.

use daw_model::registry::index;
use daw_model::{DrumSound, TrackKind};

use crate::controls::{CONTROL_PERIOD, ParamBlock, SynthControls};
use crate::denormals::enable_flush_to_zero;
use crate::drums::{DrumControls, DrumKit};
use crate::pool::{NoteStart, VoicePool};

const CHUNK: usize = CONTROL_PERIOD as usize;
/// A preview has no place in the song, so any fixed seed reproduces the same noise.
const PREVIEW_SEED: u32 = 0x5EED_1234;

pub struct PreviewBus {
    pool: VoicePool,
    block: ParamBlock,
    controls: SynthControls,
    drum_controls: DrumControls,
    kit: DrumKit,
    clock: u64,
    next_id: u64,
    left: [f32; CHUNK],
    right: [f32; CHUNK],
}

impl PreviewBus {
    /// Off the audio thread.
    pub fn new(block: ParamBlock, rate: u32, tuning_a4_hz: f32) -> Self {
        let controls = SynthControls::new(&block, rate, tuning_a4_hz);
        let drum_controls = DrumControls::new(&block, rate);
        Self {
            pool: VoicePool::default(),
            block,
            controls,
            drum_controls,
            kit: DrumKit::default(),
            clock: 0,
            next_id: 0,
            left: [0.0; CHUNK],
            right: [0.0; CHUNK],
        }
    }

    /// Plays a drum hit through this sound. It rings for its own length, so there's nothing to end.
    pub fn hit(&mut self, drum: DrumSound, strength: f32, sound: &ParamBlock) {
        self.block.clone_from(sound);
        self.drum_controls.update(&self.block);
        self.kit.hit(drum, strength, PREVIEW_SEED);
    }

    /// Hears a note the way this kind of track would play it, and says how to end it.
    pub fn play(&mut self, kind: TrackKind, pitch: u8, strength: f32, sound: &ParamBlock) -> u64 {
        match kind {
            TrackKind::Instrument => self.note_on(pitch as f32, strength, sound),
            TrackKind::Drums => {
                if let Some(drum) = DrumSound::from_pitch(pitch) {
                    self.hit(drum, strength, sound);
                }
                0
            }
        }
    }

    /// Starts a note through this sound, and says how to end it. `sound` is typically the track's.
    pub fn note_on(&mut self, pitch: f32, strength: f32, sound: &ParamBlock) -> u64 {
        self.block.clone_from(sound);
        self.controls.update(&self.block);
        self.next_id += 1;
        let note = NoteStart {
            note_id: self.next_id,
            pitch,
            strength,
            seed: PREVIEW_SEED,
            frame: self.clock,
        };
        self.pool.note_on(note, &self.controls);
        self.next_id
    }

    pub fn note_off(&mut self, note_id: u64) {
        self.pool.note_off(note_id);
    }

    pub fn is_silent(&self) -> bool {
        self.pool.all_idle() && self.kit.is_silent()
    }

    /// Adds the previews to two buffers of the same length.
    pub fn add_to(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        if self.is_silent() {
            // Nothing to hear, so nothing needs to stay in step with the clock.
            self.clock += out_l.len() as u64;
            return;
        }
        enable_flush_to_zero();
        let len = out_l.len();
        let level = 10f32.powf(self.block.value(index::TRACK_LEVEL) / 20.0);
        let mut done = 0;
        while done < len {
            if self.clock.is_multiple_of(CONTROL_PERIOD) {
                self.pool.control(self.clock, &self.controls);
            }
            let to_tick = (CONTROL_PERIOD - self.clock % CONTROL_PERIOD) as usize;
            let chunk = to_tick.min(len - done);
            self.left[..chunk].fill(0.0);
            self.right[..chunk].fill(0.0);
            self.pool.render(&mut self.left[..chunk], &mut self.right[..chunk], &self.controls);
            self.kit.render(&mut self.left[..chunk], &mut self.right[..chunk], &self.drum_controls);
            for i in 0..chunk {
                out_l[done + i] += self.left[i] * level;
                out_r[done + i] += self.right[i] * level;
            }
            done += chunk;
            self.clock += chunk as u64;
        }
    }
}

#[cfg(test)]
mod tests {
    use daw_model::ParamValues;

    use super::*;

    const RATE: u32 = 48_000;

    fn sound(edit: impl FnOnce(&mut ParamValues)) -> ParamBlock {
        let mut values = ParamValues::default();
        edit(&mut values);
        ParamBlock::new(&values, RATE)
    }

    fn bus() -> PreviewBus {
        PreviewBus::new(sound(|_| {}), RATE, 440.0)
    }

    fn run(bus: &mut PreviewBus, frames: usize) -> Vec<f32> {
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        bus.add_to(&mut l, &mut r);
        l
    }

    fn peak(s: &[f32]) -> f32 {
        s.iter().fold(0.0, |p, v| p.max(v.abs()))
    }

    #[test]
    fn a_note_sounds_from_the_first_frame_of_the_next_buffer() {
        let mut b = bus();
        run(&mut b, 100);
        b.note_on(60.0, 0.8, &sound(|_| {}));
        let out = run(&mut b, 256);
        assert!(out[1] != 0.0, "starts at once, without waiting for a control tick");
    }

    #[test]
    fn it_adds_to_what_is_already_there() {
        let mut b = bus();
        let (mut l, mut r) = (vec![0.5; 256], vec![0.5; 256]);
        b.add_to(&mut l, &mut r);
        assert_eq!(l, vec![0.5; 256], "silent while no note is on");
    }

    #[test]
    fn a_note_ends_after_its_release() {
        let mut b = bus();
        let id = b.note_on(60.0, 0.8, &sound(|_| {}));
        run(&mut b, 4_800);
        assert!(!b.is_silent());
        b.note_off(id);
        run(&mut b, 48_000);
        assert!(b.is_silent());
    }

    #[test]
    fn a_note_uses_the_sound_it_was_given() {
        let plain = sound(|_| {});
        let quiet = sound(|p| p.set(index::SYNTH_LEVEL, 0.025));
        let (mut a, mut b) = (bus(), bus());
        a.note_on(60.0, 0.8, &plain);
        b.note_on(60.0, 0.8, &quiet);
        let (la, lb) = (run(&mut a, 4_800), run(&mut b, 4_800));
        assert!((peak(&lb) / peak(&la) - 0.1).abs() < 0.01);
    }

    #[test]
    fn a_drum_hit_sounds_through_its_track_and_ends_by_itself() {
        let mut b = bus();
        let id = b.play(TrackKind::Drums, DrumSound::Snare.pitch(), 0.8, &sound(|_| {}));
        assert_eq!(id, 0);
        assert!(peak(&run(&mut b, 480)) > 0.0);
        run(&mut b, 96_000);
        assert!(b.is_silent());

        let mut silent = bus();
        silent.play(TrackKind::Drums, DrumSound::Snare.pitch(), 0.8, &sound(|p| p.set(index::SNARE_LEVEL, 0.0)));
        assert_eq!(peak(&run(&mut silent, 480)), 0.0, "the track's own setting applies");
    }

    #[test]
    fn it_follows_the_track_level() {
        let plain = sound(|_| {});
        let down = sound(|p| p.set(index::TRACK_LEVEL, -20.0));
        let (mut a, mut b) = (bus(), bus());
        a.note_on(60.0, 0.8, &plain);
        b.note_on(60.0, 0.8, &down);
        let (la, lb) = (run(&mut a, 4_800), run(&mut b, 4_800));
        assert!((peak(&lb) / peak(&la) - 0.1).abs() < 0.01);
    }
}
