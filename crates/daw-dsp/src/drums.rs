//! Synthesized drums: no samples involved. A kick is a sine with a falling pitch and a click, a snare
//! two tones and filtered noise, and hats six detuned squares and high-passed noise.
//!
//! Like everything here, a voice advances one sample at a time with settings read on control ticks,
//! so a buffer can be split anywhere. A hit has no note-off: it rings for its length.

use std::f32::consts::TAU;

use daw_model::DrumSound;

use crate::controls::ParamBlock;

const SOUNDS: usize = DrumSound::ALL.len();
/// A hit landing on its own tail fades the old one, so each sound needs a little room to overlap.
const VOICES_PER_SOUND: usize = 3;
const VOICES: usize = SOUNDS * VOICES_PER_SOUND;
/// About −80 dB. A voice this quiet stops.
const SILENCE: f32 = 1e-4;
/// How quickly a hit is cut, whether by a closed hat, its own next hit, or a deleted track.
const CHOKE_SECONDS: f32 = 0.005;
/// Time constants to reach about −60 dB, which is what a sound's length means.
const TIME_CONSTANTS_PER_LENGTH: f32 = 6.9078;

const KICK_SWEEP_SECONDS: f32 = 0.03;
const KICK_CLICK_SECONDS: f32 = 0.002;
const SNARE_UPPER_TONE: f32 = 1.78;
/// The ratios of the six hat oscillators, spaced so they share no simple harmonics.
const HAT_RATIOS: [f32; 6] = [1.0, 1.483, 1.800, 2.546, 2.630, 3.897];
/// Makes up for what the high-pass removes, so hats sit about 15 dB below a kick at their defaults.
const HAT_GAIN: f32 = 3.0;

fn slot(sound: DrumSound) -> usize {
    match sound {
        DrumSound::Kick => 0,
        DrumSound::Snare => 1,
        DrumSound::ClosedHat => 2,
        DrumSound::OpenHat => 3,
    }
}

fn per_frame(seconds: f32, rate: f32) -> f32 {
    (-TIME_CONSTANTS_PER_LENGTH / (seconds * rate)).exp()
}

/// The coefficient of a one-pole low-pass at this frequency, whose remainder is the high-pass.
fn one_pole(hz: f32, rate: f32) -> f32 {
    1.0 - (-TAU * hz.min(rate * 0.45) / rate).exp()
}

#[derive(Debug, Clone, Copy, Default)]
struct SoundControls {
    hz: f32,
    decay: f32,
    /// Falls faster than `decay`: a snare's tones, which fade before its noise.
    body_decay: f32,
    tone: f32,
    level: f32,
    high_pass: f32,
}

/// Settings as the drum voices use them, recomputed only when a setting has changed.
#[derive(Debug, Clone)]
pub struct DrumControls {
    rate: f32,
    sounds: [SoundControls; SOUNDS],
    sweep_decay: f32,
    click_decay: f32,
    choke_per_frame: f32,
}

impl DrumControls {
    pub fn new(block: &ParamBlock, rate: u32) -> Self {
        let rate = rate as f32;
        let mut controls = Self {
            rate,
            sounds: [SoundControls::default(); SOUNDS],
            sweep_decay: per_frame(KICK_SWEEP_SECONDS, rate),
            click_decay: per_frame(KICK_CLICK_SECONDS, rate),
            choke_per_frame: 1.0 / (CHOKE_SECONDS * rate),
        };
        controls.update(block);
        controls
    }

    pub fn update(&mut self, block: &ParamBlock) {
        let rate = self.rate;
        for sound in DrumSound::ALL {
            let first = sound.first_param();
            let (hz, length, tone, level) = (
                block.value(first),
                block.value(first + 1),
                block.value(first + 2),
                block.value(first + 3),
            );
            let high_pass_hz = match sound {
                DrumSound::Kick => 1000.0,
                DrumSound::Snare => 1000.0 + 5000.0 * tone,
                DrumSound::ClosedHat | DrumSound::OpenHat => 5000.0 + 6000.0 * tone,
            };
            self.sounds[slot(sound)] = SoundControls {
                hz,
                decay: per_frame(length, rate),
                body_decay: per_frame(length * 0.5, rate),
                tone,
                level,
                high_pass: one_pole(high_pass_hz, rate),
            };
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct DrumVoice {
    sound: DrumSound,
    active: bool,
    strength: f32,
    envelope: f32,
    body: f32,
    sweep: f32,
    click: f32,
    phases: [f32; 6],
    noise_state: u32,
    low: [f32; 2],
    /// 1 while ringing freely, then falling to 0 once cut.
    fade: f32,
    choking: bool,
}

impl DrumVoice {
    fn new(sound: DrumSound) -> Self {
        Self {
            sound,
            active: false,
            strength: 0.0,
            envelope: 0.0,
            body: 0.0,
            sweep: 0.0,
            click: 0.0,
            phases: [0.0; 6],
            noise_state: 1,
            low: [0.0; 2],
            fade: 1.0,
            choking: false,
        }
    }

    fn start(&mut self, strength: f32, seed: u32) {
        *self = Self {
            active: true,
            strength,
            envelope: 1.0,
            body: 1.0,
            sweep: 1.0,
            click: 1.0,
            noise_state: seed | 1,
            ..Self::new(self.sound)
        };
    }

    fn noise(&mut self) -> f32 {
        self.noise_state ^= self.noise_state << 13;
        self.noise_state ^= self.noise_state >> 17;
        self.noise_state ^= self.noise_state << 5;
        self.noise_state as i32 as f32 / 2_147_483_648.0
    }

    fn advance_phase(&mut self, i: usize, hz: f32, rate: f32) -> f32 {
        let phase = self.phases[i];
        self.phases[i] = (phase + hz / rate).fract();
        phase
    }

    fn high_passed(&mut self, input: f32, coefficient: f32, stage: usize) -> f32 {
        self.low[stage] += (input - self.low[stage]) * coefficient;
        input - self.low[stage]
    }

    /// One sample, before level and strength.
    fn next(&mut self, c: &SoundControls, drums: &DrumControls) -> f32 {
        let rate = drums.rate;
        self.envelope *= c.decay;
        self.body *= c.body_decay;
        match self.sound {
            DrumSound::Kick => {
                self.sweep *= drums.sweep_decay;
                self.click *= drums.click_decay;
                // Starts up to a few octaves above its pitch and falls to it almost at once.
                let hz = c.hz * (1.0 + (2.0 + 4.0 * c.tone) * self.sweep);
                let phase = self.advance_phase(0, hz, rate);
                let click = self.noise() * self.click * c.tone * 0.5;
                (TAU * phase).sin() * self.envelope + click
            }
            DrumSound::Snare => {
                let low = (TAU * self.advance_phase(0, c.hz, rate)).sin();
                let high = (TAU * self.advance_phase(1, c.hz * SNARE_UPPER_TONE, rate)).sin();
                let noise = self.noise();
                let noise = self.high_passed(noise, c.high_pass, 0);
                let body = (low + 0.6 * high) * 0.5 * self.body * (1.0 - 0.5 * c.tone);
                body + noise * self.envelope * (0.4 + 0.6 * c.tone)
            }
            DrumSound::ClosedHat | DrumSound::OpenHat => {
                let mut squares = 0.0;
                for (i, ratio) in HAT_RATIOS.into_iter().enumerate() {
                    let phase = self.advance_phase(i, c.hz * ratio, rate);
                    squares += if phase < 0.5 { 1.0 } else { -1.0 };
                }
                let noise = self.noise();
                let mixed = squares / 6.0 * 0.6 + noise * 0.4;
                let once = self.high_passed(mixed, c.high_pass, 0);
                self.high_passed(once, c.high_pass, 1) * self.envelope * HAT_GAIN
            }
        }
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32], drums: &DrumControls) {
        let c = drums.sounds[slot(self.sound)];
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if !self.active {
                return;
            }
            let sample = self.next(&c, drums) * c.level * self.strength * self.fade;
            *l += sample;
            *r += sample;
            if self.choking {
                self.fade -= drums.choke_per_frame;
            }
            if self.fade <= 0.0 || (self.envelope < SILENCE && self.body < SILENCE) {
                self.active = false;
            }
        }
    }

    fn choke(&mut self) {
        self.choking = true;
    }
}

/// A drum track's voices.
#[derive(Debug, Clone)]
pub struct DrumKit {
    voices: [DrumVoice; VOICES],
}

impl Default for DrumKit {
    fn default() -> Self {
        Self {
            voices: std::array::from_fn(|i| DrumVoice::new(DrumSound::ALL[i / VOICES_PER_SOUND])),
        }
    }
}

impl DrumKit {
    /// Starts a hit. Its own earlier hit fades, and a closed hat cuts an open one.
    pub fn hit(&mut self, sound: DrumSound, strength: f32, seed: u32) {
        for v in self.voices.iter_mut().filter(|v| v.active) {
            if v.sound == sound || (sound == DrumSound::ClosedHat && v.sound == DrumSound::OpenHat) {
                v.choke();
            }
        }
        let mine = || 0..VOICES;
        let free = mine().find(|&i| self.voices[i].sound == sound && !self.voices[i].active);
        // With every copy still fading, the one nearest silence is the least missed.
        let index = free.unwrap_or_else(|| {
            mine()
                .filter(|&i| self.voices[i].sound == sound)
                .min_by(|&a, &b| self.voices[a].fade.total_cmp(&self.voices[b].fade))
                .expect("every sound has voices")
        });
        self.voices[index].start(strength, seed);
    }

    pub fn is_silent(&self) -> bool {
        self.voices.iter().all(|v| !v.active)
    }

    pub fn sounding(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    pub fn choke_all(&mut self) {
        for v in self.voices.iter_mut().filter(|v| v.active) {
            v.choke();
        }
    }

    pub fn stop_now(&mut self) {
        for v in self.voices.iter_mut() {
            v.active = false;
        }
    }

    pub fn render(&mut self, left: &mut [f32], right: &mut [f32], c: &DrumControls) {
        for v in self.voices.iter_mut().filter(|v| v.active) {
            v.render(left, right, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use daw_model::ParamValues;
    use daw_model::registry::index;

    use super::*;

    const RATE: u32 = 48_000;

    fn controls(edit: impl FnOnce(&mut ParamValues)) -> DrumControls {
        let mut values = ParamValues::default();
        edit(&mut values);
        DrumControls::new(&ParamBlock::new(&values, RATE), RATE)
    }

    fn run(kit: &mut DrumKit, c: &DrumControls, frames: usize) -> Vec<f32> {
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        kit.render(&mut l, &mut r, c);
        assert_eq!(l, r, "drums sit in the centre");
        l
    }

    fn hit(sound: DrumSound, c: &DrumControls, frames: usize) -> Vec<f32> {
        let mut kit = DrumKit::default();
        kit.hit(sound, 1.0, 1234);
        run(&mut kit, c, frames)
    }

    fn peak(s: &[f32]) -> f32 {
        s.iter().fold(0.0, |p, v| p.max(v.abs()))
    }

    /// How long until the sound stays below 1% of its peak.
    fn ring_time(s: &[f32]) -> usize {
        let quiet = peak(s) * 0.01;
        s.iter().rposition(|v| v.abs() > quiet).unwrap_or(0)
    }

    #[test]
    fn every_sound_makes_a_finite_sound_and_ends() {
        let c = controls(|_| {});
        for sound in DrumSound::ALL {
            let mut kit = DrumKit::default();
            kit.hit(sound, 1.0, 99);
            let out = run(&mut kit, &c, 96_000);
            assert!(peak(&out) > 0.05, "{sound:?} is too quiet: {}", peak(&out));
            assert!(peak(&out) <= 1.5, "{sound:?} is far too loud: {}", peak(&out));
            assert!(out.iter().all(|v| v.is_finite()));
            assert!(kit.is_silent(), "{sound:?} never ended");
        }
    }

    #[test]
    fn the_length_setting_changes_how_long_it_rings() {
        let settings = [
            (DrumSound::Kick, index::KICK_LENGTH, 0.1, 1.0),
            (DrumSound::Snare, index::SNARE_LENGTH, 0.06, 0.6),
            (DrumSound::ClosedHat, index::CLOSED_HAT_LENGTH, 0.02, 0.2),
            (DrumSound::OpenHat, index::OPEN_HAT_LENGTH, 0.1, 1.0),
        ];
        for (sound, setting, short, long) in settings {
            let short_hit = hit(sound, &controls(|v| v.set(setting, short)), 96_000);
            let long_hit = hit(sound, &controls(|v| v.set(setting, long)), 96_000);
            assert!(
                ring_time(&long_hit) > ring_time(&short_hit) * 2,
                "{sound:?}: {} against {}",
                ring_time(&long_hit),
                ring_time(&short_hit)
            );
        }
    }

    /// Counts rising zero crossings after the first part, where the pitch has settled.
    fn crossings(s: &[f32]) -> usize {
        s.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    }

    #[test]
    fn the_kick_falls_to_its_pitch() {
        let c = controls(|v| {
            v.set(index::KICK_PITCH, 100.0);
            v.set(index::KICK_LENGTH, 2.0);
            v.set(index::KICK_TONE, 0.0);
        });
        let out = hit(DrumSound::Kick, &c, 48_000);
        let settled = crossings(&out[24_000..48_000]);
        assert!((49..=51).contains(&settled), "half a second at 100 Hz: {settled}");
        let start = crossings(&out[..480]);
        assert!(start >= 2, "much higher at the very start: {start} in 10 ms");
    }

    #[test]
    fn tone_changes_each_sound() {
        let settings = [
            (DrumSound::Kick, index::KICK_TONE),
            (DrumSound::Snare, index::SNARE_TONE),
            (DrumSound::ClosedHat, index::CLOSED_HAT_TONE),
            (DrumSound::OpenHat, index::OPEN_HAT_TONE),
        ];
        for (sound, setting) in settings {
            let dull = hit(sound, &controls(|v| v.set(setting, 0.0)), 4_800);
            let bright = hit(sound, &controls(|v| v.set(setting, 1.0)), 4_800);
            assert_ne!(dull, bright, "{sound:?}");
        }
    }

    #[test]
    fn level_and_strength_scale_a_hit() {
        let plain = controls(|_| {});
        let half = controls(|v| v.set(index::SNARE_LEVEL, 0.35));
        let full = hit(DrumSound::Snare, &plain, 4_800);
        let quiet = hit(DrumSound::Snare, &half, 4_800);
        assert!((peak(&quiet) / peak(&full) - 0.5).abs() < 0.01);

        let mut kit = DrumKit::default();
        kit.hit(DrumSound::Snare, 0.5, 1234);
        let soft = run(&mut kit, &plain, 4_800);
        assert!((peak(&soft) / peak(&full) - 0.5).abs() < 0.01);
    }

    #[test]
    fn a_closed_hat_cuts_an_open_hat_quickly_and_without_a_click() {
        let c = controls(|v| {
            v.set(index::OPEN_HAT_LENGTH, 2.0);
            v.set(index::CLOSED_HAT_LEVEL, 0.0);
        });
        let mut kit = DrumKit::default();
        kit.hit(DrumSound::OpenHat, 1.0, 5);
        let before = run(&mut kit, &c, 4_800);
        assert_eq!(kit.sounding(), 1);

        let mut ringing = kit.clone();
        kit.hit(DrumSound::ClosedHat, 1.0, 6);
        let cut = run(&mut kit, &c, 240);
        let free = run(&mut ringing, &c, 240);
        for (i, (a, b)) in cut.iter().zip(&free).enumerate() {
            let fade = 1.0 - i as f32 / 240.0;
            assert!((a - b * fade).abs() < 1e-5, "a straight fade, so no jump: frame {i}");
        }
        assert!(peak(&before) > 0.0);
        run(&mut kit, &c, 2);
        assert_eq!(peak(&run(&mut kit, &c, 480)), 0.0, "gone within 5 ms");
    }

    #[test]
    fn an_open_hat_does_not_cut_a_closed_one() {
        let c = controls(|_| {});
        let mut kit = DrumKit::default();
        kit.hit(DrumSound::ClosedHat, 1.0, 5);
        let mut alone = kit.clone();
        kit.hit(DrumSound::OpenHat, 0.0, 6);
        assert_eq!(run(&mut kit, &c, 480), run(&mut alone, &c, 480));
    }

    #[test]
    fn hits_are_the_same_every_time_and_depend_on_their_seed() {
        let c = controls(|_| {});
        let a = hit(DrumSound::Snare, &c, 4_800);
        assert_eq!(a, hit(DrumSound::Snare, &c, 4_800));
        let mut other = DrumKit::default();
        other.hit(DrumSound::Snare, 1.0, 4321);
        assert_ne!(a, run(&mut other, &c, 4_800));
    }

    #[test]
    fn rapid_hits_always_find_room() {
        let c = controls(|_| {});
        let mut kit = DrumKit::default();
        for i in 0..50 {
            kit.hit(DrumSound::Kick, 1.0, i);
            run(&mut kit, &c, 3);
        }
        assert!(kit.sounding() <= VOICES_PER_SOUND);
        assert!(!kit.is_silent());
    }

    #[test]
    fn chunks_make_no_difference() {
        let c = controls(|_| {});
        for sound in DrumSound::ALL {
            let whole = hit(sound, &c, 4_800);
            let mut kit = DrumKit::default();
            kit.hit(sound, 1.0, 1234);
            let mut pieces = Vec::new();
            for size in [1, 7, 32, 256, 4_504] {
                pieces.extend(run(&mut kit, &c, size));
            }
            assert_eq!(whole, pieces, "{sound:?}");
        }
    }
}
