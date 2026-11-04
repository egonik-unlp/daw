//! A track's EQ: low cut, low shelf, two peaks and a high shelf, as transposed direct form II biquads.
//! Coefficients change only on control ticks and the filters advance one sample at a time, so a
//! buffer can be split anywhere without changing the output.

use daw_model::registry::{ParamValues, index};

use crate::controls::ParamBlock;
use crate::fade::BypassFade;

const BANDS: usize = 5;
const BUTTERWORTH_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// A filter can't reach Nyquist, and a project's rate can be low enough for a setting to pass it.
const HIGHEST_FRACTION_OF_RATE: f64 = 0.49;
/// A tail below this can't be heard, even through a track turned all the way up.
const QUIET: f64 = 1e-7;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

/// A filter that changes nothing. Its state empties at once, so a flat band has no tail at all.
const PASS: Biquad = Biquad { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };

/// The angle's sine and cosine, in the form all of these formulas start from.
fn angle(frequency: f32, rate: f32) -> (f64, f64) {
    let f = (frequency as f64).min(rate as f64 * HIGHEST_FRACTION_OF_RATE);
    let w = std::f64::consts::TAU * f / rate as f64;
    (w.sin(), w.cos())
}

impl Biquad {
    fn normalized(b: [f64; 3], a: [f64; 3]) -> Self {
        Self { b0: b[0] / a[0], b1: b[1] / a[0], b2: b[2] / a[0], a1: a[1] / a[0], a2: a[2] / a[0] }
    }

    /// Two poles, 12 dB per octave. At the lowest position of its control it isn't there at all.
    pub fn low_cut(frequency: f32, lowest: f32, rate: f32) -> Self {
        if frequency <= lowest {
            return PASS;
        }
        let (sin, cos) = angle(frequency, rate);
        let alpha = sin / (2.0 * BUTTERWORTH_Q);
        Self::normalized(
            [(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }

    pub fn low_shelf(frequency: f32, gain_db: f32, rate: f32) -> Self {
        if gain_db == 0.0 {
            return PASS;
        }
        let a = 10f64.powf(gain_db as f64 / 40.0);
        let (sin, cos) = angle(frequency, rate);
        let root = 2.0 * a.sqrt() * sin / (2.0 * BUTTERWORTH_Q);
        Self::normalized(
            [
                a * ((a + 1.0) - (a - 1.0) * cos + root),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - root),
            ],
            [
                (a + 1.0) + (a - 1.0) * cos + root,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - root,
            ],
        )
    }

    pub fn high_shelf(frequency: f32, gain_db: f32, rate: f32) -> Self {
        if gain_db == 0.0 {
            return PASS;
        }
        let a = 10f64.powf(gain_db as f64 / 40.0);
        let (sin, cos) = angle(frequency, rate);
        let root = 2.0 * a.sqrt() * sin / (2.0 * BUTTERWORTH_Q);
        Self::normalized(
            [
                a * ((a + 1.0) + (a - 1.0) * cos + root),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - root),
            ],
            [
                (a + 1.0) - (a - 1.0) * cos + root,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - root,
            ],
        )
    }

    pub fn peak(frequency: f32, gain_db: f32, q: f32, rate: f32) -> Self {
        if gain_db == 0.0 {
            return PASS;
        }
        let a = 10f64.powf(gain_db as f64 / 40.0);
        let (sin, cos) = angle(frequency, rate);
        let alpha = sin / (2.0 * q as f64);
        Self::normalized(
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        )
    }

    /// How much this filter changes a tone of this frequency, in dB.
    fn response_db(&self, frequency: f32, rate: f32) -> f64 {
        let w = std::f64::consts::TAU * frequency as f64 / rate as f64;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let top = (self.b0 + self.b1 * c1 + self.b2 * c2, self.b1 * s1 + self.b2 * s2);
        let bottom = (1.0 + self.a1 * c1 + self.a2 * c2, self.a1 * s1 + self.a2 * s2);
        let power = (top.0 * top.0 + top.1 * top.1) / (bottom.0 * bottom.0 + bottom.1 * bottom.1);
        10.0 * power.max(1e-30).log10()
    }
}

fn bands(v: impl Fn(usize) -> f32, rate: f32) -> [Biquad; BANDS] {
    let lowest = daw_model::registry::PARAMS[index::EQ_LOW_CUT].min;
    [
        Biquad::low_cut(v(index::EQ_LOW_CUT), lowest, rate),
        Biquad::low_shelf(v(index::EQ_LOW_SHELF_FREQ), v(index::EQ_LOW_SHELF_GAIN), rate),
        Biquad::peak(v(index::EQ_PEAK1_FREQ), v(index::EQ_PEAK1_GAIN), v(index::EQ_PEAK1_WIDTH), rate),
        Biquad::peak(v(index::EQ_PEAK2_FREQ), v(index::EQ_PEAK2_GAIN), v(index::EQ_PEAK2_WIDTH), rate),
        Biquad::high_shelf(v(index::EQ_HIGH_SHELF_FREQ), v(index::EQ_HIGH_SHELF_GAIN), rate),
    ]
}

/// The picture of the sound runs from here to `LOWEST_SHOWN_HZ × SHOWN_RATIO`, evenly by ratio.
pub const LOWEST_SHOWN_HZ: f32 = 20.0;
pub const SHOWN_RATIO: f32 = 1000.0;

/// The frequency at a position across that picture, from 0 to 1.
pub fn shown_frequency(position: f32) -> f32 {
    LOWEST_SHOWN_HZ * SHOWN_RATIO.powf(position)
}

/// What these settings do to each of `frequencies`, in dB, whether or not the EQ is bypassed. This
/// is the filters' own response, so the curve on screen can't disagree with the sound.
pub fn curve_db(values: &ParamValues, rate: u32, frequencies: &[f32]) -> Vec<f32> {
    let rate = rate as f32;
    let filters = bands(|i| values.get(i), rate);
    frequencies
        .iter()
        .map(|&f| {
            if f >= rate / 2.0 {
                return 0.0;
            }
            filters.iter().map(|b| b.response_db(f, rate)).sum::<f64>() as f32
        })
        .collect()
}

#[derive(Clone)]
pub struct EqControls {
    rate: f32,
    filters: [Biquad; BANDS],
    bypassed: bool,
}

impl EqControls {
    pub fn new(block: &ParamBlock, rate: u32) -> Self {
        let rate = rate as f32;
        let mut controls = Self { rate, filters: [PASS; BANDS], bypassed: false };
        controls.update(block);
        controls
    }

    pub fn update(&mut self, block: &ParamBlock) {
        self.filters = bands(|i| block.value(i), self.rate);
        self.bypassed = block.value(index::EQ_BYPASS) >= 0.5;
    }
}

#[derive(Clone, Copy, Default)]
struct Memory {
    z1: f64,
    z2: f64,
}

impl Memory {
    #[inline]
    fn advance(&mut self, f: &Biquad, x: f64) -> f64 {
        let y = f.b0 * x + self.z1;
        self.z1 = f.b1 * x - f.a1 * y + self.z2;
        self.z2 = f.b2 * x - f.a2 * y;
        y
    }

    fn is_quiet(&self) -> bool {
        self.z1.abs() < QUIET && self.z2.abs() < QUIET
    }
}

pub struct Eq {
    memory: [[Memory; 2]; BANDS],
    fade: BypassFade,
}

impl Eq {
    pub fn new(rate: u32, bypassed: bool) -> Self {
        Self { memory: Default::default(), fade: BypassFade::new(rate, bypassed) }
    }

    /// Forgets all sound, for a play from stop, so a run from the start matches an export.
    pub fn reset(&mut self, bypassed: bool) {
        self.memory = Default::default();
        self.fade.snap(bypassed);
    }

    /// True when nothing is left ringing in the filters.
    pub fn is_quiet(&self) -> bool {
        self.memory.iter().flatten().all(Memory::is_quiet)
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], controls: &EqControls) {
        if self.fade.is_settled_dry(controls.bypassed) {
            // Sitting out. It starts clean if brought back.
            self.memory = Default::default();
            return;
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (mut wet_l, mut wet_r) = (*l as f64, *r as f64);
            for (filter, memory) in controls.filters.iter().zip(self.memory.iter_mut()) {
                wet_l = memory[0].advance(filter, wet_l);
                wet_r = memory[1].advance(filter, wet_r);
            }
            let wet = self.fade.next(controls.bypassed);
            *l = (*l as f64 * (1.0 - wet as f64) + wet_l * wet as f64) as f32;
            *r = (*r as f64 * (1.0 - wet as f64) + wet_r * wet as f64) as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use daw_model::registry::PARAMS;

    use super::*;

    const RATE: u32 = 48_000;

    fn values(settings: &[(usize, f32)]) -> ParamValues {
        let mut v = ParamValues::default();
        for &(i, value) in settings {
            v.set(i, value);
        }
        v
    }

    fn one_band_db(settings: &[(usize, f32)], frequency: f32) -> f32 {
        curve_db(&values(settings), RATE, &[frequency])[0]
    }

    fn sine(frequency: f32, frames: usize) -> Vec<f32> {
        (0..frames).map(|i| (std::f32::consts::TAU * frequency * i as f32 / RATE as f32).sin() * 0.25).collect()
    }

    fn run(settings: &[(usize, f32)], input: &[f32]) -> Vec<f32> {
        let v = values(settings);
        let block = ParamBlock::new(&v, RATE);
        let controls = EqControls::new(&block, RATE);
        let mut eq = Eq::new(RATE, controls.bypassed);
        let (mut l, mut r) = (input.to_vec(), input.to_vec());
        eq.process(&mut l, &mut r, &controls);
        assert_eq!(l, r, "the two sides are treated alike");
        l
    }

    fn peak(s: &[f32]) -> f32 {
        s.iter().fold(0.0, |p, v| p.max(v.abs()))
    }

    #[test]
    fn a_new_eq_changes_nothing_at_all() {
        let input = sine(440.0, 4_800);
        assert_eq!(run(&[], &input), input);
        assert!(curve_db(&ParamValues::default(), RATE, &[30.0, 440.0, 12_000.0]).iter().all(|d| *d == 0.0));
    }

    #[test]
    fn each_band_does_what_its_curve_says_at_its_own_point() {
        let peak1 = [(index::EQ_PEAK1_FREQ, 500.0), (index::EQ_PEAK1_GAIN, 9.0)];
        assert!((one_band_db(&peak1, 500.0) - 9.0).abs() < 0.01);
        assert!(one_band_db(&peak1, 8_000.0).abs() < 0.3, "and little far from it");

        let peak2 = [(index::EQ_PEAK2_FREQ, 3_000.0), (index::EQ_PEAK2_GAIN, -12.0)];
        assert!((one_band_db(&peak2, 3_000.0) + 12.0).abs() < 0.01);

        let lows = [(index::EQ_LOW_SHELF_FREQ, 200.0), (index::EQ_LOW_SHELF_GAIN, 6.0)];
        assert!((one_band_db(&lows, 25.0) - 6.0).abs() < 0.1);
        assert!(one_band_db(&lows, 5_000.0).abs() < 0.1);

        let highs = [(index::EQ_HIGH_SHELF_FREQ, 4_000.0), (index::EQ_HIGH_SHELF_GAIN, -6.0)];
        assert!((one_band_db(&highs, 20_000.0) + 6.0).abs() < 0.3);
        assert!(one_band_db(&highs, 100.0).abs() < 0.1);

        let cut = [(index::EQ_LOW_CUT, 200.0)];
        assert!((one_band_db(&cut, 200.0) + 3.01).abs() < 0.05, "3 dB down at its point");
        assert!(one_band_db(&cut, 50.0) < -20.0, "and falling below it");
        assert!(one_band_db(&cut, 5_000.0).abs() < 0.05);
    }

    /// The curve on screen is checked against the sound, not only against itself.
    #[test]
    fn the_curve_shown_is_what_a_tone_actually_goes_through() {
        let settings = [
            (index::EQ_LOW_CUT, 120.0),
            (index::EQ_LOW_SHELF_GAIN, 4.0),
            (index::EQ_PEAK1_FREQ, 700.0),
            (index::EQ_PEAK1_GAIN, -9.0),
            (index::EQ_PEAK1_WIDTH, 3.0),
            (index::EQ_PEAK2_GAIN, 7.0),
            (index::EQ_HIGH_SHELF_GAIN, -5.0),
        ];
        for frequency in [60.0, 150.0, 700.0, 2_500.0, 11_000.0] {
            let input = sine(frequency, RATE as usize);
            let output = run(&settings, &input);
            let (before, after) = (peak(&input[24_000..]), peak(&output[24_000..]));
            let measured = 20.0 * (after / before).log10();
            let shown = one_band_db(&settings, frequency);
            assert!((measured - shown).abs() < 0.1, "{frequency} Hz: measured {measured}, shown {shown}");
        }
    }

    #[test]
    fn bypassed_it_changes_nothing_and_the_settings_stay() {
        let input = sine(100.0, 4_800);
        let settings = [(index::EQ_LOW_CUT, 400.0), (index::EQ_BYPASS, 1.0)];
        assert_eq!(run(&settings, &input), input);
        assert!(one_band_db(&settings, 100.0) < -10.0, "what it would do is still known");
    }

    #[test]
    fn bypassing_fades_rather_than_clicking() {
        let mut v = values(&[(index::EQ_PEAK1_GAIN, 18.0), (index::EQ_PEAK1_FREQ, 200.0), (index::EQ_PEAK1_WIDTH, 0.3)]);
        let mut block = ParamBlock::new(&v, RATE);
        let mut controls = EqControls::new(&block, RATE);
        let mut eq = Eq::new(RATE, false);
        let input = sine(200.0, 24_000);
        let (mut l, mut r) = (input.clone(), input);
        let (first_l, rest_l) = l.split_at_mut(12_000);
        let (first_r, rest_r) = r.split_at_mut(12_000);
        eq.process(first_l, first_r, &controls);
        v.set(index::EQ_BYPASS, 1.0);
        block.set_targets(&v);
        block.snap();
        controls.update(&block);
        eq.process(rest_l, rest_r, &controls);
        let biggest = l.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        let steady = l[6_000..12_000].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(biggest <= steady * 1.05, "{biggest} against {steady}");
        let after = peak(&l[13_000..]);
        assert!((after - 0.25).abs() < 0.001, "and it ends up as it came in: {after}");
    }

    #[test]
    fn extreme_settings_stay_stable_at_any_rate() {
        for rate in [22_050u32, 44_100, 48_000, 96_000] {
            let mut v = ParamValues::default();
            for (i, def) in PARAMS.iter().enumerate() {
                if def.id.starts_with("mix/eq.") && i != index::EQ_BYPASS {
                    v.set(i, def.max);
                }
            }
            let block = ParamBlock::new(&v, rate);
            let controls = EqControls::new(&block, rate);
            let mut eq = Eq::new(rate, false);
            let (mut l, mut r) = (sine(1_000.0, 48_000), sine(5_000.0, 48_000));
            eq.process(&mut l, &mut r, &controls);
            assert!(l.iter().chain(&r).all(|s| s.is_finite() && s.abs() < 100.0), "at {rate} Hz");
        }
    }

    #[test]
    fn a_tail_dies_away_and_is_then_quiet() {
        let v = values(&[(index::EQ_PEAK1_GAIN, 18.0), (index::EQ_PEAK1_WIDTH, 8.0), (index::EQ_PEAK1_FREQ, 100.0)]);
        let block = ParamBlock::new(&v, RATE);
        let controls = EqControls::new(&block, RATE);
        let mut eq = Eq::new(RATE, false);
        let (mut l, mut r) = (sine(100.0, 4_800), sine(100.0, 4_800));
        eq.process(&mut l, &mut r, &controls);
        assert!(!eq.is_quiet(), "still ringing");
        let (mut l, mut r) = (vec![0.0; 96_000], vec![0.0; 96_000]);
        eq.process(&mut l, &mut r, &controls);
        assert!(peak(&l[..480]) > 0.0, "a tail, not a cut");
        assert!(eq.is_quiet());
    }
}
