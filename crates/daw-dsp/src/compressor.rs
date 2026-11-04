//! A track's compressor: feed-forward with no lookahead, and a soft knee. It works sample by sample,
//! so a buffer can be split anywhere without changing the output.

use daw_model::registry::index;

use crate::controls::ParamBlock;
use crate::fade::BypassFade;

/// How far either side of the threshold the turning-down eases in, in dB.
const KNEE_DB: f32 = 6.0;
/// Quieter than this reads as silence, and keeps the logarithm finite.
const FLOOR: f32 = 1e-6;
const MAKEUP_SMOOTHING_SECONDS: f32 = 0.005;

fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

#[derive(Clone)]
pub struct CompressorControls {
    rate: f32,
    threshold_db: f32,
    /// How much of each dB over the threshold is taken away: 0 at a ratio of 1.
    slope: f32,
    attack: f32,
    release: f32,
    makeup: f32,
    makeup_coefficient: f32,
    bypassed: bool,
}

impl CompressorControls {
    pub fn new(block: &ParamBlock, rate: u32) -> Self {
        let rate = rate as f32;
        let mut controls = Self {
            rate,
            threshold_db: 0.0,
            slope: 0.0,
            attack: 0.0,
            release: 0.0,
            makeup: 1.0,
            makeup_coefficient: 1.0 - (-1.0 / (MAKEUP_SMOOTHING_SECONDS * rate)).exp(),
            bypassed: false,
        };
        controls.update(block);
        controls
    }

    pub fn update(&mut self, block: &ParamBlock) {
        self.threshold_db = block.value(index::COMP_THRESHOLD);
        self.slope = 1.0 - 1.0 / block.value(index::COMP_RATIO);
        self.attack = (-1.0 / (block.value(index::COMP_ATTACK) * self.rate)).exp();
        self.release = (-1.0 / (block.value(index::COMP_RELEASE) * self.rate)).exp();
        self.makeup = db_to_gain(block.value(index::COMP_MAKEUP));
        self.bypassed = block.value(index::COMP_BYPASS) >= 0.5;
    }

    /// How far to turn down a sound at this level, in dB.
    #[inline]
    fn wanted_reduction(&self, level_db: f32) -> f32 {
        let over = level_db - self.threshold_db;
        if over <= -KNEE_DB / 2.0 {
            0.0
        } else if over < KNEE_DB / 2.0 {
            let into_knee = over + KNEE_DB / 2.0;
            self.slope * into_knee * into_knee / (2.0 * KNEE_DB)
        } else {
            self.slope * over
        }
    }
}

pub struct Compressor {
    /// How far the track is being turned down now, in dB.
    reduction_db: f32,
    makeup: f32,
    fade: BypassFade,
}

impl Compressor {
    pub fn new(rate: u32, controls: &CompressorControls) -> Self {
        Self { reduction_db: 0.0, makeup: controls.makeup, fade: BypassFade::new(rate, controls.bypassed) }
    }

    /// Forgets all sound, for a play from stop, so a run from the start matches an export.
    pub fn reset(&mut self, controls: &CompressorControls) {
        self.reduction_db = 0.0;
        self.makeup = controls.makeup;
        self.fade.snap(controls.bypassed);
    }

    /// Processes the samples in place and returns the most it turned them down, in dB.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], controls: &CompressorControls) -> f32 {
        if self.fade.is_settled_dry(controls.bypassed) {
            // Sitting out. It starts clean if brought back.
            self.reduction_db = 0.0;
            self.makeup = controls.makeup;
            return 0.0;
        }
        let mut most = 0f32;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            // Both sides are turned down together, so the sound doesn't shift between them.
            let level = l.abs().max(r.abs()).max(FLOOR);
            let wanted = controls.wanted_reduction(20.0 * level.log10());
            let coefficient = if wanted > self.reduction_db { controls.attack } else { controls.release };
            self.reduction_db = wanted + (self.reduction_db - wanted) * coefficient;
            self.makeup += (controls.makeup - self.makeup) * controls.makeup_coefficient;

            let gain = db_to_gain(-self.reduction_db) * self.makeup;
            let wet = self.fade.next(controls.bypassed);
            let amount = 1.0 - wet + wet * gain;
            *l *= amount;
            *r *= amount;
            most = most.max(self.reduction_db * wet);
        }
        most
    }
}

#[cfg(test)]
mod tests {
    use daw_model::registry::ParamValues;

    use super::*;

    const RATE: u32 = 48_000;

    fn controls(settings: &[(usize, f32)]) -> CompressorControls {
        let mut v = ParamValues::default();
        v.set(index::COMP_BYPASS, 0.0);
        for &(i, value) in settings {
            v.set(i, value);
        }
        CompressorControls::new(&ParamBlock::new(&v, RATE), RATE)
    }

    fn sine(level: f32, frames: usize) -> Vec<f32> {
        (0..frames).map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE as f32).sin() * level).collect()
    }

    fn peak(s: &[f32]) -> f32 {
        s.iter().fold(0.0, |p, v| p.max(v.abs()))
    }

    fn db(x: f32) -> f32 {
        20.0 * x.log10()
    }

    fn run(c: &CompressorControls, input: &[f32]) -> (Vec<f32>, f32) {
        let mut compressor = Compressor::new(RATE, c);
        let (mut l, mut r) = (input.to_vec(), input.to_vec());
        let most = compressor.process(&mut l, &mut r, c);
        (l, most)
    }

    #[test]
    fn a_new_track_passes_through_untouched() {
        let c = CompressorControls::new(&ParamBlock::new(&ParamValues::default(), RATE), RATE);
        assert!(c.bypassed, "it starts bypassed, until someone asks for it");
        let input = sine(0.9, 4_800);
        let (output, most) = run(&c, &input);
        assert_eq!(output, input);
        assert_eq!(most, 0.0);
    }

    #[test]
    fn the_static_curve_has_a_soft_knee() {
        let c = controls(&[(index::COMP_THRESHOLD, -20.0), (index::COMP_RATIO, 4.0)]);
        assert_eq!(c.wanted_reduction(-30.0), 0.0, "well under");
        assert_eq!(c.wanted_reduction(-23.0), 0.0, "where the knee begins");
        let at_threshold = c.wanted_reduction(-20.0);
        assert!(at_threshold > 0.0 && at_threshold < 1.0, "easing in: {at_threshold}");
        assert!((c.wanted_reduction(-10.0) - 7.5).abs() < 1e-4, "10 dB over at 4:1 keeps 2.5 dB");
        // The two pieces meet, so it never jumps.
        let (below, above) = (c.wanted_reduction(-17.001), c.wanted_reduction(-16.999));
        assert!((above - below).abs() < 0.01);
    }

    /// The spec's scenario: the difference between loud and quiet shrinks.
    #[test]
    fn loud_moments_come_closer_to_quiet_ones() {
        let c = controls(&[(index::COMP_THRESHOLD, -30.0), (index::COMP_RATIO, 4.0)]);
        let settle = RATE as usize / 2;
        let (loud, most_loud) = run(&c, &sine(0.5, RATE as usize));
        let (quiet, most_quiet) = run(&c, &sine(0.01, RATE as usize));
        let before = db(0.5) - db(0.01);
        let after = db(peak(&loud[settle..])) - db(peak(&quiet[settle..]));
        assert!(after < before - 10.0, "{before} dB became {after} dB");
        assert!(most_loud > 10.0, "the display moves on the loud one: {most_loud}");
        assert_eq!(most_quiet, 0.0, "and not on the quiet one");
    }

    #[test]
    fn it_lets_go_after_the_loud_part() {
        let c = controls(&[(index::COMP_THRESHOLD, -30.0), (index::COMP_RATIO, 8.0), (index::COMP_RELEASE, 0.05)]);
        let mut compressor = Compressor::new(RATE, &c);
        let (mut l, mut r) = (sine(0.8, 24_000), sine(0.8, 24_000));
        assert!(compressor.process(&mut l, &mut r, &c) > 10.0);
        let (mut l, mut r) = (sine(0.001, 48_000), sine(0.001, 48_000));
        compressor.process(&mut l, &mut r, &c);
        assert!(compressor.reduction_db < 0.01, "{}", compressor.reduction_db);
        assert!((peak(&l[40_000..]) - 0.001).abs() < 1e-4, "and the track is back as it was");
    }

    #[test]
    fn attack_and_release_times_are_what_they_say() {
        // A steady level, so one time constant is about 63% of the way, whatever the waveform does.
        const ATTACK: f32 = 0.01;
        const RELEASE: f32 = 0.1;
        let c = controls(&[
            (index::COMP_THRESHOLD, -40.0),
            (index::COMP_RATIO, 4.0),
            (index::COMP_ATTACK, ATTACK),
            (index::COMP_RELEASE, RELEASE),
        ]);
        let wanted = c.wanted_reduction(db(0.5));
        let mut compressor = Compressor::new(RATE, &c);
        let frames = |seconds: f32| (seconds * RATE as f32) as usize;
        let (mut l, mut r) = (vec![0.5; frames(ATTACK)], vec![0.5; frames(ATTACK)]);
        compressor.process(&mut l, &mut r, &c);
        let share = compressor.reduction_db / wanted;
        assert!((share - 0.632).abs() < 0.01, "attack: {share}");

        let (mut l, mut r) = (vec![0.5; frames(1.0)], vec![0.5; frames(1.0)]);
        compressor.process(&mut l, &mut r, &c);
        assert!((compressor.reduction_db - wanted).abs() < 0.01);
        let (mut l, mut r) = (vec![0.0; frames(RELEASE)], vec![0.0; frames(RELEASE)]);
        compressor.process(&mut l, &mut r, &c);
        let share = compressor.reduction_db / wanted;
        assert!((share - 0.368).abs() < 0.01, "release: {share}");
    }

    #[test]
    fn makeup_turns_the_track_up() {
        let c = controls(&[(index::COMP_THRESHOLD, 0.0), (index::COMP_RATIO, 1.0), (index::COMP_MAKEUP, 6.0)]);
        let (output, most) = run(&c, &sine(0.1, 4_800));
        assert!((db(peak(&output)) - db(0.1) - 6.0).abs() < 0.05);
        assert_eq!(most, 0.0, "making up isn't reducing");
    }

    #[test]
    fn a_ratio_of_one_changes_nothing() {
        let c = controls(&[(index::COMP_THRESHOLD, -60.0), (index::COMP_RATIO, 1.0)]);
        let input = sine(0.5, 4_800);
        let (output, most) = run(&c, &input);
        assert_eq!(output, input);
        assert_eq!(most, 0.0);
    }

    #[test]
    fn being_bypassed_fades_and_stops_reporting() {
        let on = controls(&[(index::COMP_THRESHOLD, -40.0), (index::COMP_RATIO, 10.0)]);
        let mut off = on.clone();
        off.bypassed = true;
        let mut compressor = Compressor::new(RATE, &on);
        let (mut l, mut r) = (sine(0.5, 24_000), sine(0.5, 24_000));
        assert!(compressor.process(&mut l, &mut r, &on) > 5.0);
        let last = l[23_999];
        let (mut l, mut r) = (sine(0.5, 24_000), sine(0.5, 24_000));
        let most = compressor.process(&mut l, &mut r, &off);
        assert!(most > 0.0, "still fading");
        assert!((l[0].abs() - sine(0.5, 1)[0].abs()) <= last.abs().max(0.1));
        assert!((peak(&l[1_000..]) - 0.5).abs() < 0.001, "then untouched");
        let (mut l, mut r) = (sine(0.5, 480), sine(0.5, 480));
        assert_eq!(compressor.process(&mut l, &mut r, &off), 0.0, "and silent about it");
    }
}
