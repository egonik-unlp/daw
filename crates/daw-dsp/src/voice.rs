//! One synth voice: 64 sine partials and noise, through a filter, with envelopes and an LFO.
//!
//! Vectorization happens across partials within a sample and never across time, so a buffer can be
//! split anywhere without changing the output.

use std::f32::consts::{PI, TAU};

use crate::controls::SynthControls;

pub const PARTIALS: usize = 64;
const LANES: usize = 8;
const BLOCKS: usize = PARTIALS / LANES;
const _: () = assert!(PARTIALS == LANES * BLOCKS);

/// Below this a released voice has faded to silence.
const SILENCE: f32 = 1e-4;
/// Partials fade out between this fraction of the rate and Nyquist, so vibrato can't pop them.
const NYQUIST_FADE_START: f32 = 0.45;
const NYQUIST: f32 = 0.5;
/// A stolen voice fades out with this time constant.
const STOLEN_FADE_SECONDS: f32 = 0.001;
const MAX_CUTOFF_FRACTION: f32 = 0.49;
const MIN_CUTOFF_HZ: f32 = 10.0;

type Lanes = [[f32; LANES]; BLOCKS];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    Attack,
    /// Falling towards the held loudness, and then staying there.
    Decay,
    Release,
    /// Being stolen: a very quick fade, ignoring the sound's own release.
    Stolen,
}

/// What a voice needs to know to start.
#[derive(Debug, Clone, Copy)]
pub struct VoiceStart {
    pub note_id: u64,
    pub pitch: f32,
    pub strength: f32,
    /// Offset from the note's pitch, for unison.
    pub detune_cents: f32,
    /// Position from −1 (left) to 1 (right).
    pub pan: f32,
    pub seed: u32,
    pub age: u64,
    pub frame: u64,
}

#[derive(Clone)]
pub struct Voice {
    sin: Lanes,
    cos: Lanes,
    /// `sin(angle)` per frame of each partial.
    turn_sin: Lanes,
    /// `cos(angle) − 1`, which stays precise for the very small angles of low partials.
    turn_cos_minus_1: Lanes,
    amp: Lanes,
    blocks: usize,

    stage: Stage,
    pub note_id: u64,
    pub age: u64,
    pitch: f32,
    strength: f32,
    detune_cents: f32,

    env: f32,
    gain: f32,
    gain_target: f32,
    pan_left: f32,
    pan_right: f32,

    filter_env: f32,
    filter_stage: Stage,
    lfo_phase: f32,
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,

    noise_state: u32,
    noise_gain: f32,
    stolen_coefficient: f32,

    last_frame: u64,
    last_frequency: f32,
    last_gains_version: u64,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            sin: [[0.0; LANES]; BLOCKS],
            cos: [[1.0; LANES]; BLOCKS],
            turn_sin: [[0.0; LANES]; BLOCKS],
            turn_cos_minus_1: [[0.0; LANES]; BLOCKS],
            amp: [[0.0; LANES]; BLOCKS],
            blocks: 0,
            stage: Stage::Idle,
            note_id: 0,
            age: 0,
            pitch: 0.0,
            strength: 0.0,
            detune_cents: 0.0,
            env: 0.0,
            gain: 0.0,
            gain_target: 0.0,
            pan_left: 1.0,
            pan_right: 1.0,
            filter_env: 0.0,
            filter_stage: Stage::Idle,
            lfo_phase: 0.0,
            ic1: 0.0,
            ic2: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            noise_state: 1,
            noise_gain: 0.0,
            stolen_coefficient: 0.0,
            last_frame: 0,
            last_frequency: 0.0,
            last_gains_version: 0,
        }
    }
}

/// `sin(x)` for `x` in 0 to π/2. A plain polynomial, so a whole lane of partials vectorizes.
#[inline(always)]
fn sin_quarter(x: f32) -> f32 {
    let x2 = x * x;
    x * (1.0 + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 / 362_880.0))))
}

fn lfo_value(phase: f32, shape: u8) -> f32 {
    match shape {
        0 => (phase * TAU).sin(),
        1 => 1.0 - 4.0 * (phase - 0.5).abs(),
        _ if phase < 0.5 => 1.0,
        _ => -1.0,
    }
}

impl Voice {
    pub fn is_idle(&self) -> bool {
        self.stage == Stage::Idle
    }

    /// Sounding and not on its way out: this is what counts against the track's limit of notes.
    pub fn is_counted(&self) -> bool {
        !matches!(self.stage, Stage::Idle | Stage::Stolen)
    }

    pub fn is_released(&self) -> bool {
        self.stage == Stage::Release
    }

    pub fn is_stolen(&self) -> bool {
        self.stage == Stage::Stolen
    }

    pub fn running_partials(&self) -> usize {
        self.blocks * LANES
    }

    pub fn loudness(&self) -> f32 {
        self.env
    }

    pub fn start(&mut self, start: VoiceStart, c: &SynthControls) {
        self.sin = [[0.0; LANES]; BLOCKS];
        self.cos = [[1.0; LANES]; BLOCKS];
        self.stage = Stage::Attack;
        self.note_id = start.note_id;
        self.age = start.age;
        self.pitch = start.pitch;
        self.strength = start.strength;
        self.detune_cents = start.detune_cents;
        self.env = 0.0;
        self.filter_env = 0.0;
        self.filter_stage = Stage::Attack;
        self.lfo_phase = 0.0;
        self.ic1 = 0.0;
        self.ic2 = 0.0;
        self.noise_state = start.seed | 1;
        // Equal loudness across the stereo image, with the centre at unity on both sides.
        let angle = (start.pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
        self.pan_left = angle.cos() * std::f32::consts::SQRT_2;
        self.pan_right = angle.sin() * std::f32::consts::SQRT_2;
        self.stolen_coefficient = (-1.0 / (STOLEN_FADE_SECONDS * c.rate)).exp();
        self.last_frame = start.frame;
        self.last_frequency = 0.0;
        self.control(start.frame, c);
        self.gain = self.gain_target;
    }

    pub fn release(&mut self) {
        if !matches!(self.stage, Stage::Idle | Stage::Stolen) {
            self.stage = Stage::Release;
            self.filter_stage = Stage::Release;
        }
    }

    /// Fades out almost at once, to free the voice for another note without a click.
    pub fn steal(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Stolen;
        }
    }

    /// Silences the voice at once. For a reset, not for use while it can be heard.
    pub fn stop_now(&mut self) {
        self.stage = Stage::Idle;
        self.env = 0.0;
    }

    fn advance_filter_env(&mut self, frames: u32, c: &SynthControls) {
        if frames == 0 {
            return;
        }
        match self.filter_stage {
            Stage::Attack => {
                self.filter_env += c.filter_attack_per_frame * frames as f32;
                if self.filter_env >= 1.0 {
                    self.filter_env = 1.0;
                    self.filter_stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let k = c.filter_decay.powi(frames as i32);
                self.filter_env = c.filter_sustain + (self.filter_env - c.filter_sustain) * k;
            }
            Stage::Release => self.filter_env *= c.filter_release.powi(frames as i32),
            Stage::Idle | Stage::Stolen => {}
        }
    }

    /// Says the clock has jumped to `frame`, as a tempo change does, without any time passing.
    pub fn rebase(&mut self, frame: u64) {
        self.last_frame = frame;
    }

    /// Everything that changes at control rate. Called on control ticks, and when the voice starts.
    pub fn control(&mut self, frame: u64, c: &SynthControls) {
        if self.stage == Stage::Idle {
            return;
        }
        let frames = (frame - self.last_frame) as u32;
        self.last_frame = frame;
        self.advance_filter_env(frames, c);

        self.lfo_phase = (self.lfo_phase + c.lfo_per_frame * frames as f32).fract();
        let lfo = lfo_value(self.lfo_phase, c.lfo_shape);

        let cents = c.fine_cents + self.detune_cents + c.lfo_pitch_cents * lfo;
        let frequency = c.tuning_a4_hz * ((self.pitch + cents / 100.0 - 69.0) / 12.0).exp2();
        if frequency != self.last_frequency || c.gains_version != self.last_gains_version {
            self.update_partials(frequency, c);
        }

        self.correct_partial_radius();

        let octaves = c.filter_env_octaves * self.filter_env + c.lfo_filter_octaves * lfo;
        let cutoff = (c.cutoff_hz * octaves.exp2()).clamp(MIN_CUTOFF_HZ, MAX_CUTOFF_FRACTION * c.rate);
        let g = (PI * cutoff / c.rate).tan();
        self.a1 = 1.0 / (1.0 + g * (g + c.filter_k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;

        self.noise_gain = c.noise;
        // Tremolo only ever takes loudness away.
        let tremolo = 1.0 - c.lfo_amp * (0.5 + 0.5 * lfo);
        self.gain_target = self.strength * c.level * tremolo;
    }

    /// Rounding slowly moves each partial off the unit circle. This brings it back, with one step
    /// of Newton's method for the inverse square root, which is plenty for so small an error.
    fn correct_partial_radius(&mut self) {
        for b in 0..self.blocks {
            let (sin, cos) = (&mut self.sin[b], &mut self.cos[b]);
            for j in 0..LANES {
                let scale = (3.0 - (sin[j] * sin[j] + cos[j] * cos[j])) * 0.5;
                sin[j] *= scale;
                cos[j] *= scale;
            }
        }
    }

    fn update_partials(&mut self, frequency: f32, c: &SynthControls) {
        self.last_frequency = frequency;
        self.last_gains_version = c.gains_version;
        let turn = frequency / c.rate;
        let fade_width = NYQUIST - NYQUIST_FADE_START;
        let half_angle = PI * turn;
        let mut audible_blocks = 0;
        for block in 0..BLOCKS {
            let mut any_audible = false;
            for lane in 0..LANES {
                let n = (block * LANES + lane + 1) as f32;
                let fraction = turn * n;
                let fade = ((NYQUIST - fraction) / fade_width).clamp(0.0, 1.0);
                let x = (half_angle * n).min(PI / 2.0);
                // From half the angle, so nothing gets imprecise as the angle gets small.
                let half_sin = sin_quarter(x);
                let half_cos = (1.0 - half_sin * half_sin).max(0.0).sqrt();
                // A partial past Nyquist stands still until vibrato brings it back into range.
                let moving = if fade > 0.0 { 1.0 } else { 0.0 };
                self.turn_sin[block][lane] = moving * 2.0 * half_sin * half_cos;
                self.turn_cos_minus_1[block][lane] = moving * -2.0 * half_sin * half_sin;
                self.amp[block][lane] = c.gains[block * LANES + lane] * fade;
                any_audible |= fade > 0.0;
            }
            if any_audible {
                audible_blocks = block + 1;
            }
        }
        self.blocks = audible_blocks;
    }

    /// Adds this voice into the two buffers, which must be the same length.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32], c: &SynthControls) {
        if self.stage == Stage::Idle {
            return;
        }
        let blocks = self.blocks;
        for (out_l, out_r) in left.iter_mut().zip(right.iter_mut()) {
            let mut lanes = [0.0f32; LANES];
            for b in 0..blocks {
                let (sin, cos) = (&mut self.sin[b], &mut self.cos[b]);
                let (turn_s, turn_c, amp) = (&self.turn_sin[b], &self.turn_cos_minus_1[b], &self.amp[b]);
                for j in 0..LANES {
                    // A true rotation: the radius doesn't depend on the angle, so changing pitch
                    // can't pump a partial's amplitude the way simpler recurrences can.
                    let (s, co) = (sin[j], cos[j]);
                    sin[j] = s + s * turn_c[j] + co * turn_s[j];
                    cos[j] = co + co * turn_c[j] - s * turn_s[j];
                    lanes[j] += sin[j] * amp[j];
                }
            }
            let tone: f32 = lanes.iter().sum();

            self.noise_state ^= self.noise_state << 13;
            self.noise_state ^= self.noise_state >> 17;
            self.noise_state ^= self.noise_state << 5;
            let noise = self.noise_state as i32 as f32 / i32::MAX as f32;
            let input = tone + noise * self.noise_gain;

            let v3 = input - self.ic2;
            let v1 = self.a1 * self.ic1 + self.a2 * v3;
            let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
            self.ic1 = 2.0 * v1 - self.ic1;
            self.ic2 = 2.0 * v2 - self.ic2;

            match self.stage {
                Stage::Attack => {
                    self.env += c.amp_attack_per_frame;
                    if self.env >= 1.0 {
                        self.env = 1.0;
                        self.stage = Stage::Decay;
                    }
                }
                Stage::Decay => {
                    self.env = c.amp_sustain + (self.env - c.amp_sustain) * c.amp_decay;
                }
                Stage::Release => self.env *= c.amp_release,
                Stage::Stolen => self.env *= self.stolen_coefficient,
                Stage::Idle => {}
            }
            self.gain += (self.gain_target - self.gain) * c.gain_smoothing;

            let out = v2 * self.env * self.gain;
            *out_l += out * self.pan_left;
            *out_r += out * self.pan_right;

            let fading = matches!(self.stage, Stage::Release | Stage::Stolen);
            if fading && self.env < SILENCE {
                self.stage = Stage::Idle;
                self.env = 0.0;
                return;
            }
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

    fn controls_with(edit: impl FnOnce(&mut ParamValues)) -> SynthControls {
        let mut values = ParamValues::default();
        edit(&mut values);
        SynthControls::new(&ParamBlock::new(&values, RATE), RATE, 440.0)
    }

    fn started(pitch: f32, c: &SynthControls) -> Voice {
        let mut v = Voice::default();
        v.start(
            VoiceStart {
                note_id: 1,
                pitch,
                strength: 1.0,
                detune_cents: 0.0,
                pan: 0.0,
                seed: 1234,
                age: 1,
                frame: 0,
            },
            c,
        );
        v
    }

    /// Renders with control ticks on absolute frames, the way the song renderer does.
    fn render(v: &mut Voice, frames: usize, start_frame: u64, c: &SynthControls) -> Vec<f32> {
        let mut out = vec![0.0; frames];
        let mut right = vec![0.0; frames];
        let mut done = 0;
        let mut frame = start_frame;
        while done < frames {
            if frame.is_multiple_of(32) {
                v.control(frame, c);
            }
            let end = (done + 32 - (frame % 32) as usize).min(frames);
            v.render(&mut out[done..end], &mut right[done..end], c);
            frame += (end - done) as u64;
            done = end;
        }
        out
    }

    fn pure_tone() -> SynthControls {
        controls_with(|p| {
            for i in 1..16 {
                p.set(index::H01 + i, 0.0);
            }
        })
    }

    fn crossings_per_second(samples: &[f32]) -> f32 {
        let crossings = samples.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        crossings as f32 * RATE as f32 / samples.len() as f32
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |p, s| p.max(s.abs()))
    }

    #[test]
    fn a_pure_tone_has_the_right_pitch() {
        let c = pure_tone();
        let mut v = started(69.0, &c);
        let out = render(&mut v, RATE as usize, 0, &c);
        let hz = crossings_per_second(&out[RATE as usize / 2..]);
        assert!((hz - 440.0).abs() < 2.1, "{hz} Hz");
    }

    #[test]
    fn pitch_is_correct_for_high_partials_too() {
        // Only the 16th harmonic of a note near 800 Hz, close to where the recurrence is hardest.
        let c = controls_with(|p| {
            for i in 0..15 {
                p.set(index::H01 + i, 0.0);
            }
            p.set(index::H16, 1.0);
            p.set(index::HARMONIC_TILT, -24.0);
        });
        let mut v = started(79.0, &c);
        let f0 = 440.0 * 2f32.powf(10.0 / 12.0);
        let out = render(&mut v, RATE as usize, 0, &c);
        let hz = crossings_per_second(&out[RATE as usize / 2..]);
        // The tilt leaves some energy above, so compare to the strongest component's rate.
        assert!((hz / (f0 * 16.0) - 1.0).abs() < 0.05, "{hz} Hz against {}", f0 * 16.0);
    }

    #[test]
    fn partials_above_nyquist_are_cut() {
        let c = controls_with(|_| {});
        let v = started(100.0, &c);
        let f0 = 440.0 * 2f32.powf(31.0 / 12.0);
        let expected = ((RATE as f32 * 0.5 / f0).ceil() as usize).div_ceil(8);
        assert_eq!(v.blocks, expected);
        for (n, amp) in v.amp.iter().flatten().enumerate() {
            if f0 * (n + 1) as f32 >= RATE as f32 * 0.5 {
                assert_eq!(*amp, 0.0, "partial {}", n + 1);
            }
        }
    }

    #[test]
    fn loudness_does_not_depend_on_how_high_a_partial_is() {
        let c = controls_with(|p| {
            for i in 1..16 {
                p.set(index::H01 + i, 0.0);
            }
            p.set(index::FILTER_CUTOFF, 20000.0);
        });
        let low = {
            let mut v = started(69.0, &c);
            peak(&render(&mut v, 48_000, 0, &c)[24_000..])
        };
        // Note 127 is about 12.5 kHz, within reach of the filter's top end.
        let high = {
            let mut v = started(127.0, &c);
            peak(&render(&mut v, 48_000, 0, &c)[24_000..])
        };
        assert!((low - high).abs() / low < 0.25, "{low} against {high}");
    }

    #[test]
    fn a_long_note_stays_steady() {
        let c = controls_with(|p| p.set(index::AMP_SUSTAIN, 1.0));
        let mut v = started(40.0, &c);
        let out = render(&mut v, 48_000 * 120, 0, &c);
        let early = peak(&out[48_000..96_000]);
        let late = peak(&out[out.len() - 48_000..]);
        assert!(early > 0.05);
        assert!((late / early - 1.0).abs() < 0.01, "{early} became {late}");
    }

    #[test]
    fn the_envelope_shapes_loudness() {
        let c = controls_with(|p| {
            p.set(index::AMP_ATTACK, 0.1);
            p.set(index::AMP_DECAY, 0.1);
            p.set(index::AMP_SUSTAIN, 0.25);
            p.set(index::AMP_RELEASE, 0.1);
        });
        let mut v = started(60.0, &c);
        let attack = render(&mut v, 4_800, 0, &c);
        assert!(peak(&attack[..480]) < peak(&attack[4_320..]) * 0.2, "starts quietly");
        let settled = render(&mut v, 48_000, 4_800, &c);
        assert!(peak(&settled[40_000..]) < peak(&attack[4_320..]) * 0.35, "settles to the hold level");
        v.release();
        assert!(!v.is_idle());
        render(&mut v, 24_000, 52_800, &c);
        assert!(v.is_idle(), "a released note ends");
    }

    #[test]
    fn strength_scales_loudness() {
        let c = controls_with(|_| {});
        let mut loud = started(60.0, &c);
        let mut soft = Voice::default();
        soft.start(
            VoiceStart {
                note_id: 2,
                pitch: 60.0,
                strength: 0.25,
                detune_cents: 0.0,
                pan: 0.0,
                seed: 1234,
                age: 1,
                frame: 0,
            },
            &c,
        );
        let (a, b) = (render(&mut loud, 4_800, 0, &c), render(&mut soft, 4_800, 0, &c));
        assert!((peak(&b) / peak(&a) - 0.25).abs() < 0.01);
    }

    #[test]
    fn a_stolen_voice_is_gone_quickly_and_without_a_jump() {
        let c = controls_with(|p| p.set(index::AMP_RELEASE, 10.0));
        let mut v = started(60.0, &c);
        let before = render(&mut v, 4_800, 0, &c);
        v.steal();
        let after = render(&mut v, 960, 4_800, &c);
        assert!(v.is_idle(), "gone within 20 ms");
        let jump = (after[0] - before[before.len() - 1]).abs();
        assert!(jump < peak(&before) * 0.2, "jump of {jump}");
    }

    #[test]
    fn a_lower_cutoff_removes_upper_harmonics() {
        let open = controls_with(|_| {});
        let closed = controls_with(|p| p.set(index::FILTER_CUTOFF, 200.0));
        let energy_of_change = |c: &SynthControls| {
            let mut v = started(45.0, c);
            let out = render(&mut v, 24_000, 0, c);
            out.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>()
        };
        assert!(energy_of_change(&closed) < energy_of_change(&open) * 0.1);
    }

    #[test]
    fn noise_is_the_same_for_the_same_seed() {
        let c = controls_with(|p| p.set(index::NOISE_LEVEL, 1.0));
        let (mut a, mut b) = (started(60.0, &c), started(60.0, &c));
        assert_eq!(render(&mut a, 4_800, 0, &c), render(&mut b, 4_800, 0, &c));
    }

    #[test]
    fn splitting_a_buffer_changes_nothing() {
        let c = controls_with(|p| {
            p.set(index::NOISE_LEVEL, 0.5);
            p.set(index::LFO_PITCH, 50.0);
            p.set(index::LFO_FILTER, 1.0);
            p.set(index::LFO_AMP, 0.5);
            p.set(index::FILTER_ENV_AMOUNT, 3.0);
            p.set(index::FILTER_CUTOFF, 500.0);
        });
        let mut whole = started(50.0, &c);
        let expected = render(&mut whole, 4_096, 0, &c);

        let mut split = started(50.0, &c);
        let mut out = Vec::new();
        let mut frame = 0;
        for len in [1usize, 7, 100, 33, 512, 3, 1000, 2440] {
            out.extend(render(&mut split, len, frame, &c));
            frame += len as u64;
        }
        assert_eq!(out, expected);
    }

    #[test]
    fn partials_past_nyquist_stay_finite_for_any_pitch() {
        let c = controls_with(|p| p.set(index::LFO_PITCH, 200.0));
        for pitch in 0..=127 {
            let mut v = started(pitch as f32, &c);
            let out = render(&mut v, 48_000, 0, &c);
            assert!(out.iter().all(|s| s.is_finite()), "note {pitch}");
            assert!(peak(&out) > 0.0, "note {pitch} is silent");
        }
    }

    /// Near Nyquist, under fast deep vibrato: what overflowed the earlier recurrence.
    #[test]
    fn partials_keep_their_size_under_extreme_vibrato() {
        let c = controls_with(|p| {
            p.set(index::LFO_PITCH, 200.0);
            p.set(index::LFO_RATE, 30.0);
            p.set(index::LFO_SHAPE, 2.0);
        });
        let mut v = started(84.0, &c);
        render(&mut v, 48_000 * 60, 0, &c);
        for (s, co) in v.sin.iter().flatten().zip(v.cos.iter().flatten()) {
            let radius = (s * s + co * co).sqrt();
            assert!((radius - 1.0).abs() < 1e-3, "radius {radius}");
        }
    }

    #[test]
    fn the_polynomial_sine_is_accurate_enough() {
        for i in 0..=1000 {
            let x = i as f32 / 1000.0 * PI / 2.0;
            assert!((sin_quarter(x) - x.sin()).abs() < 1e-5, "at {x}");
        }
    }
}
