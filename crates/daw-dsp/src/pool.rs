//! A track's voices: which ones sound, which one a new note takes, and which one it steals.

use crate::controls::SynthControls;
use crate::voice::{Voice, VoiceStart};

/// Notes per track, with each unison copy counting as one.
pub const MAX_VOICES: usize = 8;
/// Room for stolen voices to finish fading while new ones start. Unison can steal three at once.
const FADING_SPARES: usize = 3;
const MAX_UNISON: usize = 3;

#[derive(Debug, Clone, Copy)]
pub struct NoteStart {
    pub note_id: u64,
    pub pitch: f32,
    pub strength: f32,
    pub seed: u32,
    pub frame: u64,
}

pub struct VoicePool {
    voices: Box<[Voice; MAX_VOICES + FADING_SPARES]>,
    next_age: u64,
}

impl Default for VoicePool {
    fn default() -> Self {
        Self {
            voices: Box::new(std::array::from_fn(|_| Voice::default())),
            next_age: 0,
        }
    }
}

impl VoicePool {
    pub fn counted(&self) -> usize {
        self.voices.iter().filter(|v| v.is_counted()).count()
    }

    /// Voices sounding, and the partials they're running.
    pub fn load(&self) -> (usize, usize) {
        let sounding = self.voices.iter().filter(|v| !v.is_idle());
        sounding.fold((0, 0), |(voices, partials), v| (voices + 1, partials + v.running_partials()))
    }

    pub fn all_idle(&self) -> bool {
        self.voices.iter().all(Voice::is_idle)
    }

    /// Oldest released first, then the oldest of all.
    fn steal_one(&mut self) {
        let victim = self
            .voices
            .iter_mut()
            .filter(|v| v.is_counted())
            .min_by_key(|v| (!v.is_released(), v.age));
        if let Some(v) = victim {
            v.steal();
        }
    }

    /// An idle voice, or if none is left, whichever fading voice is quietest.
    fn free_voice(&mut self) -> &mut Voice {
        let index = self.voices.iter().position(Voice::is_idle).unwrap_or_else(|| {
            let mut quietest = 0;
            let mut level = f32::INFINITY;
            for (i, v) in self.voices.iter().enumerate() {
                if v.is_stolen() && v.loudness() < level {
                    level = v.loudness();
                    quietest = i;
                }
            }
            quietest
        });
        &mut self.voices[index]
    }

    /// Starts a note, as `c.unison_count` voices.
    pub fn note_on(&mut self, note: NoteStart, c: &SynthControls) {
        let count = c.unison_count.clamp(1, MAX_UNISON);
        while self.counted() + count > MAX_VOICES {
            self.steal_one();
        }
        for i in 0..count {
            // Evenly placed from −1 to 1, or in the centre for a single voice.
            let place = if count == 1 {
                0.0
            } else {
                2.0 * i as f32 / (count - 1) as f32 - 1.0
            };
            self.next_age += 1;
            let start = VoiceStart {
                note_id: note.note_id,
                pitch: note.pitch,
                strength: note.strength,
                detune_cents: place * c.unison_detune_cents,
                pan: place * c.unison_spread,
                // Each copy gets its own noise, the same on every render.
                seed: note.seed.wrapping_add((i as u32).wrapping_mul(0x9E37_79B9)),
                age: self.next_age,
                frame: note.frame,
            };
            self.free_voice().start(start, c);
        }
    }

    pub fn note_off(&mut self, note_id: u64) {
        for v in self.voices.iter_mut() {
            if !v.is_idle() && v.note_id == note_id {
                v.release();
            }
        }
    }

    pub fn release_all(&mut self) {
        for v in self.voices.iter_mut() {
            v.release();
        }
    }

    /// Releases every note for which `still_sounding` says no.
    pub fn release_unless(&mut self, mut still_sounding: impl FnMut(u64) -> bool) {
        for v in self.voices.iter_mut() {
            if v.is_counted() && !v.is_released() && !still_sounding(v.note_id) {
                v.release();
            }
        }
    }

    pub fn steal_all(&mut self) {
        for v in self.voices.iter_mut() {
            v.steal();
        }
    }

    pub fn stop_now(&mut self) {
        for v in self.voices.iter_mut() {
            v.stop_now();
        }
        self.next_age = 0;
    }

    pub fn rebase(&mut self, frame: u64) {
        for v in self.voices.iter_mut() {
            v.rebase(frame);
        }
    }

    pub fn control(&mut self, frame: u64, c: &SynthControls) {
        for v in self.voices.iter_mut() {
            v.control(frame, c);
        }
    }

    pub fn render(&mut self, left: &mut [f32], right: &mut [f32], c: &SynthControls) {
        for v in self.voices.iter_mut() {
            v.render(left, right, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use daw_model::ParamValues;
    use daw_model::registry::index;

    use super::*;
    use crate::controls::ParamBlock;

    const RATE: u32 = 48_000;

    fn controls(edit: impl FnOnce(&mut ParamValues)) -> SynthControls {
        let mut values = ParamValues::default();
        edit(&mut values);
        SynthControls::new(&ParamBlock::new(&values, RATE), RATE, 440.0)
    }

    fn note(id: u64) -> NoteStart {
        NoteStart { note_id: id, pitch: 60.0 + id as f32, strength: 1.0, seed: id as u32, frame: 0 }
    }

    fn sounding(pool: &VoicePool, id: u64) -> bool {
        pool.voices.iter().any(|v| v.is_counted() && v.note_id == id)
    }

    fn run(pool: &mut VoicePool, frames: usize, c: &SynthControls) {
        let mut l = vec![0.0; frames];
        let mut r = vec![0.0; frames];
        pool.render(&mut l, &mut r, c);
    }

    #[test]
    fn overlapping_notes_both_sound() {
        let c = controls(|_| {});
        let mut pool = VoicePool::default();
        pool.note_on(note(1), &c);
        pool.note_on(note(2), &c);
        assert!(sounding(&pool, 1) && sounding(&pool, 2));
        assert_eq!(pool.counted(), 2);
    }

    #[test]
    fn the_limit_holds_and_the_oldest_goes_first() {
        let c = controls(|_| {});
        let mut pool = VoicePool::default();
        for id in 1..=9 {
            pool.note_on(note(id), &c);
        }
        assert_eq!(pool.counted(), MAX_VOICES);
        assert!(!sounding(&pool, 1), "the oldest was stolen");
        assert!(sounding(&pool, 2) && sounding(&pool, 9));
    }

    #[test]
    fn a_released_note_is_stolen_before_a_held_one() {
        let c = controls(|_| {});
        let mut pool = VoicePool::default();
        for id in 1..=8 {
            pool.note_on(note(id), &c);
        }
        pool.note_off(5);
        pool.note_on(note(9), &c);
        assert!(sounding(&pool, 1), "older, but still held");
        assert!(!sounding(&pool, 5), "released, so taken first");
    }

    #[test]
    fn each_unison_copy_counts_towards_the_limit() {
        let c = controls(|p| p.set(index::UNISON_COUNT, 2.0));
        let mut pool = VoicePool::default();
        pool.note_on(note(1), &c);
        assert_eq!(pool.counted(), 3);
        pool.note_on(note(2), &c);
        pool.note_on(note(3), &c);
        assert_eq!(pool.counted(), MAX_VOICES, "the third note steals to fit");
    }

    #[test]
    fn note_off_releases_every_unison_copy() {
        let c = controls(|p| p.set(index::UNISON_COUNT, 2.0));
        let mut pool = VoicePool::default();
        pool.note_on(note(1), &c);
        pool.note_off(1);
        run(&mut pool, 48_000, &c);
        assert!(pool.all_idle());
    }

    #[test]
    fn unison_spreads_across_the_stereo_image() {
        let c = controls(|p| {
            p.set(index::UNISON_COUNT, 1.0);
            p.set(index::UNISON_SPREAD, 1.0);
            p.set(index::UNISON_DETUNE, 0.0);
        });
        let mut pool = VoicePool::default();
        pool.note_on(note(1), &c);
        let mut l = vec![0.0; 4_800];
        let mut r = vec![0.0; 4_800];
        pool.render(&mut l, &mut r, &c);
        // Two copies hard left and hard right, identical in pitch but with their own noise.
        let (pl, pr) = (l.iter().fold(0f32, |p, s| p.max(s.abs())), r.iter().fold(0f32, |p, s| p.max(s.abs())));
        assert!(pl > 0.0 && (pl - pr).abs() / pl < 0.01, "{pl} against {pr}");
    }

    #[test]
    fn a_single_voice_is_in_the_centre() {
        let c = controls(|_| {});
        let mut pool = VoicePool::default();
        pool.note_on(note(1), &c);
        let mut l = vec![0.0; 4_800];
        let mut r = vec![0.0; 4_800];
        pool.render(&mut l, &mut r, &c);
        for (a, b) in l.iter().zip(&r) {
            assert!((a - b).abs() <= a.abs() * 1e-5 + 1e-6);
        }
    }

    #[test]
    fn stealing_many_voices_at_once_always_finds_room() {
        let c = controls(|p| p.set(index::UNISON_COUNT, 2.0));
        let mut pool = VoicePool::default();
        for id in 1..=20 {
            pool.note_on(note(id), &c);
            assert!(pool.counted() <= MAX_VOICES);
        }
        assert!(sounding(&pool, 20));
    }
}
