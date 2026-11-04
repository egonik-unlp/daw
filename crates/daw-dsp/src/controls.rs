//! Turns registry values into what the voices read. Runs on control ticks, which fall on absolute
//! frames, so where a buffer happens to end has no effect on it.

use daw_model::macros;
use daw_model::registry::{PARAM_COUNT, PARAMS, ParamKind, ParamValues, index};

use crate::voice::PARTIALS;

/// Control work happens when `frame % CONTROL_PERIOD == 0`.
pub const CONTROL_PERIOD: u64 = 32;
const SMOOTHING_SECONDS: f32 = 0.005;
const SETTLED: f32 = 1e-5;
/// An exponential segment is treated as finished after this many time constants: about −60 dB.
const TIME_CONSTANTS_PER_DURATION: f32 = 6.9078;
const GAIN_SMOOTHING_SECONDS: f32 = 0.002;

/// One track's settings: what they should be, and where they currently are on the way there.
#[derive(Clone)]
pub struct ParamBlock {
    /// Where each setting is heading, as a control position from 0 to 1.
    target: [f32; PARAM_COUNT],
    position: [f32; PARAM_COUNT],
    /// What each setting really is: where it's got to, with the macros' push on top.
    value: [f32; PARAM_COUNT],
    coefficient: f32,
    settled: bool,
}

impl ParamBlock {
    pub fn new(values: &ParamValues, rate: u32) -> Self {
        let mut target = [0.0; PARAM_COUNT];
        for (i, def) in PARAMS.iter().enumerate() {
            target[i] = def.normalize(values.get(i));
        }
        let ticks_per_second = rate as f32 / CONTROL_PERIOD as f32;
        let mut block = Self {
            target,
            position: target,
            value: [0.0; PARAM_COUNT],
            coefficient: 1.0 - (-1.0 / (SMOOTHING_SECONDS * ticks_per_second)).exp(),
            settled: true,
        };
        block.refresh_values();
        block
    }

    fn refresh_values(&mut self) {
        let position = &self.position;
        let pushed = macros::offsets(|m| PARAMS[m].denormalize(position[m]));
        for (i, def) in PARAMS.iter().enumerate() {
            self.value[i] = def.denormalize(self.position[i] + pushed[i]);
        }
    }

    pub fn value(&self, index: usize) -> f32 {
        self.value[index]
    }

    /// Sets where a setting is heading. A stepped setting takes effect on the next tick.
    pub fn set_target(&mut self, index: usize, value: f32) {
        self.target[index] = PARAMS[index].normalize(value);
        self.settled = false;
    }

    /// Sets where a setting is heading, as a control position from 0 to 1.
    pub fn set_target_position(&mut self, index: usize, position: f32) {
        if self.target[index] != position {
            self.target[index] = position;
            self.settled = false;
        }
    }

    /// Puts a setting at a value straight away, for a stepped setting's exact point.
    pub fn set_now(&mut self, index: usize, value: f32) {
        let position = PARAMS[index].normalize(value);
        self.target[index] = position;
        self.position[index] = position;
        self.refresh_values();
    }

    pub fn set_targets(&mut self, values: &ParamValues) {
        for (i, def) in PARAMS.iter().enumerate() {
            self.target[i] = def.normalize(values.get(i));
        }
        self.settled = false;
    }

    /// Jumps straight to the targets, for a play from stop. Returns true if anything moved.
    pub fn snap(&mut self) -> bool {
        let moved = self.position != self.target;
        self.position = self.target;
        self.refresh_values();
        self.settled = true;
        moved
    }

    /// One control tick. Returns true if any value changed.
    pub fn tick(&mut self) -> bool {
        if self.settled {
            return false;
        }
        let mut still_moving = false;
        let mut changed = false;
        for (i, def) in PARAMS.iter().enumerate() {
            let gap = self.target[i] - self.position[i];
            if gap == 0.0 {
                continue;
            }
            changed = true;
            let stepped = matches!(def.kind, ParamKind::Stepped { .. });
            if stepped || gap.abs() < SETTLED {
                self.position[i] = self.target[i];
            } else {
                self.position[i] += gap * self.coefficient;
                still_moving = true;
            }
        }
        if changed {
            self.refresh_values();
        }
        self.settled = !still_moving;
        changed
    }
}

/// A multiplier that brings an exponential segment to about −60 dB in `seconds`, per frame.
fn decay_coefficient(seconds: f32, rate: f32) -> f32 {
    (-TIME_CONSTANTS_PER_DURATION / (seconds * rate)).exp()
}

/// Settings as the voices use them, recomputed only when a setting has changed.
#[derive(Clone)]
pub struct SynthControls {
    pub rate: f32,
    pub tuning_a4_hz: f32,
    /// Amplitude of each partial before the cut at Nyquist.
    pub gains: [f32; PARTIALS],
    /// Goes up whenever `gains` changes, so voices rebuild their partials only when needed.
    pub gains_version: u64,
    pub noise: f32,
    pub fine_cents: f32,
    pub level: f32,
    pub cutoff_hz: f32,
    pub filter_k: f32,
    pub filter_env_octaves: f32,
    pub filter_attack_per_frame: f32,
    pub filter_decay: f32,
    pub filter_sustain: f32,
    pub filter_release: f32,
    pub amp_attack_per_frame: f32,
    pub amp_decay: f32,
    pub amp_sustain: f32,
    pub amp_release: f32,
    pub lfo_per_frame: f32,
    pub lfo_shape: u8,
    pub lfo_pitch_cents: f32,
    pub lfo_filter_octaves: f32,
    pub lfo_amp: f32,
    pub unison_count: usize,
    pub unison_detune_cents: f32,
    pub unison_spread: f32,
    pub gain_smoothing: f32,
}

impl SynthControls {
    pub fn new(block: &ParamBlock, rate: u32, tuning_a4_hz: f32) -> Self {
        let rate = rate as f32;
        let mut controls = Self {
            rate,
            tuning_a4_hz,
            gains: [0.0; PARTIALS],
            gains_version: 0,
            noise: 0.0,
            fine_cents: 0.0,
            level: 0.0,
            cutoff_hz: 0.0,
            filter_k: 0.0,
            filter_env_octaves: 0.0,
            filter_attack_per_frame: 0.0,
            filter_decay: 0.0,
            filter_sustain: 0.0,
            filter_release: 0.0,
            amp_attack_per_frame: 0.0,
            amp_decay: 0.0,
            amp_sustain: 0.0,
            amp_release: 0.0,
            lfo_per_frame: 0.0,
            lfo_shape: 0,
            lfo_pitch_cents: 0.0,
            lfo_filter_octaves: 0.0,
            lfo_amp: 0.0,
            unison_count: 1,
            unison_detune_cents: 0.0,
            unison_spread: 0.0,
            gain_smoothing: 1.0 - (-1.0 / (GAIN_SMOOTHING_SECONDS * rate)).exp(),
        };
        controls.update(block);
        controls
    }

    /// Reads every setting from `block`.
    pub fn update(&mut self, block: &ParamBlock) {
        let rate = self.rate;
        let v = |i| block.value(i);
        self.update_gains(block);
        self.noise = v(index::NOISE_LEVEL);
        self.fine_cents = v(index::PITCH_FINE);
        self.level = v(index::SYNTH_LEVEL);
        self.cutoff_hz = v(index::FILTER_CUTOFF);
        // From a gentle slope at no resonance to a strong ring at full.
        self.filter_k = 1.414 + (0.04 - 1.414) * v(index::FILTER_RESONANCE);
        self.filter_env_octaves = v(index::FILTER_ENV_AMOUNT);
        self.filter_attack_per_frame = 1.0 / (v(index::FILTER_ATTACK) * rate);
        self.filter_decay = decay_coefficient(v(index::FILTER_DECAY), rate);
        self.filter_sustain = v(index::FILTER_SUSTAIN);
        self.filter_release = decay_coefficient(v(index::FILTER_RELEASE), rate);
        self.amp_attack_per_frame = 1.0 / (v(index::AMP_ATTACK) * rate);
        self.amp_decay = decay_coefficient(v(index::AMP_DECAY), rate);
        self.amp_sustain = v(index::AMP_SUSTAIN);
        self.amp_release = decay_coefficient(v(index::AMP_RELEASE), rate);
        self.lfo_per_frame = v(index::LFO_RATE) / rate;
        self.lfo_shape = v(index::LFO_SHAPE) as u8;
        self.lfo_pitch_cents = v(index::LFO_PITCH);
        self.lfo_filter_octaves = v(index::LFO_FILTER);
        self.lfo_amp = v(index::LFO_AMP);
        self.unison_count = v(index::UNISON_COUNT) as usize + 1;
        self.unison_detune_cents = v(index::UNISON_DETUNE);
        self.unison_spread = v(index::UNISON_SPREAD);
    }

    /// The first 16 partials are the harmonic bars, and the tilt carries on from the 16th.
    fn update_gains(&mut self, block: &ParamBlock) {
        let mut next = [0.0; PARTIALS];
        for (n, gain) in next.iter_mut().enumerate().take(16) {
            *gain = block.value(index::H01 + n);
        }
        let last_bar = next[15];
        // dB per octave to an exponent on the harmonic's number.
        let exponent = block.value(index::HARMONIC_TILT) / 6.0206;
        for (n, gain) in next.iter_mut().enumerate().skip(16) {
            *gain = last_bar * ((n as f32 + 1.0) / 16.0).powf(exponent);
        }
        if next != self.gains {
            self.gains = next;
            self.gains_version += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn block() -> ParamBlock {
        ParamBlock::new(&ParamValues::default(), RATE)
    }

    #[test]
    fn continuous_settings_glide_and_arrive() {
        let mut b = block();
        let start = b.value(index::AMP_SUSTAIN);
        b.set_target(index::AMP_SUSTAIN, 0.0);
        assert!(b.tick());
        let first = b.value(index::AMP_SUSTAIN);
        assert!(first < start && first > 0.0, "moved part of the way: {first}");
        for _ in 0..1000 {
            b.tick();
        }
        assert_eq!(b.value(index::AMP_SUSTAIN), 0.0);
        assert!(!b.tick(), "nothing left to do once settled");
    }

    #[test]
    fn stepped_settings_jump_on_the_next_tick() {
        let mut b = block();
        b.set_target(index::LFO_SHAPE, 2.0);
        assert_eq!(b.value(index::LFO_SHAPE), 0.0);
        b.tick();
        assert_eq!(b.value(index::LFO_SHAPE), 2.0);
    }

    #[test]
    fn smoothing_takes_about_five_milliseconds() {
        let mut b = block();
        b.set_target(index::AMP_SUSTAIN, 0.0);
        for _ in 0..(RATE as usize * 5 / 1000 / CONTROL_PERIOD as usize) {
            b.tick();
        }
        let left = b.value(index::AMP_SUSTAIN) / 0.8;
        assert!((left - (-1f32).exp()).abs() < 0.05, "{left} of the way left");
    }

    #[test]
    fn a_macro_pushes_settings_smoothly_and_returns_them_exactly() {
        let mut b = block();
        b.set_target(index::FILTER_CUTOFF, 1_000.0);
        b.snap();
        let start = b.value(index::FILTER_CUTOFF);
        b.set_target(index::MACRO_BRIGHT, 1.0);
        b.tick();
        let first = b.value(index::FILTER_CUTOFF);
        assert!(first > start && first < start * 1.5, "moved only part of the way: {first}");
        for _ in 0..1000 {
            b.tick();
        }
        assert!(b.value(index::FILTER_CUTOFF) > start * 5.0);
        b.set_target(index::MACRO_BRIGHT, 0.0);
        for _ in 0..1000 {
            b.tick();
        }
        assert_eq!(b.value(index::FILTER_CUTOFF), start);
    }

    #[test]
    fn a_block_agrees_with_the_models_effective_values() {
        let mut values = ParamValues::default();
        values.set(index::MACRO_BODY, 0.4);
        values.set(index::MACRO_PUNCH, -0.7);
        let b = ParamBlock::new(&values, RATE);
        let expected = macros::effective(&values);
        for (i, def) in PARAMS.iter().enumerate() {
            assert!((b.value(i) - expected.get(i)).abs() <= (def.max - def.min) * 1e-5, "{}", def.id);
        }
    }

    #[test]
    fn upper_partials_follow_the_tilt() {
        let mut b = block();
        b.set_target(index::HARMONIC_TILT, -12.0);
        b.snap();
        let c = SynthControls::new(&b, RATE, 440.0);
        assert!((c.gains[15] - 1.0 / 16.0).abs() < 1e-6);
        // One octave above the 16th harmonic is 12 dB lower, a factor of about 0.25.
        assert!((c.gains[31] / c.gains[15] - 0.2512).abs() < 0.002, "{}", c.gains[31] / c.gains[15]);
    }

    #[test]
    fn the_gains_version_only_moves_when_the_gains_do() {
        let mut b = block();
        let mut c = SynthControls::new(&b, RATE, 440.0);
        let version = c.gains_version;
        c.update(&b);
        assert_eq!(c.gains_version, version);
        b.set_target(index::H03, 0.9);
        b.snap();
        c.update(&b);
        assert_eq!(c.gains_version, version + 1);
    }
}
